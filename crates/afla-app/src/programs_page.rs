//! Programs: find and pick programs to install with WinGet, the Windows package
//! manager. It searches the WinGet catalog, marks the programs already installed,
//! keeps a selection in the order it was picked and installs or updates it, one
//! program at a time.
//!
//! Icons are off by default. When the user turns "Show icons" on, each icon is
//! downloaded once from Google's favicon service into the
//! `icon-cache` folder in the app's folder. Icons of programs only seen in a
//! search are deleted from there the next time the page opens in a later run,
//! unless the program is installed by then; the recommended apps' icons stay.

use crate::widgets::SafeTooltip as _;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use afla_core::install_progress::{InstallEvent, SpeedMeter};
use afla_core::settings::{Consent, InternetUse, Settings, UiMode, ViewLayout};
use afla_core::winget::{
    AppCategory, ChosenList, Components, G_HELPER, InstallKind, InstallMode, InstalledFilter,
    InstalledIndex, InstalledPackage, InstalledSort, LINUX, Origin, Package, RECOMMENDED,
    Recommended, icon_file_name, icons_to_remove, sort_installed,
};
use afla_system::advice;
use afla_system::installed::SteamRemoval;
use afla_system::launch::{Launch, Start, StartMenu};
use afla_system::maker_apps::MakerApp;
use afla_system::msi::Product;
use afla_system::profile_inspector;
use afla_system::winget::WingetError;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use afla_core::log::LogTag;
use afla_core::notifications::ProgramAction;

use crate::app::{AflaApp, dev_env};
use crate::downloads::{self, Download, DownloadState};
use crate::i18n::Tr;
use crate::pages::Page;
use crate::programs_bar::{LaterDraft, ProgramsPopup};
use crate::resident_link::TweakError;
use crate::settings_store::{self, data_dir, settings};
use crate::switch::switch;
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, ClickHandler, GlowKind, MONO, PAGE_MAX_WIDTH, R_CONTROL, R_TILE, Rest, Tone, Ui,
    badge, body_text, button, card, check_mark, choice_card, eyebrow, glow, headline, icon_button,
    layout_choice, page_header, page_header_with, search_box, section_title, segmented,
    segmented_with_icons, size_px, small_button, sort_button, status_line,
};

/// Wait after the last key before searching (Enter searches at once).
const SEARCH_DELAY: Duration = Duration::from_millis(450);
/// Shortest text worth a search.
const MIN_QUERY_CHARS: usize = 2;
/// Icons downloaded at the same time.
const ICON_WORKERS: usize = 4;
/// Recommended apps per row.
const TILE_COLUMNS: u16 = 3;
/// Results shown before "Show all".
const RESULTS_SHOWN: usize = 12;
/// How many times Windows is asked whether an uninstalled program is gone, and
/// how long after each other.
const REMOVED_ASKS: u8 = 4;
const REMOVED_AGAIN: Duration = Duration::from_secs(5);
/// Installed programs per row in the Grid and Tiles layouts, at most (fewer
/// when they would get too thin).
const INSTALLED_GRID_COLUMNS: u16 = 4;
const INSTALLED_TILE_COLUMNS: u16 = 2;

/// A program's icon, by its WinGet id.
enum IconState {
    Loading,
    Ready(PathBuf),
    /// No icon for it (no website, or the service has none): its initial shows.
    Missing,
}

/// An icon to download: the package and, for recommended apps, its website
/// (search results ask `winget show` for it).
struct IconJob {
    id: String,
    site: Option<&'static str>,
    /// Asked for a search result: dropped when a new search answers.
    for_result: bool,
}

/// What the Programs page knows; lives while the app runs.
#[derive(Default)]
pub struct Programs {
    /// Programs › Startup: the entries, read at the first showing (PRD §6.4).
    pub(crate) startup: Option<Vec<afla_core::startup::StartupEntry>>,
    /// What each entry is and weighs, by its command.
    pub(crate) startup_facts: HashMap<String, afla_core::startup::StartupFacts>,
    /// Whether Task Manager leaves our own startup entry on (read with `startup`).
    pub(crate) own_approved: bool,
    /// The startup entries were asked for, with or without icons.
    pub(crate) startup_asked: bool,
    /// When the last sign-in was measured, and what each entry did, by command.
    pub(crate) startup_boot: Option<(u64, HashMap<String, afla_core::startup::BootWork>)>,
    /// The startup programs' own icons, by command, while "Show icons" is on.
    pub(crate) startup_icons: HashMap<String, Arc<Image>>,
    /// Ids (lowercase) of the installed programs, once WinGet answered.
    installed: Option<InstalledIndex>,
    /// G-Helper is on this PC, also when it was not WinGet to put it there.
    g_helper: bool,
    /// The installed programs WinGet knows, with their updates.
    installed_list: Vec<InstalledPackage>,
    /// Their icons, from the files on this PC (by lowercase id).
    local_icons: HashMap<String, Arc<Image>>,
    /// Installed programs chosen (to update or uninstall), in the order they will go.
    pub(crate) chosen_installed: ChosenList,
    /// The space each installed program takes, when Windows knows (by lowercase id).
    sizes: HashMap<String, u64>,
    /// How each installed program starts and where it is (by lowercase id).
    launches: HashMap<String, Launch>,
    /// The menu of a right click: where, and the program's id and name.
    menu: Option<(Point<Pixels>, String, String)>,
    /// The filter list under its button is open.
    pub(crate) filter_open: bool,
    /// Wheel movement over the filter button, turned into steps.
    filter_wheel: crate::zoom_bar::WheelZoom,
    /// What is open over the page: "Later…", "Order and mode" or the
    /// uninstall question.
    pub(crate) popup: Option<ProgramsPopup>,
    /// The programs of the uninstall question that are open now.
    pub(crate) still_open: crate::uninstall_open::StillOpen,
    /// Uninstalled in this run (ids), and how many more times Windows is asked
    /// whether they are gone: some uninstallers finish after they say so.
    removed: HashMap<String, u8>,
    /// The choices in "Later…".
    pub(crate) later: LaterDraft,
    /// What this run of the queue did, for its notifications: kind, name, ok.
    finished: Vec<(InstallKind, String, bool)>,
    /// Development builds only: AFLA_DEV_SCROLL=<px> was applied.
    dev_scrolled: bool,
    pub(crate) installed_asked: bool,
    /// WinGet is missing or failed when asked what is installed.
    installed_error: Option<WingetError>,
    /// The last search's answer (None: nothing searched yet).
    results: Option<Result<Vec<Package>, WingetError>>,
    /// The text of `results`, or of the search running.
    searched: String,
    searching: bool,
    /// Every result is on show, not only the first `RESULTS_SHOWN`.
    show_all: bool,
    /// Counts searches, so the answer to an older one is dropped.
    seq: u64,
    /// Chosen programs, in the order they will install: the order they were
    /// picked in (Pro mode can change it).
    selected: ChosenList,
    icons: HashMap<String, IconState>,
    icon_queue: Arc<Mutex<VecDeque<IconJob>>>,
    icon_workers: usize,
    /// Pro mode, "Per program": the chosen programs to install or update with
    /// their installer's windows (the others are silent).
    with_installer: HashSet<String>,
    /// The license terms are being asked, before installing or updating.
    terms_for: Option<InstallKind>,
    /// One program asked for with its own button on another page (id and
    /// name): it waits here for the permission and the license terms.
    direct: Option<(&'static str, &'static str, Option<PathBuf>)>,
    /// The Internet permission box is open (PRD §6.8).
    consent_for: Option<InternetUse>,
    /// The box opened by itself once in this run for each permission.
    consent_shown: HashSet<&'static str>,
    /// The queue of installs and updates is being worked through.
    pub(crate) installing: bool,
    /// AFLA TWEAKS was chosen too: it goes after the others and their traces.
    pub(crate) own_last: bool,
    /// What uninstalled programs left, shown when the queue is over.
    pub(crate) leftovers: crate::leftovers::Review,
}

impl Programs {
    pub fn new() -> Self {
        let mut programs = Self::default();
        // Development builds only: AFLA_DEV_PROGRAM_SELECT=<id,id> picks those programs
        // (in the catalog and among the installed ones).
        for id in dev_env("AFLA_DEV_PROGRAM_SELECT")
            .unwrap_or_default()
            .split(',')
            .filter(|id| !id.is_empty())
        {
            let name = afla_core::winget::recommended(id).map_or(id, |app| app.name);
            programs.selected.add(id, name);
            programs.chosen_installed.add(id, name);
        }
        programs
    }

    /// Forgets the programs chosen in both tabs: the page was left for another
    /// (the user's choice, 28/11/2026: kept until then, or until cleared).
    pub fn clear_choices(&mut self) {
        self.selected.clear();
        self.chosen_installed.clear();
        self.filter_open = false;
        self.popup = None;
        self.menu = None;
        self.with_installer.clear();
    }

    /// Closes the filter list and what is open over the page; says whether
    /// something was.
    pub fn close_popups(&mut self) -> bool {
        let open = self.filter_open || self.popup.is_some() || self.menu.is_some();
        self.filter_open = false;
        self.popup = None;
        self.menu = None;
        open
    }

    /// The space an installed program takes, when Windows knows.
    pub fn size_of(&self, id: &str) -> Option<u64> {
        self.sizes.get(&id.to_lowercase()).copied()
    }

    /// The name of an installed program.
    pub fn installed_name(&self, id: &str) -> Option<String> {
        self.installed_list
            .iter()
            .find(|package| package.id.eq_ignore_ascii_case(id))
            .map(|package| package.name.clone())
    }

    /// Whether the installed program `id` is something other programs need.
    pub fn is_system(&self, id: &str) -> bool {
        self.installed_list
            .iter()
            .any(|package| package.id.eq_ignore_ascii_case(id) && package.system)
    }

    /// Id and name of every installed program WinGet updates, by name (the
    /// others never update by themselves anyway).
    pub fn installed_names(&self) -> Vec<(String, String)> {
        let mut names: Vec<(String, String)> = self
            .installed_list
            .iter()
            .filter(|package| package.origin == afla_core::winget::Origin::Winget)
            .map(|package| (package.id.clone(), package.name.clone()))
            .collect();
        names.sort_by_key(|(_, name)| name.to_lowercase());
        names
    }

    /// Closes the license terms and permission boxes, if open; says whether
    /// one was. The program that waited for them is not installed.
    pub fn close_terms(&mut self) -> bool {
        self.direct = None;
        self.terms_for.take().is_some() | self.consent_for.take().is_some()
    }

    /// The installed program that is `id` of the catalog: Windows can list it
    /// with an id of its own.
    fn installed_as(&self, id: &str, name: &str) -> Option<&InstalledPackage> {
        let list = &self.installed_list;
        (list.iter().find(|one| one.id.eq_ignore_ascii_case(id)))
            .or_else(|| list.iter().find(|one| same_name(name, &one.name)))
    }

    fn is_installed(&self, id: &str, name: &str) -> bool {
        self.installed
            .as_ref()
            .is_some_and(|index| index.contains(id, name))
    }
}

/// The same name once versions and brackets are left out.
fn same_name(a: &str, b: &str) -> bool {
    let key = |name| afla_core::leftovers::keys(name, None).full;
    afla_core::winget::same_program(a, b) || !key(a).is_empty() && key(a) == key(b)
}

/// A right click on an installed program opens its menu.
fn with_menu(row: Stateful<Div>, id: &str, name: &str, cx: &mut Context<AflaApp>) -> Stateful<Div> {
    let (id, name) = (id.to_string(), name.to_string());
    row.on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
            this.programs.menu = Some((event.position, id.clone(), name.clone()));
            cx.stop_propagation();
            cx.notify();
        }),
    )
}

/// The menu of a right click on an installed program.
pub(crate) fn program_menu(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let (position, id, name) = app.programs.menu.clone()?;
    let launch = (app.programs.launches.get(&id.to_lowercase())).cloned();
    let Launch { start, place } = launch.unwrap_or_default();
    // Not while its files change, nor what only other programs use.
    let still = !downloads::is_active(cx, &id) && !app.programs.is_system(&id);
    let mut rows = Vec::new();
    if let Some(start) = start.filter(|_| still) {
        rows.push(crate::widgets::menu_row(
            "program-menu-start",
            IconName::Play,
            tr.programs_start,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.programs.menu = None;
                if let Start::Address(address) = &start {
                    cx.open_url(address);
                } else {
                    let start = start.clone();
                    in_background(move || afla_system::launch::start(&start), cx);
                }
                cx.notify();
            }),
            ui,
            cx,
        ));
    }
    if let Some(place) = place {
        rows.push(crate::widgets::menu_row(
            "program-menu-place",
            IconName::FolderOpen,
            tr.process_open_location,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.programs.menu = None;
                let place = place.clone();
                in_background(move || afla_system::launch::show(&place), cx);
                cx.notify();
            }),
            ui,
            cx,
        ));
    }
    if rows.is_empty() {
        let words = div().px_3().py_2().text_sm().text_color(ui.p.muted);
        rows.push(words.child(tr.programs_no_place).into_any_element());
    }
    Some(crate::widgets::context_menu(
        position,
        250.,
        Some(name.into()),
        rows,
        |this: &mut AflaApp| this.programs.menu = None,
        window,
        &ui.p,
        cx,
    ))
}

/// Does it off the window's thread and tells only what went wrong.
fn in_background(
    work: impl FnOnce() -> Result<(), String> + Send + 'static,
    cx: &mut Context<AflaApp>,
) {
    let done = cx.background_executor().spawn(async move { work() });
    cx.spawn(async move |_, cx| {
        if let Err(error) = done.await {
            cx.update(|cx| settings_store::set_failure_in(cx, LogTag::Install, error));
        }
    })
    .detach();
}

