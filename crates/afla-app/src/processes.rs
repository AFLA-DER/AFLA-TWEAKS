//! Processes. Base: running apps with icons and plain names. Pro: every process
//! in a table: a click on a header sorts by it (highest first, a second click
//! turns it around), headers can be dragged to reorder the columns, and a right
//! click on a row opens its actions. The page's header, filter, buttons and the
//! actions menu are drawn by the app (`app/process_menu.rs`).

use std::collections::HashSet;
use std::path::PathBuf;

use afla_core::processes::{
    ColumnWidths, Priority, ProcessColumn, ProcessFilter, ProcessKind, ProcessRow, ProcessSort,
    fit_widths, grouped_rows, matches_query,
};
use afla_core::settings::{Language, UiMode};
use afla_core::{ProcessInfo, format, group_by_app};
use gpui_kit::assets::IconName;
use gpui_kit::component::table::{Column, DataTable, TableDelegate, TableEvent, TableState};
use gpui_kit::component::{Icon, Sizable as _, Size, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::{Tr, for_language, tr};
use crate::monitor::{ExeCache, friendly_name, icon_for};
use crate::pages::Page;
use crate::settings_store::settings;
use crate::theme::Palette;
use crate::widgets::{
    MONO, app_icon, card, list_row, page, row_text, size_px, table_rail, table_row, usage_bar,
};

/// What kind of process, in words.
pub fn kind_label(kind: ProcessKind, tr: &Tr) -> &'static str {
    match kind {
        ProcessKind::App => tr.kind_app,
        ProcessKind::Background => tr.kind_background,
        ProcessKind::Windows => tr.kind_windows,
    }
}

/// A priority class in words.
pub fn priority_label(priority: Priority, tr: &Tr) -> &'static str {
    match priority {
        Priority::Realtime => tr.priority_realtime,
        Priority::High => tr.priority_high,
        Priority::AboveNormal => tr.priority_above_normal,
        Priority::Normal => tr.priority_normal,
        Priority::BelowNormal => tr.priority_below_normal,
        Priority::Idle => tr.priority_idle,
    }
}

pub struct ProcessTable {
    /// The processes to show (already filtered and searched).
    source: Vec<ProcessInfo>,
    /// The table's rows: processes, or apps with their open processes.
    rows: Vec<ProcessRow>,
    /// One row per app (Settings: "By app").
    grouped: bool,
    /// Apps whose processes are listed under them.
    expanded: HashSet<String>,
    /// While a search is typed every app with a match is open.
    searching: bool,
    exe: ExeCache,
    columns: Vec<Column>,
    /// Language, text size (percent) and shown columns the headers were built for.
    style: Option<(Language, u16, Vec<ProcessColumn>)>,
    /// The columns shown, in order.
    order: Vec<ProcessColumn>,
    sort: ProcessSort,
    /// Widths the user dragged columns to, at 100% text size (kept in the settings).
    widths: ColumnWidths,
    /// Width the table has (window pixels, without the scrollbar), once measured:
    /// the columns are fitted to it.
    available: Option<f32>,
    /// The selected process, followed by its PID while the rows re-sort.
    selected: Option<u32>,
    /// A right click on a title asks for the columns menu, here.
    columns_menu_at: Option<Point<Pixels>>,
}

/// Width of the space before an app's icon in the grouped table: the arrow of
/// an app, the branches of its processes.
const TREE_WIDTH: f32 = 22.;

impl ProcessTable {
    fn new() -> Self {
        Self {
            source: Vec::new(),
            rows: Vec::new(),
            grouped: false,
            // Development builds only: AFLA_DEV_PROCESS_OPEN=<name.exe> opens that app.
            expanded: crate::app::dev_env("AFLA_DEV_PROCESS_OPEN")
                .map(|name| name.to_lowercase())
                .into_iter()
                .collect(),
            searching: false,
            exe: Default::default(),
            columns: Vec::new(),
            style: None,
            order: Vec::new(),
            sort: ProcessSort::default(),
            widths: ColumnWidths::default(),
            available: None,
            selected: None,
            columns_menu_at: None,
        }
    }

