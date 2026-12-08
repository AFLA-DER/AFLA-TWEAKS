//! Cleanup (PRD §6.3), without administrator: every file of the user's
//! temporary folder and Explorer's thumbnail cache. The page first says how
//! much each item frees; the user ticks and confirms. Then the app closes, a
//! copy of it started with `--cleanup-after` waits for it to end, deletes,
//! writes `cleanup-report.json` and opens the app again, which shows what went
//! and every file that stayed, with the reason (the author's rules of
//! 2/12/2026). The result also goes to the log.

use afla_core::cleanup::{CleanupItem, CleanupReport, SkipReason, Sweep};
use afla_core::format::bytes;
use afla_core::log::LogTag;
use afla_core::settings::Settings;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::pages::Page;
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::*;

/// Starts the cleanup copy: `--cleanup-after <pid> <item>...`.
pub const CLEANUP_ARG: &str = "--cleanup-after";
/// At most this many skipped files are listed on the page; the log has the total.
const SHOWN_SKIPPED: usize = 100;

/// The page's state while the app runs.
#[derive(Default)]
pub struct Cleanup {
    /// The last scan, one per item (`CleanupItem::index`); none until it ends.
    scan: Option<[Sweep; 2]>,
    /// A scan is going on.
    busy: bool,
    /// The user pressed "Clean" and the page asks to confirm.
    confirm: bool,
    /// What the last cleanup did, shown after the app opened again.
    report: Option<CleanupReport>,
}

fn report_path() -> Option<std::path::PathBuf> {
    settings_store::data_dir().map(|dir| dir.join("cleanup-report.json"))
}

/// The cleanup copy (no window): waits for the app to end, deletes the
/// items, saves the report and starts the app again. Returns the exit code.
pub fn run_after_exit(args: &[String]) -> i32 {
    let Some(pid) = args.first().and_then(|text| text.parse::<u32>().ok()) else {
        return 2;
    };
    afla_system::cleanup::wait_for_exit(pid);
    let mut report = CleanupReport::default();
    for item in args[1..]
        .iter()
        .filter_map(|key| CleanupItem::from_key(key))
    {
        afla_system::cleanup::run(item, &mut report);
    }
    if let Some(path) = report_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(error) = settings_store::write(&path, &report.to_json()) {
            eprintln!("Could not save the cleanup report: {error}");
        }
    }
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn()) {
        Ok(_) => 0,
        Err(_) => 1,
    }
}

/// At start: a report left by the cleanup copy opens the Cleanup page with it,
/// and goes to the log. The file is deleted, so it shows once.
pub fn show_report_if_any(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(path) = report_path() else {
        return;
    };
    let Some(report) =
        settings_store::read(Some(path.clone())).and_then(|text| CleanupReport::from_json(&text))
    else {
        return;
    };
    let _ = std::fs::remove_file(&path);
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
    settings_store::set_notice_in(cx, LogTag::Windows, text, report.skipped.is_empty());
    app.navigate(Page::Cleaner, cx);
    app.cleanup.report = Some(report);
}

/// Counts every item off the window's thread.
fn scan(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.cleanup.busy {
        return;
    }
    app.cleanup.busy = true;
    cx.notify();
    let task = cx
        .background_executor()
        .spawn(async move { CleanupItem::ALL.map(afla_system::cleanup::scan) });
    cx.spawn(async move |this, cx| {
        let found = task.await;
        let _ = this.update(cx, |this, cx| {
            this.cleanup.scan = Some(found);
            this.cleanup.busy = false;
            cx.notify();
        });
    })
    .detach();
}

