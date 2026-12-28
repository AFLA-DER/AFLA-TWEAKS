//! Notifications: kept in notifications.json in the app's folder and shown by the
//! bell in the title bar. They are made on this PC; nothing is fetched.
//!
//! A notification read leaves the lists: it fades and slides away, then its place
//! closes. It stays in the file as read, so the same news isn't sent again.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use afla_core::format;
use afla_core::notifications::{Notification, NotificationKind, NotificationList, ProfileProblem};
use gpui_kit::assets::IconName;
use gpui_kit::*;

use crate::i18n::Tr;
use crate::motion::{Motion, ease_out};
use crate::settings_store::{data_dir, now_unix, read, settings, write};
use crate::widgets::size_px;

/// A lasting problem (little disk space) is notified again only after this long.
const REMIND_AFTER_SECS: u64 = 24 * 3600;

pub struct AppNotifications(pub NotificationList);
impl Global for AppNotifications {}

fn path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("notifications.json"))
}

/// Reads the saved notifications and notes an update since the last launch.
/// Call once at startup.
pub fn init(cx: &mut App) {
    let mut list = read(path())
        .map(|text| NotificationList::from_json(&text))
        .unwrap_or_default();
    list.on_launch(env!("CARGO_PKG_VERSION"), now_unix());
    save(&list);
    cx.set_global(AppNotifications(list));
}

fn save(list: &NotificationList) {
    if let Some(path) = path()
        && let Err(error) = write(&path, &list.to_json())
    {
        eprintln!("Could not save notifications: {error}");
    }
}

fn update(cx: &mut App, edit: impl FnOnce(&mut NotificationList)) {
    let before: Vec<u64> = list(cx).items.iter().map(|item| item.id).collect();
    let tr = crate::i18n::tr(cx);
    let edit = |list: &mut NotificationList| edit(list);
    update_list(cx, edit);
    let added: Vec<String> = list(cx)
        .items
        .iter()
        .filter(|item| !before.contains(&item.id))
        .filter(|item| !matches!(item.kind, NotificationKind::TweakResult { .. }))
        .map(|item| {
            let (_, title, text) = describe(&item.kind, tr, true);
            format!("{} {title}: {text}", tr.logs_notification)
        })
        .collect();
    for line in added {
        crate::logs::info(cx, afla_core::log::LogTag::Notifications, line);
    }
}

fn update_list(cx: &mut App, edit: impl FnOnce(&mut NotificationList)) {
    let mut list = cx.global::<AppNotifications>().0.clone();
    edit(&mut list);
    save(&list);
    cx.set_global(AppNotifications(list));
    cx.refresh_windows();
}

pub fn list(cx: &App) -> &NotificationList {
    &cx.global::<AppNotifications>().0
}

pub fn unread(cx: &App) -> usize {
    list(cx).unread_count()
}

/// How long a read notification takes to leave its list (ms at 1x). Since
/// 1/12/2026 (the design skills): 200 ms, all together with "mark all as
/// read", the others closing the gap while it fades (it was 420 ms, one
/// after another 50 ms apart).
pub const VANISH_MS: f32 = 200.;

/// Read notifications still leaving their list, with when each started.
#[derive(Default)]
struct Vanishing(HashMap<u64, Instant>);
impl Global for Vanishing {}

fn vanish(cx: &mut App, ids: Vec<u64>) {
    let now = Instant::now();
    let leaving = &mut cx.default_global::<Vanishing>().0;
    leaving.retain(|_, since| now.saturating_duration_since(*since) < Duration::from_secs(5));
    for id in ids {
        leaving.insert(id, now);
    }
}

pub fn mark_all_read(cx: &mut App) {
    let unread: Vec<u64> = list(cx)
        .items
        .iter()
        .filter(|item| !item.read)
        .map(|item| item.id)
        .collect();
    vanish(cx, unread);
    update(cx, NotificationList::mark_all_read);
}

pub fn mark_read(cx: &mut App, id: u64) {
    if list(cx)
        .items
        .iter()
        .any(|item| item.id == id && !item.read)
    {
        vanish(cx, vec![id]);
    }
    update(cx, |list| list.mark_read(id));
}

pub fn clear(cx: &mut App) {
    cx.default_global::<Vanishing>().0.clear();
    update(cx, NotificationList::clear);
}