    /// Rebuilds the headers for this language, text size and column order.
    /// Returns true when they changed.
    fn set_style(
        &mut self,
        language: Language,
        text_scale: u16,
        order: Vec<ProcessColumn>,
    ) -> bool {
        if let Some((same_language, same_scale, same_order)) = &self.style
            && (*same_language, *same_scale) == (language, text_scale)
            && *same_order == order
        {
            return false;
        }
        self.style = Some((language, text_scale, order.clone()));
        self.order = order;
        self.rebuild_columns();
        true
    }

    fn rebuild_columns(&mut self) {
        let Some((language, text_scale, _)) = &self.style else {
            return;
        };
        let (language, text_scale) = (*language, *text_scale);
        let tr = for_language(language);
        let scale = f32::from(text_scale) / 100.0;
        // Dragged widths stay; the other columns share the rest of the table's
        // width, so it fits the window with no sideways scrolling.
        let defaults: Vec<f32> = self
            .order
            .iter()
            .map(|c| c.default_width() * scale)
            .collect();
        let mins: Vec<f32> = self.order.iter().map(|c| c.min_width() * scale).collect();
        let fixed: Vec<Option<f32>> = self
            .order
            .iter()
            .map(|c| self.widths.get(*c).map(|width| f32::from(width) * scale))
            .collect();
        let fitted = match self.available {
            Some(available) => fit_widths(&defaults, &mins, &fixed, available),
            None => (0..defaults.len())
                .map(|i| fixed[i].unwrap_or(defaults[i]))
                .collect(),
        };
        self.columns = self
            .order
            .iter()
            .zip(fitted)
            .map(|(column, width)| self.header(*column, tr, px(width)))
            .collect();
    }

    fn header(&self, column: ProcessColumn, tr: &Tr, width: Pixels) -> Column {
        let (id, label, numbers) = match column {
            ProcessColumn::Name => ("name", tr.col_name, false),
            ProcessColumn::Cpu => ("cpu", "CPU", true),
            ProcessColumn::Memory => ("memory", tr.col_memory, true),
            ProcessColumn::Gpu => ("gpu", "GPU", true),
            ProcessColumn::Priority => ("priority", tr.col_priority, false),
            ProcessColumn::Pid => ("pid", "PID", true),
            ProcessColumn::Author => ("author", tr.col_author, false),
            ProcessColumn::Type => ("type", tr.col_type, false),
            ProcessColumn::Path => ("path", tr.col_path, false),
        };
        let header = Column::new(id, label)
            .width(width)
            .when(numbers, |header| header.text_right())
            // The name cells fill the row's height, so the branches of the
            // grouped table join from one row to the next.
            .when(column == ProcessColumn::Name, |header| {
                header.paddings(Edges {
                    top: px(0.),
                    bottom: px(0.),
                    left: px(8.),
                    right: px(8.),
                })
            });
        // No gpui-kit sort icon: render_th draws the title, with its arrow
        // only on the sorted column, and sorts when it's clicked.
        header
    }

    fn set_rows(&mut self, rows: Vec<ProcessInfo>, grouped: bool, searching: bool) {
        self.source = rows;
        self.grouped = grouped;
        self.searching = searching;
        self.arrange();
    }

    /// Sorts the processes and, by app, gathers them under their apps.
    fn arrange(&mut self) {
        self.rows = if self.grouped {
            let open = if self.searching {
                self.source
                    .iter()
                    .map(|process| process.name.to_lowercase())
                    .collect()
            } else {
                self.expanded.clone()
            };
            grouped_rows(&self.source, self.sort, &open)
        } else {
            let mut list = self.source.clone();
            self.sort.apply(&mut list);
            list.into_iter().map(ProcessRow::Single).collect()
        };
    }

