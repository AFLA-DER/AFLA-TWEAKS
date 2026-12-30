//! Cleanup (PRD §6.3), without administrator: every file of the user's
//! temporary folder and Explorer's thumbnail cache. The page first says how
//! much each item frees; the user ticks and confirms. Then the app closes, a
//! copy of it started with `--cleanup-after` waits for it to end, deletes,
//! writes `cleanup-report.json` and opens the app again, which shows what went
//! and every file that stayed, with the reason (the author's rules of
//! 2/12/2026). The result also goes to the log.

use afla_core::cleanup::{CleanupItem, CleanupReport, SkipReason, Skipped, Sweep};
use afla_core::format::bytes;
use afla_core::log::LogTag;
use afla_core::settings::{Settings, UiMode};
use afla_system::devices::{AT_ONCE, Phantom};
use afla_system::resident::serde_json;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;

use crate::app::AflaApp;
use crate::details;
use crate::i18n::Tr;
use crate::i18n::details as full;
use crate::i18n::settings::{LEFT_GO, LEFT_SET, LEFT_WHY};
use crate::pages::Page;
use crate::party::live;
use crate::resident_link::TweakError;
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::*;

/// Starts the cleanup copy: `--cleanup-after <pid> <item>...`.
pub const CLEANUP_ARG: &str = "--cleanup-after";
/// At most this many skipped files are listed on the page; the log has the total.
const SHOWN_SKIPPED: usize = 100;
/// The list of the skipped files scrolls past about four of them.
const SKIPPED_HEIGHT: f32 = 212.;

/// The page's state while the app runs.
#[derive(Default)]
pub struct Cleanup {
    /// The last scan, one per item (`CleanupItem::index`); none until it
    /// ends, and none for an item that could not be measured (no resident).
    scan: Option<[Option<Sweep>; CleanupItem::ALL.len()]>,
    /// A scan or a cleanup is going on.
    busy: bool,
    /// The cleanup itself is going on (the Windows items, app open).
    cleaning: bool,
    /// The files themselves, not the devices: the glass of the New Year theme
    /// empties.
    pouring: bool,
    /// The most that was found while the app is open: the full glass.
    most: std::cell::Cell<u64>,
    /// The user pressed "Clean" and the page asks to confirm.
    confirm: bool,
    /// The mode the last scan was for: Pro adds Windows' items.
    mode: Option<UiMode>,
    /// The resident answered at the last scan: once it is ready, a scan made
    /// while it was starting is made again.
    resident: bool,
    /// What the last cleanup did.
    report: Option<CleanupReport>,
    /// Where its list of skipped files is scrolled to.
    left_scroll: ScrollHandle,
    /// The files in use are tried again at the next sign-in.
    at_start: bool,
    /// The items with files the app itself was using: they go only while it
    /// is closed, if the user wants.
    left: Vec<CleanupItem>,
    /// The phantom devices (Pro), none until listed.
    devices: Option<Vec<Phantom>>,
    /// The devices picked to be removed, by instance ID.
    picked: HashSet<String>,
    /// The device types opened to show their devices.
    open: HashSet<String>,
    /// The user pressed "Remove" and the card asks to confirm.
    confirm_devices: bool,
    /// The item the resident is on while it cleans (its beats).
    working_on: Option<String>,
}

impl Cleanup {
    /// Development builds only: AFLA_DEV_CLEANUP=own, as after a cleanup that
    /// left some of the app's own files.
    pub fn example(&mut self) {
        self.left = vec![CleanupItem::UserTemp];
    }