/// What the lists show: the unread notifications, and the read ones still
/// leaving, each with how far it has gone (0 = in place, 1 = gone).
pub fn shown(cx: &App, m: Motion) -> Vec<(Notification, f32)> {
    let leaving = cx.try_global::<Vanishing>();
    list(cx)
        .items
        .iter()
        .filter_map(|item| {
            if !item.read {
                return Some((item.clone(), 0.));
            }
            if m.off() {
                return None;
            }
            let since = leaving?.0.get(&item.id)?;
            let gone = Instant::now()
                .saturating_duration_since(*since)
                .as_secs_f32()
                / m.ms(VANISH_MS).as_secs_f32();
            (gone < 1.).then(|| (item.clone(), gone))
        })
        .collect()
}

/// A notification is leaving a list, so the window must draw the next frame.
pub fn vanishing(cx: &App, m: Motion) -> bool {
    shown(cx, m).iter().any(|(_, gone)| *gone > 0.)
        || cx
            .try_global::<Vanishing>()
            .is_some_and(|leaving| leaving.0.values().any(|since| *since > Instant::now()))
}

/// A row of a notifications list at `gone` (0-1) of its way out: it fades and
/// slides right while its place closes (what leaves gives its place at once). Wrappers without an id, so the row
/// keeps its place for GPUI (and its click).
pub fn leaving_row(row: AnyElement, gone: f32) -> AnyElement {
    if gone <= 0. {
        return row;
    }
    let fade = ease_out(gone);
    let close = fade;
    div()
        .overflow_hidden()
        .max_h(size_px(110. * (1. - close)))
        .opacity(1. - fade)
        .child(div().relative().left(size_px(12. * fade)).child(row))
        .into_any_element()
}

/// The Windows drive is low on space: notified at most once a day.
/// At startup: no backup yet, or the newest is old. Once a day at most.
pub fn report_backup_due(cx: &mut App, newest_unix: Option<u64>) {
    if settings(cx).notify.backup
        && let Some(days) = afla_core::backup::backup_overdue(newest_unix, now_unix())
    {
        update(cx, |list| {
            list.push_unless_recent(
                NotificationKind::BackupDue { days },
                now_unix(),
                REMIND_AFTER_SECS,
            );
        });
    }
}

/// An optimization switched by the user, or a failure (`detail`: the system's message).
pub fn report_tweak(cx: &mut App, title: String, on: bool, detail: Option<String>) {
    update(cx, |list| {
        list.push(
            NotificationKind::TweakResult {
                title,
                on,
                ok: detail.is_none(),
                detail,
            },
            now_unix(),
        );
    });
}

/// The resident made a change with the administrator this window did not
/// ask for (resident_link.rs): in the bell, and as a Windows notification
/// when AFLA TWEAKS isn't the window in front.
pub fn report_admin_elsewhere(cx: &mut App, what: String, program: String) {
    let kind = NotificationKind::AdminElsewhere { what, program };
    if cx.active_window().is_none() {
        let tr = crate::i18n::tr(cx);
        let (_, title, text) = describe(&kind, tr, false);
        crate::schedule::windows_notice(cx, title.to_string(), text);
    }
    update(cx, |list| {
        list.push(kind, now_unix());
    });
}

/// The first time the window's X keeps AFLA TWEAKS running: in the bell, and
/// as a Windows notification shown before this returns, because the window's
/// process ends right after.
pub fn report_tray_hint(cx: &mut App) {
    update(cx, |list| {
        list.push(NotificationKind::TrayHint, now_unix());
    });
    let tr = crate::i18n::tr(cx);
    let (_, title, text) = describe(&NotificationKind::TrayHint, tr, false);
    crate::schedule::windows_notice_now(cx, title.to_string(), text);
}

/// The user's own color does not read on `theme`: in the bell and on screen.
pub fn report_accent_refused(cx: &mut App, theme: afla_core::settings::ThemeChoice) {
    let kind = NotificationKind::AccentRefused { theme };
    let (_, _, text) = describe(&kind, crate::i18n::tr(cx), false);
    push(cx, kind);
    crate::settings_store::show_tip(cx, text);
}

/// The profile editor saved, or couldn't (`problem`).
pub fn report_profile(cx: &mut App, problem: Option<ProfileProblem>) {
    update(cx, |list| {
        list.push(NotificationKind::ProfileSaved { problem }, now_unix());
    });
}

pub fn report_low_disk(cx: &mut App, drive: String, free_bytes: u64) {
    if !settings(cx).notify.disk_space {
        return;
    }
    update(cx, |list| {
        list.push_unless_recent(
            NotificationKind::LowDiskSpace { drive, free_bytes },
            now_unix(),
            REMIND_AFTER_SECS,
        );
    });
}

/// The scheduled check found updates for `count` programs.
pub fn report_program_updates(cx: &mut App, count: u32) {
    if !settings(cx).notify.programs {
        return;
    }
    update(cx, |list| {
        list.push(NotificationKind::ProgramUpdates { count }, now_unix());
    });
}

