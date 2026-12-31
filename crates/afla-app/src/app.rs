//! Main window: the title bar (see `title_bar`), the section menu (see `menu`)
//! and the current page, with back and forward like a browser.

mod autoscroll;
mod catalog;
mod menu;
mod process_menu;
mod title_bar;
mod welcome;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

use afla_core::history::History;
use afla_core::settings::{
    ExplainLevel, GLOW_MAX, GLOW_MIN, GLOW_STEP, MenuPosition, SIDEBAR_WIDTH_MIN, SearchBarMode,
    Settings, Shortcut, SidebarMode, StartPage, TEXT_SCALE_DEFAULT, TEXT_SCALE_MAX, TEXT_SCALE_MIN,
    TEXT_SCALE_STEP,
};
use afla_core::tray::CloseDecision;
use afla_core::tweaks::TweakId;
use afla_core::window_state::WindowState;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Escape, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::{Tr, tr};
use crate::monitor::Monitor;
use crate::motion::{Motion, ease_out, reveal};
use crate::pages::{Page, Section};
use crate::processes::{ProcessesEvent, ProcessesPage};
use crate::profile::{AvatarLook, ProfileError};
use crate::search::{self, Target};
use crate::settings_store::{self, BackupFile, list_backups, settings};
use crate::theme::{PANEL_GLOW, Palette};
use crate::widgets::{
    GlowKind, Hover, HoverHost, MONO, R_CONTROL, R_PANEL, Rest, Ui, eyebrow, glow, icon_badge, id2,
    size_px,
};
use crate::{backup_page, home, optimize_page, settings_page};
pub(crate) use autoscroll::{dialog_body, scroll_area, scroll_list, wheel_scrolls};
pub(crate) use title_bar::{Question, ask, field_label, modal};
pub(crate) use title_bar::{TitlePanel, window_buttons};
use welcome::WelcomeStep;
pub(crate) use welcome::update_choices;

/// Wings, "A" and name together, on a transparent background (home page).
static HOME_LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../../assets/home-logo.png").to_vec(),
    ))
});

pub fn home_logo() -> Arc<Image> {
    HOME_LOGO.clone()
}

/// Wings and "A" only, no name: a transparent square with the drawing in its
/// middle half (home page, when the full logo would be too small).
static EMBLEM: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../../assets/icon-256.png").to_vec(),
    ))
});

pub fn emblem() -> Arc<Image> {
    EMBLEM.clone()
}

/// The emblem in one color: white for the dark themes, black for the light
/// one (the default profile picture, on the app's red). 64 px wide for the
/// title bar's small avatar, 256 px for the others (as the red logo was).
static EMBLEM_WHITE: LazyLock<Arc<Image>> = LazyLock::new(|| one_color_emblem([255, 255, 255], 64));
static EMBLEM_BLACK: LazyLock<Arc<Image>> = LazyLock::new(|| one_color_emblem([0, 0, 0], 64));
static EMBLEM_WHITE_LARGE: LazyLock<Arc<Image>> =
    LazyLock::new(|| one_color_emblem([255, 255, 255], 256));
static EMBLEM_BLACK_LARGE: LazyLock<Arc<Image>> =
    LazyLock::new(|| one_color_emblem([0, 0, 0], 256));

/// The one-color emblem for a picture `size` pixels wide.
pub fn mono_emblem(dark: bool, size: f32) -> Arc<Image> {
    match (dark, size <= 32.) {
        (true, true) => EMBLEM_WHITE.clone(),
        (false, true) => EMBLEM_BLACK.clone(),
        (true, false) => EMBLEM_WHITE_LARGE.clone(),
        (false, false) => EMBLEM_BLACK_LARGE.clone(),
    }
}

/// Repaints the emblem's drawing in `rgb`, its thin lines a little bolder,
/// and makes it `side` px wide with a smooth filter: drawn some 20 px wide,
/// the 256 px picture came out jagged. Falls back to the red emblem.
fn one_color_emblem(rgb: [u8; 3], side: u32) -> Arc<Image> {
    let repainted = image::load_from_memory(include_bytes!("../../../assets/icon-256.png"))
        .ok()
        .and_then(|picture| {
            let mut picture = picture.to_rgba8();
            for pixel in picture.pixels_mut() {
                let alpha = (f32::from(pixel.0[3]) * 1.6).min(255.) as u8;
                pixel.0 = [rgb[0], rgb[1], rgb[2], alpha];
            }
            let small = image::imageops::resize(
                &picture,
                side,
                side,
                image::imageops::FilterType::Lanczos3,
            );
            let mut png = std::io::Cursor::new(Vec::new());
            small
                .write_to(&mut png, image::ImageFormat::Png)
                .ok()
                .map(|_| png.into_inner())
        });
    match repainted {
        Some(bytes) => Arc::new(Image::from_bytes(ImageFormat::Png, bytes)),
        None => EMBLEM.clone(),
    }
}

/// Reads a development-only environment variable; always `None` in release builds.
pub fn dev_env(name: &str) -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var(name).ok()
    } else {
        None
    }
}

/// Development builds only: `AFLA_DEV_PAGE=processes` opens that page directly,
/// so screenshots can be taken without clicking.
pub fn dev_start_page() -> Option<Page> {
    let id = dev_env("AFLA_DEV_PAGE")?;
    Page::ALL.into_iter().find(|page| page.id() == id)
}

/// The page open when the app was closed, for who wants to find it again.
fn last_page(s: &Settings) -> Option<Page> {
    if s.start_page != StartPage::Last {
        return None;
    }
    let id = settings_store::last_page()?;
    Page::ALL
        .into_iter()
        .find(|page| page.id() == id && page.visible_in(s.mode))
}

pub(crate) const TITLE_BAR_HEIGHT: f32 = 40.;
/// Space between the window edges and the side menu panel.
pub(crate) const MENU_MARGIN: f32 = 10.;
/// Space between the side menu panel and the page; the resize handle lives here.
const MENU_GAP: f32 = 10.;
/// Width of the icons-only menu.
const COMPACT_WIDTH: f32 = 64.;
/// Dragging the menu edge narrower than this switches to icons only.
const SNAP_WIDTH: f32 = (COMPACT_WIDTH + SIDEBAR_WIDTH_MIN as f32) / 2.;
/// Width of the invisible strip on the left edge that opens the floating menu.
const EDGE_WIDTH: f32 = 12.;
/// How far right of the floating menu the mouse may go before it closes.
const FLOATING_SLACK: f32 = 32.;
/// Below this width, as on a screen turned upright, the window makes room: the
/// side menu shows icons only and the long tables leave out their last column.
const SLIM_WIDTH: f32 = 1000.;
/// Width of the search box in the title bar.
const SEARCH_WIDTH: f32 = 440.;
/// Width of the search panel in the middle of the window.
const SEARCH_PANEL_WIDTH: f32 = 620.;
/// Most results shown by the home page's search; fewer when they wouldn't fit
/// under the box.
const HOME_SEARCH_RESULTS: usize = 5;
/// Most results (or suggestions) shown by the centered search panel (the
/// user's request, 28/11/2026).
const CENTER_SEARCH_RESULTS: usize = 5;
/// Height of a row of search results (pixels at 100% text).
const SEARCH_ROW_HEIGHT: f32 = 46.;
/// Where the open search shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchPlace {
    /// Under the box in the title bar.
    Bar,
    /// A panel in the middle of the window.
    Center,
    /// In place of the search box in the middle of the home page.
    Home,
}

pub struct AflaApp {
    pub(crate) page: Page,
    /// Samples the system; kept alive here, read through its subscription.
    pub(crate) monitor: Entity<Monitor>,
    processes: Entity<ProcessesPage>,
    /// Receives Ctrl+K when nothing else has the keyboard.
    pub(crate) focus: FocusHandle,
    /// Clickable element under the mouse, for the red glow.
    pub(crate) hover: Hover,
    /// The floating menu is open (Floating mode only).
    floating_open: bool,
    /// Width of the window's content, from the last frame: the floating
    /// menu at the top fits its columns to it.
    pub(crate) window_width: f32,
    /// Where the floating menu is on screen, and whether the mouse has been over it.
    floating_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    floating_entered: Rc<Cell<bool>>,
    /// Section whose list is open in the top menu.
    top_open: Option<Section>,
    /// The mouse is over the open top-menu list.
    top_list_hovered: bool,
    /// The top-menu list closes shortly after the mouse left it.
    top_close_pending: bool,
    /// The next key combination pressed becomes this action's shortcut.
    pub recording_shortcut: Option<afla_core::settings::ShortcutAction>,
    /// Latest window position and size, saved shortly after it stops changing.
    window_state: Option<WindowState>,
    window_save_pending: bool,
    /// Menu width while its edge is being dragged; `COMPACT_WIDTH` means icons only.
    drag_width: Option<f32>,
    /// Width (at 100% text) that shows every name of the full side menu whole;
    /// measured each frame, used until the edge is dragged.
    menu_fit: Cell<f32>,
    /// What the full top menu has room for; measured each frame.
    top_fit: Cell<menu::TopFit>,
    /// Scroll position of the current page; reset when the page changes.
    pub(crate) page_scroll: ScrollHandle,
    /// Scroll position of the side menu's list.
    nav_scroll: ScrollHandle,
    /// Scrolling by itself after a click of the wheel button.
    autoscroll: Option<autoscroll::Autoscroll>,
    /// Panel or row that glows after a search landed on it.
    pub highlight: Option<String>,
    /// Current state of each optimization, read from Windows.
    pub(crate) tweaks: Vec<(TweakId, Result<bool, String>)>,
    /// How many times they were read: only the newest counts.
    tweak_reads: u64,
    search_open: bool,
    /// Opened from the keyboard (Ctrl + K): it then appears at once, with no
    /// motion (the design skills, 1/12/2026: keyboard actions never animate).
    search_by_keyboard: bool,
    search_input: Entity<InputState>,
    search_results: Vec<search::Entry>,
    search_selected: usize,
    search_place: SearchPlace,
    /// Where the bottom of the home page's search box is (window pixels), and how
    /// many results fit under it.
    home_search_bottom: Rc<Cell<Option<f32>>>,
    home_rows: usize,
    /// How many results the centered search panel holds (`CENTER_SEARCH_RESULTS`,
    /// fewer in a window too low for them).
    center_rows: usize,
    /// The centered search panel's height as it opened (window pixels), which
    /// places it; measured on its first frame.
    center_search_height: Rc<Cell<Option<f32>>>,
    /// Ctrl + wheel movements not yet a whole text size step.
    wheel_zoom: crate::zoom_bar::WheelZoom,
    /// At least one result fits under the home page's search box (it may be
    /// scrolled out of view at large text sizes); otherwise Ctrl+K opens the usual search.
    home_box_fits: bool,
    /// The log entry whose undo choices are open (Logs page).
    pub(crate) log_menu: Option<usize>,
    /// A delete waiting for a second click, e.g. "preset:Gaming".
    pub confirm: Option<SharedString>,
    /// "What's new" is open (whats_new.rs).
    pub(crate) show_changelog: bool,
    /// The window of an available update is open (updates.rs).
    pub(crate) show_update: bool,
    /// "Download and reinstall" (Settings, by the updates).
    pub(crate) reinstall: crate::reinstall::Reinstall,
    /// The change "What's new" shows (see whats_new.rs).
    pub(crate) whats_new_index: usize,
    /// Back and forward between pages.
    history: History<Page>,
    /// The panel open under a title-bar button.
    title_panel: Option<TitlePanel>,
    /// Where the title bar's right-click menu is open.
    title_menu: Option<Point<Pixels>>,
    /// The title bar customizer is open.
    customizing_title: bool,
    /// The profile editor is open, showing this picture.
    profile_draft: Option<AvatarLook>,
    /// The picture being dragged over the window from File Explorer.
    picture_drop: Option<std::path::PathBuf>,
    /// The editor's outline for the picture, and the picture being cut.
    pub(crate) profile_shape: afla_core::profile::AvatarShape,
    pub(crate) profile_crop: Option<crate::profile::CropDraft>,
    /// Zoom of the picture cutter, in percent more: 0 (whole) to 200 (3x).
    pub crop_zoom: Entity<SliderState>,
    /// The numbers typed next to the zoom bars (zoom_bar.rs): the picture's,
    /// the text size in Settings and in the profile menu.
    pub picture_zoom_field: Entity<InputState>,
    pub text_size_field: Entity<InputState>,
    pub menu_text_size_field: Entity<InputState>,

    /// The text size just changed (when, and which way: 1 bigger, -1
    /// smaller): a small sign shows the new size.
    zoom_toast: Option<(std::time::Instant, i8)>,
    /// The text size the sign last saw: any change, from the keys, the wheel,
    /// a slider, a field or Ctrl + Z, brings the sign up (28/11/2026).
    seen_text_scale: u16,
    /// Development builds only, AFLA_DEV_ZOOM_TOAST=1: the sign stays, for a
    /// screenshot.
    zoom_toast_held: bool,
    /// The thanks after the heart or the star.
    pub thanks: crate::thanks::Thanks,
    /// The button just pressed at the bottom of the home page, and when.
    pub(crate) corner_press: Option<(home::CornerButton, std::time::Instant)>,
    /// The menu of a right click on a part of the home page, where it was opened.
    pub(crate) home_menu: Option<(Point<Pixels>, afla_core::home::HomeSection)>,
    /// The actions menu of a process (Processes page), where it was opened.
    process_menu: Option<process_menu::ProcessMenu>,
    /// The Processes page's columns menu (right click on a title), where it was opened.
    columns_menu: Option<Point<Pixels>>,
    /// An action on a process failed for lack of administrator rights.
    admin_needed: bool,
    /// "Restart Windows Explorer" was clicked once, at this time.
    explorer_armed: Option<std::time::Instant>,
    /// A new picture was chosen: the zoom bar goes back to 0 on the next frame.
    pub(crate) crop_zoom_reset: bool,
    profile_error: Option<ProfileError>,
    profile_name: Entity<InputState>,
    /// The name field has the keyboard: it shows how many characters are left.
    name_focused: bool,
    /// How many times typing went past the longest name, and when last: the
    /// field flashes red and the counter shakes.
    name_rejects: Rc<Cell<Option<(u32, std::time::Instant)>>>,
    /// The Discord button on the home page is offering help.
    pub(crate) help_hint: bool,
    /// The help hint already showed (or was closed) since launch: once is enough.
    help_hint_shown: bool,
    /// The donation heart on the home page is asking for support (once per launch too).
    pub(crate) support_hint: bool,
    support_hint_shown: bool,
    /// Counts visits to the home page, so a timer from an earlier visit is ignored.
    home_visit: u32,
    /// What the home page's advice knows of the PC.
    pub(crate) advice: crate::advice::AdviceState,

