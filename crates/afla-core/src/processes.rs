//! The Processes page: its table's columns (in the order the user dragged them
//! to), how it sorts, which processes it lists, the priority classes Windows
//! uses and the processes that must never be ended.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize};

use crate::ProcessInfo;

/// A column of the processes table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessColumn {
    Name,
    Cpu,
    Memory,
    Gpu,
    Priority,
    Pid,
    /// Who made the program (the company in its file).
    Author,
    /// App, background process or Windows process.
    Type,
    Path,
}

impl ProcessColumn {
    /// The width a column starts from, at 100% text (pixels): the columns
    /// share the table's width in these proportions.
    pub fn default_width(self) -> f32 {
        match self {
            ProcessColumn::Name => 280.,
            ProcessColumn::Cpu => 90.,
            ProcessColumn::Memory => 110.,
            ProcessColumn::Gpu => 90.,
            ProcessColumn::Priority => 150.,
            ProcessColumn::Pid => 90.,
            ProcessColumn::Author => 180.,
            ProcessColumn::Type => 130.,
            ProcessColumn::Path => 420.,
        }
    }

    /// The narrowest a column gets when the table is fitted to the window, at
    /// 100% text: its title and usual values still read.
    pub fn min_width(self) -> f32 {
        match self {
            ProcessColumn::Name => 160.,
            ProcessColumn::Cpu | ProcessColumn::Gpu => 64.,
            ProcessColumn::Memory => 84.,
            ProcessColumn::Priority => 110.,
            ProcessColumn::Pid => 70.,
            ProcessColumn::Author => 100.,
            ProcessColumn::Type => 90.,
            ProcessColumn::Path => 140.,
        }
    }

    /// The order a new table starts with (the user's choice; Author and Type
    /// came later and sit before the long Path).
    pub const DEFAULT_ORDER: [ProcessColumn; 9] = [
        ProcessColumn::Name,
        ProcessColumn::Cpu,
        ProcessColumn::Memory,
        ProcessColumn::Gpu,
        ProcessColumn::Priority,
        ProcessColumn::Pid,
        ProcessColumn::Author,
        ProcessColumn::Type,
        ProcessColumn::Path,
    ];

    fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// Every column of the table, in the order the user chose (hidden ones too).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ProcessColumns([ProcessColumn; 9]);

impl Default for ProcessColumns {
    fn default() -> Self {
        Self(ProcessColumn::DEFAULT_ORDER)
    }
}

impl<'de> Deserialize<'de> for ProcessColumns {
    /// Keeps the known columns in the order saved (once each); a column the
    /// list lacks (one added in a newer version) goes in at its default place.
    /// A hand-edited mess never spoils the whole settings file.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let values = Vec::<serde_json::Value>::deserialize(deserializer)?;
        let mut columns: Vec<ProcessColumn> = Vec::new();
        for column in values
            .into_iter()
            .filter_map(|value| serde_json::from_value::<ProcessColumn>(value).ok())
        {
            if !columns.contains(&column) {
                columns.push(column);
            }
        }
        for (index, column) in ProcessColumn::DEFAULT_ORDER.into_iter().enumerate() {
            if !columns.contains(&column) {
                columns.insert(index.min(columns.len()), column);
            }
        }
        Ok(columns.try_into().map(Self).unwrap_or_default())
    }
}

impl ProcessColumns {
    pub fn all(&self) -> [ProcessColumn; 9] {
        self.0
    }

    /// Moves the column at `from` so it ends up at `to`.
    pub fn move_column(&mut self, from: usize, to: usize) {
        if from >= self.0.len() || to >= self.0.len() || from == to {
            return;
        }
        let mut list = self.0.to_vec();
        let column = list.remove(from);
        list.insert(to, column);
        if let Ok(columns) = list.try_into() {
            self.0 = columns;
        }
    }

    pub fn position(&self, column: ProcessColumn) -> usize {
        self.0.iter().position(|c| *c == column).unwrap_or(0)
    }
}

/// The columns the user turned off (Name never is). Saved as a list of names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenColumns(u16);

impl HiddenColumns {
    pub fn contains(self, column: ProcessColumn) -> bool {
        self.0 & column.bit() != 0
    }

    /// Shows a hidden column or hides a shown one; Name always stays.
    pub fn toggle(&mut self, column: ProcessColumn) {
        if column != ProcessColumn::Name {
            self.0 ^= column.bit();
        }
    }
}

