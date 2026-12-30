//! User preferences, saved as JSON. Unknown or missing fields fall back to defaults,
//! so settings files from older versions keep working.

use serde::{Deserialize, Serialize};

use crate::backup::BackupOptions;
use crate::home::HomeOptions;
use crate::log::LogFilter;
use crate::look::Rgb;
use crate::processes::ProcessView;
use crate::title_bar::TitleBarLayout;
use crate::updates::UpdateMode;
use crate::winget::ProgramsView;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    It,
    En,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    #[default]
    Dark,
    Oled,
    Light,
}

/// The app's color: buttons, lights and what is chosen. The name AFLA TWEAKS,
/// errors and dangers stay red. In the file: "red", "green" or "#RRGGBB".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Accent {
    #[default]
    Red,
    Green,
    /// Chosen by the user among the colors that read on the theme.
    Custom(Rgb),
}

impl Serialize for Accent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Red => serializer.serialize_str("red"),
            Self::Green => serializer.serialize_str("green"),
            Self::Custom(color) => serializer.serialize_str(&color.hex()),
        }
    }
}

/// An unknown value, of any shape, gives Red and keeps the other settings.
impl<'de> Deserialize<'de> for Accent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(match value.as_str() {
            Some("green") => Self::Green,
            Some(text) => Rgb::from_hex(text).map_or(Self::Red, Self::Custom),
            None => Self::Red,
        })
    }
}

/// A line under the title bar, to tell it apart from the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleLine {
    #[default]
    None,
    Grey,
    Red,
}

/// The page shown when the app opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartPage {
    #[default]
    Home,
    /// The one open when the app was closed.
    Last,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemperatureUnit {
    #[default]
    Celsius,
    Fahrenheit,
}

/// Which notifications the user wants. What the app must say anyway (a change
/// made with the administrator that no window asked for, an optimization that
/// failed) is not here: it always arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotifyOptions {
    /// Windows' own notifications, besides the bell in the title bar.
    pub windows: bool,
    pub sound: bool,
    /// New versions of AFLA TWEAKS.
    pub updates: bool,
    /// Programs installed, updated or removed, and updates found for them.
    pub programs: bool,
    pub disk_space: bool,
    /// The processor or the graphics card stays too hot.
    pub heat: bool,
    /// The mouse took the profile of the game that opened.
    pub mouse_profiles: bool,
    pub backup: bool,
    /// The scheduled cleanup is over.
    pub cleanup: bool,
}

impl Default for NotifyOptions {
    fn default() -> Self {
        Self {
            windows: true,
            sound: true,
            updates: true,
            programs: true,
            disk_space: true,
            heat: true,
            mouse_profiles: true,
            backup: true,
            cleanup: true,
        }
    }
}

/// How many days the activity log keeps; 0 is every entry it has room for.
pub const LOG_DAYS: [u16; 4] = [0, 7, 30, 90];

/// Base is simple and guided; Pro shows every technical detail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiMode {
    #[default]
    Base,
    Pro,
}

/// What the window's X does: keep AFLA TWEAKS in the notification area, or
/// end it, icon included.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseAction {
    #[default]
    Background,
    Exit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimationLevel {
    /// Like Windows: Full when Windows shows animations, Off when it doesn't.
    Auto,
    Off,
    Minimal,
    /// The default since 0.4.0 (the user's choice, 23/12/2026).
    #[default]
    Full,
}

impl AnimationLevel {
    /// The level to use, given whether Windows shows animations
    /// (Settings > Accessibility > Visual effects > Animation effects).
    pub fn resolve(self, windows_animations: bool) -> AnimationLevel {
        match self {
            AnimationLevel::Auto if windows_animations => AnimationLevel::Full,
            AnimationLevel::Auto => AnimationLevel::Off,
            level => level,
        }
    }
}

/// How the navigation menu is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidebarMode {
    /// Icons and names.
    #[default]
    Expanded,
    /// Icons only.
    Compact,
    /// Hidden; opens as a floating panel from the title bar.
    Floating,
}

/// How a list of things is laid out (Programs › Installed, Optimization),
/// chosen by the user (28/11/2026).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewLayout {
    /// One wide row each, with every detail.
    #[default]
    List,
    /// Cards in columns.
    Grid,
    /// Small tiles side by side: the essentials only.
    Tiles,
}

/// The Optimization page's own choices, kept across restarts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OptimizeView {
    /// Which optimizations the page lists.
    pub filter: crate::tweaks::TweakFilter,
    /// Only one group of them (none: every group; since 0.3.0).
    pub category: Option<crate::tweaks::TweakCategory>,
    /// The badges under each optimization show their names, not only their
    /// icons: on by default in Base mode, off in Pro mode.
    pub labels_base: bool,
    pub labels_pro: bool,
    /// "Apply in one go" turns on everything up to this risk level
    /// (0 safe ... 3 high; Base mode stops at 1).
    pub apply_level: u8,
}

impl Default for OptimizeView {
    fn default() -> Self {
        Self {
            filter: crate::tweaks::TweakFilter::All,
            category: None,
            labels_base: true,
            labels_pro: false,
            apply_level: 0,
        }
    }
}

impl OptimizeView {
    /// The highest risk "apply in one go" reaches in this mode.
    pub fn apply_level_in(&self, mode: UiMode) -> usize {
        let max = match mode {
            UiMode::Base => 1,
            UiMode::Pro => 3,
        };
        usize::from(self.apply_level).min(max)
    }

    /// Whether the badges show their names in this mode.
    pub fn labels(&self, mode: UiMode) -> bool {
        match mode {
            UiMode::Base => self.labels_base,
            UiMode::Pro => self.labels_pro,
        }
    }

    /// The filter in this mode: one Base mode does not offer lists them all.
    pub fn filter_in(&self, mode: UiMode) -> crate::tweaks::TweakFilter {
        if crate::tweaks::TweakFilter::of_mode(mode).contains(&self.filter) {
            self.filter
        } else {
            crate::tweaks::TweakFilter::All
        }
    }
}

/// Where the search opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchBarMode {
    /// In the title bar, with suggestions dropping down below it.
    #[default]
    Top,
    /// A floating panel in the middle of the window.
    Center,
}

/// The small bar on the window's edge that shows where the floating menu
/// opens (10/12/2026, the user's request): its size, or hidden. Hidden, the
/// edge still opens the menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuHandle {
    Hidden,
    Small,
    #[default]
    Medium,
    Large,
}

impl MenuHandle {
    /// Length of the bar in pixels; none when hidden.
    pub fn length(self) -> Option<f32> {
        match self {
            MenuHandle::Hidden => None,
            MenuHandle::Small => Some(40.),
            MenuHandle::Medium => Some(72.),
            MenuHandle::Large => Some(120.),
        }
    }
}