    /// Development builds only: AFLA_DEV_CLEANUP=pour, a cleanup of made-up
    /// files that deletes nothing.
    pub fn pretend(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
        let found = |mb: u64| {
            let free = afla_core::cleanup::Tally {
                files: 100,
                bytes: mb << 20,
            };
            let held = Default::default();
            [Some(Sweep { free, held }); CleanupItem::ALL.len()]
        };
        app.cleanup.scan = Some(found(420));
        app.cleanup.mode = Some(settings_store::settings(cx).mode);
        app.cleanup.resident = true;
        cx.spawn(async move |this, cx| {
            for (after, step) in [(4, 0), (5, 1), (1, 2)] {
                let wait = std::time::Duration::from_secs(after);
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| {
                    let cleanup = &mut this.cleanup;
                    cleanup.pouring = step == 0;
                    (cleanup.busy, cleanup.cleaning) = (step < 2, step == 0);
                    match step {
                        0 => {}
                        1 => {
                            cleanup.scan = None;
                            crate::party::dress::uncork(cx);
                        }
                        _ => cleanup.scan = Some(found(12)),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Something is being deleted now.
    pub fn cleaning(&self) -> bool {
        self.cleaning
    }
}

fn report_path() -> Option<std::path::PathBuf> {
    settings_store::data_dir().map(|dir| dir.join("cleanup-report.json"))
}

fn read_report() -> Option<CleanupReport> {
    settings_store::read(report_path()).and_then(|text| CleanupReport::from_json(&text))
}

fn save_report(report: &CleanupReport) {
    if let Some(path) = report_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(error) = settings_store::write(&path, &report.to_json()) {
            eprintln!("Could not save the cleanup report: {error}");
        }
    }
}

/// The cleanup copy (no window): waits for the app to end, deletes the
/// items, saves the report (after what the resident already did, if the
/// window left it) and starts the app again. Returns the exit code.
pub fn run_after_exit(args: &[String]) -> i32 {
    let Some(pid) = args.first().and_then(|text| text.parse::<u32>().ok()) else {
        return 2;
    };
    afla_system::cleanup::wait_for_exit(pid);
    let mut report = read_report().unwrap_or_default();
    let file = crate::schedule::read_file();
    let rules = crate::cleanup_plan::rules(&file, false);
    if file.keep_lost {
        report.skipped.push(Skipped {
            item: String::new(),
            path: "schedule.json".into(),
            bytes: 0,
            reason: SkipReason::Other {
                message: "the folders not to touch can't be read: nothing deleted".into(),
            },
        });
    }
    for item in args[1..]
        .iter()
        .filter(|_| !file.keep_lost)
        .filter_map(|key| CleanupItem::from_key(key))
        .filter(|item| !item.needs_admin())
    {
        afla_system::cleanup::run(item, &rules, &mut report);
    }
    save_report(&report);
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn()) {
        Ok(_) => 0,
        Err(_) => 1,
    }
}

/// At start: a report left by the cleanup copy opens the Cleanup page with it,
/// and goes to the log. The file is deleted, so it shows once.
pub fn show_report_if_any(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(report) = read_report() else {
        return;
    };
    if let Some(path) = report_path() {
        let _ = std::fs::remove_file(&path);
    }
    app.navigate(Page::Cleaner, cx);
    announce(app, report, cx);
}

/// Shows a finished cleanup on the page, in a notice and in the log.
fn announce(app: &mut AflaApp, report: CleanupReport, cx: &mut Context<AflaApp>) {
    let tr = crate::i18n::tr(cx);
    let mut text = format!(
        "{}: {} ({} {})",
        tr.cleanup_done,
        bytes(report.freed.bytes),
        report.freed.files,
        tr.cleanup_files
    );
    if !report.skipped.is_empty() {
        text.push_str(&format!(
            "; {}: {}",
            tr.cleanup_skipped,
            report.skipped.len()
        ));
    }
    // Files in use are expected (the page lists them with their program):
    // only a refusal or another error makes the cleanup a failure.
    let ok = report
        .skipped
        .iter()
        .all(|skipped| matches!(skipped.reason, SkipReason::InUse { .. }));
    settings_store::set_notice_in(cx, LogTag::Windows, text, ok);
    app.cleanup.report = Some(report);
    app.cleanup.left_scroll = ScrollHandle::new();
    // What an earlier cleanup left is in this report too, if it is still there.
    if std::mem::take(&mut app.cleanup.at_start)
        && let Err(error) = crate::cleanup_plan::try_at_start(None)
    {
        settings_store::set_failure_in(cx, LogTag::Windows, error);
    }
}

/// "Delete at restart" and its "Cancel".
fn set_at_start(app: &mut AflaApp, on: bool, cx: &mut Context<AflaApp>) {
    let left = app.cleanup.report.as_ref().and_then(|r| r.left_in_use());
    match crate::cleanup_plan::try_at_start(left.as_ref().filter(|_| on)) {
        Ok(()) => app.cleanup.at_start = on,
        Err(error) => settings_store::set_failure_in(cx, LogTag::Windows, error),
    }
    cx.notify();
}

/// The items the page shows: those with the administrator only in Pro.
fn shown(mode: UiMode) -> impl Iterator<Item = CleanupItem> {
    CleanupItem::ALL
        .into_iter()
        .filter(move |item| !item.needs_admin() || mode == UiMode::Pro)
}

/// Counts every item: the account's off the window's thread, Windows' in
/// the resident.
fn scan(app: &mut AflaApp, mode: UiMode, cx: &mut Context<AflaApp>) {
    if app.cleanup.busy {
        return;
    }
    app.cleanup.busy = true;
    app.cleanup.mode = Some(mode);
    app.cleanup.resident = crate::resident_link::ready(cx);
    cx.notify();
    let rules = crate::cleanup_plan::rules(crate::schedule::file(cx), false);
    let task = cx.background_executor().spawn(async move {
        CleanupItem::ALL
            .map(|item| (!item.needs_admin()).then(|| afla_system::cleanup::scan(item, &rules)))
    });
    // Phantom devices only in Pro: removing them needs the resident.
    let devices = (mode == UiMode::Pro).then(|| {
        cx.background_executor()
            .spawn(async { afla_system::devices::phantoms() })
    });
    let admin: Vec<CleanupItem> = shown(mode).filter(|item| item.needs_admin()).collect();
    let answer =
        (!admin.is_empty()).then(|| crate::resident_link::cleanup(cx, false, &admin).answer);
    cx.spawn(async move |this, cx| {
        let mut found = task.await;
        let listed = match devices {
            Some(devices) => Some(devices.await),
            None => None,
        };
        if let Some(answer) = answer
            && let Ok(Ok(reply)) = answer.await
        {
            for item in admin {
                found[item.index()] =
                    serde_json::from_value::<Sweep>(reply["sweeps"][item.key()].clone()).ok();
            }
        }
        let _ = this.update(cx, |this, cx| {
            this.cleanup.scan = Some(found);
            if let Some(listed) = &listed {
                this.cleanup
                    .picked
                    .retain(|id| listed.iter().any(|device| &device.id == id));
            }
            this.cleanup.devices = listed;
            this.cleanup.confirm_devices = false;
            this.cleanup.busy = false;
            cx.notify();
        });
    })
    .detach();
}

/// Cleans the ticked items with the app open: Windows' in the resident, then
/// the account's. What the app itself is using stays, and the page offers to
/// start it again to clean that too (the user's request, 28/12/2026).
fn run(app: &mut AflaApp, s: Settings, cx: &mut Context<AflaApp>) {
    let ticked: Vec<CleanupItem> = shown(s.mode).filter(|item| s.cleanup.has(*item)).collect();
    app.cleanup.confirm = false;
    let (admin, own): (Vec<CleanupItem>, Vec<CleanupItem>) =
        ticked.into_iter().partition(|item| item.needs_admin());
    if admin.is_empty() && own.is_empty() {
        cx.notify();
        return;
    }
    // Said in the question the user just answered.
    if crate::schedule::file(cx).keep_lost {
        crate::schedule::update_file(cx, |file| file.keep_lost = false);
    }
    app.cleanup.busy = true;
    app.cleanup.cleaning = true;
    app.cleanup.pouring = true;
    app.cleanup.left.clear();
    cx.notify();
    let rules = crate::cleanup_plan::rules(crate::schedule::file(cx), false);
    let answer =
        (!admin.is_empty()).then(|| follow(crate::resident_link::cleanup(cx, true, &admin), cx));
    cx.spawn(async move |this, cx| {
        let mut report = CleanupReport::default();
        if let Some(answer) = answer {
            match answer.await {
                Ok(Ok(reply)) => {
                    if let Ok(done) = serde_json::from_value(reply["report"].clone()) {
                        report = done;
                    }
                }
                Ok(Err(error)) => report.skipped.push(failure(error)),
                Err(_) => report.skipped.push(failure(TweakError::NoResident)),
            }
        }
        let mut left = Vec::new();
        for item in own {
            let _ = this.update(cx, |this, cx| {
                this.cleanup.working_on = Some(item.key().to_string());
                cx.notify();
            });
            let rules = rules.clone();
            let done = cx.background_executor().spawn(async move {
                let mut report = CleanupReport::default();
                afla_system::cleanup::run(item, &rules, &mut report);
                report
            });
            let done = done.await;
            if done.skipped.iter().any(in_use_here) {
                left.push(item);
            }
            report.freed.files += done.freed.files;
            report.freed.bytes += done.freed.bytes;
            report.skipped.extend(done.skipped);
        }
        let _ = this.update(cx, |this, cx| {
            this.cleanup.cleaning = false;
            this.cleanup.busy = false;
            this.cleanup.pouring = false;
            this.cleanup.working_on = None;
            this.cleanup.left = left;
            if report.freed.bytes > 0 {
                crate::party::dress::uncork(cx);
            }
            announce(this, report, cx);
            this.cleanup.scan = None;
            cx.notify();
        });
    })
    .detach();
}

/// The file stayed because this app has it open.
fn in_use_here(file: &Skipped) -> bool {
    matches!(&file.reason, SkipReason::InUse { by }
        if by.iter().any(|name| name.contains("AFLA TWEAKS")))
}

/// Shows on the bar the item the resident is on, until the request ends.
fn follow(
    long: crate::resident_link::Long,
    cx: &mut Context<AflaApp>,
) -> futures::channel::oneshot::Receiver<Result<serde_json::Value, TweakError>> {
    let crate::resident_link::Long {
        answer,
        mut progress,
    } = long;
    cx.spawn(async move |this, cx| {
        while let Some(item) = futures::StreamExt::next(&mut progress).await {
            let _ = this.update(cx, |this, cx| {
                this.cleanup.working_on = Some(item);
                cx.notify();
            });
        }
    })
    .detach();
    answer
}

/// Why the resident did not do what was asked.
fn error_text(error: TweakError) -> String {
    match error {
        TweakError::NoResident => "no resident with the administrator".to_string(),
        TweakError::ProtectionOff => "System Protection is off".to_string(),
        TweakError::Busy => "a repair is running".to_string(),
        TweakError::Failed(detail) => detail,
    }
}

/// The resident did not clean: one line of the report says why.
fn failure(error: TweakError) -> Skipped {
    Skipped {
        item: String::new(),
        path: "Windows".into(),
        bytes: 0,
        reason: SkipReason::Other {
            message: error_text(error),
        },
    }
}

/// Removes the picked phantom devices in the resident, then lists them again.
fn remove_devices(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.cleanup.confirm_devices = false;
    let ids: Vec<String> = app.cleanup.picked.iter().cloned().collect();
    if ids.is_empty() {
        cx.notify();
        return;
    }
    app.cleanup.busy = true;
    app.cleanup.cleaning = true;
    cx.notify();
    let answer = follow(crate::resident_link::remove_devices(cx, ids), cx);
    cx.spawn(async move |this, cx| {
        let result = answer.await.unwrap_or(Err(TweakError::NoResident));
        let _ = this.update(cx, |this, cx| {
            this.cleanup.busy = false;
            this.cleanup.cleaning = false;
            this.cleanup.working_on = None;
            this.cleanup.picked.clear();
            let tr = crate::i18n::tr(cx);
            match result {
                Ok(reply) => {
                    let removed = reply["removed"].as_u64().unwrap_or(0);
                    let failed: Vec<&str> = reply["failed"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|line| line.as_str())
                        .collect();
                    let mut text = tr.devices_done.replace("{n}", &removed.to_string());
                    if reply["restore_point"].as_bool() == Some(false) {
                        text.push_str(&format!(" ({})", tr.devices_no_point));
                    }
                    if !failed.is_empty() {
                        text.push_str(&format!("; {}: {}", tr.devices_failed, failed.join("; ")));
                    }
                    settings_store::set_notice_in(cx, LogTag::Windows, text, failed.is_empty());
                }
                Err(error) => {
                    settings_store::set_failure_in(cx, LogTag::Windows, error_text(error));
                }
            }
            // Listed again, with the sizes.
            this.cleanup.scan = None;
            cx.notify();
        });
    })
    .detach();
}

/// The phantom devices by type: a type opens to show its devices; a tick
/// picks one device or a whole type. Nothing is picked at first.
fn devices_card(app: &AflaApp, ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let busy = app.cleanup.busy;
    let mut card = card(&p).gap_3().child(
        // Like the other groups: the title, and how many were found.
        headline(IconName::Usb, tr.devices_title, tr.devices_desc, &p).children(
            app.cleanup
                .devices
                .as_ref()
                .map(|devices| badge(devices.len().to_string(), Tone::Neutral, &p)),
        ),
    );
    let Some(devices) = &app.cleanup.devices else {
        return card.child(status_line(IconName::Usb, tr.cleanup_counting, &p));
    };
    if devices.is_empty() {
        return card.child(status_line(IconName::Usb, tr.devices_none, &p));
    }
    let picked = &app.cleanup.picked;
    // At most `AT_ONCE` per removal: once full, only ticks can be taken off.
    let full = picked.len() >= AT_ONCE;
    let mut rows = v_flex().gap_3();
    for (n, group) in devices.chunk_by(|a, b| a.class == b.class).enumerate() {
        let class = group[0].class.clone();
        let ids: Vec<String> = group.iter().map(|device| device.id.clone()).collect();
        let all = ids.iter().all(|id| picked.contains(id));
        let open = app.cleanup.open.contains(&class);
        let shut = full && !all;
        let pick = div()
            .id(ElementId::Name(format!("devices-pick-{class}").into()))
            .child(check_box(all, &p))
            .when(shut, |pick| pick.opacity(0.4))
            // Busy, a click on the tick still does not open or close the type.
            .on_click(|_: &ClickEvent, _, cx| cx.stop_propagation())
            .when(!busy && !shut, |pick| {
                pick.cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.cleanup.confirm_devices = false;
                        let picked = &mut this.cleanup.picked;
                        if all {
                            ids.iter().for_each(|id| {
                                picked.remove(id);
                            });
                        } else {
                            // The type's devices, up to the limit.
                            for id in &ids {
                                if picked.len() >= AT_ONCE {
                                    break;
                                }
                                picked.insert(id.clone());
                            }
                        }
                        cx.notify();
                    }))
            });
        let class_key = class.clone();
        rows = rows.child(
            h_flex()
                .id(ElementId::Name(format!("devices-class-{class_key}").into()))
                .gap_3()
                .items_center()
                .when(n > 0, |row| row.pt_3().border_t_1().border_color(p.border))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let open = &mut this.cleanup.open;
                    if !open.remove(&class_key) {
                        open.insert(class_key.clone());
                    }
                    cx.notify();
                }))
                .child(pick)
                .child(
                    Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .size(size_px(14.))
                    .text_color(p.dim),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .text_color(p.text)
                        // Windows doesn't say what some are.
                        .child(match class.is_empty() {
                            true => crate::i18n::graphics::OTHER_DEVICES[tr.at()].into(),
                            false => class,
                        }),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(group.len().to_string()),
                ),
        );
        if !open {
            continue;
        }
        for device in group {
            let on = picked.contains(&device.id);
            let shut = full && !on;
            let id = device.id.clone();
            rows = rows.child(
                h_flex()
                    .id(ElementId::Name(format!("devices-{}", device.id).into()))
                    .pl(size_px(30.))
                    .gap_3()
                    .items_center()
                    .when(shut, |row| row.opacity(0.4))
                    .when(!busy && !shut, |row| {
                        row.cursor_pointer().on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.cleanup.confirm_devices = false;
                                let picked = &mut this.cleanup.picked;
                                if !picked.remove(&id) {
                                    picked.insert(id.clone());
                                }
                                cx.notify();
                            },
                        ))
                    })
                    .child(check_box(on, &p))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(p.text)
                                    .child(device.name.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.dim)
                                    .truncate()
                                    .child(device.id.clone()),
                            ),
                    ),
            );
        }
    }
    card = card.child(rows);
    let count = picked.len();
    if count == 0 || busy {
        return card;
    }
    let mut actions = h_flex()
        .gap_3()
        .items_center()
        .flex_wrap()
        .pt_3()
        .border_t_1()
        .border_color(p.border);
    if app.cleanup.confirm_devices {
        actions = actions
            .child(
                div()
                    .flex_1()
                    .min_w(size_px(200.))
                    .text_sm()
                    .text_color(p.text)
                    .child(tr.devices_confirm.replace("{n}", &count.to_string())),
            )
            .child(button(
                "devices-cancel",
                tr.cleanup_cancel,
                None,
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.cleanup.confirm_devices = false;
                    cx.notify();
                }),
                ui,
                cx,
            ))
            .child(button(
                "devices-remove-now",
                tr.devices_remove,
                Some(IconName::Trash),
                ButtonKind::Danger,
                cx.listener(|this, _: &ClickEvent, _, cx| remove_devices(this, cx)),
                ui,
                cx,
            ));
    } else {
        actions = actions
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(tr.devices_picked.replace("{n}", &count.to_string())),
            )
            .child(button(
                "devices-remove",
                tr.devices_remove,
                Some(IconName::Trash),
                ButtonKind::Danger,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.cleanup.confirm_devices = true;
                    cx.notify();
                }),
                ui,
                cx,
            ));
    }
    card.child(actions)
}

