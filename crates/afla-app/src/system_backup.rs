//! Backup page, Windows' part: restore points, the copy of the drivers, and
//! the changes of the app undone one at a time.

use std::collections::HashSet;
use std::path::PathBuf;

use afla_core::format::bytes;
use afla_core::log::LogTag;
use afla_core::settings::{Language, Settings, UiMode};
use afla_core::tweaks::TweakId;
use afla_system::driver_copy::DriverCopy;
use afla_system::resident::serde_json;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::hardware_page::colors;
use crate::i18n::system_backup as text;
use crate::linux_page::setup;
use crate::pages::Page;
use crate::power_page::in_background;
use crate::resident_link::{Long, TaskAction, TweakError, driver_copy, restore_point};
use crate::settings_store::{self, format_time};
use crate::switch::switch;
use crate::widgets::*;

/// Changes shown before "Show all".
const FIRST_SHOWN: usize = 6;

/// How a change goes back.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum What {
    Tweak(TweakId),
    /// A value of `originali.json`, by its key.
    Original(String),
    Service(String),
    Dns,
    Task(String),
    Log(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    what: What,
    title: String,
    /// The page it was made on: its icon, and its name.
    page: Page,
    place: String,
    /// Known for the tweaks, the services and the DNS.
    at_unix: Option<u64>,
    admin: bool,
}

/// Newest first; those without a date after, in order of page and name.
fn newest_first(changes: &mut [Change]) {
    changes.sort_by(|a, b| {
        (b.at_unix.cmp(&a.at_unix))
            .then_with(|| a.place.cmp(&b.place))
            .then_with(|| a.title.cmp(&b.title))
    });
}

/// "Find which one it was".
#[derive(Default)]
struct Guide {
    skipped: HashSet<What>,
    /// The one just undone, by its title: the user is trying the PC.
    undone: Option<String>,
}

#[derive(Default)]
pub struct SystemBackup {
    /// The language the changes were read in, once asked for.
    asked: Option<usize>,
    /// The newest restore point (name, date) as the resident told; the
    /// outside `None`: not read.
    point: Option<Option<(String, String)>>,
    point_asked: bool,
    copy: Option<DriverCopy>,
    changes: Option<Vec<Change>>,
    show_all: bool,
    pub(crate) busy: bool,
    /// What a backup is making now, of what needs the administrator.
    pub(crate) doing: Option<&'static str>,
    guide: Option<Guide>,
}

impl SystemBackup {
    /// The page opened: everything is read again.
    pub fn opened(&mut self) {
        self.asked = None;
        self.point_asked = false;
    }
}