impl Serialize for HiddenColumns {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let names: Vec<ProcessColumn> = ProcessColumn::DEFAULT_ORDER
            .into_iter()
            .filter(|column| self.contains(*column))
            .collect();
        names.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for HiddenColumns {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let values = Vec::<serde_json::Value>::deserialize(deserializer)?;
        let mut hidden = HiddenColumns::default();
        for column in values
            .into_iter()
            .filter_map(|value| serde_json::from_value::<ProcessColumn>(value).ok())
        {
            if !hidden.contains(column) {
                hidden.toggle(column);
            }
        }
        Ok(hidden)
    }
}

/// Which processes the page lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessFilter {
    #[default]
    All,
    /// Only programs that aren't part of Windows.
    NotWindows,
    /// Only Windows' own processes.
    Windows,
}

impl ProcessFilter {
    pub fn keeps(self, process: &ProcessInfo, windows_dir: &Path) -> bool {
        match self {
            ProcessFilter::All => true,
            ProcessFilter::NotWindows => !is_windows_process(process, windows_dir),
            ProcessFilter::Windows => is_windows_process(process, windows_dir),
        }
    }
}

/// Column widths (pixels) that fill `available` so the table needs no sideways
/// scrolling (the user's choice, 27/11/2026). Columns the user sized
/// (`fixed`) keep their width; the others share what is left in proportion to
/// their default widths, never narrower than their minimum. Only when the
/// fixed widths and the minimums don't fit is the table wider than the space.
pub fn fit_widths(
    defaults: &[f32],
    mins: &[f32],
    fixed: &[Option<f32>],
    available: f32,
) -> Vec<f32> {
    let fixed_total: f32 = fixed.iter().flatten().sum();
    let mut free: Vec<usize> = (0..defaults.len())
        .filter(|&i| fixed[i].is_none())
        .collect();
    let mut widths: Vec<f32> = (0..defaults.len())
        .map(|i| fixed[i].unwrap_or(defaults[i]))
        .collect();
    let mut left = (available - fixed_total).max(0.);
    // Share the space; a column that would go under its minimum keeps the
    // minimum and the others share again what is left.
    loop {
        let weight: f32 = free.iter().map(|&i| defaults[i]).sum();
        if free.is_empty() || weight <= 0. {
            break;
        }
        let k = left / weight;
        let Some(&short) = free.iter().find(|&&i| defaults[i] * k < mins[i]) else {
            for &i in &free {
                widths[i] = defaults[i] * k;
            }
            break;
        };
        widths[short] = mins[short];
        left = (left - mins[short]).max(0.);
        free.retain(|&i| i != short);
    }
    widths
}

/// Widths the user dragged the columns to, in pixels at 100% text size
/// (0 = the column's own width). Saved as `{ "name": 320, "cpu": 110 }`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColumnWidths([u16; 9]);

impl ColumnWidths {
    /// Narrowest and widest a saved width can be.
    pub const MIN: u16 = 24;
    pub const MAX: u16 = 2000;

    pub fn get(&self, column: ProcessColumn) -> Option<u16> {
        Some(self.0[column as usize]).filter(|width| *width > 0)
    }

    pub fn set(&mut self, column: ProcessColumn, width: f32) {
        if width.is_finite() {
            self.0[column as usize] = (width.round() as u16).clamp(Self::MIN, Self::MAX);
        }
    }
}

impl Serialize for ColumnWidths {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let set: Vec<(ProcessColumn, u16)> = ProcessColumn::DEFAULT_ORDER
            .into_iter()
            .filter_map(|column| self.get(column).map(|width| (column, width)))
            .collect();
        let mut map = serializer.serialize_map(Some(set.len()))?;
        for (column, width) in set {
            map.serialize_entry(&column, &width)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for ColumnWidths {
    /// Unknown columns and values that aren't widths are skipped.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let values = serde_json::Map::deserialize(deserializer)?;
        let mut widths = ColumnWidths::default();
        for (name, value) in values {
            let column = serde_json::from_value::<ProcessColumn>(serde_json::Value::String(name));
            if let (Ok(column), Some(width)) = (column, value.as_f64()) {
                widths.set(column, width as f32);
            }
        }
        Ok(widths)
    }
}

/// Reads a saved value, or its default when the file has something else there,
/// so one bad value never spoils the whole settings file.
fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// How the Processes page looks: kept with the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProcessView {
    /// Every column, in the user's order.
    pub columns: ProcessColumns,
    /// The ones turned off.
    #[serde(rename = "hidden_columns")]
    pub hidden: HiddenColumns,
    pub filter: ProcessFilter,
    /// The table shows one row per app, opening into its processes.
    pub grouped: bool,
    /// The column the table is sorted by, and which way.
    #[serde(deserialize_with = "or_default")]
    pub sort: ProcessSort,
    /// Widths dragged by the user.
    #[serde(rename = "column_widths", deserialize_with = "or_default")]
    pub widths: ColumnWidths,
}

