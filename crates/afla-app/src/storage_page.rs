//! Disk space (PRD §6.5): a quick file manager with the size of everything.
//! The folder on screen shows at once; the sizes of the folders come in while
//! the whole drive is measured (`afla_system::storage`).

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use afla_core::format::{bytes, count};
use afla_core::log::LogTag;
use afla_core::settings::Settings;
use afla_core::storage::{Item, StorageSort, can_change, sort, valid_name};
use afla_system::storage::{self, Drive, Job, Scan};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::i18n::tools::tools;
use crate::pages::Page;
use crate::settings_store::{self, settings};
use crate::widgets::*;

const ROW_HEIGHT: f32 = 44.;
const SIZE_COLUMN: f32 = 230.;
const MODIFIED_COLUMN: f32 = 150.;
/// How often the sizes on screen follow the measure.
const TICK: Duration = Duration::from_millis(300);

enum Ask {
    Delete,
    Rename(OsString),
    NewFolder,
}

/// The page's state while the app runs. The measure stays when another page
/// opens, so coming back is instant.
#[derive(Default)]
pub struct StorageState {
    /// Read since the page opened.
    pub asked: bool,
    drives: Vec<Drive>,
    scan: Option<Scan>,
    folder: PathBuf,
    /// `None` while the folder is being read.
    items: Option<Result<Vec<Item>, String>>,
    selected: HashSet<OsString>,
    /// Where a selection with Shift starts.
    anchor: Option<OsString>,
    /// Copied or cut (`true`), waiting for "Paste here".
    clip: Option<(Vec<PathBuf>, bool)>,
    ask: Option<Ask>,
    /// The name being written, for a rename or a new folder.
    input: Option<Entity<InputState>>,
    busy: bool,
    ticking: bool,
    kept: Vec<(OsString, bool)>,
    scroll: UniformListScrollHandle,
}

impl StorageState {
    pub fn close_dialog(&mut self) -> bool {
        self.input = None;
        self.ask.take().is_some()
    }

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

    fn can_change(&self, paths: &[PathBuf]) -> bool {
        !paths.is_empty() && paths.iter().all(|path| can_change(path, &self.kept))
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
}

/// The page opened: the drives are read again, and the folder that was on
/// screen (at first, the root of the last drive).
fn open(cx: &mut Context<AflaApp>) {
    let task = cx
        .background_executor()
        .spawn(async { (storage::drives(), storage::kept_folders()) });
    cx.spawn(async move |this, cx| {
        let (drives, kept) = task.await;
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.storage;
            state.drives = drives;
            state.kept = kept;
            let there = |root: &Path| state.drives.iter().any(|drive| drive.root == root);
            if state.scan.as_ref().is_some_and(|scan| there(scan.root())) {
                go(this, None, Vec::new(), cx);
                return;
            }
            let wanted = settings(cx).storage.drive;
            let windows = afla_system::processes::windows_dir();
            let drive = state
                .drives
                .iter()
                .find(|drive| Some(drive.letter()) == wanted)
                .or_else(|| {
                    let mut drives = state.drives.iter();
                    drives.find(|drive| windows.starts_with(&drive.root))
                })
                .or(state.drives.first())
                .map(|drive| drive.root.clone());
            if let Some(root) = drive {
                measure(this, root, cx);
            }
        });
    })
    .detach();
}

/// Measures a drive from the beginning and shows its root, or the folder
/// already on screen when it is one of its.
fn measure(app: &mut AflaApp, root: PathBuf, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    state.scan = Some(Scan::start(&root));
    let folder = if state.folder.starts_with(&root) {
        state.folder.clone()
    } else {
        root
    };
    go(app, Some(folder), Vec::new(), cx);
}

