//! The cleanup that starts by itself, and the folders no cleanup touches
//! (Cleanup › Automatic cleanup; see `afla_core::schedule::CleanupPlan`).
//!
//! Windows starts a copy of the app without a window (`ARG`) at the chosen
//! time, open or closed the app is. It cleans the account's items itself and
//! asks the resident for Windows' ones, then leaves its result in
//! `cleanup-auto.json`: the window takes it at the next look.

use std::time::Duration;

use afla_core::cleanup::{CleanupItem, CleanupReport, CleanupRules, LeftFiles};
use afla_core::format::bytes;
use afla_core::log::LogTag;
use afla_core::notifications::NotificationKind;
use afla_core::schedule::{CleanupDone, CleanupEvery, CleanupPlan, ScheduleFile, task_xml};
use afla_core::settings::{Settings, UiMode};
use afla_system::resident::{self, serde_json};
use afla_system::schedule::CLEANUP_TASK;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::{Tr, settings as text};
use crate::programs_bar::clock;
use crate::schedule::{file, local_offset, now, touches_windows, update_file};
use crate::settings_page::{row, section};
use crate::settings_store::{self, data_dir, notice};
use crate::switch::switch;
use crate::widgets::{
    ButtonKind, Ui, body_text, button, check_box, icon_button, notice_banner, size_px, small_button,
};

/// Starts the cleanup without a window.
pub const ARG: &str = "--cleanup-scheduled";
/// Tries again, without a window, the files a cleanup left in use.
pub const LEFT_ARG: &str = "--cleanup-left";
/// How long the second try waits for the resident, which starts with Windows
/// too.
const RESIDENT_WITHIN: Duration = Duration::from_secs(60);
/// More folders than anyone picks by hand, and few enough for one request.
pub const KEEP_MAX: usize = 30;

fn result_path() -> Option<std::path::PathBuf> {
    data_dir().map(|dir| dir.join("cleanup-auto.json"))
}

fn left_path() -> Option<std::path::PathBuf> {
    data_dir().map(|dir| dir.join("cleanup-left.json"))
}

/// Tries `left` again at the next sign-in, or forgets it (`None`).
pub fn try_at_start(left: Option<&LeftFiles>) -> Result<(), String> {
    let path = left_path().ok_or("no data folder")?;
    let command = match left {
        Some(left) => {
            let text = serde_json::to_string(left).map_err(|error| error.to_string())?;
            settings_store::write(&path, &text).map_err(|error| error.to_string())?;
            let exe = std::env::current_exe().map_err(|error| error.to_string())?;
            Some(format!("\"{}\" {LEFT_ARG}", exe.display()))
        }
        None => {
            let _ = std::fs::remove_file(&path);
            None
        }
    };
    if !touches_windows() {
        return Ok(());
    }
    afla_system::schedule::set_once(command.as_deref())
}

/// The copy Windows starts once, at sign-in: no window. Returns the exit code.
pub fn run_left() -> i32 {
    let left = settings_store::read(left_path())
        .and_then(|text| serde_json::from_str::<LeftFiles>(&text).ok());
    if let Some(path) = left_path() {
        let _ = std::fs::remove_file(path);
    }
    let file = crate::schedule::read_file();
    // The folders not to touch can't be read: nothing is deleted.
    let Some(left) = left.filter(|left| !left.files.is_empty() && !file.keep_lost) else {
        return 0;
    };
    let rules = CleanupRules {
        only: left.files,
        ..rules(&file, false)
    };
    let items = left
        .items
        .iter()
        .filter_map(|key| CleanupItem::from_key(key))
        .partition(|item| item.needs_admin());
    clean(items, &rules, true)
}

/// What a cleanup leaves alone: the user's folders, and what is recent when it
/// starts by itself.
pub fn rules(file: &ScheduleFile, by_itself: bool) -> CleanupRules {
    CleanupRules {
        keep: file.cleanup_keep.clone(),
        spare_recent: by_itself,
        ..Default::default()
    }
}

/// The items of the plan that this mode can clean.
fn chosen(plan: &CleanupPlan, mode: UiMode) -> (Vec<CleanupItem>, Vec<CleanupItem>) {
    CleanupItem::ALL
        .into_iter()
        .filter(|item| plan.items.has(*item) && (!item.needs_admin() || mode == UiMode::Pro))
        .partition(|item| item.needs_admin())
}

/// The copy Windows starts at the chosen time: no window. Returns the exit
/// code.
pub fn run() -> i32 {
    let Some(dir) = data_dir() else {
        return 1;
    };
    let settings = crate::read_settings_capped(&dir.join("settings.json"));
    let file = crate::schedule::read_file();
    if !file.cleanup.enabled {
        return 0;
    }
    let items = chosen(&file.cleanup, settings.mode);
    clean(items, &rules(&file, true), false)
}