/// Where the navigation menu sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuPosition {
    Left,
    /// A bar under the title bar (the default since 27/11/2026).
    #[default]
    Top,
    Right,
}

/// Interface typefaces. Archivo, JetBrains Mono and OpenDyslexic ship with the
/// app; the others are part of Windows 11.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontChoice {
    #[default]
    Archivo,
    SegoeUi,
    Bahnschrift,
    Verdana,
    JetBrainsMono,
    OpenDyslexic,
}

impl FontChoice {
    pub const ALL: [FontChoice; 6] = [
        FontChoice::Archivo,
        FontChoice::SegoeUi,
        FontChoice::Bahnschrift,
        FontChoice::Verdana,
        FontChoice::JetBrainsMono,
        FontChoice::OpenDyslexic,
    ];

    /// The font family name as the system knows it.
    pub fn family(self) -> &'static str {
        match self {
            FontChoice::Archivo => "Archivo",
            FontChoice::SegoeUi => "Segoe UI",
            FontChoice::Bahnschrift => "Bahnschrift",
            FontChoice::Verdana => "Verdana",
            FontChoice::JetBrainsMono => "JetBrains Mono",
            FontChoice::OpenDyslexic => "OpenDyslexic",
        }
    }
}

/// Text size limits, in percent. 100% means 14 px for normal text.
pub const TEXT_SCALE_MIN: u16 = 50;
pub const TEXT_SCALE_MAX: u16 = 200;
/// The slider's and the − / + buttons' step. Any whole number in between can
/// be typed (since 28/11/2026), so a saved size is no longer snapped to it.
pub const TEXT_SCALE_STEP: u16 = 5;
pub const TEXT_SCALE_DEFAULT: u16 = 100;

/// Reads the text size as a percentage. Settings from version 0.0.1 stored a
/// name ("small", "normal", "large", "larger"); those become 90, 100, 110 and 125.
fn text_scale_from_json<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<u16, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Percent(f64),
        Name(String),
    }
    Ok(match Stored::deserialize(deserializer) {
        Ok(Stored::Percent(percent)) if percent.is_finite() => {
            percent.round().clamp(0.0, 1000.0) as u16
        }
        Ok(Stored::Name(name)) => match name.as_str() {
            "small" => 90,
            "large" => 110,
            "larger" => 125,
            _ => TEXT_SCALE_DEFAULT,
        },
        _ => TEXT_SCALE_DEFAULT,
    })
}

/// Glow strength limits, in percent: 0 is off, 100 the base, 200 the strongest
/// (DESIGN-SYSTEM.md §10).
pub const GLOW_MIN: u16 = 0;
pub const GLOW_MAX: u16 = 200;
pub const GLOW_STEP: u16 = 10;
pub const GLOW_DEFAULT: u16 = 100;

/// Reads the glow as a percentage. Earlier versions stored a name ("full",
/// "soft", "off"); those become 100, 45 and 0.
fn glow_from_json<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u16, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Percent(f64),
        Name(String),
    }
    Ok(match Stored::deserialize(deserializer) {
        Ok(Stored::Percent(percent)) if percent.is_finite() => {
            percent.round().clamp(0.0, 1000.0) as u16
        }
        Ok(Stored::Name(name)) => match name.as_str() {
            "soft" => 45,
            "off" => 0,
            _ => GLOW_DEFAULT,
        },
        _ => GLOW_DEFAULT,
    })
}

/// Reads what the window's X does. An unknown value, of any shape, gives
/// Background and keeps the other settings: the whole value is read first,
/// so the rest of the file still parses.
fn close_action_from_json<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<CloseAction, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// A key combination such as Ctrl+B. Written in settings as "ctrl-b".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    key: [u8; 15],
    key_len: u8,
}

impl Shortcut {
    /// `key` is a key name such as "b", "f5" or "space". At least one of
    /// Ctrl, Alt or Win is required, so typing text never triggers it.
    pub fn new(ctrl: bool, alt: bool, shift: bool, win: bool, key: &str) -> Option<Self> {
        let key = key.to_ascii_lowercase();
        let is_modifier = matches!(
            key.as_str(),
            "control" | "ctrl" | "alt" | "shift" | "win" | "cmd" | "super" | "platform" | "fn"
        );
        // "-" separates the parts in settings, so the minus key is written "minus".
        let key = if key == "-" { "minus".to_string() } else { key };
        let valid = !key.is_empty()
            && key.len() <= 15
            && !key.contains('-')
            && key.chars().all(|c| c.is_ascii_graphic())
            && !is_modifier
            && (ctrl || alt || win);
        if !valid {
            return None;
        }
        let mut bytes = [0u8; 15];
        bytes[..key.len()].copy_from_slice(key.as_bytes());
        Some(Self {
            ctrl,
            alt,
            shift,
            win,
            key: bytes,
            key_len: key.len() as u8,
        })
    }

    pub fn key(&self) -> &str {
        std::str::from_utf8(&self.key[..self.key_len as usize]).unwrap_or_default()
    }

    /// Reads "ctrl-shift-b".
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('-').collect();
        let key = parts.pop()?;
        let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
        for part in parts {
            match part {
                "ctrl" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                "win" => win = true,
                _ => return None,
            }
        }
        Self::new(ctrl, alt, shift, win, key)
    }

    fn modifier_names(&self) -> [(bool, &'static str, &'static str); 4] {
        [
            (self.ctrl, "ctrl", "Ctrl"),
            (self.alt, "alt", "Alt"),
            (self.shift, "shift", "Shift"),
            (self.win, "win", "Win"),
        ]
    }

    /// Writes "ctrl-shift-b".
    pub fn to_text(&self) -> String {
        let mut parts: Vec<&str> = self
            .modifier_names()
            .iter()
            .filter(|(on, _, _)| *on)
            .map(|(_, name, _)| *name)
            .collect();
        parts.push(self.key());
        parts.join("-")
    }

    /// For people: "Ctrl + Shift + B".
    pub fn label(&self) -> String {
        let mut parts: Vec<String> = self
            .modifier_names()
            .iter()
            .filter(|(on, _, _)| *on)
            .map(|(_, _, label)| label.to_string())
            .collect();
        let mut chars = self.key().chars();
        let key = match chars.next() {
            _ if self.key() == "minus" => "-".to_string(),
            Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
            None => String::new(),
        };
        parts.push(key);
        parts.join(" + ")
    }

    pub fn matches(&self, ctrl: bool, alt: bool, shift: bool, win: bool, key: &str) -> bool {
        self.ctrl == ctrl
            && self.alt == alt
            && self.shift == shift
            && self.win == win
            && same_key(self.key(), key)
    }
}

/// The same key, also for the names GPUI and the settings use differently.
fn same_key(stored: &str, pressed: &str) -> bool {
    let normal = |key: &str| match key {
        "-" | "minus" => "minus".to_string(),
        "+" | "=" => "plus".to_string(),
        key => key.to_ascii_lowercase(),
    };
    normal(stored) == normal(pressed)
}