/// Starts the copy that cleans what the app was using, then closes the app:
/// the copy opens it again with the result.
fn close_and_clean(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let own = std::mem::take(&mut app.cleanup.left);
    let started = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .arg(CLEANUP_ARG)
            .arg(std::process::id().to_string())
            .args(own.iter().map(|item| item.key()))
            .spawn()
    });
    match started {
        Ok(_) => cx.quit(),
        Err(error) => {
            app.cleanup.left = own;
            settings_store::set_failure_in(cx, LogTag::Windows, error);
            cx.notify();
        }
    }
}

/// "Some files are the app's own": the button that starts it again.
fn own_files_card(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    card(&p).child(
        headline(
            IconName::RotateCcw,
            tr.cleanup_own_title,
            tr.cleanup_own_text,
            &p,
        )
        .child(button(
            "cleanup-own",
            tr.cleanup_own_go,
            Some(IconName::RotateCcw),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, _, cx| close_and_clean(this, cx)),
            ui,
            cx,
        )),
    )
}

/// A skipped file's reason, in words.
fn reason_text(reason: &SkipReason, tr: &Tr) -> String {
    match reason {
        SkipReason::InUse { by } if by.is_empty() => tr.cleanup_reason_in_use.to_string(),
        SkipReason::InUse { by } => format!("{} {}", tr.cleanup_reason_in_use_by, by.join(", ")),
        SkipReason::Denied => tr.cleanup_reason_denied.to_string(),
        SkipReason::Other { message } => message.clone(),
    }
}