fn cache_dir() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("icon-cache"))
}

// ---------------------------------------------------------------- Work

/// The first time the page shows: asks WinGet which programs are installed,
/// then tidies the icon cache; with icons on, gets the recommended apps' icons.
fn opened(app: &mut AflaApp, s: Settings, cx: &mut Context<AflaApp>) {
    app.programs.installed_asked = true;
    ask_installed(cx);
    if s.programs.icons {
        want_recommended_icons(app, cx);
    }
    // Development builds only: AFLA_DEV_PROGRAM_SEARCH=<text> searches at once.
    if let Some(query) = dev_env("AFLA_DEV_PROGRAM_SEARCH") {
        search(app, query, true, cx);
    }
}

/// Until 0.4.0 the icon downloaded for Chrome was Google's: one kept from
/// before 26/12/2026 is downloaded again.
fn drop_old_chrome_icon() {
    const CHANGED: Duration = Duration::from_secs(1_798_243_200);
    let Some(file) = cache_dir().map(|dir| dir.join(icon_file_name("Google.Chrome"))) else {
        return;
    };
    let saved = std::fs::metadata(&file).and_then(|data| data.modified());
    if saved.is_ok_and(|saved| saved < std::time::UNIX_EPOCH + CHANGED) {
        let _ = std::fs::remove_file(&file);
    }
}

/// Asks WinGet which programs are installed (at the page's first showing, and
/// again after installs and updates), off the window's thread.
pub(crate) fn ask_installed(cx: &mut Context<AflaApp>) {
    let task = cx
        .background_executor()
        .spawn(async { (afla_system::winget::installed(), advice::g_helper()) });
    cx.spawn(async move |this, cx| {
        let (result, g_helper) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.programs.g_helper = g_helper == Some(true);
            match result {
                Ok(mut list) => {
                    if still_leaving(&mut list, &mut this.programs.removed) {
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(REMOVED_AGAIN).await;
                            let _ = this.update(cx, |_, cx| ask_installed(cx));
                        })
                        .detach();
                    }
                    let index = InstalledIndex::new(&list);
                    prune_icon_cache(index.ids(), &this.programs.icons);
                    this.programs.installed = Some(index);
                    load_local_icons(&list, cx);
                    // One that went after it was skipped is not chosen any more.
                    let gone = |id: &str| !list.iter().any(|package| package.id == id);
                    this.programs.chosen_installed.retain(|id| !gone(id));
                    this.programs.installed_list = list;
                }
                Err(error) => this.programs.installed_error = Some(error),
            }
            cx.notify();
        });
    })
    .detach();
}

/// Leaves out of the list what was just uninstalled and Windows still names;
/// says whether to ask again. Still there after the last time: it stays, since
/// it really is installed.
fn still_leaving(list: &mut Vec<InstalledPackage>, removed: &mut HashMap<String, u8>) -> bool {
    removed.retain(|id, asks| {
        *asks = asks.saturating_sub(1);
        *asks > 0 && list.iter().any(|package| package.id == *id)
    });
    list.retain(|package| !removed.contains_key(&package.id));
    !removed.is_empty()
}

/// Takes an uninstalled program off the list at once, before Windows is asked.
fn forget_installed(app: &mut AflaApp, id: &str, cx: &mut Context<AflaApp>) {
    let programs = &mut app.programs;
    programs.installed_list.retain(|package| package.id != id);
    programs.installed = Some(InstalledIndex::new(&programs.installed_list));
    programs.removed.insert(id.to_string(), REMOVED_ASKS);
    cx.notify();
}

// ---------------------------------------------------------------- Installing

/// "Install (N)" or "Update (N)": the license terms are asked first, once
/// (the user's choice, 28/11/2026); then the programs go to the queue.
pub(crate) fn request_install(app: &mut AflaApp, kind: InstallKind, cx: &mut Context<AflaApp>) {
    if settings(cx).programs.terms_accepted {
        start_install(app, kind, cx);
    } else {
        app.programs.terms_for = Some(kind);
        cx.notify();
    }
}

/// Installs one program from its own button on another page, whatever is
/// chosen here, in `folder` if the user picked one: the Internet permission
/// and the license terms come first, if they were never given.
pub(crate) fn install_one(
    app: &mut AflaApp,
    id: &'static str,
    name: &'static str,
    folder: Option<PathBuf>,
    cx: &mut Context<AflaApp>,
) {
    let s = settings(cx);
    app.programs.direct = Some((id, name, folder.clone()));
    if !s.internet.programs.allowed() {
        app.programs.consent_for = Some(InternetUse::Programs);
    } else if !s.programs.terms_accepted {
        app.programs.terms_for = Some(InstallKind::Install);
    } else {
        app.programs.direct = None;
        app.show_downloads(cx);
        let program = Download {
            notify: true,
            folder,
            ..Download::queued(id.into(), name.into(), InstallKind::Install, true)
        };
        queue_downloads(app, vec![program], cx);
    }
    cx.notify();
}

/// Whether `id` installs without its installer's windows: always in Base; in
/// Pro as the user chose, for all or program by program.
fn installs_silently(app: &AflaApp, id: &str, s: Settings) -> bool {
    match (s.mode, s.programs.install_mode) {
        (UiMode::Base, _) | (UiMode::Pro, InstallMode::Silent) => true,
        (UiMode::Pro, InstallMode::Interactive) => false,
        (UiMode::Pro, InstallMode::PerProgram) => !app.programs.with_installer.contains(id),
    }
}

/// The chosen programs with how each goes (silent or with its installer),
/// taken out of the choice: to install (Catalog), to update (those of the
/// chosen installed programs with a newer version) or to uninstall.
pub(crate) fn take_chosen(
    app: &mut AflaApp,
    kind: InstallKind,
    s: Settings,
) -> Vec<(String, String, bool)> {
    let chosen = match kind {
        InstallKind::Install => app.programs.selected.take(),
        InstallKind::Update => {
            let updatable = updatable_ids(&app.programs);
            app.programs
                .chosen_installed
                .take()
                .into_iter()
                .filter(|(id, _)| updatable.contains(&id.to_lowercase()))
                .collect()
        }
        InstallKind::Uninstall => app.programs.chosen_installed.take(),
    };
    let programs = chosen
        .into_iter()
        .map(|(id, name)| {
            let silent = installs_silently(app, &id, s);
            (id, name, silent)
        })
        .collect();
    app.programs.with_installer.clear();
    app.programs.popup = None;
    programs
}

/// Lowercase ids of the installed programs with a newer version.
pub(crate) fn updatable_ids(programs: &Programs) -> HashSet<String> {
    programs
        .installed_list
        .iter()
        // Only WinGet updates (with its own catalog); the Store updates its apps.
        .filter(|package| package.available.is_some() && package.origin == Origin::Winget)
        .map(|package| package.id.to_lowercase())
        .collect()
}

/// Moves the chosen programs to the queue (the choice empties: the downloads
/// panel follows them) and starts it.
pub(crate) fn start_install(app: &mut AflaApp, kind: InstallKind, cx: &mut Context<AflaApp>) {
    let (mut programs, mut own) = (take_chosen(app, kind, settings(cx)), Vec::new());
    if kind == InstallKind::Uninstall {
        (own, programs) =
            (programs.into_iter()).partition(|(_, name, _)| crate::uninstall_open::is_own(name));
        // Not forgotten if another queue starts before its turn.
        app.programs.own_last |= !own.is_empty();
        if programs.is_empty() {
            return crate::uninstall_open::own_last(app, cx);
        }
    }
    let traced = kind == InstallKind::Uninstall && !settings(cx).programs.skip_leftovers;
    // Uninstalling: the traces window opens now and follows each program
    // (unless the user unticked the search).
    if traced {
        let names: Vec<(String, String)> = programs
            .iter()
            .map(|(id, name, _)| (id.clone(), name.clone()))
            .collect();
        let review = &mut app.programs.leftovers;
        *review = crate::leftovers::Review::start(&names);
        for (id, name, _) in own {
            review.add_last(id, name);
        }
    }
    // The traces window shows each uninstall already; the downloads panel
    // would open under it.
    if !traced {
        app.show_downloads(cx);
    }
    // A notification at the end (in the bell; also Windows' when the app
    // isn't in front).
    queue(app, kind, programs, true, cx);
}

/// Puts programs in the queue of the downloads panel and starts it. With
/// `notify` (the schedule), a notification tells how it went at the end.
pub(crate) fn queue(
    app: &mut AflaApp,
    kind: InstallKind,
    programs: Vec<(String, String, bool)>,
    notify: bool,
    cx: &mut Context<AflaApp>,
) {
    let queued = programs
        .into_iter()
        .map(|(id, name, silent)| Download {
            notify,
            ..Download::queued(id, name, kind, silent)
        })
        .collect();
    queue_downloads(app, queued, cx);
}

pub(crate) fn queue_downloads(app: &mut AflaApp, queued: Vec<Download>, cx: &mut Context<AflaApp>) {
    downloads::enqueue(cx, queued);
    run_queue(app, cx);
}

/// What WinGet has shown so far for the program it works on.
#[derive(Clone, Copy, Debug, Default)]
struct Live {
    percent: Option<u8>,
    sizes: Option<(u64, u64)>,
    speed: SpeedMeter,
    /// The download is over and WinGet works on: the installer runs.
    installing: bool,
}

impl Live {
    fn read(&mut self, event: InstallEvent, seconds: f64) {
        match event {
            // Before the download: finding the package and starting the
            // download (a few seconds). After it: the installer.
            InstallEvent::Busy => self.installing |= self.percent.is_some(),
            InstallEvent::Percent(percent) => self.percent = Some(percent),
            InstallEvent::Bytes { done, total } => {
                self.sizes = Some((done, total));
                self.speed.sample(seconds, done);
            }
        }
    }

    fn show(self, download: &mut Download) {
        // Uninstalling downloads nothing: it is under way from the start.
        if download.kind == InstallKind::Uninstall {
            download.state = DownloadState::Installing;
            return;
        }
        download.progress = self.percent.map_or(0., |percent| f32::from(percent) / 100.);
        download.sizes = self.sizes;
        download.speed = self.speed.bytes_per_second();
        download.state = match self.percent {
            _ if self.installing => DownloadState::Installing,
            Some(100) => DownloadState::Installing,
            Some(_) => DownloadState::Downloading,
            None => DownloadState::Preparing,
        };
    }
}