/// Cleans the items, those with the administrator in the resident, and leaves
/// the result for the window. Returns the exit code.
fn clean(
    (admin, own): (Vec<CleanupItem>, Vec<CleanupItem>),
    rules: &CleanupRules,
    second_try: bool,
) -> i32 {
    let Some(dir) = data_dir() else {
        return 1;
    };
    let settings = crate::read_settings_capped(&dir.join("settings.json"));
    settings_store::use_formats(&settings);
    let mut report = CleanupReport::default();
    for item in own {
        afla_system::cleanup::run(item, rules, &mut report);
    }
    let mut no_admin = false;
    if !admin.is_empty() {
        let mut answer = ask_resident(&admin, rules);
        let until = std::time::Instant::now() + RESIDENT_WITHIN;
        while second_try && answer.is_none() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_secs(2));
            answer = ask_resident(&admin, rules);
        }
        match answer {
            Some(more) => {
                report.freed.files += more.freed.files;
                report.freed.bytes += more.freed.bytes;
                report.skipped.extend(more.skipped);
            }
            None => no_admin = true,
        }
    }
    let done = CleanupDone {
        at: settings_store::now_unix(),
        freed: report.freed,
        left: report.skipped.len() as u64,
        no_admin,
        second_try,
    };
    let saved = result_path()
        .zip(serde_json::to_string(&done).ok())
        .is_some_and(|(path, text)| settings_store::write(&path, &text).is_ok());
    if settings.notify.windows && settings.notify.cleanup {
        let at = settings.language as usize;
        crate::schedule::show_notice(
            Some(&dir.join("notification-icon.png")),
            title(&done, at),
            &summary(&done, at),
            settings.notify.sound,
        );
    }
    i32::from(!saved)
}

/// Windows' items, cleaned by the resident already running with the
/// administrator; `None` without one. It is never started from here: at that
/// time nobody may be there to answer Windows' request.
fn ask_resident(items: &[CleanupItem], rules: &CleanupRules) -> Option<CleanupReport> {
    let sid = resident::current_sid().ok()?;
    let (mut client, hello) = resident::find(&sid).ok()??;
    if !hello.admin {
        return None;
    }
    let keys: Vec<&str> = items.iter().map(|item| item.key()).collect();
    let fields = serde_json::json!({ "items": keys, "rules": rules });
    let answer = client.request_with("cleanup_run", fields).ok()?;
    serde_json::from_value(answer["report"].clone()).ok()
}

fn title(done: &CleanupDone, at: usize) -> &'static str {
    if done.second_try {
        text::LEFT_DONE[at]
    } else {
        text::CLEAN_DONE[at]
    }
}

/// "1,2 GB liberati (340 file)", and what it could not do.
fn summary(done: &CleanupDone, at: usize) -> String {
    let mut said = text::CLEAN_FREED[at]
        .replace("{size}", &bytes(done.freed.bytes))
        .replace("{count}", &done.freed.files.to_string());
    if done.no_admin {
        said.push(' ');
        said.push_str(text::CLEAN_NO_ADMIN[at]);
    }
    if done.second_try && done.left > 0 {
        said.push(' ');
        said.push_str(&text::LEFT_STILL[at].replace("{count}", &done.left.to_string()));
    }
    said
}

/// The result left by a cleanup that ran by itself: it goes in the log, in the
/// notifications and in Settings, once.
pub fn take_result(cx: &mut App) {
    let Some(path) = result_path().filter(|path| path.exists()) else {
        return;
    };
    let done = settings_store::read(Some(path.clone()))
        .and_then(|text| serde_json::from_str::<CleanupDone>(&text).ok());
    let _ = std::fs::remove_file(path);
    let Some(done) = done else {
        return;
    };
    let at = crate::i18n::at(cx);
    crate::logs::info(
        cx,
        LogTag::Windows,
        format!("{}: {}", title(&done, at), summary(&done, at)),
    );
    if settings_store::settings(cx).notify.cleanup {
        crate::notifications::push(
            cx,
            NotificationKind::CleanupDone {
                freed_bytes: done.freed.bytes,
                files: done.freed.files,
            },
        );
    }
    if !done.second_try {
        update_file(cx, |file| file.cleanup.last = Some(done));
    }
}

