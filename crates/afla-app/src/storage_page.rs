//! Disk space (PRD §6.5): a quick file manager with the size of everything.
//! The folder on screen shows at once; the sizes of the folders come in while
//! the whole drive is measured (`afla_system::storage`). Each drive has its
//! tab, and "+" opens more; tabs on the same drive share its measure.

mod look;

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use afla_core::format::{bytes, count};
use afla_core::log::LogTag;
use afla_core::settings::Settings;
use afla_core::storage::{
    Item, StorageSort, StorageStyle, can_change, rows_touched, sort, valid_name,
};
use afla_system::file_clipboard;
use afla_system::storage::{self, Drive, Job, Scan};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, Question};
use crate::i18n::Tr;
use crate::i18n::tools::tools;
use crate::pages::Page;
use crate::settings_store::{self, settings};
use crate::theme::Palette;
use crate::widgets::*;

const ROW_HEIGHT: f32 = 44.;
const SIZE_COLUMN: f32 = 230.;
/// The number of that column, without the bar beside it.
const NUMBER: f32 = 92.;
const MODIFIED_COLUMN: f32 = 150.;
/// How often the sizes on screen follow the measure.
const TICK: Duration = Duration::from_millis(300);

enum Ask {
    Delete,
    Rename(OsString),
    NewFolder,
}

/// Tabs opened with "+", at most: as many as `StorageView::extra` remembers.
const EXTRA_TABS: usize = 8;

/// A drive on screen or one click away.
#[derive(Default)]
struct Tab {
    id: u64,
    root: PathBuf,
    /// Opened with "+": it can be closed.
    extra: bool,
    /// `None` until the tab is first shown.
    scan: Option<Arc<Scan>>,
    folder: PathBuf,
    /// `None` while the folder is being read.
    items: Option<Result<Vec<Item>, String>>,
    /// How many the user chose not to see.
    hidden: usize,
    /// Items next to each other, with the icons.
    columns: usize,
    selected: HashSet<OsString>,
    /// Where a selection with Shift starts, and where the arrows are.
    anchor: Option<OsString>,
    cursor: Option<OsString>,
    scroll: UniformListScrollHandle,
}

impl Tab {
    fn items(&self) -> &[Item] {
        match &self.items {
            Some(Ok(items)) => items,
            _ => &[],
        }
    }

    fn chosen(&self) -> Vec<PathBuf> {
        self.items()
            .iter()
            .filter(|item| self.selected.contains(&item.name))
            .map(|item| self.folder.join(&item.name))
            .collect()
    }

    /// What was chosen or, with nothing chosen, the folder on screen.
    fn chosen_or_folder(&self) -> Vec<PathBuf> {
        let chosen = self.chosen();
        if chosen.is_empty() {
            vec![self.folder.clone()]
        } else {
            chosen
        }
    }

    /// The sizes measured so far, in the order the user chose.
    fn arrange(&mut self, s: Settings) {
        if let Some(Ok(items)) = &mut self.items {
            if let Some(scan) = &self.scan {
                scan.fill(&self.folder, items);
            }
            sort(items, s.storage);
        }
    }

    fn measuring(&self) -> bool {
        self.scan
            .as_ref()
            .is_some_and(|scan| scan.progress().took.is_none())
    }

    fn list(&self) -> ScrollHandle {
        self.scroll.0.borrow().base_handle.clone()
    }

    /// A row's height as drawn, which follows the text size.
    fn row_height(&self) -> f32 {
        let size = self.scroll.0.borrow().last_item_size;
        let all = size.map_or(0., |size| f32::from(size.contents.height));
        all / self.lines().max(1) as f32
    }

    fn lines(&self) -> usize {
        self.items().len().div_ceil(self.columns.max(1))
    }

    /// Brings an item into view.
    fn reach(&self, at: usize) {
        let line = at / self.columns.max(1);
        self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
    }

    fn at(&self, name: &Option<OsString>) -> Option<usize> {
        let name = name.as_ref()?;
        self.items().iter().position(|item| item.name == *name)
    }
}

/// The rectangle drawn with the mouse to choose what it touches.
struct Sweep {
    /// Where it starts: in the window, and down the list however it scrolls.
    x: Pixels,
    y: Pixels,
    now: Point<Pixels>,
    /// What stays chosen (Ctrl).
    kept: HashSet<OsString>,
    /// Far enough from the start to be no click.
    moved: bool,
    last: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    /// For what is chosen or, with nothing chosen, for the folder.
    Items,
    /// The drives, for a new tab.
    Drives,
    /// What the list shows and what it leaves out.
    Shown,
}

/// The page's state while the app runs. The measures stay when another page
/// opens, so coming back is instant.
#[derive(Default)]
pub struct StorageState {
    /// Read since the page opened.
    pub asked: bool,
    drives: Vec<Drive>,
    tabs: Vec<Tab>,
    /// The tab on screen.
    at: usize,
    /// Stands in while there are no tabs.
    none: Tab,
    last_id: u64,
    /// Cut and not pasted yet: shown faded.
    cut: Vec<PathBuf>,
    ask: Option<Ask>,
    /// The name being written, for a rename or a new folder.
    input: Option<Entity<InputState>>,
    /// The path being written, and whether it led nowhere.
    path: Option<Entity<InputState>>,
    path_missing: bool,
    /// The keyboard of the last of these fields: when it closes with the
    /// keyboard still on it, the page takes it back.
    typed_in: Option<FocusHandle>,
    menu: Option<(MenuKind, Point<Pixels>)>,
    sweep: Option<Sweep>,
    /// The last press of the mouse drew a rectangle: it was no click.
    swept: bool,
    busy: bool,
    ticking: bool,
    kept: Vec<(OsString, bool)>,
    strip: ScrollHandle,
    show_tab: Reveal,
    trail: ScrollHandle,
    show_part: Reveal,
    area: look::Area,
    pictures: look::Pictures,
    side: Option<look::Side>,
    /// The whole screen, without the app's bar and menu and the page's title.
    /// Never kept: the app always opens in its window.
    pub full: bool,
}

impl StorageState {
    pub fn close_dialog(&mut self) -> bool {
        self.input = None;
        let menu = self.menu.take().is_some();
        let path = self.path.take().is_some();
        self.ask.take().is_some() || menu || path
    }

    fn tab(&self) -> &Tab {
        self.tabs.get(self.at).unwrap_or(&self.none)
    }

    fn tab_mut(&mut self) -> &mut Tab {
        self.tabs.get_mut(self.at).unwrap_or(&mut self.none)
    }

    fn can_change(&self, paths: &[PathBuf]) -> bool {
        !paths.is_empty() && paths.iter().all(|path| can_change(path, &self.kept))
    }

    fn new_tab(&mut self, root: PathBuf, extra: bool) -> Tab {
        self.last_id += 1;
        Tab {
            id: self.last_id,
            scan: self.scan_of(&root),
            folder: root.clone(),
            root,
            extra,
            ..Default::default()
        }
    }

    /// The measure of the drive that holds `folder`, if a tab has it.
    fn scan_of(&self, folder: &Path) -> Option<Arc<Scan>> {
        let mut tabs = self.tabs.iter();
        tabs.find_map(|tab| tab.scan.clone().filter(|_| folder.starts_with(&tab.root)))
    }

    /// The tab of a folder's drive: the one on screen, or the first.
    fn tab_for(&self, folder: &Path) -> Option<usize> {
        if folder.starts_with(&self.tab().root) {
            return Some(self.at);
        }
        self.tabs
            .iter()
            .position(|tab| folder.starts_with(&tab.root))
    }

    fn room_for_tabs(&self) -> bool {
        self.tabs.iter().filter(|tab| tab.extra).count() < EXTRA_TABS
    }
}

/// The page opened: the drives are read again, and the tab that was on screen
/// (at first, the last drive's).
fn open(cx: &mut Context<AflaApp>) {
    let task = cx
        .background_executor()
        .spawn(async { (storage::drives(), storage::kept_folders()) });
    cx.spawn(async move |this, cx| {
        let (drives, kept) = task.await;
        let _ = this.update(cx, |this, cx| {
            let view = settings(cx).storage;
            let state = &mut this.storage;
            state.kept = kept;
            let first = state.tabs.is_empty();
            let shown = state.tab().id;
            // One tab per drive, then those opened with "+"; a drive taken
            // out takes its tabs with it.
            state
                .tabs
                .retain(|tab| drives.iter().any(|drive| drive.root == tab.root));
            for drive in &drives {
                let root = &drive.root;
                if !state.tabs.iter().any(|tab| !tab.extra && tab.root == *root) {
                    let tab = state.new_tab(root.clone(), false);
                    state.tabs.push(tab);
                }
            }
            for letter in view.extra.into_iter().flatten().filter(|_| first) {
                if let Some(drive) = drives.iter().find(|drive| drive.letter() == letter) {
                    let tab = state.new_tab(drive.root.clone(), true);
                    state.tabs.push(tab);
                }
            }
            state
                .tabs
                .sort_by_key(|tab| (tab.extra, (!tab.extra).then(|| tab.root.clone())));
            state.drives = drives;
            let windows = afla_system::processes::windows_dir();
            let mut tabs = state.tabs.iter();
            let at = tabs
                .position(|tab| tab.id == shown)
                .or_else(|| {
                    let mut drives = state.drives.iter();
                    drives.position(|drive| Some(drive.letter()) == view.drive)
                })
                .or_else(|| {
                    let mut tabs = state.tabs.iter();
                    tabs.position(|tab| windows.starts_with(&tab.root))
                });
            if !state.tabs.is_empty() {
                show(this, at.unwrap_or(0), cx);
            }
        });
    })
    .detach();
}