/// The changes the app still has the original of.
fn read_changes(tweaks: Vec<(TweakId, u64)>, at: usize, language: Language) -> Vec<Change> {
    let kit_dir = afla_system::recovery::kit_dir();
    let kit = afla_system::admin_tweaks::read_kit(&kit_dir);
    let changed = |tweak: &str| {
        (kit.entries.iter())
            .filter(|entry| entry.tweak.starts_with(tweak))
            .map(|entry| entry.changed_unix)
            .max()
    };
    let mut changes: Vec<Change> = tweaks
        .into_iter()
        .map(|(id, when)| Change {
            what: What::Tweak(id),
            title: crate::optimize_page::tweak_text(id, language).0.to_string(),
            page: Page::Optimize,
            place: text::IN_TWEAKS[at].to_string(),
            at_unix: Some(when),
            admin: settings_store::needs_admin(id),
        })
        .collect();
    let originals = settings_store::originals();
    for (rest, _) in originals.under("look/") {
        changes.push(Change {
            title: crate::personalize_page::change_title(rest, at),
            what: What::Original(format!("look/{rest}")),
            page: Page::Personalize,
            place: text::IN_LOOK[at].to_string(),
            at_unix: None,
            admin: false,
        });
    }
    for (rest, _) in originals.under(colors::PREFIX) {
        changes.push(Change {
            title: colors::change_title(rest, at),
            what: What::Original(format!("{}{rest}", colors::PREFIX)),
            page: Page::Hardware,
            place: crate::i18n::graphics::PLACE[at].to_string(),
            at_unix: None,
            admin: false,
        });
    }
    for (rest, _) in originals.under(setup::PREFIX) {
        changes.push(Change {
            title: setup::change_title(rest, at),
            what: What::Original(format!("{}{rest}", setup::PREFIX)),
            page: Page::Linux,
            place: Page::Linux.info(language, UiMode::Pro).title.to_string(),
            at_unix: None,
            admin: false,
        });
    }
    for prefix in crate::input_page::PREFIXES {
        for (rest, _) in originals.under(prefix) {
            let (page, title) = crate::input_page::change_title(prefix, rest, at);
            changes.push(Change {
                title,
                what: What::Original(format!("{prefix}{rest}")),
                page,
                place: page.info(language, UiMode::Pro).title.to_string(),
                at_unix: None,
                admin: false,
            });
        }
    }
    let mut power = crate::power_page::ChangeNames::default();
    for (rest, _) in originals.under("power/") {
        let (title, plan) = power.of(rest, at);
        changes.push(Change {
            title,
            what: What::Original(format!("power/{rest}")),
            page: Page::Power,
            place: format!("{} · {plan}", text::IN_POWER[at]),
            at_unix: None,
            admin: false,
        });
    }
    let services = afla_system::admin_tweaks::service_originals(&kit);
    if !services.is_empty() {
        let known = afla_system::services::list();
        for name in services.into_keys() {
            changes.push(Change {
                title: (known.iter().find(|service| service.name == name))
                    .map_or_else(|| name.clone(), |service| service.title.clone()),
                at_unix: changed(&afla_system::admin_tweaks::service_key(&name)),
                what: What::Service(name),
                page: Page::Services,
                place: text::IN_SERVICES[at].to_string(),
                admin: true,
            });
        }
    }
    if !afla_system::admin_tweaks::dns_originals(&kit).is_empty() {
        changes.push(Change {
            what: What::Dns,
            title: text::DNS[at].to_string(),
            page: Page::Network,
            place: text::IN_NETWORK[at].to_string(),
            at_unix: changed(afla_system::admin_tweaks::DNS_KEY),
            admin: true,
        });
    }
    for path in afla_system::tasks::originals(&kit_dir).into_keys() {
        changes.push(Change {
            title: path.rsplit('\\').next().unwrap_or(&path).to_string(),
            what: What::Task(path),
            page: Page::Tasks,
            place: text::IN_TASKS[at].to_string(),
            at_unix: None,
            admin: true,
        });
    }
    for name in afla_system::events::originals(&kit_dir).into_keys() {
        changes.push(Change {
            title: name.clone(),
            what: What::Log(name),
            page: Page::Diagnostics,
            place: text::IN_LOGS[at].to_string(),
            at_unix: None,
            admin: true,
        });
    }
    newest_first(&mut changes);
    changes
}

/// Reads the changes and the drivers' copy again, off the window's thread.
/// `undone`: the change just undone, for the guide.
pub(crate) fn reload(app: &mut AflaApp, undone: Option<Change>, cx: &mut Context<AflaApp>) {
    let s = settings_store::settings(cx);
    let at = s.language as usize;
    app.system_backup.asked = Some(at);
    let admin = settings_store::admin_applied_times();
    let mut tweaks: Vec<(TweakId, u64)> = settings_store::tweak_journal(cx)
        .entries
        .iter()
        .map(|entry| (entry.id, entry.applied_unix))
        .filter(|(id, _)| !admin.contains_key(id))
        .collect();
    tweaks.extend(admin);
    let task = cx.background_executor().spawn(async move {
        (
            read_changes(tweaks, at, s.language),
            afla_system::driver_copy::read(),
        )
    });
    cx.spawn(async move |this, cx| {
        let (changes, copy) = task.await;
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.system_backup;
            // Gone from the list: it really went back.
            if let Some(undone) = undone
                && let Some(guide) = &mut state.guide
                && !changes.iter().any(|change| change.what == undone.what)
            {
                guide.undone = Some(undone.title);
            }
            state.changes = Some(changes);
            state.copy = copy;
            cx.notify();
        });
    })
    .detach();
}