/// Shows a folder, or reads again the one on screen (`None`). `again`: its
/// folders whose content changed and must be measured again.
fn go(app: &mut AflaApp, to: Option<PathBuf>, again: Vec<OsString>, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    if let Some(to) = to.filter(|to| *to != state.folder) {
        state.folder = to;
        state.items = None;
        state.selected.clear();
        state.anchor = None;
        state.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }
    let folder = state.folder.clone();
    let task = cx.background_executor().spawn({
        let folder = folder.clone();
        async move { storage::list(&folder).map_err(|error| error.to_string()) }
    });
    cx.spawn(async move |this, cx| {
        let items = task.await;
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.storage;
            if state.folder != folder {
                return;
            }
            // Gone while another page was open: the nearest one still there.
            if items.is_err()
                && !folder.exists()
                && let Some(parent) = folder.parent()
            {
                let parent = parent.to_path_buf();
                go(this, Some(parent), Vec::new(), cx);
                return;
            }
            if let (Some(scan), Ok(items)) = (&state.scan, &items) {
                scan.sync(&folder, items, &again);
            }
            state.items = Some(items);
            let names: HashSet<OsString> =
                state.items().iter().map(|item| item.name.clone()).collect();
            state.selected.retain(|name| names.contains(name));
            // Development builds only: AFLA_DEV_STORAGE=<name> chooses it.
            if let Some(name) = crate::app::dev_env("AFLA_DEV_STORAGE") {
                state.selected.insert(name.into());
            }
            state.arrange(settings(cx));
            tick(this, cx);
            cx.notify();
        });
    })
    .detach();
    cx.notify();
}

/// While the drive is measured and the page is on screen, its sizes grow.
fn tick(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.storage.ticking || !app.storage.measuring() {
        return;
    }
    app.storage.ticking = true;
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            let more = this.update(cx, |this, cx| {
                let more = this.page == Page::Storage && this.storage.measuring();
                this.storage.ticking = more;
                this.storage.arrange(settings(cx));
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
    let again: Vec<OsString> = paths
        .iter()
        .filter_map(|path| Some(path.file_name()?.to_os_string()))
        .collect();
    // The folder a move takes them from shrinks too.
    let from = (job == Job::Move)
        .then(|| paths[0].parent().map(Path::to_path_buf))
        .flatten();
    let task = cx.background_executor().spawn(async move {
        let result = storage::run(job, &paths, to.as_deref());
        let from = from.and_then(|from| Some((storage::list(&from).ok()?, from)));
        (result, from)
    });
    cx.spawn(async move |this, cx| {
        let (result, from) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.storage.busy = false;
            if let (Some(scan), Some((items, from))) = (&this.storage.scan, from) {
                scan.sync(&from, &items, &[]);
            }
            let changed = again.len();
            tell(
                result.map(|done| done.then_some(changed)),
                match job {
                    Job::Copy => 0,
                    Job::Move => 1,
                    Job::Recycle => 2,
                },
                cx,
            );
            let again = if job == Job::Recycle {
                Vec::new()
            } else {
                again
            };
            go(this, None, again, cx);
        });
    })
    .detach();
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
    let Some((paths, cut)) = app.storage.clip.clone() else {
        return;
    };
    let to = app.storage.folder.clone();
    // Not into itself, nor (a move) where it already is.
    let into_itself = paths.iter().any(|path| to.starts_with(path));
    if into_itself || (cut && paths.iter().any(|path| path.parent() == Some(&to))) {
        return;
    }
    if cut {
        app.storage.clip = None;
    }
    work(
        app,
        if cut { Job::Move } else { Job::Copy },
        paths,
        Some(to),
        cx,
    );
}

fn keep_for_paste(app: &mut AflaApp, cut: bool, cx: &mut Context<AflaApp>) {
    let paths = app.storage.chosen();
    if !paths.is_empty() && (!cut || app.storage.can_change(&paths)) {
        app.storage.clip = Some((paths, cut));
        cx.notify();
    }
}

fn ask_delete(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let paths = app.storage.chosen();
    if app.storage.can_change(&paths) {
        app.storage.ask = Some(Ask::Delete);
        cx.notify();
    }
}