/// Puts a tab on screen: its drive is measured the first time.
fn show(app: &mut AflaApp, at: usize, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    state.close_dialog();
    state.sweep = None;
    state.at = at;
    state.show_tab.set(Some(at));
    let letter = state.tab().root.to_string_lossy().chars().next();
    settings_store::save_view(cx, |s| s.storage.drive = letter);
    if app.storage.tab().scan.is_none() {
        measure(app, cx);
    } else {
        go(app, None, cx);
    }
}

/// Opens one more tab on `folder`.
fn add_tab(app: &mut AflaApp, folder: PathBuf, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    let Some(root) = folder.ancestors().last().map(Path::to_path_buf) else {
        return;
    };
    if !state.room_for_tabs() {
        return;
    }
    let mut tab = state.new_tab(root, true);
    tab.folder = folder;
    state.tabs.push(tab);
    let at = state.tabs.len() - 1;
    save_tabs(app, cx);
    show(app, at, cx);
}

fn close_tab(app: &mut AflaApp, at: usize, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    if !state.tabs.get(at).is_some_and(|tab| tab.extra) {
        return;
    }
    let shown = state.tab().id;
    state.tabs.remove(at);
    let same = state.tabs.iter().position(|tab| tab.id == shown);
    save_tabs(app, cx);
    match same {
        Some(at) => app.storage.at = at,
        None => show(app, at - 1, cx),
    }
    cx.notify();
}

/// The tabs opened with "+" come back at the next start, each at its drive.
fn save_tabs(app: &AflaApp, cx: &mut Context<AflaApp>) {
    let extra = app.storage.tabs.iter().filter(|tab| tab.extra);
    let mut letters = extra.map(|tab| tab.root.to_string_lossy().chars().next());
    let saved = std::array::from_fn(|_| letters.next().flatten());
    settings_store::save_view(cx, |s| s.storage.extra = saved);
}

/// Measures the drive on screen from the beginning, for all its tabs.
fn measure(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    let root = state.tab().root.clone();
    if root.as_os_str().is_empty() {
        return;
    }
    let scan = Arc::new(Scan::start(&root));
    for tab in state.tabs.iter_mut().filter(|tab| tab.root == root) {
        tab.scan = Some(scan.clone());
    }
    go(app, None, cx);
}

/// Shows a folder in the tab on screen, or reads again the one there (`None`).
fn go(app: &mut AflaApp, to: Option<PathBuf>, cx: &mut Context<AflaApp>) {
    app.storage.path = None;
    app.storage.show_part.set(Some(usize::MAX));
    let id = app.storage.tab().id;
    read(app, id, to, cx);
}

/// The same in the tab `at`, which comes on screen.
fn go_in(app: &mut AflaApp, at: usize, to: PathBuf, cx: &mut Context<AflaApp>) {
    if at != app.storage.at {
        show(app, at, cx);
    }
    go(app, Some(to), cx);
}

/// The same in any tab.
fn read(app: &mut AflaApp, id: u64, to: Option<PathBuf>, cx: &mut Context<AflaApp>) {
    let Some(tab) = app.storage.tabs.iter_mut().find(|tab| tab.id == id) else {
        return;
    };
    if let Some(to) = to.filter(|to| *to != tab.folder) {
        tab.folder = to;
        tab.items = None;
        tab.selected.clear();
        tab.anchor = None;
        tab.cursor = None;
        tab.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }
    let folder = tab.folder.clone();
    let task = cx.background_executor().spawn({
        let folder = folder.clone();
        async move { storage::list(&folder).map_err(|error| error.to_string()) }
    });
    cx.spawn(async move |this, cx| {
        let items = task.await;
        let _ = this.update(cx, |this, cx| {
            let Some(tab) = this.storage.tabs.iter_mut().find(|tab| tab.id == id) else {
                return;
            };
            if tab.folder != folder {
                return;
            }
            // Gone while another page was open: the nearest one still there.
            if items.is_err()
                && !folder.exists()
                && let Some(parent) = folder.parent()
            {
                read(this, id, Some(parent.to_path_buf()), cx);
                return;
            }
            if let (Some(scan), Ok(items)) = (&tab.scan, &items) {
                scan.sync(&folder, items, &[]);
            }
            let view = settings(cx).storage;
            let mut items = items;
            tab.hidden = 0;
            if let Ok(items) = &mut items {
                let all = items.len();
                items.retain(|item| view.shows(item));
                tab.hidden = all - items.len();
            }
            tab.items = Some(items);
            let names: HashSet<OsString> =
                tab.items().iter().map(|item| item.name.clone()).collect();
            tab.selected.retain(|name| names.contains(name));
            // Development builds only: AFLA_DEV_STORAGE=<name> chooses it.
            if let Some(name) = crate::app::dev_env("AFLA_DEV_STORAGE") {
                tab.selected.insert(name.into());
            }
            tab.arrange(settings(cx));
            // The one a written path named, or the last chosen: in view.
            if let Some(at) = tab.at(&tab.cursor) {
                tab.reach(at);
            }
            tick(this, cx);
            cx.notify();
        });
    })
    .detach();
    cx.notify();
}

/// While the drive is measured and the page is on screen, its sizes grow.
fn tick(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.storage.ticking || !app.storage.tab().measuring() {
        return;
    }
    app.storage.ticking = true;
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            let more = this.update(cx, |this, cx| {
                let more = this.page == Page::Storage && this.storage.tab().measuring();
                this.storage.ticking = more;
                this.storage.tab_mut().arrange(settings(cx));
                cx.notify();
                more
            });
            if !matches!(more, Ok(true)) {
                break;
            }
        }
    })
    .detach();
}

/// Copies, moves or deletes, then reads again what changed.
fn work(
    app: &mut AflaApp,
    job: Job,
    paths: Vec<PathBuf>,
    to: Option<PathBuf>,
    cx: &mut Context<AflaApp>,
) {
    if paths.is_empty() || app.storage.busy {
        return;
    }
    app.storage.busy = true;
    app.storage.ask = None;
    cx.notify();
    // Every folder that changes, with what must be measured again in it.
    let mut touched: Vec<(PathBuf, Vec<OsString>)> = Vec::new();
    if job != Job::Copy {
        for parent in paths.iter().filter_map(|path| path.parent()) {
            if !touched.iter().any(|(folder, _)| folder == parent) {
                touched.push((parent.to_path_buf(), Vec::new()));
            }
        }
    }
    if let Some(to) = &to {
        let names = paths.iter().filter_map(|path| path.file_name());
        touched.retain(|(folder, _)| folder != to);
        touched.push((to.clone(), names.map(OsString::from).collect()));
    }
    let task = cx.background_executor().spawn(async move {
        let result = storage::run(job, &paths, to.as_deref());
        let touched: Vec<_> = touched
            .into_iter()
            .map(|(folder, again)| (storage::list(&folder).ok(), folder, again))
            .collect();
        (result, touched, paths)
    });
    cx.spawn(async move |this, cx| {
        let (result, touched, paths) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.storage.busy = false;
            for (items, folder, again) in &touched {
                if let (Some(scan), Some(items)) = (this.storage.scan_of(folder), items) {
                    scan.sync(folder, items, again);
                }
            }
            if job == Job::Move && result == Ok(true) {
                this.storage.cut.retain(|path| !paths.contains(path));
                // Unless something else was copied or cut in the meantime.
                if file_clipboard::get().is_some_and(|(now, cut)| cut && now == paths) {
                    file_clipboard::clear();
                }
            }
            tell(
                result.map(|done| done.then_some(paths.len())),
                match job {
                    Job::Copy => 0,
                    Job::Move => 1,
                    Job::Recycle => 2,
                },
                cx,
            );
            let folders: Vec<PathBuf> = touched.into_iter().map(|(_, folder, _)| folder).collect();
            read_again(this, &folders, cx);
        });
    })
    .detach();
}