impl Default for ProcessView {
    /// "By app" from the start (the user's choice, 27/11/2026).
    fn default() -> Self {
        Self {
            columns: ProcessColumns::default(),
            hidden: HiddenColumns::default(),
            filter: ProcessFilter::default(),
            grouped: true,
            sort: ProcessSort::default(),
            widths: ColumnWidths::default(),
        }
    }
}

impl ProcessView {
    /// The columns the table shows, in order.
    pub fn visible(&self) -> Vec<ProcessColumn> {
        self.columns
            .all()
            .into_iter()
            .filter(|column| !self.hidden.contains(*column))
            .collect()
    }

    /// A shown column dragged from `from` to `to` (places among the shown
    /// ones): it takes the place of the column that was there.
    pub fn move_visible(&mut self, from: usize, to: usize) {
        let visible = self.visible();
        let (Some(moved), Some(target)) = (visible.get(from), visible.get(to)) else {
            return;
        };
        let from = self.columns.position(*moved);
        let to = self.columns.position(*target);
        self.columns.move_column(from, to);
    }
}

/// What kind of process it is, as Task Manager groups them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProcessKind {
    /// Part of Windows.
    Windows,
    /// A program with no window of its own.
    #[default]
    Background,
    /// A program with a window.
    App,
}

/// Windows' own processes, programs with a window (apps), and the rest.
pub fn kind_of(exe_path: Option<&Path>, has_window: bool, windows_dir: &Path) -> ProcessKind {
    if exe_path.is_none_or(|path| is_inside(path, windows_dir)) {
        ProcessKind::Windows
    } else if has_window {
        ProcessKind::App
    } else {
        ProcessKind::Background
    }
}

/// A process matches a search when its name or its program's description
/// (e.g. "Google Chrome") holds the text, in any case, or its PID starts with
/// it. Not the path: every program installed for the user has the user's name
/// in it. An empty search keeps everything.
pub fn matches_query(process: &ProcessInfo, description: Option<&str>, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    process.name.to_lowercase().contains(&query)
        || description.is_some_and(|text| text.to_lowercase().contains(&query))
        || process.pid.to_string().starts_with(&query)
}

/// The processes of one app (same program name), summed up.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessGroup {
    /// The program name in lower case, e.g. "claude.exe".
    pub key: String,
    /// How many processes it has.
    pub count: usize,
    /// Its totals in one row: CPU and memory summed, the busiest GPU engine,
    /// the priority when they all share it, the lowest PID and the path.
    pub total: ProcessInfo,
    /// Its processes are listed under it.
    pub expanded: bool,
}

/// A row of the grouped table.
#[derive(Clone, Debug, PartialEq)]
pub enum ProcessRow {
    /// An app with a single process: a plain row.
    Single(ProcessInfo),
    /// An app with several processes.
    Group(ProcessGroup),
    /// One process of the open group above; `last` ends its branch.
    Member { process: ProcessInfo, last: bool },
}

/// The rows of the grouped table: apps sorted by their totals, each open one
/// followed by its processes, sorted the same way.
pub fn grouped_rows(
    rows: &[ProcessInfo],
    sort: ProcessSort,
    expanded: &std::collections::HashSet<String>,
) -> Vec<ProcessRow> {
    let mut members: HashMap<String, Vec<ProcessInfo>> = HashMap::new();
    for process in rows {
        members
            .entry(process.name.to_lowercase())
            .or_default()
            .push(process.clone());
    }
    let mut totals: Vec<ProcessInfo> = members.values().map(|list| total_of(list)).collect();
    sort.apply(&mut totals);
    let mut table = Vec::new();
    for total in totals {
        let key = total.name.to_lowercase();
        let Some(mut list) = members.remove(&key) else {
            continue;
        };
        if list.len() == 1 {
            table.extend(list.pop().map(ProcessRow::Single));
            continue;
        }
        let open = expanded.contains(&key);
        table.push(ProcessRow::Group(ProcessGroup {
            key,
            count: list.len(),
            total,
            expanded: open,
        }));
        if open {
            sort.apply(&mut list);
            let last = list.len() - 1;
            table.extend(
                list.into_iter()
                    .enumerate()
                    .map(|(index, process)| ProcessRow::Member {
                        process,
                        last: index == last,
                    }),
            );
        }
    }
    table
}