    /// A click on a column's title (or its arrow): sorts by it, highest first;
    /// on the same column, the other way round. Kept for the next start.
    fn sort_by(&mut self, col_ix: usize, cx: &mut App) -> bool {
        let Some(column) = self.order.get(col_ix).copied() else {
            return false;
        };
        self.sort = self.sort.clicked(column);
        let sort = self.sort;
        crate::settings_store::save_view(cx, |s| s.processes.sort = sort);
        self.arrange();
        self.rebuild_columns();
        true
    }

    /// Opens or closes an app's list of processes.
    fn toggle(&mut self, key: &str) {
        if !self.expanded.remove(key) {
            self.expanded.insert(key.to_string());
        }
        self.arrange();
    }

    /// The process of a row (not an app's summary row).
    fn process_at(&self, row: usize) -> Option<&ProcessInfo> {
        match self.rows.get(row)? {
            ProcessRow::Single(process) | ProcessRow::Member { process, .. } => Some(process),
            ProcessRow::Group(_) => None,
        }
    }

    /// Where the selected process is now.
    fn selected_index(&self) -> Option<usize> {
        let pid = self.selected?;
        (0..self.rows.len()).find(|row| self.process_at(*row).is_some_and(|p| p.pid == pid))
    }

    fn text(&self, row: usize, column: ProcessColumn, tr: &Tr) -> String {
        let (process, group) = match self.rows.get(row) {
            Some(ProcessRow::Single(process) | ProcessRow::Member { process, .. }) => {
                (process, None)
            }
            Some(ProcessRow::Group(group)) => (&group.total, Some(group)),
            None => return String::new(),
        };
        match column {
            // An app: its name and how many processes it has, e.g. "Claude (14)".
            ProcessColumn::Name => match group {
                Some(group) => format!(
                    "{} ({})",
                    friendly_name(&process.name, process.exe_path.as_ref(), &self.exe),
                    group.count
                ),
                None => process.name.clone(),
            },
            ProcessColumn::Pid if group.is_some() => String::new(),
            ProcessColumn::Pid => process.pid.to_string(),
            ProcessColumn::Author => process.publisher.clone().unwrap_or_else(|| "—".to_string()),
            ProcessColumn::Type => kind_label(process.kind, tr).to_string(),
            ProcessColumn::Cpu => format::percent(process.cpu_percent),
            // Protected system processes report 0 without administrator rights.
            ProcessColumn::Memory if process.memory_bytes == 0 => "—".to_string(),
            ProcessColumn::Memory => format::bytes(process.memory_bytes),
            ProcessColumn::Gpu => process
                .gpu_percent
                .map(format::percent)
                .unwrap_or_else(|| "—".to_string()),
            ProcessColumn::Priority => process
                .priority
                .map(|priority| priority_label(priority, tr).to_string())
                .unwrap_or_else(|| "—".to_string()),
            ProcessColumn::Path => process
                .exe_path
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| tr.not_available.to_string()),
        }
    }

    /// Before the icon in the grouped table: an app's arrow (with the start of
    /// its trunk when open), or a process's branch off the trunk.
    fn tree(&self, row: usize, p: &Palette) -> Option<Div> {
        if !self.grouped {
            return None;
        }
        let line = p.accent.opacity(0.7);
        let space = div()
            .relative()
            .h_full()
            .w(size_px(TREE_WIDTH))
            .flex_shrink_0();
        let trunk_x = size_px(7.);
        Some(match self.rows.get(row)? {
            ProcessRow::Group(group) => space
                .flex()
                .items_center()
                .child(
                    Icon::new(if group.expanded {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .size(size_px(15.))
                    .text_color(p.accent),
                )
                .when(group.expanded, |space| {
                    space.child(
                        div()
                            .absolute()
                            .left(trunk_x)
                            .top(relative(0.75))
                            .bottom_0()
                            .w(px(1.5))
                            .bg(line),
                    )
                }),
            ProcessRow::Member { last, .. } => space
                // The trunk: through the row, or down to the branch on the last one.
                .child(
                    div()
                        .absolute()
                        .left(trunk_x)
                        .top_0()
                        .when(*last, |trunk| trunk.h(relative(0.5)))
                        .when(!*last, |trunk| trunk.bottom_0())
                        .w(px(1.5))
                        .bg(line),
                )
                // The branch, out to the icon.
                .child(
                    div()
                        .absolute()
                        .left(trunk_x)
                        .top(relative(0.5))
                        .right(size_px(2.))
                        .h(px(1.5))
                        .bg(line),
                ),
            ProcessRow::Single(_) => space,
        })
    }
}

impl TableDelegate for ProcessTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        self.columns[col_ix].clone()
    }

    /// The whole title sorts with one click (gpui-kit would only sort from its
    /// small icon, and a click on the title would just pick the column): from
    /// the highest first, a second click from the lowest. Only the sorted
    /// column shows its arrow.
    fn render_th(
        &mut self,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let (name, right) = self
            .columns
            .get(col_ix)
            .map(|column| (column.name.clone(), column.align == TextAlign::Right))
            .unwrap_or_default();
        let sorted =
            (self.order.get(col_ix) == Some(&self.sort.column)).then_some(self.sort.descending);
        let p = *cx.global::<crate::theme::Palette>();
        div()
            .id(("process-column-title", col_ix))
            .w_full()
            .cursor_pointer()
            // Written as the titles of the app's other lists.
            .text_xs()
            .text_color(if sorted.is_some() { p.text } else { p.dim })
            .child(crate::widgets::sort_title(
                name.to_uppercase().into(),
                sorted,
                right,
                &p,
            ))
            // A right click on any title opens the columns menu (drawn by the app).
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|state, event: &MouseDownEvent, _, cx| {
                    state.delegate_mut().columns_menu_at = Some(event.position);
                    cx.notify();
                }),
            )
            .on_click(cx.listener(move |state, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if state.delegate_mut().sort_by(col_ix, cx) {
                    state.refresh(cx);
                    if let Some(row) = state.delegate().selected_index() {
                        state.set_selected_row(row, cx);
                    }
                    cx.notify();
                }
            }))
    }

    fn move_column(
        &mut self,
        col_ix: usize,
        to_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        if col_ix >= self.order.len() || to_ix >= self.order.len() {
            return;
        }
        let column = self.order.remove(col_ix);
        self.order.insert(to_ix, column);
        let header = self.columns.remove(col_ix);
        self.columns.insert(to_ix, header);
        if let Some(style) = self.style.as_mut() {
            style.2 = self.order.clone();
        }
        // Kept with the settings (among the hidden ones too), so the order is
        // there next time.
        crate::settings_store::update(cx, |s| s.processes.move_visible(col_ix, to_ix));
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let p = *cx.global::<Palette>();
        let column = self
            .order
            .get(col_ix)
            .copied()
            .unwrap_or(ProcessColumn::Name);
        let text = self.text(row_ix, column, tr(cx));
        let row = self.rows.get(row_ix);
        let info = match row {
            Some(ProcessRow::Single(process) | ProcessRow::Member { process, .. }) => Some(process),
            Some(ProcessRow::Group(group)) => Some(&group.total),
            None => None,
        };
        let group_key = match row {
            Some(ProcessRow::Group(group)) => Some(group.key.clone()),
            _ => None,
        };
        let member = matches!(row, Some(ProcessRow::Member { .. }));
        let cell = h_flex().w_full().min_w_0().gap_2().items_center();
        match column {
            ProcessColumn::Name => {
                let icon = app_icon(
                    info.and_then(|process| icon_for(process.exe_path.as_ref(), &self.exe)),
                    if member { 14. } else { 16. },
                    &p,
                );
                let name = div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(group_key.is_some(), |name| {
                        name.font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(member, |name| name.text_color(p.muted))
                    .child(text);
                let cell = cell
                    .h_full()
                    .gap_1p5()
                    .children(self.tree(row_ix, &p))
                    .child(icon)
                    .child(name);
                match group_key {
                    // A click on an app opens or closes its processes.
                    Some(key) => cell
                        .id(("process-group", row_ix))
                        .cursor_pointer()
                        .on_click(cx.listener(move |state, _: &ClickEvent, _, cx| {
                            state.delegate_mut().toggle(&key);
                            if let Some(row) = state.delegate().selected_index() {
                                state.set_selected_row(row, cx);
                            }
                            cx.notify();
                        }))
                        .into_any_element(),
                    None => cell.into_any_element(),
                }
            }
            ProcessColumn::Path
            | ProcessColumn::Priority
            | ProcessColumn::Author
            | ProcessColumn::Type => {
                let known = info.is_some_and(|process| match column {
                    ProcessColumn::Path => process.exe_path.is_some(),
                    ProcessColumn::Priority => process.priority.is_some(),
                    ProcessColumn::Author => process.publisher.is_some(),
                    _ => true,
                });
                cell.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(if known { p.muted } else { p.dim })
                        .child(text),
                )
                .into_any_element()
            }
            _ => cell
                .justify_end()
                .font_family(MONO)
                .when(member, |cell| cell.text_color(p.muted))
                .child(text)
                .into_any_element(),
        }
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, cx: &App) -> Option<SharedString> {
        let column = self.order.get(col_ix).copied()?;
        Some(self.text(row_ix, column, tr(cx)).into())
    }
}