/// Reads again the tabs on one of these folders, and the one on screen.
fn read_again(app: &mut AflaApp, folders: &[PathBuf], cx: &mut Context<AflaApp>) {
    let state = &app.storage;
    let shown = state.tab().id;
    let ids: Vec<u64> = state
        .tabs
        .iter()
        .filter(|tab| tab.id == shown || folders.contains(&tab.folder))
        .map(|tab| tab.id)
        .collect();
    for id in ids {
        read(app, id, None, cx);
    }
}

/// Tells how it went: `None`, the user stopped it.
fn tell(result: Result<Option<usize>, String>, done: usize, cx: &mut Context<AflaApp>) {
    let texts = &tools(cx).storage;
    match result {
        Ok(Some(count)) => {
            let text = format!("{}: {count}", texts.done[done]);
            settings_store::set_notice_in(cx, LogTag::Windows, text, true);
        }
        Ok(None) => {}
        Err(error) => {
            let text = format!("{}: {error}", texts.failed);
            settings_store::set_failure_in(cx, LogTag::Windows, text);
        }
    }
}

fn paste(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.storage.busy {
        return;
    }
    // From here or from File Explorer: the clipboard is the same.
    let Some((paths, cut)) = file_clipboard::get() else {
        return;
    };
    let to = app.storage.tab().folder.clone();
    if cut && !app.storage.can_change(&paths) {
        let kept = tools(cx).storage.kept;
        settings_store::show_tip(cx, kept);
        return;
    }
    // Not into itself, nor (a move) where it already is.
    let into_itself = paths.iter().any(|path| to.starts_with(path));
    if into_itself || (cut && paths.iter().any(|path| path.parent() == Some(&to))) {
        return;
    }
    if cut {
        // Faded where they still show, and off the clipboard once moved.
        app.storage.cut = paths.clone();
    }
    let job = if cut { Job::Move } else { Job::Copy };
    work(app, job, paths, Some(to), cx);
}

/// What is chosen, when the page may change it; otherwise says why not.
fn changeable(app: &AflaApp, cx: &mut Context<AflaApp>) -> Option<Vec<PathBuf>> {
    let paths = app.storage.tab().chosen();
    if paths.is_empty() {
        return None;
    }
    if !app.storage.can_change(&paths) {
        let kept = tools(cx).storage.kept;
        settings_store::show_tip(cx, kept);
        return None;
    }
    Some(paths)
}

fn keep_for_paste(app: &mut AflaApp, cut: bool, cx: &mut Context<AflaApp>) {
    let paths = if cut {
        changeable(app, cx).unwrap_or_default()
    } else {
        app.storage.tab().chosen()
    };
    if paths.is_empty() {
        return;
    }
    match file_clipboard::put(&paths, cut) {
        Ok(()) => app.storage.cut = if cut { paths } else { Vec::new() },
        Err(error) => tell(Err(error), 0, cx),
    }
    cx.notify();
}

fn ask_delete(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if changeable(app, cx).is_some() {
        app.storage.ask = Some(Ask::Delete);
        cx.notify();
    }
}

/// Asks for a name: a new one for the only item chosen, or a new folder's.
fn ask_name(app: &mut AflaApp, new: bool, window: &mut Window, cx: &mut Context<AflaApp>) {
    let (ask, name) = if new {
        (Ask::NewFolder, String::new())
    } else if app.storage.tab().selected.len() == 1
        && let Some(paths) = changeable(app, cx)
        && let Some(name) = paths[0].file_name()
    {
        (
            Ask::Rename(name.to_os_string()),
            name.to_string_lossy().into_owned(),
        )
    } else {
        return;
    };
    // As in File Explorer the ending is left out of what typing replaces.
    let ending = match &ask {
        Ask::Rename(name) => Path::new(name).extension().filter(|_| {
            let mut items = app.storage.tab().items().iter();
            items.any(|item| item.name == *name && !item.folder)
        }),
        _ => None,
    };
    let stem = name.len() - ending.map_or(0, |ending| ending.to_string_lossy().len() + 1);
    let input = field(name, stem, window, cx);
    app.storage.typed_in = Some(input.read(cx).focus_handle(cx));
    app.storage.input = Some(input);
    app.storage.ask = Some(ask);
    cx.notify();
}

/// A text field that has the keyboard, its first `chosen` bytes selected.
fn field(
    text: String,
    chosen: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Entity<InputState> {
    cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        input.set_value(text, window, cx);
        input.set_selected_range(0..chosen, cx);
        input.focus(window, cx);
        input
    })
}

/// Goes where the path written by hand leads.
fn follow_path(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(input) = app.storage.path.clone() else {
        return;
    };
    let text = input.read(cx).value().to_string();
    let task = cx
        .background_executor()
        .spawn(async move { storage::resolve(&text) });
    cx.spawn(async move |this, cx| {
        let found = task.await;
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.storage;
            // Closed, or being written again, in the meantime.
            if state.path.as_ref() != Some(&input) {
                return;
            }
            let at = found.as_ref().and_then(|(folder, _)| state.tab_for(folder));
            let (Some((folder, file)), Some(at)) = (found, at) else {
                state.path_missing = true;
                cx.notify();
                return;
            };
            go_in(this, at, folder, cx);
            if let Some(file) = file {
                let tab = this.storage.tab_mut();
                tab.selected = HashSet::from([file.clone()]);
                tab.anchor = Some(file.clone());
                tab.cursor = Some(file);
            }
        });
    })
    .detach();
}

/// The dialog's button, or Enter in it.
fn confirm(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let name = app
        .storage
        .input
        .as_ref()
        .map(|input| input.read(cx).value().trim().to_string())
        .unwrap_or_default();
    let folder = app.storage.tab().folder.clone();
    let (result, done) = match &app.storage.ask {
        Some(Ask::Delete) => {
            if let Some(paths) = changeable(app, cx) {
                work(app, Job::Recycle, paths, None, cx);
            }
            return;
        }
        Some(_) if !valid_name(&name) => return,
        Some(Ask::Rename(old)) => (storage::rename(&folder.join(old), &name), 3),
        Some(Ask::NewFolder) => (storage::new_folder(&folder, &name), 4),
        None => return,
    };
    app.storage.close_dialog();
    if result.is_ok() {
        choose_only(app, OsString::from(&name));
    }
    tell(result.map(|()| Some(1)), done, cx);
    read_again(app, &[folder], cx);
}

fn choose_only(app: &mut AflaApp, name: OsString) {
    let tab = app.storage.tab_mut();
    tab.selected = HashSet::from([name.clone()]);
    tab.anchor = Some(name.clone());
    tab.cursor = Some(name);
}

/// Enters a folder, or opens a file with its own program. A link or a shortcut
/// to a folder enters that one.
fn enter(app: &mut AflaApp, name: &OsString, cx: &mut Context<AflaApp>) {
    let tab = app.storage.tab();
    let path = tab.folder.join(name);
    let plain = tab
        .items()
        .iter()
        .any(|item| item.name == *name && item.folder && !item.link);
    if plain {
        return go(app, Some(path), cx);
    }
    let from = (tab.id, tab.folder.clone());
    follow(app, path, cx, move |this, to, cx| {
        let tab = this.storage.tab();
        // Somewhere else in the meantime: that one stays.
        if (tab.id, &tab.folder) == (from.0, &from.1)
            && let Some(at) = this.storage.tab_for(&to)
        {
            go_in(this, at, to, cx);
        }
    });
}

/// Hands `then` the folder `path` leads to; a file opens with its program.
fn follow(
    _: &AflaApp,
    path: PathBuf,
    cx: &mut Context<AflaApp>,
    then: impl FnOnce(&mut AflaApp, PathBuf, &mut Context<AflaApp>) + 'static,
) {
    // A thread of its own: a program may keep Windows waiting.
    let (done, answer) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let led = storage::leads_to(&path).and_then(|folder| match folder {
            Some(folder) => Ok(Some(folder)),
            None => storage::open(&path).map(|()| None),
        });
        let _ = done.send(led);
    });
    cx.spawn(async move |this, cx| {
        let led = answer.await;
        let _ = this.update(cx, |this, cx| match led {
            Ok(Ok(Some(folder))) => then(this, folder, cx),
            Ok(Err(error)) => tell(Err(error), 0, cx),
            _ => {}
        });
    })
    .detach();
}