/// Makes Windows' task match the plan.
pub fn sync_task(cx: &mut App) {
    if !touches_windows() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let when = file(cx).cleanup.when();
    let (now, offset, at) = (now(), local_offset(), crate::i18n::at(cx));
    let work = cx.background_executor().spawn(async move {
        use afla_system::schedule::{delete_task, set_task};
        let Some(when) = when else {
            delete_task(CLEANUP_TASK);
            return Ok(());
        };
        let exe = exe.to_string_lossy();
        set_task(
            CLEANUP_TASK,
            &task_xml(when, now, offset, &exe, ARG, text::CLEAN_AUTO[at]),
        )
    });
    cx.spawn(async move |cx| {
        if let Err(error) = work.await {
            cx.update(|cx| {
                let said = crate::i18n::tr(cx)
                    .sched_task_failed
                    .replace("{error}", &error);
                settings_store::set_notice(cx, said, false);
            });
        }
    })
    .detach();
}

/// Changes the plan. Windows' task follows a moment later, so a time reached
/// with ten clicks is written once.
fn change(app: &mut AflaApp, edit: impl FnOnce(&mut CleanupPlan), cx: &mut Context<AflaApp>) {
    update_file(cx, |file| {
        edit(&mut file.cleanup);
        file.cleanup = file.cleanup.sanitized();
    });
    app.settings_state.cleanup_sync = Some(cx.spawn(async move |_, cx| {
        cx.background_executor()
            .timer(Duration::from_millis(700))
            .await;
        cx.update(sync_task);
    }));
    cx.notify();
}

/// The page's two parts: when and what, and the folders to leave alone.
pub fn sections(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> [Div; 2] {
    let at = s.language as usize;
    let p = ui.p;
    let plan = file(cx).cleanup;
    let on = switch(
        "cleanup-auto",
        plan.enabled,
        |this, _, cx| change(this, |plan| plan.enabled = !plan.enabled, cx),
        ui,
        cx,
    );
    let auto = section(text::CLEAN_AUTO[at], &p)
        .child(row(text::CLEAN_ON[at], text::CLEAN_ON_TEXT[at], on, &p))
        .when(plan.enabled, |part| {
            part.child(row(
                text::CLEAN_WHEN[at],
                "",
                every_buttons(plan, ui, at, cx),
                &p,
            ))
            .child(day_row(plan, ui, tr, at, cx))
            .child(row(
                text::CLEAN_TIME[at],
                text::CLEAN_TIME_TEXT[at],
                stepper(
                    "cleanup-time",
                    clock(plan.minutes),
                    [tr.sched_earlier, tr.sched_later],
                    |plan, up| {
                        let by = if up { 30 } else { -30 };
                        plan.minutes = (i32::from(plan.minutes) + by).rem_euclid(1440) as u16;
                    },
                    ui,
                    cx,
                ),
                &p,
            ))
            .child(items(plan, tr, s, ui, cx))
        })
        .children(plan.last.map(|last| {
            let day = chrono::DateTime::from_timestamp(last.at as i64, 0)
                .map(|time| {
                    time.with_timezone(&chrono::Local)
                        .format("%d/%m/%Y %H:%M")
                        .to_string()
                })
                .unwrap_or_default();
            body_text(
                format!("{} {day}: {}", text::CLEAN_LAST[at], summary(&last, at)),
                &p,
            )
        }))
        .children(notice_banner(notice(cx), &p));
    [auto, kept(ui, at, cx)]
}

fn every_buttons(plan: CleanupPlan, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    h_flex().gap_1().children(
        [CleanupEvery::Week, CleanupEvery::Month]
            .into_iter()
            .zip(text::CLEAN_EVERY)
            .map(|(every, name)| {
                small_button(
                    if every == CleanupEvery::Week {
                        "cleanup-week"
                    } else {
                        "cleanup-month"
                    },
                    name[at],
                    None,
                    ButtonKind::Choice(plan.every == every),
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        change(this, |plan| plan.every = every, cx)
                    }),
                    ui,
                    cx,
                )
            }),
    )
}

fn day_row(
    plan: CleanupPlan,
    ui: &Ui,
    tr: &'static Tr,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let control = match plan.every {
        CleanupEvery::Week => h_flex().gap_1().flex_wrap().children((0..7u8).map(|day| {
            small_button(
                format!("cleanup-day-{day}"),
                tr.weekdays[usize::from(day)],
                None,
                ButtonKind::Choice(plan.weekday == day),
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    change(this, |plan| plan.weekday = day, cx)
                }),
                ui,
                cx,
            )
        })),
        CleanupEvery::Month => stepper(
            "cleanup-month-day",
            plan.day.to_string(),
            text::CLEAN_DAY_STEPS.map(|name| name[at]),
            |plan, up| {
                let days = CleanupPlan::LAST_DAY;
                plan.day = if up {
                    plan.day % days + 1
                } else {
                    (plan.day + days - 2) % days + 1
                };
            },
            ui,
            cx,
        ),
    };
    row(text::CLEAN_DAY[at], "", control, &ui.p)
}

