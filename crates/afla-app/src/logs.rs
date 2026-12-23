//! The Logs page (Pro mode) and the log file behind it, logs.jsonl in the app
//! folder: what the app applied, the notifications it raised and every error,
//! with the time to the second, newest first. Done operations carry a red
//! check; errors a red bar, their code and the system's message. A change can
//! be taken back from here, alone or with everything after it.

use afla_core::log::{self, LogEntry, LogLevel, LogOutcome, LogTag, LogUndo};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::settings_store::{data_dir, read, write};
use crate::widgets::{
    ButtonKind, GlowKind, MONO, PAGE_MAX_WIDTH, R_CONTROL, Rest, Tone, Ui, badge, body_text, card,
    glow, icon_button, page_header, page_with_head, search_box, size_px, small_button,
};

/// Every entry, oldest first.
pub struct AppLog(pub Vec<LogEntry>);
impl Global for AppLog {}

fn path() -> Option<std::path::PathBuf> {
    data_dir().map(|dir| dir.join("logs.jsonl"))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// Serious errors (a crash) go to the log too, so the user has something to
/// send with a report; the usual message still goes to the console. The line
/// is added straight to the file: the app may be in no state to do more.
/// `prefix` is the translated "Serious error: the app closed". Call once at
/// startup, after the settings (for the language).
pub fn record_crashes(prefix: &'static str) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|text| text.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "?".to_string());
        let entry = log::crash(
            now_ms(),
            prefix,
            env!("CARGO_PKG_VERSION"),
            &message,
            info.location().map(|place| place.file()),
            info.location().map_or(0, |place| place.line()),
        );
        if let Some(path) = path()
            && let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
        {
            use std::io::Write as _;
            let _ = writeln!(file, "{}", entry.to_line());
        }
        previous(info);
    }));
}

/// Loads the log. Call once at startup.
pub fn init(cx: &mut App) {
    let entries = read(path())
        .map(|text| log::parse(&text))
        .unwrap_or_default();
    cx.set_global(AppLog(entries));
    trim(cx);
}

/// Drops what is older than the days the user keeps (Settings › Data).
pub fn trim(cx: &mut App) {
    let days = crate::settings_store::settings(cx).log_days;
    let mut entries = std::mem::take(&mut cx.global_mut::<AppLog>().0);
    if log::keep_days(&mut entries, now_ms(), days)
        && let Some(path) = path()
        && let Err(error) = write(&path, &log::to_text(&entries))
    {
        eprintln!("Could not save the log: {error}");
    }
    cx.global_mut::<AppLog>().0 = entries;
}

fn add(cx: &mut App, entry: LogEntry) {
    if cx.try_global::<AppLog>().is_none() {
        return;
    }
    let mut entries = std::mem::take(&mut cx.global_mut::<AppLog>().0);
    entries.push(entry);
    let start = entries.len().saturating_sub(log::MAX_ENTRIES);
    entries.drain(..start);
    if let Some(path) = path()
        && let Err(error) = write(&path, &log::to_text(&entries))
    {
        eprintln!("Could not save the log: {error}");
    }
    cx.global_mut::<AppLog>().0 = entries;
}

/// Something the app did or noticed, about `tag`.
pub fn info(cx: &mut App, tag: LogTag, text: impl Into<String>) {
    add(cx, LogEntry::info(now_ms(), text).tagged(tag));
}

/// A change that can be taken back from the Logs page.
pub fn change(cx: &mut App, tag: LogTag, text: impl Into<String>, undo: LogUndo) {
    add(cx, LogEntry::change(now_ms(), text, undo).tagged(tag));
}

/// Marks an entry as taken back (found by its time and text: positions move
/// when old entries drop off).
fn mark_undone(cx: &mut App, unix_ms: u64, text: &str) {
    let mut entries = std::mem::take(&mut cx.global_mut::<AppLog>().0);
    if let Some(entry) = entries
        .iter_mut()
        .find(|entry| entry.unix_ms == unix_ms && entry.text == text)
    {
        entry.undone = true;
    }
    if let Some(path) = path() {
        let _ = write(&path, &log::to_text(&entries));
    }
    cx.global_mut::<AppLog>().0 = entries;
}

/// Takes back the change at `index` (in the file's order) or, with `onwards`,
/// it and every change after it, newest first: back to before that change.
/// A failure gets a notification (with the system's message in Pro mode).
fn take_back(app: &mut AflaApp, index: usize, onwards: bool, cx: &mut Context<AflaApp>) {
    let entries = cx.global::<AppLog>().0.clone();
    let end = if onwards { entries.len() } else { index + 1 };
    for entry in entries.get(index..end).unwrap_or_default().iter().rev() {
        if entry.undone {
            continue;
        }
        let Some(undo) = entry.undo.clone() else {
            continue;
        };
        let done = match undo {
            LogUndo::Settings { before, after } => {
                let now = crate::settings_store::settings(cx);
                let back = log::revert_settings(&now, &before, &after);
                crate::settings_store::update(cx, |s| *s = back);
                true
            }
            LogUndo::Tweak { id, was_on } => crate::settings_store::set_tweak(cx, id, was_on),
        };
        if done {
            mark_undone(cx, entry.unix_ms, &entry.text);
        }
    }
    app.log_menu = None;
    app.refresh_tweaks();
    app.refresh_backups();
    cx.notify();
}

