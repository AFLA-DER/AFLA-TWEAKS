//! Scheduled tasks (Pro): every task of Windows' Task Scheduler, sorted and
//! filtered; a click opens one, to turn it on or off, start it or stop it.
//! The resident makes the changes.

use afla_core::log::LogTag;
use afla_core::settings::Settings;
use afla_core::tasks::{
    LastResult, OwnerFilter, Task, TaskFilter, TaskOriginals, TaskSort, Trigger, visible,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::tasks as text;
use crate::i18n::{Both, Tr};
use crate::pages::Page;
use crate::resident_link::{TaskAction, TweakError};
use crate::settings_store;
use crate::widgets::*;

const STATE_COLUMN: f32 = 130.;
const TIME_COLUMN: f32 = 160.;

/// The page's state while the app runs.
#[derive(Default)]
pub struct TasksState {
    list: Option<Result<Vec<Task>, String>>,
    /// Asked to read them since the page opened.
    pub asked: bool,
    originals: TaskOriginals,
    /// The positions shown now, in order.
    shown: Vec<usize>,
    scroll: UniformListScrollHandle,
    /// The path of the task whose dialog is open.
    open: Option<String>,
    /// It asks before turning off a task of Windows.
    ask: bool,
    busy: bool,
}

impl TasksState {
    /// Closes the innermost thing open; false when nothing was.
    pub fn close_dialog(&mut self) -> bool {
        std::mem::take(&mut self.ask) || self.open.take().is_some()
    }

    fn tasks(&self) -> &[Task] {
        match &self.list {
            Some(Ok(list)) => list,
            _ => &[],
        }
    }
}

/// Reads the tasks again, off the window's thread.
fn reload(cx: &mut Context<AflaApp>) {
    let task = cx.background_executor().spawn(async {
        (
            afla_system::tasks::list(),
            afla_system::tasks::originals(&afla_system::recovery::kit_dir()),
        )
    });
    cx.spawn(async move |this, cx| {
        let (list, originals) = task.await;
        let _ = this.update(cx, |this, cx| {
            // Development builds only: AFLA_DEV_TASK=<path> opens one.
            if this.tasks.list.is_none() {
                this.tasks.open = crate::app::dev_env("AFLA_DEV_TASK");
            }
            this.tasks.list = Some(list);
            this.tasks.originals = originals;
            cx.notify();
        });
    })
    .detach();
}

/// Sends a change to the resident and tells how it went.
fn send(app: &mut AflaApp, path: &str, action: TaskAction, cx: &mut Context<AflaApp>) {
    app.tasks.busy = true;
    app.tasks.ask = false;
    cx.notify();
    let done = match action {
        TaskAction::Set(true) => text::DONE_ON,
        TaskAction::Set(false) => text::DONE_OFF,
        TaskAction::Restore => text::DONE_RESTORE,
        TaskAction::Run(true) => text::DONE_START,
        TaskAction::Run(false) => text::DONE_STOP,
    }[crate::i18n::at(cx)];
    let job = crate::resident_link::task(cx, path, action);
    let path = path.to_string();
    cx.spawn(async move |this, cx| {
        let result = job.answer.await.unwrap_or(Err(TweakError::NoResident));
        let _ = this.update(cx, |this, cx| {
            this.tasks.busy = false;
            match result {
                Ok(_) => {
                    let text = format!("{done}: {path}");
                    settings_store::set_notice_in(cx, LogTag::Windows, text, true);
                }
                Err(error) => {
                    let error = crate::resident_link::error_text(cx, error);
                    let text = format!("{path}: {error}");
                    settings_store::set_failure_in(cx, LogTag::Windows, text);
                }
            }
            reload(cx);
        });
    })
    .detach();
}

/// Local seconds since 1970, e.g. "23/11/2026 14:05".
fn time(seconds: Option<i64>, at: usize) -> String {
    seconds
        .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
        .map_or(text::NEVER[at].to_string(), |time| {
            time.format("%d/%m/%Y %H:%M").to_string()
        })
}

/// "Every day at 10:30, then every 1h 00m".
fn trigger_text(trigger: &Trigger, at: usize) -> String {
    let mut out = text::TRIGGERS[trigger.kind as usize][at].to_string();
    if let Some(hour) = trigger.hour() {
        out.push_str(&format!(" {} {hour}", text::AT[at]));
    }
    if let Some(every) = trigger.every {
        out.push_str(&format!(
            ", {} {}",
            text::EVERY[at],
            afla_core::format::duration(every)
        ));
    }
    if !trigger.enabled {
        out.push_str(&format!(" ({})", text::TRIGGER_OFF[at]));
    }
    out
}

pub fn render(
    app: &mut AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if !std::mem::replace(&mut app.tasks.asked, true) {
        reload(cx);
    }
    let p = ui.p;
    let at = s.language as usize;
    let view = s.tasks;
    let query = app.task_query.read(cx).value().to_string();
    let state = &mut app.tasks;
    state.shown = visible(state.tasks(), view, &query, &state.originals);
    let count = state.shown.len();
    let empty = (count == 0).then(|| {
        let text = match &state.list {
            None => text::READING[at].to_string(),
            Some(Err(error)) => error.clone(),
            Some(Ok(_)) => text::EMPTY[at].to_string(),
        };
        status_line(IconName::CalendarClock, text, &p)
    });
    // How many of all the tasks, whatever else is chosen.
    let tasks = app.tasks.tasks();
    let originals = &app.tasks.originals;
    let owners = [OwnerFilter::All, OwnerFilter::Windows, OwnerFilter::Others].map(|owner| {
        let count = tasks.iter().filter(|task| owner.takes(task.windows()));
        (owner, count.count())
    });
    let filters = [
        (TaskFilter::All, IconName::List),
        (TaskFilter::On, IconName::CircleCheck),
        (TaskFilter::Off, IconName::Ban),
        (TaskFilter::Running, IconName::Play),
        (TaskFilter::Failed, IconName::CircleAlert),
        (TaskFilter::Changed, IconName::Pencil),
    ]
    .into_iter()
    .zip(text::FILTERS)
    .map(|((filter, icon), name)| {
        let count = tasks.iter().filter(|task| filter.takes(task, originals));
        (filter, name[at].into(), Some(icon), count.count())
    })
    .collect();
    let filters = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(
            search_box(
                "tasks-search",
                &app.task_query,
                false,
                tr.programs_clear_search,
                window,
                ui,
                cx,
            )
            .flex_1()
            .min_w(size_px(220.)),
        )
        .child(crate::services_page::owner_filter(
            "tasks-owner",
            text::FILTERS[0][at],
            owners,
            view.owner,
            ui,
            cx,
            |owner, cx| settings_store::save_view(cx, |s| s.tasks.owner = owner),
        ))
        .child(segmented_with_counts(
            "tasks-filter",
            filters,
            view.filter,
            ui,
            cx,
            |filter, cx| settings_store::save_view(cx, |s| s.tasks.filter = filter),
        ));
    let columns = app.columns_that_fit(cx);
    // As wide as the rows, which leave the scrollbar its place.
    let mut titles = h_flex().px_4().mr(px(SCROLL_ARROW)).gap_4().text_xs();
    for (key, by, width) in [
        ("tasks-by-name", TaskSort::Name, None),
        ("tasks-by-state", TaskSort::State, Some(STATE_COLUMN)),
        ("tasks-by-last", TaskSort::LastRun, Some(TIME_COLUMN)),
        ("tasks-by-next", TaskSort::NextRun, Some(TIME_COLUMN)),
    ] {
        if by as usize >= columns {
            continue;
        }
        let title = sort_button(
            key,
            text::COLUMNS[by as usize][at],
            (view.sort == by).then_some(view.reversed),
            false,
            move |_, _, cx| {
                settings_store::save_view(cx, |s| {
                    s.tasks.reversed = s.tasks.sort == by && !s.tasks.reversed;
                    s.tasks.sort = by;
                });
            },
            &p,
        );
        titles = titles.child(match width {
            None => h_flex().flex_1().min_w_0().child(title),
            Some(width) => h_flex().w(size_px(width)).flex_shrink_0().child(title),
        });
    }
    let row_ui = ui.clone();
    let rows = uniform_list(
        "tasks-list",
        count,
        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            range
                .filter_map(|row| task_row(this, row, &row_ui, at, cx))
                .collect::<Vec<_>>()
        }),
    );
    let info = Page::Tasks.info(s.language, s.mode);
    let head = v_flex()
        .gap_4()
        .child(page_header(info.title, text::SUBTITLE[at], &p))
        .child(filters);
    let list = card(&p)
        .flex_1()
        .min_h(size_px(LIST_MIN_HEIGHT))
        .gap_2()
        .child(titles)
        .children(empty)
        .child(fast_list("tasks", rows, &app.tasks.scroll));
    let page = v_flex()
        .p_7()
        .gap_4()
        .child(head.flex_shrink_0())
        .child(list);
    list_page("tasks-page", page, &ui.scroll)
}