/// The things a keyboard shortcut can do; each can be changed in Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    /// The menu button's action: next menu style (the name is older).
    FloatingMenu,
    Search,
    Undo,
    Back,
    Forward,
    ZoomIn,
    ZoomOut,
    ZoomReset,
}

impl ShortcutAction {
    pub const ALL: [ShortcutAction; 8] = [
        ShortcutAction::FloatingMenu,
        ShortcutAction::Search,
        ShortcutAction::Undo,
        ShortcutAction::Back,
        ShortcutAction::Forward,
        ShortcutAction::ZoomIn,
        ShortcutAction::ZoomOut,
        ShortcutAction::ZoomReset,
    ];

    pub fn default_shortcut(self) -> Shortcut {
        let text = match self {
            ShortcutAction::FloatingMenu => "ctrl-s",
            ShortcutAction::Search => "ctrl-t",
            ShortcutAction::Undo => "ctrl-z",
            ShortcutAction::Back => "alt-left",
            ShortcutAction::Forward => "alt-right",
            ShortcutAction::ZoomIn => "ctrl-=",
            ShortcutAction::ZoomOut => "ctrl-minus",
            ShortcutAction::ZoomReset => "ctrl-0",
        };
        Shortcut::parse(text).expect("valid default shortcut")
    }
}

/// The keyboard shortcuts besides the floating menu's (`Settings::menu_shortcut`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    pub search: Shortcut,
    pub undo: Shortcut,
    pub back: Shortcut,
    pub forward: Shortcut,
    pub zoom_in: Shortcut,
    pub zoom_out: Shortcut,
    pub zoom_reset: Shortcut,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            search: ShortcutAction::Search.default_shortcut(),
            undo: ShortcutAction::Undo.default_shortcut(),
            back: ShortcutAction::Back.default_shortcut(),
            forward: ShortcutAction::Forward.default_shortcut(),
            zoom_in: ShortcutAction::ZoomIn.default_shortcut(),
            zoom_out: ShortcutAction::ZoomOut.default_shortcut(),
            zoom_reset: ShortcutAction::ZoomReset.default_shortcut(),
        }
    }
}

impl Default for Shortcut {
    /// Ctrl+S: the floating menu's key (the user's choice, 26/11/2026).
    fn default() -> Self {
        Self::new(true, false, false, false, "s").expect("valid default shortcut")
    }
}

impl Serialize for Shortcut {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_text())
    }
}

impl<'de> Deserialize<'de> for Shortcut {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(Shortcut::parse(&text).unwrap_or_default())
    }
}

/// Allowed animation speeds, from half speed to double speed.
pub const ANIMATION_SPEEDS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

/// Width limits of the full side menu, in pixels. Dragging the edge below the
/// minimum switches the menu to icons only.
pub const SIDEBAR_WIDTH_MIN: u32 = 200;
pub const SIDEBAR_WIDTH_MAX: u32 = 300;
pub const SIDEBAR_WIDTH_DEFAULT: u32 = 248;

/// Allowed monitor refresh intervals, in milliseconds.
pub const REFRESH_INTERVALS_MS: [u32; 4] = [500, 1000, 2000, 5000];

/// Which parts to export, and whether the app keeps a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransferView {
    pub parts: crate::transfer::Parts,
    pub in_app: bool,
}