fn select(app: &mut AflaApp, at: usize, held: Modifiers, cx: &mut Context<AflaApp>) {
    let tab = app.storage.tab_mut();
    let Some(name) = tab.items().get(at).map(|item| item.name.clone()) else {
        return;
    };
    if held.shift
        && let Some(anchor) = tab.at(&tab.anchor)
    {
        let names: Vec<OsString> = tab.items()[anchor.min(at)..=anchor.max(at)]
            .iter()
            .map(|item| item.name.clone())
            .collect();
        tab.selected = names.into_iter().collect();
    } else if held.control {
        if !tab.selected.remove(&name) {
            tab.selected.insert(name.clone());
        }
        tab.anchor = Some(name.clone());
    } else {
        tab.selected = HashSet::from([name.clone()]);
        tab.anchor = Some(name.clone());
    }
    tab.cursor = Some(name);
    cx.notify();
}

/// The arrows, Home, End and the page keys; with Shift the selection grows.
fn walk(app: &mut AflaApp, key: &str, shift: bool, cx: &mut Context<AflaApp>) {
    let tab = app.storage.tab();
    let Some(last) = tab.items().len().checked_sub(1) else {
        return;
    };
    let height = f32::from(tab.list().bounds().size.height);
    let columns = tab.columns.max(1);
    let page = (height / tab.row_height().max(1.)).max(1.) as usize * columns;
    let at = match (key, tab.at(&tab.cursor)) {
        ("home", _) => 0,
        ("end", _) => last,
        (_, None) => 0,
        ("left", Some(at)) => at.saturating_sub(1),
        ("right", Some(at)) => (at + 1).min(last),
        ("up", Some(at)) => at.saturating_sub(columns),
        ("pageup", Some(at)) => at.saturating_sub(page),
        ("pagedown", Some(at)) => (at + page).min(last),
        (_, Some(at)) => (at + columns).min(last),
    };
    let held = Modifiers {
        shift,
        ..Default::default()
    };
    select(app, at, held, cx);
    app.storage.tab().reach(at);
}

/// The left button went down on the list: a click, or a rectangle's corner.
fn sweep_from(app: &mut AflaApp, event: &MouseDownEvent, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    state.swept = false;
    // The blocks of the map leave no room to start from.
    if settings(cx).storage.style == StorageStyle::Map {
        return;
    }
    let list = state.tab().list();
    let view = list.bounds();
    // The scrollbar is along the right edge.
    if event.position.x > view.right() - px(SCROLL_ARROW) {
        return;
    }
    let held = event.modifiers;
    state.sweep = Some(Sweep {
        x: event.position.x,
        y: event.position.y - view.top() - list.offset().y,
        now: event.position,
        kept: if held.control || held.shift {
            state.tab().selected.clone()
        } else {
            HashSet::new()
        },
        moved: false,
        last: Instant::now(),
    });
    cx.notify();
}

/// Chooses what the rectangle touches now.
fn sweep(state: &mut StorageState) {
    let tab = state.tab();
    let list = tab.list();
    let Some(sweep) = &state.sweep else {
        return;
    };
    let to = sweep.now.y - list.bounds().top() - list.offset().y;
    let rows = rows_touched(sweep.y.into(), to.into(), tab.row_height(), tab.lines());
    let columns = tab.columns.max(1);
    let left = list.bounds().left();
    let across = if columns == 1 {
        0..1
    } else {
        let width = f32::from(list.bounds().size.width) - SCROLL_ARROW;
        rows_touched(
            (sweep.x - left).into(),
            (sweep.now.x - left).into(),
            width / columns as f32,
            columns,
        )
    };
    let mut selected = sweep.kept.clone();
    for line in rows {
        let touched = across.clone().map(|column| line * columns + column);
        selected.extend(
            touched
                .filter_map(|at| tab.items().get(at))
                .map(|item| item.name.clone()),
        );
    }
    state.tab_mut().selected = selected;
}

fn sweep_to(app: &mut AflaApp, to: Point<Pixels>, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    let list = state.tab().list();
    let Some(now) = &mut state.sweep else {
        return;
    };
    let down = to.y - list.bounds().top() - list.offset().y;
    now.now = to;
    now.moved |= (to.x - now.x).abs().max((down - now.y).abs()) > px(4.);
    if now.moved {
        state.swept = true;
        sweep(state);
        cx.notify();
    }
}

fn sweep_end(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    let Some(sweep) = state.sweep.take() else {
        return;
    };
    // A click under the last row lets go of what was chosen.
    let tab = state.tab_mut();
    let rows = tab.row_height() * tab.lines() as f32;
    if !sweep.moved && f32::from(sweep.y) > rows {
        tab.selected = sweep.kept;
    }
    cx.notify();
}

/// Each frame while the rectangle goes past the top or the bottom: the list
/// follows, faster the farther the mouse is.
fn sweep_step(app: &mut AflaApp, window: &mut Window) {
    let state = &mut app.storage;
    let list = state.tab().list();
    let view = list.bounds();
    let Some(now) = state.sweep.as_mut().filter(|sweep| sweep.moved) else {
        return;
    };
    let seconds = now.last.elapsed().as_secs_f32().min(0.05);
    now.last = Instant::now();
    let beyond = if now.now.y < view.top() {
        now.now.y - view.top()
    } else if now.now.y > view.bottom() {
        now.now.y - view.bottom()
    } else {
        return;
    };
    let step = (f32::from(beyond) * 12.).clamp(-2400., 2400.) * seconds;
    let offset = list.offset();
    let lowest = -list.max_offset().y.max(px(0.));
    let y = (offset.y - px(step)).clamp(lowest, px(0.));
    if y != offset.y {
        list.set_offset(point(offset.x, y));
        sweep(state);
        window.request_animation_frame();
    }
}

/// What the menu of the right button and the keyboard can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Open,
    OpenAdmin,
    NewTab,
    Show,
    Copy,
    Cut,
    Paste,
    CopyPath,
    Shortcut,
    Rename,
    Delete,
    NewFolder,
    SelectAll,
    Unselect,
    Refresh,
    Properties,
    Up,
    WritePath,
    CloseTab,
    /// The whole screen, on or off.
    Full,
    /// The tab after the one on screen, or the one before.
    Turn(bool),
}

/// The shortcut of a file manager that `keys` is, as in File Explorer.
fn act_for(keys: &Keystroke) -> Option<Act> {
    let held = keys.modifiers;
    if held.platform || held.function {
        return None;
    }
    Some(
        match (held.control, held.shift, held.alt, keys.key.as_str()) {
            (false, false, false, "enter") => Act::Open,
            (false, false, false, "delete") => Act::Delete,
            (false, false, false, "backspace") | (false, false, true, "up") => Act::Up,
            (false, false, false, "f2") => Act::Rename,
            (false, false, false, "f5") | (true, false, false, "r") => Act::Refresh,
            (false, false, false, "escape") => Act::Unselect,
            (false, false, false, "f11") => Act::Full,
            (true, false, false, "a") => Act::SelectAll,
            (true, false, false, "c" | "insert") => Act::Copy,
            (true, false, false, "x") => Act::Cut,
            (true, false, false, "v") | (false, true, false, "insert") => Act::Paste,
            (true, true, false, "c") => Act::CopyPath,
            (true, true, false, "n") => Act::NewFolder,
            (false, false, true, "enter") => Act::Properties,
            (true, false, false, "l") | (false, false, true, "d") | (false, false, false, "f4") => {
                Act::WritePath
            }
            (true, false, false, "w") => Act::CloseTab,
            (true, shift, false, "tab") => Act::Turn(!shift),
            _ => return None,
        },
    )
}

/// The whole screen, or the window again. The only place that asks Windows for
/// it, so `full` always says what was asked last.
pub fn turn_full(app: &mut AflaApp, window: &Window) {
    app.storage.full = !app.storage.full;
    window.toggle_fullscreen();
}