fn total_of(list: &[ProcessInfo]) -> ProcessInfo {
    let first = &list[0];
    let priority = first.priority.filter(|priority| {
        list.iter()
            .all(|process| process.priority == Some(*priority))
    });
    ProcessInfo {
        pid: list
            .iter()
            .map(|process| process.pid)
            .min()
            .unwrap_or(first.pid),
        name: first.name.clone(),
        cpu_percent: list.iter().map(|process| process.cpu_percent).sum(),
        memory_bytes: list.iter().map(|process| process.memory_bytes).sum(),
        exe_path: list.iter().find_map(|process| process.exe_path.clone()),
        gpu_percent: list
            .iter()
            .filter_map(|process| process.gpu_percent)
            .reduce(f32::max),
        priority,
        publisher: list.iter().find_map(|process| process.publisher.clone()),
        // An app if any of its processes has a window.
        kind: list
            .iter()
            .map(|process| process.kind)
            .max()
            .unwrap_or_default(),
    }
}

/// A Windows priority class, from the lowest to the highest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Priority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
    /// Can freeze the PC: shown when a process has it, never offered.
    Realtime,
}

impl Priority {
    /// The ones the user can pick, from the highest.
    pub const CHOICES: [Priority; 5] = [
        Priority::High,
        Priority::AboveNormal,
        Priority::Normal,
        Priority::BelowNormal,
        Priority::Idle,
    ];
}

/// The column the table is sorted by and which way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessSort {
    pub column: ProcessColumn,
    pub descending: bool,
}

impl Default for ProcessSort {
    /// The busiest processes first.
    fn default() -> Self {
        Self {
            column: ProcessColumn::Cpu,
            descending: true,
        }
    }
}

impl ProcessSort {
    /// A click on a column's header: a new column sorts from the highest
    /// (names from Z), a second click on the same column turns it around.
    pub fn clicked(self, column: ProcessColumn) -> Self {
        Self {
            column,
            descending: column != self.column || !self.descending,
        }
    }

    /// Sorts the rows. Values Windows didn't give ("—") always go last; equal
    /// values keep a steady order (by PID), so rows don't jump every second.
    pub fn apply(self, rows: &mut [ProcessInfo]) {
        let column = self.column;
        let unknown = |process: &ProcessInfo| match column {
            ProcessColumn::Gpu => process.gpu_percent.is_none(),
            ProcessColumn::Priority => process.priority.is_none(),
            ProcessColumn::Path => process.exe_path.is_none(),
            ProcessColumn::Author => process.publisher.is_none(),
            // Protected processes report no memory without administrator rights.
            ProcessColumn::Memory => process.memory_bytes == 0,
            _ => false,
        };
        rows.sort_by(|a, b| {
            unknown(a)
                .cmp(&unknown(b))
                .then_with(|| {
                    let order = compare(column, a, b);
                    if self.descending {
                        order.reverse()
                    } else {
                        order
                    }
                })
                .then_with(|| a.pid.cmp(&b.pid))
        });
    }
}

fn compare(column: ProcessColumn, a: &ProcessInfo, b: &ProcessInfo) -> Ordering {
    match column {
        ProcessColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        ProcessColumn::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
        ProcessColumn::Memory => a.memory_bytes.cmp(&b.memory_bytes),
        ProcessColumn::Gpu => a
            .gpu_percent
            .unwrap_or(0.)
            .total_cmp(&b.gpu_percent.unwrap_or(0.)),
        ProcessColumn::Priority => a.priority.cmp(&b.priority),
        ProcessColumn::Pid => a.pid.cmp(&b.pid),
        ProcessColumn::Author => author_key(a).cmp(&author_key(b)),
        ProcessColumn::Type => a.kind.cmp(&b.kind),
        ProcessColumn::Path => path_key(a).cmp(&path_key(b)),
    }
}