/// Starts the cleanup copy with the ticked items, then closes the app.
fn run(app: &mut AflaApp, s: Settings, cx: &mut Context<AflaApp>) {
    let keys: Vec<&str> = CleanupItem::ALL
        .into_iter()
        .filter(|item| s.cleanup.has(*item))
        .map(CleanupItem::key)
        .collect();
    app.cleanup.confirm = false;
    if keys.is_empty() {
        cx.notify();
        return;
    }
    let started = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .arg(CLEANUP_ARG)
            .arg(std::process::id().to_string())
            .args(&keys)
            .spawn()
    });
    match started {
        Ok(_) => cx.quit(),
        Err(error) => {
            settings_store::set_failure_in(cx, LogTag::Windows, error);
            cx.notify();
        }
    }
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

fn name(item: CleanupItem, tr: &Tr) -> (&'static str, &'static str, IconName) {
    match item {
        CleanupItem::UserTemp => (tr.cleanup_temp, tr.cleanup_temp_desc, IconName::FileText),
        CleanupItem::Thumbnails => (
            tr.cleanup_thumbs,
            tr.cleanup_thumbs_desc,
            IconName::LayoutGrid,
        ),
    }
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if app.cleanup.scan.is_none() && !app.cleanup.busy {
        scan(app, cx);
    }
    let p = ui.p;
    let info = Page::Cleaner.info(s.language, s.mode);
    let busy = app.cleanup.busy;
    let found = app.cleanup.scan;
    let mut total = 0;
    let mut rows = v_flex().gap_3();
    for (index, item) in CleanupItem::ALL.into_iter().enumerate() {
        let (title, desc, icon) = name(item, tr);
        let on = s.cleanup.has(item);
        let sweep = found.map(|all| all[item.index()]);
        if on {
            total += sweep.map_or(0, |sweep| sweep.free.bytes);
        }
        let size = match sweep {
            None => tr.cleanup_counting.to_string(),
            Some(sweep) => bytes(sweep.free.bytes),
        };
        let in_use = sweep
            .filter(|sweep| sweep.held.files > 0)
            .map(|sweep| format!("{} {}", sweep.held.files, tr.cleanup_in_use));
        rows = rows.child(
            h_flex()
                .id(ElementId::Name(format!("cleanup-{index}").into()))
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
                .child(check_box(on, &p))
                .child(icon_badge(icon, if on { p.red } else { p.dim }, 34., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().text_color(p.text).child(title))
                        .child(div().text_xs().text_color(p.dim).child(desc)),
                )
                .child(
                    v_flex()
                        .items_end()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(size),
                        )
                        .children(in_use.map(|text| div().text_xs().text_color(p.dim).child(text))),
                ),
        );
    }
    let mut actions = h_flex().gap_3().items_center().flex_wrap();
    if app.cleanup.confirm {
        actions = actions
            .child(
                div()
                    .flex_1()
                    .min_w(size_px(200.))
                    .text_sm()
                    .text_color(p.text)
                    .child(tr.cleanup_confirm),
            )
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
        let label = if busy {
            tr.cleanup_counting.to_string()
        } else {
            format!("{} {}", tr.cleanup_total, bytes(total))
        };
        actions = actions
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(label),
            )
            .child(button(
                "cleanup-rescan",
                tr.cleanup_rescan,
                Some(IconName::RefreshCw),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| scan(this, cx)),
                ui,
                cx,
            ))
            .when(!busy && total > 0, |actions| {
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
    let mut blocks = vec![page_header(info.title, tr.cleanup_subtitle, &p).into_any_element()];
    if let Some(report) = &app.cleanup.report {
        blocks.push(report_card(report, tr, &p).into_any_element());
    }
    blocks.push(card(&p).child(rows).into_any_element());
    blocks.push(card(&p).child(actions).into_any_element());
    page("cleanup", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// What the last cleanup freed, and each file it left with the reason.
fn report_card(report: &CleanupReport, tr: &'static Tr, p: &Palette) -> Div {
    let mut list = v_flex().gap_2();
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
    card(p)
        .gap_3()
        .child(section_title(tr.cleanup_report_title))
        .child(body_text(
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
            .child(list)
        })
}