/// Something that went wrong; the system's error code is kept when there is one.
pub fn error(cx: &mut App, tag: LogTag, text: impl Into<String>) {
    add(cx, LogEntry::error(now_ms(), text).tagged(tag));
}

fn clear(cx: &mut App) {
    cx.set_global(AppLog(Vec::new()));
    if let Some(path) = path() {
        let _ = write(&path, "");
    }
}

/// "26/11/2026 14:05:33".
fn time(unix_ms: u64) -> String {
    chrono::DateTime::from_timestamp_millis(unix_ms as i64)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%d/%m/%Y %H:%M:%S")
                .to_string()
        })
        .unwrap_or_default()
}

/// Key of the two-step "Clear the log".
const CLEAR_KEY: &str = "logs-clear";

pub fn render(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let entries = cx.global::<AppLog>().0.clone();
    let errors = entries
        .iter()
        .filter(|entry| entry.level == LogLevel::Error)
        .count();
    let confirming = app.confirm.as_deref() == Some(CLEAR_KEY);
    let clear_button = small_button(
        CLEAR_KEY,
        if confirming {
            tr.confirm_clear
        } else {
            tr.logs_clear
        },
        Some(IconName::Trash),
        ButtonKind::Danger,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            if this.confirm.as_deref() == Some(CLEAR_KEY) {
                this.confirm = None;
                clear(cx);
            } else {
                this.confirm = Some(CLEAR_KEY.into());
            }
            cx.notify();
        }),
        ui,
        cx,
    );
    // Filters (kept with the settings) and the search text (not kept).
    let s = crate::settings_store::settings(cx);
    let filter = s.logs;
    let query = app.log_query.read(cx).value().to_string();
    let searching = filter.is_on() || !query.trim().is_empty();
    let (tag_counts, succeeded, _) = log::counts(&entries);
    // Newest first; each with its place in the file, which the undo works with.
    let visible: Vec<(usize, &LogEntry)> = entries
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, entry)| filter.keeps(entry, &query))
        .collect();
    let total = if searching {
        tr.logs_shown_of
            .replace("{shown}", &visible.len().to_string())
            .replace("{total}", &entries.len().to_string())
    } else {
        format!("{} {}", entries.len(), tr.logs_entries)
    };
    let header = h_flex()
        .gap_3()
        .items_center()
        .flex_wrap()
        // Keeps the entries whose text or error code holds what is typed.
        .child(div().w(size_px(300.)).child(search_box(
            "logs-search",
            &app.log_query,
            false,
            tr.programs_clear_search,
            window,
            ui,
            cx,
        )))
        .child(badge(total, Tone::Neutral, &p))
        .child(div().flex_1())
        .when(!entries.is_empty(), |row| row.child(clear_button));
    // One chip per tag and per outcome, with how many entries have it; a
    // second click on a chosen chip turns it off.
    let mut tags = h_flex().flex_wrap().gap_2().child(chip(
        "log-tag-all",
        tr.logs_all.into(),
        entries.len(),
        filter.tag.is_none(),
        |s| s.logs.tag = None,
        ui,
        cx,
    ));
    for tag in LogTag::ALL {
        tags = tags.child(chip(
            format!("log-tag-{}", tag.index()),
            tr.log_tags[tag.index()].into(),
            tag_counts[tag.index()],
            filter.tag == Some(tag),
            move |s| s.logs.tag = (s.logs.tag != Some(tag)).then_some(tag),
            ui,
            cx,
        ));
    }
    let outcomes = h_flex()
        .flex_wrap()
        .gap_2()
        .child(chip(
            "log-outcome-success",
            tr.logs_success.into(),
            succeeded,
            filter.outcome == Some(LogOutcome::Success),
            |s| {
                s.logs.outcome =
                    (s.logs.outcome != Some(LogOutcome::Success)).then_some(LogOutcome::Success)
            },
            ui,
            cx,
        ))
        .child(chip(
            "log-outcome-error",
            tr.logs_errors_tag.into(),
            errors,
            filter.outcome == Some(LogOutcome::Error),
            |s| {
                s.logs.outcome =
                    (s.logs.outcome != Some(LogOutcome::Error)).then_some(LogOutcome::Error)
            },
            ui,
            cx,
        ));
    let filters = v_flex().gap_2().child(tags).child(outcomes);
    let list = if entries.is_empty() {
        body_text(tr.logs_empty, &p).into_any_element()
    } else if visible.is_empty() {
        body_text(tr.logs_nothing_found, &p).into_any_element()
    } else {
        let mut rows = v_flex();
        for (shown, (index, entry)) in visible.iter().enumerate() {
            let index = *index;
            let failed = entry.level == LogLevel::Error;
            let color = if entry.undone {
                p.muted
            } else if failed {
                p.danger_text
            } else {
                p.text
            };
            // Done: a red check. Failed: no icon, a red bar along the entry.
            let mark = if failed {
                div()
                    .flex_shrink_0()
                    .w(size_px(3.))
                    .min_h(size_px(20.))
                    .self_stretch()
                    .rounded_full()
                    .bg(p.danger)
                    .into_any_element()
            } else {
                Icon::new(IconName::CircleCheck)
                    .mt(size_px(2.))
                    .size(size_px(15.))
                    .text_color(p.accent)
                    .into_any_element()
            };
            let undo = entry.undo.is_some().then(|| {
                if entry.undone {
                    badge(tr.logs_undone, Tone::Neutral, &p).into_any_element()
                } else if app.log_menu == Some(index) {
                    h_flex()
                        .flex_shrink_0()
                        .gap_1()
                        .items_center()
                        .child(small_button(
                            format!("log-undo-one-{index}"),
                            tr.logs_undo_one,
                            Some(IconName::Undo2),
                            ButtonKind::Ghost,
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                take_back(this, index, false, cx)
                            }),
                            ui,
                            cx,
                        ))
                        // "From here on" also takes back entries a filter hides:
                        // offered only on the whole log.
                        .when(!searching, |menu| {
                            menu.child(small_button(
                                format!("log-undo-onwards-{index}"),
                                tr.logs_undo_onwards,
                                Some(IconName::RotateCcw),
                                ButtonKind::Ghost,
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    take_back(this, index, true, cx)
                                }),
                                ui,
                                cx,
                            ))
                        })
                        .child(icon_button(
                            format!("log-undo-close-{index}"),
                            IconName::X,
                            tr.close,
                            28.,
                            p.surface,
                            Some(Box::new(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.log_menu = None;
                                cx.notify();
                            }))),
                            ui,
                            cx,
                        ))
                        .into_any_element()
                } else {
                    icon_button(
                        format!("log-undo-{index}"),
                        IconName::Undo2,
                        tr.logs_undo_tooltip,
                        28.,
                        p.surface,
                        Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.log_menu = Some(index);
                            cx.notify();
                        }))),
                        ui,
                        cx,
                    )
                }
            });
            rows = rows.child(
                h_flex()
                    .gap_3()
                    .py_2()
                    .items_start()
                    .when(shown > 0, |row| row.border_t_1().border_color(p.border))
                    .child(mark)
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_family(MONO)
                            .text_xs()
                            .mt(size_px(2.))
                            .text_color(p.dim)
                            .child(time(entry.unix_ms)),
                    )
                    .child(badge(tr.log_tags[entry.tag().index()], Tone::Neutral, &p))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(color)
                            .child(entry.text.clone()),
                    )
                    .when_some(entry.code.clone(), |row, code| {
                        row.child(badge(format!("{} {code}", tr.logs_code), Tone::Accent, &p))
                    })
                    .when_some(undo, |row, undo| row.child(undo)),
            );
        }
        rows.into_any_element()
    };
    let title = crate::pages::Page::Logs
        .info(
            crate::settings_store::settings(cx).language,
            afla_core::settings::UiMode::Pro,
        )
        .title;
    // The title, the search and the filters stay at the top; the entries scroll
    // under them (the user's request, 28/11/2026).
    page_with_head(
        "logs",
        Some(PAGE_MAX_WIDTH),
        vec![
            page_header(title, tr.logs_subtitle, &p).into_any_element(),
            v_flex()
                .gap_3()
                .child(header)
                .child(filters)
                .into_any_element(),
        ],
        vec![card(&p).child(list).into_any_element()],
        &ui.scroll,
        &p,
        cx,
    )
}

/// A filter chip: name and how many entries it has; the chosen one is lifted
/// (never red, like every chosen item). `edit` changes the saved filters.
fn chip(
    key: impl Into<SharedString>,
    label: SharedString,
    count: usize,
    chosen: bool,
    edit: impl Fn(&mut afla_core::settings::Settings) + 'static,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let key: SharedString = key.into();
    let element = h_flex()
        .id(ElementId::Name(key.clone()))
        .h(size_px(30.))
        .px_3()
        .gap_2()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .text_sm()
        .cursor_pointer()
        .text_color(if chosen { p.text } else { p.muted })
        .when(chosen, |chip| chip.font_weight(FontWeight::SEMIBOLD))
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            // A filter is a choice about how the page looks: kept, quietly.
            crate::settings_store::save_view(cx, |s| edit(s));
            cx.notify();
        }))
        .child(label)
        .child(
            div()
                .font_family(MONO)
                .text_xs()
                .text_color(p.dim)
                .child(count.to_string()),
        );
    let rest = if chosen {
        Rest::selected(&p)
    } else {
        Rest::on(p.surface)
    };
    glow(element, key, GlowKind::Control, rest, ui, cx)
}