fn act(app: &mut AflaApp, what: Act, window: &mut Window, cx: &mut Context<AflaApp>) {
    app.storage.menu = None;
    cx.notify();
    let tab = app.storage.tab();
    let chosen = tab.chosen();
    let one = chosen.first().filter(|_| chosen.len() == 1).cloned();
    match what {
        Act::Open => {
            if let Some(name) = one.as_deref().and_then(Path::file_name) {
                enter(app, &name.to_os_string(), cx);
            }
        }
        Act::OpenAdmin => {
            let Some(path) = one else { return };
            let task = cx
                .background_executor()
                .spawn(async move { afla_system::processes::run_as_admin(&path) });
            cx.spawn(async move |this, cx| {
                if let Err(error) = task.await {
                    let _ = this.update(cx, |_, cx| tell(Err(error.to_string()), 0, cx));
                }
            })
            .detach();
        }
        Act::NewTab => {
            if let Some(path) = one {
                follow(app, path, cx, add_tab);
            }
        }
        Act::Show => {
            let shown = afla_system::processes::show_in_folder(&tab.chosen_or_folder()[0]);
            if let Err(error) = shown {
                tell(Err(error.to_string()), 0, cx);
            }
        }
        Act::Copy => keep_for_paste(app, false, cx),
        Act::Cut => keep_for_paste(app, true, cx),
        Act::Paste => paste(app, cx),
        Act::CopyPath => {
            // In quotes and one per line, as File Explorer writes them.
            let paths = tab.chosen_or_folder();
            let lines: Vec<String> = paths
                .iter()
                .map(|path| format!("\"{}\"", path.display()))
                .collect();
            cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\r\n")));
        }
        Act::Shortcut => {
            let Some(path) = one else { return };
            let folder = tab.folder.clone();
            // A folder's name has no ending to leave out.
            let folders = tab.items().iter().filter(|item| item.folder);
            let whole = folders
                .map(|item| Some(item.name.as_os_str()))
                .any(|name| name == path.file_name());
            let name = if whole {
                path.file_name()
            } else {
                path.file_stem()
            };
            let name = name.unwrap_or_default().to_string_lossy();
            let name = format!("{name} - {}", tools(cx).storage.shortcut_name);
            let made = afla_system::shortcuts::create_in(&path, &name, &folder);
            if let Some(name) = made.as_ref().ok().and_then(|link| link.file_name()) {
                choose_only(app, name.to_os_string());
            }
            tell(made.map(|_| Some(1)), 5, cx);
            read_again(app, &[folder], cx);
        }
        Act::Rename => ask_name(app, false, window, cx),
        Act::Delete => ask_delete(app, cx),
        Act::NewFolder => ask_name(app, true, window, cx),
        Act::SelectAll => {
            let names = tab.items().iter().map(|item| item.name.clone()).collect();
            app.storage.tab_mut().selected = names;
        }
        // Esc leaves the full screen first, as everywhere.
        Act::Unselect if app.storage.full => turn_full(app, window),
        Act::Unselect => app.storage.tab_mut().selected.clear(),
        Act::Full => turn_full(app, window),
        Act::Refresh => measure(app, cx),
        Act::Properties => {
            let path = tab.chosen_or_folder()[0].clone();
            // On this thread but after this update: Windows can call the
            // window back before it returns.
            cx.spawn(async move |this, cx| {
                if let Err(error) = storage::properties(&path) {
                    let _ = this.update(cx, |_, cx| tell(Err(error), 0, cx));
                }
            })
            .detach();
        }
        Act::Up => {
            if let Some(parent) = tab.folder.parent() {
                go(app, Some(parent.to_path_buf()), cx);
            }
        }
        Act::WritePath => {
            let path = tab.folder.to_string_lossy().into_owned();
            let all = path.len();
            app.storage.path_missing = false;
            let input = field(path, all, window, cx);
            app.storage.typed_in = Some(input.read(cx).focus_handle(cx));
            app.storage.path = Some(input);
        }
        Act::CloseTab => close_tab(app, app.storage.at, cx),
        Act::Turn(on) => {
            let count = app.storage.tabs.len();
            if count > 1 {
                let step = if on { 1 } else { count - 1 };
                show(app, (app.storage.at + step) % count, cx);
            }
        }
    }
}

/// The keys of a file manager, when no text field has the keyboard. `false`:
/// not one of them.
pub fn key(
    app: &mut AflaApp,
    keys: &Keystroke,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> bool {
    let has_keyboard = |input: &Option<Entity<InputState>>, cx: &App| {
        input
            .as_ref()
            .is_some_and(|input| input.read(cx).focus_handle(cx).is_focused(window))
    };
    if keys.key == "enter" && has_keyboard(&app.storage.path, cx) {
        follow_path(app, cx);
        return true;
    }
    if app.storage.ask.is_some() {
        // Enter on one of the dialog's buttons is that button's.
        let writing = has_keyboard(&app.storage.input, cx);
        if keys.key == "enter" && (writing || app.focus.is_focused(window)) {
            confirm(app, cx);
            return true;
        }
        return false;
    }
    if !app.focus.is_focused(window) {
        return false;
    }
    let held = keys.modifiers;
    let sideways = settings(cx).storage.style != StorageStyle::Details;
    if (matches!(
        keys.key.as_str(),
        "up" | "down" | "home" | "end" | "pageup" | "pagedown"
    ) || sideways && matches!(keys.key.as_str(), "left" | "right"))
        && !held.control
        && !held.alt
        && !held.platform
    {
        app.storage.menu = None;
        walk(app, &keys.key, held.shift, cx);
        return true;
    }
    let Some(what) = act_for(keys) else {
        return false;
    };
    act(app, what, window, cx);
    true
}

pub fn render(
    app: &mut AflaApp,
    window: &mut Window,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if !std::mem::replace(&mut app.storage.asked, true) {
        open(cx);
    }
    // A click elsewhere puts the path's parts back.
    let state = &mut app.storage;
    if let Some(path) = &state.path
        && !path.read(cx).focus_handle(cx).is_focused(window)
    {
        state.path = None;
    }
    if state.path.is_none()
        && state.input.is_none()
        && let Some(field) = state.typed_in.take()
        && field.is_focused(window)
    {
        window.focus(&app.focus, cx);
    }
    dev_view(app, window, cx);
    sweep_step(app, window);
    look::follow_chosen(app, s, window, cx);
    let p = ui.p;
    let texts = &tools(cx).storage;
    let view = s.storage;
    app.storage.tab_mut().columns = look::columns(&app.storage.area, s);
    let tab = app.storage.tab();
    let info = Page::Storage.info(s.language, s.mode);
    let rows = tab.lines();
    let message = match &tab.items {
        None => Some(texts.reading.to_string()),
        Some(Err(error)) => Some(format!("{}: {error}", texts.unreadable)),
        Some(Ok(items)) if items.is_empty() => Some(texts.empty.to_string()),
        _ => None,
    };
    let scroll = tab.scroll.clone();
    let row_ui = ui.clone();
    let list = uniform_list(
        "storage-list",
        rows,
        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            if matches!(view.style, StorageStyle::Icons | StorageStyle::Large) {
                return range
                    .filter_map(|at| look::line(this, at, s, &row_ui, cx))
                    .collect::<Vec<_>>();
            }
            // Bars are as long as the part of the folder each one takes.
            let all: u64 = this.storage.tab().items().iter().map(|i| i.bytes).sum();
            range
                .filter_map(|at| row(this, at, all.max(1), &row_ui, cx))
                .collect::<Vec<_>>()
        }),
    );
    let items = if view.style == StorageStyle::Map && rows > 0 {
        look::map(app, s, ui, cx)
    } else {
        fast_list("storage", list, &scroll)
    };
    let list = v_flex()
        .id("storage-area")
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_hidden()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, window, cx| {
                window.focus(&this.focus, cx);
                sweep_from(this, event, cx);
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, event: &MouseDownEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.storage.tab_mut().selected.clear();
                this.storage.menu = Some((MenuKind::Items, event.position));
                cx.notify();
            }),
        )
        .child(look::measured(&app.storage.area))
        .child(items)
        .children(sweep_mark(&app.storage, &p, cx));
    let page = v_flex()
        .map(|page| {
            if app.storage.full {
                page.p_3().gap_3()
            } else {
                let header = page_header(info.title, s.explain.pick(texts.subtitle), &p);
                page.p_7().gap_4().child(header.flex_shrink_0())
            }
        })
        .child(tab_bar(app, ui, cx).flex_shrink_0())
        .child(
            card(&p)
                .flex_1()
                .gap_3()
                .child(path_bar(app, ui, cx))
                .child(look::tool_bar(s, app.storage.full, ui, cx))
                .child(
                    h_flex()
                        .flex_1()
                        .min_h(size_px(LIST_MIN_HEIGHT))
                        .w_full()
                        .gap_4()
                        .items_stretch()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_3()
                                .when(view.style != StorageStyle::Map, |part| {
                                    part.child(titles(app, s, ui, cx))
                                })
                                .children(
                                    message.map(|text| status_line(IconName::Folder, text, &p)),
                                )
                                .child(list),
                        )
                        .when(view.preview, |row| row.child(look::side(app, s, ui))),
                )
                .child(status_bar(app, ui, cx)),
        );
    list_page("storage-page", page, &ui.scroll)
}