pub fn name(item: CleanupItem, tr: &Tr) -> (&'static str, &'static str, IconName) {
    match item {
        CleanupItem::UserTemp => (tr.cleanup_temp, tr.cleanup_temp_desc, IconName::FileText),
        CleanupItem::Thumbnails => (
            tr.cleanup_thumbs,
            tr.cleanup_thumbs_desc,
            IconName::LayoutGrid,
        ),
        CleanupItem::RecycleBin => (tr.cleanup_bin, tr.cleanup_bin_desc, IconName::Trash),
        CleanupItem::RecentFiles => (tr.cleanup_recent, tr.cleanup_recent_desc, IconName::Clock),
        CleanupItem::ActivityHistory => (
            tr.cleanup_activity,
            tr.cleanup_activity_desc,
            IconName::Timeline,
        ),
        CleanupItem::UserErrorReports => (
            tr.cleanup_user_reports,
            tr.cleanup_user_reports_desc,
            IconName::CircleAlert,
        ),
        CleanupItem::ShaderCache => (
            tr.cleanup_shaders,
            tr.cleanup_shaders_desc,
            IconName::Gamepad2,
        ),
        CleanupItem::WindowsTemp => (
            tr.cleanup_windows_temp,
            tr.cleanup_windows_temp_desc,
            IconName::FolderOpen,
        ),
        CleanupItem::UpdateCache => (
            tr.cleanup_update,
            tr.cleanup_update_desc,
            IconName::Download,
        ),
        CleanupItem::DeliveryCache => (
            tr.cleanup_delivery,
            tr.cleanup_delivery_desc,
            IconName::Share2,
        ),
        CleanupItem::ErrorReports => (
            tr.cleanup_reports,
            tr.cleanup_reports_desc,
            IconName::ShieldAlert,
        ),
        CleanupItem::DnsCache => (tr.cleanup_dns, tr.cleanup_dns_desc, IconName::Globe),
    }
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let stale = app.cleanup.scan.is_none()
        || app.cleanup.mode != Some(s.mode)
        || (s.mode == UiMode::Pro && !app.cleanup.resident && crate::resident_link::ready(cx));
    if stale && !app.cleanup.busy {
        scan(app, s.mode, cx);
    }
    let p = ui.p;
    let info = Page::Cleaner.info(s.language, s.mode);
    let busy = app.cleanup.busy;
    let found = app.cleanup.scan;
    let pro = s.mode == UiMode::Pro;
    let mut total = 0;
    let mut found_total = 0;
    let mut ticked = 0;
    let mut items = 0;

    // The account's items, then Windows' (Pro), each with what its ticked
    // items free.
    let mut groups: [Vec<AnyElement>; 2] = [Vec::new(), Vec::new()];
    let mut subtotals = [0u64; 2];
    for item in shown(s.mode) {
        let group = usize::from(item.needs_admin());
        let index = groups[group].len();
        let on = s.cleanup.has(item);
        let sweep = found.map(|all| all[item.index()]);
        let free = sweep.flatten().map_or(0, |sweep| sweep.free.bytes);
        items += 1;
        found_total += free;
        if on {
            total += free;
            subtotals[group] += free;
            ticked += 1;
        }
        groups[group].push(item_row(item, on, sweep, index, busy, tr, &p, cx));
    }
    let bar = summary_bar(
        app,
        Summary {
            total,
            found: found_total,
            ticked,
            items,
        },
        s,
        ui,
        tr,
        cx,
    );
    let mut blocks = Vec::new();
    if !app.cleanup.left.is_empty() && !busy {
        blocks.push(own_files_card(ui, tr, cx).into_any_element());
    }
    if let Some(report) = &app.cleanup.report {
        blocks.push(report_card(app, report, ui, tr, cx).into_any_element());
    }
    let [own, windows] = groups;
    // A group's title and what its ticked items free. In Base the page has
    // one group: the bar above already says its total.
    let header = |icon: IconName, title: &'static str, subtotal: u64| {
        headline(icon, title, "", &p).child(badge(
            bytes(subtotal),
            if subtotal > 0 {
                Tone::Accent
            } else {
                Tone::Neutral
            },
            &p,
        ))
    };
    blocks.push(
        card(&p)
            .gap_3()
            .when(pro, |card| {
                card.child(header(IconName::User, tr.cleanup_group_user, subtotals[0]))
            })
            .child(v_flex().gap_3().children(own))
            .into_any_element(),
    );
    if pro {
        blocks.push(
            card(&p)
                .gap_3()
                .child(header(
                    IconName::AppWindow,
                    tr.cleanup_group_windows,
                    subtotals[1],
                ))
                .child(v_flex().gap_3().children(windows))
                .into_any_element(),
        );
        blocks.push(devices_card(app, ui, tr, cx).into_any_element());
    }
    page_with_sticky(
        "cleanup",
        Some(PAGE_MAX_WIDTH),
        page_header(info.title, tr.cleanup_subtitle, &p).into_any_element(),
        bar.into_any_element(),
        blocks,
        &ui.scroll,
        &p,
        cx,
    )
}