fn state_text(task: &Task, at: usize, p: &crate::theme::Palette) -> (&'static str, Hsla) {
    if task.running {
        (text::RUNNING[at], p.green_text)
    } else if task.enabled {
        (text::ON[at], p.text)
    } else {
        (text::OFF[at], p.dim)
    }
}

fn task_row(
    app: &AflaApp,
    row: usize,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let columns = app.columns_that_fit(cx);
    let task = app.tasks.tasks().get(*app.tasks.shown.get(row)?)?;
    let path = task.path.clone();
    let (state, color) = state_text(task, at, &p);
    let failed = task.result() == LastResult::Error;
    let detail = if task.description.is_empty() {
        task.path.clone()
    } else {
        task.description.clone()
    };
    let cell = |text: SharedString, width: f32| {
        div()
            .w(size_px(width))
            .flex_shrink_0()
            .text_sm()
            .truncate()
            .child(text)
    };
    Some(
        h_flex()
            .id(("task", row))
            .role(Role::Button)
            .aria_label(task.name.clone())
            .w_full()
            .h(row_height(&p))
            .px_4()
            .gap_4()
            .items_center()
            .border_t_1()
            .border_color(p.border)
            .cursor_pointer()
            .hover(|row| row.bg(p.raised))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.tasks.open = Some(path.clone());
                this.tasks.ask = false;
                cx.notify();
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .text_color(p.text)
                                    .child(task.name.clone()),
                            )
                            .when(app.tasks.originals.contains_key(&task.path), |row| {
                                row.child(badge(text::CHANGED[at], Tone::Accent, &p))
                            }),
                    )
                    .child(div().text_xs().text_color(p.dim).truncate().child(detail)),
            )
            .child(cell(state.into(), STATE_COLUMN).text_color(color))
            .when(columns > 2, |row| {
                row.child(
                    cell(time(task.last_run, at).into(), TIME_COLUMN).text_color(if failed {
                        p.danger_text
                    } else {
                        p.muted
                    }),
                )
            })
            .when(columns > 3, |row| {
                row.child(
                    cell(
                        task.next_run
                            .map_or("–".into(), |next| time(Some(next), at).into()),
                        TIME_COLUMN,
                    )
                    .text_color(p.muted),
                )
            })
            .into_any_element(),
    )
}