/// Development builds only: AFLA_DEV_STORAGE_VIEW=menu|shown|path|full|tabs|sweep shows
/// that part once, and a folder's path goes there, for screenshots.
fn dev_view(app: &mut AflaApp, window: &mut Window, cx: &mut Context<AflaApp>) {
    static DONE: std::sync::Once = std::sync::Once::new();
    if app.storage.tab().row_height() == 0. || DONE.is_completed() {
        return;
    }
    let view = crate::app::dev_env("AFLA_DEV_STORAGE_VIEW");
    let mut first = false;
    DONE.call_once(|| first = true);
    match view.as_deref().filter(|_| first) {
        Some("menu") => {
            app.storage.menu = Some((MenuKind::Items, point(px(700.), px(420.))));
        }
        Some("shown") => {
            app.storage.menu = Some((MenuKind::Shown, point(px(900.), px(420.))));
        }
        Some("path") => act(app, Act::WritePath, window, cx),
        Some("full") => act(app, Act::Full, window, cx),
        Some(folder) if folder.contains(':') => go(app, Some(folder.into()), cx),
        Some("tabs") => {
            let folder = app.storage.tab().folder.clone();
            for _ in 0..EXTRA_TABS {
                add_tab(app, folder.clone(), cx);
            }
        }
        Some("sweep") => {
            app.storage.sweep = Some(Sweep {
                x: px(500.),
                y: px(20.),
                now: point(px(900.), px(620.)),
                kept: HashSet::new(),
                moved: true,
                last: Instant::now(),
            });
            sweep(&mut app.storage);
        }
        _ => {}
    }
}

/// The rectangle, and while the button is down the layer that follows the
/// mouse over the whole window.
fn sweep_mark(state: &StorageState, p: &Palette, cx: &Context<AflaApp>) -> Option<Div> {
    let sweep = state.sweep.as_ref()?;
    let list = state.tab().list();
    let origin = list.bounds().origin;
    let (x, y) = (sweep.now.x - origin.x, sweep.now.y - origin.y);
    let (from_x, from_y) = (sweep.x - origin.x, sweep.y + list.offset().y);
    let mark = sweep.moved.then(|| {
        div()
            .absolute()
            .left(x.min(from_x))
            .top(y.min(from_y))
            .w((x - from_x).abs())
            .h((y - from_y).abs())
            .rounded(px(8.))
            .border_1()
            .border_color(p.accent)
            .bg(p.accent_wash(0.12))
    });
    let this = cx.entity().downgrade();
    let follow = canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let app = this.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = app.update(cx, |app, cx| {
                        if event.pressed_button == Some(MouseButton::Left) {
                            sweep_to(app, event.position, cx);
                        } else {
                            // Let go outside the window.
                            sweep_end(app, cx);
                        }
                    });
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let _ = this.update(cx, sweep_end);
                }
            });
        },
    )
    .absolute()
    .size_0();
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .children(mark)
            .child(follow),
    )
}

/// The drives in one row, the one on screen edged in red, then the tabs
/// opened with "+".
fn tab_bar(app: &AflaApp, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
    let mut row = h_flex().id("storage-tabs").gap_2().items_center();
    for (at, tab) in state.tabs.iter().enumerate() {
        let Some(drive) = state.drives.iter().find(|drive| drive.root == tab.root) else {
            continue;
        };
        let here = at == state.at;
        let letter = drive.letter();
        let used = drive.total.saturating_sub(drive.free);
        let free = format!(
            "{} {} {}",
            bytes(drive.free),
            texts.free_of[0],
            bytes(drive.total)
        );
        let tip: SharedString = format!("{letter}: · {free}").into();
        let note = match tab.folder.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => free,
        };
        row = row.child(
            h_flex()
                .id(("storage-tab", tab.id as usize))
                .role(Role::Button)
                .aria_label(format!("{} {letter}", texts.free_of[1]))
                .safe_tooltip(cx, move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                })
                .flex_shrink_0()
                .h(size_px(36.))
                .pl_3()
                .pr(size_px(if tab.extra { 4. } else { 12. }))
                .gap_2()
                .items_center()
                .rounded(px(R_CONTROL))
                .bg(if here { p.raised } else { p.surface })
                .border_1()
                .border_color(if here { p.border_strong } else { p.border })
                .cursor_pointer()
                .when(!here, |tab| tab.hover(|tab| tab.bg(p.raised)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    // On screen already: back to the root of the drive.
                    if this.storage.at == at {
                        let root = this.storage.tab().root.clone();
                        go(this, Some(root), cx);
                    } else {
                        show(this, at, cx);
                    }
                }))
                .child(
                    Icon::new(IconName::HardDrive)
                        .size(size_px(15.))
                        .text_color(if here { p.accent } else { p.muted }),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{letter}:")),
                )
                .child(div().w(size_px(44.)).child(usage_bar(
                    used as f32 / drive.total as f32 * 100.,
                    p.accent,
                    4.,
                    &p,
                )))
                .child(
                    div()
                        .max_w(size_px(200.))
                        .truncate()
                        .text_xs()
                        .text_color(p.muted)
                        .child(note),
                )
                .when(tab.extra, |chip| {
                    chip.child(icon_button(
                        format!("storage-tab-close-{}", tab.id),
                        IconName::Close,
                        texts.close_tab,
                        26.,
                        if here { p.raised } else { p.surface },
                        Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            close_tab(this, at, cx);
                        }))),
                        ui,
                        cx,
                    ))
                }),
        );
    }
    let add = (!state.tabs.is_empty() && state.room_for_tabs()).then(|| {
        icon_button(
            "storage-tab-add",
            IconName::Plus,
            texts.new_tab,
            36.,
            p.surface,
            Some(Box::new(cx.listener(
                |this, event: &ClickEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    // Nothing to choose with one drive.
                    if let [drive] = this.storage.drives.as_slice() {
                        let root = drive.root.clone();
                        add_tab(this, root, cx);
                    } else {
                        this.storage.menu = Some((MenuKind::Drives, event.position()));
                        cx.notify();
                    }
                },
            ))),
            ui,
            cx,
        )
    });
    h_flex()
        .w_full()
        .gap_2()
        .items_center()
        .child(scroll_strip(
            "storage-tabs",
            row,
            &state.strip,
            &state.show_tab,
            ui,
            cx,
        ))
        .children(add)
}

/// Where the folder is: each part a button, on one line. A click beside them
/// (or Ctrl + L) turns it into a text field.
fn path_bar(app: &AflaApp, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
    let place = h_flex()
        .id("storage-path")
        .flex_1()
        .min_w_0()
        .h(size_px(38.))
        .px_1()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1();
    let place = if let Some(input) = &state.path {
        place
            .pl_3()
            .gap_3()
            .border_color(p.accent)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(input).appearance(false).px_0().text_sm()),
            )
            .when(state.path_missing, |place| {
                place.child(
                    div()
                        .flex_shrink_0()
                        .pr_2()
                        .text_xs()
                        .text_color(p.danger_text)
                        .child(texts.path_missing),
                )
            })
    } else {
        let mut parts: Vec<PathBuf> = state
            .tab()
            .folder
            .ancestors()
            .filter(|path| !path.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        parts.reverse();
        // `go` asks for the last one, whichever it is.
        if state.show_part.get() == Some(usize::MAX) {
            state.show_part.set(Some(parts.len().saturating_sub(1)));
        }
        let mut trail = h_flex().id("storage-trail").items_center();
        for (at, path) in parts.into_iter().enumerate() {
            let name = path.file_name().map_or_else(
                || path.to_string_lossy().trim_end_matches('\\').to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            let part = small_button(
                format!("storage-part-{at}"),
                name,
                None,
                ButtonKind::Ghost,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    window.focus(&this.focus, cx);
                    go(this, Some(path.clone()), cx)
                }),
                ui,
                cx,
            );
            trail = trail.child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .when(at > 0, |trail| {
                        trail.child(
                            Icon::new(IconName::ChevronRight)
                                .size(size_px(13.))
                                .text_color(p.dim),
                        )
                    })
                    .child(part),
            );
        }
        let write = |this: &mut AflaApp, window: &mut Window, cx: &mut Context<AflaApp>| {
            act(this, Act::WritePath, window, cx);
        };
        place
            .gap_1()
            .border_color(p.border_strong)
            .cursor_text()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| write(this, window, cx)))
            .child(
                scroll_strip(
                    "storage-trail",
                    trail,
                    &state.trail,
                    &state.show_part,
                    ui,
                    cx,
                )
                .flex_1(),
            )
            .child(icon_button(
                "storage-write",
                IconName::Pencil,
                texts.write_path,
                28.,
                p.surface,
                Some(Box::new(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        write(this, window, cx);
                    },
                ))),
                ui,
                cx,
            ))
    };
    let small = |key, icon, tip, what, cx: &mut Context<AflaApp>| {
        icon_button(
            key,
            icon,
            tip,
            34.,
            p.surface,
            Some(Box::new(cx.listener(
                move |this: &mut AflaApp, _: &ClickEvent, window, cx| act(this, what, window, cx),
            ))),
            ui,
            cx,
        )
    };
    h_flex()
        .gap_2()
        .items_center()
        .child(small(
            "storage-up",
            IconName::ArrowUp,
            texts.up,
            Act::Up,
            cx,
        ))
        .child(place)
        .child(small(
            "storage-refresh",
            IconName::RefreshCw,
            texts.refresh,
            Act::Refresh,
            cx,
        ))
}