/// A value between "less" and "more".
fn stepper(
    key: &'static str,
    value: String,
    names: [&'static str; 2],
    step: fn(&mut CleanupPlan, bool),
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let mut side = |up: bool, icon: IconName| {
        icon_button(
            format!("{key}-{up}"),
            icon,
            names[usize::from(up)],
            30.,
            p.surface,
            Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                change(this, |plan| step(plan, up), cx)
            }))),
            ui,
            cx,
        )
    };
    let (less, more) = (side(false, IconName::Minus), side(true, IconName::Plus));
    h_flex()
        .gap_2()
        .items_center()
        .child(less)
        .child(
            div()
                .w(size_px(64.))
                .text_center()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(value),
        )
        .child(more)
}

/// What it cleans: a tick for each item this mode has.
fn items(
    plan: CleanupPlan,
    tr: &'static Tr,
    s: Settings,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Div {
    let at = s.language as usize;
    let p = ui.p;
    let pro = s.mode == UiMode::Pro;
    let ticks = CleanupItem::ALL
        .into_iter()
        .filter(|item| pro || !item.needs_admin())
        .map(|item| {
            let on = plan.items.has(item);
            h_flex()
                .id(ElementId::Name(
                    format!("cleanup-auto-{}", item.key()).into(),
                ))
                .role(Role::CheckBox)
                .w(size_px(290.))
                .gap_3()
                .items_center()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    change(this, |plan| plan.items.toggle(item), cx)
                }))
                .child(check_box(on, &p))
                .child(
                    div()
                        .text_sm()
                        .text_color(if on { p.text } else { p.muted })
                        .child(crate::cleanup_page::name(item, tr).0),
                )
        })
        .collect::<Vec<_>>();
    let admin = plan_has_admin(&plan) && pro;
    row(text::CLEAN_WHAT[at], text::CLEAN_WHAT_TEXT[at], div(), &p)
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .gap_x_4()
                .gap_y_3()
                .children(ticks),
        )
        .when(admin, |part| {
            part.child(body_text(text::CLEAN_ADMIN_NOTE[at], &p))
        })
}

fn plan_has_admin(plan: &CleanupPlan) -> bool {
    CleanupItem::ALL
        .into_iter()
        .any(|item| item.needs_admin() && plan.items.has(item))
}

/// The folders no cleanup touches.
fn kept(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let folders = file(cx).cleanup_keep.clone();
    let full = folders.len() >= KEEP_MAX;
    let list = folders
        .iter()
        .enumerate()
        .map(|(index, folder)| {
            let gone = folder.clone();
            h_flex()
                .gap_3()
                .items_center()
                .child(Icon::new(IconName::Folder).size_4().text_color(p.muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .child(folder.clone()),
                )
                .child(icon_button(
                    format!("cleanup-keep-{index}"),
                    IconName::X,
                    text::KEEP_REMOVE[at],
                    30.,
                    p.surface,
                    Some(Box::new(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        update_file(cx, |file| file.cleanup_keep.retain(|kept| *kept != gone));
                        cx.notify();
                    }))),
                    ui,
                    cx,
                ))
        })
        .collect::<Vec<_>>();
    section(text::KEEP[at], &p)
        .child(body_text(text::KEEP_TEXT[at], &p))
        .when(!list.is_empty(), |part| {
            part.child(v_flex().gap_2().children(list))
        })
        .when(!full, |part| {
            part.child(h_flex().child(button(
                "cleanup-keep-add",
                text::KEEP_ADD[at],
                Some(IconName::FolderPlus),
                ButtonKind::Secondary,
                cx.listener(move |_, _: &ClickEvent, _, cx| pick_folder(at, cx)),
                ui,
                cx,
            )))
        })
}

fn pick_folder(at: usize, cx: &mut Context<AflaApp>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(text::KEEP_ADD[at].into()),
    });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let _ = this.update(cx, |_, cx| {
            update_file(cx, |file| {
                for path in paths {
                    let path = path.display().to_string();
                    let known = file
                        .cleanup_keep
                        .iter()
                        .any(|kept| afla_core::cleanup::is_inside(&path, kept));
                    if !known && file.cleanup_keep.len() < KEEP_MAX {
                        file.cleanup_keep.push(path);
                    }
                }
            });
            cx.notify();
        });
    })
    .detach();
}