/// Asks for a name: a new one for the only item chosen, or a new folder's.
fn ask_name(app: &mut AflaApp, new: bool, window: &mut Window, cx: &mut Context<AflaApp>) {
    let paths = app.storage.chosen();
    let (ask, name) = if new {
        (Ask::NewFolder, String::new())
    } else if let [path] = paths.as_slice()
        && app.storage.can_change(&paths)
        && let Some(name) = path.file_name()
    {
        (
            Ask::Rename(name.to_os_string()),
            name.to_string_lossy().into_owned(),
        )
    } else {
        return;
    };
    app.storage.input = Some(cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        input.set_value(name, window, cx);
        input.focus(window, cx);
        input
    }));
    app.storage.ask = Some(ask);
    cx.notify();
}

/// The dialog's button, or Enter in it.
fn confirm(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let name = app
        .storage
        .input
        .as_ref()
        .map(|input| input.read(cx).value().trim().to_string())
        .unwrap_or_default();
    let folder = app.storage.folder.clone();
    let (result, done) = match &app.storage.ask {
        Some(Ask::Delete) => {
            let paths = app.storage.chosen();
            if app.storage.can_change(&paths) {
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
        app.storage.selected = HashSet::from([OsString::from(&name)]);
    }
    tell(result.map(|()| Some(1)), done, cx);
    go(app, None, Vec::new(), cx);
}

/// Enters a folder, or opens a file with its own program.
fn enter(app: &mut AflaApp, name: &OsString, cx: &mut Context<AflaApp>) {
    let path = app.storage.folder.join(name);
    let folder = app
        .storage
        .items()
        .iter()
        .any(|item| item.name == *name && item.folder);
    if folder {
        go(app, Some(path), Vec::new(), cx);
    } else if let Err(error) = storage::open(&path) {
        tell(Err(error), 0, cx);
    }
}

fn select(app: &mut AflaApp, at: usize, held: Modifiers, cx: &mut Context<AflaApp>) {
    let state = &mut app.storage;
    let Some(name) = state.items().get(at).map(|item| item.name.clone()) else {
        return;
    };
    let anchor = state
        .anchor
        .as_ref()
        .and_then(|anchor| state.items().iter().position(|item| item.name == *anchor));
    if held.shift
        && let Some(anchor) = anchor
    {
        let names: Vec<OsString> = state.items()[anchor.min(at)..=anchor.max(at)]
            .iter()
            .map(|item| item.name.clone())
            .collect();
        state.selected = names.into_iter().collect();
    } else if held.control {
        if !state.selected.remove(&name) {
            state.selected.insert(name.clone());
        }
        state.anchor = Some(name);
    } else {
        state.selected = HashSet::from([name.clone()]);
        state.anchor = Some(name);
    }
    cx.notify();
}

/// The keys of a file manager, when no text field has the keyboard. `false`:
/// not one of them.
pub fn key(
    app: &mut AflaApp,
    keys: &Keystroke,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> bool {
    let held = keys.modifiers;
    if app.storage.ask.is_some() {
        if keys.key == "enter" {
            confirm(app, cx);
            return true;
        }
        return false;
    }
    if held.alt || held.platform {
        return false;
    }
    match (held.control, keys.key.as_str()) {
        (false, "backspace") => up(app, cx),
        (false, "delete") => ask_delete(app, cx),
        (false, "f2") => ask_name(app, false, window, cx),
        (false, "f5") => {
            if let Some(root) = app.storage.scan.as_ref().map(|scan| scan.root().to_owned()) {
                measure(app, root, cx);
            }
        }
        (false, "enter") => {
            if let [path] = app.storage.chosen().as_slice()
                && let Some(name) = path.file_name()
            {
                enter(app, &name.to_os_string(), cx);
            }
        }
        (false, "up" | "down") => {
            let state = &app.storage;
            let count = state.items().len();
            if count > 0 {
                let now = state.anchor.as_ref().and_then(|anchor| {
                    let mut items = state.items().iter();
                    items.position(|item| item.name == *anchor)
                });
                let at = match now {
                    None => 0,
                    Some(at) if keys.key == "up" => at.saturating_sub(1),
                    Some(at) => (at + 1).min(count - 1),
                };
                select(app, at, Modifiers::default(), cx);
                app.storage
                    .scroll
                    .scroll_to_item(at, ScrollStrategy::Center);
            }
        }
        (true, "a") => {
            let names = app.storage.items().iter().map(|item| item.name.clone());
            app.storage.selected = names.collect();
            cx.notify();
        }
        (true, "c") => keep_for_paste(app, false, cx),
        (true, "x") => keep_for_paste(app, true, cx),
        (true, "v") => paste(app, cx),
        _ => return false,
    }
    true
}

fn up(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if let Some(parent) = app.storage.folder.parent() {
        go(app, Some(parent.to_path_buf()), Vec::new(), cx);
    }
}

pub fn render(app: &mut AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> AnyElement {
    if !std::mem::replace(&mut app.storage.asked, true) {
        open(cx);
    }
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
    let root = state.scan.as_ref().map(|scan| scan.root().to_path_buf());
    let mut drives = h_flex().flex_wrap().gap_3();
    for drive in &state.drives {
        let used = drive.total.saturating_sub(drive.free);
        let percent = used as f32 / drive.total as f32 * 100.;
        let here = root.as_deref() == Some(&drive.root);
        let letter = drive.letter();
        let to = drive.root.clone();
        drives = drives.child(
            v_flex()
                .id(("storage-drive", letter as usize))
                .role(Role::Button)
                .aria_label(format!("{} {letter}", texts.free_of[1]))
                .w(size_px(250.))
                .p_3()
                .gap_2()
                .rounded(px(R_CONTROL))
                .bg(p.surface)
                .border_1()
                .border_color(if here { p.red } else { p.border })
                .cursor_pointer()
                .hover(|drive| drive.bg(p.raised))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    settings_store::save_view(cx, |s| s.storage.drive = Some(letter));
                    if this.storage.scan.as_ref().map(Scan::root) == Some(&to) {
                        go(this, Some(to.clone()), Vec::new(), cx);
                    } else {
                        measure(this, to.clone(), cx);
                    }
                }))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(Icon::new(IconName::HardDrive).size(size_px(16.)))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("{letter}:")),
                        )
                        .child(div().text_xs().text_color(p.muted).child(format!(
                            "{} {} {}",
                            bytes(drive.free),
                            texts.free_of[0],
                            bytes(drive.total)
                        ))),
                )
                .child(usage_bar(percent, p.red, 5., &p)),
        );
    }
    let info = Page::Storage.info(s.language, s.mode);
    let rows = state.items().len();
    let message = match &state.items {
        None => Some(texts.reading.to_string()),
        Some(Err(error)) => Some(format!("{}: {error}", texts.unreadable)),
        Some(Ok(items)) if items.is_empty() => Some(texts.empty.to_string()),
        _ => None,
    };
    let columns = titles(s, ui, cx);
    let row_ui = ui.clone();
    let list = uniform_list(
        "storage-list",
        rows,
        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            let state = &this.storage;
            // Bars are as long as the part of the folder each one takes.
            let all: u64 = state.items().iter().map(|item| item.bytes).sum();
            range
                .filter_map(|at| row(this, at, all.max(1), &row_ui, cx))
                .collect::<Vec<_>>()
        }),
    );
    v_flex()
        .size_full()
        .p_7()
        .gap_4()
        .child(page_header(info.title, s.explain.pick(texts.subtitle), &p))
        .child(drives)
        .child(
            card(&p)
                .flex_1()
                .min_h_0()
                .gap_2()
                .child(path_bar(app, ui, cx))
                .child(tool_bar(app, ui, cx))
                .child(columns)
                .children(message.map(|text| body_text(text, &p)))
                .child(fast_list("storage", list, &app.storage.scroll)),
        )
        .into_any_element()
}