/// The dialog of the task that is open.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    let open = app.tasks.open.as_ref()?;
    let task = app.tasks.tasks().iter().find(|task| &task.path == open)?;
    let line = |label: Both, value: String| {
        (!value.is_empty()).then(|| {
            v_flex()
                .gap_1()
                .child(eyebrow(label[at], &p))
                .child(div().text_sm().text_color(p.text).child(value))
        })
    };
    let when = if task.triggers.is_empty() {
        text::ON_DEMAND[at].to_string()
    } else {
        let lines: Vec<String> = task
            .triggers
            .iter()
            .map(|trigger| trigger_text(trigger, at))
            .collect();
        lines.join("\n")
    };
    let runs = if task.actions.is_empty() {
        text::INTERNAL[at].to_string()
    } else {
        task.actions.join("\n")
    };
    let result = task.result();
    let outcome = text::RESULTS[result as usize][at];
    let last = match result {
        LastResult::Never => outcome.to_string(),
        LastResult::Error => format!(
            "{}, {outcome}: {} (0x{:08X})",
            time(task.last_run, at),
            task.last_error,
            task.last_result
        ),
        _ => format!("{}, {outcome}", time(task.last_run, at)),
    };
    let mut account = task.account.clone();
    if task.elevated {
        account = format!("{account} {}", text::ELEVATED[at])
            .trim()
            .to_string();
    }
    let description = if task.description.is_empty() {
        text::NO_DESCRIPTION[at].to_string()
    } else {
        task.description.clone()
    };
    let host = cx.entity();
    let act = |action: TaskAction| {
        let (path, host) = (task.path.clone(), host.clone());
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            host.update(cx, |this, cx| send(this, &path, action, cx));
        }
    };
    let mut actions = h_flex().flex_wrap().gap_2().justify_end();
    let mut warning = None;
    if app.tasks.busy {
        actions = actions.child(body_text(text::WORKING[at], &p));
    } else if app.tasks.ask {
        warning = Some(
            div()
                .p_3()
                .rounded(px(R_CONTROL))
                .bg(p.danger.opacity(0.10))
                .border_1()
                .border_color(p.danger.opacity(0.35))
                .text_sm()
                .text_color(p.text)
                .child(text::WARNING[at]),
        );
        let yes = act(TaskAction::Set(false));
        actions = actions
            .child(button(
                "task-no",
                tr.cancel,
                None,
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.tasks.ask = false;
                    cx.notify();
                }),
                ui,
                cx,
            ))
            .child(button(
                "task-yes",
                text::WARNING_YES[at],
                Some(IconName::Ban),
                ButtonKind::Danger,
                yes,
                ui,
                cx,
            ));
    } else {
        let path = task.path.clone();
        actions = actions.child(button(
            "task-xml",
            text::COPY_XML[at],
            Some(IconName::Copy),
            ButtonKind::Ghost,
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| match afla_system::tasks::xml(&path)
            {
                Ok(xml) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(xml));
                    let text = text::COPIED[crate::i18n::at(cx)];
                    settings_store::set_notice(cx, text, true);
                }
                Err(error) => settings_store::set_failure(cx, error),
            },
            ui,
            cx,
        ));
        if app.tasks.originals.contains_key(&task.path) {
            let restore = act(TaskAction::Restore);
            actions = actions.child(button(
                "task-restore",
                text::RESTORE[at],
                Some(IconName::RotateCcw),
                ButtonKind::Secondary,
                restore,
                ui,
                cx,
            ));
        }
        // Windows refuses to start one that is off.
        if task.running || task.enabled {
            let run = act(TaskAction::Run(!task.running));
            let (label, icon) = if task.running {
                (text::STOP[at], IconName::Square)
            } else {
                (text::START[at], IconName::Play)
            };
            actions = actions.child(button(
                "task-run",
                label,
                Some(icon),
                ButtonKind::Secondary,
                run,
                ui,
                cx,
            ));
        }
        let (path, on, windows) = (task.path.clone(), !task.enabled, task.windows());
        actions = actions.child(button(
            "task-set",
            if on { text::TURN_ON } else { text::TURN_OFF }[at],
            Some(if on { IconName::Check } else { IconName::Ban }),
            ButtonKind::Primary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                if windows && !on {
                    this.tasks.ask = true;
                    cx.notify();
                } else {
                    send(this, &path, TaskAction::Set(on), cx);
                }
            }),
            ui,
            cx,
        ));
    }
    let close = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
        this.tasks.ask = false;
        this.tasks.close_dialog();
        cx.notify();
    };
    let close_button = icon_button(
        "task-close",
        IconName::X,
        tr.close,
        34.,
        p.surface,
        Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
            close(this, cx)
        }))),
        ui,
        cx,
    );
    let (state, _) = state_text(task, at, &p);
    let tone = if task.running || task.enabled {
        Tone::Success
    } else {
        Tone::Neutral
    };
    let badges = h_flex()
        .gap_2()
        .child(badge(state, tone, &p))
        .when(task.hidden, |row| {
            row.child(badge(text::HIDDEN[at], Tone::Neutral, &p))
        });
    let body = v_flex()
        .id("task-body")
        .flex_1()
        .min_h_0()
        .gap_4()
        .child(body_text(description, &p))
        .children(line(text::WHEN, when))
        .children(line(text::RUNS, runs))
        .children(line(text::LAST, last))
        .children(
            task.next_run
                .and_then(|next| line(text::NEXT, time(Some(next), at))),
        )
        .children(line(text::ACCOUNT, account))
        .children(line(text::AUTHOR, task.author.clone()))
        .children(line(text::FOLDER, task.path.clone()))
        .child(body_text(text::UNDO[at], &p));
    let panel = card(&p)
        .id("task-dialog")
        .role(Role::Dialog)
        .w(size_px(680.))
        .max_w(relative(0.92))
        .max_h(relative(0.88))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::CalendarClock, p.accent, 40., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(section_title(task.name.clone()))
                        .child(badges),
                )
                .child(close_button),
        )
        .child(crate::app::scroll_area("task-body", body))
        .children(warning)
        .child(actions);
    Some(crate::app::modal(
        "task-backdrop",
        panel,
        cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
    ))
}

#[cfg(test)]
mod tests {
    use afla_core::tasks::{Trigger, TriggerKind};

    use super::{time, trigger_text};

    #[test]
    fn triggers_read_like_sentences() {
        let trigger = Trigger {
            kind: TriggerKind::Daily,
            start: "2026-12-22T10:30:00".into(),
            every: Some(3_600),
            enabled: false,
        };
        let text = trigger_text(&trigger, 1);
        assert!(text.starts_with("Every day at 10:30, then every "));
        assert!(text.ends_with(" (off)"));
        let other = Trigger {
            kind: TriggerKind::Other,
            start: String::new(),
            every: None,
            enabled: true,
        };
        assert_eq!(trigger_text(&other, 0), "Quando lo decide Windows");
    }

    #[test]
    fn times_are_already_local() {
        assert_eq!(time(Some(1_767_268_800), 0), "01/01/2026 12:00");
        assert_eq!(time(None, 1), "Never");
    }
}
