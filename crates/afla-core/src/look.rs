//! The looks of Windows the Personalization page changes: its switches, where
//! Windows keeps each one, and the colors of the selection rectangle.

use serde::{Deserialize, Serialize};

use crate::tweaks::TweakId;

/// The parts of the page, each on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LookTab {
    #[default]
    Background,
    Selection,
    Windows,
    Taskbar,
    Files,
    Performance,
}

impl LookTab {
    pub const ALL: [Self; 6] = [
        Self::Background,
        Self::Selection,
        Self::Windows,
        Self::Taskbar,
        Self::Files,
        Self::Performance,
    ];
}

/// How the page was left, kept with the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookView {
    pub tab: LookTab,
    /// Without the pictures of Windows beside the options.
    pub no_preview: bool,
}

/// A switch Windows changes at once through SystemParametersInfo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    Controls,
    Menus,
    Tooltips,
    SelectionFade,
    PointerShadow,
    WindowShadows,
    ComboBoxes,
    ListBoxes,
    Dragging,
    FontSmoothing,
    /// The taskbar goes away until the mouse reaches its edge.
    TaskbarHides,
}

/// Where Windows keeps a switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A number of the user's registry; `absent`: what Windows does without it.
    Registry {
        path: &'static str,
        name: &'static str,
        on: u32,
        off: u32,
        absent: bool,
    },
    /// A number of the user's registry with more than two meanings; `absent`:
    /// what Windows does without it, where that is known.
    Number {
        path: &'static str,
        name: &'static str,
        values: &'static [u32],
        absent: Option<u32>,
    },
    Param(Param),
    /// An optimization with its own undo, only here and not in the Tweak page
    /// (`TweakId::on_page`): the switch is on while it is `applied`.
    Tweak {
        id: TweakId,
        applied: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switch {
    pub key: &'static str,
    pub place: Place,
}

impl Switch {
    /// Whether it is on with this value (none: the value is missing).
    pub fn is_on(&self, value: Option<u32>) -> bool {
        match self.place {
            Place::Registry { on, absent, .. } => value.map_or(absent, |value| value == on),
            Place::Number { .. } | Place::Param(_) | Place::Tweak { .. } => {
                value.is_some_and(|value| value != 0)
            }
        }
    }

    pub fn value(&self, on: bool) -> u32 {
        match self.place {
            Place::Registry {
                on: yes, off: no, ..
            } => {
                if on {
                    yes
                } else {
                    no
                }
            }
            Place::Number { .. } | Place::Param(_) | Place::Tweak { .. } => on.into(),
        }
    }
}

/// Every switch of the page, card by card.
pub fn all() -> impl Iterator<Item = &'static Switch> {
    WINDOWS
        .iter()
        .chain(&TASKBAR)
        .chain(&FILES)
        .chain(&PERFORMANCE)
}

const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const START: &str = r"Software\Microsoft\Windows\CurrentVersion\Start";

const fn registry(
    key: &'static str,
    path: &'static str,
    name: &'static str,
    (on, off): (u32, u32),
    absent: bool,
) -> Switch {
    Switch {
        key,
        place: Place::Registry {
            path,
            name,
            on,
            off,
            absent,
        },
    }
}

const fn number(
    key: &'static str,
    path: &'static str,
    name: &'static str,
    values: &'static [u32],
    absent: Option<u32>,
) -> Switch {
    Switch {
        key,
        place: Place::Number {
            path,
            name,
            values,
            absent,
        },
    }
}

const fn param(key: &'static str, param: Param) -> Switch {
    Switch {
        key,
        place: Place::Param(param),
    }
}

const fn tweak(key: &'static str, id: TweakId, applied: bool) -> Switch {
    Switch {
        key,
        place: Place::Tweak { id, applied },
    }
}

