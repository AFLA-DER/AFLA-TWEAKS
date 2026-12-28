//! The Processes page's header, filter and buttons, the actions menu a right
//! click on a process opens, and what its choices do. Nothing happens unless
//! the user picks it; ending a process and restarting Windows Explorer take a
//! second click to confirm. Every result is shown under the buttons and
//! written to the log.

use crate::widgets::SafeTooltip as _;
use std::time::{Duration, Instant};

use afla_core::ProcessInfo;
use afla_core::log::LogTag;
use afla_core::processes::{Priority, ProcessColumn, ProcessFilter, ProcessKind, is_explorer};
use afla_core::settings::{Settings, UiMode};
use afla_system::processes::{self as system, ProcessError};
use afla_system::shortcuts::Place;
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::AflaApp;
use crate::i18n::{Tr, tr};
use crate::pages::Page;
use crate::processes::{ProcessesEvent, priority_label};
use crate::resident_link::{self, TweakError};
use crate::settings_page::refresh_label;
use crate::settings_store::{self, notice, settings};
use crate::widgets::{
    ButtonKind, GlowKind, LIST_MIN_HEIGHT, MONO, PAGE_MAX_WIDTH, R_CONTROL, R_TILE, Rest, Ui,
    button, eyebrow, floating_panel, glow, list_page, notice_banner, segmented_with_icons, size_px,
    small_button,
};

/// How long a "click again" stays ready.
const CONFIRM_FOR: Duration = Duration::from_secs(4);

/// The actions menu of one process, where it was opened.
pub(crate) struct ProcessMenu {
    pub process: ProcessInfo,
    /// Opened on an app's row (grouped table): how many processes it has.
    /// Only the app's entries show (folder, shortcuts, taskbar), not the
    /// ones for a single process (priority, end).
    pub group: Option<usize>,
    pub position: Point<Pixels>,
    /// An action clicked once, waiting for the second click.
    pub armed: Option<Armed>,
    /// Where the program already has shortcuts (desktop, Start, taskbar),
    /// once checked; until then those entries wait.
    pub shortcuts: Option<afla_system::shortcuts::Existing>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Armed {
    End,
    RestartExplorer,
}

/// The menu rows' keys, one per priority (the hover glow needs fixed keys).
const PRIORITY_KEYS: [&str; 5] = [
    "process-priority-high",
    "process-priority-above",
    "process-priority-normal",
    "process-priority-below",
    "process-priority-idle",
];

fn priority_icon(priority: Priority) -> IconName {
    match priority {
        Priority::Realtime | Priority::High => IconName::ChevronsUp,
        Priority::AboveNormal => IconName::ChevronUp,
        Priority::Normal => IconName::Minus,
        Priority::BelowNormal => IconName::ChevronDown,
        Priority::Idle => IconName::ChevronsDown,
    }
}

impl AflaApp {
    pub(super) fn on_processes_event(&mut self, event: &ProcessesEvent, cx: &mut Context<Self>) {
        match event {
            ProcessesEvent::Menu {
                process,
                group,
                position,
            } => self.open_process_menu(process.clone(), *group, *position, cx),
            ProcessesEvent::ColumnsMenu { position } => {
                self.columns_menu = Some(*position);
                self.process_menu = None;
                self.hover.forget_leaving();
                cx.notify();
            }
        }
    }

    fn open_process_menu(
        &mut self,
        process: ProcessInfo,
        group: Option<usize>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.process_menu = Some(ProcessMenu {
            process,
            group,
            position,
            armed: None,
            shortcuts: None,
        });
        self.check_process_shortcuts(cx);
        self.title_panel = None;
        self.hover.forget_leaving();
        cx.notify();
    }