/// Installs and updates the programs in the queue, one at a time (WinGet runs
/// one install at once), each off the window's thread. Every result goes to
/// the log; at the end WinGet is asked again what is installed.
pub(crate) fn run_queue(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.programs.installing {
        return;
    }
    app.programs.installing = true;
    cx.spawn(async move |this, cx| {
        while let Some((job, stop)) = cx.update(downloads::start_next) {
            let progress = Arc::new(Mutex::new(Live::default()));
            let shared = progress.clone();
            let (id, kind, silent) = (job.id.clone(), job.kind, job.silent);
            // With the traces window following this program: Windows' entry,
            // read before it goes, tells what to look for afterwards.
            let traced = kind == InstallKind::Uninstall
                && this
                    .update(cx, |this, cx| {
                        let traced = this.programs.leftovers.has(&job.id);
                        if traced {
                            this.programs
                                .leftovers
                                .set(&job.id, crate::leftovers::Progress::Uninstalling);
                            cx.notify();
                        }
                        traced
                    })
                    .unwrap_or(false);
            let search = if traced {
                let (id, name) = (job.id.clone(), job.name.clone());
                Some(
                    cx.background_executor()
                        .spawn(async move { crate::leftovers::search_for(&id, &name) })
                        .await,
                )
            } else {
                None
            };
            // Its own shortcuts go with it, whether or not its traces are looked for.
            let shortcuts = if kind == InstallKind::Uninstall {
                let (id, name) = (job.id.clone(), job.name.clone());
                cx.background_executor()
                    .spawn(async move { crate::leftovers::shortcuts_of(&id, &name) })
                    .await
            } else {
                Vec::new()
            };
            // Uninstalling: whether Windows lists the program now, to check
            // afterwards if it really went (some uninstallers end with a code
            // other than 0 when all went well: Chromium's 19).
            let listed = if kind == InstallKind::Uninstall {
                let (id, name) = (job.id.clone(), job.name.clone());
                cx.background_executor()
                    .spawn(async move { crate::leftovers::still_installed(&id, &name) })
                    .await
            } else {
                false
            };
            // An uninstaller can go on for a while after Windows stops listing
            // the program: from then on the traces window says it is looking.
            let gone = (search.is_some() && listed).then(|| {
                let (this, id, name) = (this.clone(), job.id.clone(), job.name.clone());
                cx.spawn(async move |cx| {
                    loop {
                        cx.background_executor().timer(Duration::from_secs(1)).await;
                        let (own_id, own_name) = (id.clone(), name.clone());
                        let listed =
                            cx.background_executor()
                                .spawn(async move {
                                    crate::leftovers::still_installed(&own_id, &own_name)
                                })
                                .await;
                        if !listed {
                            break;
                        }
                    }
                    let _ = this.update(cx, |this, cx| {
                        this.programs
                            .leftovers
                            .set(&id, crate::leftovers::Progress::Searching);
                        cx.notify();
                    });
                })
            });
            // With its windows, Windows Installer asks for the administrator.
            let product = if kind == InstallKind::Uninstall && silent {
                let (id, name) = (job.id.clone(), job.name.clone());
                cx.background_executor()
                    .spawn(async move { crate::leftovers::product_of(&id, &name) })
                    .await
            } else {
                None
            };
            let steam = if kind == InstallKind::Uninstall {
                let (id, name) = (job.id.clone(), job.name.clone());
                cx.background_executor()
                    .spawn(async move { crate::leftovers::steam_of(&id, &name) })
                    .await
            } else {
                None
            };
            let stopped = stop.clone();
            let folder = job.folder.clone();
            let install = async move {
                let started = Instant::now();
                // Without it, an update would move it to WinGet's own folder.
                let folder = if kind == InstallKind::Update && id == profile_inspector::ID {
                    profile_inspector::find().and_then(|exe| Some(exe.parent()?.to_path_buf()))
                } else {
                    folder
                };
                let folder = folder.as_deref();
                afla_system::winget::install(kind, &id, silent, folder, stop, |event| {
                    if let Ok(mut live) = shared.lock() {
                        live.read(event, started.elapsed().as_secs_f64());
                    }
                })
            };
            // The panel follows what WinGet shows, five times a second.
            let watch_id = job.id.clone();
            let watch = progress.clone();
            let watcher = cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(200))
                        .await;
                    let live = watch.lock().map(|live| *live).unwrap_or_default();
                    cx.update(|cx| {
                        downloads::update(cx, &watch_id, |download| live.show(download))
                    });
                }
            });
            // What Windows Installer says of a program is so: no second look.
            let listed = listed && product.is_none();
            let mut result = match (steam, product) {
                (Some(steam), _) => remove_from_steam(&this, steam, &job, &stopped, cx).await,
                (None, Some(product)) => {
                    let executor = cx.background_executor().clone();
                    let skipped = std::pin::pin!(skipped(&stopped, &executor));
                    let removing = std::pin::pin!(remove_product(product, cx));
                    match futures::future::select(removing, skipped).await {
                        futures::future::Either::Left((result, _)) => result,
                        futures::future::Either::Right(_) => {
                            Err(WingetError::Failed(String::new()))
                        }
                    }
                }
                (None, None) => cx.background_executor().spawn(install).await,
            };
            drop(watcher);
            // The user went on without this one: it stays chosen.
            if kind == InstallKind::Uninstall
                && stopped.load(std::sync::atomic::Ordering::Relaxed)
                && result.is_err()
            {
                cx.update(|cx| {
                    downloads::cancelled(cx, &job.id);
                    let text = crate::i18n::uninstall::SKIPPED_LOG[crate::i18n::at(cx)];
                    crate::logs::info(cx, LogTag::Install, text.replace("{name}", &job.name));
                });
                let _ = this.update(cx, |this, cx| {
                    let programs = &mut this.programs;
                    programs
                        .leftovers
                        .set(&job.id, crate::leftovers::Progress::Skipped);
                    programs.chosen_installed.add(&job.id, &job.name);
                    cx.notify();
                });
                continue;
            }
            // The user stopped the download: not an error, nothing installed.
            if stopped.load(std::sync::atomic::Ordering::Relaxed) && result.is_err() {
                cx.update(|cx| {
                    downloads::cancelled(cx, &job.id);
                    let text = crate::i18n::downloads::CANCELLED[crate::i18n::at(cx)];
                    crate::logs::info(cx, LogTag::Install, text.replace("{name}", &job.name));
                });
                continue;
            }
            if listed && result.is_err() {
                let (id, name) = (job.id.clone(), job.name.clone());
                let gone = cx
                    .background_executor()
                    .spawn(async move {
                        // Some take a moment to remove their entry.
                        for _ in 0..3 {
                            if !crate::leftovers::still_installed(&id, &name) {
                                return true;
                            }
                            std::thread::sleep(Duration::from_secs(2));
                        }
                        false
                    })
                    .await;
                if gone {
                    let code = result
                        .err()
                        .map(|error| error.to_string())
                        .unwrap_or_default();
                    let _ = this.update(cx, |_, cx| {
                        let tr = crate::i18n::tr(cx);
                        crate::logs::info(
                            cx,
                            LogTag::Install,
                            tr.log_uninstall_checked
                                .replace("{name}", &job.name)
                                .replace("{code}", &code),
                        );
                    });
                    result = Ok(());
                }
            }
            let ok = cx.update(|cx| finish(&job, result, cx));
            let maker = MakerApp::ALL.iter().any(|app| app.id() == Some(&job.id));
            if maker || job.id == profile_inspector::ID {
                let _ = this.update(cx, |_, cx| crate::drivers_page::find_programs(cx));
            }
            let _ = this.update(cx, |this, cx| match kind {
                InstallKind::Uninstall if ok => forget_installed(this, &job.id, cx),
                // Cancelled in its own window, or failed: still chosen.
                InstallKind::Uninstall => this.programs.chosen_installed.add(&job.id, &job.name),
                // Installed again: it belongs in the list.
                _ => drop(this.programs.removed.remove(&job.id)),
            });
            drop(gone);
            let kept = if ok && !shortcuts.is_empty() {
                clear_shortcuts(&this, shortcuts, &job, cx).await
            } else {
                Vec::new()
            };
            if let Some(search) = search {
                let id = job.id.clone();
                if ok {
                    let _ = this.update(cx, |this, cx| {
                        this.programs
                            .leftovers
                            .set(&id, crate::leftovers::Progress::Searching);
                        cx.notify();
                    });
                    let mut found = cx
                        .background_executor()
                        .spawn(async move { crate::leftovers::find_after_uninstall(&search) })
                        .await;
                    found.extend(kept);
                    let _ = this.update(cx, |this, cx| {
                        this.programs.leftovers.found(&id, found);
                        cx.notify();
                    });
                } else {
                    let _ = this.update(cx, |this, cx| {
                        this.programs
                            .leftovers
                            .set(&id, crate::leftovers::Progress::Failed);
                        cx.notify();
                    });
                }
            }
            if job.notify {
                let _ = this.update(cx, |this, _| {
                    this.programs.finished.push((kind, job.name.clone(), ok));
                });
            }
        }
        let _ = this.update(cx, |this, cx| {
            this.programs.installing = false;
            // One notification for each kind of work done in the run.
            let finished = std::mem::take(&mut this.programs.finished);
            for (kind, action) in [
                (InstallKind::Install, ProgramAction::Install),
                (InstallKind::Update, ProgramAction::Update),
                (InstallKind::Uninstall, ProgramAction::Uninstall),
            ] {
                let names = |want: bool| -> Vec<String> {
                    finished
                        .iter()
                        .filter(|(done, _, ok)| *done == kind && *ok == want)
                        .map(|(_, name, _)| name.clone())
                        .collect()
                };
                let (done, failed) = (names(true), names(false));
                if !done.is_empty() || !failed.is_empty() {
                    crate::notifications::report_programs_finished(cx, action, done, failed);
                }
            }
            // What the uninstallers removed meanwhile leaves the traces window.
            for group in this.programs.leftovers.groups.iter_mut() {
                group.items.retain(|item| {
                    item.path()
                        .is_none_or(|path| std::fs::symlink_metadata(path).is_ok())
                });
            }
            ask_installed(cx);
            if this.programs.own_last && this.programs.leftovers.nothing_to_show() {
                this.programs.leftovers.close();
            }
            crate::uninstall_open::own_last(this, cx);
            cx.notify();
        });
    })
    .detach();
}

/// Removes the shortcuts of a program just uninstalled. If Windows still lists
/// it after a while, its own uninstaller may be asking the user: looks for ten
/// minutes more, without holding the others. Gives those that still open
/// something, for the user to judge.
async fn clear_shortcuts(
    this: &WeakEntity<AflaApp>,
    shortcuts: Vec<afla_system::home::OwnShortcut>,
    job: &Download,
    cx: &mut AsyncApp,
) -> Vec<afla_system::leftovers::Leftover> {
    let look = |shortcuts: Vec<_>, within: u64, cx: &AsyncApp| {
        let (id, name) = (job.id.clone(), job.name.clone());
        cx.background_executor().spawn(async move {
            let within = Duration::from_secs(within);
            crate::leftovers::clear_shortcuts(&shortcuts, &id, &name, within)
        })
    };
    if let Some(mut cleared) = look(shortcuts.clone(), 10, cx).await {
        let kept = std::mem::take(&mut cleared.kept);
        shortcuts_cleared(this, cleared, &job.id, &job.name, cx).await;
        return kept;
    }
    let later = look(shortcuts, 600, cx);
    let (this, id, name) = (this.clone(), job.id.clone(), job.name.clone());
    cx.spawn(async move |cx| {
        if let Some(cleared) = later.await {
            shortcuts_cleared(&this, cleared, &id, &name, cx).await;
        }
    })
    .detach();
    Vec::new()
}

/// The shortcuts of every account need the administrator: the resident, or
/// Windows asks once. What went and what didn't goes to the log.
async fn shortcuts_cleared(
    this: &WeakEntity<AflaApp>,
    cleared: afla_system::home::Cleared,
    id: &str,
    name: &str,
    cx: &mut AsyncApp,
) {
    let (mut removed, denied) = (cleared.removed, cleared.denied);
    let mut left = Vec::new();
    if !denied.is_empty() {
        let links: Vec<_> = denied.iter().filter_map(|item| item.path()).collect();
        let job = cx.update(|cx| {
            crate::resident_link::ready(cx)
                .then(|| crate::resident_link::remove_shortcuts(cx, &links))
        });
        if let Some(job) = job {
            let _ = job.answer.await;
        }
        let still = move || -> Vec<_> {
            let still = denied.into_iter();
            still.filter(afla_system::leftovers::exists).collect()
        };
        let count = links.len();
        left = cx
            .background_executor()
            .spawn(async move {
                let still = still();
                match still.is_empty() {
                    true => still,
                    false => {
                        afla_system::leftovers::remove_as_admin(&still, false).unwrap_or(still)
                    }
                }
            })
            .await;
        removed += count - left.len();
    }
    let _ = this.update(cx, |this, cx| {
        let at = crate::i18n::at(cx);
        let log = |words: &str| words.replace("{name}", name);
        if removed > 0 {
            let words = log(crate::i18n::uninstall::SHORTCUTS_LOG[at])
                .replace("{count}", &removed.to_string());
            crate::logs::info(cx, LogTag::Install, words);
            this.programs.leftovers.shortcuts_gone(id, removed);
        }
        if !left.is_empty() {
            let links: Vec<&str> = left.iter().map(|item| item.target.as_str()).collect();
            let words = log(crate::i18n::uninstall::SHORTCUTS_KEPT_LOG[at])
                .replace("{links}", &links.join(", "));
            crate::logs::error(cx, LogTag::Install, words);
        }
        cx.notify();
    });
}

/// Ends when the user goes on without the program under way.
async fn skipped(stop: &std::sync::atomic::AtomicBool, executor: &BackgroundExecutor) {
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        executor.timer(Duration::from_millis(300)).await;
    }
}

/// How long Steam has to remove a game: it asks the user first.
const STEAM_WITHIN: Duration = Duration::from_secs(5 * 60);

/// Asks Steam to remove one of its games and waits until it is gone, whether
/// Steam closes or not: it says nothing when the user cancels.
async fn remove_from_steam(
    this: &WeakEntity<AflaApp>,
    game: SteamRemoval,
    job: &Download,
    stop: &std::sync::atomic::AtomicBool,
    cx: &mut AsyncApp,
) -> Result<(), WingetError> {
    let _ = this.update(cx, |this, cx| {
        let progress = crate::leftovers::Progress::InSteam;
        this.programs.leftovers.set(&job.id, progress);
        cx.open_url(&game.address);
        cx.notify();
    });
    let game = Arc::new(game);
    let started = Instant::now();
    while started.elapsed() < STEAM_WITHIN && !stop.load(std::sync::atomic::Ordering::Relaxed) {
        cx.background_executor().timer(Duration::from_secs(1)).await;
        let (id, name, game) = (job.id.clone(), job.name.clone(), game.clone());
        let gone = cx
            .background_executor()
            .spawn(async move { game.done() || !crate::leftovers::still_installed(&id, &name) })
            .await;
        if gone {
            return Ok(());
        }
    }
    let said = cx.update(|cx| crate::i18n::uninstall::STEAM_LATE[crate::i18n::at(cx)]);
    Err(WingetError::Failed(said.into()))
}

/// Removes a program Windows Installer put in for all the users: the resident
/// does it when it is there, otherwise Windows asks for the administrator.
async fn remove_product(product: Product, cx: &mut AsyncApp) -> Result<(), WingetError> {
    let job = cx.update(|cx| {
        crate::resident_link::ready(cx).then(|| crate::resident_link::uninstall(cx, &product))
    });
    if let Some(job) = job {
        match (job.answer.await).unwrap_or(Err(TweakError::NoResident)) {
            Ok(_) => return Ok(()),
            Err(TweakError::Failed(error)) => return Err(WingetError::Failed(error)),
            // Without the administrator, or busy for long.
            Err(_) => {}
        }
    }
    let asked = (cx.background_executor())
        .spawn(async move { product.remove_asking() })
        .await;
    match asked.map_err(WingetError::Failed)? {
        true => Ok(()),
        false => {
            let said = cx.update(|cx| crate::i18n::downloads::NOT_ALLOWED[crate::i18n::at(cx)]);
            Err(WingetError::Failed(said.into()))
        }
    }
}