/// Installs, updates or uninstalls are over: in the bell, and as a Windows
/// notification when AFLA TWEAKS isn't the window in front (the user's
/// choice, 29/11/2026).
pub fn report_programs_finished(
    cx: &mut App,
    action: afla_core::notifications::ProgramAction,
    done: Vec<String>,
    failed: Vec<String>,
) {
    // One that failed is always said.
    if !settings(cx).notify.programs && failed.is_empty() {
        return;
    }
    let kind = NotificationKind::ProgramsFinished {
        action,
        done,
        failed,
    };
    if cx.active_window().is_none() {
        let tr = crate::i18n::tr(cx);
        let (_, title, text) = describe(&kind, tr, false);
        crate::schedule::windows_notice(cx, title.to_string(), text);
    }
    update(cx, |list| {
        list.push(kind, now_unix());
    });
}

/// "Firefox, 7-Zip, VLC e altri 2".
fn names_text(names: &[String], tr: &'static Tr) -> String {
    const SHOWN: usize = 3;
    let mut text = names
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > SHOWN {
        text = format!(
            "{text} {}",
            tr.notif_finished_more
                .replace("{count}", &(names.len() - SHOWN).to_string())
        );
    }
    text
}

/// Adds a notification to the bell.
pub fn push(cx: &mut App, kind: NotificationKind) {
    update(cx, |list| {
        list.push(kind, now_unix());
    });
}

/// For the notifications about programs: open Programs › Installed, with
/// only the updates (`true`) or all of them.
pub fn program_notice(kind: &NotificationKind) -> Option<bool> {
    match kind {
        NotificationKind::ProgramUpdates { .. } => Some(true),
        NotificationKind::ProgramsUpdated { .. } | NotificationKind::ProgramsFinished { .. } => {
            Some(false)
        }
        _ => None,
    }
}