    /// The page: header, filter and buttons, then the list (Base) or the table (Pro).
    pub(super) fn processes_view(
        &mut self,
        window: &Window,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Filter, "by app" or columns changed (here, or with Ctrl+Z): list again at once.
        let visible = s.processes.visible();
        if self.processes.read(cx).arranged_with()
            != (s.processes.filter, s.processes.grouped, visible.as_slice())
        {
            self.processes.update(cx, |page, cx| page.refresh_view(cx));
        }
        let p = ui.p;
        let title = Page::Processes.info(s.language, s.mode).title;
        let (count, apps) = self.processes.read(cx).counts();
        let subtitle = match s.mode {
            UiMode::Base => format!("{} · {apps} app", tr.processes_base_subtitle),
            UiMode::Pro => tr
                .processes_pro_subtitle
                .replace("{n}", &count.to_string())
                .replace("{s}", &refresh_label(s.refresh_ms)),
        };
        let owners = [
            ProcessFilter::All,
            ProcessFilter::Windows,
            ProcessFilter::NotWindows,
        ];
        let filter = crate::services_page::owner_filter(
            "process-filter",
            tr.filter_all,
            owners.map(|filter| (filter, self.processes.read(cx).how_many(filter, s.mode))),
            s.processes.filter,
            ui,
            cx,
            |filter, cx| settings_store::update(cx, |s| s.processes.filter = filter),
        );
        let armed = self
            .explorer_armed
            .is_some_and(|since| since.elapsed() < CONFIRM_FOR);
        let restart = div()
            .id("restart-explorer-tip")
            .safe_tooltip(cx, move |window, cx| {
                Tooltip::new(tr.restart_explorer_tip).build(window, cx)
            })
            .child(button(
                "restart-explorer",
                if armed {
                    tr.restart_explorer_confirm
                } else {
                    tr.restart_explorer
                },
                Some(IconName::RotateCw),
                if armed {
                    ButtonKind::Danger
                } else {
                    ButtonKind::Secondary
                },
                cx.listener(|this, _: &ClickEvent, _, cx| this.restart_explorer_clicked(cx)),
                ui,
                cx,
            ));
        // Pro: every process, or one row per app opening into its processes.
        let view = (s.mode == UiMode::Pro).then(|| {
            segmented_with_icons(
                "process-view",
                vec![
                    (true, tr.process_view_by_app.into(), IconName::Layers),
                    (false, tr.process_view_list.into(), IconName::List),
                ],
                s.processes.grouped,
                ui,
                cx,
                |grouped, cx| settings_store::update(cx, |s| s.processes.grouped = grouped),
            )
        });
        // Pro: the chosen row's actions, also without a right click.
        let selected = (s.mode == UiMode::Pro)
            .then(|| self.processes.read(cx).selected(cx))
            .flatten();
        let actions = selected.map(|process| {
            div()
                .id("process-actions-tip")
                .safe_tooltip(cx, move |window, cx| {
                    Tooltip::new(tr.process_actions_tip).build(window, cx)
                })
                .child(small_button(
                    "process-actions",
                    tr.process_actions,
                    Some(IconName::EllipsisVertical),
                    ButtonKind::Secondary,
                    cx.listener(move |this, event: &ClickEvent, _, cx| {
                        this.open_process_menu(process.clone(), None, event.position(), cx)
                    }),
                    ui,
                    cx,
                ))
        });
        let top = v_flex()
            .w_full()
            .gap_4()
            .child(crate::widgets::page_header_with(
                title, subtitle, restart, &p,
            ))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        crate::widgets::search_box(
                            "process-search",
                            &self.process_query,
                            false,
                            tr.programs_clear_search,
                            window,
                            ui,
                            cx,
                        )
                        .flex_1()
                        .min_w(size_px(220.)),
                    )
                    .child(filter)
                    .children(view)
                    .children(actions),
            )
            .children(notice_banner(notice(cx), &p))
            .children(self.admin_callout(ui, tr, cx));
        // Base: as wide as the list under it.
        let top = match s.mode {
            UiMode::Base => top.max_w(size_px(PAGE_MAX_WIDTH)).mx_auto(),
            UiMode::Pro => top,
        };
        // The list has its own margins.
        let page = v_flex()
            .min_w_0()
            .child(div().w_full().flex_shrink_0().px_7().pt_7().child(top))
            .child(
                div()
                    .flex_1()
                    .min_h(size_px(LIST_MIN_HEIGHT))
                    .child(self.processes.clone()),
            );
        list_page("processes-page", page, &ui.scroll)
    }

    /// First click: asks for a second one (for 4 s). Second click: restarts.
    fn restart_explorer_clicked(&mut self, cx: &mut Context<Self>) {
        let armed = self
            .explorer_armed
            .is_some_and(|since| since.elapsed() < CONFIRM_FOR);
        if armed {
            self.explorer_armed = None;
            self.restart_explorer(cx);
        } else {
            self.explorer_armed = Some(Instant::now());
            // Back to the normal label when no second click comes.
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(CONFIRM_FOR).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        cx.notify();
    }

    /// Restarts Windows Explorer away from the window's thread: it can take a
    /// few seconds.
    fn restart_explorer(&mut self, cx: &mut Context<Self>) {
        let tr = tr(cx);
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async { system::restart_explorer() })
                .await;
            cx.update(|cx| match result {
                Ok(()) => settings_store::set_notice_in(
                    cx,
                    LogTag::Processes,
                    tr.explorer_restarted,
                    true,
                ),
                Err(error) => settings_store::set_failure_in(cx, LogTag::Processes, error),
            });
        })
        .detach();
    }

    /// Says why an action on a process didn't happen.
    fn process_failed(
        &mut self,
        process: &ProcessInfo,
        error: ProcessError,
        protected: &str,
        cx: &mut Context<Self>,
    ) {
        let tr = tr(cx);
        match error {
            ProcessError::Protected => settings_store::set_notice_in(
                cx,
                LogTag::Processes,
                protected.replace("{name}", &process.name),
                false,
            ),
            // The page then offers to start the app again as administrator.
            ProcessError::NeedsAdmin => {
                self.admin_needed = true;
                settings_store::set_notice_in(
                    cx,
                    LogTag::Processes,
                    tr.process_needs_admin.replace("{name}", &process.name),
                    false,
                )
            }
            ProcessError::Gone => settings_store::set_notice_in(
                cx,
                LogTag::Processes,
                tr.process_gone.replace("{name}", &process.name),
                false,
            ),
            ProcessError::Failed(detail) => {
                settings_store::set_failure_in(cx, LogTag::Processes, detail)
            }
        }
    }

    /// Looks, off the window's thread, for the program's shortcuts on the
    /// desktop, in Start and on the taskbar, so the menu offers only what is missing.
    pub(super) fn check_process_shortcuts(&mut self, cx: &mut Context<Self>) {
        let Some(menu) = &self.process_menu else {
            return;
        };
        let Some(path) = menu.process.exe_path.clone() else {
            return;
        };
        let pid = menu.process.pid;
        let name = self.processes.read(cx).program_name(&menu.process);
        let task = cx
            .background_executor()
            .spawn(async move { afla_system::shortcuts::existing(&path, &name) });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(menu) = &mut this.process_menu
                    && menu.process.pid == pid
                {
                    menu.shortcuts = Some(found);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Takes the chosen program off the taskbar (Windows lets apps unpin, not pin).
    fn unpin_process(&mut self, link: std::path::PathBuf, cx: &mut Context<Self>) {
        let Some(menu) = self.process_menu.take() else {
            return;
        };
        let name = self.processes.read(cx).program_name(&menu.process);
        let task = cx
            .background_executor()
            .spawn(async move { afla_system::shortcuts::unpin_from_taskbar(&link) });
        cx.spawn(async move |_, cx| {
            let result = task.await;
            cx.update(|cx| {
                let tr = crate::i18n::tr(cx);
                match result {
                    Ok(()) => settings_store::set_notice_in(
                        cx,
                        LogTag::Processes,
                        tr.process_unpinned.replace("{name}", &name),
                        true,
                    ),
                    Err(error) => {
                        settings_store::set_failure_in(cx, LogTag::Processes, error);
                        settings_store::show_tip(cx, tr.process_unpin_tip.replace("{name}", &name));
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// A shortcut to the chosen program on the desktop or in Start (its
    /// "All apps" list), named after the program; one there already is kept.
    fn create_process_shortcut(&mut self, place: Place, cx: &mut Context<Self>) {
        let Some(menu) = self.process_menu.take() else {
            return;
        };
        let Some(path) = menu.process.exe_path.clone() else {
            return;
        };
        let name = self.processes.read(cx).program_name(&menu.process);
        let tr = crate::i18n::tr(cx);
        match afla_system::shortcuts::create(&path, &name, place) {
            Ok(_) => {
                let done = match place {
                    Place::Desktop => tr.process_shortcut_desktop_done,
                    Place::StartMenu => tr.process_shortcut_start_done,
                };
                settings_store::set_notice_in(
                    cx,
                    LogTag::Processes,
                    done.replace("{name}", &name),
                    true,
                );
            }
            Err(error) => settings_store::set_failure_in(cx, LogTag::Processes, error),
        }
        cx.notify();
    }

    fn set_process_priority(&mut self, priority: Priority, cx: &mut Context<Self>) {
        let Some(menu) = self.process_menu.take() else {
            return;
        };
        let process = menu.process;
        match system::set_priority(&process, priority) {
            // Pro has a part with the administrator's rights: it can.
            Err(ProcessError::NeedsAdmin) => {
                let job = resident_link::process_priority(cx, &process, priority);
                cx.spawn(async move |this, cx| {
                    let answer = job.answer.await.unwrap_or(Err(TweakError::NoResident));
                    let result = match answer {
                        Ok(_) => Ok(()),
                        Err(TweakError::NoResident) => Err(ProcessError::NeedsAdmin),
                        Err(TweakError::Failed(error)) if error == system::GONE => {
                            Err(ProcessError::Gone)
                        }
                        Err(TweakError::Failed(error)) if error == system::PROTECTED => {
                            Err(ProcessError::Protected)
                        }
                        Err(error) => Err(ProcessError::Failed(
                            cx.update(|cx| resident_link::error_text(cx, error)),
                        )),
                    };
                    let _ = this.update(cx, |this, cx| {
                        this.priority_answered(&process, priority, result, cx);
                        cx.notify();
                    });
                })
                .detach();
            }
            result => self.priority_answered(&process, priority, result, cx),
        }
    }

    fn priority_answered(
        &mut self,
        process: &ProcessInfo,
        priority: Priority,
        result: Result<(), ProcessError>,
        cx: &mut Context<Self>,
    ) {
        let tr = tr(cx);
        match result {
            Ok(()) => settings_store::set_notice_in(
                cx,
                LogTag::Processes,
                tr.process_priority_set
                    .replace("{name}", &process.name)
                    .replace("{priority}", priority_label(priority, tr)),
                true,
            ),
            Err(error) => self.process_failed(process, error, tr.process_protected_priority, cx),
        }
    }

    fn end_process_clicked(&mut self, cx: &mut Context<Self>) {
        let Some(menu) = self.process_menu.as_mut() else {
            return;
        };
        if menu.armed != Some(Armed::End) {
            menu.armed = Some(Armed::End);
            return;
        }
        let process = menu.process.clone();
        self.process_menu = None;
        let tr = tr(cx);
        match system::end_process(&process) {
            Ok(()) => {
                settings_store::set_notice_in(
                    cx,
                    LogTag::Processes,
                    tr.process_ended.replace("{name}", &process.name),
                    true,
                );
                self.processes
                    .update(cx, |page, cx| page.forget(process.pid, cx));
            }
            Err(error) => self.process_failed(&process, error, tr.process_protected_end, cx),
        }
    }

    fn menu_restart_explorer_clicked(&mut self) -> bool {
        let Some(menu) = self.process_menu.as_mut() else {
            return false;
        };
        if menu.armed != Some(Armed::RestartExplorer) {
            menu.armed = Some(Armed::RestartExplorer);
            return false;
        }
        self.process_menu = None;
        true
    }

    /// The actions menu, at the right click (or under the Actions button).
    pub(super) fn process_context_menu(
        &self,
        window: &Window,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.process_menu.as_ref()?;
        let p = ui.p;
        let process = &menu.process;
        let explorer = is_explorer(process, &system::windows_dir());
        let has_path = process.exe_path.is_some();

        let mut rows: Vec<AnyElement> = Vec::new();
        if has_path {
            rows.push(self.menu_row(
                "process-open-location",
                IconName::FolderOpen,
                tr.process_open_location.into(),
                None,
                ui,
                cx,
                |this, _, cx| {
                    if let Some(path) = this
                        .process_menu
                        .take()
                        .and_then(|menu| menu.process.exe_path)
                        && let Err(error) = system::show_in_folder(&path)
                    {
                        settings_store::set_failure_in(cx, LogTag::Processes, error);
                    }
                },
            ));
        }
        // Programs that aren't part of Windows: a shortcut on the desktop or in
        // Start. Not for Store apps (WindowsApps): a plain shortcut to their
        // file often doesn't start them.
        let packaged = process.exe_path.as_ref().is_some_and(|path| {
            path.to_string_lossy()
                .to_lowercase()
                .contains("\\windowsapps\\")
        });
        // Offered only once the check says what is missing (it takes a moment).
        let existing = menu.shortcuts.clone();
        if has_path
            && process.kind != ProcessKind::Windows
            && !packaged
            && let Some(existing) = existing
        {
            for (key, icon, label, place, there) in [
                (
                    "process-shortcut-desktop",
                    IconName::MonitorUp,
                    tr.process_shortcut_desktop,
                    Place::Desktop,
                    existing.desktop,
                ),
                (
                    "process-shortcut-start",
                    IconName::LayoutGrid,
                    tr.process_shortcut_start,
                    Place::StartMenu,
                    existing.start,
                ),
            ] {
                if !there {
                    rows.push(self.menu_row(
                        key,
                        icon,
                        label.into(),
                        None,
                        ui,
                        cx,
                        move |this, _, cx| this.create_process_shortcut(place, cx),
                    ));
                }
            }
            match existing.taskbar {
                // Pinned: it can come off.
                Some(link) => rows.push(self.menu_row(
                    "process-taskbar-unpin",
                    IconName::PinOff,
                    tr.process_unpin.into(),
                    None,
                    ui,
                    cx,
                    move |this, _, cx| this.unpin_process(link.clone(), cx),
                )),
                // Only the user can pin (Windows lets no app do it); a program
                // with a window is already on the taskbar to right-click.
                None if process.kind == ProcessKind::App => rows.push(self.menu_row(
                    "process-taskbar-hint",
                    IconName::Pin,
                    tr.process_taskbar.into(),
                    None,
                    ui,
                    cx,
                    |this, _, cx| {
                        if let Some(menu) = this.process_menu.take() {
                            let name = this.processes.read(cx).program_name(&menu.process);
                            let tr = crate::i18n::tr(cx);
                            settings_store::show_tip(
                                cx,
                                tr.process_taskbar_tip.replace("{name}", &name),
                            );
                        }
                    },
                )),
                None => {}
            }
        }
        // An app's row: only the app's entries above.
        if menu.group.is_none() {
            self.single_process_rows(menu, explorer, &mut rows, ui, tr, cx);
        }

        // Kept inside the window.
        let factor = settings(cx).text_factor();
        let viewport = window.viewport_size();
        let width = px(300. * factor);
        let height = px((72. + 38. * rows.len() as f32) * factor);
        let x = menu
            .position
            .x
            .min(viewport.width - width - px(8.))
            .max(px(8.));
        let y = menu
            .position
            .y
            .min(viewport.height - height - px(8.))
            .max(px(8.));
        let header =
            v_flex()
                .px_3()
                .pt_2()
                .pb_1()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(process.name.clone()),
                )
                .child(div().text_xs().text_color(p.dim).font_family(MONO).child(
                    match menu.group {
                        Some(count) => format!("{count} {}", tr.processes_word),
                        None => format!("PID {}", process.pid),
                    },
                ));
        self.process_menu_panel(header, rows, x, y, width, ui, cx)
    }

    /// The entries for one process: its priority, Restart Explorer (for
    /// Explorer) and End.
    fn single_process_rows(
        &self,
        menu: &ProcessMenu,
        explorer: bool,
        rows: &mut Vec<AnyElement>,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) {
        let p = ui.p;
        let process = &menu.process;
        rows.push(
            eyebrow(tr.col_priority, &p)
                .px_3()
                .pt_2()
                .pb_1()
                .into_any_element(),
        );
        for (index, priority) in Priority::CHOICES.into_iter().enumerate() {
            let current = process.priority == Some(priority);
            let label = if current {
                format!("{} · {}", priority_label(priority, tr), tr.priority_current)
            } else {
                priority_label(priority, tr).to_string()
            };
            rows.push(self.menu_row(
                PRIORITY_KEYS[index],
                priority_icon(priority),
                label.into(),
                current.then_some(p.accent),
                ui,
                cx,
                move |this, _, cx| this.set_process_priority(priority, cx),
            ));
        }
        rows.push(
            div()
                .mx_2()
                .my_1()
                .h(px(1.))
                .bg(p.border)
                .into_any_element(),
        );
        if explorer {
            let armed = menu.armed == Some(Armed::RestartExplorer);
            rows.push(
                self.menu_row(
                    "process-restart-explorer",
                    IconName::RotateCw,
                    if armed {
                        tr.restart_explorer_confirm
                    } else {
                        tr.restart_explorer
                    }
                    .into(),
                    armed.then_some(p.danger),
                    ui,
                    cx,
                    |this, _, cx| {
                        if this.menu_restart_explorer_clicked() {
                            this.restart_explorer(cx);
                        }
                    },
                ),
            );
        }
        let armed = menu.armed == Some(Armed::End);
        rows.push(
            self.menu_row(
                "process-end",
                IconName::CircleX,
                if armed {
                    tr.process_end_confirm
                } else {
                    tr.process_end
                }
                .into(),
                Some(p.accent),
                ui,
                cx,
                |this, _, cx| this.end_process_clicked(cx),
            ),
        );
    }

    /// The menu's panel at `x`, `y`, over a backdrop that closes it.
    #[allow(clippy::too_many_arguments)]
    fn process_menu_panel(
        &self,
        header: Div,
        rows: Vec<AnyElement>,
        x: Pixels,
        y: Pixels,
        width: Pixels,
        ui: &Ui,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = ui.p;
        let panel = floating_panel(&p)
            .id("process-menu")
            .absolute()
            .left(x)
            .top(y)
            .w(width)
            .occlude()
            .child(header)
            .children(rows);
        let close = |this: &mut Self, cx: &mut Context<Self>| {
            this.process_menu = None;
            cx.notify();
        };
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    // A click anywhere else closes the menu. No dimming (see `modal`).
                    div()
                        .id("process-menu-backdrop")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| close(this, cx)),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| close(this, cx)),
                        ),
                )
                .child(panel)
                .into_any_element(),
        )
    }
}

/// The columns menu's keys (the hover glow needs fixed keys): the row, and
/// its "earlier" and "later" buttons.
fn column_keys(column: ProcessColumn) -> (&'static str, &'static str, &'static str) {
    match column {
        ProcessColumn::Name => ("column-name", "column-name-up", "column-name-down"),
        ProcessColumn::Cpu => ("column-cpu", "column-cpu-up", "column-cpu-down"),
        ProcessColumn::Memory => ("column-memory", "column-memory-up", "column-memory-down"),
        ProcessColumn::Gpu => ("column-gpu", "column-gpu-up", "column-gpu-down"),
        ProcessColumn::Priority => (
            "column-priority",
            "column-priority-up",
            "column-priority-down",
        ),
        ProcessColumn::Pid => ("column-pid", "column-pid-up", "column-pid-down"),
        ProcessColumn::Author => ("column-author", "column-author-up", "column-author-down"),
        ProcessColumn::Type => ("column-type", "column-type-up", "column-type-down"),
        ProcessColumn::Path => ("column-path", "column-path-up", "column-path-down"),
    }
}

fn column_label(column: ProcessColumn, tr: &'static Tr) -> &'static str {
    match column {
        ProcessColumn::Name => tr.col_name,
        ProcessColumn::Cpu => "CPU",
        ProcessColumn::Memory => tr.col_memory,
        ProcessColumn::Gpu => "GPU",
        ProcessColumn::Priority => tr.col_priority,
        ProcessColumn::Pid => "PID",
        ProcessColumn::Author => tr.col_author,
        ProcessColumn::Type => tr.col_type,
        ProcessColumn::Path => tr.col_path,
    }
}

impl AflaApp {
    /// After an action Windows refused for lack of administrator rights: says
    /// so and offers to start the app again as administrator.
    fn admin_callout(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> Option<Div> {
        if !self.admin_needed || system::is_elevated() {
            return None;
        }
        let p = ui.p;
        Some(
            h_flex()
                .w_full()
                .flex_wrap()
                .gap_3()
                .items_center()
                .px_4()
                .py_3()
                .rounded(px(R_TILE))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(
                    Icon::new(IconName::ShieldAlert)
                        .size(size_px(18.))
                        .text_color(p.danger),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .text_color(p.muted)
                        .child(tr.admin_hint),
                )
                .child(small_button(
                    "admin-restart",
                    tr.admin_restart,
                    Some(IconName::ShieldCheck),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| this.restart_as_admin(cx)),
                    ui,
                    cx,
                )),
        )
    }

    /// Windows asks the user; if they agree, the new copy opens and this one closes.
    /// Away from the window's thread: ShellExecute waits for Windows' prompt
    /// and runs the window's messages meanwhile.
    fn restart_as_admin(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async { system::relaunch_as_admin() })
                .await;
            cx.update(|cx| match result {
                Ok(true) => cx.quit(),
                // The user said no in Windows' prompt: nothing to report.
                Ok(false) => {}
                Err(error) => settings_store::set_failure_in(cx, LogTag::Processes, error),
            });
        })
        .detach();
    }

    /// One "earlier" or "later" button of the columns menu; grey and still
    /// when the column is already first or last.
    #[allow(clippy::too_many_arguments)]
    fn column_mover(
        &self,
        key: &'static str,
        icon: IconName,
        tip: &'static str,
        from: usize,
        to: Option<usize>,
        ui: &Ui,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let button = div()
            .id(key)
            .size(size_px(28.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .safe_tooltip(cx, move |window, cx| Tooltip::new(tip).build(window, cx))
            .child(
                Icon::new(icon)
                    .size(size_px(15.))
                    .text_color(if to.is_some() {
                        p.muted
                    } else {
                        p.border_strong
                    }),
            );
        match to {
            Some(to) => glow(
                button
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        settings_store::update(cx, |s| s.processes.columns.move_column(from, to));
                    })),
                key,
                GlowKind::Control,
                Rest::on(p.surface),
                ui,
                cx,
            ),
            None => button.border_color(p.surface).into_any_element(),
        }
    }

    /// The columns menu (right click on a title): every column with a box to
    /// show or hide it (Name always stays) and buttons to move it earlier or
    /// later; at the bottom, back to the default columns.
    pub(super) fn columns_context_menu(
        &self,
        window: &Window,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let position = self.columns_menu?;
        let p = ui.p;
        let view = settings(cx).processes;
        let all = view.columns.all();
        let last = all.len() - 1;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, column) in all.into_iter().enumerate() {
            let (key, up_key, down_key) = column_keys(column);
            let shown = !view.hidden.contains(column);
            let fixed = column == ProcessColumn::Name;
            let tick = div()
                .size(size_px(16.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .border_color(if shown { p.accent } else { p.border_strong })
                .when(shown, |tick| {
                    tick.bg(p.accent_fill).child(
                        Icon::new(IconName::Check)
                            .size(size_px(12.))
                            .text_color(p.on_accent),
                    )
                });
            let toggle = h_flex()
                .id(key)
                .flex_1()
                .min_w_0()
                .h(size_px(34.))
                .px_2()
                .gap_3()
                .items_center()
                .rounded(px(R_CONTROL))
                .border_1()
                .text_sm()
                .child(tick)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(if shown { p.text } else { p.muted })
                        .child(column_label(column, tr)),
                );
            let toggle = if fixed {
                toggle.border_color(p.surface).into_any_element()
            } else {
                glow(
                    toggle.cursor_pointer().on_click(cx.listener(
                        move |_, _: &ClickEvent, _, cx| {
                            settings_store::update(cx, |s| s.processes.hidden.toggle(column));
                        },
                    )),
                    key,
                    GlowKind::Control,
                    Rest::on(p.surface),
                    ui,
                    cx,
                )
            };
            let up = self.column_mover(
                up_key,
                IconName::ChevronUp,
                tr.column_up,
                index,
                index.checked_sub(1),
                ui,
                cx,
            );
            let down = self.column_mover(
                down_key,
                IconName::ChevronDown,
                tr.column_down,
                index,
                (index < last).then_some(index + 1),
                ui,
                cx,
            );
            rows.push(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(toggle)
                    .child(up)
                    .child(down)
                    .into_any_element(),
            );
        }
        let reset = self.menu_row(
            "columns-reset",
            IconName::RotateCcw,
            tr.columns_reset.into(),
            None,
            ui,
            cx,
            |_, _, cx| {
                settings_store::update(cx, |s| {
                    s.processes.columns = Default::default();
                    s.processes.hidden = Default::default();
                    s.processes.widths = Default::default();
                });
            },
        );

        let factor = settings(cx).text_factor();
        let viewport = window.viewport_size();
        let width = px(300. * factor);
        let height = px((110. + 36. * all.len() as f32) * factor);
        let x = position.x.min(viewport.width - width - px(8.)).max(px(8.));
        let y = position
            .y
            .min(viewport.height - height - px(8.))
            .max(px(8.));
        let panel = floating_panel(&p)
            .id("columns-menu")
            .absolute()
            .left(x)
            .top(y)
            .w(width)
            .occlude()
            .child(
                v_flex()
                    .px_3()
                    .pt_2()
                    .pb_1()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr.columns_menu_title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.dim)
                            .child(tr.columns_menu_hint),
                    ),
            )
            .children(rows)
            .child(div().mx_2().my_1().h(px(1.)).bg(p.border))
            .child(reset);
        let close = |this: &mut Self, cx: &mut Context<Self>| {
            this.columns_menu = None;
            cx.notify();
        };
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    // A click anywhere else closes the menu. No dimming (see `modal`).
                    div()
                        .id("columns-menu-backdrop")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| close(this, cx)),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| close(this, cx)),
                        ),
                )
                .child(panel)
                .into_any_element(),
        )
    }
}