/// One program done: its line in the panel and in the log (Install tag).
/// Says whether it went well.
fn finish(job: &Download, result: Result<(), WingetError>, cx: &mut App) -> bool {
    let tr = crate::i18n::tr(cx);
    let ok = result.is_ok();
    downloads::update(cx, &job.id, |download| {
        download.progress = 1.;
        download.state = if ok {
            DownloadState::Done
        } else {
            DownloadState::Failed
        };
    });
    let text = match (job.kind, ok) {
        (InstallKind::Install, true) => tr.log_installed,
        (InstallKind::Update, true) => tr.log_updated,
        (InstallKind::Install, false) => tr.log_install_failed,
        (InstallKind::Update, false) => tr.log_update_failed,
        (InstallKind::Uninstall, true) => tr.log_uninstalled,
        (InstallKind::Uninstall, false) => tr.log_uninstall_failed,
    }
    .replace("{name}", &job.name);
    match result {
        Ok(()) => crate::logs::info(cx, LogTag::Install, text),
        Err(error) => crate::logs::error(cx, LogTag::Install, format!("{text}: {error}")),
    }
    ok
}

/// Before the first install or update: the license terms WinGet asks to
/// accept. "Accept and continue" remembers it and goes on; a click outside or
/// "Cancel" leaves the choice as it was.
pub fn terms_dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let kind = app.programs.terms_for?;
    let p = ui.p;
    let panel = card(&p)
        .id("programs-terms")
        .w(size_px(500.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(crate::widgets::icon_badge(
                    IconName::FileText,
                    p.accent,
                    40.,
                    &p,
                ))
                .child(section_title(tr.terms_title)),
        )
        .child(body_text(tr.terms_text, &p))
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .child(crate::widgets::button(
                    "programs-terms-cancel",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.programs.close_terms();
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .child(crate::widgets::button(
                    "programs-terms-accept",
                    tr.terms_accept,
                    Some(IconName::Check),
                    ButtonKind::Primary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.programs.terms_for = None;
                        settings_store::save_view(cx, |s| s.programs.terms_accepted = true);
                        match this.programs.direct.take() {
                            Some((id, name, folder)) => install_one(this, id, name, folder, cx),
                            None => start_install(this, kind, cx),
                        }
                    }),
                    ui,
                    cx,
                )),
        );
    Some(crate::app::modal(
        "programs-terms-backdrop",
        panel,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.programs.close_terms();
            cx.notify();
        }),
    ))
}

/// The texts of one Internet permission: title, then what it connects to, why
/// and what the server receives (Pro adds the addresses).
fn consent_texts(
    what: InternetUse,
    tr: &'static Tr,
    s: Settings,
    cx: &App,
) -> (&'static str, &'static str) {
    let crate::i18n::tools::Tools {
        network, drivers, ..
    } = crate::i18n::tools::tools(cx);
    let pro = s.mode == UiMode::Pro;
    match what {
        InternetUse::Programs => (
            tr.net_programs_title,
            if pro {
                tr.net_programs_pro
            } else {
                tr.net_programs_base
            },
        ),
        InternetUse::Icons => (
            tr.net_icons_title,
            if pro {
                tr.net_icons_pro
            } else {
                tr.net_icons_base
            },
        ),
        InternetUse::Network => (network.consent_title, network.consent),
        InternetUse::Drivers => (drivers.consent_title, drivers.consent),
    }
}

/// Opens the permission box by itself the first time, once per run.
pub(crate) fn ask_once(
    app: &mut AflaApp,
    what: InternetUse,
    s: Settings,
    cx: &mut Context<AflaApp>,
) {
    let key = match what {
        InternetUse::Programs => "programs",
        InternetUse::Icons => "icons",
        InternetUse::Network => "network",
        InternetUse::Drivers => "drivers",
    };
    if s.internet.get(what) == Consent::Unasked
        && app.programs.consent_for.is_none()
        && app.programs.consent_shown.insert(key)
    {
        app.programs.consent_for = Some(what);
        cx.notify();
    }
}

/// Opens the permission box for a click that needs it.
pub(crate) fn ask_consent(app: &mut AflaApp, what: InternetUse, cx: &mut Context<AflaApp>) {
    app.programs.consent_for = Some(what);
    cx.notify();
}

/// Saves the answer. Allowed: the page loads what it needs.
fn answer_consent(app: &mut AflaApp, what: InternetUse, allow: bool, cx: &mut Context<AflaApp>) {
    let asked = app.programs.consent_for.take().is_some();
    crate::settings_page::set_internet(app, what, allow, cx);
    match app.programs.direct.take() {
        Some((id, name, folder)) if allow => install_one(app, id, name, folder, cx),
        _ => {}
    }
    if what == InternetUse::Drivers {
        // Only the click that opened the box goes on.
        crate::drivers_page::consent_answered(app, asked && allow, cx);
    }
    cx.notify();
}

/// After "Not now": the explanation and the Allow button, in the page.
pub(crate) fn consent_card(
    app: &AflaApp,
    what: InternetUse,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    // The box in front of the page is saying the same.
    if app.programs.consent_for == Some(what) {
        return None;
    }
    let p = ui.p;
    let (title, text) = consent_texts(what, tr, s, cx);
    let allow = crate::widgets::button(
        match what {
            InternetUse::Programs => "net-allow-programs",
            InternetUse::Icons => "net-allow-icons",
            InternetUse::Network => "net-allow-network",
            InternetUse::Drivers => "net-allow-drivers",
        },
        tr.net_allow,
        Some(IconName::Check),
        ButtonKind::Primary,
        cx.listener(move |this, _: &ClickEvent, _, cx| answer_consent(this, what, true, cx)),
        ui,
        cx,
    );
    let card = card(&p)
        .child(headline(IconName::Globe, title, text, &p))
        .child(h_flex().justify_end().child(allow));
    Some(card.into_any_element())
}

/// The first time a feature would use the Internet: who it connects to, why
/// and what the server receives. "Allow" or "Not now"; a click outside or Esc
/// closes it and asks again next time.
pub fn consent_dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let what = app.programs.consent_for?;
    let p = ui.p;
    let (title, text) = consent_texts(what, tr, s, cx);
    let panel = card(&p)
        .id("net-consent")
        .w(size_px(500.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(crate::widgets::icon_badge(
                    IconName::Globe,
                    p.accent,
                    40.,
                    &p,
                ))
                .child(section_title(title)),
        )
        .child(body_text(text, &p))
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .child(crate::widgets::button(
                    "net-consent-not-now",
                    tr.net_not_now,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        answer_consent(this, what, false, cx)
                    }),
                    ui,
                    cx,
                ))
                .child(crate::widgets::button(
                    "net-consent-allow",
                    tr.net_allow,
                    Some(IconName::Check),
                    ButtonKind::Primary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        answer_consent(this, what, true, cx)
                    }),
                    ui,
                    cx,
                )),
        );
    Some(crate::app::modal(
        "net-consent-backdrop",
        panel,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.programs.close_terms();
            cx.notify();
        }),
    ))
}

/// Deletes the cached icons of programs that are neither recommended nor
/// installed, except those shown since the app started.
fn prune_icon_cache(installed: &HashSet<String>, shown: &HashMap<String, IconState>) {
    let Some(dir) = cache_dir() else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let files: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .collect();
    let in_use: HashSet<String> = shown.keys().map(|id| icon_file_name(id)).collect();
    for file in icons_to_remove(&files, installed) {
        if !in_use.contains(&file) {
            let _ = std::fs::remove_file(dir.join(file));
        }
    }
}

/// The search box changed (`now`: Enter was pressed): searches WinGet after a
/// short pause, off the window's thread.
pub fn search(app: &mut AflaApp, text: String, now: bool, cx: &mut Context<AflaApp>) {
    // Without the "Programs" permission, WinGet is never called (PRD §6.8).
    if !settings(cx).internet.programs.allowed() {
        return;
    }
    let query = text.trim().to_string();
    let programs = &mut app.programs;
    programs.seq += 1;
    let seq = programs.seq;
    if query.chars().count() < MIN_QUERY_CHARS {
        programs.searching = false;
        programs.results = None;
        programs.searched = query;
        cx.notify();
        return;
    }
    // Enter searches at once even if a search for the same text is waiting or
    // running: that one's answer is dropped by the count above.
    programs.searching = true;
    programs.searched = query.clone();
    cx.notify();
    cx.spawn(async move |this, cx| {
        if !now {
            cx.background_executor().timer(SEARCH_DELAY).await;
        }
        // A newer key press took over.
        let current = this
            .update(cx, |this, _| this.programs.seq == seq)
            .unwrap_or(false);
        if !current {
            return;
        }
        let asked = query.clone();
        let result = cx
            .background_executor()
            .spawn(async move { afla_system::winget::search(&asked) })
            .await;
        let _ = this.update(cx, |this, cx| {
            if this.programs.seq != seq {
                return;
            }
            this.programs.searching = false;
            this.programs.results = Some(result);
            this.programs.show_all = false;
            // Icons still waiting for the old results aren't needed any more.
            drop_result_icon_jobs(this);
            if settings(cx).programs.icons {
                want_result_icons(this, cx);
            }
            cx.notify();
        });
    })
    .detach();
}

/// "Show icons" on or off (kept in the settings). Turned on, the icons of the
/// apps on show are fetched.
pub(crate) fn toggle_icons(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    settings_store::update(cx, |s| s.programs.icons = !s.programs.icons);
    if settings(cx).programs.icons {
        want_recommended_icons(app, cx);
        want_result_icons(app, cx);
    } else if let Ok(mut queue) = app.programs.icon_queue.lock() {
        // Nothing more is downloaded; those waiting can be asked again later.
        for job in queue.drain(..) {
            app.programs.icons.remove(&job.id.to_lowercase());
        }
    }
    cx.notify();
}

/// The icons may be downloaded now: those of the apps on show are, if the page
/// was already opened; otherwise it does it by itself.
pub(crate) fn icons_allowed(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.programs.installed_asked {
        want_recommended_icons(app, cx);
        want_result_icons(app, cx);
    }
}

fn want_recommended_icons(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    drop_old_chrome_icon();
    for recommended in &RECOMMENDED {
        want_icon(app, recommended.id, Some(recommended.site), false, cx);
    }
}

/// The icons of the results on show (the first `RESULTS_SHOWN`, or all after
/// "Show all"): Google sees only the sites of programs the user is looking at.
fn want_result_icons(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let ids: Vec<String> = match &app.programs.results {
        Some(Ok(found)) => {
            let shown = if app.programs.show_all {
                found.len()
            } else {
                found.len().min(RESULTS_SHOWN)
            };
            found[..shown]
                .iter()
                .map(|package| package.id.clone())
                .collect()
        }
        _ => return,
    };
    for id in ids {
        let site = afla_core::winget::recommended(&id).map(|app| app.site);
        want_icon(app, &id, site, true, cx);
    }
}

/// Takes the search results' icons that haven't started out of the queue.
fn drop_result_icon_jobs(app: &mut AflaApp) {
    let Ok(mut queue) = app.programs.icon_queue.lock() else {
        return;
    };
    let mut kept = VecDeque::new();
    for job in queue.drain(..) {
        if job.for_result {
            app.programs.icons.remove(&job.id.to_lowercase());
        } else {
            kept.push_back(job);
        }
    }
    *queue = kept;
}

/// Shows the cached icon, or puts it in line to be downloaded.
fn want_icon(
    app: &mut AflaApp,
    id: &str,
    site: Option<&'static str>,
    for_result: bool,
    cx: &mut Context<AflaApp>,
) {
    let key = id.to_lowercase();
    if app.programs.icons.contains_key(&key) {
        return;
    }
    if let Some(path) = cache_dir().map(|dir| dir.join(icon_file_name(id)))
        && path.is_file()
    {
        app.programs.icons.insert(key, IconState::Ready(path));
        return;
    }
    // Without the "Program icons" permission, Google is never asked (PRD §6.8).
    if !settings(cx).internet.icons.allowed() {
        return;
    }
    app.programs.icons.insert(key, IconState::Loading);
    if let Ok(mut queue) = app.programs.icon_queue.lock() {
        queue.push_back(IconJob {
            id: id.to_string(),
            site,
            for_result,
        });
    }
    while app.programs.icon_workers < ICON_WORKERS {
        app.programs.icon_workers += 1;
        let queue = app.programs.icon_queue.clone();
        cx.spawn(async move |this, cx| {
            loop {
                let job = queue.lock().ok().and_then(|mut queue| queue.pop_front());
                let Some(job) = job else {
                    break;
                };
                let id = job.id.to_lowercase();
                // Icons turned off meanwhile (also with Ctrl+Z): nothing more is downloaded.
                let on = this
                    .update(cx, |_, cx| settings(cx).programs.icons)
                    .unwrap_or(false);
                if !on {
                    let _ = this.update(cx, |this, _| this.programs.icons.remove(&id));
                    continue;
                }
                let path = cx
                    .background_executor()
                    .spawn(async move { download_icon(&job) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    let state = match path {
                        Some(path) => IconState::Ready(path),
                        None => IconState::Missing,
                    };
                    this.programs.icons.insert(id, state);
                    cx.notify();
                });
            }
            let _ = this.update(cx, |this, _| this.programs.icon_workers -= 1);
        })
        .detach();
    }
}

/// Finds the program's website (recommended apps know theirs), downloads its
/// icon and keeps it in the icon cache. Runs off the window's thread.
fn download_icon(job: &IconJob) -> Option<PathBuf> {
    let site = match job.site {
        Some(site) => site.to_string(),
        None => afla_system::winget::homepage(&job.id).ok()??,
    };
    let png = afla_system::winget::favicon(&site).ok()?;
    let dir = cache_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(icon_file_name(&job.id));
    std::fs::write(&path, png).ok()?;
    Some(path)
}

fn toggle_selected(app: &mut AflaApp, id: &str, name: &str, cx: &mut Context<AflaApp>) {
    app.programs.selected.toggle(id, name);
    cx.notify();
}