/// What is chosen on the left, how the measure went on the right.
fn status_bar(app: &AflaApp, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
    let tab = state.tab();
    let items = tab.items();
    let chosen = || {
        items
            .iter()
            .filter(|item| tab.selected.contains(&item.name))
    };
    let left = if state.busy {
        texts.working.to_string()
    } else if tab.selected.is_empty() {
        let name = texts.items[usize::from(items.len() != 1)];
        format!("{} {name}", count(items.len() as u64))
    } else {
        format!(
            "{}: {} · {}",
            texts.selected,
            count(chosen().count() as u64),
            bytes(chosen().map(|item| item.bytes).sum())
        )
    };
    let left = if tab.hidden > 0 {
        let hidden = crate::i18n::storage::HIDDEN[crate::i18n::at(cx)];
        format!("{left} · {} {hidden}", count(tab.hidden as u64))
    } else {
        left
    };
    let measured = tab.scan.as_ref().map(|scan| {
        let progress = scan.progress();
        let mut text = match progress.took {
            None => format!("{} {}", texts.measuring, bytes(progress.bytes)),
            Some(took) => format!(
                "{} · {} {} {} {}",
                bytes(progress.bytes),
                count(progress.files.into()),
                texts.measured[0],
                format!("{:.1}", took.as_secs_f32()).replace('.', ","),
                texts.measured[1]
            ),
        };
        if progress.denied > 0 {
            text.push_str(&format!(" · {} {}", progress.denied, texts.denied));
        }
        div().text_color(p.dim).child(text)
    });
    h_flex()
        .flex_shrink_0()
        .gap_4()
        .justify_between()
        .text_xs()
        .child(div().flex_shrink_0().text_color(p.muted).child(left))
        .children(measured)
}

/// A row of the menu: its key, icon, label, shortcut and what it does.
type Entry = (&'static str, IconName, &'static str, String, Act);

/// The menu of the right button, in groups.
fn entries(state: &StorageState, texts: &crate::i18n::tools::Storage) -> Vec<Vec<Entry>> {
    let [enter, delete, shift] = texts.keys;
    let chosen = state.tab().chosen();
    let changes = state.can_change(&chosen);
    let one = chosen.first().filter(|_| chosen.len() == 1);
    let item = one.and_then(|path| {
        let mut items = state.tab().items().iter();
        items.find(|item| path.file_name() == Some(&item.name))
    });
    let program = item.is_some_and(|item| {
        let ending = Path::new(&item.name).extension();
        let ending = ending.map(|ending| ending.to_string_lossy().to_lowercase());
        !item.folder && matches!(ending.as_deref(), Some("exe" | "bat" | "cmd"))
    });
    let new_tab = state.room_for_tabs() && item.is_some_and(|item| item.folder);
    let plain = String::new;
    let row = |on: bool, key, icon, label, keys: String, act| -> Option<Entry> {
        on.then_some((key, icon, label, keys, act))
    };
    let some = !chosen.is_empty();
    let groups = [
        vec![
            row(
                one.is_some(),
                "open",
                IconName::FolderOpen,
                texts.open,
                enter.into(),
                Act::Open,
            ),
            row(
                program,
                "admin",
                IconName::ShieldUser,
                texts.open_admin,
                plain(),
                Act::OpenAdmin,
            ),
            row(
                new_tab,
                "tab",
                IconName::Plus,
                texts.new_tab,
                plain(),
                Act::NewTab,
            ),
            row(
                chosen.len() < 2,
                "show",
                IconName::ExternalLink,
                texts.show,
                plain(),
                Act::Show,
            ),
        ],
        vec![
            row(
                changes,
                "cut",
                IconName::Scissors,
                texts.cut,
                "Ctrl + X".into(),
                Act::Cut,
            ),
            row(
                some,
                "copy",
                IconName::Copy,
                texts.copy,
                "Ctrl + C".into(),
                Act::Copy,
            ),
            row(
                file_clipboard::has_files(),
                "paste",
                IconName::Clipboard,
                texts.paste,
                "Ctrl + V".into(),
                Act::Paste,
            ),
            row(
                true,
                "path",
                IconName::FileText,
                texts.copy_path,
                format!("Ctrl + {shift} + C"),
                Act::CopyPath,
            ),
        ],
        vec![
            row(
                one.is_some(),
                "shortcut",
                IconName::CornerDownLeft,
                texts.make_shortcut,
                plain(),
                Act::Shortcut,
            ),
            row(
                changes && one.is_some(),
                "rename",
                IconName::Pencil,
                texts.rename,
                "F2".into(),
                Act::Rename,
            ),
            row(
                changes,
                "delete",
                IconName::Trash,
                texts.delete,
                delete.into(),
                Act::Delete,
            ),
        ],
        vec![
            row(
                true,
                "new",
                IconName::FolderPlus,
                texts.new_folder,
                format!("Ctrl + {shift} + N"),
                Act::NewFolder,
            ),
            row(
                !some,
                "all",
                IconName::CheckCheck,
                texts.select_all,
                "Ctrl + A".into(),
                Act::SelectAll,
            ),
            row(
                !some,
                "again",
                IconName::RefreshCw,
                texts.refresh,
                "Ctrl + R".into(),
                Act::Refresh,
            ),
        ],
        vec![row(
            chosen.len() < 2,
            "properties",
            IconName::Info,
            texts.properties,
            format!("Alt + {enter}"),
            Act::Properties,
        )],
    ];
    groups
        .into_iter()
        .map(|group| group.into_iter().flatten().collect::<Vec<_>>())
        .filter(|group| !group.is_empty())
        .collect()
}

fn menu(app: &AflaApp, window: &Window, ui: &Ui, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    let (kind, at) = app.storage.menu?;
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
    let mut rows: Vec<AnyElement> = Vec::new();
    // As tall as its rows, to keep it inside the window.
    let mut height = 10.;
    match kind {
        MenuKind::Drives => {
            for drive in &state.drives {
                let root = drive.root.clone();
                rows.push(menu_row_with(
                    format!("storage-menu-{}", drive.letter()),
                    IconName::HardDrive,
                    format!("{}:", drive.letter()),
                    Some(
                        format!(
                            "{} {} {}",
                            bytes(drive.free),
                            texts.free_of[0],
                            bytes(drive.total)
                        )
                        .into(),
                    ),
                    cx.listener(move |this, _: &ClickEvent, _, cx| add_tab(this, root.clone(), cx)),
                    ui,
                    cx,
                ));
                height += 38.;
            }
        }
        MenuKind::Shown => {
            rows = look::shown_rows(settings(cx), ui, cx);
            height += 38. * rows.len() as f32;
        }
        MenuKind::Items => {
            for (at, group) in entries(state, texts).into_iter().enumerate() {
                if at > 0 {
                    let line = div().mx_2().my_1().h(px(1.)).flex_shrink_0().bg(p.border);
                    rows.push(line.into_any_element());
                    height += 11.;
                }
                for (key, icon, label, keys, what) in group {
                    rows.push(menu_row_with(
                        format!("storage-menu-{key}"),
                        icon,
                        label,
                        Some(keys.into()),
                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                            act(this, what, window, cx)
                        }),
                        ui,
                        cx,
                    ));
                    height += 38.;
                }
            }
            let chosen = state.tab().chosen();
            if !chosen.is_empty() && !state.can_change(&chosen) {
                let why = div().px_3().py_2().text_xs().text_color(p.dim);
                rows.push(why.child(texts.kept).into_any_element());
                height += 84.;
            }
        }
    }
    let factor = settings(cx).text_factor();
    let view = window.viewport_size();
    let (width, height) = (px(330. * factor), px(height * factor));
    let edge = px(8.);
    let x = at.x.min(view.width - width - edge).max(edge);
    let y = at.y.min(view.height - height - edge).max(edge);
    let panel = floating_panel(&p)
        .id("storage-menu")
        .absolute()
        .left(x)
        .top(y)
        .w(width)
        .max_h(view.height - edge * 2.)
        .occlude()
        .children(rows);
    let close = |this: &mut AflaApp, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<_>| {
        this.storage.menu = None;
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
                    .id("storage-menu-backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(close))
                    .on_mouse_down(MouseButton::Right, cx.listener(close)),
            )
            .child(crate::app::scroll_area("storage-menu", panel))
            .into_any_element(),
    )
}