impl Default for TransferView {
    fn default() -> Self {
        Self {
            parts: Default::default(),
            in_app: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    /// How simple or technical the explanations are (since 0.3.0).
    pub explain: ExplainLevel,
    pub theme: ThemeChoice,
    /// The New Year theme, over the theme chosen (since 0.5.1).
    pub party: bool,
    /// Its fireworks flash. Off, only the sparks stay.
    pub party_flashes: bool,
    /// The user read that it flashes, before the first time.
    pub party_told: bool,
    /// The Home no longer offers the theme in its days.
    pub party_offer_closed: bool,
    /// The app's color (since 0.4.0).
    pub accent: Accent,
    /// Rows and cards closer together (since 0.4.0).
    pub compact_rows: bool,
    pub mode: UiMode,
    pub animations: AnimationLevel,
    /// Multiplier for every animation: 2.0 plays twice as fast.
    pub animation_speed: f32,
    /// The mouse wheel glides the pages instead of jumping (since 28/11/2026;
    /// off by default that evening, on since 0.4.0: both the user's choices).
    /// Saved under a new name: the files of that day hold the first default,
    /// which the user never chose, under the old one; it is ignored.
    #[serde(rename = "smooth_scrolling")]
    pub smooth_scroll: bool,
    /// AFLA TWEAKS starts when the user signs in to Windows (28/11/2026,
    /// the user's request; off by default).
    pub start_with_windows: bool,
    /// ...and then opens minimized in the taskbar, without the focus.
    pub start_in_background: bool,
    /// The page shown when the app opens (since 0.4.0).
    pub start_page: StartPage,
    /// Closing the window while a job is running asks first (since 0.4.0).
    pub confirm_close: bool,
    /// Which notifications arrive (since 0.4.0).
    pub notify: NotifyOptions,
    /// Days the activity log keeps, one of [`LOG_DAYS`] (since 0.4.0).
    pub log_days: u16,
    pub temperature: TemperatureUnit,
    /// The temperature of each core, read through PawnIO (since 0.4.0).
    pub core_temps: bool,
    /// What the window's X does: AFLA TWEAKS stays in the notification area
    /// (the default), or ends, icon included.
    #[serde(deserialize_with = "close_action_from_json")]
    pub close_action: CloseAction,
    /// One click on the icon by the clock opens the app; off, a double click.
    pub tray_single_click: bool,
    /// The notice "AFLA TWEAKS is still running" was shown: the first time
    /// the X kept the app running. Missing in older files, so it reads false.
    pub tray_hint_shown: bool,
    pub refresh_ms: u32,
    pub sidebar: SidebarMode,
    /// Width of the full side menu in pixels, set by dragging its edge.
    pub sidebar_width: u32,
    /// The full side menu is just as wide as its longest name (new users, until
    /// the edge is dragged). Missing in older files, which keep their width.
    #[serde(default)]
    pub sidebar_fit: bool,
    pub search_bar: SearchBarMode,
    pub menu_position: MenuPosition,
    /// The docked style (full or icons) to go back to when the floating menu is turned off.
    pub docked_style: SidebarMode,
    /// The floating menu's bar on the window's edge (since 10/12/2026).
    #[serde(default)]
    pub menu_handle: MenuHandle,
    pub font: FontChoice,
    /// Size of text, spacing and controls, in percent (25-200; 100 = 14 px text).
    #[serde(alias = "text_size", deserialize_with = "text_scale_from_json")]
    pub text_scale: u16,
    /// Moves the menu to its next style (full, icons only, floating).
    pub menu_shortcut: Shortcut,
    pub menu_shortcut_enabled: bool,
    /// Which title bar buttons show, and in what order.
    pub title_bar: TitleBarLayout,
    /// What the home page shows.
    pub home: HomeOptions,
    /// Automatic or manual update check.
    pub updates: UpdateMode,
    /// Permissions to use the Internet (PRD §6.8). Kept when a preset is applied.
    #[serde(default)]
    pub internet: InternetPermissions,
    /// Strength of the red glow in percent (0-200; 100 is the base).
    #[serde(deserialize_with = "glow_from_json")]
    pub glow: u16,
    /// The line under the title bar (none until the user picks one).
    #[serde(default)]
    pub title_line: TitleLine,
    /// Automatic backups and their limits.
    pub backups: BackupOptions,
    /// The other keyboard shortcuts.
    pub shortcuts: Shortcuts,
    /// The Processes page: column order and which processes it lists.
    pub processes: ProcessView,
    /// The Programs page: whether it shows the programs' icons.
    pub programs: ProgramsView,
    /// The Services page: its filters and order (since 0.3.0).
    pub services: crate::services::ServicesView,
    /// Filters and order of the Scheduled tasks page.
    pub tasks: crate::tasks::TasksView,
    /// The Personalization page: its part and the preview (since 0.4.0).
    pub look: crate::look::LookView,
    /// What the Power page shows.
    pub power: crate::power::PowerView,
    /// Tab, log and filters of the Diagnostics page.
    pub diagnostics: crate::events::DiagnosticsView,
    /// How the Disk space page was left (since 0.3.0).
    pub storage: crate::storage::StorageView,
    /// Drive, file and repetitions of the Disk test page (since 0.5.0).
    pub disk_test: crate::disk_test::DiskTestView,
    /// The part of the Keyboard page (since 0.5.0).
    pub keyboard_view: crate::input::KeyboardView,
    /// Its keys change inside the keyboard and not in Windows (since 0.5.0).
    pub keys_inside: bool,
    /// The user wants the app to change the keys of a keyboard, or the buttons
    /// of a mouse, that it doesn't support yet (since 0.5.0).
    pub keys_by_app: bool,
    pub buttons_by_app: bool,
    /// The filter of the supported devices (since 0.5.0).
    pub supported: crate::input::Proof,
    /// The part of the Mouse page (since 0.5.0).
    pub mouse_view: crate::input::MouseView,
    /// The settings beside its drawing (since 0.5.0).
    pub mouse_group: crate::input::MouseGroup,
    /// The keyboard that page draws (since 0.5.0).
    pub board: crate::board::Board,
    /// How the lights of an ASUS keyboard were set last: the keyboard never
    /// says it (since 0.5.0).
    pub asus_glow: Option<crate::key_lights::AsusGlow>,
    /// The same for an ASUS keyboard sold by itself (since 0.5.0).
    pub asus_board: Option<crate::key_lights::AsusGlow>,
    /// The colors kept in the color picker, the newest first (since 0.5.0).
    pub saved_colors: crate::hsv::Saved,
    /// Days of the chart of the mouse's battery: 1, 7 or 30 (since 0.5.0).
    pub battery_days: u8,
    /// The icon by the clock with the mouse's battery (since 0.5.0).
    pub battery_icon: crate::battery_icon::Look,
    /// How the Live monitor page was left (since 0.3.0).
    pub monitor: crate::monitor::MonitorView,
    /// How the Optimization page lays out its optimizations (since 28/11/2026).
    pub optimize_layout: ViewLayout,
    /// The Optimization page's filter and badge names (since 9/12/2026).
    #[serde(default)]
    pub optimize: OptimizeView,
    /// The Cleanup page: which items are ticked (PRD §6.3).
    #[serde(default)]
    pub cleanup: crate::cleanup::CleanupChoice,
    /// What the last export held, for the next one (since 0.4.0).
    pub transfer: TransferView,
    /// The Logs page's filters (tag, outcome).
    pub logs: LogFilter,
    /// 1 once the floating menu's old default (Ctrl+B) moved to Ctrl+S.
    /// Missing in files from before that change, so it reads as 0 there.
    #[serde(default)]
    pub shortcuts_version: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            explain: ExplainLevel::default(),
            theme: ThemeChoice::default(),
            party: false,
            party_flashes: true,
            party_told: false,
            party_offer_closed: false,
            accent: Accent::default(),
            compact_rows: false,
            mode: UiMode::default(),
            animations: AnimationLevel::default(),
            animation_speed: 1.0,
            smooth_scroll: true,
            start_with_windows: false,
            start_in_background: true,
            start_page: StartPage::default(),
            confirm_close: true,
            notify: NotifyOptions::default(),
            log_days: 0,
            temperature: TemperatureUnit::default(),
            core_temps: false,
            close_action: CloseAction::Background,
            tray_single_click: false,
            tray_hint_shown: false,
            refresh_ms: 1000,
            sidebar: SidebarMode::default(),
            sidebar_width: SIDEBAR_WIDTH_DEFAULT,
            sidebar_fit: true,
            search_bar: SearchBarMode::default(),
            menu_position: MenuPosition::default(),
            docked_style: SidebarMode::Expanded,
            menu_handle: MenuHandle::default(),
            font: FontChoice::default(),
            text_scale: TEXT_SCALE_DEFAULT,
            menu_shortcut: Shortcut::default(),
            menu_shortcut_enabled: true,
            title_bar: TitleBarLayout::default(),
            home: HomeOptions::default(),
            updates: UpdateMode::default(),
            internet: InternetPermissions::default(),
            glow: GLOW_DEFAULT,
            title_line: TitleLine::None,
            backups: BackupOptions::default(),
            shortcuts: Shortcuts::default(),
            processes: ProcessView::default(),
            programs: ProgramsView::default(),
            services: Default::default(),
            tasks: Default::default(),
            look: Default::default(),
            power: Default::default(),
            diagnostics: Default::default(),
            storage: Default::default(),
            disk_test: Default::default(),
            keyboard_view: Default::default(),
            keys_inside: false,
            keys_by_app: false,
            buttons_by_app: false,
            supported: Default::default(),
            mouse_view: Default::default(),
            mouse_group: Default::default(),
            board: Default::default(),
            asus_glow: None,
            asus_board: None,
            saved_colors: Default::default(),
            battery_days: 1,
            battery_icon: Default::default(),
            monitor: Default::default(),
            optimize_layout: ViewLayout::default(),
            optimize: OptimizeView::default(),
            cleanup: crate::cleanup::CleanupChoice::default(),
            transfer: TransferView::default(),
            logs: LogFilter::default(),
            shortcuts_version: 1,
        }
    }
}