    /// Where the home page's greeting and notifications were drawn last.
    home_measures: std::rc::Rc<home::HomeMeasures>,
    /// The first-run setup is open at this step.
    welcome: Option<WelcomeStep>,
    /// The legal notice must be accepted again (PRD Â§6.10); it stays over everything.
    pub(crate) legal_pending: bool,
    /// The legal texts, in that dialog and in Settings.
    pub(crate) docs: crate::legal::Docs,
    /// A backup was made from the first-run setup.
    pub(crate) welcome_backup_done: bool,
    /// The permission shown whole in the first-run setup, by its key.
    welcome_permission: Option<&'static str>,
    /// The setup's line for PawnIO: on, unless the user turns it off.
    welcome_pawnio: bool,
    /// The last step change went forward (the new step slides in from the right).
    welcome_forward: bool,
    /// Where the first-run setup's step is scrolled to; each step starts at the top.
    welcome_scroll: ScrollHandle,
    /// The part of Settings on show.
    pub(crate) settings_tab: settings_page::SettingsTab,
    /// The name of the next export.
    pub preset_name: Entity<InputState>,
    /// An export that was opened, waiting for what to take.
    pub(crate) incoming: Option<crate::transfer::Incoming>,
    /// The installer left a file to import: it opens once the first run is over.
    import_waiting: bool,
    /// The options of the open page, over it.
    pub(crate) page_options: Option<crate::page_options::PageOptions>,
    pub(crate) options_scroll: ScrollHandle,
    /// The Backup page: a backup being renamed, or the first one waiting for
    /// the typed word that deletes it; the field both use.
    pub(crate) backup_edit: Option<crate::backup_page::BackupEdit>,
    /// The first change to Windows waits for an answer to "make a backup first?"
    /// (the optimization and the state it is being switched to).
    pub(crate) backup_offer: Option<(TweakId, bool)>,
    /// Backup page: Windows' restore point, the drivers' copy, the way back.
    pub(crate) system_backup: crate::system_backup::SystemBackup,
    /// The Optimization page: its dialogs and what it remembers while the app runs.
    pub(crate) optimize: crate::optimize_page::OptimizeState,
    /// The Hardware page: the monitors and their refresh rate.
    pub(crate) hardware: crate::hardware_page::HardwareState,
    pub(crate) drivers: crate::drivers_page::DriversState,
    /// The protected copy (Settings › Permissions): None when this PC or this
    /// copy of the app can't use it (or not checked yet), else whether it is on.
    pub(crate) protected: Option<bool>,
    /// Waiting for Windows' answer to turning it on or off.
    pub(crate) protected_busy: bool,
    pub backup_input: Entity<InputState>,
    /// The search box of the Processes page.
    pub process_query: Entity<InputState>,
    /// The Programs page: search, installed programs, selection, icons.
    pub(crate) programs: crate::programs_page::Programs,
    /// The Cleanup page: last scan and whether it is busy (PRD Â§6.3).
    pub(crate) cleanup: crate::cleanup_page::Cleanup,
    /// The search box of the Programs page.
    pub program_query: Entity<InputState>,
    /// Programs âº Installed: the search among the installed programs (28/11/2026).
    pub installed_query: Entity<InputState>,
    /// Programs âº Startup: the search among the startup entries (PRD Â§6.4).
    pub startup_query: Entity<InputState>,
    /// The Services page and its search box.
    pub(crate) services: crate::services_page::ServicesState,
    pub(crate) tasks: crate::tasks_page::TasksState,
    pub(crate) look: crate::personalize_page::LookState,
    pub(crate) diagnostics: crate::diagnostics_page::DiagnosticsState,
    pub(crate) diagnostics_fields: crate::diagnostics_page::DiagnosticsFields,
    pub(crate) power: crate::power_page::PowerState,
    pub(crate) power_fields: crate::power_page::PowerFields,
    pub(crate) task_query: Entity<InputState>,
    pub(crate) repairs: crate::repairs_page::RepairsState,
    pub(crate) storage: crate::storage_page::StorageState,
    pub(crate) disk_test: crate::disk_test_page::DiskTestState,
    pub(crate) input: crate::input_page::InputState,
    pub(crate) network: crate::network_page::NetworkState,
    pub(crate) wear: crate::disk_wear::WearState,
    pub(crate) ram: crate::ram_chip::RamState,
    pub(crate) monitor_rows: crate::monitor_page::RowPlaces,
    pub(crate) linux: crate::linux_page::LinuxState,
    pub(crate) service_query: Entity<InputState>,
    /// "Automatic updates" while it is open (schedule.rs).
    pub(crate) sched_panel: Option<crate::schedule::SchedDraft>,
    /// The download speed limit as the user is setting it.
    pub(crate) speed_draft: afla_core::schedule::SpeedLimit,
    /// The fields typed in "Automatic updates" and "Laterâ¦" (sched_fields.rs).
    pub(crate) sched_fields: crate::sched_fields::SchedFields,
    /// Live monitor: the minutes of a measurement as long as the user wants.
    pub(crate) monitor_length: Entity<InputState>,
    /// "Start with Windows" as last written to the Run key (schedule.rs).
    synced_startup: Option<(bool, bool)>,
    /// The search box of the Logs page.
    pub log_query: Entity<InputState>,
    /// The text size slider in Settings.
    pub text_slider: Entity<SliderState>,
    /// The same, in the profile menu.
    pub zoom_slider: Entity<SliderState>,
    /// A text size slider is being dragged: the app follows it live.
    pub text_drag: Option<TextDrag>,
    /// The glow slider in Settings, the number typed next to it, and the glow
    /// it started from while it is dragged.
    pub glow_slider: Entity<SliderState>,
    pub glow_field: Entity<InputState>,
    glow_drag: Option<u16>,
    /// The color picker and the questions of Settings.
    pub settings_state: crate::settings_sections::SettingsState,
    /// The explanation level's slider in Settings: 0, 1 or 2.
    pub explain_slider: Entity<SliderState>,
    /// The level that slider was last set to.
    explained: ExplainLevel,
    pub backups: Vec<BackupFile>,
    /// The hidden design catalog (catalog.rs), drawn in place of the page while open.
    catalog: catalog::Catalog,
    _subscriptions: Vec<Subscription>,
}

impl crate::legal::DocsHost for AflaApp {
    fn docs_mut(&mut self) -> &mut crate::legal::Docs {
        &mut self.docs
    }
}

impl HoverHost for AflaApp {
    fn hover_mut(&mut self) -> &mut Hover {
        &mut self.hover
    }
}

fn read_tweaks() -> Vec<(TweakId, Result<bool, String>)> {
    // Development builds only: AFLA_DEV_TWEAKS_OFF=<key,key...|all> shows those
    // optimizations as off, for screenshots. Nothing in Windows changes, and the
    // sliders can't be switched while it is set.
    let shown_off = dev_env("AFLA_DEV_TWEAKS_OFF");
    TweakId::ALL
        .into_iter()
        .filter(|id| afla_system::tweaks::on_this_pc(*id))
        .map(|id| {
            let off = shown_off
                .as_deref()
                .is_some_and(|keys| keys == "all" || keys.split(',').any(|key| key == id.key()));
            let state = if off {
                Ok(false)
            } else {
                afla_system::tweaks::is_applied(id)
            };
            (id, state)
        })
        .collect()
}

/// Those the resident is still switching show as the user wants them, on
/// every page.
fn as_wanted(
    mut tweaks: Vec<(TweakId, Result<bool, String>)>,
    cx: &App,
) -> Vec<(TweakId, Result<bool, String>)> {
    for (id, state) in &mut tweaks {
        if let Some(wanted) = settings_store::admin_wanted(cx, *id) {
            *state = Ok(wanted);
        }
    }
    tweaks
}

/// Whether the window position is saved and restored. Screenshot runs and
/// runs placed on a given screen (development only) leave it alone unless
/// AFLA_DEV_SAVE_WINDOW is set.
pub fn remembers_window() -> bool {
    (dev_start_page().is_none() && dev_env("AFLA_DEV_DISPLAY").is_none())
        || dev_env("AFLA_DEV_SAVE_WINDOW").is_some()
}

/// The window's position and size as saved on disk (logical pixels); none in
/// full screen.
pub fn window_state_of(window: &Window) -> Option<WindowState> {
    let (bounds, maximized) = match window.window_bounds() {
        WindowBounds::Windowed(bounds) => (bounds, false),
        WindowBounds::Maximized(bounds) => (bounds, true),
        // The place from before the full screen is already saved.
        WindowBounds::Fullscreen(_) => return None,
    };
    WindowState {
        x: f32::from(bounds.origin.x),
        y: f32::from(bounds.origin.y),
        width: f32::from(bounds.size.width),
        height: f32::from(bounds.size.height),
        maximized,
    }
    .sanitized()
}

/// What the main window does before it goes, on its own thread: a monitor
/// mode on trial and not kept goes back (a task could die at quit), then the
/// window's place is saved, for the mode that stays.
fn before_close(window: &Window) {
    afla_system::display::revert_untried();
    if let Some(state) = window_state_of(window)
        && remembers_window()
    {
        settings_store::save_window_state(&state);
    }
}

/// What the window's X does now.
fn close_decision(cx: &App) -> CloseDecision {
    let now = settings(cx);
    // Development builds only: AFLA_DEV_STAYS=1 acts as if the icon was there.
    let ready = crate::resident_link::resident_ready(cx) || dev_env("AFLA_DEV_STAYS").is_some();
    afla_core::tray::close_decision(now.close_action, ready, now.tray_hint_shown)
}

/// Whether the window's X leaves the app next to the clock.
pub fn stays_behind(cx: &App) -> bool {
    close_decision(cx) != CloseDecision::ExitAll
}

/// The first time, a notice says where the app has gone.
fn tray_hint(show_hint: bool, cx: &mut App) {
    if show_hint {
        settings_store::save_view(cx, |s| s.tray_hint_shown = true);
        crate::notifications::report_tray_hint(cx);
    }
}

/// The window is closing: the resident stays or ends, as the "When you close
/// the window" setting says.
fn leave(window: &Window, cx: &mut App) {
    let decision = close_decision(cx);
    before_close(window);
    match decision {
        CloseDecision::KeepResident { show_hint } => tray_hint(show_hint, cx),
        CloseDecision::ExitAll => {
            // The resident's exit comes back to this window as an
            // exit request: closing already, it is ignored.
            cx.set_global(crate::tray_requests::Closing(true));
            crate::resident_link::exit_everything();
        }
    }
}

/// What the main window does with a request from the icon.
#[derive(Debug, PartialEq)]
enum AskStep {
    /// Comes forward, on the page when one is given.
    Show(Option<Page>),
    /// The app ends.
    Quit,
    /// Nothing: the window is closing already.
    Ignore,
}

fn on_ask(ask: crate::tray_requests::Ask, closing: bool) -> AskStep {
    use crate::tray_requests::Ask;
    match ask {
        Ask::Show { page } => AskStep::Show(page),
        Ask::Exit if closing => AskStep::Ignore,
        Ask::Exit => AskStep::Quit,
    }
}

#[cfg(test)]
mod ask_tests {
    use super::{AskStep, on_ask};
    use crate::pages::Page;
    use crate::tray_requests::Ask;

    #[test]
    fn an_exit_while_the_window_closes_changes_nothing() {
        assert_eq!(on_ask(Ask::Exit, false), AskStep::Quit);
        assert_eq!(on_ask(Ask::Exit, true), AskStep::Ignore);
        let settings = Some(Page::Settings);
        assert_eq!(
            on_ask(Ask::Show { page: settings }, true),
            AskStep::Show(settings)
        );
        assert_eq!(on_ask(Ask::Show { page: None }, false), AskStep::Show(None));
    }
}