/// The way back up, each part a button, and how the measure is going.
fn path_bar(app: &AflaApp, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
    let mut parts: Vec<PathBuf> = state
        .folder
        .ancestors()
        .filter(|path| !path.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .collect();
    parts.reverse();
    let mut trail = h_flex().flex_1().min_w_0().flex_wrap().items_center();
    for (at, path) in parts.into_iter().enumerate() {
        let name = path.file_name().map_or_else(
            || path.to_string_lossy().trim_end_matches('\\').to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        if at > 0 {
            trail = trail.child(
                Icon::new(IconName::ChevronRight)
                    .size(size_px(13.))
                    .text_color(p.dim),
            );
        }
        trail = trail.child(small_button(
            format!("storage-part-{at}"),
            name,
            None,
            ButtonKind::Ghost,
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                go(this, Some(path.clone()), Vec::new(), cx)
            }),
            ui,
            cx,
        ));
    }
    let status = state.scan.as_ref().map(|scan| {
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
        div().text_xs().text_color(p.dim).child(text)
    });
    let root = state.scan.as_ref().map(|scan| scan.root().to_path_buf());
    h_flex()
        .gap_3()
        .items_center()
        .child(icon_button(
            "storage-up",
            IconName::ArrowUp,
            texts.up,
            30.,
            p.surface,
            Some(Box::new(
                cx.listener(|this, _: &ClickEvent, _, cx| up(this, cx)),
            )),
            ui,
            cx,
        ))
        .child(trail)
        .children(status)
        .child(icon_button(
            "storage-refresh",
            IconName::RefreshCw,
            texts.refresh,
            30.,
            p.surface,
            Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(root) = root.clone() {
                    measure(this, root, cx);
                }
            }))),
            ui,
            cx,
        ))
}