/// Opens the catalog with this recommended app picked, ready to install.
pub fn choose(app: &mut AflaApp, id: &'static str, cx: &mut Context<AflaApp>) {
    settings_store::save_view(cx, |s| {
        s.programs.startup_view = false;
        s.programs.installed_view = false;
    });
    if let Some(found) = afla_core::winget::recommended(id) {
        app.programs.selected.add(id, found.name);
    }
    app.go_to(
        crate::search::Target::Page(crate::pages::Page::Programs),
        cx,
    );
}

// ---------------------------------------------------------------- Drawing

pub fn render(
    app: &mut AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    // Startup needs no Internet (PRD §6.4).
    if s.programs.startup_view {
        return crate::startup_page::render(app, window, ui, tr, s, cx);
    }
    // Without the "Programs" permission the page only explains and offers
    // Allow; the first visit also opens the box (PRD §6.8).
    if !s.internet.programs.allowed() {
        ask_once(app, InternetUse::Programs, s, cx);
        let info = Page::Programs.info(s.language, s.mode);
        return crate::widgets::page_with_sticky(
            "programs",
            Some(PAGE_MAX_WIDTH),
            page_header(info.title, tr.programs_subtitle_base, &p).into_any_element(),
            h_flex().child(tabs(ui, tr, s, cx)).into_any_element(),
            Vec::from_iter(consent_card(app, InternetUse::Programs, ui, tr, s, cx)),
            &ui.scroll,
            &p,
            cx,
        )
        .into_any_element();
    }
    if s.programs.icons && !s.internet.icons.allowed() {
        ask_once(app, InternetUse::Icons, s, cx);
    }
    if !app.programs.installed_asked {
        opened(app, s, cx);
    }
    let info = Page::Programs.info(s.language, s.mode);
    let subtitle = match s.mode {
        UiMode::Base => tr.programs_subtitle_base,
        UiMode::Pro => tr.programs_subtitle_pro,
    };
    // The title, with the automatic updates on its right, scrolls away; only
    // the bar under it stays at the top (proposal 7, the user's choice of
    // 28/11/2026: half the page used to stay still).
    let auto = crate::schedule::file(cx).auto;
    let top = page_header_with(
        info.title,
        subtitle,
        h_flex()
            .gap_3()
            .items_center()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .text_xs()
                    .text_color(p.muted)
                    .child(div().size(size_px(7.)).rounded_full().bg(if auto.enabled {
                        p.green
                    } else {
                        p.track
                    }))
                    .child(crate::schedule::summary(&auto, tr)),
            )
            .child(button(
                "programs-auto",
                tr.sched_title,
                Some(IconName::CalendarClock),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| this.open_schedule(cx)),
                ui,
                cx,
            )),
        &p,
    );
    let bar = if s.programs.installed_view {
        installed_bar(app, window, ui, tr, s, cx)
    } else {
        toolbar(app, window, ui, tr, s, cx)
    };
    let mut blocks = Vec::new();
    let missing = matches!(app.programs.installed_error, Some(WingetError::Missing))
        || matches!(app.programs.results, Some(Err(WingetError::Missing)));
    if missing {
        blocks.push(winget_missing(tr, &p).into_any_element());
    }
    if s.programs.installed_view {
        blocks.push(installed_card(app, ui, tr, s, cx).into_any_element());
    } else {
        if s.programs.icons && !s.internet.icons.allowed() {
            blocks.extend(consent_card(app, InternetUse::Icons, ui, tr, s, cx));
        } else if s.programs.icons {
            blocks.push(
                div()
                    .text_xs()
                    .text_color(p.dim)
                    .child(tr.programs_icons_note)
                    .into_any_element(),
            );
        }
        if app.programs.searched.chars().count() >= MIN_QUERY_CHARS {
            blocks.push(results(app, ui, tr, s, cx).into_any_element());
        }
        blocks.push(recommended_card(app, ui, tr, s, cx).into_any_element());
    }
    let kind = if s.programs.installed_view {
        InstallKind::Update
    } else {
        InstallKind::Install
    };
    // Room under the last block, so the bar at the bottom covers nothing.
    if !chosen_list(&app.programs, kind).is_empty() {
        blocks.push(div().h(size_px(64.)).into_any_element());
    }
    // Development builds only: AFLA_DEV_SCROLL=<px> opens the page scrolled
    // that far, once the list is long enough (to see the bar pinned).
    if !app.programs.dev_scrolled
        && let Some(want) = dev_env("AFLA_DEV_SCROLL").and_then(|v| v.parse::<f32>().ok())
        && f32::from(ui.scroll.max_offset().y) >= want
    {
        ui.scroll.set_offset(point(px(0.), px(-want)));
        app.programs.dev_scrolled = true;
    }
    let page = crate::widgets::page_with_sticky(
        "programs",
        Some(PAGE_MAX_WIDTH),
        top.into_any_element(),
        bar.into_any_element(),
        blocks,
        &ui.scroll,
        &p,
        cx,
    );
    // The filter list closes with a click anywhere else.
    let catcher = app.programs.filter_open.then(|| {
        div()
            .id("programs-filter-catcher")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.programs.filter_open = false;
                cx.notify();
            }))
    });
    div()
        .relative()
        .size_full()
        .child(page)
        .children(catcher)
        .children(crate::programs_bar::floating_bar(app, ui, tr, s, cx))
        .children(crate::programs_bar::popup(app, ui, tr, s, cx))
        .into_any_element()
}

/// Catalog or Installed; the choice is kept.
pub(crate) fn tabs(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    // 0 Catalog, 1 Installed, 2 Startup.
    let current = if s.programs.startup_view {
        2
    } else {
        s.programs.installed_view as u8
    };
    segmented_with_icons(
        "programs-view",
        vec![
            (0u8, tr.programs_catalog_tab.into(), IconName::LayoutGrid),
            (1, tr.programs_installed_tab.into(), IconName::Package),
            (2, tr.startup_tab.into(), IconName::Rocket),
        ],
        current,
        ui,
        cx,
        |view, cx| {
            settings_store::save_view(cx, |s| {
                s.programs.startup_view = view == 2;
                if view < 2 {
                    s.programs.installed_view = view == 1;
                }
            })
        },
    )
}

/// The bar of the installed programs, the one part that stays at the top:
/// tabs, search, the filter list and the layout (with icons).
fn installed_bar(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let field = search_box(
        "installed-search",
        &app.installed_query,
        false,
        tr.programs_clear_search,
        window,
        ui,
        cx,
    )
    .flex_1()
    .min_w(size_px(160.));
    let layout = layout_choice(
        "programs-layout",
        s.programs.installed_layout,
        ui,
        tr,
        cx,
        |layout, cx| settings_store::save_view(cx, |s| s.programs.installed_layout = layout),
    );
    h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(tabs(ui, tr, s, cx))
        .child(field)
        .when(app.programs.installed.is_some(), |bar| {
            bar.child(filter_menu(app, ui, tr, s, cx)).child(layout)
        })
}

/// The filters, in order, and their names.
const FILTERS: [InstalledFilter; 3] = [
    InstalledFilter::All,
    InstalledFilter::Updates,
    InstalledFilter::UpToDate,
];

fn filter_name(filter: InstalledFilter, tr: &'static Tr) -> &'static str {
    match filter {
        InstalledFilter::All => tr.programs_filter_all,
        InstalledFilter::Updates => tr.programs_filter_updates,
        InstalledFilter::UpToDate => tr.programs_filter_current,
    }
}

/// The filter of the installed programs as a list (all, to update, up to
/// date, with how many each), the user's request of 28/11/2026: a click opens
/// it; the wheel over the button goes through the filters without opening it.
fn filter_menu(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let list = &app.programs.installed_list;
    let components = s.programs.components;
    let count = |filter: InstalledFilter| {
        list.iter()
            .filter(|package| components.keeps(package) && filter.keeps(package))
            .count()
    };
    let current = s.programs.installed_filter;
    let open = app.programs.filter_open;
    let button = h_flex()
        .id("programs-filter")
        .role(Role::Button)
        .aria_label(format!(
            "{}: {}",
            tr.programs_filter_label,
            filter_name(current, tr)
        ))
        .h(size_px(38.))
        .pl_3()
        .pr_2()
        .gap_2()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .cursor_pointer()
        .safe_tooltip(cx, move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(tr.programs_filter_wheel).build(window, cx)
        })
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.programs.filter_open = !this.programs.filter_open;
            cx.notify();
        }))
        .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
            // Down: the next filter; up: the one before. The page doesn't scroll.
            let steps = this.programs.filter_wheel.steps(event.delta);
            if steps != 0 {
                let now = settings(cx).programs.installed_filter;
                let at = FILTERS
                    .iter()
                    .position(|filter| *filter == now)
                    .unwrap_or(0) as i32;
                // Past the last it starts again from the first, and the other way.
                let next = FILTERS[(at - steps).rem_euclid(FILTERS.len() as i32) as usize];
                if next != now {
                    settings_store::save_view(cx, |s| s.programs.installed_filter = next);
                }
            }
            cx.stop_propagation();
        }))
        .child(
            Icon::new(IconName::ListFilter)
                .size(size_px(15.))
                .text_color(p.accent),
        )
        // Room for the longest name and three digits: changing filter doesn't
        // change the button's size.
        .child(
            div()
                .w(size_px(104.))
                .truncate()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(filter_name(current, tr)),
        )
        .child(
            div()
                .w(size_px(28.))
                .flex()
                .justify_end()
                .font_family(crate::widgets::MONO)
                .text_xs()
                .text_color(p.dim)
                .child(count(current).to_string()),
        )
        .child(
            Icon::new(IconName::ChevronsUpDown)
                .size(size_px(14.))
                .text_color(p.dim),
        );
    let button = glow(
        button,
        "programs-filter",
        GlowKind::Control,
        Rest {
            border: if open { p.border_strong } else { p.border },
            ..Rest::on(p.background)
        },
        ui,
        cx,
    );
    let menu = open.then(|| {
        let mut rows = v_flex()
            .id("programs-filter-list")
            .w(size_px(336.))
            .p_1p5()
            .gap_0p5()
            .rounded(px(R_TILE))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .shadow(p.card_shadow())
            .occlude()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let steps = this.programs.filter_wheel.steps(event.delta);
                if steps != 0 {
                    let now = settings(cx).programs.installed_filter;
                    let at = FILTERS
                        .iter()
                        .position(|filter| *filter == now)
                        .unwrap_or(0) as i32;
                    // Past the last it starts again from the first, and the other way.
                    let next = FILTERS[(at - steps).rem_euclid(FILTERS.len() as i32) as usize];
                    settings_store::save_view(cx, |s| s.programs.installed_filter = next);
                }
                cx.stop_propagation();
            }));
        for filter in FILTERS {
            let on = filter == current;
            let key = format!("programs-filter-{filter:?}");
            let row = h_flex()
                .id(ElementId::Name(key.clone().into()))
                .gap_3()
                .items_center()
                .px_3()
                .py_2()
                .rounded(px(R_CONTROL))
                .border_1()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.programs.filter_open = false;
                    settings_store::save_view(cx, |s| s.programs.installed_filter = filter);
                    cx.notify();
                }))
                .child(
                    Icon::new(match filter {
                        InstalledFilter::All => IconName::List,
                        InstalledFilter::Updates => IconName::Download,
                        InstalledFilter::UpToDate => IconName::CircleCheck,
                    })
                    .size(size_px(15.))
                    .text_color(if on { p.accent } else { p.muted }),
                )
                .child(div().flex_1().text_sm().child(filter_name(filter, tr)))
                .child(
                    div()
                        .font_family(crate::widgets::MONO)
                        .text_xs()
                        .text_color(p.dim)
                        .child(count(filter).to_string()),
                )
                .child(div().w(size_px(14.)).children(on.then(|| {
                    Icon::new(IconName::Check)
                        .size(size_px(14.))
                        .text_color(p.accent)
                })));
            let rest = if on {
                Rest::selected(&p)
            } else {
                Rest::on(p.surface)
            };
            rows = rows.child(glow(row, key, GlowKind::Control, rest, ui, cx));
        }
        // Apart from the three filters: what to do with runtimes, drivers, SDKs
        // and codecs (hidden at first; the wheel goes through the filters only).
        rows = rows.child(
            v_flex()
                .mt_1()
                .pt_2()
                .px_2()
                .pb_1()
                .gap_2()
                .border_t_1()
                .border_color(p.border)
                .child(
                    h_flex()
                        .justify_between()
                        .text_sm()
                        .child(tr.programs_components)
                        .child(
                            div()
                                .font_family(crate::widgets::MONO)
                                .text_xs()
                                .text_color(p.dim)
                                .child(
                                    list.iter()
                                        .filter(|package| package.system)
                                        .count()
                                        .to_string(),
                                ),
                        ),
                )
                .child(segmented(
                    "programs-components",
                    Components::ALL
                        .iter()
                        .zip(tr.programs_components_choices)
                        .map(|(choice, name)| (*choice, name.into()))
                        .collect(),
                    components,
                    ui,
                    cx,
                    |choice, cx| settings_store::save_view(cx, |s| s.programs.components = choice),
                )),
        );
        deferred(div().absolute().top(size_px(44.)).left_0().child(rows)).with_priority(3)
    });
    div()
        .relative()
        .flex_shrink_0()
        .child(button)
        .children(menu)
        .into_any_element()
}