impl AflaApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.set_global(crate::switch::Switches::from_dev());
        autoscroll::host(window, cx);
        let handle = crate::tray_menu::hwnd(window);
        let monitor = cx.new(|cx| {
            let mut monitor = Monitor::new(handle, cx);
            match dev_env("AFLA_DEV_MEASURE") {
                Some(what) => crate::app_measure::made_up(&mut monitor, &what),
                None => monitor.arm(cx),
            }
            monitor
        });
        let processes = cx.new(|cx| ProcessesPage::new(window, cx));
        let processes_subscription = cx.subscribe(
            &processes,
            |this: &mut Self, _, event: &ProcessesEvent, cx| this.on_processes_event(event, cx),
        );
        let tr = tr(cx);
        // Typing stops at the longest name allowed; the field shows how many
        // characters are left, so it redraws on every change. Each attempt to
        // go past the limit is counted, and the counter shakes.
        let name_rejects = Rc::new(Cell::new(None));
        let profile_name = cx.new(|cx| {
            let rejects = name_rejects.clone();
            InputState::new(window, cx)
                .placeholder(tr.profile_name_placeholder)
                .validate(move |text, cx| {
                    let fits = text.chars().count() <= afla_core::profile::NAME_MAX_CHARS;
                    if !fits {
                        let count = rejects.get().map_or(0, |(count, _)| count);
                        rejects.set(Some((count + 1, std::time::Instant::now())));
                        cx.refresh_windows();
                        // With the animations off the flash is drawn without
                        // fading: one more redraw takes it away.
                        cx.spawn(async move |cx| {
                            cx.background_executor()
                                .timer(crate::app::title_bar::NAME_FLASH)
                                .await;
                            cx.update(|cx| cx.refresh_windows());
                        })
                        .detach();
                    }
                    fits
                })
        });
        let profile_subscription = cx.subscribe_in(
            &profile_name,
            window,
            |this: &mut Self, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => cx.notify(),
                // "User" in grey until the field is clicked, then it is empty.
                InputEvent::Focus | InputEvent::Blur => {
                    let focused = matches!(event, InputEvent::Focus);
                    this.name_focused = focused;
                    let placeholder = if focused {
                        ""
                    } else {
                        crate::i18n::tr(cx).profile_name_placeholder
                    };
                    this.profile_name.update(cx, |input, cx| {
                        input.set_placeholder(placeholder, window, cx)
                    });
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    if this.welcome.is_some() {
                        this.welcome_next(window, cx);
                    } else {
                        this.save_profile(window, cx);
                    }
                }
            },
        );
        let preset_name = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::i18n::transfer::NAME[tr.at()])
        });
        // The Logs page's search: the list follows every key typed.
        let log_query =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr.logs_search_placeholder));
        let log_query_subscription =
            cx.subscribe(&log_query, |_: &mut Self, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            });
        let backup_input = cx.new(|cx| InputState::new(window, cx));
        // Enter in it saves the name, or deletes the first backup once the word is right.
        let backup_input_subscription = cx.subscribe_in(
            &backup_input,
            window,
            |this: &mut Self, _, event: &InputEvent, window, cx| {
                match event {
                    InputEvent::PressEnter { .. } => crate::backup_page::submit(this, window, cx),
                    // The page reads what is typed ("confermo" lights up the delete).
                    InputEvent::Change => cx.notify(),
                    _ => {}
                }
            },
        );
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr.search_placeholder));
        // The Processes page's own search: the list follows every key typed.
        // Development builds only: AFLA_DEV_PROCESS_SEARCH=<text> fills it, for screenshots.
        let dev_query = dev_env("AFLA_DEV_PROCESS_SEARCH").unwrap_or_default();
        let process_query = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr.process_search_placeholder)
                .default_value(dev_query.clone())
        });
        if !dev_query.is_empty() {
            processes.update(cx, |page, cx| page.set_query(&dev_query, cx));
        }
        let process_query_subscription = cx.subscribe(
            &process_query,
            |this: &mut Self, input, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    let query = input.read(cx).value().to_string();
                    this.processes
                        .update(cx, |page, cx| page.set_query(&query, cx));
                    cx.notify();
                }
            },
        );

        // The Programs page's search: WinGet is asked a moment after the last key, or on Enter.
        // Development builds only: AFLA_DEV_PROGRAM_SEARCH=<text> fills it (and searches).
        let program_query = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr.program_search_placeholder)
                .default_value(dev_env("AFLA_DEV_PROGRAM_SEARCH").unwrap_or_default())
        });
        let program_query_subscription = cx.subscribe(
            &program_query,
            |this: &mut Self, input, event: &InputEvent, cx| {
                let now = match event {
                    InputEvent::Change => false,
                    InputEvent::PressEnter { .. } => true,
                    _ => return,
                };
                let text = input.read(cx).value().to_string();
                crate::programs_page::search(this, text, now, cx);
            },
        );

        // The installed programs filter as the user types.
        let installed_query =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr.programs_search_installed));
        let (diagnostics_fields, diagnostics_subscriptions) =
            crate::diagnostics_page::DiagnosticsFields::new(window, cx);
        let (power_fields, power_subscriptions) = crate::power_page::PowerFields::new(window, cx);
        let task_search = crate::i18n::tasks::SEARCH[crate::i18n::at(cx)];
        let task_query = cx.new(|cx| InputState::new(window, cx).placeholder(task_search));
        let task_query_subscription =
            cx.subscribe(&task_query, |_: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
        let services_texts = &crate::i18n::tools::tools(cx).services;
        let service_query =
            cx.new(|cx| InputState::new(window, cx).placeholder(services_texts.search));
        let service_query_subscription =
            cx.subscribe(&service_query, |_: &mut Self, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            });
        let startup_query = cx.new(|cx| InputState::new(window, cx).placeholder(tr.startup_search));
        let startup_query_subscription =
            cx.subscribe(&startup_query, |_: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
        let installed_query_subscription = cx.subscribe(
            &installed_query,
            |_: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        );

        let monitor_subscription = cx.observe(&monitor, |this: &mut Self, monitor, cx| {
            let data = {
                let monitor = monitor.read(cx);
                monitor
                    .latest
                    .as_ref()
                    .filter(|_| monitor.new_processes)
                    .map(|snapshot| (snapshot.processes.clone(), monitor.exe.clone()))
            };
            if let Some((rows, exe)) = data {
                // Development builds only: AFLA_DEV_PROCESS_MENU=<name> opens that
                // process's actions menu once, for screenshots without clicking
                // (with AFLA_DEV_PROCESS_GROUP=1, the menu of its app's row).
                static DEV_MENU_SHOWN: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                if let Some(name) = dev_env("AFLA_DEV_PROCESS_MENU")
                    && let Some(process) = rows
                        .iter()
                        .find(|process| process.name.eq_ignore_ascii_case(&name))
                        .cloned()
                    && !DEV_MENU_SHOWN.swap(true, std::sync::atomic::Ordering::Relaxed)
                {
                    let group = dev_env("AFLA_DEV_PROCESS_GROUP").map(|_| {
                        rows.iter()
                            .filter(|other| other.name.eq_ignore_ascii_case(&name))
                            .count()
                    });
                    this.process_menu = Some(process_menu::ProcessMenu {
                        process,
                        group,
                        position: point(px(700.), px(260.)),
                        armed: None,
                        shortcuts: None,
                    });
                    this.check_process_shortcuts(cx);
                }
                this.processes
                    .update(cx, |page, cx| page.set_data(rows, exe, cx));
            }
            // Pages that show the optimizations follow changes made outside the app too.
            if matches!(this.page, Page::Dashboard | Page::Optimize) {
                this.read_again(false, cx);
            }
            cx.notify();
        });
        // Once per launch: little free space on the Windows drive is worth a notification.
        let disks = cx
            .background_executor()
            .spawn(async { afla_system::disks() });
        cx.spawn(async move |_, cx| {
            let snapshot = afla_core::SystemSnapshot {
                disks: disks.await,
                ..Default::default()
            };
            let low =
                afla_core::health::Health::of(&snapshot) == afla_core::health::Health::LowDiskSpace;
            if let Some(disk) = snapshot.system_disk().filter(|_| low) {
                let drive = disk.mount.trim_end_matches('\\').to_string();
                let free = disk.available_bytes;
                cx.update(|cx| crate::notifications::report_low_disk(cx, drive, free));
            }
        })
        .detach();
        // Remember where the window is and how big, to reopen it the same way.
        let bounds_subscription = cx
            .observe_window_bounds(window, |this: &mut Self, window, cx| {
                this.window_changed(window, cx)
            });
        // The window's X: the window always closes, and its process ends with
        // it; the resident with the icon stays behind or ends too, as the
        // "When you close the window" setting says.
        let app = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            let may = app.update(cx, |this, cx| {
                !this.hide(window, cx) && crate::settings_sections::may_close(this, cx)
            });
            if may.is_ok_and(|may| !may) {
                return false;
            }
            leave(window, cx);
            true
        });
        // What the icon asks of this window: come forward, or end the app.
        let ask_subscription = cx.observe_global_in::<crate::tray_requests::WindowAsk>(
            window,
            |this: &mut Self, window, cx| {
                let Some(ask) = crate::tray_requests::take(cx) else {
                    return;
                };
                let closing = cx
                    .try_global::<crate::tray_requests::Closing>()
                    .is_some_and(|closing| closing.0);
                match on_ask(ask, closing) {
                    AskStep::Show(page) => {
                        if let Some(handle) = crate::tray_menu::hwnd(window) {
                            afla_system::desktop::show(handle, true);
                            window.refresh();
                        }
                        // Never activate_window: GPUI's call can't restore a
                        // minimized window nor pass Windows' focus rules.
                        if !afla_system::tray::bring_forward(std::process::id()) {
                            window.request_attention();
                        }
                        if let Some(page) = page
                            && this.welcome.is_none()
                            && !this.legal_pending
                        {
                            this.navigate(page, cx);
                        }
                    }
                    AskStep::Quit => {
                        before_close(window);
                        cx.quit();
                    }
                    AskStep::Ignore => {}
                }
            },
        );
        settings_store::restore_colors();
        // The app can also end without the window closing first (a button
        // that quits, a relaunch, Windows signing out): the mode on trial goes
        // back then too. After a close it finds nothing left to put back.
        cx.on_app_quit(|_, _| {
            afla_system::display::revert_untried();
            async {}
        })
        .detach();
        let search_subscription = cx.subscribe_in(
            &search_input,
            window,
            |this: &mut Self, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.search_changed(cx),
                InputEvent::PressEnter { .. } => this.choose(this.search_selected, window, cx),
                _ => {}
            },
        );

        let text_scale = f32::from(settings(cx).text_scale);
        let text_slider = cx.new(|_| {
            SliderState::new()
                .min(f32::from(TEXT_SCALE_MIN))
                .max(f32::from(TEXT_SCALE_MAX))
                .step(f32::from(TEXT_SCALE_STEP))
                .default_value(text_scale)
        });
        let zoom_slider = cx.new(|_| {
            SliderState::new()
                .min(f32::from(TEXT_SCALE_MIN))
                .max(f32::from(TEXT_SCALE_MAX))
                .step(f32::from(TEXT_SCALE_STEP))
                .default_value(text_scale)
        });
        // While dragged, the whole app takes the new size at once (not saved yet);
        // the release saves it, once, so Ctrl+Z and the log see one change.
        let on_text_slider = |from_menu: bool| {
            move |this: &mut Self,
                  _: Entity<SliderState>,
                  event: &SliderEvent,
                  cx: &mut Context<Self>| {
                let percent =
                    |value: &gpui_kit::component::slider::SliderValue| value.end().round() as u16;
                match event {
                    SliderEvent::Change(value) => {
                        let start = this
                            .text_drag
                            .map_or(settings(cx).text_scale, |drag| drag.start);
                        this.text_drag = Some(TextDrag { start, from_menu });
                        settings_store::preview_text_scale(cx, percent(value));
                        cx.notify();
                    }
                    SliderEvent::Release(value) => {
                        if let Some(drag) = this.text_drag.take() {
                            settings_store::preview_text_scale(cx, drag.start);
                        }
                        settings_store::update(cx, |s| s.text_scale = percent(value));
                        cx.notify();
                    }
                }
            }
        };
        let text_subscription = cx.subscribe(&text_slider, on_text_slider(false));
        // The glow follows its slider while dragged; the release saves it, once.
        let glow = settings(cx).glow;
        let glow_slider = cx.new(|_| {
            SliderState::new()
                .min(f32::from(GLOW_MIN))
                .max(f32::from(GLOW_MAX))
                .step(f32::from(GLOW_STEP))
                .default_value(f32::from(glow))
        });
        let glow_subscription = cx.subscribe(
            &glow_slider,
            |this: &mut Self,
             _: Entity<SliderState>,
             event: &SliderEvent,
             cx: &mut Context<Self>| {
                match event {
                    SliderEvent::Change(value) => {
                        this.glow_drag.get_or_insert(settings(cx).glow);
                        settings_store::preview_glow(cx, value.end().round() as u16);
                    }
                    SliderEvent::Release(value) => {
                        if let Some(start) = this.glow_drag.take() {
                            settings_store::preview_glow(cx, start);
                        }
                        settings_store::update(cx, |s| s.glow = value.end().round() as u16);
                    }
                }
                cx.notify();
            },
        );
        let explained = settings(cx).explain;
        let explain_slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(2.)
                .step(1.)
                .default_value(explained as u8 as f32)
        });
        // Saved on release, so a drag is one change for Ctrl+Z and the log.
        let explain_subscription =
            cx.subscribe(&explain_slider, |_, _, event: &SliderEvent, cx| {
                if let SliderEvent::Release(value) = event {
                    let at = value.end().round().clamp(0., 2.) as usize;
                    settings_store::update(cx, |s| s.explain = ExplainLevel::ALL[at]);
                }
                cx.notify();
            });
        // The picture's zoom in percent more: 0 (whole) to 200 (three times).
        let crop_zoom = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(200.)
                .step(1.)
                .default_value(0.)
        });
        let crop_subscription =
            cx.subscribe(&crop_zoom, |this: &mut Self, _, event: &SliderEvent, cx| {
                let value = match event {
                    SliderEvent::Change(value) | SliderEvent::Release(value) => value.end(),
                };
                this.set_crop_zoom(value);
                cx.notify();
            });
        let zoom_subscription = cx.subscribe(&zoom_slider, on_text_slider(true));
        // The numbers typed next to the zoom bars count on Enter or when the
        // field is left.
        let scale = settings(cx).text_scale;
        let picture_zoom_field = cx.new(|cx| crate::zoom_bar::new_field(window, cx, 0));
        let text_size_field = cx.new(|cx| crate::zoom_bar::new_field(window, cx, scale));
        let menu_text_size_field = cx.new(|cx| crate::zoom_bar::new_field(window, cx, scale));
        let glow_field = cx.new(|cx| crate::zoom_bar::new_field(window, cx, glow));
        let typed = |zoom: fn(&'static Tr) -> crate::zoom_bar::Zoom| {
            move |this: &mut Self,
                  field: &Entity<InputState>,
                  event: &InputEvent,
                  window: &mut Window,
                  cx: &mut Context<Self>| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    let zoom = zoom(crate::i18n::tr(cx));
                    crate::zoom_bar::apply_typed(this, zoom, field, window, cx);
                }
            }
        };
        let (monitor_length, monitor_length_subscription) =
            crate::monitor_page::length_field(window, cx);
        let (sched_fields, sched_subscriptions) = crate::sched_fields::SchedFields::new(window, cx);
        let (catalog, catalog_subscriptions) = catalog::Catalog::new(window, cx);
        let field_subscriptions = [
            cx.subscribe_in(&picture_zoom_field, window, typed(crate::zoom_bar::picture)),
            cx.subscribe_in(
                &text_size_field,
                window,
                typed(|tr| crate::zoom_bar::text_size("settings-text-size", tr)),
            ),
            cx.subscribe_in(
                &menu_text_size_field,
                window,
                typed(|tr| crate::zoom_bar::text_size("menu-text-size", tr)),
            ),
            cx.subscribe_in(&glow_field, window, typed(crate::zoom_bar::glow)),
        ];

        let focus = cx.focus_handle();
        window.focus(&focus, cx);

        let page = dev_start_page()
            .or_else(|| last_page(&settings(cx)))
            .unwrap_or(Page::Dashboard);
        let settings_state = crate::settings_sections::SettingsState::new();
        let mut app = Self {
            page,
            monitor,
            processes,
            focus,
            // Development builds only, for screenshots without touching the mouse.
            hover: Hover::new(dev_env("AFLA_DEV_HOVER").map(SharedString::from)),
            floating_open: dev_env("AFLA_DEV_MENU_OPEN").is_some(),
            window_width: 1280.,
            floating_bounds: Rc::new(Cell::new(None)),
            floating_entered: Rc::new(Cell::new(false)),
            // Development builds only: AFLA_DEV_TOP_OPEN=<section id> opens a top-menu list.
            top_open: dev_env("AFLA_DEV_TOP_OPEN")
                .and_then(|id| Section::ALL.into_iter().find(|section| section.id() == id)),
            top_list_hovered: false,
            top_close_pending: false,
            recording_shortcut: None,
            window_state: None,
            window_save_pending: false,
            drag_width: None,
            menu_fit: Cell::new(afla_core::settings::SIDEBAR_WIDTH_DEFAULT as f32),
            top_fit: Cell::default(),
            page_scroll: ScrollHandle::new(),
            nav_scroll: ScrollHandle::new(),
            autoscroll: None,
            highlight: None,
            tweaks: read_tweaks(),
            tweak_reads: 0,
            search_open: false,
            search_by_keyboard: false,
            search_input,
            search_results: Vec::new(),
            search_selected: 0,
            search_place: SearchPlace::Bar,
            home_search_bottom: Rc::new(Cell::new(None)),
            home_rows: HOME_SEARCH_RESULTS,
            center_rows: CENTER_SEARCH_RESULTS,
            center_search_height: Rc::new(Cell::new(None)),
            wheel_zoom: Default::default(),
            home_box_fits: true,
            log_menu: None,
            confirm: None,
            // Development builds only: AFLA_DEV_CHANGELOG=1 opens "All updates".
            show_changelog: dev_env("AFLA_DEV_CHANGELOG").is_some(),
            show_update: dev_env("AFLA_DEV_UPDATE_OPEN").is_some(),
            reinstall: Default::default(),
            whats_new_index: 0,
            history: History::new(),
            // Development builds only: AFLA_DEV_PANEL=notifications|downloads|profile.
            title_panel: match dev_env("AFLA_DEV_PANEL").as_deref() {
                Some("notifications") => Some(TitlePanel::Notifications),
                Some("downloads") => Some(TitlePanel::Downloads),
                Some("profile") => Some(TitlePanel::Profile),
                _ => None,
            },
            // Development builds only: AFLA_DEV_TITLE_MENU=1 opens the right-click menu.
            title_menu: dev_env("AFLA_DEV_TITLE_MENU").map(|_| point(px(420.), px(24.))),
            customizing_title: dev_env("AFLA_DEV_CUSTOMIZE").is_some(),
            profile_draft: None,
            picture_drop: None,
            profile_shape: crate::profile::profile(cx).shape,
            profile_crop: None,
            crop_zoom,
            crop_zoom_reset: false,
            picture_zoom_field,
            text_size_field,
            menu_text_size_field,

            zoom_toast: dev_env("AFLA_DEV_ZOOM_TOAST").map(|_| (std::time::Instant::now(), 1)),
            seen_text_scale: settings(cx).text_scale,
            zoom_toast_held: dev_env("AFLA_DEV_ZOOM_TOAST").is_some(),
            thanks: Default::default(),
            process_menu: None,
            columns_menu: None,
            admin_needed: false,
            explorer_armed: None,
            profile_error: None,
            profile_name,
            name_focused: false,
            name_rejects,
            // Development builds only: AFLA_DEV_HELP_HINT=1 shows the help hint at once.
            help_hint: dev_env("AFLA_DEV_HELP_HINT").is_some(),
            help_hint_shown: false,
            support_hint: dev_env("AFLA_DEV_SUPPORT_HINT").is_some(),
            support_hint_shown: false,
            home_visit: 0,
            advice: crate::advice::AdviceState::default(),

            home_measures: Default::default(),
            corner_press: None,
            home_menu: dev_env("AFLA_DEV_HOME_MENU").map(|_| {
                (
                    point(px(420.), px(120.)),
                    afla_core::home::HomeSection::Downloads,
                )
            }),
            welcome: None,
            legal_pending: crate::legal::needs_acceptance(),
            docs: crate::legal::Docs::default(),
            welcome_backup_done: false,
            welcome_permission: None,
            welcome_pawnio: true,
            welcome_forward: true,
            welcome_scroll: ScrollHandle::new(),
            // Development builds only: AFLA_DEV_SETTINGS_TAB=<tab id>.
            settings_tab: dev_env("AFLA_DEV_SETTINGS_TAB")
                .and_then(|id| settings_page::SettingsTab::from_id(&id))
                .unwrap_or_default(),
            preset_name,
            incoming: None,
            import_waiting: crate::transfer::is_waiting(),
            // Development builds only: AFLA_DEV_OPTIONS=<page id>.
            page_options: dev_env("AFLA_DEV_OPTIONS")
                .and_then(|id| crate::page_options::PageOptions::from_id(&id)),
            options_scroll: ScrollHandle::new(),
            backup_edit: None,
            backup_offer: None,
            system_backup: Default::default(),
            optimize: Default::default(),
            hardware: {
                let mut state = crate::hardware_page::HardwareState::default();
                state.refresh();
                state
            },
            protected: None,
            protected_busy: false,
            backup_input,
            log_query,
            process_query,
            programs: crate::programs_page::Programs::new(),
            cleanup: Default::default(),
            program_query,
            installed_query,
            startup_query,
            services: Default::default(),
            tasks: Default::default(),
            look: Default::default(),
            diagnostics: Default::default(),
            diagnostics_fields,
            power: Default::default(),
            power_fields,
            task_query,
            repairs: Default::default(),
            storage: Default::default(),
            disk_test: Default::default(),
            input: Default::default(),
            network: Default::default(),
            wear: Default::default(),
            ram: crate::ram_chip::RamState::new(),
            monitor_rows: Default::default(),
            linux: Default::default(),
            drivers: Default::default(),
            service_query,
            sched_panel: None,
            speed_draft: crate::schedule::file(cx).speed,
            sched_fields,
            monitor_length,
            synced_startup: None,
            text_slider,
            zoom_slider,
            text_drag: None,
            glow_slider,
            glow_field,
            glow_drag: None,
            settings_state,
            explain_slider,
            explained,
            backups: list_backups(),
            catalog,
            _subscriptions: vec![
                // The resident answered, or was asked: every page shows it.
                cx.observe_global::<settings_store::AdminPending>(|this, cx| {
                    this.read_again(false, cx);
                }),
                ask_subscription,
                monitor_subscription,
                monitor_length_subscription,
                search_subscription,
                bounds_subscription,
                text_subscription,
                zoom_subscription,
                glow_subscription,
                explain_subscription,
                crop_subscription,
                profile_subscription,
                processes_subscription,
                process_query_subscription,
                program_query_subscription,
                installed_query_subscription,
                startup_query_subscription,
                service_query_subscription,
                task_query_subscription,
                backup_input_subscription,
                log_query_subscription,
            ]
            .into_iter()
            .chain(field_subscriptions)
            .chain(sched_subscriptions)
            .chain(power_subscriptions)
            .chain(diagnostics_subscriptions)
            .chain(catalog_subscriptions)
            .collect(),
        };
        crate::ahead::start(cx);
        // Development builds only: AFLA_DEV_COLUMNS_MENU=1 opens the Processes
        // columns menu, AFLA_DEV_ADMIN_HINT=1 shows the administrator callout.
        if dev_env("AFLA_DEV_COLUMNS_MENU").is_some() {
            app.columns_menu = Some(point(px(700.), px(250.)));
        }
        app.admin_needed = dev_env("AFLA_DEV_ADMIN_HINT").is_some();
        crate::transfer::dev_incoming(&mut app, cx);
        // Development builds only: AFLA_DEV_DETAILS=<switch> opens its details.
        if let Some(key) = dev_env("AFLA_DEV_DETAILS") {
            crate::personalize_page::dev_details(&key, cx);
        }
        // Development builds only: AFLA_DEV_LOOK_LARGE=1 opens the pictures of
        // Personalization over the page, =window in their own window.
        match dev_env("AFLA_DEV_LOOK_LARGE").as_deref() {
            Some("window") => crate::personalize_page::open_window(&mut app, window, cx),
            Some(_) => app.look.large = true,
            None => {}
        }
        // Development builds only: AFLA_DEV_BACKUP_OFFER=1 shows "a backup first?".
        if dev_env("AFLA_DEV_BACKUP_OFFER").is_some() {
            app.backup_offer = Some((TweakId::GameDvr, true));
        }
        // Development builds only: AFLA_DEV_BACKUP_DELETE_FIRST=1 opens the box that
        // deletes the first backup (with the word typed, when it has a value other than 1).
        if let Some(word) = dev_env("AFLA_DEV_BACKUP_DELETE_FIRST")
            && let Some(first) = app.backups.iter().find(|backup| backup.first)
        {
            app.backup_edit = Some(crate::backup_page::BackupEdit::DeleteFirst(
                first.path.clone(),
            ));
            if word != "1" {
                app.backup_input
                    .update(cx, |input, cx| input.set_value(word, window, cx));
            }
        }
        // Development builds only: AFLA_DEV_PROFILE_EDITOR=1 opens the profile
        // editor; =cut also cuts the saved picture, as one chosen now.
        if let Some(mode) = dev_env("AFLA_DEV_PROFILE_EDITOR") {
            let look = AvatarLook::of(&crate::profile::profile(cx).avatar);
            app.profile_crop = match &look {
                AvatarLook::Image(path) if mode == "cut" => {
                    crate::profile::CropDraft::of(path, true)
                }
                _ => None,
            };
            app.profile_draft = Some(look);
        }
        // Development builds only: AFLA_DEV_SCROLL=<n> scrolls the first page to its block n.
        if let Some(block) = dev_env("AFLA_DEV_SCROLL").and_then(|block| block.parse().ok()) {
            app.page_scroll.scroll_to_top_of_item(block);
        }
        // Development builds only: AFLA_DEV_SCROLL_PX=<n> scrolls the first page down
        // by n pixels (long pages such as the design catalog), again once what it
        // reads is there.
        if let Some(down) = dev_env("AFLA_DEV_SCROLL_PX").and_then(|down| down.parse::<f32>().ok())
        {
            app.page_scroll.set_offset(point(px(0.), px(-down)));
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(4))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.page_scroll.set_offset(point(px(0.), px(-down)));
                    cx.notify();
                });
            })
            .detach();
        }
        // Development builds only: AFLA_DEV_SEARCH=<text> opens the search with that text.
        if let Some(query) = dev_env("AFLA_DEV_SEARCH") {
            app.search_place = app.place_for_shortcut(settings(cx));
            app.search_open = true;
            app.search_results = app.limited(search::results(&query, settings(cx)));
            app.search_input
                .update(cx, |input, cx| input.set_value(query, window, cx));
        }
        // Development builds only: AFLA_DEV_DROP=<file> drags that file over the
        // window and drops it at once, before anything can be drawn.
        if let Some(path) = dev_env("AFLA_DEV_DROP") {
            cx.spawn_in(window, async move |_, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                let _ = cx.update(|window, cx| {
                    let position = point(px(300.), px(500.));
                    let paths =
                        ExternalPaths([std::path::PathBuf::from(path)].into_iter().collect());
                    for event in [
                        FileDropEvent::Entered { position, paths },
                        FileDropEvent::Submit { position },
                    ] {
                        window.dispatch_event(gpui_kit::InputEvent::to_platform_input(event), cx);
                    }
                });
            })
            .detach();
        }
        // Development builds only: AFLA_DEV_GO_TWEAK=<key> goes to that optimization
        // after two seconds, as a search result does.
        if let Some(key) = dev_env("AFLA_DEV_GO_TWEAK")
            && let Some(id) = TweakId::ALL.into_iter().find(|id| id.key() == key)
        {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                let _ = this.update(cx, |this, cx| this.go_to(Target::Tweak(id), cx));
            })
            .detach();
        }
        // Development builds only: AFLA_DEV_UPDATE_RESTART=1 presses "Update"
        // and then "Restart to update".
        if dev_env("AFLA_DEV_UPDATE_RESTART").is_some() {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(2))
                        .await;
                    let pressed = this.update(cx, |this, cx| {
                        let ready = crate::updates::stage(cx) == crate::updates::Stage::Ready;
                        if ready {
                            crate::updates::restart(this, cx);
                        } else if crate::updates::stage(cx) == crate::updates::Stage::Found {
                            crate::updates::download(cx);
                        }
                        ready
                    });
                    if pressed.unwrap_or(true) {
                        break;
                    }
                }
            })
            .detach();
        }
        // First launch: the setup opens after the opening animation.
        if let Some(step) = welcome::start_step() {
            app.welcome_go(step, true, window, cx);
            // Development builds only: keep AFLA_DEV_HOVER, which the step change cleared.
            app.hover = Hover::new(dev_env("AFLA_DEV_HOVER").map(SharedString::from));
        }
        if app.page == Page::Dashboard {
            crate::advice::read(&mut app, cx);
            app.start_help_timer(cx);
        }
        // Development builds only: AFLA_DEV_PROGRAMS_POPUP=later|later-custom|order|uninstall|filter|schedule|schedule-pick|leftovers
        // opens that part of the Programs page (with AFLA_DEV_PROGRAM_SELECT).
        match dev_env("AFLA_DEV_PROGRAMS_POPUP").as_deref() {
            Some("schedule") => app.open_schedule(cx),
            Some("schedule-pick") => {
                app.open_schedule(cx);
                if let Some(draft) = app.sched_panel.as_mut() {
                    draft.adding = true;
                }
            }
            Some("filter") => app.programs.filter_open = true,
            Some("leftovers") => app.programs.leftovers = crate::leftovers::example(),
            Some("leftovers-steam") => {
                app.programs.leftovers = crate::leftovers::example();
                let steam = crate::leftovers::Progress::InSteam;
                app.programs.leftovers.set("Notion.Notion", steam);
            }
            Some("uninstall") => crate::uninstall_open::ask(&mut app, cx),
            Some("later-custom") => {
                app.programs.later.pick = crate::programs_bar::LaterPick::Custom;
                app.programs.later.notice = true;
                app.programs.popup = Some(crate::programs_bar::ProgramsPopup::Later(
                    if settings(cx).programs.installed_view {
                        afla_core::winget::InstallKind::Update
                    } else {
                        afla_core::winget::InstallKind::Install
                    },
                ));
            }
            Some(kind @ ("later" | "order")) => {
                let what = if settings(cx).programs.installed_view {
                    afla_core::winget::InstallKind::Update
                } else {
                    afla_core::winget::InstallKind::Install
                };
                app.programs.popup = Some(if kind == "later" {
                    crate::programs_bar::ProgramsPopup::Later(what)
                } else {
                    crate::programs_bar::ProgramsPopup::Order(what)
                });
            }
            _ => {}
        }
        match dev_env("AFLA_DEV_CLEANUP").as_deref() {
            Some("pour") => crate::cleanup_page::Cleanup::pretend(&mut app, cx),
            Some(_) => app.cleanup.example(),
            None => {}
        }
        // The regular update check and the put-off installs (schedule.rs).
        crate::schedule::start(cx);
        // Started by a task or "in background": out of the way, in the taskbar.
        if cx.global::<crate::schedule::MinimizedStart>().0 {
            window.on_next_frame(|window, _| window.minimize_window());
        }
        // Back from a cleanup that ran with the app closed: show what it did.
        crate::cleanup_page::show_report_if_any(&mut app, cx);
        app.check_protected(cx);
        app.start_backup_watch(cx);
        crate::advice::watch_heat(&mut app, cx);
        app
    }

    /// At startup and every 30 minutes: an automatic backup when one is due
    /// (Settings âº Backup); at startup also a notification when the last backup
    /// is missing or old (not during the first-run setup, which suggests one).
    fn start_backup_watch(&mut self, cx: &mut Context<Self>) {
        if dev_start_page().is_some() {
            return;
        }
        if settings_store::welcome_done() {
            let newest = settings_store::list_backups()
                .first()
                .map(|backup| backup.created_unix);
            crate::notifications::report_backup_due(cx, newest);
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(20))
                    .await;
                let alive = this.update(cx, |this, cx| {
                    if this.welcome.is_none() {
                        settings_store::auto_backup_if_due(cx);
                        this.refresh_backups();
                    }
                });
                if alive.is_err() {
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(30 * 60))
                    .await;
            }
        })
        .detach();
    }

    /// After a while on the home page, the Discord button offers help and, a
    /// little earlier, the donation heart asks for support; each once per launch.
    fn start_help_timer(&mut self, cx: &mut Context<Self>) {
        self.home_visit = self.home_visit.wrapping_add(1);
        let visit = self.home_visit;
        if !self.support_hint_shown {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(
                        afla_core::home::SUPPORT_HINT_AFTER_SECS,
                    ))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    let home = settings(cx).home;
                    if this.page == Page::Dashboard
                        && this.welcome.is_none()
                        && !this.legal_pending
                        && this.home_visit == visit
                        && !this.support_hint_shown
                        && home.donate
                        && home.support_hint
                    {
                        this.support_hint = true;
                        this.support_hint_shown = true;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        if self.help_hint_shown {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(
                    afla_core::home::HELP_HINT_AFTER_SECS,
                ))
                .await;
            let _ = this.update(cx, |this, cx| {
                let home = settings(cx).home;
                if this.page == Page::Dashboard
                    && this.welcome.is_none()
                    && !this.legal_pending
                    && this.home_visit == visit
                    && !this.help_hint_shown
                    && !this.search_open
                    && home.discord
                    && home.help_hint
                {
                    this.help_hint = true;
                    this.help_hint_shown = true;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Settings âº Appearance: opens the title bar customizer.
    pub(crate) fn open_title_customizer(&mut self, cx: &mut Context<Self>) {
        self.customizing_title = true;
        self.title_menu = None;
        self.title_panel = None;
        cx.notify();
    }

    pub(crate) fn close_help_hint(&mut self, cx: &mut Context<Self>) {
        self.help_hint = false;
        self.help_hint_shown = true;
        cx.notify();
    }

    /// The window is narrower than `SLIM_WIDTH`.
    pub(crate) fn is_slim(&self) -> bool {
        self.window_width < SLIM_WIDTH
    }

    /// How many of a wide list's four columns fit, the most important first:
    /// the window's width counts together with the size of the text.
    pub(crate) fn columns_that_fit(&self, cx: &App) -> usize {
        let room = self.window_width / settings(cx).text_factor();
        match room {
            _ if room >= SLIM_WIDTH => 4,
            _ if room >= 760. => 3,
            _ => 2,
        }
    }

    /// The hidden design catalog is drawn in place of the current page, which
    /// is then not on screen.
    pub(crate) fn page_covered(&self) -> bool {
        self.catalog.open
    }

    /// The bell: on the home page, whose widget already shows the notifications,
    /// it makes the widget glow; elsewhere it opens the notifications panel.
    pub(crate) fn show_notifications(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Dashboard && !self.page_covered() && settings(cx).home.notifications {
            self.title_panel = None;
            self.highlight = None;
            cx.notify();
            let this = cx.entity().downgrade();
            // Set again on the next frame, so the glow plays every time.
            cx.defer(move |cx| {
                let _ = this.update(cx, |this, cx| {
                    this.highlight = Some(home::NOTIFICATIONS_KEY.to_string());
                    cx.notify();
                });
            });
        } else {
            self.toggle_title_panel(TitlePanel::Notifications, cx);
        }
    }

    pub(crate) fn close_support_hint(&mut self, cx: &mut Context<Self>) {
        self.support_hint = false;
        self.support_hint_shown = true;
        cx.notify();
    }

    /// While Live monitor measures or waits for an app, the X only takes the
    /// window off the screen; false when it has to close.
    fn hide(&self, window: &Window, cx: &mut Context<Self>) -> bool {
        let (true, CloseDecision::KeepResident { show_hint }, Some(handle)) = (
            self.monitor.read(cx).goes_on(),
            close_decision(cx),
            crate::tray_menu::hwnd(window),
        ) else {
            return false;
        };
        before_close(window);
        tray_hint(show_hint, cx);
        afla_system::desktop::show(handle, false);
        true
    }

    /// Closes the main window, as its X does.
    pub(crate) fn close_window(&mut self, cx: &mut Context<Self>) {
        let main = cx.try_global::<crate::MainWindow>().map(|main| main.0);
        let window = cx
            .windows()
            .into_iter()
            .find(|window| Some(window.window_id()) == main);
        cx.defer(move |cx| {
            if let Some(window) = window {
                let _ = window.update(cx, |_, window, cx| {
                    leave(window, cx);
                    window.remove_window();
                });
            }
        });
    }

    /// Closes the app for "Restart to update": the resident is ended by the
    /// copy that replaces the program.
    pub(crate) fn close_for_update(&mut self, cx: &mut Context<Self>) {
        let main = cx.try_global::<crate::MainWindow>().map(|main| main.0);
        let window = cx
            .windows()
            .into_iter()
            .find(|window| Some(window.window_id()) == main);
        cx.defer(move |cx| {
            if let Some(window) = window {
                let _ = window.update(cx, |_, window, _| before_close(window));
            }
            cx.set_global(crate::tray_requests::Closing(true));
            cx.quit();
        });
    }

    /// Shows another part of Settings, from its top.
    pub(crate) fn show_settings_tab(
        &mut self,
        tab: settings_page::SettingsTab,
        cx: &mut Context<Self>,
    ) {
        if self.settings_tab != tab {
            self.settings_tab = tab;
            // The list on the left keeps the chosen part in view.
            self.settings_state.nav.scroll_to_item(tab.place());
            self.page_scroll = ScrollHandle::new();
            self.highlight = None;
            self.confirm = None;
            self.hover.clear();
            cx.set_global(settings_store::AppNotice(None));
        }
        cx.notify();
    }

    /// Opens the options of a page over it.
    pub(crate) fn open_page_options(
        &mut self,
        options: crate::page_options::PageOptions,
        cx: &mut Context<Self>,
    ) {
        self.page_options = Some(options);
        self.input.close_dialog();
        self.options_scroll = ScrollHandle::new();
        self.highlight = None;
        self.hover.clear();
        cx.set_global(settings_store::AppNotice(None));
        cx.notify();
    }

    /// Opens a page and remembers the one left, for "back".
    pub fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        self.history.visit(self.page, page);
        self.show_page(page, cx);
    }

    /// Back to the previous page (mouse back button, Alt + Left).
    fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.welcome.is_some() || self.legal_pending {
            return;
        }
        let mode = settings(cx).mode;
        if let Some(page) = self.history.back(self.page, |page| page.visible_in(mode)) {
            self.show_page(page, cx);
        }
    }

    /// Forward again after going back (mouse forward button, Alt + Right).
    fn go_forward(&mut self, cx: &mut Context<Self>) {
        if self.welcome.is_some() || self.legal_pending {
            return;
        }
        let mode = settings(cx).mode;
        if let Some(page) = self
            .history
            .forward(self.page, |page| page.visible_in(mode))
        {
            self.show_page(page, cx);
        }
    }

    fn show_page(&mut self, page: Page, cx: &mut Context<Self>) {
        // The programs chosen stay while the user is on Programs (in either
        // tab), and go when another page opens.
        if self.page == Page::Programs && page != Page::Programs {
            self.programs.clear_choices();
        }
        crate::app_measure::show(self, false, cx);
        self.close_catalog(cx);
        if settings(cx).start_page == StartPage::Last && dev_start_page().is_none() {
            settings_store::save_last_page(page.id());
        }
        self.page = page;
        self.title_panel = None;
        self.title_menu = None;
        self.home_menu = None;
        self.floating_open = false;
        self.top_open = None;
        self.confirm = None;
        self.show_changelog = false;
        self.page_options = None;
        self.look.large = false;
        crate::details::close(cx);
        crate::color_picker::close(self, cx);
        self.incoming = None;
        self.highlight = None;
        self.page_scroll = ScrollHandle::new();
        self.hover.clear();
        self.log_menu = None;
        self.process_menu = None;
        self.explorer_armed = None;
        self.columns_menu = None;
        cx.set_global(crate::switch::Switches::default());
        self.help_hint = false;
        self.support_hint = false;
        self.thanks.close();
        self.autoscroll = None;
        // Live monitor counts from the moment it opens, unless a measurement
        // is going on or its results wait there.
        if page == Page::Monitor && self.monitor.read(cx).measured.limit.is_none() {
            self.monitor
                .update(cx, |monitor, _| monitor.measured = Default::default());
        }
        match page {
            Page::Backup => {
                self.read_again(true, cx);
                self.system_backup.opened();
            }
            Page::Hardware => {
                crate::hardware_page::refresh_later(self, cx);
                self.hardware.colors.asked = false;
            }
            Page::Drivers => self.drivers.asked = false,
            Page::Optimize => self.read_again(false, cx),
            Page::Services => self.services.asked = false,
            Page::Tasks => self.tasks.asked = false,
            Page::Power => self.power.asked = false,
            Page::Diagnostics => self.diagnostics.opened(),
            Page::Personalize => {
                self.look.asked = false;
                self.read_again(false, cx);
            }
            Page::Repairs => self.repairs.asked = false,
            Page::Storage => self.storage.asked = false,
            Page::DiskTest => self.disk_test.asked = false,
            page if page.is_input() => {
                self.input.asked = false;
                self.read_again(false, cx);
            }
            Page::Network => self.network.asked = false,
            Page::Monitor => self.wear.asked = false,
            Page::Linux => self.linux.opened(),
            Page::Downloads | Page::Settings => self.speed_draft = crate::schedule::file(cx).speed,
            Page::Dashboard => {
                self.read_again(true, cx);
                crate::advice::read(self, cx);
                self.start_help_timer(cx);
            }
            _ => {}
        }
        cx.set_global(settings_store::AppNotice(None));
        cx.notify();
    }

    /// The dialog of the open page, for the pages that have their own.
    fn page_dialog(
        &mut self,
        window: &mut Window,
        ui: &Ui,
        tr: &'static crate::i18n::Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match self.page {
            Page::Services => crate::services_page::dialog(self, ui, tr, s, cx),
            Page::Tasks => crate::tasks_page::dialog(self, ui, tr, s, cx),
            Page::Power => crate::power_page::dialog(self, window, ui, tr, s, cx),
            Page::Diagnostics => crate::diagnostics_page::dialog(self, window, ui, tr, s, cx),
            Page::Monitor => crate::app_measure::dialog(self, window, ui, tr, s, cx),
            Page::Repairs => crate::repairs_page::dialog(self, ui, tr, cx),
            Page::Storage => crate::storage_page::dialog(self, window, ui, tr, cx),
            Page::Drivers => crate::drivers_page::dialog(self, window, ui, tr, &s, cx),
            Page::Network => crate::network_page::dialog(self, ui, tr, cx),
            Page::Linux => crate::linux_page::dialog(self, window, ui, tr, s, cx),
            page if page.is_input() => crate::input_page::dialog(self, ui, tr, s, cx),
            _ => None,
        }
    }

    pub fn refresh_backups(&mut self) {
        self.backups = list_backups();
    }

    pub fn refresh_tweaks(&mut self, cx: &App) {
        self.tweak_reads += 1;
        self.tweaks = as_wanted(read_tweaks(), cx);
        self.optimize.admin_applied = settings_store::admin_applied_times();
    }

    /// Reads the optimizations, and the `backups` if asked, off the window's
    /// thread: a page opens at once, with what was there.
    fn read_again(&mut self, backups: bool, cx: &mut Context<Self>) {
        self.tweak_reads += 1;
        let read = self.tweak_reads;
        let task = cx.background_executor().spawn(async move {
            (
                read_tweaks(),
                settings_store::admin_applied_times(),
                backups.then(list_backups),
            )
        });
        cx.spawn(async move |this, cx| {
            let (tweaks, admin_applied, backups) = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(backups) = backups {
                    this.backups = backups;
                }
                // Read again since, maybe after a change: this one is old.
                if this.tweak_reads == read {
                    this.tweaks = as_wanted(tweaks, cx);
                    this.optimize.admin_applied = admin_applied;
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The window moved or changed size: save it half a second after the last change.
    fn window_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !remembers_window() {
            return;
        }
        let state = window_state_of(window);
        if state.is_none() || state == self.window_state {
            return;
        }
        self.window_state = state;
        if self.window_save_pending {
            return;
        }
        self.window_save_pending = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(500))
                .await;
            let _ = this.update(cx, |this, _| {
                this.window_save_pending = false;
                if let Some(state) = this.window_state {
                    settings_store::save_window_state(&state);
                }
            });
        })
        .detach();
    }

    /// Where the Home has words with nothing behind them.
    pub(crate) fn quiet_home(&self) -> Vec<Bounds<Pixels>> {
        self.home_measures.quiet()
    }

    pub(crate) fn taken_home(&self) -> Vec<Bounds<Pixels>> {
        self.home_measures.all()
    }

    pub fn tweak_states(&self) -> Vec<(TweakId, Result<bool, String>)> {
        self.tweaks.clone()
    }

    /// Menu button in the title bar (and its shortcut): the menu moves to its
    /// next style, full â icons only â floating â full.
    fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        self.top_open = None;
        self.floating_open = false;
        settings_store::update(cx, |s| s.cycle_menu_style());
    }

    fn set_floating(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.floating_open != open {
            self.floating_open = open;
            cx.notify();
        }
    }

    /// Top menu (full, docked): pointing at a tab opens its list; the list
    /// closes a moment after the mouse has left both the tab and the list.
    fn follow_top_menu(&mut self, s: Settings, cx: &mut Context<Self>) {
        if self.top_open.is_none() {
            self.top_list_hovered = false;
        }
        let docked_top = s.menu_position == MenuPosition::Top
            && s.sidebar == SidebarMode::Expanded
            && self.welcome.is_none();
        if !docked_top {
            return;
        }
        if let Some(section) = self.hovered_top_tab() {
            if self.top_open != Some(section) {
                self.hover.forget_leaving();
            }
            self.top_open = Some(section);
            return;
        }
        // Development builds only: AFLA_DEV_TOP_OPEN keeps a list open for screenshots.
        if self.top_open.is_none()
            || self.top_list_hovered
            || self.top_close_pending
            || dev_env("AFLA_DEV_TOP_OPEN").is_some()
        {
            return;
        }
        self.top_close_pending = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(220))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.top_close_pending = false;
                if this.hovered_top_tab().is_none() && !this.top_list_hovered {
                    this.top_open = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn hovered_top_tab(&self) -> Option<Section> {
        Section::ALL
            .into_iter()
            .find(|section| self.hover.is(&menu::top_tab_key(*section)))
    }

    /// Settings: the next key combination becomes the shortcut of `action`.
    pub fn start_recording(
        &mut self,
        action: afla_core::settings::ShortcutAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.recording_shortcut = Some(action);
        // Keys go to the window itself, not to a text field that had the focus.
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Keyboard: shortcut recording, Ctrl+K (search), the floating-menu
    /// shortcut and Esc.
    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let held = &keys.modifiers;
        let (ctrl, alt, shift, win) = (held.control, held.alt, held.shift, held.platform);
        if self.autoscroll.is_some() {
            // Esc, or any key, stops scrolling by itself.
            self.stop_autoscroll(cx);
            cx.stop_propagation();
            return;
        }
        // During the first-run setup the keyboard is for its fields only; under
        // the legal notice, or the Pro administrator notice, it does nothing.
        if self.legal_pending || crate::resident_link::notice_open(cx) {
            return;
        }
        if self.welcome.is_some() {
            return;
        }
        if let Some(action) = self.recording_shortcut {
            cx.stop_propagation();
            if keys.key == "escape" {
                self.recording_shortcut = None;
                cx.notify();
            } else if let Some(shortcut) = Shortcut::new(ctrl, alt, shift, win, &keys.key) {
                self.recording_shortcut = None;
                let mut swapped = false;
                settings_store::update(cx, |s| swapped = s.set_shortcut(action, shortcut));
                if swapped {
                    let tr = tr(cx);
                    settings_store::set_notice(cx, tr.shortcut_swapped, true);
                }
            }
            return;
        }
        // The hidden design catalog (catalog.rs): a fixed combination, not in Settings.
        if ctrl && alt && shift && !win && keys.key == "d" {
            self.toggle_catalog(cx);
            cx.stop_propagation();
            return;
        }
        // Every shortcut can be changed in Settings âº Shortcuts.
        let s = settings(cx);
        let Some(action) = s.action_for(ctrl, alt, shift, win, &keys.key) else {
            return self.other_keys(keys, window, cx);
        };
        use afla_core::settings::ShortcutAction as Action;
        match action {
            Action::FloatingMenu => self.toggle_menu(cx),
            Action::Search => self.toggle_search(true, window, cx),
            Action::Undo => {
                settings_store::undo(cx);
                self.refresh_tweaks(cx);
                self.refresh_backups();
            }
            Action::Back => self.go_back(cx),
            Action::Forward => self.go_forward(cx),
            // Text size, as in browsers: by 10%, or back to 100%.
            Action::ZoomIn => self.step_text_size(true, cx),
            Action::ZoomOut => self.step_text_size(false, cx),
            Action::ZoomReset => {
                settings_store::update(cx, |s| s.text_scale = TEXT_SCALE_DEFAULT);
                self.zoom_toast = Some((std::time::Instant::now(), 0));
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Keys that aren't shortcuts: Esc closes what is open.
    fn other_keys(&mut self, keys: &Keystroke, window: &mut Window, cx: &mut Context<Self>) {
        if keys.key == "escape"
            && (crate::party::gala::close(cx) || crate::color_picker::close(self, cx))
        {
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.thanks.close() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.catalog.open {
            self.close_catalog(cx);
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.sched_panel.take().is_some() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.programs.leftovers.close() {
            crate::uninstall_open::own_last(self, cx);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.programs.close_popups() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.programs.close_terms() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Services && self.services.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Tasks && self.tasks.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Diagnostics && self.diagnostics.close_dialog()
        {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Power && self.power.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Repairs && self.repairs.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Storage && self.storage.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Network && self.network.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Linux && self.linux.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Monitor && crate::app_measure::close(self, cx)
        {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page.is_input() && self.input.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && crate::party::options::close(cx) {
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && crate::details::close(cx) {
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.page == Page::Drivers && self.drivers.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.settings_state.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape"
            && (self.page_options.take().is_some() || std::mem::take(&mut self.look.large))
        {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.optimize.close_dialog() {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.backup_offer.is_some() {
            self.backup_offer = None;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.backup_edit.is_some() {
            self.backup_edit = None;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.profile_draft.is_some() {
            self.close_profile_editor(window, cx);
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape"
            && (self.title_menu.is_some()
                || self.home_menu.is_some()
                || self.title_panel.is_some()
                || self.customizing_title)
        {
            self.title_menu = None;
            self.home_menu = None;
            self.title_panel = None;
            self.customizing_title = false;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.show_update {
            self.show_update = false;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.reinstall.is_open() {
            self.reinstall.close();
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && self.show_changelog {
            self.show_changelog = false;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        // What's new: the arrows step through the changes.
        if self.show_changelog && matches!(keys.key.as_str(), "left" | "right") {
            self.step_whats_new(if keys.key == "left" { -1 } else { 1 });
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if keys.key == "escape" && (self.top_open.is_some() || self.floating_open) {
            self.top_open = None;
            self.floating_open = false;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        // F11 also from the fields of the page.
        if keys.key == "f11"
            && !keys.modifiers.modified()
            && self.page == Page::Storage
            && !self.page_covered()
        {
            crate::storage_page::turn_full(self, window);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        // Not while a text field has the keyboard, nor under a panel.
        if self.page == Page::Storage
            && !self.page_covered()
            && !self.search_open
            && (self.focus.is_focused(window) || keys.key == "enter")
            && crate::storage_page::key(self, keys, window, cx)
        {
            cx.stop_propagation();
        }
    }

    // ------------------------------------------------------------ Search

    /// Whether the search box sits in the middle of the page instead of the title bar.
    fn search_on_home(&self, s: Settings) -> bool {
        // The design catalog covers the home page: its box isn't drawn.
        self.page == Page::Dashboard && !self.page_covered() && s.home.search
    }

    /// Where Ctrl+K opens the search: in the box in the middle of the home page;
    /// elsewhere where the settings say, or in the middle when the title bar
    /// doesn't show the search box.
    fn place_for_shortcut(&self, s: Settings) -> SearchPlace {
        if self.search_on_home(s) {
            // The title bar has no search box here. When the box in the page is
            // scrolled out of view, the panel in the middle stands in.
            return if self.home_box_fits {
                SearchPlace::Home
            } else {
                SearchPlace::Center
            };
        }
        Self::place_from_settings(s)
    }

    /// The home page's search and the centered panel show fewer results, so the
    /// list stays inside the window.
    fn limited(&self, mut results: Vec<search::Entry>) -> Vec<search::Entry> {
        match self.search_place {
            SearchPlace::Home => results.truncate(self.home_rows),
            SearchPlace::Center => results.truncate(self.center_rows),
            SearchPlace::Bar => {}
        }
        results
    }

    fn place_from_settings(s: Settings) -> SearchPlace {
        if !s
            .title_bar
            .is_visible(afla_core::title_bar::TitleItem::Search)
        {
            return SearchPlace::Center;
        }
        match s.search_bar {
            SearchBarMode::Top => SearchPlace::Bar,
            SearchBarMode::Center => SearchPlace::Center,
        }
    }

    fn open_search(
        &mut self,
        place: SearchPlace,
        keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tr = tr(cx);
        let placeholder = if place == SearchPlace::Home {
            tr.home_search
        } else {
            tr.search_placeholder
        };
        self.search_open = true;
        self.search_by_keyboard = keyboard;
        self.search_place = place;
        self.floating_open = false;
        self.title_panel = None;
        self.help_hint = false;
        self.support_hint = false;
        self.center_search_height.set(None);
        self.search_selected = 0;
        self.search_results = self.limited(search::results("", settings(cx)));
        self.search_input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = false;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn toggle_search(&mut self, keyboard: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.search_open {
            self.close_search(window, cx);
        } else {
            self.open_search(self.place_for_shortcut(settings(cx)), keyboard, window, cx);
        }
    }

    fn search_changed(&mut self, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).value().to_string();
        self.search_results = self.limited(search::results(&query, settings(cx)));
        self.search_selected = 0;
        cx.notify();
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.search_results.len() as isize;
        if count > 0 {
            self.search_selected =
                (self.search_selected as isize + delta).rem_euclid(count) as usize;
            cx.notify();
        }
    }

    /// Opens the chosen result.
    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.search_results.get(index).cloned() else {
            return;
        };
        self.close_search(window, cx);
        self.go_to(entry.target, cx);
    }

    /// Takes the user to a page, a setting or an optimization, and makes it glow.
    pub(crate) fn go_to(&mut self, target: Target, cx: &mut Context<Self>) {
        match target {
            Target::Page(page) => self.navigate(page, cx),
            Target::StartupList => {
                settings_store::save_view(cx, |s| s.programs.startup_view = true);
                self.navigate(Page::Programs, cx);
            }
            Target::Bios => {
                self.repairs.ask_bios = true;
                self.navigate(Page::Repairs, cx);
            }
            Target::Setting(anchor) => {
                let (place, block) = anchor.place();
                match place {
                    crate::search::Place::Settings(tab) => {
                        self.navigate(Page::Settings, cx);
                        self.show_settings_tab(tab, cx);
                        self.page_scroll.scroll_to_top_of_item(block);
                    }
                    crate::search::Place::Options(options) => {
                        self.navigate(options.page(), cx);
                        self.open_page_options(options, cx);
                        self.options_scroll.scroll_to_top_of_item(block);
                    }
                }
                self.highlight = Some(anchor.panel_key().to_string());
            }
            Target::Tweak(id) => {
                self.navigate(Page::Optimize, cx);
                // The page scrolls to the optimization's section as it draws
                // it: only then is it known which sections the filter shows.
                self.optimize.scroll_to = Some(id);
                self.highlight = Some(optimize_page::highlight_key(id));
            }
        }
        cx.notify();
    }

    /// The search box in the title bar, before it is opened.
    fn search_trigger(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let p = ui.p;
        let pill = h_flex()
            .id("search-trigger")
            .w_full()
            .h(size_px(30.))
            .px_3()
            .gap_2()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .cursor_pointer()
            .occlude()
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                let place = Self::place_from_settings(settings(cx));
                this.open_search(place, false, window, cx)
            }))
            .child(Icon::new(IconName::Search).size(size_px(15.)).text_color(
                if ui.hover.is("search-trigger") {
                    p.accent
                } else {
                    p.dim
                },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(p.dim)
                    .child(tr.search_placeholder),
            )
            // In a slim window the words need its place.
            .when(!self.is_slim(), |field| {
                field.child(key_hint(settings(cx).shortcuts.search.label(), &p))
            });
        let rest = Rest {
            bg: p.surface,
            border: p.border,
            shadow: Vec::new(),
        };
        // The search box too can be dragged to another place in the bar.
        let pill = self.draggable(
            pill,
            afla_core::title_bar::TitleItem::Search,
            IconName::Search,
            &p,
            cx,
        );
        glow(pill, "search-trigger", GlowKind::Control, rest, ui, cx)
    }

    /// The text field, with arrow keys, Enter and Esc wired to the results.
    /// With text typed, an X on the right empties it, as if the search had just
    /// opened (the user's request, 28/11/2026, for every search box).
    fn search_field(&self, large: bool, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> Div {
        let p = ui.p;
        let typed = !self.search_input.read(cx).value().is_empty();
        let clear = typed.then(|| {
            crate::widgets::icon_button(
                "search-clear",
                IconName::Close,
                tr.programs_clear_search,
                if large { 30. } else { 28. },
                p.surface,
                Some(Box::new(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.search_input.update(cx, |input, cx| {
                        input.set_value("", window, cx);
                        input.focus(window, cx);
                    });
                    this.search_changed(cx);
                }))),
                ui,
                cx,
            )
        });
        h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .items_center()
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.move_selection(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.move_selection(1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.close_search(window, cx);
                cx.stop_propagation();
            }))
            .when(large, |field| field.gap_3())
            .child(
                Icon::new(IconName::Search)
                    .size(size_px(if large { 18. } else { 15. }))
                    .text_color(p.accent),
            )
            .child(
                // The text starts exactly where the closed box's words were: the
                // field adds no padding of its own and keeps the same text size.
                div().flex_1().min_w_0().child(
                    Input::new(&self.search_input)
                        .appearance(false)
                        .px_0()
                        .when(large, |input| input.text_base())
                        .when(!large, |input| input.text_sm()),
                ),
            )
            .children(clear)
    }

    /// Suggestions or results, then a line with the keys.
    fn search_list(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> Div {
        let p = ui.p;
        let typed = !self.search_input.read(cx).value().trim().is_empty();
        let mut rows = v_flex().gap_0p5();
        let list = v_flex().p_1().gap_0p5().child(
            eyebrow(
                if typed {
                    tr.search_results
                } else {
                    tr.search_suggested
                },
                &p,
            )
            .px_3()
            .pt_2()
            .pb_1(),
        );
        if self.search_results.is_empty() {
            rows = rows.child(
                div()
                    .px_3()
                    .py_4()
                    .text_sm()
                    .text_color(p.muted)
                    .child(tr.search_empty),
            );
        }
        for (index, entry) in self.search_results.iter().enumerate() {
            let selected = index == self.search_selected;
            let key = format!("search-result-{index}");
            let lit = selected || ui.hover.is(&key);
            let row = search_row(&key, entry, selected, lit, &p).on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| this.choose(index, window, cx)),
            );
            let rest = if selected {
                Rest::selected(&p)
            } else {
                Rest::on(p.surface)
            };
            let hover_key = format!("{key}-hover");
            let row = glow(row, key, GlowKind::Control, rest, ui, cx);
            // The mouse moves the selection too: one highlighted row, not two.
            // On a wrapper of its own, because `glow` already listens to the
            // row's hover and an element takes only one hover listener (a
            // second one panicked in debug builds and replaced the first in
            // release ones, so the selection didn't follow the mouse).
            rows = rows.child(
                div()
                    .id(ElementId::Name(hover_key.into()))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered && this.search_selected != index {
                            this.search_selected = index;
                            cx.notify();
                        }
                    }))
                    .child(row),
            );
        }
        let list = list.child(rows);
        v_flex()
            // The wheel steps through the results (up: previous, down: next).
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let dy = event.delta.pixel_delta(px(20.)).y;
                let last = this.search_results.len().saturating_sub(1);
                let next = if dy < px(0.) {
                    this.search_selected + 1
                } else if dy > px(0.) {
                    this.search_selected.saturating_sub(1)
                } else {
                    this.search_selected
                }
                .min(last);
                if next != this.search_selected {
                    this.search_selected = next;
                    cx.notify();
                }
                cx.stop_propagation();
            }))
            .child(list)
            .child(
                div()
                    .px_4()
                    .py_2()
                    .border_t_1()
                    .border_color(p.border)
                    .text_xs()
                    .text_color(p.dim)
                    .child(tr.search_keys),
            )
    }

    /// The panel that holds the results.
    fn search_panel(p: &Palette) -> Div {
        v_flex()
            .rounded(px(R_PANEL))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .shadow({
                let mut shadows = p.card_shadow();
                shadows.extend(p.glow(PANEL_GLOW));
                shadows
            })
            .overflow_hidden()
    }

    /// Search in the title bar: the closed box, or the open field with results under it.
    fn render_search_bar(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let p = ui.p;
        let m = ui.m;
        let wrapper =
            div()
                .relative()
                .w(size_px(SEARCH_WIDTH))
                .map(|wrapper| match self.is_slim() {
                    // It gives way before the buttons beside it.
                    true => wrapper.min_w(px(120.)).flex_shrink(1000.),
                    false => wrapper.min_w(px(200.)).flex_shrink(1.),
                });
        if !(self.search_open && self.search_place == SearchPlace::Bar) {
            return Self::fade_in_search(wrapper.child(self.search_trigger(ui, tr, cx)), m);
        }
        let field = h_flex()
            .id("search-field")
            .h(size_px(30.))
            .px_3()
            .items_center()
            .rounded(px(R_CONTROL))
            .bg(p.surface)
            .border_1()
            .border_color(p.accent.opacity(0.7))
            .shadow(vec![BoxShadow {
                color: p.accent.opacity(0.35),
                offset: point(px(0.), px(0.)),
                blur_radius: px(14.),
                spread_radius: px(0.),
                inset: false,
            }])
            .occlude()
            .child(self.search_field(false, ui, tr, cx));
        let dropdown = Self::search_panel(&p)
            .absolute()
            .top(size_px(36.))
            .left_0()
            .w_full()
            .min_w(size_px(300.))
            .child(self.search_list(ui, tr, cx));
        let drop = if m.full() {
            crate::motion::DROPDOWN_DROP
        } else {
            0.
        };
        let dropdown = if m.off() || self.search_by_keyboard {
            dropdown.into_any_element()
        } else {
            dropdown
                .with_animation(
                    "search-dropdown",
                    Animation::new(m.ms(crate::motion::DROPDOWN_MS))
                        .with_easing(crate::motion::ease_out_strong),
                    move |panel, t| panel.opacity(t).top(size_px(30. + drop * t)),
                )
                .into_any_element()
        };
        Self::fade_in_search(
            wrapper
                .child(field)
                .child(deferred(dropdown).with_priority(2)),
            m,
        )
    }

    /// The title bar's search box fades in when it comes back from the home page.
    fn fade_in_search(wrapper: Div, m: Motion) -> AnyElement {
        if m.off() {
            return wrapper.into_any_element();
        }
        wrapper
            .with_animation(
                "title-search-in",
                Animation::new(m.ms(150.)).with_easing(crate::motion::ease_out_strong),
                |wrapper, t| wrapper.opacity(t),
            )
            .into_any_element()
    }

    /// While the search is open: a layer that closes it when clicked and, in
    /// centered mode, the floating search panel.
    fn render_search_overlay(
        &self,
        window: &Window,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let m = ui.m;
        let centered = self.search_place == SearchPlace::Center;
        let backdrop = div()
            .id("search-backdrop")
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .top(size_px(if centered { 0. } else { TITLE_BAR_HEIGHT }))
            // No dimming: a translucent layer over shadows leaves see-through pixels
            // in this GPUI version. The panel stands out with its own shadow and glow.
            .occlude()
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.close_search(window, cx)),
            );
        if !centered {
            return backdrop.into_any_element();
        }
        let panel = Self::search_panel(&p)
            .id("search-panel")
            .w(size_px(SEARCH_PANEL_WIDTH))
            .max_w(relative(0.92))
            .occlude()
            .child(
                h_flex()
                    .h(size_px(54.))
                    .px_4()
                    .items_center()
                    .border_b_1()
                    .border_color(p.border)
                    .child(self.search_field(true, ui, tr, cx)),
            )
            .child(self.search_list(ui, tr, cx))
            .child({
                // Its height as it opened, with the suggestions.
                let opened = self.center_search_height.clone();
                canvas(
                    move |area, window, _| {
                        if opened.get().is_none() {
                            opened.set(Some(f32::from(area.size.height)));
                            // Placed by its real height from the next frame on.
                            crate::widgets::redraw_after(window);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full()
            });
        // As it opens it sits in the middle of the window, up and down too;
        // then its top stays there and it grows or shrinks below with the
        // results, so the field doesn't move while the user types (the user's
        // request, 28/11/2026). Until it is measured (its first frame), its
        // height is worked out: 128 px plus 48 px a row (at 100% text).
        let height = self.center_search_height.get().unwrap_or_else(|| {
            (128. + 48. * self.search_results.len() as f32) * settings(cx).text_factor()
        });
        let top = ((f32::from(window.viewport_size().height) - height) / 2.).max(16.);
        let drop = if m.full() {
            crate::motion::SEARCH_OPEN_DROP
        } else {
            0.
        };
        let panel = if m.off() || self.search_by_keyboard {
            panel.into_any_element()
        } else {
            panel
                .with_animation(
                    "search-panel-in",
                    Animation::new(m.pick(crate::motion::SEARCH_OPEN_MS))
                        .with_easing(crate::motion::ease_out_strong),
                    move |panel, t| panel.opacity(t).mt(size_px(-drop * (1. - t))),
                )
                .into_any_element()
        };
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(backdrop)
            .child(
                v_flex()
                    .absolute()
                    .top(px(top))
                    .left_0()
                    .right_0()
                    .items_center()
                    .child(panel),
            )
            .into_any_element()
    }

    /// The home page's search: the big box, or the open field with the results
    /// under it.
    fn home_search(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        // Records where the box ends, so the results can be counted to fit below it.
        let bottom = self.home_search_bottom.clone();
        let measure = canvas(
            move |area, _, _| bottom.set(Some(f32::from(area.bottom()))),
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        if !(self.search_open && self.search_place == SearchPlace::Home) {
            let closed = home::search_box(
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_search(SearchPlace::Home, false, window, cx)
                }),
                ui,
                tr,
                cx,
            );
            return home::hideable(afla_core::home::HomeSection::Search, closed, cx)
                .relative()
                .w_full()
                .child(measure)
                .into_any_element();
        }
        let p = ui.p;
        let m = ui.m;
        let field = h_flex()
            .id("home-search-field")
            .w_full()
            .h(size_px(home::SEARCH_HEIGHT))
            .px_5()
            .gap_3()
            .items_center()
            .rounded(px(R_PANEL))
            .bg(p.surface)
            .border_1()
            .border_color(p.accent.opacity(0.7))
            .shadow(vec![BoxShadow {
                color: p.accent.opacity(0.35),
                offset: point(px(0.), px(0.)),
                blur_radius: px(18.),
                spread_radius: px(0.),
                inset: false,
            }])
            .occlude()
            .child(self.search_field(true, ui, tr, cx))
            .child(home::key_cap("Esc", &p));
        let list = Self::search_panel(&p)
            .id("home-search-list")
            .absolute()
            .top(size_px(home::SEARCH_HEIGHT + 8.))
            .left_0()
            .w_full()
            .occlude()
            .child(self.search_list(ui, tr, cx));
        let drop = if m.full() {
            crate::motion::DROPDOWN_DROP
        } else {
            0.
        };
        let list = if m.off() || self.search_by_keyboard {
            list.into_any_element()
        } else {
            list.with_animation(
                "home-search-list-in",
                Animation::new(m.ms(crate::motion::DROPDOWN_MS))
                    .with_easing(crate::motion::ease_out_strong),
                move |panel, t| {
                    panel
                        .opacity(t)
                        .top(size_px(home::SEARCH_HEIGHT + 2. + drop * t))
                },
            )
            .into_any_element()
        };
        // Drawn after the rest of the window, so it sits above the layer that
        // closes the search when clicking elsewhere.
        div()
            .relative()
            .w_full()
            .h(size_px(home::SEARCH_HEIGHT))
            .child(measure)
            .child(deferred(div().relative().w_full().child(field).child(list)).with_priority(1))
            .into_any_element()
    }
}

/// One row of search results, 46 px: the result's icon (red when chosen or
/// under the mouse), its name and where it is, "Soon" for pages not built yet
/// and the Enter mark on the chosen one. The caller adds the click and the glow.
fn search_row(
    key: &str,
    entry: &search::Entry,
    selected: bool,
    lit: bool,
    p: &Palette,
) -> Stateful<Div> {
    h_flex()
        .id(ElementId::Name(key.to_string().into()))
        .h(size_px(SEARCH_ROW_HEIGHT))
        .px_2()
        .gap_3()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .cursor_pointer()
        .child(icon_badge(
            entry.icon,
            if lit { p.accent } else { p.dim },
            30.,
            p,
        ))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(entry.title),
                )
                .child(
                    div()
                        .truncate()
                        .text_xs()
                        .text_color(p.dim)
                        .child(entry.path.clone()),
                ),
        )
        .when(selected, |row| {
            row.child(
                Icon::new(IconName::CornerDownLeft)
                    .size(size_px(14.))
                    .text_color(p.dim),
            )
        })
}

/// A keyboard shortcut drawn as a small key cap.
fn key_hint(keys: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .flex_shrink_0()
        .px_1p5()
        .py(px(1.))
        .rounded(px(5.))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .font_family(MONO)
        .text_size(crate::widgets::text_px(10.))
        .text_color(p.dim)
        .child(keys.into())
}

/// Development builds only (AFLA_DEV_FPS=1): prints how many times per second
/// the window was drawn, to catch pages that keep redrawing for no reason, and
/// how long the app takes for one drawing. With "always" it draws without a
/// pause, as under an animation. Returns what goes last in the window, where
/// the drawing ends.
fn count_render(page: Page) -> AnyElement {
    thread_local! {
        static COUNT: Cell<(Option<std::time::Instant>, u32)> = const { Cell::new((None, 0)) };
        static SPENT: Cell<std::time::Duration> = const { Cell::new(std::time::Duration::ZERO) };
    }
    let drawing = std::time::Instant::now();
    COUNT.with(|count| {
        let (start, frames) = count.get();
        let now = std::time::Instant::now();
        let start = start.unwrap_or(now);
        if now.duration_since(start).as_secs_f32() >= 1.0 {
            let each = SPENT.take().as_secs_f32() * 1000. / frames.max(1) as f32;
            let page = page.id();
            eprintln!("renders/s on {page}: {}, {each:.1} ms each", frames + 1);
            count.set((Some(now), 0));
        } else {
            count.set((Some(start), frames + 1));
        }
    });
    canvas(
        |_, _, _| {},
        move |_, _, _, _| SPENT.set(SPENT.get() + drawing.elapsed()),
    )
    .absolute()
    .size(px(0.))
    .into_any_element()
}

impl Render for AflaApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let counted = dev_env("AFLA_DEV_FPS").map(|how| {
            if how == "always" {
                window.request_animation_frame();
            }
            count_render(self.page)
        });
        self.monitor.read(cx).watch(match self.page {
            Page::Processes => crate::monitor::PROCESSES,
            Page::Monitor => crate::monitor::SENSORS,
            _ => 0,
        });
        let p = *cx.global::<Palette>();
        let tr = tr(cx);
        let m = Motion::of(cx);
        let s = settings(cx);
        // Hover glows follow the clock: keep drawing while one fades.
        self.hover.set_motion(m);
        cx.global_mut::<crate::switch::Switches>()
            .hover
            .set_motion(m);
        if self.hover.animating()
            || cx.global::<crate::switch::Switches>().hover.animating()
            || crate::notifications::vanishing(cx, m)
        {
            window.request_animation_frame();
        }

        self.window_width = f32::from(window.viewport_size().width);
        crate::input_page::follow(self, s.mode);
        // A page hidden in Base mode falls back to the dashboard.
        if !self.page.visible_in(s.mode) {
            self.page = Page::Dashboard;
        }
        if self.import_waiting && self.welcome.is_none() && !self.legal_pending {
            self.import_waiting = false;
            let this = cx.entity();
            cx.defer(move |cx| this.update(cx, crate::transfer::open_waiting));
        }
        // Another page goes back to the window.
        if self.storage.full && self.page != Page::Storage {
            crate::storage_page::turn_full(self, window);
        }
        if s.sidebar != SidebarMode::Floating {
            self.floating_open = false;
        }
        // How many results fit under the home page's search box: a row is 48 px,
        // the title, the keys line and the margins about 96 px (at 100% text).
        if let Some(bottom) = self.home_search_bottom.get() {
            let f = s.text_factor();
            let free = f32::from(window.viewport_size().height) - bottom;
            self.home_box_fits = free >= 144. * f;
            self.home_rows = ((free - 96. * f) / (48. * f))
                .floor()
                .clamp(1., HOME_SEARCH_RESULTS as f32) as usize;
        }
        if self.search_open && self.search_place == SearchPlace::Home {
            self.search_results.truncate(self.home_rows);
            self.search_selected = self
                .search_selected
                .min(self.search_results.len().saturating_sub(1));
        }
        // How many rows the centered search panel holds: a row is 48 px, the
        // field, the title, the keys line and the borders about 132 px (at 100%
        // text), with 16 px left above and below. Fewer than 5 only when the
        // window is too low for them: the field never goes past the top.
        {
            let f = s.text_factor();
            let free = f32::from(window.viewport_size().height) - 32.;
            self.center_rows = ((free - 132. * f) / (48. * f))
                .floor()
                .clamp(1., CENTER_SEARCH_RESULTS as f32) as usize;
        }
        if self.search_open && self.search_place == SearchPlace::Center {
            self.search_results.truncate(self.center_rows);
            self.search_selected = self
                .search_selected
                .min(self.search_results.len().saturating_sub(1));
        }
        // The home page's search field went away with the page (or was turned off).
        if self.search_open && self.search_place == SearchPlace::Home && !self.search_on_home(s) {
            self.search_open = false;
            window.focus(&self.focus, cx);
        }
        if s.menu_position != MenuPosition::Top || s.sidebar != SidebarMode::Expanded {
            self.top_open = None;
        }
        self.follow_top_menu(s, cx);

        if self.crop_zoom_reset {
            self.crop_zoom_reset = false;
            self.crop_zoom
                .update(cx, |slider, cx| slider.set_value(0., window, cx));
        }
        // Keep the text size slider in step with changes made elsewhere
        // (keyboard, reset, presets), unless it is being dragged.
        if self.text_drag.is_none() {
            let wanted = f32::from(s.text_scale);
            for slider in [self.text_slider.clone(), self.zoom_slider.clone()] {
                let shown = slider.read(cx).value().end();
                if (shown - wanted).abs() > 0.1 {
                    slider.update(cx, |slider, cx| slider.set_value(wanted, window, cx));
                }
            }
        }
        // The glow slider follows changes made elsewhere (reset, Ctrl+Z, presets).
        if self.glow_drag.is_none() {
            let wanted = f32::from(s.glow);
            if (self.glow_slider.read(cx).value().end() - wanted).abs() > 0.1 {
                self.glow_slider
                    .update(cx, |slider, cx| slider.set_value(wanted, window, cx));
            }
        }
        // So does the explanation level's.
        if self.explained != s.explain {
            self.explained = s.explain;
            self.explain_slider.update(cx, |slider, cx| {
                slider.set_value(s.explain as u8 as f32, window, cx)
            });
        }
        crate::zoom_bar::sync_field(&self.glow_field, s.glow, window, cx);
        // The numbers next to the zoom bars follow their bars, unless typed in.
        let picture_zoom = self.crop_zoom.read(cx).value().end().round() as u16;
        crate::zoom_bar::sync_field(&self.picture_zoom_field, picture_zoom, window, cx);
        for field in [
            self.text_size_field.clone(),
            self.menu_text_size_field.clone(),
        ] {
            crate::zoom_bar::sync_field(&field, s.text_scale, window, cx);
        }
        crate::sched_fields::SchedFields::sync(self, window, cx);
        let minutes = (s.monitor.seconds / 60).max(1) as u16;
        crate::zoom_bar::sync_field(&self.monitor_length, minutes, window, cx);
        if self.catalog.open {
            self.catalog.sync_field(window, cx);
            cx.set_reduce_motion(self.catalog.reduce_motion());
        }

        self.step_autoscroll(window);
        cx.global_mut::<crate::switch::Switches>().prune(m);
        let ui = Ui {
            p,
            m,
            hover: self.hover.clone(),
            scroll: self.page_scroll.clone(),
        };

        crate::party::column(None);
        let countdown = crate::party::gala::is_open(cx);
        let body = {
            let content = match self.page {
                _ if countdown => {
                    let bar = !self.storage.full && !crate::party::gala::is_wide(cx);
                    crate::party::gala::page(bar, &ui, s, cx)
                }
                _ if self.catalog.open => catalog::render(self, &ui, tr, window, cx),
                Page::Dashboard => {
                    // A pressed button follows the clock; while it moves, ask for frames.
                    let pressed = home::press_part(self.corner_press, m);
                    if pressed.is_some() {
                        window.request_animation_frame();
                    }
                    // Also when its switch goes on over this page.
                    if !self.advice.started() {
                        crate::advice::read(self, cx);
                    }
                    let data = home::HomeData {
                        name: crate::profile::profile(cx)
                            .display_name()
                            .map(str::to_string),
                        search: s.home.search.then(|| self.home_search(&ui, tr, cx)),
                        advice: s
                            .home
                            .advice
                            .then(|| crate::advice::render(self, &ui, s, cx))
                            .flatten(),
                        help_hint: self.help_hint,
                        support_hint: self.support_hint,
                        thanks: self.thanks.shown(),
                        pressed,
                        notifications_lit: self.highlight.as_deref()
                            == Some(home::NOTIFICATIONS_KEY),
                        // Development builds only: AFLA_DEV_HOUR=<0-23> picks the greeting.
                        hour: dev_env("AFLA_DEV_HOUR")
                            .and_then(|hour| hour.parse().ok())
                            .filter(|hour| *hour < 24)
                            .unwrap_or_else(|| chrono::Timelike::hour(&chrono::Local::now())),
                        setup: self.welcome.is_some(),
                        measures: self.home_measures.clone(),
                        // The page's height with the floating menu, from the window
                        // itself: under the title bar, less the bottom margin. A
                        // measure of the page was a frame late right after the
                        // menu changed style, and the logo jumped until the next
                        // redraw (up to a second, 28/11/2026).
                        page_height: f32::from(window.viewport_size().height) / s.text_factor()
                            - TITLE_BAR_HEIGHT
                            - MENU_MARGIN,
                    };
                    home::render(data, &ui, tr, s, cx)
                }
                Page::Processes => self.processes_view(window, &ui, tr, s, cx),
                Page::Optimize => optimize_page::render(self, &ui, tr, s, cx),
                Page::Programs => crate::programs_page::render(self, window, &ui, tr, s, cx),
                Page::Settings => settings_page::render(self, window, &ui, tr, s, cx),
                Page::Backup => backup_page::render(self, &ui, tr, s, cx),
                Page::Cleaner => crate::cleanup_page::render(self, &ui, tr, s, cx),
                Page::Logs => crate::logs::render(self, window, &ui, tr, cx),
                Page::Hardware => crate::hardware_page::render(self, window, &ui, tr, s, cx),
                Page::Services => crate::services_page::render(self, window, &ui, tr, s, cx),
                Page::Tasks => crate::tasks_page::render(self, window, &ui, tr, s, cx),
                Page::Power => crate::power_page::render(self, &ui, s, cx),
                Page::Diagnostics => crate::diagnostics_page::render(self, window, &ui, tr, s, cx),
                Page::Personalize => crate::personalize_page::render(self, window, &ui, s, cx),
                Page::Repairs => crate::repairs_page::render(self, &ui, s, cx),
                Page::Storage => crate::storage_page::render(self, window, &ui, s, cx),
                Page::DiskTest => crate::disk_test_page::render(self, &ui, s, cx),
                Page::Keyboard | Page::Mouse | Page::Macros | Page::Usb => {
                    crate::input_page::render(self, window, &ui, s, cx)
                }
                Page::Network => crate::network_page::render(self, &ui, tr, s, cx),
                Page::Linux => crate::linux_page::render(self, window, &ui, tr, s, cx),
                Page::Drivers => crate::drivers_page::render(self, &ui, tr, s, cx),
                Page::Monitor => crate::monitor_page::render(self, &ui, tr, s, cx),
                Page::Downloads => crate::downloads_page::render(self, &ui, tr, s, cx),
                Page::Roadmap => crate::roadmap_page::render(&ui, cx),
            };
            let content = reveal(
                div()
                    .size_full()
                    .when(p.party, |page| page.child(crate::party::page_area()))
                    .child(content),
                id2(
                    "page",
                    if countdown {
                        "countdown"
                    } else if self.catalog.open {
                        "catalog"
                    } else {
                        self.page.id()
                    },
                ),
                m,
            );
            self.measure_menu_fit(s, tr, window);
            // The countdown has the whole window, without the menu.
            let body = if countdown {
                content.into_any_element()
            } else {
                self.render_body(content, &ui, tr, s, cx).into_any_element()
            };
            match self.text_drag {
                Some(drag) if !drag.from_menu => {
                    crate::widgets::with_rem(drag.rem(), body).into_any_element()
                }
                _ => body,
            }
        };

        // The whole screen is the page's; a panel opened over it keeps the bar away.
        let full = self.storage.full || crate::party::gala::is_wide(cx);
        // After the opening animation the title bar fades in instead of popping up.
        let title_bar = self
            .render_title_bar(window, &ui, tr, s, cx)
            .into_any_element();
        let title_bar = match self.text_drag {
            Some(drag) if drag.from_menu => {
                crate::widgets::with_rem(drag.rem(), title_bar).into_any_element()
            }
            _ => title_bar,
        };
        // From here to the notices: the modals and popups, whose own tooltips
        // stay (`widgets::SafeTooltip`).
        cx.default_global::<crate::widgets::TooltipGate>()
            .building_overlays = true;
        let changelog = self
            .show_changelog
            .then(|| crate::whats_new::overlay(self, window, &ui, tr, s, cx));
        let update_dialog = crate::updates::dialog(self, &ui, tr, cx);
        let reinstall_dialog = crate::reinstall::dialog(self, &ui, tr, cx);
        let resizing = self.drag_width.is_some();
        let right = s.menu_position == MenuPosition::Right;
        let search_overlay = self
            .search_open
            .then(|| self.render_search_overlay(window, &ui, tr, cx));
        // A title-bar panel open: a click anywhere below the bar closes it.
        let panel_backdrop = self.title_panel.is_some().then(|| {
            div()
                .id("title-panel-backdrop")
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .top(size_px(TITLE_BAR_HEIGHT))
                .occlude()
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.title_panel = None;
                    this.confirm = None;
                    cx.notify();
                }))
        });
        let title_menu = self
            .title_menu
            .map(|position| self.title_context_menu(position, window, &ui, tr, cx));
        let home_menu = home::section_menu(self, window, &ui, tr, cx)
            .or_else(|| crate::programs_page::program_menu(self, window, &ui, tr, cx));
        let key_menu = crate::input_page::key_menu(self, window, &ui, cx);
        let process_menu = self.process_context_menu(window, &ui, tr, cx);
        let columns_menu = self.columns_context_menu(window, &ui, tr, cx);
        let customizer = self
            .customizing_title
            .then(|| self.title_customizer(&ui, tr, s, cx));
        let profile_editor = (self.profile_draft.is_some() && self.welcome.is_none())
            .then(|| self.profile_editor(&ui, tr, cx));
        // Before the first install or update: the license terms (Programs).
        let install_terms = crate::programs_page::terms_dialog(self, &ui, tr, cx);
        let net_consent = crate::programs_page::consent_dialog(self, &ui, tr, s, cx);
        let page_options = crate::page_options::dialog(self, window, &ui, tr, s, cx);
        let details = crate::details::dialog(&ui, tr, cx);
        let party_warning = crate::party::options::dialog(&ui, s, cx);
        let look_large = crate::personalize_page::large(self, window, &ui, s, cx);
        let sched_panel = crate::schedule::panel(self, &ui, tr, s, cx);
        let leftovers = crate::leftovers::overlay(self, &ui, tr, cx);
        let optimize_dialog = crate::settings_sections::dialog(self, &ui, tr, s, cx)
            .or_else(|| crate::optimize_page::dialog(self, &ui, tr, s, cx))
            .or_else(|| self.page_dialog(window, &ui, tr, s, cx));
        let color_picker = crate::color_picker::panel(&ui, window, cx);
        let backup_offer = self
            .backup_offer
            .map(|_| crate::backup_page::offer_dialog(&ui, tr, cx));
        let autoscroll_layer = self.autoscroll_layer(&p, cx);
        // Switches move by the clock: keep drawing until they rest.
        if cx.global::<crate::switch::Switches>().animating(m) {
            window.request_animation_frame();
        }
        let switch_tracker = crate::switch::tracker(cx);
        // "Start with Windows" follows the settings, whoever changed them.
        let startup = (s.start_with_windows, s.start_in_background);
        if self.synced_startup != Some(startup) {
            self.synced_startup = Some(startup);
            crate::schedule::sync_startup(cx);
        }
        if s.text_scale != self.seen_text_scale {
            let way = if s.text_scale > self.seen_text_scale {
                1
            } else {
                -1
            };
            self.seen_text_scale = s.text_scale;
            self.zoom_toast = Some((std::time::Instant::now(), way));
        }
        let zoom_toast = self.zoom_toast(&p, tr, s, m, window);
        let thanks = crate::thanks::overlay(self, &ui, tr, cx);
        let welcome = self
            .welcome
            .map(|step| self.welcome_panel(step, &ui, tr, s, cx));
        let legal = crate::legal::dialog(self, &ui, tr, cx);
        let pro_admin = crate::resident_link::dialog(self, &ui, tr, cx);
        let protection = crate::resident_link::protection_dialog(self, &ui, tr, cx);
        let picture_drop = self.picture_drop_layer(&ui, tr, cx);
        // A modal or popup open: the tooltips under it go (one more frame
        // when this changes, since the page was built before).
        let modal_open = changelog.is_some()
            || update_dialog.is_some()
            || reinstall_dialog.is_some()
            || search_overlay.is_some()
            || customizer.is_some()
            || profile_editor.is_some()
            || install_terms.is_some()
            || net_consent.is_some()
            || page_options.is_some()
            || look_large.is_some()
            || details.is_some()
            || party_warning.is_some()
            || sched_panel.is_some()
            || leftovers.is_some()
            || backup_offer.is_some()
            || color_picker.is_some()
            || optimize_dialog.is_some()
            || welcome.is_some()
            || legal.is_some()
            || pro_admin.is_some()
            || protection.is_some()
            || self.programs.popup.is_some();
        let gate = cx.default_global::<crate::widgets::TooltipGate>();
        gate.building_overlays = false;
        if gate.modal_open != modal_open {
            gate.modal_open = modal_open;
            cx.notify();
        }
        // Top menu list open: a click anywhere below the bar closes it.
        let top_backdrop = self.top_open.is_some().then(|| {
            div()
                .id("top-menu-backdrop")
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .top(size_px(TITLE_BAR_HEIGHT + menu::TOP_BAR_HEIGHT))
                .occlude()
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.top_open = None;
                    cx.notify();
                }))
        });
        v_flex()
            .id("app-root")
            .size_full()
            .relative()
            .bg(p.ground())
            .text_color(p.text)
            .font_family(s.font.family())
            .text_size(crate::widgets::text_px(crate::theme::TEXT_PX))
            .when(p.party, |root| root.child(crate::party::live::begin()))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.key_down(event, window, cx)
            }))
            // The side buttons of the mouse go back and forward, like in a browser.
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.go_back(cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.go_forward(cx)),
            )
            // The wheel button scrolls the page by itself (see autoscroll.rs).
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    if this.welcome.is_none() {
                        let handle = this.page_scroll_handle(cx);
                        this.toggle_autoscroll(event.position, handle, cx);
                    }
                }),
            )
            .when(resizing, |root| root.cursor_col_resize())
            // A picture dragged in from File Explorer: the drop layer shows.
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<ExternalPaths>, window, cx| {
                    let picture = crate::profile::dropped_picture(event.drag(cx).paths())
                        .map(std::path::Path::to_path_buf);
                    this.note_picture_drag(picture, window, cx);
                }),
            )
            .child(self.ctrl_wheel_zoom(cx))
            .child(self.picture_drop_listener(cx))
            .when(!full, |root| root.child(title_bar))
            .child(div().flex_1().min_h_0().flex().child(body))
            .when(resizing, |root| {
                root.child(self.drag_tracker(right, s.text_factor(), cx))
            })
            .when_some(top_backdrop, |root, backdrop| root.child(backdrop))
            .when_some(search_overlay, |root, overlay| root.child(overlay))
            .when_some(panel_backdrop, |root, backdrop| root.child(backdrop))
            .when_some(changelog, |root, overlay| root.child(overlay))
            .when_some(update_dialog, |root, overlay| root.child(overlay))
            .children(reinstall_dialog)
            .when_some(customizer, |root, overlay| root.child(overlay))
            .when_some(profile_editor, |root, overlay| root.child(overlay))
            .when_some(install_terms, |root, overlay| root.child(overlay))
            .when_some(net_consent, |root, overlay| root.child(overlay))
            .when_some(page_options, |root, overlay| root.child(overlay))
            .when_some(look_large, |root, overlay| root.child(overlay))
            .when_some(details, |root, overlay| root.child(overlay))
            .children(party_warning)
            .when_some(sched_panel, |root, overlay| root.child(overlay))
            .when_some(leftovers, |root, overlay| root.child(overlay))
            .when_some(optimize_dialog, |root, overlay| root.child(overlay))
            .when_some(backup_offer, |root, overlay| root.child(overlay))
            .when_some(color_picker, |root, panel| root.child(panel))
            .when_some(title_menu, |root, menu| root.child(menu))
            .children(home_menu)
            .when_some(key_menu, |root, menu| root.child(menu))
            .when_some(process_menu, |root, menu| root.child(menu))
            .when_some(columns_menu, |root, menu| root.child(menu))
            .when_some(welcome, |root, welcome| root.child(welcome))
            .when_some(legal, |root, legal| root.child(legal))
            .when_some(pro_admin, |root, notice| root.child(notice))
            .when_some(protection, |root, notice| root.child(notice))
            .when_some(autoscroll_layer, |root, layer| root.child(layer))
            .when_some(zoom_toast, |root, toast| root.child(toast))
            .children(thanks)
            .child(switch_tracker)
            .when_some(picture_drop, |root, layer| root.child(layer))
            .children(counted)
            .into_any_element()
    }
}