/// What can be done with the items chosen.
fn tool_bar(app: &AflaApp, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    type Act = fn(&mut AflaApp, &mut Window, &mut Context<AflaApp>);
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
    let paths = state.chosen();
    let bar = h_flex()
        .min_h(size_px(30.))
        .flex_wrap()
        .gap_2()
        .items_center();
    if state.busy {
        return bar.child(body_text(texts.working, &p));
    }
    let changes = state.can_change(&paths);
    let one = paths.len() == 1;
    let mut acts: Vec<(&'static str, &'static str, IconName, Act)> = Vec::new();
    if one {
        acts.push((
            "storage-open",
            texts.open,
            IconName::FolderOpen,
            |app, _, cx| {
                if let Some(name) = app.storage.chosen()[0].file_name() {
                    enter(app, &name.to_os_string(), cx);
                }
            },
        ));
        acts.push((
            "storage-show",
            texts.show,
            IconName::ExternalLink,
            |app, _, cx| {
                let shown = afla_system::processes::show_in_folder(&app.storage.chosen()[0]);
                if let Err(error) = shown {
                    tell(Err(error.to_string()), 0, cx);
                }
            },
        ));
    }
    if !paths.is_empty() {
        acts.push(("storage-copy", texts.copy, IconName::Copy, |app, _, cx| {
            keep_for_paste(app, false, cx)
        }));
    }
    if changes {
        acts.push((
            "storage-cut",
            texts.cut,
            IconName::Scissors,
            |app, _, cx| keep_for_paste(app, true, cx),
        ));
        if one {
            acts.push((
                "storage-rename",
                texts.rename,
                IconName::Pencil,
                |app, window, cx| ask_name(app, false, window, cx),
            ));
        }
        acts.push((
            "storage-delete",
            texts.delete,
            IconName::Trash,
            |app, _, cx| ask_delete(app, cx),
        ));
    }
    if state.clip.is_some() {
        acts.push((
            "storage-paste",
            texts.paste,
            IconName::Clipboard,
            |app, _, cx| paste(app, cx),
        ));
    }
    acts.push((
        "storage-new",
        texts.new_folder,
        IconName::FolderPlus,
        |app, window, cx| ask_name(app, true, window, cx),
    ));
    let mut bar = bar;
    for (key, label, icon, act) in acts {
        let kind = if key == "storage-delete" {
            ButtonKind::Danger
        } else {
            ButtonKind::Secondary
        };
        bar = bar.child(small_button(
            key,
            label,
            Some(icon),
            kind,
            cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx)),
            ui,
            cx,
        ));
    }
    let size: u64 = state
        .items()
        .iter()
        .filter(|item| state.selected.contains(&item.name))
        .map(|item| item.bytes)
        .sum();
    let summary = (!paths.is_empty()).then(|| {
        div().text_sm().text_color(p.muted).child(format!(
            "{}: {} · {}",
            texts.selected,
            paths.len(),
            bytes(size)
        ))
    });
    let kept = (!paths.is_empty() && !changes)
        .then(|| div().w_full().text_xs().text_color(p.dim).child(texts.kept));
    bar.children(summary).children(kept)
}