/// What the bar at the top counts.
struct Summary {
    /// Bytes the ticked items free.
    total: u64,
    /// Bytes every shown item could free.
    found: u64,
    ticked: usize,
    items: usize,
}

/// The bar that stays at the top while the page scrolls: what the ticked
/// items free out of all that was found (the Home counter's look), and the
/// actions. "Clean" turns it into the confirmation.
fn summary_bar(
    app: &AflaApp,
    sum: Summary,
    s: Settings,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let busy = app.cleanup.busy;
    let value = if app.cleanup.cleaning {
        tr.cleanup_working.to_string()
    } else if busy {
        tr.cleanup_counting.to_string()
    } else {
        bytes(sum.total)
    };
    let number = h_flex()
        .items_baseline()
        .gap_1()
        .child(
            div()
                .font_family(MONO)
                .text_size(text_px(22.))
                .line_height(text_px(24.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .child(value),
        )
        .when(!busy, |number| {
            number.child(
                div()
                    .font_family(MONO)
                    .text_size(text_px(14.))
                    .text_color(p.muted)
                    .child(format!("/ {}", bytes(sum.found))),
            )
        });
    let detail = if app.cleanup.confirm {
        let lost = crate::schedule::file(cx).keep_lost;
        div()
            .text_sm()
            .text_color(p.text)
            .children(lost.then(|| {
                div()
                    .text_color(p.danger_text)
                    .child(crate::i18n::settings::KEEP_LOST[tr.at()])
            }))
            .child(tr.cleanup_confirm)
    } else if let Some(now) = app
        .cleanup
        .working_on
        .as_deref()
        .filter(|_| app.cleanup.cleaning)
    {
        // The item the resident is on, from its beats.
        let item = match CleanupItem::from_key(now) {
            Some(item) => name(item, tr).0,
            None if now == "devices" => tr.devices_title,
            None => "",
        };
        div().text_xs().text_color(p.dim).child(item)
    } else {
        div().text_xs().text_color(p.dim).child(
            tr.cleanup_picked
                .replace("{n}", &sum.ticked.to_string())
                .replace("{all}", &sum.items.to_string()),
        )
    };
    let mut actions = h_flex().gap_2().items_center().flex_shrink_0();
    if app.cleanup.confirm {
        actions = actions
            .child(button(
                "cleanup-cancel",
                tr.cleanup_cancel,
                None,
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.cleanup.confirm = false;
                    cx.notify();
                }),
                ui,
                cx,
            ))
            .child(button(
                "cleanup-delete",
                tr.cleanup_delete,
                Some(IconName::Trash),
                ButtonKind::Danger,
                cx.listener(move |this, _: &ClickEvent, _, cx| run(this, s, cx)),
                ui,
                cx,
            ));
    } else {
        actions = actions
            .child(crate::page_options::opener(
                crate::page_options::PageOptions::Cleanup,
                ui,
                tr,
                cx,
            ))
            .child(button(
                "cleanup-rescan",
                tr.cleanup_rescan,
                Some(IconName::RefreshCw),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| scan(this, s.mode, cx)),
                ui,
                cx,
            ))
            .when(!busy && sum.ticked > 0, |actions| {
                actions.child(button(
                    "cleanup-clean",
                    tr.cleanup_clean,
                    Some(IconName::BrushCleaning),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.cleanup.confirm = true;
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
            });
    }
    let most = app.cleanup.most.get().max(sum.found);
    app.cleanup.most.set(most);
    let glass = p.party.then(|| {
        // Against the most there was: what is left after a cleanup is little.
        let full = match app.cleanup.pouring {
            false if most > 0 => sum.total as f32 / most as f32,
            _ => 0.,
        };
        let what = live::What::Glass(full, app.cleanup.pouring);
        let [wide, high] = live::GLASS;
        div()
            .relative()
            .flex_shrink_0()
            .w(size_px(wide * 0.72))
            .h(size_px(high * 0.72))
            .child(live::mark(what))
    });
    let percent = if sum.found > 0 && !busy {
        sum.total as f32 * 100. / sum.found as f32
    } else {
        0.
    };
    card(&p)
        .gap_3()
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .flex_wrap()
                .children(glass)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(size_px(220.))
                        .gap_1()
                        .child(eyebrow(tr.cleanup_total, &p))
                        .child(number)
                        .child(detail),
                )
                .child(actions),
        )
        .child(usage_bar(percent, p.accent, 4., &p))
}