/// Waits for the resident, tells how it went and reads again.
fn wait(
    app: &mut AflaApp,
    job: Long,
    undone: Option<Change>,
    said: impl FnOnce(&mut AflaApp, &serde_json::Value, usize) -> (String, bool) + 'static,
    cx: &mut Context<AflaApp>,
) {
    app.system_backup.busy = true;
    app.confirm = None;
    cx.notify();
    cx.spawn(async move |this, cx| {
        let result = job.answer.await.unwrap_or(Err(TweakError::NoResident));
        let _ = this.update(cx, |this, cx| {
            this.system_backup.busy = false;
            match result {
                Ok(reply) => {
                    let (said, ok) = said(this, &reply, crate::i18n::at(cx));
                    if !said.is_empty() {
                        settings_store::set_notice_in(cx, LogTag::Backup, said, ok);
                    }
                }
                Err(error) => {
                    let error = crate::resident_link::error_text(cx, error);
                    settings_store::set_failure_in(cx, LogTag::Backup, error);
                }
            }
            reload(this, undone, cx);
        });
    })
    .detach();
}

/// Keeps the newest restore point of an answer.
fn keep_point(app: &mut AflaApp, reply: &serde_json::Value) {
    let field = |name: &str| reply["last"][name].as_str().map(str::to_string);
    app.system_backup.point = Some(field("name").zip(field("created")));
}

/// How making a restore point went.
fn point_said(app: &mut AflaApp, reply: &serde_json::Value, at: usize) -> (String, bool) {
    keep_point(app, reply);
    let on = reply["restore_point"].as_bool() == Some(true);
    let (said, ok) = match (on, reply["made"].as_bool() == Some(true)) {
        (false, _) => (text::POINT_OFF, false),
        (_, true) => (text::POINT_MADE, true),
        (_, false) => (text::POINT_RECENT, true),
    };
    (said[at].to_string(), ok)
}

fn make_point(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let job = restore_point(cx, "make", text::POINT_NAME[crate::i18n::at(cx)]);
    wait(app, job, None, point_said, cx);
}

/// A change that waits for the backup before it.
pub(crate) type Waits = Box<dyn FnOnce(&mut AflaApp, &mut Context<AflaApp>)>;

/// What is left of a backup made by hand once its `file` is written: the
/// restore point and the copy of the drivers, one after the other, when they
/// are wanted; then `then`, the change that waited for it, unless the restore
/// point failed. The first backup (`first`) wants both, and is called complete
/// once it has them.
pub(crate) fn finish(
    app: &mut AflaApp,
    file: PathBuf,
    first: bool,
    then: Option<Waits>,
    cx: &mut Context<AflaApp>,
) {
    let s = settings_store::settings(cx);
    let at = s.language as usize;
    let tr = crate::i18n::tr(cx);
    let wants = if first {
        s.backups.complete()
    } else {
        s.backups
    };
    let mut said = vec![tr.backup_created.to_string()];
    let more = wants.with_point || wants.with_drivers;
    if !more || s.mode != UiMode::Pro {
        if more {
            said.push(text::WITHOUT_PRO[at].to_string());
        }
        settings_store::set_notice_in(cx, LogTag::Backup, said.join(" · "), true);
        if let Some(then) = then {
            then(app, cx);
        }
        return;
    }
    app.system_backup.busy = true;
    cx.spawn(async move |this, cx| {
        let mut all_well = true;
        let mut go_on = true;
        for (wanted, doing, point) in [
            (wants.with_point, text::DOING_POINT[at], true),
            (wants.with_drivers, text::DOING_DRIVERS[at], false),
        ] {
            if !wanted || !go_on {
                continue;
            }
            let Ok(job) = this.update(cx, |this, cx| {
                this.system_backup.doing = Some(doing);
                cx.notify();
                if point {
                    restore_point(cx, "make", text::BACKUP_POINT_NAME[at])
                } else {
                    driver_copy(cx, "make")
                }
            }) else {
                return;
            };
            let result = job.answer.await.unwrap_or(Err(TweakError::NoResident));
            let _ = this.update(cx, |this, cx| {
                let (line, ok) = match result {
                    Ok(reply) if point => point_said(this, &reply, at),
                    Ok(_) => (text::DRIVERS_MADE[at].to_string(), true),
                    Err(error) => {
                        go_on = !point;
                        (crate::resident_link::error_text(cx, error), false)
                    }
                };
                said.push(line);
                all_well &= ok;
            });
        }
        let _ = this.update(cx, |this, cx| {
            this.system_backup.busy = false;
            this.system_backup.doing = None;
            if first && all_well {
                match settings_store::name_backup(&file, text::COMPLETE[at], tr) {
                    Ok(()) => said[0] = text::COMPLETE_MADE[at].to_string(),
                    Err(error) => said.push(error),
                }
            }
            if first && !all_well {
                said.push(text::NOT_COMPLETE[at].to_string());
            }
            if !go_on && then.is_some() {
                said.push(text::NOT_APPLIED[at].to_string());
            }
            settings_store::set_notice_in(cx, LogTag::Backup, said.join(" · "), all_well);
            this.refresh_backups();
            reload(this, None, cx);
            if let Some(then) = then.filter(|_| go_on) {
                then(this, cx);
            }
        });
    })
    .detach();
}