impl Settings {
    /// Allows a use of the Internet, or not. The icons then show too: the
    /// permission alone would change nothing.
    pub fn allow(&mut self, what: InternetUse, on: bool) {
        let consent = if on {
            Consent::Allowed
        } else {
            Consent::NotNow
        };
        self.internet.set(what, consent);
        if on && what == InternetUse::Icons {
            self.programs.icons = true;
        }
    }

    /// The first setup shows as on every use the user didn't turn off, and
    /// going on accepts them.
    pub fn accept_the_shown(&mut self) {
        for what in InternetUse::ALL {
            if self.internet.get(what) == Consent::Unasked {
                self.allow(what, true);
            }
        }
    }

    /// Snaps values edited by hand back to the allowed choices.
    pub fn sanitized(mut self) -> Self {
        self.animation_speed = nearest(&ANIMATION_SPEEDS, self.animation_speed);
        if !REFRESH_INTERVALS_MS.contains(&self.refresh_ms) {
            self.refresh_ms = 1000;
        }
        self.text_scale = self.text_scale.clamp(TEXT_SCALE_MIN, TEXT_SCALE_MAX);
        self.glow = self.glow.clamp(GLOW_MIN, GLOW_MAX);
        self.sidebar_width = self
            .sidebar_width
            .clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX);
        if self.docked_style == SidebarMode::Floating {
            self.docked_style = SidebarMode::Expanded;
        }
        if !LOG_DAYS.contains(&self.log_days) {
            self.log_days = 0;
        }
        self.backups = self.backups.sanitized();
        self.monitor = self.monitor.sanitized();
        self.disk_test = self.disk_test.sanitized();
        if ![1, 7, 30].contains(&self.battery_days) {
            self.battery_days = 1;
        }
        // Ctrl+B was the floating menu's default until 26/11/2026; now it is Ctrl+S.
        if self.shortcuts_version < 1 {
            if self.menu_shortcut == Shortcut::parse("ctrl-b").expect("valid") {
                self.menu_shortcut = Shortcut::default();
            }
            self.shortcuts_version = 1;
        }
        self
    }

    /// Text size as a multiplier: 1.0 at 100%.
    pub fn text_factor(&self) -> f32 {
        f32::from(self.text_scale) / 100.0
    }

    /// Multiplies the strength of every glow: 1.0 at 100%.
    pub fn glow_factor(&self) -> f32 {
        f32::from(self.glow) / 100.0
    }

    /// The keys of a shortcut.
    pub fn shortcut(&self, action: ShortcutAction) -> Shortcut {
        let mut copy = *self;
        *copy.shortcut_mut(action)
    }

    fn shortcut_mut(&mut self, action: ShortcutAction) -> &mut Shortcut {
        let keys = &mut self.shortcuts;
        match action {
            ShortcutAction::FloatingMenu => &mut self.menu_shortcut,
            ShortcutAction::Search => &mut keys.search,
            ShortcutAction::Undo => &mut keys.undo,
            ShortcutAction::Back => &mut keys.back,
            ShortcutAction::Forward => &mut keys.forward,
            ShortcutAction::ZoomIn => &mut keys.zoom_in,
            ShortcutAction::ZoomOut => &mut keys.zoom_out,
            ShortcutAction::ZoomReset => &mut keys.zoom_reset,
        }
    }

    /// Gives `action` new keys. If another action had them, it takes the old
    /// keys of `action` (they swap); returns true when that happened.
    pub fn set_shortcut(&mut self, action: ShortcutAction, keys: Shortcut) -> bool {
        let old = self.shortcut(action);
        let other = ShortcutAction::ALL
            .into_iter()
            .find(|other| *other != action && self.shortcut(*other) == keys);
        if let Some(other) = other {
            *self.shortcut_mut(other) = old;
        }
        *self.shortcut_mut(action) = keys;
        if action == ShortcutAction::FloatingMenu {
            self.menu_shortcut_enabled = true;
        }
        other.is_some()
    }

    /// The action of the keys pressed, if any (the floating menu's only while
    /// its shortcut is on).
    pub fn action_for(
        &self,
        ctrl: bool,
        alt: bool,
        shift: bool,
        win: bool,
        key: &str,
    ) -> Option<ShortcutAction> {
        ShortcutAction::ALL.into_iter().find(|action| {
            (*action != ShortcutAction::FloatingMenu || self.menu_shortcut_enabled)
                && self.shortcut(*action).matches(ctrl, alt, shift, win, key)
        })
    }

    /// The menu style after this one: full, icons only, floating, then full again.
    pub fn next_menu_style(&self) -> SidebarMode {
        match self.sidebar {
            SidebarMode::Expanded => SidebarMode::Compact,
            SidebarMode::Compact => SidebarMode::Floating,
            SidebarMode::Floating => SidebarMode::Expanded,
        }
    }

    /// Menu button and its shortcut: moves to the next style (`next_menu_style`).
    /// Floating remembers the docked style it came from.
    pub fn cycle_menu_style(&mut self) {
        let next = self.next_menu_style();
        if next == SidebarMode::Floating {
            self.docked_style = self.sidebar;
        }
        self.sidebar = next;
    }

    /// Floating menu on or off, remembering the docked style to go back to.
    pub fn toggle_floating(&mut self) {
        if self.sidebar == SidebarMode::Floating {
            self.sidebar = self.docked_style;
        } else {
            self.docked_style = self.sidebar;
            self.sidebar = SidebarMode::Floating;
        }
    }

    /// What draws on the keyboard needs of them.
    pub fn key_show(&self) -> crate::key_show::Show {
        crate::key_show::Show {
            glow: self.asus_glow,
            cores: self.core_temps && self.mode == UiMode::Pro,
        }
    }

    /// Reads settings, falling back to defaults when the text is not valid.
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str::<Settings>(text)
            .unwrap_or_default()
            .sanitized()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