/// What the page tells the app.
pub enum ProcessesEvent {
    /// A right click on a process: open its actions there. On an app's row
    /// in the grouped table, `group` is how many processes it has, and
    /// `process` stands for the app (its path, its kind).
    Menu {
        process: ProcessInfo,
        group: Option<usize>,
        position: Point<Pixels>,
    },
    /// A right click on a column's title: choose and order the columns.
    ColumnsMenu { position: Point<Pixels> },
}

impl EventEmitter<ProcessesEvent> for ProcessesPage {}

pub struct ProcessesPage {
    table: Entity<TableState<ProcessTable>>,
    scroll: ScrollHandle,
    /// Every process, before the filter.
    rows: Vec<ProcessInfo>,
    /// The ones the filter keeps.
    shown: Vec<ProcessInfo>,
    exe: ExeCache,
    windows_dir: PathBuf,
    /// The filter and the "by app" choice the rows were last arranged with.
    filter: ProcessFilter,
    grouped: bool,
    /// The columns the table was last built with.
    shown_columns: Vec<ProcessColumn>,
    /// What the search box holds.
    query: String,
    /// Where the last right click was, for the actions menu.
    right_click_at: Option<Point<Pixels>>,
    /// Width of the table's card, measured when drawn: the columns fit it.
    table_width: std::rc::Rc<std::cell::Cell<Option<f32>>>,
    _subscriptions: [Subscription; 2],
}