/// How Windows looks.
pub const WINDOWS: [Switch; 8] = [
    registry("dark_apps", THEME, "AppsUseLightTheme", (0, 1), false),
    registry("dark_windows", THEME, "SystemUsesLightTheme", (0, 1), false),
    tweak("transparency", TweakId::Transparency, false),
    registry("accent_taskbar", THEME, "ColorPrevalence", (1, 0), false),
    registry("accent_titles", DWM, "ColorPrevalence", (1, 0), false),
    registry("taskbar_center", ADVANCED, "TaskbarAl", (1, 0), true),
    registry("task_view", ADVANCED, "ShowTaskViewButton", (1, 0), true),
    registry(
        "seconds",
        ADVANCED,
        "ShowSecondsInSystemClock",
        (1, 0),
        false,
    ),
];

/// The taskbar and Start. The Widgets button is missing on purpose: Windows no
/// longer lets programs change it.
pub const TASKBAR: [Switch; 13] = [
    number(
        "taskbar_search",
        r"Software\Microsoft\Windows\CurrentVersion\Search",
        "SearchboxTaskbarMode",
        &[0, 1, 3, 2],
        None,
    ),
    number(
        "taskbar_buttons",
        ADVANCED,
        "TaskbarGlomLevel",
        &[0, 1, 2],
        Some(0),
    ),
    number(
        "taskbar_screens",
        ADVANCED,
        "MMTaskbarEnabled",
        &[0, 1],
        None,
    ),
    number(
        "taskbar_windows",
        ADVANCED,
        "MMTaskbarMode",
        &[0, 1, 2],
        Some(0),
    ),
    number(
        "taskbar_other_buttons",
        ADVANCED,
        "MMTaskbarGlomLevel",
        &[0, 1, 2],
        Some(0),
    ),
    number(
        "start_layout",
        ADVANCED,
        "Start_Layout",
        &[0, 1, 2],
        Some(0),
    ),
    param("taskbar_hides", Param::TaskbarHides),
    registry("taskbar_badges", ADVANCED, "TaskbarBadges", (1, 0), true),
    registry(
        "taskbar_flashing",
        ADVANCED,
        "TaskbarFlashing",
        (1, 0),
        true,
    ),
    registry(
        "taskbar_end_task",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings",
        "TaskbarEndTask",
        (1, 0),
        false,
    ),
    registry("start_all_pins", START, "ShowAllPinsList", (1, 0), false),
    registry("start_new_apps", START, "ShowRecentList", (1, 0), true),
    registry(
        "start_recent_files",
        ADVANCED,
        "Start_TrackDocs",
        (1, 0),
        true,
    ),
];

/// Files and File Explorer.
pub const FILES: [Switch; 8] = [
    tweak("extensions", TweakId::FileExtensions, true),
    tweak("hidden_files", TweakId::HiddenFiles, true),
    registry("system_files", ADVANCED, "ShowSuperHidden", (1, 0), false),
    registry("check_boxes", ADVANCED, "AutoCheckSelect", (1, 0), false),
    registry("compact", ADVANCED, "UseCompactMode", (1, 0), false),
    registry("this_pc", ADVANCED, "LaunchTo", (1, 2), false),
    registry("status_bar", ADVANCED, "ShowStatusBar", (1, 0), true),
    tweak("shortcut_arrow", TweakId::ShortcutArrow, false),
];

/// Windows' "Performance Options", in the order of its window.
pub const PERFORMANCE: [Switch; 17] = [
    param("controls", Param::Controls),
    tweak("minimize", TweakId::WindowAnimations, false),
    registry("taskbar", ADVANCED, "TaskbarAnimations", (1, 0), true),
    registry("peek", DWM, "EnableAeroPeek", (1, 0), true),
    param("menus", Param::Menus),
    param("tooltips", Param::Tooltips),
    param("selection_fade", Param::SelectionFade),
    registry(
        "saved_previews",
        DWM,
        "AlwaysHibernateThumbnails",
        (1, 0),
        false,
    ),
    param("pointer_shadow", Param::PointerShadow),
    param("window_shadows", Param::WindowShadows),
    registry("thumbnails", ADVANCED, "IconsOnly", (0, 1), true),
    registry(
        "translucent_selection",
        ADVANCED,
        "ListviewAlphaSelect",
        (1, 0),
        true,
    ),
    param("dragging", Param::Dragging),
    param("combo_boxes", Param::ComboBoxes),
    param("font_smoothing", Param::FontSmoothing),
    param("list_boxes", Param::ListBoxes),
    registry("label_shadows", ADVANCED, "ListviewShadow", (1, 0), true),
];