fn titles(app: &AflaApp, s: Settings, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let view = s.storage;
    let tab = app.storage.tab();
    let all = !tab.selected.is_empty() && tab.selected.len() == tab.items().len();
    let mut titles = h_flex()
        .pr_4()
        .mr(px(SCROLL_ARROW))
        .gap_4()
        .text_xs()
        .child(
            tick_cell("storage-all".into(), texts.select_all, all, &p).on_click(cx.listener(
                move |this, _: &ClickEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    act(
                        this,
                        if all { Act::Unselect } else { Act::SelectAll },
                        window,
                        cx,
                    );
                },
            )),
        );
    // Without room, the size loses its bar and the date goes.
    let wide = app.columns_that_fit(cx) > 2;
    let size = if wide { SIZE_COLUMN } else { NUMBER };
    for (key, by, width) in [
        ("storage-by-name", StorageSort::Name, None),
        ("storage-by-size", StorageSort::Size, Some(size)),
        (
            "storage-by-modified",
            StorageSort::Modified,
            Some(MODIFIED_COLUMN),
        ),
    ] {
        if by == StorageSort::Modified && !wide {
            continue;
        }
        // The arrow points down for the biggest, the newest or A first.
        let title = sort_button(
            key,
            texts.columns[by as usize],
            (view.sort == by).then_some(view.reversed == (by == StorageSort::Name)),
            false,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                settings_store::save_view(cx, |s| {
                    s.storage.reversed = s.storage.sort == by && !s.storage.reversed;
                    s.storage.sort = by;
                });
                this.storage.tab_mut().arrange(settings(cx));
                cx.notify();
            }),
            &p,
        );
        titles = titles.child(match width {
            None => h_flex().flex_1().min_w_0().child(title),
            Some(width) => h_flex().w(size_px(width)).flex_shrink_0().child(title),
        });
    }
    titles
}

/// The tick box at the start of a row, with room around it for the mouse.
fn tick_cell(
    id: ElementId,
    label: impl Into<SharedString>,
    on: bool,
    p: &Palette,
) -> Stateful<Div> {
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .h_full()
        .w(size_px(34.))
        .flex_shrink_0()
        // The gap after it belongs to the name.
        .mr(size_px(-6.))
        .justify_end()
        .items_center()
        .cursor_pointer()
        .child(check_box(on, p))
}

pub fn when(modified: u64) -> String {
    if modified == 0 {
        return String::new();
    }
    let offset = crate::schedule::local_offset();
    let (days, _, minutes) = afla_core::schedule::local_parts(modified, offset);
    format!(
        "{} {:02}:{:02}",
        crate::sched_fields::date_text(days),
        minutes / 60,
        minutes % 60
    )
}

/// What the mouse does on an item, however it is drawn.
fn handled(
    element: Stateful<Div>,
    at: usize,
    name: OsString,
    selected: bool,
    cx: &mut Context<AflaApp>,
) -> Stateful<Div> {
    element
        .role(Role::Button)
        .cursor_pointer()
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            window.focus(&this.focus, cx);
            if this.storage.swept {
                return;
            }
            if event.click_count() == 2 {
                enter(this, &name, cx);
            } else {
                select(this, at, event.modifiers(), cx);
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                window.focus(&this.focus, cx);
                // On what is chosen it is for all of it.
                if !selected {
                    select(this, at, Modifiers::default(), cx);
                }
                this.storage.menu = Some((MenuKind::Items, event.position));
                cx.notify();
            }),
        )
}

fn row(
    app: &AflaApp,
    at: usize,
    all: u64,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let tab = app.storage.tab();
    let item = tab.items().get(at)?;
    let selected = tab.selected.contains(&item.name);
    let cut = app.storage.cut.contains(&tab.folder.join(&item.name));
    let wide = app.columns_that_fit(cx) > 2;
    let title = settings(cx).storage.name(item);
    let (icon, color) = if item.folder {
        (IconName::Folder, p.accent_text)
    } else {
        (IconName::File, p.dim)
    };
    let label = if item.link {
        Some(texts.link)
    } else {
        item.cloud.then_some(texts.cloud)
    };
    Some(
        handled(
            h_flex().id(("storage-item", at)),
            at,
            item.name.clone(),
            selected,
            cx,
        )
        .aria_label(title.clone())
        .w_full()
        .h(size_px(if p.compact { 34. } else { ROW_HEIGHT }))
        .pr_4()
        .gap_4()
        .items_center()
        .border_t_1()
        .border_color(p.border)
        .when(cut, |row| row.opacity(0.5))
        .when(selected, |row| row.bg(p.accent_wash(0.14)))
        .when(!selected, |row| row.hover(|row| row.bg(p.raised)))
        .child(
            tick_cell(("storage-tick", at).into(), title.clone(), selected, &p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    window.focus(&this.focus, cx);
                    let mut held = event.modifiers();
                    held.control = !held.shift;
                    select(this, at, held, cx);
                })),
        )
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_3()
                .items_center()
                .child(Icon::new(icon).size(size_px(17.)).text_color(color))
                .child(div().min_w_0().truncate().text_sm().child(title))
                .children(label.map(|label| badge(label, Tone::Neutral, &p))),
        )
        .child(
            h_flex()
                .w(size_px(if wide { SIZE_COLUMN } else { NUMBER }))
                .flex_shrink_0()
                .gap_3()
                .items_center()
                .child(
                    div()
                        .w(size_px(84.))
                        .flex_shrink_0()
                        .text_sm()
                        .child(bytes(item.bytes)),
                )
                .when(wide, |cell| {
                    cell.child(div().flex_1().child(usage_bar(
                        item.bytes as f32 / all as f32 * 100.,
                        p.accent,
                        4.,
                        &p,
                    )))
                }),
        )
        .when(wide, |row| {
            row.child(
                div()
                    .w(size_px(MODIFIED_COLUMN))
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(p.muted)
                    .child(when(item.modified)),
            )
        })
        .into_any_element(),
    )
}

/// Delete, rename and new folder, or the menu of the right button.
pub fn dialog(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
    if state.menu.is_some() {
        return menu(app, window, ui, cx);
    }
    let (icon, title, yes, kind) = match state.ask.as_ref()? {
        Ask::Delete => (
            IconName::Trash,
            texts.delete_title,
            texts.delete_yes,
            ButtonKind::Danger,
        ),
        Ask::Rename(_) => (
            IconName::Pencil,
            texts.rename,
            texts.rename,
            ButtonKind::Primary,
        ),
        Ask::NewFolder => (
            IconName::FolderPlus,
            texts.new_folder,
            texts.new_folder,
            ButtonKind::Primary,
        ),
    };
    let body = match &state.input {
        Some(input) => {
            let name = input.read(cx).value().trim().to_string();
            v_flex().gap_2().child(Input::new(input)).when(
                !name.is_empty() && !valid_name(&name),
                |body| {
                    body.child(
                        div()
                            .text_xs()
                            .text_color(p.danger_text)
                            .child(texts.bad_name),
                    )
                },
            )
        }
        None => {
            let paths = state.tab().chosen();
            let mut names: Vec<String> = paths
                .iter()
                .take(5)
                .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
                .collect();
            if paths.len() > names.len() {
                names.push(format!("… +{}", paths.len() - names.len()));
            }
            v_flex()
                .gap_3()
                .child(div().text_sm().child(names.join(", ")))
                .child(body_text(texts.delete_text, &p))
        }
    };
    Some(crate::app::ask(
        Question {
            id: "storage-ask",
            icon,
            title: title.into(),
            yes: yes.into(),
            kind,
        },
        body,
        |this| {
            this.storage.close_dialog();
        },
        confirm,
        ui,
        tr,
        cx,
    ))
}

#[cfg(test)]
mod tests {
    use super::{Act, Keystroke, act_for};

    #[test]
    fn the_shortcuts_of_file_explorer_work() {
        for (keys, act) in [
            ("ctrl-c", Some(Act::Copy)),
            ("ctrl-x", Some(Act::Cut)),
            ("ctrl-v", Some(Act::Paste)),
            ("ctrl-r", Some(Act::Refresh)),
            ("ctrl-a", Some(Act::SelectAll)),
            ("ctrl-l", Some(Act::WritePath)),
            ("ctrl-insert", Some(Act::Copy)),
            ("shift-insert", Some(Act::Paste)),
            ("ctrl-shift-c", Some(Act::CopyPath)),
            ("ctrl-shift-n", Some(Act::NewFolder)),
            ("ctrl-tab", Some(Act::Turn(true))),
            ("ctrl-shift-tab", Some(Act::Turn(false))),
            ("alt-enter", Some(Act::Properties)),
            ("alt-up", Some(Act::Up)),
            ("f2", Some(Act::Rename)),
            ("delete", Some(Act::Delete)),
            ("f11", Some(Act::Full)),
            // In File Explorer it deletes for good: not here.
            ("shift-delete", None),
            ("ctrl-alt-c", None),
            ("c", None),
        ] {
            assert_eq!(act_for(&Keystroke::parse(keys).unwrap()), act, "{keys}");
        }
    }
}