fn author_key(process: &ProcessInfo) -> String {
    process
        .publisher
        .as_deref()
        .unwrap_or_default()
        .to_lowercase()
}

fn path_key(process: &ProcessInfo) -> String {
    process
        .exe_path
        .as_ref()
        .map(|path| path.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Part of Windows: its program is in the Windows folder, or Windows won't
/// even say where it is (its own protected processes).
pub fn is_windows_process(process: &ProcessInfo, windows_dir: &Path) -> bool {
    match &process.exe_path {
        None => true,
        Some(path) => is_inside(path, windows_dir),
    }
}

/// Whether a path is somewhere in a folder, in any case (not the folder
/// itself, however it is written: "C:\Zed\" is "C:\Zed").
pub fn is_inside(path: &Path, dir: &Path) -> bool {
    let path = path.to_string_lossy().to_lowercase().replace('/', "\\");
    let dir = dir.to_string_lossy().to_lowercase().replace('/', "\\");
    path.trim_end_matches('\\')
        .strip_prefix(dir.trim_end_matches('\\'))
        .is_some_and(|rest| rest.starts_with('\\'))
}

/// Windows can't do without these: ending one crashes the PC, logs the user
/// off or breaks the desktop, so the app never tries.
const CRITICAL: [&str; 12] = [
    "system",
    "registry",
    "secure system",
    "memory compression",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "winlogon.exe",
    "svchost.exe",
];

/// A process the app refuses to end: Windows' core processes (by name, only
/// when they really are Windows'), and the idle and System processes.
pub fn is_critical(process: &ProcessInfo, windows_dir: &Path) -> bool {
    let name = process.name.to_lowercase();
    process.pid <= 4
        || name == "dwm.exe" && is_windows_process(process, windows_dir)
        || CRITICAL.contains(&name.as_str()) && is_windows_process(process, windows_dir)
}

/// Windows Explorer, the desktop and taskbar (the one in the Windows folder).
pub fn is_explorer(process: &ProcessInfo, windows_dir: &Path) -> bool {
    process.name.eq_ignore_ascii_case("explorer.exe")
        && process
            .exe_path
            .as_ref()
            .is_some_and(|path| is_inside(path, windows_dir))
}

/// The process of a "GPU Engine" performance counter instance, e.g.
/// "pid_1234_luid_0x00000000_0x0000D1B5_phys_0_eng_0_engtype_3D".
pub fn gpu_engine_pid(instance: &str) -> Option<u32> {
    let rest = instance.strip_prefix("pid_")?;
    rest[..rest.find('_').unwrap_or(rest.len())].parse().ok()
}

/// Each process's busiest graphics engine, from (PID, engine use) readings,
/// as Task Manager's GPU column shows it.
pub fn busiest_engines(readings: impl IntoIterator<Item = (u32, f64)>) -> HashMap<u32, f32> {
    let mut busiest: HashMap<u32, f32> = HashMap::new();
    for (pid, value) in readings {
        let value = (value as f32).clamp(0., 100.);
        let entry = busiest.entry(pid).or_insert(0.);
        *entry = entry.max(value);
    }
    busiest
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn process(pid: u32, name: &str, path: Option<&str>) -> ProcessInfo {
        ProcessInfo {
            pid,
            name: name.to_string(),
            cpu_percent: 0.,
            memory_bytes: 1,
            exe_path: path.map(PathBuf::from),
            gpu_percent: None,
            priority: None,
            publisher: None,
            kind: ProcessKind::Background,
        }
    }

    const WINDOWS: &str = r"C:\Windows";

    use ProcessColumn as C;

    #[test]
    fn columns_start_in_the_chosen_order_and_move() {
        let mut columns = ProcessColumns::default();
        assert_eq!(
            columns.all(),
            [
                C::Name,
                C::Cpu,
                C::Memory,
                C::Gpu,
                C::Priority,
                C::Pid,
                C::Author,
                C::Type,
                C::Path
            ]
        );
        columns.move_column(8, 0);
        assert_eq!(columns.all()[..2], [C::Path, C::Name]);
        columns.move_column(0, 8);
        assert_eq!(columns, ProcessColumns::default());
        columns.move_column(9, 0);
        assert_eq!(columns, ProcessColumns::default());
    }

    #[test]
    fn saved_column_lists_are_read_kindly() {
        let read = |json: &str| serde_json::from_str::<ProcessColumns>(json).unwrap().all();
        // A list from before Author and Type: they go in at their default place.
        let old = r#"["path","name","cpu","memory","gpu","priority","pid"]"#;
        assert_eq!(
            read(old),
            [
                C::Path,
                C::Name,
                C::Cpu,
                C::Memory,
                C::Gpu,
                C::Priority,
                C::Author,
                C::Type,
                C::Pid
            ]
        );
        // Repeated or unknown names are skipped; whatever is missing comes back.
        let messy = r#"["cpu","cpu","disk","name"]"#;
        assert_eq!(read(messy)[..2], [C::Cpu, C::Name]);
        assert_eq!(read(messy).len(), 9);
        let view: ProcessView = serde_json::from_str("{}").unwrap();
        assert_eq!(view, ProcessView::default());
    }

    #[test]
    fn columns_can_be_hidden_but_not_the_name() {
        let mut view = ProcessView::default();
        view.hidden.toggle(C::Gpu);
        view.hidden.toggle(C::Name);
        assert_eq!(
            view.visible(),
            [
                C::Name,
                C::Cpu,
                C::Memory,
                C::Priority,
                C::Pid,
                C::Author,
                C::Type,
                C::Path
            ]
        );
        let json = serde_json::to_string(&view).unwrap();
        assert!(json.contains(r#""hidden_columns":["gpu"]"#));
        let back: ProcessView = serde_json::from_str(&json).unwrap();
        assert_eq!(back, view);
        // Dragging among the shown columns: Path takes Cpu's place.
        view.move_visible(7, 1);
        assert_eq!(view.visible()[..3], [C::Name, C::Path, C::Cpu]);
        // The hidden GPU column keeps its place in the full order.
        view.hidden.toggle(C::Gpu);
        assert!(view.visible().contains(&C::Gpu));
    }

    #[test]
    fn processes_have_a_kind() {
        let dir = Path::new(WINDOWS);
        let windows = Path::new(r"C:\Windows\explorer.exe");
        let game = Path::new(r"C:\Games\game.exe");
        assert_eq!(kind_of(Some(windows), true, dir), ProcessKind::Windows);
        assert_eq!(kind_of(None, false, dir), ProcessKind::Windows);
        assert_eq!(kind_of(Some(game), true, dir), ProcessKind::App);
        assert_eq!(kind_of(Some(game), false, dir), ProcessKind::Background);
    }

    #[test]
    fn a_header_sorts_from_the_highest_then_turns_around() {
        let sort = ProcessSort::default();
        let by_memory = sort.clicked(ProcessColumn::Memory);
        assert_eq!(by_memory.column, ProcessColumn::Memory);
        assert!(by_memory.descending);
        assert!(!by_memory.clicked(ProcessColumn::Memory).descending);
        assert!(
            by_memory
                .clicked(ProcessColumn::Memory)
                .clicked(ProcessColumn::Memory)
                .descending
        );
    }

    #[test]
    fn columns_fill_the_table_without_sideways_scrolling() {
        let defaults = [280., 90., 420.];
        let mins = [160., 64., 140.];
        // Wider window: everything grows in proportion and fills it.
        let wide = fit_widths(&defaults, &mins, &[None; 3], 1580.);
        assert!((wide.iter().sum::<f32>() - 1580.).abs() < 0.01);
        assert!((wide[0] / wide[2] - 280. / 420.).abs() < 0.001);
        // Narrow: the small column stops at its minimum, the others share the rest.
        let narrow = fit_widths(&[280., 90., 420.], &[160., 80., 140.], &[None; 3], 450.);
        assert_eq!(narrow[1], 80.);
        assert!((narrow.iter().sum::<f32>() - 450.).abs() < 0.01);
        // A width the user dragged stays; the others fit around it.
        let dragged = fit_widths(&defaults, &mins, &[None, Some(200.), None], 900.);
        assert_eq!(dragged[1], 200.);
        assert!((dragged.iter().sum::<f32>() - 900.).abs() < 0.01);
        // Too small even for the minimums: the table is wider than the space.
        let tiny = fit_widths(&defaults, &mins, &[None; 3], 100.);
        assert_eq!(tiny, vec![160., 64., 140.]);
    }

    #[test]
    fn sort_and_widths_are_kept_with_the_settings() {
        let mut view = ProcessView {
            sort: ProcessSort::default()
                .clicked(ProcessColumn::Memory)
                .clicked(ProcessColumn::Memory),
            grouped: true,
            ..ProcessView::default()
        };
        view.widths.set(ProcessColumn::Name, 321.4);
        view.widths.set(ProcessColumn::Path, 1.0);
        let json = serde_json::to_string(&view).unwrap();
        assert!(json.contains(r#""column_widths":{"name":321,"path":24}"#));
        let read: ProcessView = serde_json::from_str(&json).unwrap();
        assert_eq!(read, view);
        assert_eq!(read.sort.column, ProcessColumn::Memory);
        assert!(!read.sort.descending);
        assert_eq!(read.widths.get(ProcessColumn::Cpu), None);
    }

    #[test]
    fn a_bad_sort_or_width_falls_back_alone() {
        let read: ProcessView = serde_json::from_str(
            r#"{ "grouped": true, "sort": { "column": "nope" }, "column_widths": { "cpu": "wide", "gpu": 99, "nope": 5 } }"#,
        )
        .unwrap();
        assert!(read.grouped);
        assert_eq!(read.sort, ProcessSort::default());
        assert_eq!(read.widths.get(ProcessColumn::Cpu), None);
        assert_eq!(read.widths.get(ProcessColumn::Gpu), Some(99));
        let old: ProcessView = serde_json::from_str(r#"{ "filter": "windows" }"#).unwrap();
        assert_eq!(old.sort, ProcessSort::default());
    }

    #[test]
    fn unknown_values_go_last_both_ways() {
        let mut rows = vec![
            process(1, "a.exe", None),
            process(2, "b.exe", None),
            process(3, "c.exe", None),
        ];
        rows[0].gpu_percent = Some(5.);
        rows[2].gpu_percent = Some(40.);
        let mut sort = ProcessSort::default().clicked(ProcessColumn::Gpu);
        sort.apply(&mut rows);
        assert_eq!(rows.iter().map(|p| p.pid).collect::<Vec<_>>(), [3, 1, 2]);
        sort = sort.clicked(ProcessColumn::Gpu);
        sort.apply(&mut rows);
        assert_eq!(rows.iter().map(|p| p.pid).collect::<Vec<_>>(), [1, 3, 2]);
    }

    #[test]
    fn priorities_sort_by_rank() {
        let mut rows = vec![process(1, "a", None), process(2, "b", None)];
        rows[0].priority = Some(Priority::Normal);
        rows[1].priority = Some(Priority::High);
        ProcessSort::default()
            .clicked(ProcessColumn::Priority)
            .apply(&mut rows);
        assert_eq!(rows[0].pid, 2);
    }

    #[test]
    fn windows_processes_live_in_the_windows_folder() {
        let dir = Path::new(WINDOWS);
        let explorer = process(10, "explorer.exe", Some(r"c:\windows\explorer.exe"));
        let store_app = process(11, "app.exe", Some(r"C:\WindowsApps\app.exe"));
        let chrome = process(
            12,
            "chrome.exe",
            Some(r"C:\Program Files\Google\chrome.exe"),
        );
        let hidden = process(13, "csrss.exe", None);
        assert!(is_windows_process(&explorer, dir));
        assert!(!is_windows_process(&store_app, dir));
        assert!(!is_windows_process(&chrome, dir));
        assert!(is_windows_process(&hidden, dir));
        assert!(ProcessFilter::NotWindows.keeps(&chrome, dir));
        assert!(!ProcessFilter::NotWindows.keeps(&explorer, dir));
        assert!(ProcessFilter::Windows.keeps(&hidden, dir));
        assert!(ProcessFilter::All.keeps(&store_app, dir));
    }

    #[test]
    fn core_windows_processes_are_never_ended() {
        let dir = Path::new(WINDOWS);
        assert!(is_critical(&process(4, "System", None), dir));
        assert!(is_critical(
            &process(600, "csrss.exe", Some(r"C:\Windows\System32\csrss.exe")),
            dir
        ));
        assert!(is_critical(&process(700, "lsass.exe", None), dir));
        // Same name, somewhere else: not Windows', so not protected.
        assert!(!is_critical(
            &process(800, "csrss.exe", Some(r"C:\Users\me\csrss.exe")),
            dir
        ));
        assert!(!is_critical(
            &process(900, "notepad.exe", Some(r"C:\Windows\System32\notepad.exe")),
            dir
        ));
    }

    #[test]
    fn explorer_is_recognized() {
        let dir = Path::new(WINDOWS);
        assert!(is_explorer(
            &process(1, "Explorer.EXE", Some(r"C:\Windows\explorer.exe")),
            dir
        ));
        assert!(!is_explorer(
            &process(2, "explorer.exe", Some(r"D:\games\explorer.exe")),
            dir
        ));
    }

    fn busy(pid: u32, name: &str, cpu: f32, memory: u64) -> ProcessInfo {
        let mut process = process(pid, name, Some(r"C:\Apps\app.exe"));
        process.cpu_percent = cpu;
        process.memory_bytes = memory;
        process
    }

    #[test]
    fn apps_with_several_processes_become_one_row() {
        let rows = vec![
            busy(10, "claude.exe", 1.0, 100),
            busy(11, "Claude.exe", 2.0, 50),
            busy(12, "claude.exe", 0.5, 10),
            busy(20, "game.exe", 30.0, 900),
        ];
        let closed = grouped_rows(&rows, ProcessSort::default(), &Default::default());
        assert_eq!(closed.len(), 2);
        // The game uses the most CPU: first.
        assert!(matches!(&closed[0], ProcessRow::Single(p) if p.pid == 20));
        let ProcessRow::Group(group) = &closed[1] else {
            panic!("claude should be a group");
        };
        assert_eq!(group.key, "claude.exe");
        assert_eq!(group.count, 3);
        assert_eq!(group.total.cpu_percent, 3.5);
        assert_eq!(group.total.memory_bytes, 160);
        assert_eq!(group.total.pid, 10);
        assert!(!group.expanded);

        let open: std::collections::HashSet<String> = ["claude.exe".to_string()].into();
        let rows = grouped_rows(&rows, ProcessSort::default(), &open);
        let pids: Vec<(u32, bool)> = rows
            .iter()
            .filter_map(|row| match row {
                ProcessRow::Member { process, last } => Some((process.pid, *last)),
                _ => None,
            })
            .collect();
        // Its processes follow it, sorted the same way, the last one ending the branch.
        assert_eq!(pids, [(11, false), (10, false), (12, true)]);
    }

    #[test]
    fn a_group_shows_a_priority_only_when_all_share_it() {
        let mut rows = vec![busy(1, "a.exe", 0., 1), busy(2, "a.exe", 0., 1)];
        rows[0].priority = Some(Priority::Normal);
        rows[1].priority = Some(Priority::High);
        rows[0].gpu_percent = Some(3.);
        rows[1].gpu_percent = Some(9.);
        let groups = grouped_rows(&rows, ProcessSort::default(), &Default::default());
        let ProcessRow::Group(group) = &groups[0] else {
            panic!("a group");
        };
        assert_eq!(group.total.priority, None);
        assert_eq!(group.total.gpu_percent, Some(9.));
        rows[1].priority = Some(Priority::Normal);
        let groups = grouped_rows(&rows, ProcessSort::default(), &Default::default());
        let ProcessRow::Group(group) = &groups[0] else {
            panic!("a group");
        };
        assert_eq!(group.total.priority, Some(Priority::Normal));
    }

    #[test]
    fn search_looks_in_name_description_and_pid_not_the_path() {
        let process = process(
            4321,
            "Update.exe",
            Some(r"C:\Users\AFLA USER\AppData\Discord\Update.exe"),
        );
        let description = Some("Discord");
        assert!(matches_query(&process, description, ""));
        assert!(matches_query(&process, description, "  upd "));
        assert!(matches_query(&process, description, "disc"));
        assert!(matches_query(&process, description, "432"));
        assert!(!matches_query(&process, description, "321"));
        // The user's name is in the path of everything they installed.
        assert!(!matches_query(&process, description, "afla"));
        assert!(!matches_query(&process, None, "disc"));
    }

    #[test]
    fn gpu_readings_are_grouped_by_process() {
        assert_eq!(
            gpu_engine_pid("pid_1234_luid_0x00000000_0x0000D1B5_phys_0_eng_0_engtype_3D"),
            Some(1234)
        );
        assert_eq!(gpu_engine_pid("_Total"), None);
        assert_eq!(gpu_engine_pid("pid_x_luid"), None);
        let busiest = busiest_engines([(7, 12.5), (7, 40.0), (9, 3.0), (9, 150.0)]);
        assert_eq!(busiest[&7], 40.0);
        assert_eq!(busiest[&9], 100.0);
    }
}