/// The suggested ones: everything off but what helps to see (the author's
/// choice of 22/12/2026).
pub const SUGGESTED_ON: [&str; 4] = [
    "thumbnails",
    "translucent_selection",
    "dragging",
    "font_smoothing",
];

/// Which choice of "Performance Options" is on; `CUSTOM` once a single effect
/// was chosen.
pub const EFFECTS_CHOICE: Switch = registry(
    "effects_choice",
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects",
    "VisualFXSetting",
    (3, 0),
    false,
);

/// The two colors of the selection rectangle, as the registry names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Fill,
    Border,
}

impl Part {
    pub const BOTH: [Self; 2] = [Self::Fill, Self::Border];

    /// Its value in `HKCU\Control Panel\Colors`.
    pub fn name(self) -> &'static str {
        match self {
            Part::Fill => "HotTrackingColor",
            Part::Border => "Hilight",
        }
    }

    /// Windows' own color.
    pub fn default(self) -> Rgb {
        match self {
            Part::Fill => Rgb([0, 102, 204]),
            Part::Border => Rgb([0, 120, 215]),
        }
    }
}

/// Colors offered with a click.
pub const COLORS: [Rgb; 7] = [
    Rgb([0, 153, 153]),
    Rgb([16, 137, 62]),
    Rgb([202, 80, 16]),
    Rgb([200, 0, 30]),
    Rgb([194, 57, 179]),
    Rgb([116, 77, 169]),
    Rgb([93, 90, 88]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    /// `#C8001E`, with or without the `#`.
    pub fn from_hex(text: &str) -> Option<Self> {
        let text = text.trim();
        let hex = text.strip_prefix('#').unwrap_or(text);
        if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        Some(Self::from_number(u32::from_str_radix(hex, 16).ok()?))
    }

    pub fn hex(self) -> String {
        format!("#{:06X}", self.number())
    }

    /// `200 0 30`, as the registry writes it.
    pub fn from_registry(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace().map(|part| part.parse().ok());
        let color = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(Self(color))
    }

    pub fn registry(self) -> String {
        let [red, green, blue] = self.0;
        format!("{red} {green} {blue}")
    }

    /// `0xRRGGBB`.
    pub fn number(self) -> u32 {
        let [red, green, blue] = self.0;
        u32::from_be_bytes([0, red, green, blue])
    }

    fn from_number(number: u32) -> Self {
        let [_, red, green, blue] = number.to_be_bytes();
        Self([red, green, blue])
    }

    /// Windows' `COLORREF`, blue first.
    pub fn colorref(self) -> u32 {
        self.number().swap_bytes() >> 8
    }

    pub fn from_colorref(color: u32) -> Self {
        Self::from_number((color << 8).swap_bytes())
    }

    /// Too light for the white text Windows writes over a selection.
    pub fn too_light(self) -> bool {
        let [red, green, blue] = self.0.map(f32::from);
        0.299 * red + 0.587 * green + 0.114 * blue > 170.
    }
}

/// How a picture fits the screen, as `IDesktopWallpaper` numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Fit {
    Fill = 4,
    Fit = 3,
    Stretch = 2,
    Tile = 1,
    Center = 0,
    Span = 5,
}

impl Fit {
    pub const ALL: [Self; 6] = [
        Self::Fill,
        Self::Fit,
        Self::Stretch,
        Self::Tile,
        Self::Center,
        Self::Span,
    ];

    pub fn of(number: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|fit| *fit as i32 == number)
    }
}