/// The catalog's bar: tabs, search box and the "Show icons" switch.
fn toolbar(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let field = search_box(
        "program-search",
        &app.program_query,
        false,
        tr.programs_clear_search,
        window,
        ui,
        cx,
    )
    .flex_1()
    // Narrow windows or big text: the switch goes under it instead of pushing it out.
    .min_w(size_px(140.));
    let icons = h_flex()
        .gap_3()
        .items_center()
        .flex_shrink_0()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr.programs_show_icons),
        )
        .child(switch(
            "programs-icons",
            s.programs.icons,
            |this, _, cx| toggle_icons(this, cx),
            ui,
            cx,
        ));
    h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(tabs(ui, tr, s, cx))
        .child(field)
        .child(icons)
}

fn winget_missing(tr: &'static Tr, p: &Palette) -> Div {
    card(p)
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    Icon::new(IconName::CircleAlert)
                        .size(size_px(18.))
                        .text_color(p.danger),
                )
                .child(section_title(tr.programs_winget_missing_title)),
        )
        .child(body_text(tr.programs_winget_missing, p))
}

/// Pro: silent, with the installers' windows, or program by program.
pub(crate) fn install_mode_choice(
    key: &'static str,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    segmented(
        key,
        vec![
            (InstallMode::Silent, tr.install_silent.into()),
            (InstallMode::Interactive, tr.install_interactive.into()),
            (InstallMode::PerProgram, tr.install_per_program.into()),
        ],
        s.programs.install_mode,
        ui,
        cx,
        |mode, cx| settings_store::save_view(cx, |s| s.programs.install_mode = mode),
    )
}

/// Pro mode, "Order and mode" over the bar of the chosen programs: how they
/// install (silent, with their installers, or program by program: the user's
/// choice, 28/11/2026; Base always installs silently) and their order,
/// changed with the arrows or by dragging (28/11/2026).
pub(crate) fn order_panel(
    app: &AflaApp,
    kind: InstallKind,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Stateful<Div> {
    let p = ui.p;
    let install = kind == InstallKind::Install;
    // A long order scrolls inside the room the popup gives it, as "Later…".
    let mut bar = card(&p)
        .id("programs-order")
        .max_h_full()
        .w(size_px(600.))
        .max_w(relative(0.92))
        .border_color(p.border_strong)
        .occlude();
    let mode = install_mode_choice(
        if install {
            "programs-install-mode"
        } else {
            "programs-update-mode"
        },
        ui,
        tr,
        s,
        cx,
    );
    bar = bar.child(
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(200.))
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr.install_mode),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.dim)
                            .child(tr.install_mode_desc),
                    ),
            )
            .child(mode),
    );
    // Some installers have no windows at all (Brave's package only ships a
    // silent one): said plainly, so nobody waits for a folder choice.
    if s.programs.install_mode != InstallMode::Silent {
        bar = bar.child(
            h_flex()
                .gap_2()
                .items_start()
                .child(
                    Icon::new(IconName::Info)
                        .size(size_px(14.))
                        .text_color(p.dim)
                        .flex_shrink_0(),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(p.dim)
                        .child(tr.install_windows_hint),
                ),
        );
    }
    bar.child(order_list(app, kind, ui, tr, s, cx))
}

/// Pro mode: the chosen programs in the order they will go, top to bottom.
/// Each moves with its arrows or by dragging it onto another; with "Program
/// by program", each also has the switch for its installer's windows.
fn order_list(
    app: &AflaApp,
    kind: InstallKind,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let chosen = chosen_list(&app.programs, kind);
    let last = chosen.len().saturating_sub(1);
    let per_program = s.programs.install_mode == InstallMode::PerProgram;
    let prefix = match kind {
        InstallKind::Install => "install",
        InstallKind::Update | InstallKind::Uninstall => "installed",
    };
    let mut list = v_flex().gap_0p5().child(
        h_flex()
            .gap_2()
            .items_baseline()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr.install_order),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.dim)
                    .child(tr.install_order_hint),
            ),
    );
    for (index, (id, name)) in chosen.iter().enumerate() {
        let (id, name) = (id.to_string(), name.to_string());
        let dragged = DraggedProgram {
            id: id.clone(),
            name: name.clone(),
            kind,
            p,
        };
        // The handle, the number and the name pick the program up; the
        // arrows and the switch stay plain buttons.
        let handle = h_flex()
            .id(ElementId::Name(
                format!("programs-{prefix}-grab-{id}").into(),
            ))
            .flex_1()
            .min_w_0()
            .gap_2()
            .items_center()
            .cursor_grab()
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .child(
                Icon::new(IconName::GripVertical)
                    .size(size_px(14.))
                    .text_color(p.dim),
            )
            .child(
                div()
                    .w(size_px(18.))
                    .font_family(MONO)
                    .text_xs()
                    .text_color(p.dim)
                    .child(format!("{}", index + 1)),
            )
            .child(div().flex_1().min_w_0().truncate().text_sm().child(name));
        let target = id.clone();
        let mut row = h_flex()
            .id(ElementId::Name(
                format!("programs-{prefix}-order-{id}").into(),
            ))
            .gap_2()
            .items_center()
            .px_2()
            .py_1()
            .rounded(px(R_CONTROL))
            .border_1()
            .border_color(p.border.opacity(0.))
            .drag_over::<DraggedProgram>(move |style, _, _, _| {
                style
                    .bg(p.background.blend(p.accent_wash(0.12)))
                    .border_color(p.accent)
            })
            .on_drop(cx.listener(move |this, dragged: &DraggedProgram, _, cx| {
                if dragged.kind == kind {
                    chosen_mut(&mut this.programs, kind).move_to(&dragged.id, &target);
                    cx.notify();
                }
            }))
            .child(handle);
        if per_program {
            let on = app.programs.with_installer.contains(&id);
            let switch_id = id.clone();
            row = row
                .child(
                    div()
                        .text_xs()
                        .text_color(p.dim)
                        .child(tr.install_interactive),
                )
                .child(switch(
                    format!("programs-installer-{id}"),
                    on,
                    move |this, _, cx| {
                        if !this.programs.with_installer.remove(&switch_id) {
                            this.programs.with_installer.insert(switch_id.clone());
                        }
                        cx.notify();
                    },
                    ui,
                    cx,
                ));
        }
        for (up, icon, label) in [
            (true, IconName::ChevronUp, tr.move_up),
            (false, IconName::ChevronDown, tr.move_down),
        ] {
            let can = if up { index > 0 } else { index < last };
            let step_id = id.clone();
            let on_click: Option<ClickHandler> = can.then(|| {
                Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    chosen_mut(&mut this.programs, kind).step(&step_id, if up { -1 } else { 1 });
                    cx.notify();
                })) as ClickHandler
            });
            row = row.child(icon_button(
                format!("programs-{prefix}-{}-{id}", if up { "up" } else { "down" }),
                icon,
                label,
                28.,
                p.surface,
                on_click,
                ui,
                cx,
            ));
        }
        list = list.child(row);
    }
    list
}

/// A chosen program being dragged to a new place in the order; it is also the
/// picture that follows the mouse.
#[derive(Clone)]
struct DraggedProgram {
    id: String,
    name: String,
    kind: InstallKind,
    p: Palette,
}

impl Render for DraggedProgram {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        h_flex()
            .gap_2()
            .items_center()
            .px_3()
            .py_1p5()
            .rounded(px(R_CONTROL))
            .bg(p.surface)
            .border_1()
            .border_color(p.accent)
            .shadow(p.card_shadow())
            .child(
                Icon::new(IconName::GripVertical)
                    .size(size_px(14.))
                    .text_color(p.accent),
            )
            .child(div().text_sm().text_color(p.text).child(self.name.clone()))
    }
}

/// The chosen programs to install, or to update.
pub(crate) fn chosen_list(programs: &Programs, kind: InstallKind) -> &ChosenList {
    match kind {
        InstallKind::Install => &programs.selected,
        InstallKind::Update | InstallKind::Uninstall => &programs.chosen_installed,
    }
}

pub(crate) fn chosen_mut(programs: &mut Programs, kind: InstallKind) -> &mut ChosenList {
    match kind {
        InstallKind::Install => &mut programs.selected,
        InstallKind::Update | InstallKind::Uninstall => &mut programs.chosen_installed,
    }
}

/// What WinGet found for the text typed.
fn results(app: &AflaApp, ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let programs = &app.programs;
    let query = programs.searched.clone();
    let mut panel = card(&p);
    let head = headline(IconName::Search, tr.programs_results, "", &p);
    let found = match (&programs.results, programs.searching) {
        (_, true) => {
            return panel.child(head).child(status_line(
                IconName::Search,
                tr.programs_searching,
                &p,
            ));
        }
        (Some(Ok(found)), false) => found,
        (Some(Err(WingetError::Missing)), false) | (None, false) => {
            return panel.child(head);
        }
        (Some(Err(WingetError::Failed(detail))), false) => {
            let text = match s.mode {
                UiMode::Base => tr.programs_winget_failed.to_string(),
                UiMode::Pro => format!("{} {detail}", tr.programs_winget_failed),
            };
            return panel
                .child(head)
                .child(status_line(IconName::CircleAlert, text, &p));
        }
    };
    panel = panel.child(
        head.child(badge(found.len().to_string(), Tone::Neutral, &p))
            .when_some(select_all_button(app, found, ui, tr, cx), |row, button| {
                row.child(button)
            }),
    );
    if found.is_empty() {
        return panel.child(status_line(
            IconName::SearchX,
            tr.programs_no_results.replace("{query}", &query),
            &p,
        ));
    }
    let mut list = v_flex().gap_1();
    let shown = if programs.show_all {
        found.len()
    } else {
        found.len().min(RESULTS_SHOWN)
    };
    for package in &found[..shown] {
        list = list.child(result_row(app, package, ui, tr, s, cx));
    }
    panel = panel.child(list);
    if shown < found.len() {
        panel = panel.child(
            h_flex().child(small_button(
                "programs-show-all",
                tr.programs_show_all
                    .replace("{count}", &found.len().to_string()),
                Some(IconName::ChevronDown),
                ButtonKind::Ghost,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.programs.show_all = true;
                    if settings(cx).programs.icons {
                        want_result_icons(this, cx);
                    }
                    cx.notify();
                }),
                ui,
                cx,
            )),
        );
    }
    panel
}