fn drivers(app: &mut AflaApp, what: &'static str, cx: &mut Context<AflaApp>) {
    let job = driver_copy(cx, what);
    let said = move |_: &mut AflaApp, reply: &serde_json::Value, at: usize| {
        let mut said = match what {
            "make" => text::DRIVERS_MADE,
            "put_back" => text::DRIVERS_PUT,
            _ => text::DRIVERS_REMOVED,
        }[at]
            .to_string();
        if reply["restart"].as_bool() == Some(true) {
            said.push_str(&format!(" · {}", text::DRIVERS_RESTART[at]));
        }
        (said, true)
    };
    wait(app, job, None, said, cx);
}

fn undo(app: &mut AflaApp, change: Change, cx: &mut Context<AflaApp>) {
    if app.system_backup.busy {
        return;
    }
    let done = format!("{}: {}", crate::i18n::tr(cx).opt_restored, change.title);
    let name = change.title.clone();
    let job = match change.what.clone() {
        What::Tweak(id) => {
            settings_store::remember_hand_switch(cx, id, false);
            settings_store::set_tweak(cx, id, false);
            app.refresh_tweaks(cx);
            // An administrator's tweak is undone when the resident answers.
            app.system_backup.busy = true;
            cx.spawn(async move |this, cx| {
                while cx.update(|cx| settings_store::admin_pending(cx, id)) {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(200))
                        .await;
                }
                let _ = this.update(cx, |this, cx| {
                    this.system_backup.busy = false;
                    this.refresh_tweaks(cx);
                    reload(this, Some(change), cx);
                });
            })
            .detach();
            return;
        }
        What::Original(key) => {
            app.system_backup.busy = true;
            let at = crate::i18n::at(cx);
            let log = done.clone();
            let job = move || {
                if key.starts_with("power/") {
                    crate::power_page::undo(&key)
                } else if key.starts_with(colors::PREFIX) {
                    colors::undo(&key)
                } else if key.starts_with(setup::PREFIX) {
                    setup::undo(&key)
                } else if let Some(done) = crate::input_page::undo(&key, at) {
                    done
                } else {
                    crate::personalize_page::undo(&key)
                }
            };
            let after = move |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
                this.system_backup.busy = false;
                reload(this, Some(change), cx);
            };
            return in_background(job, Some(done), log, after, cx);
        }
        What::Service(service) => crate::resident_link::service_start(cx, &service, &name, None),
        What::Dns => crate::resident_link::dns(cx, None),
        What::Task(path) => crate::resident_link::task(cx, &path, TaskAction::Restore),
        What::Log(log) => {
            crate::resident_link::event_log(cx, &log, crate::resident_link::LogAction::Restore)
        }
    };
    wait(app, job, Some(change), move |_, _, _| (done, true), cx);
}