fn titles(s: Settings, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let view = s.storage;
    let mut titles = h_flex().px_4().mr(px(SCROLL_ARROW)).gap_4().text_xs();
    for (key, by, width) in [
        ("storage-by-name", StorageSort::Name, None),
        ("storage-by-size", StorageSort::Size, Some(SIZE_COLUMN)),
        (
            "storage-by-modified",
            StorageSort::Modified,
            Some(MODIFIED_COLUMN),
        ),
    ] {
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
                this.storage.arrange(settings(cx));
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

fn when(modified: u64) -> String {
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

fn row(
    app: &AflaApp,
    at: usize,
    all: u64,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
    let item = state.items().get(at)?;
    let selected = state.selected.contains(&item.name);
    let cut = matches!(&state.clip, Some((paths, true))
        if paths.contains(&state.folder.join(&item.name)));
    let title = item.name.to_string_lossy().into_owned();
    let name = item.name.clone();
    let (icon, color) = if item.folder {
        (IconName::Folder, p.red_text)
    } else {
        (IconName::File, p.dim)
    };
    let label = if item.link {
        Some(texts.link)
    } else {
        item.cloud.then_some(texts.cloud)
    };
    Some(
        h_flex()
            .id(("storage-item", at))
            .role(Role::Button)
            .aria_label(title.clone())
            .w_full()
            .h(size_px(ROW_HEIGHT))
            .px_4()
            .gap_4()
            .items_center()
            .border_t_1()
            .border_color(p.border)
            .cursor_pointer()
            .when(cut, |row| row.opacity(0.5))
            .when(selected, |row| row.bg(p.red.opacity(0.14)))
            .when(!selected, |row| row.hover(|row| row.bg(p.raised)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                if event.click_count() == 2 {
                    enter(this, &name, cx);
                } else {
                    select(this, at, event.modifiers(), cx);
                }
            }))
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
                    .w(size_px(SIZE_COLUMN))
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
                    .child(div().flex_1().child(usage_bar(
                        item.bytes as f32 / all as f32 * 100.,
                        p.red,
                        4.,
                        &p,
                    ))),
            )
            .child(
                div()
                    .w(size_px(MODIFIED_COLUMN))
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(p.muted)
                    .child(when(item.modified)),
            )
            .into_any_element(),
    )
}

/// Delete, rename and new folder.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let texts = &tools(cx).storage;
    let state = &app.storage;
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
            v_flex()
                .gap_2()
                .child(Input::new(input))
                .when(!name.is_empty() && !valid_name(&name), |body| {
                    body.child(div().text_xs().text_color(p.red_text).child(texts.bad_name))
                })
        }
        None => {
            let paths = state.chosen();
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
    let close =
        |this: &mut AflaApp, _: &ClickEvent, window: &mut Window, cx: &mut Context<AflaApp>| {
            this.storage.close_dialog();
            window.focus(&this.focus, cx);
            cx.notify();
        };
    let panel = card(&p)
        .id("storage-dialog")
        .role(Role::Dialog)
        .w(size_px(480.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(icon, p.red, 40., &p))
                .child(section_title(title)),
        )
        .child(body)
        .child(
            h_flex()
                .gap_2()
                .justify_end()
                .child(button(
                    "storage-no",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(close),
                    ui,
                    cx,
                ))
                .child(button(
                    "storage-yes",
                    yes,
                    None,
                    kind,
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        confirm(this, cx)
                    }),
                    ui,
                    cx,
                )),
        );
    Some(crate::app::modal(
        "storage-backdrop",
        panel,
        cx.listener(close),
    ))
}