/// A screen and its picture (empty: none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    /// Windows' own path of the monitor.
    pub id: String,
    /// Where it is among the others.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub picture: String,
}

/// The picture laid over every screen, seen from `screen`: left, top, width
/// and height, in parts of that screen.
pub fn span(screen: &Screen, screens: &[Screen]) -> [f32; 4] {
    let left = screens.iter().map(|s| s.x).min().unwrap_or(screen.x);
    let top = screens.iter().map(|s| s.y).min().unwrap_or(screen.y);
    let right = screens.iter().map(|s| s.x + s.width).max();
    let bottom = screens.iter().map(|s| s.y + s.height).max();
    let (wide, high) = (screen.width.max(1) as f32, screen.height.max(1) as f32);
    [
        (left - screen.x) as f32 / wide,
        (top - screen.y) as f32 / high,
        right.map_or(1., |right| (right - left) as f32 / wide),
        bottom.map_or(1., |bottom| (bottom - top) as f32 / high),
    ]
}

/// The desktop background.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wallpaper {
    pub screens: Vec<Screen>,
    pub fit: Fit,
    pub color: Rgb,
    /// Windows changes the picture by itself.
    pub slideshow: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_over_every_screen_shows_each_its_own_part() {
        let screen = |x, width| Screen {
            id: String::new(),
            x,
            y: 0,
            width,
            height: 1080,
            picture: String::new(),
        };
        let screens = [screen(0, 1920), screen(-1920, 1920)];
        assert_eq!(span(&screens[0], &screens), [-1., 0., 2., 1.]);
        assert_eq!(span(&screens[1], &screens), [0., 0., 2., 1.]);
        assert_eq!(span(&screens[0], &screens[..1]), [0., 0., 1., 1.]);
    }

    #[test]
    fn keys_are_unique_and_the_suggested_ones_exist() {
        let keys: std::collections::HashSet<_> = all().map(|switch| switch.key).collect();
        assert_eq!(keys.len(), all().count());
        for key in SUGGESTED_ON {
            assert!(PERFORMANCE.iter().any(|switch| switch.key == key));
        }
    }

    #[test]
    fn a_missing_value_is_what_windows_does() {
        let find = |key| *FILES.iter().find(|switch| switch.key == key).unwrap();
        let this_pc = find("this_pc");
        assert!(!this_pc.is_on(None) && this_pc.is_on(Some(1)) && !this_pc.is_on(Some(2)));
        let thumbnails = PERFORMANCE[10];
        assert!(thumbnails.is_on(None) && thumbnails.is_on(Some(0)) && !thumbnails.is_on(Some(1)));
        for switch in all() {
            if let Place::Number { values, absent, .. } = switch.place {
                assert!(values.len() > 1, "{}", switch.key);
                assert!(absent.is_none_or(|absent| values.contains(&absent)));
                continue;
            }
            assert!(switch.is_on(Some(switch.value(true))), "{}", switch.key);
            assert!(!switch.is_on(Some(switch.value(false))), "{}", switch.key);
        }
    }

    #[test]
    fn colors_go_back_and_forth() {
        let red = Rgb([200, 0, 30]);
        assert_eq!(Rgb::from_hex("#c8001e"), Some(red));
        assert_eq!(red.hex(), "#C8001E");
        assert_eq!(Rgb::from_registry("200 0 30"), Some(red));
        assert_eq!(red.registry(), "200 0 30");
        assert_eq!(red.colorref(), 0x001E_00C8);
        assert_eq!(Rgb::from_colorref(red.colorref()), red);
        for wrong in ["", "#12345", "12345g", "#1234567", "+12345"] {
            assert_eq!(Rgb::from_hex(wrong), None, "{wrong}");
        }
        for wrong in ["", "1 2", "1 2 3 4", "1 2 256"] {
            assert_eq!(Rgb::from_registry(wrong), None, "{wrong}");
        }
        assert!(Rgb([255, 230, 0]).too_light() && !red.too_light());
    }
}