/// The three cards.
pub fn cards(
    app: &mut AflaApp,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let at = s.language as usize;
    let ready = s.mode == UiMode::Pro && crate::resident_link::ready(cx);
    if app.system_backup.asked != Some(at) {
        reload(app, None, cx);
    }
    if ready && !std::mem::replace(&mut app.system_backup.point_asked, true) {
        let job = restore_point(cx, "last", "");
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(reply)) = job.answer.await {
                let _ = this.update(cx, |this, cx| {
                    keep_point(this, &reply);
                    cx.notify();
                });
            }
        })
        .detach();
    }
    vec![
        back_card(app, ready, ui, at, cx).into_any_element(),
        point_card(app, ready, ui, s, cx).into_any_element(),
        drivers_card(app, ready, ui, at, cx).into_any_element(),
    ]
}

/// A Windows program of System32, opened as the user.
fn open_windows(program: &'static str) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, _, cx| {
        let file = afla_system::processes::windows_dir()
            .join("System32")
            .join(program);
        if let Err(error) = afla_system::storage::open(&file) {
            settings_store::set_failure_in(cx, LogTag::Backup, error);
        }
    }
}

fn point_card(app: &AflaApp, ready: bool, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let state = &app.system_backup;
    let last = match &state.point {
        _ if !ready => Some(text::NEEDS_PRO[at].to_string()),
        Some(Some((name, created))) => Some(
            text::POINT_LAST[at]
                .replace("{name}", name)
                .replace("{date}", &local_time(created)),
        ),
        Some(None) => Some(text::POINT_NONE[at].to_string()),
        None => None,
    };
    let first = switch(
        "restore-point-first",
        s.backups.restore_point,
        |_, _, cx| {
            settings_store::update(cx, |s| s.backups.restore_point = !s.backups.restore_point)
        },
        ui,
        cx,
    );
    card(&p)
        .child(headline(
            IconName::RotateCcw,
            text::POINT[at],
            text::POINT_TEXT[at],
            &p,
        ))
        .children(last.map(|last| div().text_sm().child(last)))
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .when(ready && !state.busy, |row| {
                    row.child(button(
                        "restore-point-make",
                        text::POINT_MAKE[at],
                        Some(IconName::Plus),
                        ButtonKind::Primary,
                        cx.listener(|this, _: &ClickEvent, _, cx| make_point(this, cx)),
                        ui,
                        cx,
                    ))
                })
                .child(button(
                    "restore-point-open",
                    text::POINT_OPEN[at],
                    Some(IconName::ExternalLink),
                    ButtonKind::Secondary,
                    open_windows("rstrui.exe"),
                    ui,
                    cx,
                ))
                .child(button(
                    "restore-point-settings",
                    text::POINT_SETTINGS[at],
                    Some(IconName::ExternalLink),
                    ButtonKind::Secondary,
                    open_windows("SystemPropertiesProtection.exe"),
                    ui,
                    cx,
                )),
        )
        .children(state.busy.then(|| body_text(text::WORKING[at], &p)))
        .child(crate::settings_page::row(
            text::FIRST[at],
            text::FIRST_TEXT[at],
            first,
            &p,
        ))
}

/// Windows' date of a restore point (UTC), in the PC's time.
fn local_time(created: &str) -> String {
    chrono::NaiveDateTime::parse_from_str(created, "%Y-%m-%d %H:%M").map_or_else(
        |_| created.to_string(),
        |time| format_time(time.and_utc().timestamp().max(0) as u64),
    )
}