/// Everything about an item, opened from its name.
fn item_detail(item: CleanupItem, tr: &'static Tr) -> details::Detail {
    let (title, short, _) = name(item, tr);
    let at = tr.at();
    details::Detail {
        title: title.into(),
        short: short.into(),
        more: full::cleanup(item)[at].into(),
        facts: (item != CleanupItem::DnsCache)
            .then(|| (IconName::Info, full::KNOW[at], full::BIN_LAST[at].into()))
            .into_iter()
            .collect(),
        writes: None,
    }
}

/// One item: tick, icon, name and what it does, and how much it frees.
#[allow(clippy::too_many_arguments)]
fn item_row(
    item: CleanupItem,
    on: bool,
    sweep: Option<Option<Sweep>>,
    index: usize,
    busy: bool,
    tr: &'static Tr,
    p: &Palette,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let (title, desc, icon) = name(item, tr);
    let size = match sweep {
        None => tr.cleanup_counting.to_string(),
        Some(None) => tr.cleanup_unknown.to_string(),
        Some(Some(_)) if !item.has_size() => tr.cleanup_no_size.to_string(),
        Some(Some(sweep)) => bytes(sweep.free.bytes),
    };
    let in_use = sweep
        .flatten()
        .filter(|sweep| sweep.held.files > 0)
        .map(|sweep| format!("{} {}", sweep.held.files, tr.cleanup_in_use));
    h_flex()
        .id(ElementId::Name(format!("cleanup-{}", item.key()).into()))
        .gap_4()
        .items_center()
        .when(index > 0, |row| {
            row.pt_3().border_t_1().border_color(p.border)
        })
        .when(!busy, |row| {
            row.cursor_pointer()
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    settings_store::save_view(cx, |s| s.cleanup.toggle(item));
                }))
        })
        .child(check_box(on, p))
        .child(icon_badge(icon, if on { p.accent } else { p.dim }, 34., p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().text_sm().text_color(p.text).child(details::title(
                    title,
                    move |_| Some(item_detail(item, tr)),
                    p,
                )))
                .child(div().text_xs().text_color(p.dim).child(desc)),
        )
        .child(
            v_flex()
                .items_end()
                .flex_shrink_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(size),
                )
                .children(in_use.map(|text| div().text_xs().text_color(p.dim).child(text))),
        )
        .into_any_element()
}