impl AflaApp {
    /// The text size 10% bigger or smaller, as in browsers (Ctrl + / Ctrl -,
    /// Ctrl and the wheel), with the sign of the new size.
    fn step_text_size(&mut self, bigger: bool, cx: &mut Context<Self>) {
        let before = settings(cx).text_scale;
        settings_store::update(cx, |s| {
            s.text_scale = if bigger {
                (s.text_scale + 10).clamp(TEXT_SCALE_MIN, TEXT_SCALE_MAX)
            } else {
                s.text_scale.saturating_sub(10).max(TEXT_SCALE_MIN)
            }
        });
        // Already at the end: the sign still answers, with the same size.
        if settings(cx).text_scale == before {
            self.zoom_toast = Some((std::time::Instant::now(), if bigger { 1 } else { -1 }));
        }
        cx.notify();
    }

    /// Ctrl and the mouse wheel change the text size, as in browsers (the
    /// user's request, 28/11/2026): a notch is one step of 10%. Caught before
    /// anything under the mouse, so nothing scrolls meanwhile.
    fn ctrl_wheel_zoom(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let this = this.clone();
                window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture || !event.modifiers.control {
                        return;
                    }
                    cx.stop_propagation();
                    let _ = this.update(cx, |app, cx| {
                        let steps = app.wheel_zoom.steps(event.delta);
                        for _ in 0..steps.unsigned_abs() {
                            app.step_text_size(steps > 0, cx);
                        }
                    });
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// When the text size changes (keys, Ctrl and the wheel, a slider, a field,
    /// Ctrl + Z): a small sign under the title bar with the new size and where
    /// it sits between the smallest and the biggest, for a little more than a
    /// second. Drawn at a fixed size, so it reads the same at 50% and at 200%.
    fn zoom_toast(
        &mut self,
        p: &Palette,
        tr: &'static Tr,
        s: Settings,
        m: Motion,
        window: &mut Window,
    ) -> Option<AnyElement> {
        // It shows at once (it follows keys and the wheel, and keyboard actions
        // never animate: the design skills, 1/12/2026), stays a second, then
        // fades. It used to fade in over 140 ms and out over 260.
        use crate::motion::{ZOOM_SIGN_FADE_MS as FADE_OUT_MS, ZOOM_SIGN_MS as SHOW_MS};
        let (since, way) = self.zoom_toast?;
        let age = if self.zoom_toast_held {
            SHOW_MS / 2.
        } else {
            since.elapsed().as_secs_f32() * 1000.
        };
        if age >= SHOW_MS {
            self.zoom_toast = None;
            return None;
        }
        window.request_animation_frame();
        // A new press keeps it lit.
        let shown = if m.off() {
            1.
        } else {
            ease_out(((SHOW_MS - age) / FADE_OUT_MS).clamp(0., 1.))
        };
        let icon = match way {
            1 => IconName::ZoomIn,
            -1 => IconName::ZoomOut,
            _ => IconName::RotateCcw,
        };
        let range = f32::from(TEXT_SCALE_MAX - TEXT_SCALE_MIN);
        let share = f32::from(s.text_scale.saturating_sub(TEXT_SCALE_MIN)) / range;
        let pill = h_flex()
            .mt(px(12.))
            .gap(px(10.))
            .items_center()
            .px(px(16.))
            .py(px(9.))
            .rounded_full()
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .shadow(p.card_shadow())
            .text_size(px(13.))
            .line_height(px(18.))
            .opacity(shown)
            .child(Icon::new(icon).size(px(18.)).text_color(p.accent))
            .child(div().text_color(p.muted).child(tr.text_size))
            .child(
                div()
                    .w(px(52.))
                    .font_family(crate::widgets::MONO)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(17.))
                    .child(format!("{}%", s.text_scale)),
            )
            .child(
                div().w(px(96.)).h(px(4.)).rounded_full().bg(p.track).child(
                    div()
                        .h_full()
                        .rounded_full()
                        .w(relative(share.clamp(0.04, 1.)))
                        .bg(p.accent),
                ),
            );
        Some(
            h_flex()
                .absolute()
                .top(size_px(self.below_bars(s)))
                .left_0()
                .right_0()
                .justify_center()
                .child(pill)
                .into_any_element(),
        )
    }

    /// Where the title bar ends, and the menu when it is a bar at the top (new
    /// users' layout).
    pub(crate) fn below_bars(&self, s: Settings) -> f32 {
        let top_bar = s.menu_position == MenuPosition::Top
            && s.sidebar != SidebarMode::Floating
            && self.welcome.is_none();
        TITLE_BAR_HEIGHT + if top_bar { menu::TOP_BAR_HEIGHT } else { 0. }
    }
}

/// A text size slider being dragged: the size when the drag began, and whether
/// it is the one in the profile menu (else the one in Settings). The part around
/// the slider keeps that size until the release, so it doesn't move under the mouse.
#[derive(Clone, Copy, Debug)]
pub struct TextDrag {
    pub start: u16,
    pub from_menu: bool,
}

impl TextDrag {
    /// One rem at the starting size, in pixels.
    fn rem(self) -> f32 {
        crate::theme::REM_PX * f32::from(self.start) / 100.
    }
}