fn nearest(choices: &[f32], value: f32) -> f32 {
    if !value.is_finite() {
        return 1.0;
    }
    choices
        .iter()
        .copied()
        .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
        .unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn going_on_accepts_what_was_not_turned_off() {
        let mut settings = Settings::default();
        settings.allow(InternetUse::Icons, false);
        settings.accept_the_shown();
        for what in InternetUse::ALL {
            let on = what != InternetUse::Icons;
            assert_eq!(settings.internet.get(what).allowed(), on, "{what:?}");
        }
    }

    #[test]
    fn the_permission_for_the_icons_shows_them() {
        let mut settings = Settings::default();
        settings.programs.icons = false;
        settings.accept_the_shown();
        assert!(settings.programs.icons);
        // Hidden later from their own page, they stay hidden.
        settings.programs.icons = false;
        settings.accept_the_shown();
        assert!(!settings.programs.icons);
        settings.allow(InternetUse::Icons, false);
        assert!(!settings.programs.icons);
    }

    #[test]
    fn smooth_scrolling_starts_on_and_the_old_saved_default_is_ignored() {
        assert!(Settings::default().smooth_scroll);
        assert!(Settings::from_json(r#"{"smooth_scroll": false}"#).smooth_scroll);
        assert!(!Settings::from_json(r#"{"smooth_scrolling": false}"#).smooth_scroll);
    }

    #[test]
    fn round_trips_through_json() {
        let settings = Settings {
            language: Language::En,
            explain: ExplainLevel::Technical,
            theme: ThemeChoice::Light,
            party: true,
            party_flashes: false,
            party_told: true,
            party_offer_closed: true,
            accent: Accent::Custom(Rgb([0x12, 0x34, 0xAB])),
            compact_rows: true,
            mode: UiMode::Pro,
            animations: AnimationLevel::Minimal,
            animation_speed: 1.5,
            smooth_scroll: true,
            start_with_windows: true,
            start_in_background: false,
            start_page: StartPage::Last,
            confirm_close: false,
            notify: NotifyOptions {
                sound: false,
                programs: false,
                ..NotifyOptions::default()
            },
            log_days: 30,
            temperature: TemperatureUnit::Fahrenheit,
            core_temps: true,
            close_action: CloseAction::Exit,
            tray_single_click: true,
            tray_hint_shown: true,
            refresh_ms: 2000,
            sidebar: SidebarMode::Floating,
            sidebar_width: 300,
            sidebar_fit: false,
            search_bar: SearchBarMode::Center,
            menu_position: MenuPosition::Right,
            docked_style: SidebarMode::Compact,
            menu_handle: MenuHandle::Large,
            font: FontChoice::Bahnschrift,
            text_scale: 135,
            menu_shortcut: Shortcut::parse("ctrl-shift-m").unwrap(),
            menu_shortcut_enabled: false,
            title_bar: {
                let mut layout = TitleBarLayout::default();
                layout.set_visible(crate::title_bar::TitleItem::Downloads, false);
                layout
            },
            home: HomeOptions {
                search: false,
                help_hint: false,
                ..HomeOptions::default()
            },
            updates: UpdateMode::Manual,
            internet: InternetPermissions::default(),
            glow: 45,
            title_line: TitleLine::Red,
            backups: BackupOptions::default(),
            shortcuts: Shortcuts::default(),
            processes: ProcessView {
                filter: crate::processes::ProcessFilter::NotWindows,
                ..ProcessView::default()
            },
            monitor: crate::monitor::MonitorView {
                complete: true,
                cores: true,
                bits: true,
                seconds: 300,
            },
            keyboard_view: crate::input::KeyboardView::Lights,
            keys_inside: true,
            keys_by_app: true,
            buttons_by_app: true,
            supported: crate::input::Proof::Verified,
            mouse_view: crate::input::MouseView::Games,
            mouse_group: crate::input::MouseGroup::Pointer,
            battery_days: 7,
            battery_icon: crate::battery_icon::Look {
                theme: crate::battery_icon::Theme::Ring,
                colors: false,
                ..Default::default()
            },
            asus_glow: Some(crate::key_lights::AsusGlow {
                drawn: Some(crate::key_show::Drawn::Gradient),
                color: 0x55ff,
                ..Default::default()
            }),
            asus_board: Some(crate::key_lights::AsusGlow {
                effect: crate::key_lights::AsusEffect::Rain,
                level: 1,
                ..Default::default()
            }),
            saved_colors: crate::hsv::Saved::default().keep(Rgb([0x12, 0x34, 0xAB])),
            board: crate::board::Board {
                kind: Some(crate::board::Switches::Magnetic),
                layout: Some(0x0409),
                size: crate::board::Size::NoNumbers,
                shape: Some(crate::board::Shape::Ansi),
            },
            disk_test: crate::disk_test::DiskTestView {
                drive: Some('D'),
                size_mib: 256,
                repeats: 5,
                across: true,
            },
            storage: crate::storage::StorageView {
                sort: crate::storage::StorageSort::Name,
                reversed: true,
                drive: Some('D'),
                extra: [Some('D'), None, None, None, None, None, None, None],
                style: crate::storage::StorageStyle::Map,
                preview: true,
                hide_extensions: true,
                hide_hidden: true,
                hide_system: true,
            },
            power: crate::power::PowerView {
                all: true,
                hidden: false,
            },
            diagnostics: crate::events::DiagnosticsView {
                tab: crate::events::DiagnosticsTab::Events,
                grouped: true,
                ..Default::default()
            },
            look: crate::look::LookView {
                tab: crate::look::LookTab::Files,
                no_preview: true,
            },
            tasks: crate::tasks::TasksView {
                filter: crate::tasks::TaskFilter::Failed,
                ..Default::default()
            },
            services: crate::services::ServicesView {
                start: Some(crate::services::StartKind::Manual),
                reversed: true,
                ..Default::default()
            },
            programs: ProgramsView {
                icons: true,
                installed_view: true,
                installed_filter: crate::winget::InstalledFilter::Updates,
                installed_layout: ViewLayout::Tiles,
                terms_accepted: true,
                install_mode: crate::winget::InstallMode::PerProgram,
                installed_sort: crate::winget::InstalledSort::Size,
                skip_leftovers: true,
                components: crate::winget::Components::Only,
                installed_reversed: true,
                ..ProgramsView::default()
            },
            optimize_layout: ViewLayout::Grid,
            optimize: OptimizeView::default(),
            cleanup: crate::cleanup::CleanupChoice {
                user_temp: false,
                thumbnails: true,
                ..crate::cleanup::CleanupChoice::default()
            },
            transfer: TransferView {
                parts: crate::transfer::Parts::NONE,
                in_app: false,
            },
            logs: LogFilter {
                tag: Some(crate::log::LogTag::Backup),
                outcome: None,
            },
            shortcuts_version: 1,
        };
        assert_eq!(Settings::from_json(&settings.to_json()), settings);
    }

    #[test]
    fn invalid_json_gives_defaults() {
        assert_eq!(Settings::from_json("not json"), Settings::default());
    }

    #[test]
    fn old_files_get_the_optimization_view_defaults() {
        let old = Settings::from_json(r#"{ "optimize_layout": "grid" }"#);
        assert_eq!(old.optimize_layout, ViewLayout::Grid);
        assert_eq!(old.optimize, OptimizeView::default());
        assert!(old.optimize.labels(UiMode::Base));
        assert!(!old.optimize.labels(UiMode::Pro));
    }

    #[test]
    fn the_optimization_view_survives_a_restart() {
        let mut settings = Settings::default();
        settings.optimize.filter = crate::tweaks::TweakFilter::Reverted;
        settings.optimize.labels_pro = true;
        settings.optimize.labels_base = false;
        settings.optimize.apply_level = 2;
        let again = Settings::from_json(&settings.to_json());
        assert_eq!(again.optimize, settings.optimize);
        // A Pro-only filter lists everything in Base mode.
        assert_eq!(
            again.optimize.filter_in(UiMode::Base),
            crate::tweaks::TweakFilter::All
        );
        assert_eq!(
            again.optimize.filter_in(UiMode::Pro),
            crate::tweaks::TweakFilter::Reverted
        );
        // Base mode reaches the low risk at most.
        settings.optimize.apply_level = 3;
        assert_eq!(settings.optimize.apply_level_in(UiMode::Base), 1);
        assert_eq!(settings.optimize.apply_level_in(UiMode::Pro), 3);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let settings = Settings::from_json(r#"{ "language": "en" }"#);
        assert_eq!(settings.language, Language::En);
        assert_eq!(settings.mode, UiMode::Base);
    }

    #[test]
    fn out_of_range_values_snap_to_allowed_choices() {
        let settings = Settings::from_json(r#"{ "animation_speed": 7.0, "refresh_ms": 3 }"#);
        assert_eq!(settings.animation_speed, 2.0);
        assert_eq!(settings.refresh_ms, 1000);
    }

    #[test]
    fn old_files_keep_their_menu_width_new_ones_fit() {
        let old = Settings::from_json(r#"{ "sidebar_width": 260 }"#);
        assert!(!old.sidebar_fit);
        assert_eq!(old.sidebar_width, 260);
        assert!(Settings::default().sidebar_fit);
        assert_eq!(Settings::default().menu_position, MenuPosition::Top);
    }

    #[test]
    fn menu_width_stays_within_limits() {
        let wide = Settings::from_json(r#"{ "sidebar_width": 420 }"#);
        assert_eq!(wide.sidebar_width, SIDEBAR_WIDTH_MAX);
        let narrow = Settings::from_json(r#"{ "sidebar_width": 40 }"#);
        assert_eq!(narrow.sidebar_width, SIDEBAR_WIDTH_MIN);
    }

    #[test]
    fn the_x_keeps_the_app_running_and_the_hint_is_not_shown_yet() {
        let settings = Settings::default();
        assert_eq!(settings.close_action, CloseAction::Background);
        assert!(!settings.tray_hint_shown);
        let json = settings.to_json();
        assert!(json.contains(r#""close_action": "background""#));
        assert!(json.contains(r#""tray_hint_shown": false"#));
    }

    #[test]
    fn older_files_get_the_close_action_defaults() {
        let old = Settings::from_json(r#"{ "language": "en", "start_with_windows": true }"#);
        assert_eq!(old.close_action, CloseAction::Background);
        assert!(!old.tray_hint_shown);
        assert_eq!(old.language, Language::En);
        assert!(old.start_with_windows);
        let exit = Settings::from_json(r#"{ "close_action": "exit", "tray_hint_shown": true }"#);
        assert_eq!(exit.close_action, CloseAction::Exit);
        assert!(exit.tray_hint_shown);
        let background = Settings::from_json(r#"{ "close_action": "background" }"#);
        assert_eq!(background.close_action, CloseAction::Background);
    }

    #[test]
    fn the_accent_is_a_name_or_a_color_and_a_wrong_one_resets_only_itself() {
        for (value, accent) in [
            (r#""red""#, Accent::Red),
            (r#""green""#, Accent::Green),
            (r##""#3366FF""##, Accent::Custom(Rgb([0x33, 0x66, 0xFF]))),
            (r#""banana""#, Accent::Red),
            ("7", Accent::Red),
            ("null", Accent::Red),
        ] {
            let read = Settings::from_json(&format!(
                r#"{{ "language": "en", "accent": {value}, "compact_rows": true }}"#
            ));
            assert_eq!(read.accent, accent, "{value}");
            assert_eq!(read.language, Language::En);
            assert!(read.compact_rows);
        }
    }

    #[test]
    fn an_unknown_close_action_resets_only_itself() {
        for value in [
            r#""banana""#,
            "42",
            "-1",
            "null",
            "true",
            "[1, 2]",
            r#"{ "x": 1 }"#,
        ] {
            let settings = Settings::from_json(&format!(
                r#"{{ "mode": "pro", "close_action": {value}, "language": "en", "tray_hint_shown": true }}"#
            ));
            assert_eq!(settings.close_action, CloseAction::Background, "{value}");
            assert_eq!(settings.mode, UiMode::Pro, "{value}");
            assert_eq!(settings.language, Language::En, "{value}");
            assert!(settings.tray_hint_shown, "{value}");
        }
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;

    #[test]
    fn reads_and_writes_shortcuts() {
        let shortcut = Shortcut::parse("ctrl-shift-m").unwrap();
        assert!(shortcut.ctrl && shortcut.shift && !shortcut.alt);
        assert_eq!(shortcut.key(), "m");
        assert_eq!(shortcut.to_text(), "ctrl-shift-m");
        assert_eq!(shortcut.label(), "Ctrl + Shift + M");
        assert_eq!(Shortcut::parse("alt-f5").unwrap().label(), "Alt + F5");
    }

    #[test]
    fn shortcut_needs_a_modifier_and_a_real_key() {
        assert!(Shortcut::parse("b").is_none());
        assert!(Shortcut::parse("shift-b").is_none());
        assert!(Shortcut::parse("ctrl-shift").is_none());
        assert!(Shortcut::parse("ctrl--").is_none());
        assert!(Shortcut::parse("hyper-b").is_none());
    }

    #[test]
    fn shortcut_matches_the_same_keys_only() {
        let shortcut = Shortcut::default();
        assert!(shortcut.matches(true, false, false, false, "S"));
        assert!(!shortcut.matches(true, false, true, false, "s"));
    }

    #[test]
    fn default_shortcuts_and_the_minus_key() {
        assert_eq!(Shortcuts::default().search.label(), "Ctrl + T");
        assert_eq!(Shortcuts::default().undo.label(), "Ctrl + Z");
        let zoom_out = ShortcutAction::ZoomOut.default_shortcut();
        assert_eq!(zoom_out.label(), "Ctrl + -");
        assert!(zoom_out.matches(true, false, false, false, "-"));
        assert_eq!(Shortcut::parse(&zoom_out.to_text()), Some(zoom_out));
        // Ctrl + = and Ctrl + + are the same key for zooming in.
        let zoom_in = ShortcutAction::ZoomIn.default_shortcut();
        assert!(zoom_in.matches(true, false, false, false, "+"));
    }

    #[test]
    fn shortcuts_swap_instead_of_clashing() {
        let mut settings = Settings::default();
        let ctrl_z = settings.shortcut(ShortcutAction::Undo);
        let swapped = settings.set_shortcut(ShortcutAction::Search, ctrl_z);
        assert!(swapped);
        assert_eq!(settings.shortcut(ShortcutAction::Search), ctrl_z);
        assert_eq!(settings.shortcut(ShortcutAction::Undo).label(), "Ctrl + T");
        assert_eq!(
            settings.action_for(true, false, false, false, "z"),
            Some(ShortcutAction::Search)
        );
        settings.menu_shortcut_enabled = false;
        assert_eq!(settings.action_for(true, false, false, false, "s"), None);
    }

    #[test]
    fn the_old_floating_menu_default_moves_to_ctrl_s() {
        let old = Settings::from_json(r#"{ "menu_shortcut": "ctrl-b" }"#);
        assert_eq!(old.menu_shortcut.label(), "Ctrl + S");
        let chosen =
            Settings::from_json(r#"{ "menu_shortcut": "ctrl-b", "shortcuts_version": 1 }"#);
        assert_eq!(chosen.menu_shortcut.label(), "Ctrl + B");
    }

    #[test]
    fn broken_shortcut_in_file_falls_back_to_default() {
        let settings = Settings::from_json(r#"{ "menu_shortcut": "nonsense" }"#);
        assert_eq!(settings.menu_shortcut, Shortcut::default());
    }

    #[test]
    fn floating_toggle_returns_to_the_docked_style() {
        let mut settings = Settings {
            sidebar: SidebarMode::Compact,
            ..Settings::default()
        };
        settings.toggle_floating();
        assert_eq!(settings.sidebar, SidebarMode::Floating);
        settings.toggle_floating();
        assert_eq!(settings.sidebar, SidebarMode::Compact);
    }

    #[test]
    fn menu_button_cycles_full_icons_floating() {
        let mut settings = Settings::default();
        assert_eq!(settings.sidebar, SidebarMode::Expanded);
        settings.cycle_menu_style();
        assert_eq!(settings.sidebar, SidebarMode::Compact);
        settings.cycle_menu_style();
        assert_eq!(settings.sidebar, SidebarMode::Floating);
        // Floating remembers the icons style it came from.
        assert_eq!(settings.docked_style, SidebarMode::Compact);
        assert_eq!(settings.next_menu_style(), SidebarMode::Expanded);
        settings.cycle_menu_style();
        assert_eq!(settings.sidebar, SidebarMode::Expanded);
        assert_ne!(settings.docked_style, SidebarMode::Floating);
    }
}

#[cfg(test)]
mod size_and_motion_tests {
    use super::*;

    #[test]
    fn old_text_size_names_become_percentages() {
        let read =
            |name: &str| Settings::from_json(&format!(r#"{{ "text_size": "{name}" }}"#)).text_scale;
        assert_eq!(read("small"), 90);
        assert_eq!(read("normal"), 100);
        assert_eq!(read("large"), 110);
        assert_eq!(read("larger"), 125);
        assert_eq!(read("nonsense"), 100);
    }

    #[test]
    fn text_scale_keeps_typed_values_within_limits() {
        let read = |value: &str| {
            Settings::from_json(&format!(r#"{{ "text_scale": {value} }}"#)).text_scale
        };
        assert_eq!(read("100"), 100);
        assert_eq!(read("117"), 117);
        assert_eq!(read("118"), 118);
        assert_eq!(read("5"), TEXT_SCALE_MIN);
        assert_eq!(read("900"), TEXT_SCALE_MAX);
        assert_eq!(read("-3"), TEXT_SCALE_MIN);
        assert_eq!(read("\"big\""), 100);
    }

    #[test]
    fn old_glow_names_become_percentages() {
        let read = |value: &str| Settings::from_json(&format!(r#"{{ "glow": {value} }}"#)).glow;
        assert_eq!(read("\"full\""), 100);
        assert_eq!(read("\"soft\""), 45);
        assert_eq!(read("\"off\""), 0);
        assert_eq!(read("\"nonsense\""), 100);
        assert_eq!(read("170"), 170);
        assert_eq!(read("900"), GLOW_MAX);
        assert_eq!(Settings::from_json("{}").glow, GLOW_DEFAULT);
    }

    #[test]
    fn text_scale_is_written_under_its_new_name() {
        let json = Settings::default().to_json();
        assert!(json.contains("\"text_scale\": 100"));
        assert!(!json.contains("text_size"));
    }

    #[test]
    fn automatic_animations_follow_windows() {
        assert_eq!(Settings::default().animations, AnimationLevel::Full);
        assert_eq!(AnimationLevel::Auto.resolve(true), AnimationLevel::Full);
        assert_eq!(AnimationLevel::Auto.resolve(false), AnimationLevel::Off);
        assert_eq!(
            AnimationLevel::Minimal.resolve(false),
            AnimationLevel::Minimal
        );
        assert_eq!(AnimationLevel::Off.resolve(true), AnimationLevel::Off);
    }
}

/// How much the app's explanations go into detail (the author's request of
/// 22/12/2026). It changes the words, never what a page shows: that is
/// `UiMode`'s job.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplainLevel {
    Simple,
    #[default]
    Normal,
    Technical,
}

impl ExplainLevel {
    pub const ALL: [Self; 3] = [Self::Simple, Self::Normal, Self::Technical];

    /// The one of three texts for this level: simple, normal, technical.
    pub fn pick<T: Copy>(self, texts: [T; 3]) -> T {
        texts[self as usize]
    }
}

/// Whether the user lets one feature use the Internet (PRD §6.8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    /// Never asked: the first visit shows the explanation box.
    #[default]
    Unasked,
    Allowed,
    /// "Not now": the feature shows the explanation and an Allow button.
    NotNow,
}

impl Consent {
    pub fn allowed(self) -> bool {
        self == Self::Allowed
    }
}

/// One permission per feature that uses the Internet. Updates have none here:
/// choosing "Automatic" updates is that permission.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InternetPermissions {
    /// WinGet: Microsoft's servers and the program makers' sites.
    pub programs: Consent,
    /// Google's icon service: it receives only the program's website.
    pub icons: Consent,
    /// Cloudflare's speed test and the DNS servers compared (since 0.3.0).
    pub network: Consent,
    /// Windows Update, NVIDIA and AMD, asked about drivers (since 0.3.0).
    pub drivers: Consent,
}

/// Which permission a box or a button asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InternetUse {
    Programs,
    Icons,
    Network,
    Drivers,
}

impl InternetUse {
    pub const ALL: [Self; 4] = [Self::Programs, Self::Icons, Self::Network, Self::Drivers];
}

impl InternetPermissions {
    pub fn get(self, what: InternetUse) -> Consent {
        match what {
            InternetUse::Programs => self.programs,
            InternetUse::Icons => self.icons,
            InternetUse::Network => self.network,
            InternetUse::Drivers => self.drivers,
        }
    }

    pub fn set(&mut self, what: InternetUse, consent: Consent) {
        match what {
            InternetUse::Programs => self.programs = consent,
            InternetUse::Icons => self.icons = consent,
            InternetUse::Network => self.network = consent,
            InternetUse::Drivers => self.drivers = consent,
        }
    }
}