/// What the last cleanup freed, and each file it left with the reason.
fn report_card(
    app: &AflaApp,
    report: &CleanupReport,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = &ui.p;
    let at = tr.at();
    let mut list = v_flex().gap_2().pr_4();
    for file in report.skipped.iter().take(SHOWN_SKIPPED) {
        list = list.child(
            v_flex()
                .pt_2()
                .border_t_1()
                .border_color(p.border)
                .child(div().text_xs().text_color(p.text).child(file.path.clone()))
                .child(div().text_xs().text_color(p.dim).child(format!(
                    "{} · {}",
                    bytes(file.bytes),
                    reason_text(&file.reason, tr)
                ))),
        );
    }
    if report.skipped.len() > SHOWN_SKIPPED {
        list = list.child(
            div().text_xs().text_color(p.dim).child(
                tr.cleanup_more
                    .replace("{n}", &(report.skipped.len() - SHOWN_SKIPPED).to_string()),
            ),
        );
    }
    let left = report.skipped_tally();
    let scroll = &app.cleanup.left_scroll;
    let list = div().max_h(size_px(SKIPPED_HEIGHT)).child(scroll_frame(
        "cleanup-left",
        div()
            .id("cleanup-left")
            .max_h(size_px(SKIPPED_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(scroll)
            .child(list),
        scroll,
    ));
    let on = app.cleanup.at_start;
    let again = report.left_in_use().map(|_| {
        h_flex()
            .gap_4()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(body_text(if on { LEFT_SET[at] } else { LEFT_WHY[at] }, p)),
            )
            .child(button(
                "cleanup-at-start",
                if on { tr.cleanup_cancel } else { LEFT_GO[at] },
                (!on).then_some(IconName::RotateCcw),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| set_at_start(this, !on, cx)),
                ui,
                cx,
            ))
    });
    card(p)
        .gap_3()
        .child(headline(
            IconName::CircleCheck,
            tr.cleanup_report_title,
            format!(
                "{} {} ({} {})",
                tr.cleanup_freed,
                bytes(report.freed.bytes),
                report.freed.files,
                tr.cleanup_files
            ),
            p,
        ))
        .when(!report.skipped.is_empty(), |card| {
            card.child(body_text(
                format!(
                    "{} {} ({} {})",
                    tr.cleanup_left,
                    bytes(left.bytes),
                    left.files,
                    tr.cleanup_files
                ),
                p,
            ))
            .children(again)
            .child(list)
        })
}