impl ProcessesPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let s = settings(cx);
        let table = cx.new(|cx| {
            let mut delegate = ProcessTable::new();
            // As the user left it last time.
            delegate.sort = s.processes.sort;
            delegate.widths = s.processes.widths;
            delegate.set_style(s.language, s.text_scale, s.processes.visible());
            TableState::new(delegate, window, cx)
                .row_selectable(true)
                .col_movable(true)
        });
        let subscription =
            cx.subscribe(&table, |this, table, event: &TableEvent, cx| match event {
                TableEvent::SelectRow(row) => {
                    table.update(cx, |state, _| {
                        let delegate = state.delegate_mut();
                        delegate.selected = delegate.process_at(*row).map(|process| process.pid);
                    });
                    cx.notify();
                }
                TableEvent::RightClickedRow(Some(row)) => {
                    // An app's row (grouped table) opens the app's own entries,
                    // when its program file is known: no need to look for the
                    // main process among its members.
                    let target = match table.read(cx).delegate().rows.get(*row) {
                        Some(ProcessRow::Group(group)) => group
                            .total
                            .exe_path
                            .is_some()
                            .then(|| (group.total.clone(), Some(group.count))),
                        _ => table
                            .read(cx)
                            .delegate()
                            .process_at(*row)
                            .cloned()
                            .map(|process| (process, None)),
                    };
                    if let (Some((process, group)), Some(position)) = (target, this.right_click_at)
                    {
                        table.update(cx, |state, cx| {
                            state.delegate_mut().selected = group.is_none().then_some(process.pid);
                            state.set_selected_row(*row, cx);
                        });
                        cx.emit(ProcessesEvent::Menu {
                            process,
                            group,
                            position,
                        });
                    }
                }
                TableEvent::ColumnWidthsChanged(widths) => {
                    // Sent when the drag ends: kept at 100% text size, for the next start.
                    let scale = settings(cx).text_factor();
                    let saved = table.update(cx, |state, _| {
                        let delegate = state.delegate_mut();
                        // Only the columns whose width changed: the others keep
                        // following the app's own widths.
                        for (index, width) in widths.iter().enumerate() {
                            let before = delegate.columns.get(index).map(|header| header.width);
                            if let Some(column) = delegate.order.get(index).copied()
                                && before != Some(*width)
                            {
                                delegate.widths.set(column, f32::from(*width) / scale);
                            }
                        }
                        delegate.rebuild_columns();
                        delegate.widths
                    });
                    crate::settings_store::save_view(cx, |s| s.processes.widths = saved);
                    // The other columns fit around the new width at once (after
                    // this event, like the sort arrow).
                    let table = table.clone();
                    cx.defer(move |cx| table.update(cx, |state, cx| state.refresh(cx)));
                }
                _ => {}
            });
        // The table notes a right click on a title; the page passes it on.
        let columns_menu = cx.observe(&table, |_, table, cx| {
            let asked = table.update(cx, |state, _| state.delegate_mut().columns_menu_at.take());
            if let Some(position) = asked {
                cx.emit(ProcessesEvent::ColumnsMenu { position });
            }
        });
        Self {
            table,
            scroll: ScrollHandle::new(),
            rows: Vec::new(),
            shown: Vec::new(),
            exe: Default::default(),
            windows_dir: afla_system::processes::windows_dir(),
            filter: s.processes.filter,
            grouped: s.processes.grouped,
            shown_columns: s.processes.visible(),
            query: String::new(),
            right_click_at: None,
            table_width: Default::default(),
            _subscriptions: [subscription, columns_menu],
        }
    }

    /// The list's scroll position, for scrolling with the wheel button.
    pub fn scroll_handle(&self) -> ScrollHandle {
        self.scroll.clone()
    }

    pub fn set_data(&mut self, rows: Vec<ProcessInfo>, exe: ExeCache, cx: &mut Context<Self>) {
        // Who made each program comes from its file, read once into the cache.
        self.rows = rows
            .into_iter()
            .map(|mut process| {
                process.publisher = process
                    .exe_path
                    .as_ref()
                    .and_then(|path| exe.get(path))
                    .and_then(|entry| entry.company.clone());
                process
            })
            .collect();
        self.exe = exe;
        self.refresh_view(cx);
    }

    /// The program's name for people: its description, or its file name.
    pub fn program_name(&self, process: &ProcessInfo) -> String {
        friendly_name(&process.name, process.exe_path.as_ref(), &self.exe)
    }

    /// Shows only the processes matching this text (name, program description or PID).
    pub fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        if self.query != query {
            self.query = query.to_string();
            self.refresh_view(cx);
        }
    }

    /// Lists the rows again with the current settings (filter, by app,
    /// columns, language) and search.
    pub fn refresh_view(&mut self, cx: &mut Context<Self>) {
        let s = settings(cx);
        self.filter = s.processes.filter;
        self.grouped = s.processes.grouped;
        self.shown_columns = s.processes.visible();
        self.shown = self
            .kept(s.processes.filter, s.mode)
            .filter(|process| {
                let description = process
                    .exe_path
                    .as_ref()
                    .and_then(|path| self.exe.get(path))
                    .and_then(|entry| entry.description.as_deref());
                matches_query(process, description, &self.query)
            })
            .cloned()
            .collect();
        let shown = self.shown.clone();
        let exe = self.exe.clone();
        let searching = !self.query.trim().is_empty();
        self.table.update(cx, |state, cx| {
            let (relabeled, selected, had_selection) = {
                let delegate = state.delegate_mut();
                // Sort and widths as saved (they change here too after "Reset
                // columns", a preset or a backup).
                let rearranged =
                    (delegate.sort, delegate.widths) != (s.processes.sort, s.processes.widths);
                delegate.sort = s.processes.sort;
                delegate.widths = s.processes.widths;
                let mut relabeled =
                    delegate.set_style(s.language, s.text_scale, s.processes.visible());
                if rearranged && !relabeled {
                    delegate.rebuild_columns();
                    relabeled = true;
                }
                delegate.exe = exe;
                delegate.set_rows(shown, s.processes.grouped, searching);
                let selected = delegate.selected_index();
                if selected.is_none() {
                    delegate.selected = None;
                }
                (relabeled, selected, delegate.selected.is_some())
            };
            if relabeled {
                state.refresh(cx);
            }
            match selected {
                Some(row) if state.selected_row() != Some(row) => state.set_selected_row(row, cx),
                None if !had_selection && state.selected_row().is_some() => {
                    state.clear_selection(cx)
                }
                _ => {}
            }
            cx.notify();
        });
        cx.notify();
    }

    /// The filter, the "by app" choice and the columns the rows were last
    /// arranged with.
    pub fn arranged_with(&self) -> (ProcessFilter, bool, &[ProcessColumn]) {
        (self.filter, self.grouped, &self.shown_columns)
    }

    /// The selected process, if it is still running.
    pub fn selected(&self, cx: &App) -> Option<ProcessInfo> {
        let pid = self.table.read(cx).delegate().selected?;
        self.shown
            .iter()
            .find(|process| process.pid == pid)
            .cloned()
    }

    /// How many of the running processes a filter keeps, whatever is searched.
    pub fn how_many(&self, filter: ProcessFilter, mode: UiMode) -> usize {
        let kept = self.kept(filter, mode);
        match mode {
            // One row per app.
            UiMode::Base => kept
                .map(|process| process.name.to_lowercase())
                .collect::<HashSet<_>>()
                .len(),
            UiMode::Pro => kept.count(),
        }
    }

    /// The running processes a filter keeps.
    fn kept(&self, filter: ProcessFilter, mode: UiMode) -> impl Iterator<Item = &ProcessInfo> {
        self.rows
            .iter()
            .filter(move |process| filter.keeps(process, &self.windows_dir))
            // The idle process is no app: only Pro lists it.
            .filter(move |process| process.pid != 0 || mode == UiMode::Pro)
    }

    /// How many processes are listed, and how many apps they make.
    pub fn counts(&self) -> (usize, usize) {
        (self.shown.len(), group_by_app(&self.shown).len())
    }

    /// Takes an ended process off the list at once, before the next reading.
    pub fn forget(&mut self, pid: u32, cx: &mut Context<Self>) {
        self.rows.retain(|process| process.pid != pid);
        self.refresh_view(cx);
    }

    fn render_base(&self, p: &Palette, tr: &'static Tr) -> AnyElement {
        let groups = group_by_app(&self.shown);
        let list = card(p)
            .gap_0()
            .pt_2()
            .children(groups.into_iter().enumerate().map(|(index, group)| {
                let name = friendly_name(&group.name, group.exe_path.as_ref(), &self.exe);
                let sub = if group.process_count > 1 {
                    format!(
                        "{} · {} {}",
                        group.name, group.process_count, tr.processes_word
                    )
                } else {
                    group.name.clone()
                };
                let row = app_row(
                    app_icon(icon_for(group.exe_path.as_ref(), &self.exe), 32., p),
                    name,
                    sub,
                    group.cpu_percent,
                    group.memory_bytes,
                    tr,
                    p,
                )
                // The first row needs no line above it.
                .when(index == 0, |row| row.border_t_0());
                // No cascade on list rows (choreograph skill): they come
                // with the page.
                row.into_any_element()
            }));
        page(
            "processes",
            Some(crate::widgets::PAGE_MAX_WIDTH),
            vec![list.into_any_element()],
            &self.scroll,
        )
    }

    /// When the table's width changed (window, menu, text size), fits the
    /// columns to it again, after this frame.
    fn fit_to_width(&mut self, cx: &mut Context<Self>) {
        // The vertical scrollbar and the card's border take some of the width
        // (the scrollbar grows with the text).
        const GUTTER: f32 = 18.;
        let Some(width) = self.table_width.get() else {
            return;
        };
        let available = (width - GUTTER * settings(cx).text_factor()).max(0.);
        let table = self.table.clone();
        let old = table.read(cx).delegate().available;
        if old.is_some_and(|old| (old - available).abs() < 1.) {
            return;
        }
        cx.defer(move |cx| {
            table.update(cx, |state, cx| {
                let delegate = state.delegate_mut();
                delegate.available = Some(available);
                delegate.rebuild_columns();
                state.refresh(cx);
                cx.notify();
            });
        });
    }

    fn render_pro(&self, p: &Palette, title: &'static str, cx: &mut Context<Self>) -> Div {
        v_flex().size_full().min_w_0().px_7().pt_5().pb_7().child(
            // w_full + min_w_0 keep the table inside the window; it scrolls sideways instead.
            card(p)
                .p_0()
                .flex_1()
                .min_h_0()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .relative()
                .child({
                    let width = self.table_width.clone();
                    canvas(
                        move |bounds, window, _| {
                            let measured = Some(f32::from(bounds.size.width));
                            if width.get() != measured {
                                width.set(measured);
                                crate::widgets::redraw_after(window);
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full()
                })
                // Notes where a right click lands, before the table handles it.
                .capture_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, _, _| {
                    if event.button == MouseButton::Right {
                        this.right_click_at = Some(event.position);
                    }
                }))
                .child(
                    DataTable::new(&self.table)
                        // The rows grow with the text.
                        .with_size(Size::Size(table_row(cx)))
                        .stripe(true)
                        .bordered(false)
                        // Its own scrollbar has no arrows: the app's one replaces it.
                        .scrollbar_visible(false, true)
                        .accessibility_label(title),
                )
                .child(table_rail("processes-table", &self.table, cx)),
        )
    }
}