/// One program found: icon, name, (Pro) id, version; a click picks it.
fn result_row(
    app: &AflaApp,
    package: &Package,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let installed = app.programs.is_installed(&package.id, &package.name);
    let selected = app.programs.selected.contains(&package.id);
    let detail = match s.mode {
        UiMode::Base => format!("{} {}", tr.programs_version, package.version),
        UiMode::Pro => format!("{} · {}", package.id, package.version),
    };
    let key = format!("program-row-{}", package.id);
    let row = h_flex()
        .id(ElementId::Name(key.clone().into()))
        .px_3()
        .py_2()
        .gap_3()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .child(program_icon(app, &package.id, &package.name, 32., s, &p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(package.name.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_xs()
                        .text_color(p.dim)
                        .when(s.mode == UiMode::Pro, |text| {
                            text.font_family(crate::widgets::MONO)
                        })
                        .child(detail),
                ),
        );
    if installed {
        // Nothing to pick: it is already there.
        let own = app.programs.installed_as(&package.id, &package.name);
        let own = own.map(|own| (own.id.clone(), own.name.clone()));
        return row
            .when_some(own, |row, (id, name)| with_menu(row, &id, &name, cx))
            .bg(p.surface)
            .border_color(p.surface)
            .child(badge(tr.programs_installed, Tone::Success, &p))
            .into_any_element();
    }
    if downloads::is_active(cx, &package.id) {
        // Already in the install queue.
        return row
            .bg(p.surface)
            .border_color(p.surface)
            .child(badge(tr.programs_in_progress, Tone::Accent, &p))
            .into_any_element();
    }
    let id = package.id.clone();
    let name = package.name.clone();
    let row = row
        .cursor_pointer()
        .child(check_mark(selected, &p))
        .on_click(
            cx.listener(move |this, _: &ClickEvent, _, cx| toggle_selected(this, &id, &name, cx)),
        );
    let rest = if selected {
        Rest {
            border: p.border_strong,
            ..Rest::selected(&p)
        }
    } else {
        Rest::on(p.surface)
    };
    glow(row, key, GlowKind::Control, rest, ui, cx)
}

/// The program's icon when icons are on and it arrived, else its initial.
fn program_icon(
    app: &AflaApp,
    id: &str,
    name: &str,
    size: f32,
    s: Settings,
    p: &Palette,
) -> AnyElement {
    let state = s
        .programs
        .icons
        .then(|| app.programs.icons.get(&id.to_lowercase()))
        .flatten();
    if let Some(IconState::Ready(path)) = state {
        return div()
            .size(size_px(size))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(path.clone())
                    .size(size_px(size * 0.8))
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element();
    }
    let loading = matches!(state, Some(IconState::Loading));
    initial_tile(name, size, loading, p)
}

/// A square with the program's initial, when there is no icon (yet).
/// A program's own icon, or its initial.
pub(crate) fn icon_or_initial(
    icon: Option<&Arc<Image>>,
    name: &str,
    size: f32,
    p: &Palette,
) -> AnyElement {
    match icon {
        Some(image) => div()
            .size(size_px(size))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(image.clone())
                    .size(size_px(size * 0.85))
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element(),
        None => initial_tile(name, size, false, p),
    }
}

fn initial_tile(name: &str, size: f32, loading: bool, p: &Palette) -> AnyElement {
    let initial = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    div()
        .size(size_px(size))
        .flex_shrink_0()
        .rounded(size_px(size * 0.3))
        .bg(p.raised)
        .border_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_center()
        .text_size(size_px(size * 0.45))
        .font_weight(FontWeight::BOLD)
        .text_color(if loading { p.dim } else { p.muted })
        .child(initial)
        .into_any_element()
}

/// Icons of the installed programs, from their files on this PC (the icon
/// Windows shows in "Installed apps"), read off the window's thread. Nothing is
/// downloaded.
fn load_local_icons(list: &[InstalledPackage], cx: &mut Context<AflaApp>) {
    let wanted: Vec<(String, String)> = list
        .iter()
        .map(|package| (package.id.clone(), package.name.clone()))
        .collect();
    // Windows' entry of each program gives its icon, Windows' estimate of its
    // size and the folder of its files: the very entry for "ARP\…" ids, the
    // same name for WinGet's ids; a Store app's logo and folder come from its
    // package.
    let task = cx.background_executor().spawn(async move {
        let apps = afla_system::installed::every_entry();
        let menu = StartMenu::read();
        wanted
            .into_iter()
            .filter_map(|(id, name)| {
                if let Some(full_name) = id.strip_prefix("MSIX\\") {
                    let png = afla_system::installed::package_logo(full_name)
                        .and_then(|file| std::fs::read(file).ok());
                    let folder = afla_system::installed::package_folder(full_name);
                    let launch = menu.package(full_name, &name);
                    return Some((id.to_lowercase(), png, None, folder, launch));
                }
                let app = if id.starts_with("ARP\\") || id.starts_with(afla_system::epic::ID) {
                    apps.iter().find(|app| app.arp_id.eq_ignore_ascii_case(&id))
                } else {
                    crate::leftovers::entry_for(&name, &apps)
                };
                let Some(app) = app else {
                    return Some((id.to_lowercase(), None, None, None, menu.named(&name)));
                };
                let png = app
                    .icon_file()
                    .and_then(|(file, index)| afla_system::exe_info::icon_png_at(&file, index));
                let folder = afla_system::installed::program_folder(app);
                let launch = menu.program(app, folder.as_deref());
                Some((id.to_lowercase(), png, app.size, folder, launch))
            })
            .collect::<Vec<_>>()
    });
    cx.spawn(async move |this, cx| {
        let found = task.await;
        // The sizes measured last time show at once; Windows' estimate only
        // where nothing was measured.
        let cache = sizes::load();
        let mut folders: Vec<(String, PathBuf)> = Vec::new();
        let opened = this.update(cx, |this, cx| {
            for (id, png, size, folder, launch) in found {
                this.programs.launches.insert(id.clone(), launch);
                let measured = folder
                    .as_ref()
                    .and_then(|folder| cache.get(&sizes::key(folder)).copied());
                if let Some(size) = measured.or(size) {
                    this.programs.sizes.insert(id.clone(), size);
                }
                if let Some(folder) = folder {
                    folders.push((id.clone(), folder));
                }
                if let Some(png) = png {
                    let image = Arc::new(Image::from_bytes(ImageFormat::Png, png));
                    this.programs.local_icons.insert(id, image);
                }
            }
            cx.notify();
            this.programs.installed_asked
        });
        // Reading ahead stops here: the folders are many and big.
        if !opened.unwrap_or(false) {
            return;
        }
        // Then the real size of each program's folder, measured anew.
        let paths: Vec<PathBuf> = folders.iter().map(|(_, folder)| folder.clone()).collect();
        let measured = cx
            .background_executor()
            .spawn(async move {
                let sizes = afla_system::installed::measure_folders(&paths);
                paths.into_iter().zip(sizes).collect::<Vec<_>>()
            })
            .await;
        sizes::save(&measured);
        let _ = this.update(cx, |this, cx| {
            for ((id, _), (_, size)) in folders.iter().zip(&measured) {
                if *size > 0 {
                    this.programs.sizes.insert(id.clone(), *size);
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// The programs' sizes measured last time (program-sizes.txt in the app's
/// folder: a line "size<tab>folder" each), shown at once at the next start.
mod sizes {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    fn path() -> Option<PathBuf> {
        crate::settings_store::data_dir().map(|dir| dir.join("program-sizes.txt"))
    }

    pub fn key(folder: &Path) -> String {
        folder.to_string_lossy().to_lowercase()
    }

    pub fn load() -> HashMap<String, u64> {
        crate::settings_store::read(path())
            .map(|text| {
                text.lines()
                    .filter_map(|line| {
                        let (size, folder) = line.split_once('\t')?;
                        Some((folder.to_string(), size.parse().ok()?))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn save(measured: &[(PathBuf, u64)]) {
        let text: String = measured
            .iter()
            .filter(|(_, size)| *size > 0)
            .map(|(folder, size)| format!("{size}\t{}\n", key(folder)))
            .collect();
        if let Some(path) = path()
            && let Err(error) = crate::settings_store::write(&path, &text)
        {
            eprintln!("Could not save the programs' sizes: {error}");
        }
    }
}

/// An installed program's own icon, or its initial.
fn local_icon(app: &AflaApp, package: &InstalledPackage, size: f32, p: &Palette) -> AnyElement {
    installed_icon(app, &package.id, &package.name, size, p)
}

/// The icon of the installed program `id` (its own, from the PC), or its
/// initial: also for the uninstall question and the traces window.
pub(crate) fn installed_icon(
    app: &AflaApp,
    id: &str,
    name: &str,
    size: f32,
    p: &Palette,
) -> AnyElement {
    icon_or_initial(
        app.programs.local_icons.get(&id.to_lowercase()),
        name,
        size,
        p,
    )
}

/// The installed programs WinGet knows: icon from the PC, name, version, the
/// space they take (when Windows knows) and the newer version when there is
/// one. The search and the filter narrow them; they sort by name or by size.
/// Every one can be chosen (to update or uninstall), all at once too.
fn installed_card(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let programs = &app.programs;
    let mut panel = card(&p);
    if programs.installed.is_none() {
        let text = if programs.installed_error.is_some() {
            tr.programs_winget_failed
        } else {
            tr.programs_reading_installed
        };
        return panel
            .child(headline(
                IconName::Package,
                tr.programs_installed_title,
                "",
                &p,
            ))
            .child(status_line(IconName::Package, text, &p));
    }
    let list = &programs.installed_list;
    let query = app.installed_query.read(cx).value().trim().to_lowercase();
    // Only those the filter and the search keep show, and "Select all" picks among them.
    let filter = s.programs.installed_filter;
    // Runtimes, drivers, SDKs and codecs only when the filter list says so.
    let visible = |package: &&InstalledPackage| s.programs.components.keeps(package);
    let mut shown: Vec<&InstalledPackage> = list
        .iter()
        .filter(visible)
        .filter(|package| filter.keeps(package))
        .filter(|package| {
            query.is_empty()
                || package.name.to_lowercase().contains(&query)
                || package.id.to_lowercase().contains(&query)
        })
        .collect();
    sort_installed(
        &mut shown,
        s.programs.installed_sort,
        s.programs.installed_reversed,
        |id| programs.size_of(id),
    );
    // "Select all" leaves out what other programs need (runtimes, drivers):
    // those are chosen one by one, on purpose.
    let choosable: Vec<(String, String)> = shown
        .iter()
        .filter(|package| !downloads::is_active(cx, &package.id) && !package.system)
        .filter(|package| package.origin != Origin::Epic)
        .map(|package| (package.id.clone(), package.name.clone()))
        .collect();
    let all_chosen = !choosable.is_empty()
        && choosable
            .iter()
            .all(|(id, _)| programs.chosen_installed.contains(id));
    // Counts and total of what the list can show (system components only
    // when shown).
    let updates = list
        .iter()
        .filter(visible)
        .filter(|package| package.available.is_some())
        .count();
    let mut summary = if updates == 0 {
        tr.programs_all_up_to_date.to_string()
    } else {
        tr.programs_updates_count
            .replace("{count}", &updates.to_string())
    };
    let total: u64 = list
        .iter()
        .filter(visible)
        .filter_map(|package| programs.size_of(&package.id))
        .sum();
    if total > 0 {
        summary = format!(
            "{summary} · {}",
            tr.programs_total_size
                .replace("{size}", &afla_core::format::bytes(total))
        );
    }
    panel = panel.child(
        headline(IconName::Package, tr.programs_installed_title, summary, &p)
            .child(badge(
                list.iter().filter(visible).count().to_string(),
                Tone::Neutral,
                &p,
            ))
            .when(!choosable.is_empty(), |row| {
                row.child(small_button(
                    "programs-update-all",
                    if all_chosen {
                        tr.programs_deselect_all
                    } else {
                        tr.programs_select_all
                    },
                    Some(if all_chosen {
                        IconName::Close
                    } else {
                        IconName::CheckCheck
                    }),
                    ButtonKind::Ghost,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        for (id, name) in &choosable {
                            if all_chosen {
                                this.programs.chosen_installed.remove(id);
                            } else {
                                this.programs.chosen_installed.add(id, name);
                            }
                        }
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
            }),
    );
    if shown.is_empty() {
        return panel.child(status_line(
            IconName::ListFilter,
            if query.is_empty() {
                tr.programs_filter_empty
            } else {
                tr.programs_no_match
            },
            &p,
        ));
    }
    let layout = s.programs.installed_layout;
    panel = panel.child(columns(s, ui, tr));
    let mut items = match layout {
        ViewLayout::List => v_flex().gap_1(),
        ViewLayout::Grid => crate::widgets::fitting_grid(
            "installed-grid",
            INSTALLED_GRID_COLUMNS,
            190. * s.text_factor(),
            cx,
        )
        .gap_3(),
        ViewLayout::Tiles => crate::widgets::fitting_grid(
            "installed-tiles",
            INSTALLED_TILE_COLUMNS,
            330. * s.text_factor(),
            cx,
        )
        .gap_2(),
    };
    for package in shown {
        items = items.child(installed_item(app, package, layout, ui, tr, s, cx));
    }
    panel.child(items)
}

/// Widths of the size, source and status columns of the list.
const SIZE_COLUMN: f32 = 84.;
const ORIGIN_COLUMN: f32 = 96.;
const STATE_COLUMN: f32 = 150.;

/// "WinGet", "Store", "Altra fonte".
fn origin_name(origin: Origin, tr: &'static Tr) -> &'static str {
    match origin {
        Origin::Winget => tr.programs_origin_winget,
        Origin::Store => tr.programs_origin_store,
        Origin::Epic => "Epic Games",
        Origin::Elsewhere => tr.programs_origin_other,
    }
}

/// A search address for `query` (letters and digits as they are, the rest
/// percent-encoded), when no default browser can be started directly.
fn search_address(query: &str) -> String {
    let encoded: String = query
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                (byte as char).to_string()
            }
            b' ' => "+".to_string(),
            other => format!("%{other:02X}"),
        })
        .collect();
    format!("https://www.google.com/search?q={encoded}")
}

/// What can be done about a program's version, when WinGet can't: a Store
/// app opens its Store page; one from elsewhere searches "<name> latest
/// version" in the default browser, with the browser's own search engine.
fn version_action(
    package: &InstalledPackage,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let key = format!("installed-version-{}", package.id);
    let (label, icon, tip, action): (&'static str, IconName, String, ClickHandler) =
        match package.origin {
            Origin::Winget => return None,
            Origin::Store => {
                let page = match package.package_full_name() {
                    Some(full) => afla_core::winget::package_family(full)
                        .map(|family| format!("ms-windows-store://pdp/?PFN={family}")),
                    None => Some(format!("ms-windows-store://pdp/?ProductId={}", package.id)),
                }?;
                (
                    tr.programs_open_store,
                    IconName::Package,
                    tr.programs_open_store_tip.to_string(),
                    Box::new(move |_, _, cx| {
                        cx.stop_propagation();
                        cx.open_url(&page);
                    }),
                )
            }
            Origin::Epic => (
                tr.programs_open_epic,
                IconName::Gamepad2,
                tr.programs_open_epic_tip.to_string(),
                Box::new(|_, _, cx| {
                    cx.stop_propagation();
                    cx.open_url(afla_system::epic::OPEN);
                }),
            ),
            Origin::Elsewhere => {
                let query = format!("{} latest version", package.name);
                (
                    tr.programs_find_version,
                    IconName::Search,
                    tr.programs_find_version_tip
                        .replace("{name}", &package.name),
                    Box::new(move |_, _, cx| {
                        cx.stop_propagation();
                        if afla_system::browser::search(&query).is_err() {
                            cx.open_url(&search_address(&query));
                        }
                    }),
                )
            }
        };
    let tip: SharedString = tip.into();
    Some(
        div()
            .id(ElementId::Name(format!("{key}-tip").into()))
            .safe_tooltip(cx, move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
            })
            .child(small_button(
                key,
                label,
                Some(icon),
                ButtonKind::Ghost,
                action,
                ui,
                cx,
            ))
            .into_any_element(),
    )
}

/// The list's column names, each sorts it; a second click turns the order
/// around. In the other layouts the names stand side by side. The choice is kept.
fn columns(s: Settings, ui: &Ui, tr: &'static Tr) -> Div {
    let p = ui.p;
    let list = s.programs.installed_layout == ViewLayout::List;
    let mut row = h_flex()
        .px_3()
        .gap_3()
        .items_center()
        .text_xs()
        .when(list, |row| row.child(div().w(size_px(32.))));
    for (key, text, by, width) in [
        (
            "programs-sort-name",
            tr.programs_col_program,
            InstalledSort::Name,
            None,
        ),
        (
            "programs-sort-size",
            tr.programs_col_size,
            InstalledSort::Size,
            Some(SIZE_COLUMN),
        ),
        (
            "programs-sort-origin",
            tr.programs_col_origin,
            InstalledSort::Origin,
            Some(ORIGIN_COLUMN),
        ),
        (
            "programs-sort-state",
            tr.programs_col_state,
            InstalledSort::State,
            Some(STATE_COLUMN),
        ),
    ] {
        let on = s.programs.installed_sort == by;
        // Size starts from the biggest, the others from the top of the alphabet.
        let descending = (by == InstalledSort::Size) != s.programs.installed_reversed;
        let title = sort_button(
            key,
            text,
            on.then_some(descending),
            width.is_some(),
            move |_, _, cx| {
                settings_store::save_view(cx, |s| {
                    let same = s.programs.installed_sort == by;
                    s.programs.installed_reversed = same && !s.programs.installed_reversed;
                    s.programs.installed_sort = by;
                });
            },
            &p,
        );
        row = row.child(match width {
            _ if !list => h_flex().child(title),
            None => h_flex().flex_1().child(title),
            Some(width) => h_flex().w(size_px(width)).justify_end().child(title),
        });
    }
    row.when(list, |row| row.child(div().w(size_px(22.))))
}

/// An installed program as `layout` wants it: a wide row (List), a card with
/// a large icon (Grid) or a small row side by side with others (Tiles). Any
/// can be chosen, unless it is being installed or updated.
#[allow(clippy::too_many_arguments)]
fn installed_item(
    app: &AflaApp,
    package: &InstalledPackage,
    layout: ViewLayout,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let chosen = app.programs.chosen_installed.contains(&package.id);
    // WinGet's id helps in Pro; Windows' own ids ("ARP\…") don't.
    let detail = match (s.mode, package.origin) {
        (UiMode::Pro, Origin::Winget) => format!("{} · {}", package.id, package.version),
        _ => format!("{} {}", tr.programs_version, package.version),
    };
    let key = format!("installed-row-{}", package.id);
    let system = package.system.then(|| {
        div()
            .id(ElementId::Name(
                format!("installed-system-{}", package.id).into(),
            ))
            .flex_shrink_0()
            .safe_tooltip(cx, move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tr.programs_system_tip).build(window, cx)
            })
            .child(badge(tr.programs_system, Tone::Accent, &p))
    });
    let name = h_flex()
        .min_w_0()
        .gap_2()
        .items_center()
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(package.name.clone()),
        )
        .children(system);
    let origin = badge(origin_name(package.origin, tr), Tone::Neutral, &p);
    let detail = div()
        .truncate()
        .text_xs()
        .text_color(p.dim)
        .when(s.mode == UiMode::Pro, |text| {
            text.font_family(crate::widgets::MONO)
        })
        .child(detail);
    let size = app.programs.size_of(&package.id);
    let size_text = size.map_or_else(|| "—".to_string(), afla_core::format::bytes);
    let size_label = div()
        .id(ElementId::Name(
            format!("installed-size-{}", package.id).into(),
        ))
        .font_family(crate::widgets::MONO)
        .text_xs()
        .text_color(if size.is_some() { p.muted } else { p.dim })
        .when(size.is_none(), |label| {
            label.safe_tooltip(cx, move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tr.programs_size_unknown)
                    .build(window, cx)
            })
        })
        .child(size_text);
    // Being installed, updated or removed: "In progress", nothing to choose.
    let busy = downloads::is_active(cx, &package.id);
    let status = match &package.available {
        _ if busy => badge(tr.programs_in_progress, Tone::Accent, &p).into_any_element(),
        Some(available) => badge(
            tr.programs_update_to.replace("{version}", available),
            Tone::Success,
            &p,
        )
        .into_any_element(),
        // Store apps and the others: their page, or a search for the version.
        None => version_action(package, ui, tr, cx)
            .unwrap_or_else(|| badge(tr.programs_up_to_date, Tone::Neutral, &p).into_any_element()),
    };
    // Only the Epic Games Launcher can update or remove its games.
    let fixed = busy || package.origin == Origin::Epic;
    let mark = (!fixed).then(|| check_mark(chosen, &p));
    let item = match layout {
        ViewLayout::Grid => v_flex()
            .id(ElementId::Name(key.clone().into()))
            .relative()
            .h_full()
            .p_4()
            .gap_2()
            .items_center()
            .rounded(px(R_TILE))
            .border_1()
            .child(local_icon(app, package, 48., &p))
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .child(name)
                    .child(detail),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .justify_center()
                    .child(size_label)
                    .child(origin)
                    .child(status),
            )
            .when_some(mark, |card, mark| {
                card.child(div().absolute().top_2().right_2().child(mark))
            }),
        ViewLayout::Tiles => h_flex()
            .id(ElementId::Name(key.clone().into()))
            .px_3()
            .py_2()
            .gap_3()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .child(local_icon(app, package, 28., &p))
            .child(v_flex().flex_1().min_w_0().child(name).child(detail))
            .child(status)
            .children(mark),
        ViewLayout::List => h_flex()
            .id(ElementId::Name(key.clone().into()))
            .px_3()
            .py_2()
            .gap_3()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .child(local_icon(app, package, 32., &p))
            .child(v_flex().flex_1().min_w_0().child(name).child(detail))
            .child(
                h_flex()
                    .w(size_px(SIZE_COLUMN))
                    .justify_end()
                    .child(size_label),
            )
            .child(
                h_flex()
                    .w(size_px(ORIGIN_COLUMN))
                    .justify_end()
                    .child(origin),
            )
            .child(
                h_flex()
                    .w(size_px(STATE_COLUMN))
                    .justify_end()
                    .child(status),
            )
            .child(div().w(size_px(22.)).children(mark)),
    };
    let item = with_menu(item, &package.id, &package.name, cx);
    // Side by side, each needs its outline; in the list they sit on the panel.
    let outline = if layout == ViewLayout::List {
        p.surface
    } else {
        p.border
    };
    if fixed {
        return item.bg(p.surface).border_color(outline).into_any_element();
    }
    let id = package.id.clone();
    let name = package.name.clone();
    let row = item
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.programs.chosen_installed.toggle(&id, &name);
            cx.notify();
        }));
    let rest = if chosen {
        Rest {
            border: p.border_strong,
            ..Rest::selected(&p)
        }
    } else {
        Rest {
            border: outline,
            ..Rest::on(p.surface)
        }
    };
    glow(row, key, GlowKind::Control, rest, ui, cx)
}

/// The recommended apps, by kind.
fn recommended_card(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let mut panel = card(&p).child(headline(
        IconName::Star,
        tr.programs_recommended,
        tr.programs_recommended_desc,
        &p,
    ));
    for category in AppCategory::ALL {
        let mut tiles = div().grid().grid_cols(TILE_COLUMNS).gap_3();
        for (index, recommended) in RECOMMENDED.iter().enumerate() {
            let suits = match recommended.id {
                G_HELPER => advice::asus_laptop(),
                LINUX => s.mode == UiMode::Pro,
                _ => true,
            };
            if recommended.category == category && suits {
                tiles = tiles.child(tile(app, index, recommended, ui, tr, s, cx));
            }
        }
        panel = panel.child(
            v_flex()
                .gap_2()
                .child(eyebrow(tr.programs_categories[category.index()], &p))
                .child(tiles),
        );
    }
    panel
}

/// A recommended app: icon, name, one line on what it is; a click picks it.
#[allow(clippy::too_many_arguments)]
fn tile(
    app: &AflaApp,
    index: usize,
    recommended: &Recommended,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let id = recommended.id;
    let installed =
        app.programs.is_installed(id, recommended.name) || id == G_HELPER && app.programs.g_helper;
    let busy = downloads::is_active(cx, id);
    let selected = app.programs.selected.contains(id);
    let key = format!("program-tile-{id}");
    let content = v_flex()
        .id(ElementId::Name(key.clone().into()))
        .w_full()
        .h_full()
        .p_3()
        .gap_2()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(program_icon(app, id, recommended.name, 36., s, &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            // The tag goes under a name that needs the room.
                            h_flex()
                                .flex_wrap()
                                .gap_x_2()
                                .child(
                                    div()
                                        .max_w_full()
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(recommended.name),
                                )
                                .when(recommended.open_source, |name| {
                                    name.child(badge("Open source", Tone::Neutral, &p))
                                }),
                        )
                        .when(s.mode == UiMode::Pro, |name| {
                            name.child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(p.dim)
                                    .font_family(crate::widgets::MONO)
                                    .child(if recommended.web || id == LINUX {
                                        recommended
                                            .site
                                            .trim_start_matches("https://")
                                            .trim_end_matches('/')
                                    } else {
                                        id
                                    }),
                            )
                        }),
                )
                .child(if installed {
                    tile_state(
                        id,
                        IconName::CircleCheck,
                        p.green,
                        tr.programs_installed,
                        cx,
                    )
                } else if busy {
                    tile_state(
                        id,
                        IconName::Download,
                        p.accent,
                        tr.programs_in_progress,
                        cx,
                    )
                } else if id == LINUX {
                    tile_state(
                        id,
                        IconName::ArrowRight,
                        p.muted,
                        crate::i18n::linux::IN_THE_APP[s.language as usize],
                        cx,
                    )
                } else if recommended.web {
                    tile_state(
                        id,
                        IconName::ExternalLink,
                        p.muted,
                        tr.programs_from_site,
                        cx,
                    )
                } else {
                    check_mark(selected, &p).into_any_element()
                }),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(tr.programs_descs[index]),
        );
    if installed || busy {
        // Already there: not clickable, so no glow.
        let own = (app.programs.installed_as(id, recommended.name))
            .filter(|_| installed)
            .map(|own| (own.id.clone(), own.name.clone()));
        return content
            .when_some(own, |tile, (id, name)| with_menu(tile, &id, &name, cx))
            .rounded(px(R_TILE))
            .border_1()
            .bg(p.surface)
            .border_color(p.border)
            .into_any_element();
    }
    if id == LINUX {
        let content = content
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.navigate(Page::Linux, cx)));
        return choice_card(key, false, content, ui, cx);
    }
    if recommended.web {
        let site = recommended.site;
        let content = content.on_click(move |_: &ClickEvent, _, cx| cx.open_url(site));
        return choice_card(key, false, content, ui, cx);
    }
    let name = recommended.name;
    let content = content.on_click(
        cx.listener(move |this, _: &ClickEvent, _, cx| toggle_selected(this, id, name, cx)),
    );
    choice_card(key, selected, content, ui, cx)
}