/// Icon, title and text of a notification in the current language.
pub fn describe(
    kind: &NotificationKind,
    tr: &'static Tr,
    pro: bool,
) -> (IconName, &'static str, String) {
    match kind {
        NotificationKind::TweakResult {
            title,
            on,
            ok: true,
            ..
        } => (
            if *on { IconName::Zap } else { IconName::Undo2 },
            if *on {
                tr.notif_tweak_on
            } else {
                tr.notif_tweak_off
            },
            title.clone(),
        ),
        NotificationKind::TweakResult { title, detail, .. } => {
            let detail = detail.clone().unwrap_or_default();
            let text = if pro {
                match afla_core::log::error_code(&detail) {
                    Some(code) => format!("{title}: {detail} · {} {code}", tr.logs_code),
                    None => format!("{title}: {detail}"),
                }
            } else {
                tr.notif_tweak_failed_text.replace("{name}", title)
            };
            (IconName::CircleAlert, tr.notif_tweak_failed, text)
        }
        NotificationKind::AdminElsewhere { what, program } => (
            IconName::ShieldAlert,
            tr.admin_elsewhere,
            tr.admin_elsewhere_text
                .replace("{what}", what)
                .replace("{program}", program),
        ),
        NotificationKind::AccentRefused { theme } => {
            use crate::i18n::settings as text;
            let at = tr.at();
            (
                IconName::Palette,
                text::ACCENT_REFUSED[at],
                text::ACCENT_REFUSED_TEXT[at]
                    .replace("{theme}", text::THEME_NAMES[*theme as usize][at]),
            )
        }
        NotificationKind::TrayHint => (
            IconName::Info,
            tr.tray_hint_title,
            tr.tray_hint_text.to_string(),
        ),
        NotificationKind::ProfileSaved { problem: None } => (
            IconName::UserCheck,
            tr.notif_profile_saved,
            tr.notif_profile_saved_text.to_string(),
        ),
        NotificationKind::ProfileSaved {
            problem: Some(problem),
        } => (
            IconName::CircleAlert,
            tr.notif_profile_failed,
            match problem {
                ProfileProblem::TooBig => tr.image_too_big,
                ProfileProblem::NotAPicture => tr.image_not_supported,
                ProfileProblem::NotSaved => tr.profile_save_failed,
            }
            .to_string(),
        ),
        NotificationKind::UpdateInstalled { version } => (
            IconName::Sparkles,
            tr.notif_updated_title,
            tr.notif_updated_text.replace("{version}", version),
        ),
        NotificationKind::UpdateAvailable { version } => (
            IconName::Download,
            tr.notif_available_title,
            tr.notif_available_text.replace("{version}", version),
        ),
        NotificationKind::CleanupDone { freed_bytes, files } => (
            IconName::BrushCleaning,
            crate::i18n::settings::CLEAN_DONE[tr.at()],
            crate::i18n::settings::CLEAN_FREED[tr.at()]
                .replace("{size}", &format::bytes(*freed_bytes))
                .replace("{count}", &files.to_string()),
        ),
        NotificationKind::BackupDue { days } => (
            IconName::DatabaseBackup,
            tr.notif_backup_title,
            match days {
                None => tr.notif_backup_never.to_string(),
                Some(days) => tr.notif_backup_old.replace("{days}", &days.to_string()),
            },
        ),
        NotificationKind::TooHot { card, degrees } => {
            use crate::i18n::settings as text;
            let (at, part) = (tr.at(), usize::from(*card));
            (
                IconName::Thermometer,
                text::TOO_HOT[part][at],
                text::TOO_HOT_TEXT[at].replace("{degrees}", &format::temperature(*degrees)),
            )
        }
        NotificationKind::LowDiskSpace { drive, free_bytes } => (
            IconName::HardDrive,
            tr.notif_disk_title,
            tr.notif_disk_text
                .replace("{drive}", drive)
                .replace("{free}", &format::bytes(*free_bytes)),
        ),
        NotificationKind::ProgramUpdates { count } => (
            IconName::RefreshCw,
            tr.notif_program_updates_title,
            tr.notif_program_updates_text
                .replace("{count}", &count.to_string()),
        ),
        NotificationKind::ProgramsUpdated { done, failed: 0 } => (
            IconName::CheckCheck,
            tr.notif_programs_done_title,
            tr.notif_programs_done_text
                .replace("{count}", &done.to_string()),
        ),
        NotificationKind::ProgramsUpdated { done, failed } => (
            IconName::CircleAlert,
            tr.notif_programs_failed_title,
            tr.notif_programs_failed_text
                .replace("{done}", &done.to_string())
                .replace("{failed}", &failed.to_string()),
        ),
        NotificationKind::ProgramsFinished {
            action,
            done,
            failed,
        } => {
            use afla_core::notifications::ProgramAction;
            let title = match (action, failed.is_empty()) {
                (ProgramAction::Install, true) => tr.notif_install_done,
                (ProgramAction::Update, true) => tr.notif_update_done,
                (ProgramAction::Uninstall, true) => tr.notif_uninstall_done,
                (ProgramAction::Install, false) => tr.notif_install_partly,
                (ProgramAction::Update, false) => tr.notif_update_partly,
                (ProgramAction::Uninstall, false) => tr.notif_uninstall_partly,
            };
            let mut text = names_text(done, tr);
            if !failed.is_empty() {
                let failures = tr
                    .notif_finished_failed
                    .replace("{names}", &names_text(failed, tr));
                text = if text.is_empty() {
                    failures
                } else {
                    format!("{text}. {failures}")
                };
            }
            (
                if failed.is_empty() {
                    IconName::CheckCheck
                } else {
                    IconName::CircleAlert
                },
                title,
                text,
            )
        }
    }
}

/// "just now", "5 min ago", "3 h ago", "yesterday", "4 days ago".
pub fn ago(created_unix: u64, tr: &'static Tr) -> String {
    let secs = now_unix().saturating_sub(created_unix);
    match secs {
        0..60 => tr.just_now.to_string(),
        60..3600 => format!("{} {}", secs / 60, tr.minutes_ago),
        3600..86_400 => format!("{} {}", secs / 3600, tr.hours_ago),
        86_400..172_800 => tr.yesterday.to_string(),
        _ => format!("{} {}", secs / 86_400, tr.days_ago),
    }
}

/// GitHub has a newer version: notified once per version.
pub fn report_update_available(cx: &mut App, version: String) {
    update(cx, |list| {
        list.push_unless_recent(
            NotificationKind::UpdateAvailable { version },
            now_unix(),
            u64::MAX,
        );
    });
}

#[cfg(test)]
mod tests {
    use super::{NotificationKind, describe};
    use afla_core::settings::Language;

    #[test]
    fn the_tray_hint_says_where_the_app_went_in_each_language() {
        for language in [Language::It, Language::En] {
            let tr = crate::i18n::for_language(language);
            for pro in [false, true] {
                let (_, title, text) = describe(&NotificationKind::TrayHint, tr, pro);
                assert_eq!(title, tr.tray_hint_title);
                assert_eq!(text, tr.tray_hint_text);
                assert!(!title.is_empty() && !text.is_empty());
            }
        }
        assert_ne!(
            crate::i18n::for_language(Language::It).tray_hint_text,
            crate::i18n::for_language(Language::En).tray_hint_text
        );
    }
}