impl Render for ProcessesPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fit_to_width(cx);
        let p = *cx.global::<Palette>();
        let tr = tr(cx);
        let s = settings(cx);
        let title = Page::Processes.info(s.language, s.mode).title;
        match s.mode {
            UiMode::Base => self.render_base(&p, tr),
            UiMode::Pro => self.render_pro(&p, title, cx).into_any_element(),
        }
    }
}

/// One running app: icon, names, CPU bar and memory. Shared with the Processes page.
pub fn app_row(
    icon: AnyElement,
    name: String,
    sub: String,
    cpu_percent: f32,
    memory_bytes: u64,
    tr: &'static Tr,
    p: &Palette,
) -> Div {
    list_row(p)
        .gap_4()
        .child(icon)
        .child(row_text(name, sub, p))
        .child(
            v_flex()
                .w(size_px(160.))
                .flex_shrink_0()
                .gap_1()
                .child(
                    h_flex()
                        .justify_between()
                        .text_xs()
                        .child(div().text_color(p.dim).child("CPU"))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format::percent(cpu_percent)),
                        ),
                )
                // Scaled so that one busy app fills the bar.
                .child(usage_bar(cpu_percent * 4.0, p.accent, 5., p)),
        )
        .child(
            v_flex()
                .w(size_px(96.))
                .flex_shrink_0()
                .items_end()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format::bytes(memory_bytes)),
                )
                .child(div().text_xs().text_color(p.dim).child(tr.memory)),
        )
}