/// Where the round mark would be, on an app that can't be picked: every tile
/// keeps the same height and the name the same width.
fn tile_state(id: &str, icon: IconName, color: Hsla, text: &'static str, cx: &App) -> AnyElement {
    div()
        .id(ElementId::Name(format!("program-state-{id}").into()))
        .role(Role::Image)
        .aria_label(text)
        .flex_shrink_0()
        .child(Icon::new(icon).size(size_px(22.)).text_color(color))
        .safe_tooltip(cx, move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(text).build(window, cx)
        })
        .into_any_element()
}

/// "Select all" for the results on show that aren't installed, or "Deselect
/// all" once they all are chosen; nothing when none can be chosen.
fn select_all_button(
    app: &AflaApp,
    found: &[Package],
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let shown = if app.programs.show_all {
        found.len()
    } else {
        found.len().min(RESULTS_SHOWN)
    };
    let choosable: Vec<(String, String)> = found[..shown]
        .iter()
        .filter(|package| !app.programs.is_installed(&package.id, &package.name))
        .map(|package| (package.id.clone(), package.name.clone()))
        .collect();
    if choosable.is_empty() {
        return None;
    }
    let all_chosen = choosable
        .iter()
        .all(|(id, _)| app.programs.selected.contains(id));
    Some(small_button(
        "programs-select-all",
        if all_chosen {
            tr.programs_deselect_all
        } else {
            tr.programs_select_all
        },
        Some(if all_chosen {
            IconName::Close
        } else {
            IconName::CheckCheck
        }),
        ButtonKind::Ghost,
        cx.listener(move |this, _: &ClickEvent, _, cx| {
            for (id, name) in &choosable {
                if all_chosen {
                    this.programs.selected.remove(id);
                } else {
                    this.programs.selected.add(id, name);
                }
            }
            cx.notify();
        }),
        ui,
        cx,
    ))
}

#[cfg(test)]
mod tests {
    use super::{HashMap, InstalledPackage, still_leaving};

    #[test]
    fn a_program_of_the_catalog_is_found_with_its_version() {
        assert!(super::same_name("7-Zip", "7-Zip 24.09 (x64)"));
        assert!(super::same_name("Visual Studio Code", "visual studio code"));
        assert!(!super::same_name("Notion", "Notion Calendar"));
        assert!(!super::same_name("()", "[]"));
    }

    #[test]
    fn an_uninstalled_program_stays_out_while_windows_still_names_it() {
        let package = |id: &str| InstalledPackage {
            name: id.into(),
            id: id.into(),
            version: String::new(),
            available: None,
            origin: afla_core::winget::Origin::Winget,
            system: false,
            publisher: String::new(),
        };
        let both = || vec![package("Uno"), package("Due")];
        let mut removed = HashMap::from([("Uno".to_string(), 3)]);
        for _ in 0..2 {
            let mut list = both();
            assert!(still_leaving(&mut list, &mut removed));
            assert_eq!(list, [package("Due")]);
        }
        // Still there: it was not uninstalled after all.
        let mut list = both();
        assert!(!still_leaving(&mut list, &mut removed));
        assert_eq!(list, both());
        // Gone at the first look: nothing more to ask.
        let mut removed = HashMap::from([("Uno".to_string(), 3)]);
        assert!(!still_leaving(&mut vec![package("Due")], &mut removed));
        assert!(removed.is_empty());
    }
}