fn drivers_card(app: &AflaApp, ready: bool, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let state = &app.system_backup;
    let there = match &state.copy {
        Some(copy) => text::DRIVERS_THERE[at]
            .replace("{count}", &copy.drivers.to_string())
            .replace("{size}", &bytes(copy.bytes))
            .replace("{date}", &format_time(copy.made_unix)),
        None => text::DRIVERS_NONE[at].to_string(),
    };
    let mut actions = h_flex().flex_wrap().gap_3();
    let usable = ready && !state.busy;
    if usable {
        let label = match state.copy {
            Some(_) => text::DRIVERS_AGAIN[at],
            None => text::DRIVERS_MAKE[at],
        };
        actions = actions.child(button(
            "drivers-copy",
            label,
            Some(IconName::Copy),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, _, cx| drivers(this, "make", cx)),
            ui,
            cx,
        ));
    }
    if state.copy.is_some() {
        actions = actions.child(button(
            "drivers-copy-open",
            text::DRIVERS_OPEN[at],
            Some(IconName::FolderOpen),
            ButtonKind::Secondary,
            |_, _, cx| {
                let folder = afla_system::driver_copy::folder();
                if let Err(error) = afla_system::storage::open(&folder) {
                    settings_store::set_failure_in(cx, LogTag::Backup, error);
                }
            },
            ui,
            cx,
        ));
        if usable {
            for (what, label, icon, kind) in [
                (
                    "put_back",
                    text::DRIVERS_BACK[at],
                    IconName::RotateCcw,
                    ButtonKind::Secondary,
                ),
                (
                    "remove",
                    text::DRIVERS_REMOVE[at],
                    IconName::Trash,
                    ButtonKind::Danger,
                ),
            ] {
                let key: SharedString = format!("driver-copy:{what}").into();
                let sure = app.confirm.as_ref() == Some(&key);
                actions = actions.child(button(
                    format!("drivers-copy-{what}"),
                    if sure { text::CONFIRM[at] } else { label },
                    Some(icon),
                    kind,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if this.confirm.as_ref() == Some(&key) {
                            drivers(this, what, cx);
                        } else {
                            this.confirm = Some(key.clone());
                            cx.notify();
                        }
                    }),
                    ui,
                    cx,
                ));
            }
        }
    }
    card(&p)
        .child(headline(
            IconName::Cpu,
            text::DRIVERS[at],
            text::DRIVERS_TEXT[at],
            &p,
        ))
        .child(div().text_sm().child(there))
        .children((!ready).then(|| body_text(text::NEEDS_PRO[at], &p)))
        .children(state.busy.then(|| body_text(text::WORKING[at], &p)))
        .child(actions)
}

/// Where and when a change was made.
fn detail(change: &Change, at: usize) -> String {
    let when = change
        .at_unix
        .map_or_else(|| text::NO_DATE[at].to_string(), format_time);
    format!("{} · {when}", change.place)
}

fn back_card(app: &AflaApp, ready: bool, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let state = &app.system_backup;
    let panel = card(&p).child(headline(
        IconName::Undo2,
        text::BACK[at],
        text::BACK_TEXT[at],
        &p,
    ));
    let Some(changes) = &state.changes else {
        return panel.child(status_line(IconName::Undo2, text::BACK_READING[at], &p));
    };
    if let Some(guide) = &state.guide {
        return panel.child(guide_box(guide, changes, ready, state.busy, ui, at, cx));
    }
    if changes.is_empty() {
        return panel.child(body_text(text::BACK_NONE[at], &p));
    }
    let shown = if state.show_all {
        changes.len()
    } else {
        FIRST_SHOWN
    };
    let mut list = v_flex();
    for (index, change) in changes.iter().take(shown).enumerate() {
        let can = !state.busy && (ready || !change.admin);
        let undone = change.clone();
        list = list.child(
            list_row(&p)
                .child(icon_badge(change.page.icon(), p.accent, 36., &p))
                .child(row_text(change.title.clone(), detail(change, at), &p))
                .when(can, |row| {
                    row.child(small_button(
                        format!("undo-change-{index}"),
                        text::BACK_UNDO[at],
                        Some(IconName::RotateCcw),
                        ButtonKind::Secondary,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            undo(this, undone.clone(), cx)
                        }),
                        ui,
                        cx,
                    ))
                })
                .when(!ready && change.admin, |row| {
                    row.child(badge("Pro", Tone::Neutral, &p))
                }),
        );
    }
    panel
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .child(button(
                    "undo-guide",
                    text::BACK_START[at],
                    Some(IconName::Search),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.system_backup.guide = Some(Guide::default());
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .when(changes.len() > shown, |row| {
                    let label = text::BACK_MORE[at].replace("{count}", &changes.len().to_string());
                    row.child(button(
                        "undo-all-shown",
                        label,
                        Some(IconName::ChevronDown),
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.system_backup.show_all = true;
                            cx.notify();
                        }),
                        ui,
                        cx,
                    ))
                }),
        )
        .child(list)
}

/// One step of "Find which one it was".
fn guide_box(
    guide: &Guide,
    changes: &[Change],
    ready: bool,
    busy: bool,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let stop = |label: &'static str, cx: &mut Context<AflaApp>| {
        button(
            "guide-stop",
            label,
            None,
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.system_backup.guide = None;
                cx.notify();
            }),
            ui,
            cx,
        )
    };
    let place = v_flex()
        .gap_3()
        .p_4()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.border);
    let actions = h_flex().flex_wrap().gap_3();
    if let Some(name) = guide.undone.clone() {
        let found = text::GUIDE_FIXED_DONE[at].replace("{name}", &name);
        return place
            .child(div().child(text::GUIDE_TRY[at].replace("{name}", &name)))
            .child(
                actions
                    .child(button(
                        "guide-fixed",
                        text::GUIDE_FIXED[at],
                        Some(IconName::Check),
                        ButtonKind::Primary,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.system_backup.guide = None;
                            settings_store::set_notice_in(cx, LogTag::Backup, found.clone(), true);
                            cx.notify();
                        }),
                        ui,
                        cx,
                    ))
                    .child(button(
                        "guide-still",
                        text::GUIDE_STILL[at],
                        Some(IconName::ArrowRight),
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            if let Some(guide) = &mut this.system_backup.guide {
                                guide.undone = None;
                            }
                            cx.notify();
                        }),
                        ui,
                        cx,
                    )),
            );
    }
    // The administrator's ones wait for Pro mode.
    let next = (changes.iter())
        .find(|change| !guide.skipped.contains(&change.what) && (ready || !change.admin));
    let Some(change) = next else {
        return place
            .child(body_text(text::GUIDE_END[at], &p))
            .child(actions.child(stop(text::GUIDE_STOP[at], cx)));
    };
    let (undone, skipped) = (change.clone(), change.what.clone());
    place
        .child(section_title(text::GUIDE_ASK[at]))
        .child(row_text(change.title.clone(), detail(change, at), &p))
        .child(if busy {
            actions.child(body_text(text::WORKING[at], &p))
        } else {
            actions
                .child(button(
                    "guide-undo",
                    text::GUIDE_UNDO[at],
                    Some(IconName::RotateCcw),
                    ButtonKind::Primary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| undo(this, undone.clone(), cx)),
                    ui,
                    cx,
                ))
                .child(button(
                    "guide-skip",
                    text::GUIDE_SKIP[at],
                    Some(IconName::ArrowRight),
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(guide) = &mut this.system_backup.guide {
                            guide.skipped.insert(skipped.clone());
                        }
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .child(stop(text::GUIDE_STOP[at], cx))
        })
}

#[cfg(test)]
mod tests {
    use super::{Change, Page, What, local_time, newest_first};

    #[test]
    fn changes_come_newest_first_and_the_undated_after() {
        let change = |title: &str, at_unix| Change {
            what: What::Original(title.into()),
            title: title.into(),
            page: Page::Optimize,
            place: "p".into(),
            at_unix,
            admin: false,
        };
        let mut all = vec![
            change("b", None),
            change("old", Some(1)),
            change("a", None),
            change("new", Some(9)),
        ];
        newest_first(&mut all);
        let titles: Vec<_> = all.iter().map(|change| change.title.as_str()).collect();
        assert_eq!(titles, ["new", "old", "a", "b"]);
    }

    #[test]
    fn a_date_windows_writes_another_way_is_shown_as_it_is() {
        assert_eq!(local_time("chissà"), "chissà");
        assert!(local_time("2026-12-06 12:30").starts_with("06/12/2026"));
    }
}
