//! The notification area icon's pure logic: the command lines of its
//! processes, the shell's messages, the tooltip, where the menu goes, how the
//! resident is started, the pushes to the windows and who answers a click.
//! No I/O: afla-system does the Windows side.

use serde::{Deserialize, Serialize};

use crate::settings::{CloseAction, Language, UiMode};

/// The Run value's launcher at sign-in.
pub const RESIDENT_ARG: &str = "--resident";
/// The resident a window, Windows' request (UAC) or "Riprova" starts.
pub const RESIDENT_SERVE_ARG: &str = "--resident-serve";
/// The resident the protected copy's task starts.
pub const RESIDENT_TASK_ARG: &str = "--resident-task";
/// Ends every resident of this user and session (installer, uninstaller).
pub const RESIDENT_EXIT_ARG: &str = "--resident-exit";
/// The menu in a process of its own: `--menu <x> <y> [<at_us>]`.
pub const MENU_ARG: &str = "--menu";
/// The mouse's small window in a process of its own, with the same values.
pub const MOUSE_ARG: &str = "--mouse";
/// The spare process: GPUI started, no window, until a click wakes it.
pub const SPARE_ARG: &str = "--spare";
/// The background update check: no window, never as administrator.
pub const UPDATE_CHECK_ARG: &str = "--update-check";
/// Puts the downloaded version in place of this one: `--apply-update <pid>`,
/// the window to wait for (0: none). No window.
pub const APPLY_UPDATE_ARG: &str = "--apply-update";
pub const USER_SID_ARG: &str = "--user-sid";
pub const REPLACE_ARG: &str = "--replace";
pub const LANG_ARG: &str = "--lang";
/// A window flag: the window the launcher opens at sign-in.
pub const SIGNED_IN_ARG: &str = "--signed-in";
/// The window the resident starts: it never asks the resident for another.
pub const OPENED_ARG: &str = "--opened";
/// Development builds: `AFLA_DEV_*` values carried across UAC and the shell.
pub const DEV_ENV_ARG: &str = "--dev-env";
/// Development builds: a click as the shell sends it.
pub const DEV_TRAY_CLICK_ARG: &str = "--dev-tray-click";
/// Development builds: prints the resident's hello and stats lines.
pub const DEV_RESIDENT_STATS_ARG: &str = "--dev-resident-stats";
/// Most bytes `--dev-env` may carry.
pub const DEV_ENV_MAX: usize = 1024;
/// Most clients a resident serves at once.
pub const MAX_CONNECTIONS: usize = 8;
/// Pipe instances: one more than the clients, so one always listens.
pub const PIPE_INSTANCES: u32 = 9;
/// Longest line read from the pipe, in bytes.
pub const MAX_LINE: usize = 4096;
/// The tooltip's room: 128 UTF-16 units with the closing NUL.
pub const TIP_MAX_UNITS: usize = 127;
/// After a click starts a window, more clicks wait this long for it.
pub const WINDOW_GRACE_MS: u64 = 15_000;
/// After a right click starts the menu's process, more wait this long.
pub const MENU_GRACE_MS: u64 = 700;
/// Clicks closer than this to the last one that acted count once.
pub const OPEN_DEBOUNCE_MS: u64 = 500;
/// A spare starts this long after its reason (the resident's start, the last
/// spare woken or gone, the window closed), doubled for every spare that
/// ended unused since a click last woke one.
pub const SPARE_DELAY_MS: u64 = 3_000;
/// A spare started and not yet waiting is given this long.
pub const SPARE_GRACE_MS: u64 = 20_000;
/// After this many spares in a row end unused, no more start.
pub const SPARE_FAILURES_MAX: u32 = 3;

/// The Run value's argument before the icon existed: the launcher too.
const LEGACY_STARTUP_ARG: &str = "--startup";
/// Every argument that names a role; a command line may carry one.
const ROLE_ARGS: [&str; 10] = [
    RESIDENT_ARG,
    LEGACY_STARTUP_ARG,
    RESIDENT_SERVE_ARG,
    RESIDENT_TASK_ARG,
    RESIDENT_EXIT_ARG,
    MENU_ARG,
    MOUSE_ARG,
    SPARE_ARG,
    DEV_TRAY_CLICK_ARG,
    DEV_RESIDENT_STATS_ARG,
];
/// Farthest a point may be from the desktop's origin, in physical pixels.
const COORD_MAX: i32 = 100_000;
/// Longest SID in text form.
const SID_MAX: usize = 184;
/// Longest build id a resident may report.
const BUILD_MAX: usize = 64;
const DEV_ENV_PREFIX: &str = "AFLA_DEV_";

/// What a process started with a tray argument is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    /// The Run value at sign-in (and `--startup [--background]` of older
    /// versions): it starts the resident, and maybe the window.
    Resident,
    /// Serves at once: no settings read, no launcher logic.
    ResidentServe {
        user_sid: Option<String>,
        replace: Option<u32>,
        language: Option<Language>,
    },
    ResidentTask,
    ResidentExit,
    /// The menu at a point in physical pixels; `at_us`: when the click
    /// happened, in microseconds since the Unix epoch.
    Menu {
        x: i32,
        y: i32,
        at_us: Option<u64>,
    },
    /// The mouse's small window, as `Menu`.
    Mouse {
        x: i32,
        y: i32,
        at_us: Option<u64>,
    },
    /// Waits, with GPUI started, until the resident hands it a click.
    Spare,
    DevTrayClick {
        input: TrayInput,
    },
    DevResidentStats,
    /// Tray arguments that make no sense: the process exits with code 2.
    Invalid,
}

/// The role of a command line, with or without the program's path first;
/// None when it has no tray argument (a window). `--signed-in` and
/// `--dev-env` are window flags and never make a role.
pub fn role(args: &[String]) -> Option<Role> {
    // The value of --dev-env is never read as an argument.
    let mut words: Vec<&str> = Vec::with_capacity(args.len());
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == DEV_ENV_ARG {
            rest.next();
        } else {
            words.push(arg);
        }
    }
    let roles: Vec<usize> = words
        .iter()
        .enumerate()
        .filter(|(_, word)| ROLE_ARGS.contains(word))
        .map(|(at, _)| at)
        .collect();
    match roles.as_slice() {
        [] => None,
        &[at] => Some(parse_role(&words, at).unwrap_or(Role::Invalid)),
        _ => Some(Role::Invalid),
    }
}

/// The role named at `words[at]`; None when its arguments are malformed.
fn parse_role(words: &[&str], at: usize) -> Option<Role> {
    let after = |n: usize| words.get(at + n).copied();
    match words[at] {
        RESIDENT_ARG | LEGACY_STARTUP_ARG => {
            let serve_only = [USER_SID_ARG, REPLACE_ARG, LANG_ARG];
            (!words.iter().any(|word| serve_only.contains(word))).then_some(Role::Resident)
        }
        RESIDENT_SERVE_ARG => {
            let user_sid = match option(words, USER_SID_ARG) {
                None => None,
                Some(value) => Some(value.filter(|sid| is_sid(sid))?.to_string()),
            };
            let replace = match option(words, REPLACE_ARG) {
                None => None,
                Some(value) => Some(value?.parse().ok()?),
            };
            let language = match option(words, LANG_ARG) {
                None => None,
                Some(value) => Some(language_of(value?)?),
            };
            Some(Role::ResidentServe {
                user_sid,
                replace,
                language,
            })
        }
        RESIDENT_TASK_ARG => Some(Role::ResidentTask),
        RESIDENT_EXIT_ARG => Some(Role::ResidentExit),
        which @ (MENU_ARG | MOUSE_ARG) => {
            let (x, y) = (coordinate(after(1)?)?, coordinate(after(2)?)?);
            let at_us = match after(3) {
                Some(word) if !word.starts_with("--") => Some(word.parse().ok()?),
                _ => None,
            };
            Some(match which {
                MENU_ARG => Role::Menu { x, y, at_us },
                _ => Role::Mouse { x, y, at_us },
            })
        }
        SPARE_ARG => Some(Role::Spare),
        DEV_TRAY_CLICK_ARG => {
            let (x, y) = (coordinate(after(2)?)?, coordinate(after(3)?)?);
            let input = match after(1)? {
                "open" => TrayInput::Open,
                "menu" => TrayInput::Menu { x, y },
                _ => return None,
            };
            Some(Role::DevTrayClick { input })
        }
        DEV_RESIDENT_STATS_ARG => Some(Role::DevResidentStats),
        _ => None,
    }
}

/// The word after `name`: None when `name` is absent, Some(None) when the
/// value is missing.
fn option<'a>(words: &[&'a str], name: &str) -> Option<Option<&'a str>> {
    let at = words.iter().position(|word| *word == name)?;
    Some(words.get(at + 1).copied())
}

fn coordinate(word: &str) -> Option<i32> {
    word.parse()
        .ok()
        .filter(|value: &i32| (-COORD_MAX..=COORD_MAX).contains(value))
}

fn language_of(word: &str) -> Option<Language> {
    match word {
        "it" => Some(Language::It),
        "en" => Some(Language::En),
        _ => None,
    }
}

/// "S-1-" and then only digits and dashes, as Windows writes a SID.
fn is_sid(text: &str) -> bool {
    text.len() <= SID_MAX
        && text.strip_prefix("S-1-").is_some_and(|rest| {
            !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        })
}

/// The pairs of a `--dev-env` value (`NAME=value;NAME=value`): only names
/// starting with `AFLA_DEV_`, only values without control characters, and
/// nothing at all from a value longer than DEV_ENV_MAX bytes.
pub fn parse_dev_env(value: &str) -> Vec<(String, String)> {
    if value.len() > DEV_ENV_MAX {
        return Vec::new();
    }
    value
        .split(';')
        .filter_map(|pair| {
            let (name, text) = pair.split_once('=')?;
            dev_pair_ok(name, text).then(|| (name.to_string(), text.to_string()))
        })
        .collect()
}

/// The `--dev-env` value of `pairs`, which `parse_dev_env` reads back. Pairs
/// it would drop, and pairs past DEV_ENV_MAX bytes, are left out.
pub fn dev_env_value(pairs: &[(String, String)]) -> String {
    let mut value = String::new();
    for (name, text) in pairs {
        let separator = usize::from(!value.is_empty());
        if !dev_pair_ok(name, text)
            || value.len() + separator + name.len() + 1 + text.len() > DEV_ENV_MAX
        {
            continue;
        }
        if separator == 1 {
            value.push(';');
        }
        value.push_str(name);
        value.push('=');
        value.push_str(text);
    }
    value
}

fn dev_pair_ok(name: &str, text: &str) -> bool {
    name.len() > DEV_ENV_PREFIX.len()
        && name.starts_with(DEV_ENV_PREFIX)
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !text.chars().any(|c| c.is_control() || c == ';')
}

/// A click or a pointer on the icon; points in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayInput {
    /// One click: it opens the app only with that setting on (see `asked`).
    Click,
    DoubleClick,
    Open,
    Menu {
        x: i32,
        y: i32,
    },
    /// A click on the mouse's battery: its small window.
    Mouse {
        x: i32,
        y: i32,
    },
    Hover {
        x: i32,
        y: i32,
    },
}

impl TrayInput {
    /// What the input asks for: a double click opens the app, a single one
    /// only with `single_click` on. None: nothing to do.
    pub fn asked(self, single_click: bool) -> Option<Self> {
        match self {
            Self::Click => single_click.then_some(Self::Open),
            Self::DoubleClick => Some(Self::Open),
            Self::Hover { .. } => None,
            Self::Open | Self::Menu { .. } | Self::Mouse { .. } => Some(self),
        }
    }
}

/// The icon's id given to the shell.
const ICON_ID: usize = 1;
const NIN_SELECT: usize = 0x400;
/// NIN_SELECT | NINF_KEY.
const NIN_KEYSELECT: usize = 0x401;
const WM_CONTEXTMENU: usize = 0x7B;
const WM_MOUSEMOVE: usize = 0x200;
const WM_LBUTTONDBLCLK: usize = 0x203;

/// The icon's callback message under NOTIFYICON_VERSION_4: the event in
/// LOWORD(lParam), the icon's id in HIWORD(lParam), and the anchor as signed
/// 16-bit x and y in LOWORD and HIWORD(wParam). Anything else is None.
pub fn decode_tray_msg(wparam: usize, lparam: isize) -> Option<TrayInput> {
    let lparam = lparam as usize;
    if (lparam >> 16) & 0xFFFF != ICON_ID {
        return None;
    }
    let x = i32::from((wparam & 0xFFFF) as u16 as i16);
    let y = i32::from(((wparam >> 16) & 0xFFFF) as u16 as i16);
    match lparam & 0xFFFF {
        NIN_SELECT => Some(TrayInput::Click),
        WM_LBUTTONDBLCLK => Some(TrayInput::DoubleClick),
        // The keyboard: Enter or space on the icon.
        NIN_KEYSELECT => Some(TrayInput::Open),
        WM_CONTEXTMENU => Some(TrayInput::Menu { x, y }),
        WM_MOUSEMOVE => Some(TrayInput::Hover { x, y }),
        _ => None,
    }
}

/// The same message from an icon of the mouse's battery: one click shows the
/// mouse, two open the app.
pub fn decode_battery_msg(wparam: usize, lparam: isize) -> Option<TrayInput> {
    // Read like the app's own icon, whose number it is not.
    let event = lparam & 0xFFFF;
    match decode_tray_msg(wparam, event | (ICON_ID as isize) << 16)? {
        TrayInput::Click | TrayInput::Open => {
            let at = decode_tray_msg(wparam, (WM_CONTEXTMENU | ICON_ID << 16) as isize)?;
            let TrayInput::Menu { x, y } = at else {
                return None;
            };
            Some(TrayInput::Mouse { x, y })
        }
        other => Some(other),
    }
}

/// Microseconds since the Unix epoch, comparable across processes.
pub fn now_us() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_micros() as u64)
}

/// A rectangle in physical pixels, right and bottom excluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectPx {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// A monitor: its id (the HMONITOR), its whole area and the part the
/// taskbar leaves free, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub id: isize,
    pub rect: RectPx,
    pub work: RectPx,
}

/// Where a menu of `size` goes for a click at `anchor`, all in physical
/// pixels: beside the icon, away from the taskbar, inside the work area
/// (at its left or top edge when it is too small for the menu).
pub fn menu_origin(anchor: (i32, i32), size: (i32, i32), work: RectPx) -> (i32, i32) {
    let ((x, y), (width, height)) = (anchor, size);
    let x = if x >= work.right {
        x.saturating_sub(width)
    } else if x < work.left {
        work.left
    } else {
        x
    };
    let y = if y < work.top {
        work.top
    } else {
        y.saturating_sub(height)
    };
    (
        fit(x, width, work.left, work.right),
        fit(y, height, work.top, work.bottom),
    )
}

/// `start` moved so `start..start + len` stays within `low..high`, or `low`.
fn fit(start: i32, len: i32, low: i32, high: i32) -> i32 {
    start.min(high.saturating_sub(len)).max(low)
}

/// The popup window for a `panel` (logical size) with a `margin` around it
/// for the glow, on `monitor` at `scale`: its logical origin and size.
/// Logical means physical / that monitor's scale, origin included, as GPUI
/// counts on Windows; the panel's centre, and so the window's, stays in the
/// work area.
pub fn popup_bounds(
    anchor: (i32, i32),
    monitor: &Monitor,
    panel: (f32, f32),
    margin: f32,
    scale: f32,
) -> ((f32, f32), (f32, f32)) {
    let scale = if scale.is_finite() && scale > 0. {
        scale
    } else {
        1.
    };
    let physical = (
        (panel.0 * scale).ceil() as i32,
        (panel.1 * scale).ceil() as i32,
    );
    let (x, y) = menu_origin(anchor, physical, monitor.work);
    (
        (x as f32 / scale - margin, y as f32 / scale - margin),
        (panel.0 + 2. * margin, panel.1 + 2. * margin),
    )
}

/// How much of a shadow GPUI still paints `distance` logical pixels outside
/// the straight edge of the shape it falls from, as a share of its color's
/// strength: 1 deep inside, 0.5 on the edge, near 0 far out. GPUI blurs with
/// a Gaussian whose sigma is the shadow's blur radius (gpui-pre-windows
/// shaders.hlsl, prepare_blurred_rounded_rect), so the edge fades as
/// 0.5 · erfc(distance / (blur · √2)). A popup window cuts its shadow at its
/// own edge: what is left there shows as the window's outline.
pub fn shadow_left(distance: f32, blur: f32) -> f32 {
    if blur <= 0. {
        return if distance < 0. { 1. } else { 0. };
    }
    0.5 * erfc(distance / (blur * std::f32::consts::SQRT_2))
}

/// The complementary error function, to about 1e-7 (Abramowitz and Stegun
/// 7.1.26).
fn erfc(x: f32) -> f32 {
    if x < 0. {
        return 2. - erfc(-x);
    }
    let t = 1. / (1. + 0.327_591_1 * x);
    let poly = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4))));
    poly * (-x * x).exp()
}

/// The tooltip of one language: Base, and Pro with the administrator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooltipPair {
    pub base: String,
    pub pro: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayTexts {
    pub it: TooltipPair,
    pub en: TooltipPair,
}

/// The icon's tooltip. `admin`: whether the resident really runs elevated,
/// whatever the mode setting says.
pub fn tooltip(texts: &TrayTexts, language: Language, admin: bool) -> &str {
    let pair = match language {
        Language::It => &texts.it,
        Language::En => &texts.en,
    };
    if admin { &pair.pro } else { &pair.base }
}

/// `text` in UTF-16 for the shell: at most TIP_MAX_UNITS units, cut between
/// characters, never a NUL.
pub fn tooltip_units(text: &str) -> Vec<u16> {
    let mut units = Vec::with_capacity(TIP_MAX_UNITS);
    let mut buffer = [0u16; 2];
    for c in text.chars().filter(|c| *c != '\0') {
        let encoded = c.encode_utf16(&mut buffer);
        if units.len() + encoded.len() > TIP_MAX_UNITS {
            break;
        }
        units.extend_from_slice(encoded);
    }
    units
}

/// What the window's X does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseDecision {
    /// The window, the menu and the resident end.
    ExitAll,
    /// Only the window ends; the first time a hint says where the app went.
    KeepResident { show_hint: bool },
}

/// With no resident to stay behind, the X ends everything whatever the setting.
pub fn close_decision(
    action: CloseAction,
    resident_ready: bool,
    hint_shown: bool,
) -> CloseDecision {
    match action {
        CloseAction::Background if resident_ready => CloseDecision::KeepResident {
            show_hint: !hint_shown,
        },
        _ => CloseDecision::ExitAll,
    }
}

/// The Run value's command for the program at `exe`, in Base and Pro.
pub fn autostart_command(exe: &str) -> String {
    format!("\"{exe}\" {RESIDENT_ARG}")
}

/// What the launcher at sign-in does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LauncherPlan {
    /// It becomes the resident.
    Serve,
    ServeThenOpenWindow,
    /// It starts the protected task's resident and exits.
    RunTask,
    RunTaskThenOpenWindow,
}

/// Only for `Role::Resident`. Pro without a ready task (the protected copy
/// is off or stale) serves without the administrator: the window switches
/// to Pro, asking Windows, when it opens.
pub fn launcher_plan(mode: UiMode, task_ready: bool, start_in_background: bool) -> LauncherPlan {
    match (mode == UiMode::Pro && task_ready, start_in_background) {
        (true, true) => LauncherPlan::RunTask,
        (true, false) => LauncherPlan::RunTaskThenOpenWindow,
        (false, true) => LauncherPlan::Serve,
        (false, false) => LauncherPlan::ServeThenOpenWindow,
    }
}

/// The resident's answer to `hello`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelloInfo {
    pub version: String,
    pub build: String,
    pub admin: bool,
    pub pid: u32,
    /// The window it sends clicks to; 0 when none.
    pub window_pid: u32,
}

/// Who holds the resident's pipe name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Nothing,
    Trusted(HelloInfo),
    /// A program that is not this one: only denies service.
    Untrusted,
}

/// One step of starting, switching, upgrading or retrying the resident.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartStep {
    /// The resident found is the one wanted.
    Use,
    LaunchPlain,
    /// Asks Windows (UAC).
    LaunchElevated,
    /// Copies the program again for the task, elevated, ending the task's
    /// running instance first.
    RecopyAndEndTask,
    RunTask,
    /// Sends `quit` to the old resident.
    QuitOld,
    WaitOldGone,
    /// Waits for a trusted resident that `hello_matches`.
    AwaitHello,
}

#[derive(Clone, Copy, Debug)]
pub struct StartCtx<'a> {
    pub want_admin: bool,
    pub version: &'a str,
    pub build: &'a str,
    /// The protected task exists and may be used.
    pub task_ready: bool,
    /// The protected copy has this program's bytes.
    pub copy_matches: bool,
    /// "Riprova": the stuck resident the new one ends.
    pub replace: Option<u32>,
}

/// The steps that give the window the resident it wants. The old resident
/// is never quit before the new one is launched in a switch, and "Riprova"
/// never uses the task: its running instance would block a new one, and its
/// arguments are fixed. An empty plan means an untrusted holder of the name.
pub fn start_plan(found: &Found, ctx: &StartCtx) -> Vec<StartStep> {
    use StartStep::*;
    let launch = || match (ctx.want_admin, ctx.task_ready, ctx.copy_matches) {
        (true, true, true) => vec![RunTask],
        (true, true, false) => vec![RecopyAndEndTask, RunTask],
        (true, false, _) => vec![LaunchElevated],
        (false, ..) => vec![LaunchPlain],
    };
    match found {
        // Most likely the task's instance from an older copy: the re-copy ends it.
        Found::Untrusted if ctx.want_admin && ctx.task_ready && ctx.replace.is_none() => {
            vec![RecopyAndEndTask, RunTask, AwaitHello]
        }
        Found::Untrusted => Vec::new(),
        _ if ctx.replace.is_some() => {
            let direct = if ctx.want_admin {
                LaunchElevated
            } else {
                LaunchPlain
            };
            vec![direct, AwaitHello]
        }
        Found::Nothing => [launch(), vec![AwaitHello]].concat(),
        Found::Trusted(hello) if hello.version == ctx.version && hello.build == ctx.build => {
            if hello.admin == ctx.want_admin {
                vec![Use]
            } else {
                [launch(), vec![QuitOld, WaitOldGone, AwaitHello]].concat()
            }
        }
        // Another build: it goes first, then this build's resident starts.
        Found::Trusted(_) => [vec![QuitOld, WaitOldGone], launch(), vec![AwaitHello]].concat(),
    }
}

/// Whether `hello` is the resident wanted: any trusted one with this admin
/// flag, version and build, other than the old `not_pid`.
pub fn hello_matches(
    hello: &HelloInfo,
    want_admin: bool,
    version: &str,
    build: &str,
    not_pid: Option<u32>,
) -> bool {
    hello.admin == want_admin
        && hello.version == version
        && hello.build == build
        && not_pid != Some(hello.pid)
}

/// Commands the resident answers on the connection's own thread, never
/// queued behind administrator work.
pub fn is_control_kind(kind: &str) -> bool {
    matches!(
        kind,
        "hello"
            | "ping"
            | "stats"
            | "subscribe"
            | "spare"
            | "open_window"
            | "settings_changed"
            | "exit"
            | "quit"
            | "dev_tray_click"
    )
}

/// A page a window opens on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenPage {
    Settings,
    Mouse,
}

/// What the resident tells a subscribed window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Push {
    /// Physical pixels; `at_us`: the click, in microseconds since the Unix epoch.
    ShowMenu {
        x: i32,
        y: i32,
        at_us: u64,
    },
    /// The mouse's small window, as `ShowMenu`.
    ShowMouse {
        x: i32,
        y: i32,
        at_us: u64,
    },
    ShowWindow {
        page: Option<OpenPage>,
    },
    Exit,
}

/// One line, without the newline, with "v":1 and "id":0.
pub fn encode_push(push: &Push) -> String {
    let mut value = serde_json::to_value(push).unwrap_or_default();
    value["v"] = 1.into();
    value["id"] = 0.into();
    value.to_string()
}

/// A push line; None when it is too long, of another protocol version, not
/// a push, or carries a point out of range.
pub fn decode_push(line: &str) -> Option<Push> {
    if line.len() > MAX_LINE {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    if value.get("v")?.as_u64()? != 1 || value.get("id")?.as_u64()? != 0 {
        return None;
    }
    match serde_json::from_value(value).ok()? {
        Push::ShowMenu { x, y, .. } | Push::ShowMouse { x, y, .. }
            if !(-COORD_MAX..=COORD_MAX).contains(&x) || !(-COORD_MAX..=COORD_MAX).contains(&y) =>
        {
            None
        }
        push => Some(push),
    }
}

/// The reply to `hello`; None when it failed or is malformed, or when it
/// has no build id (a resident older than the build check).
pub fn decode_hello(line: &str) -> Option<HelloInfo> {
    if line.len() > MAX_LINE {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    if value["ok"].as_bool() != Some(true) {
        return None;
    }
    let pid = |field: &serde_json::Value| u32::try_from(field.as_u64()?).ok();
    let build = value["build"]
        .as_str()
        .filter(|build| !build.is_empty() && build.len() <= BUILD_MAX && build.is_ascii())?;
    Some(HelloInfo {
        version: value["version"].as_str()?.to_string(),
        build: build.to_string(),
        admin: value["admin"].as_bool()?,
        pid: pid(&value["pid"])?,
        window_pid: match value.get("window_pid") {
            None => 0,
            Some(field) => pid(field)?,
        },
    })
}

/// What the resident does for one input from the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    Nothing,
    /// Push show_window to the window of `pid`.
    ShowWindow {
        pid: u32,
    },
    LaunchWindow,
    /// Push show_menu (or show_mouse, for a click on the mouse's battery) to
    /// the window of `pid`.
    ShowMenu {
        pid: u32,
        x: i32,
        y: i32,
    },
    /// Start the menu's own process.
    LaunchMenu {
        x: i32,
        y: i32,
    },
    /// Start the process of the mouse's small window.
    LaunchMouse {
        x: i32,
        y: i32,
    },
    /// Push show_window to the spare of `pid` on `conn`: it becomes the window.
    SpareWindow {
        conn: u64,
        pid: u32,
    },
    /// Push show_menu to the spare of `pid` on `conn`: it becomes the menu.
    SpareMenu {
        conn: u64,
        pid: u32,
        x: i32,
        y: i32,
    },
    /// Start a spare (`Clients::spare_due`); never the answer to a click.
    LaunchSpare,
}

/// Whether `now_ms` is less than `span` after `since`. A clock that went
/// back ends the wait rather than stretching it.
fn within(since: Option<u64>, now_ms: u64, span: u64) -> bool {
    since.is_some_and(|at| now_ms >= at && now_ms - at < span)
}

/// The resident's connections and the windows that get its clicks. A push
/// whose write failed is reported with `disconnected`; the caller then runs
/// `on_input` once more with the same input.
#[derive(Debug, Default)]
pub struct Clients {
    /// The last connection id given; ids are never reused.
    last_id: u64,
    connected: Vec<u64>,
    /// Subscribed windows (connection, pid), oldest first: the last one
    /// gets the clicks.
    windows: Vec<(u64, u32)>,
    /// When an Open last did something.
    opened_at: Option<u64>,
    window_launched_at: Option<u64>,
    menu_launched_at: Option<u64>,
    /// The spare waiting for a click (connection, pid). Never a window: it
    /// gets no push but the one that wakes it, and Exit.
    spare: Option<(u64, u32)>,
    /// When the spare on its way was started.
    spare_started_at: Option<u64>,
    /// Since when the next spare waits; None: from the next `spare_due`.
    spare_waits_from: Option<u64>,
    /// Spares that ended unused, or never came, since a click last woke one.
    spare_failures: u32,
    /// Spares a click woke (connection, when). One whose process ends takes
    /// back the waits it set: a spare that died before its push arrived
    /// leaves nothing on its way.
    woken: Vec<(u64, u64)>,
}

impl Clients {
    pub fn new() -> Self {
        Self::default()
    }

    /// A new connection's id; None at MAX_CONNECTIONS.
    pub fn try_connect(&mut self) -> Option<u64> {
        if self.connected.len() >= MAX_CONNECTIONS {
            return None;
        }
        self.last_id += 1;
        self.connected.push(self.last_id);
        Some(self.last_id)
    }

    /// Frees `conn`'s place; a second call for it does nothing.
    pub fn disconnected(&mut self, conn: u64) {
        self.connected.retain(|live| *live != conn);
        let windows = self.windows.len();
        self.windows.retain(|(live, _)| *live != conn);
        if self.windows.len() != windows {
            // What was shown on that window may never have arrived.
            self.opened_at = None;
            // A window closed: the next spare waits a little.
            self.spare_waits_from = None;
        }
        if self.spare.is_some_and(|(live, _)| live == conn) {
            self.spare = None;
            self.spare_failures += 1;
            self.spare_waits_from = None;
        }
        if let Some(at) = self.woken.iter().position(|(live, _)| *live == conn) {
            let (_, woke) = self.woken.remove(at);
            for wait in [
                &mut self.opened_at,
                &mut self.window_launched_at,
                &mut self.menu_launched_at,
            ] {
                if *wait == Some(woke) {
                    *wait = None;
                }
            }
        }
    }

    /// `conn` is the connection of the spare of `pid`. False when a spare
    /// already waits: the newcomer is refused, and ends.
    pub fn spare_ready(&mut self, conn: u64, pid: u32) -> bool {
        if !self.connected.contains(&conn) || self.spare.is_some() {
            return false;
        }
        self.spare = Some((conn, pid));
        self.spare_started_at = None;
        true
    }

    /// The waiting spare's connection.
    pub fn spare_conn(&self) -> Option<u64> {
        self.spare.map(|(conn, _)| conn)
    }

    /// The waiting spare's process.
    pub fn spare_pid(&self) -> Option<u32> {
        self.spare.map(|(_, pid)| pid)
    }

    /// Whether to start a spare now; true counts it as on its way. Asked
    /// every second or so. False while one waits or is on its way, while a
    /// window is open or on its way, before the delay since its reason, or
    /// once SPARE_FAILURES_MAX spares in a row ended unused.
    pub fn spare_due(&mut self, now_ms: u64) -> bool {
        if self.spare.is_some() || self.spare_failures >= SPARE_FAILURES_MAX {
            return false;
        }
        if self.spare_started_at.is_some() {
            if within(self.spare_started_at, now_ms, SPARE_GRACE_MS) {
                return false;
            }
            // It never came.
            self.spare_started_at = None;
            self.spare_failures += 1;
            self.spare_waits_from = None;
            return false;
        }
        if self.window_pid().is_some() || within(self.window_launched_at, now_ms, WINDOW_GRACE_MS) {
            return false;
        }
        let from = *self.spare_waits_from.get_or_insert(now_ms);
        if within(Some(from), now_ms, SPARE_DELAY_MS << self.spare_failures) {
            return false;
        }
        self.spare_started_at = Some(now_ms);
        true
    }

    /// Takes the waiting spare for a click at `now_ms`.
    fn wake_spare(&mut self, now_ms: u64) -> Option<(u64, u32)> {
        let (conn, pid) = self.spare.take()?;
        self.woken.push((conn, now_ms));
        self.spare_failures = 0;
        self.spare_waits_from = Some(now_ms);
        Some((conn, pid))
    }

    /// `conn` is the events connection of the window of `pid`.
    pub fn subscribed(&mut self, conn: u64, pid: u32) {
        if !self.connected.contains(&conn) {
            return;
        }
        self.windows.retain(|(live, _)| *live != conn);
        self.windows.push((conn, pid));
        self.window_launched_at = None;
    }

    /// The window that gets the clicks.
    pub fn window_pid(&self) -> Option<u32> {
        self.windows.last().map(|(_, pid)| *pid)
    }

    /// Every subscribed window's connection, oldest first.
    pub fn window_conns(&self) -> Vec<u64> {
        self.windows.iter().map(|(conn, _)| *conn).collect()
    }

    /// `now_ms`: milliseconds since the Unix epoch. A clock that went back
    /// ends every wait rather than stretching it.
    /// A click without a window wakes the waiting spare, if any, and starts
    /// a process only without one.
    pub fn on_input(&mut self, input: TrayInput, now_ms: u64) -> TrayAction {
        match input {
            TrayInput::Hover { .. } | TrayInput::Click | TrayInput::DoubleClick => {
                TrayAction::Nothing
            }
            TrayInput::Open => {
                if within(self.opened_at, now_ms, OPEN_DEBOUNCE_MS) {
                    return TrayAction::Nothing;
                }
                let action = match self.window_pid() {
                    Some(pid) => TrayAction::ShowWindow { pid },
                    // The window started by the last click is on its way.
                    None if within(self.window_launched_at, now_ms, WINDOW_GRACE_MS) => {
                        return TrayAction::Nothing;
                    }
                    None => {
                        self.window_launched_at = Some(now_ms);
                        match self.wake_spare(now_ms) {
                            Some((conn, pid)) => TrayAction::SpareWindow { conn, pid },
                            None => TrayAction::LaunchWindow,
                        }
                    }
                };
                self.opened_at = Some(now_ms);
                action
            }
            // The second half of a double click, which opened the app.
            TrayInput::Mouse { .. } if within(self.opened_at, now_ms, OPEN_DEBOUNCE_MS) => {
                TrayAction::Nothing
            }
            TrayInput::Menu { x, y } | TrayInput::Mouse { x, y } => match self.window_pid() {
                Some(pid) => TrayAction::ShowMenu { pid, x, y },
                None if within(self.menu_launched_at, now_ms, MENU_GRACE_MS) => TrayAction::Nothing,
                None => {
                    self.menu_launched_at = Some(now_ms);
                    match self.wake_spare(now_ms) {
                        Some((conn, pid)) => TrayAction::SpareMenu { conn, pid, x, y },
                        None if matches!(input, TrayInput::Mouse { .. }) => {
                            TrayAction::LaunchMouse { x, y }
                        }
                        None => TrayAction::LaunchMenu { x, y },
                    }
                }
            },
        }
    }
}

/// Whether a window process quits: once its main window has closed it never
/// opens another, and one that never had one (the menu's) quits with its
/// last window.
pub fn should_quit(main_window_closed: bool, windows_left: usize) -> bool {
    main_window_closed || windows_left == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadows_fade_as_gpui_paints_them() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // Half on the edge, nearly all deep inside, nearly none far out.
        assert!(close(shadow_left(0., 12.), 0.5));
        assert!(shadow_left(-100., 12.) > 0.9999);
        assert!(shadow_left(100., 12.) < 1e-4);
        // One sigma·√2 out: 0.5 · erfc(1).
        assert!(close(
            shadow_left(12. * std::f32::consts::SQRT_2, 12.),
            0.5 * 0.157_299_2
        ));
        // A wider blur reaches further.
        assert!(shadow_left(32., 48.) > shadow_left(32., 12.));
        // No blur: a hard edge.
        assert_eq!(shadow_left(1., 0.), 0.);
        assert_eq!(shadow_left(-1., 0.), 1.);
    }

    const SID: &str = "S-1-5-21-1-2-3-1001";

    fn role_of(line: &str) -> Option<Role> {
        let mut args = vec![r"C:\Apps\AFLA TWEAKS\afla-tweaks.exe".to_string()];
        args.extend(line.split_whitespace().map(str::to_string));
        let with_path = role(&args);
        assert_eq!(role(&args[1..]), with_path, "{line}");
        with_path
    }

    fn lparam(event: usize, icon: usize) -> isize {
        (event | (icon << 16)) as isize
    }

    fn wparam(x: i32, y: i32) -> usize {
        (x as u16 as usize) | ((y as u16 as usize) << 16)
    }

    #[test]
    fn tray_messages_decode_under_version_4() {
        let at = wparam(1800, 1060);
        assert_eq!(
            decode_tray_msg(at, lparam(0x400, 1)),
            Some(TrayInput::Click)
        );
        assert_eq!(
            decode_tray_msg(at, lparam(0x203, 1)),
            Some(TrayInput::DoubleClick)
        );
        assert_eq!(decode_tray_msg(at, lparam(0x401, 1)), Some(TrayInput::Open));
        assert_eq!(
            decode_tray_msg(at, lparam(0x7B, 1)),
            Some(TrayInput::Menu { x: 1800, y: 1060 })
        );
        assert_eq!(
            decode_tray_msg(0x0010_F880, lparam(0x7B, 1)),
            Some(TrayInput::Menu { x: -1920, y: 16 })
        );
        assert_eq!(
            decode_tray_msg(at, lparam(0x200, 1)),
            Some(TrayInput::Hover { x: 1800, y: 1060 })
        );
        // WM_LBUTTONUP, NIN_POPUPOPEN and an unknown event.
        assert_eq!(decode_tray_msg(at, lparam(0x202, 1)), None);
        assert_eq!(decode_tray_msg(at, lparam(0x406, 1)), None);
        assert_eq!(decode_tray_msg(at, lparam(0xBEEF, 1)), None);
        assert_eq!(decode_tray_msg(at, lparam(0x400, 2)), None);
        assert_eq!(decode_tray_msg(at, lparam(0x7B, 0)), None);
    }

    #[test]
    fn a_click_on_the_battery_asks_for_the_mouse() {
        let at = wparam(-1800, 1060);
        let mouse = TrayInput::Mouse { x: -1800, y: 1060 };
        for icon in [2, 3] {
            // A click, and Enter or space.
            for event in [0x400, 0x401] {
                assert_eq!(decode_battery_msg(at, lparam(event, icon)), Some(mouse));
            }
            assert_eq!(
                decode_battery_msg(at, lparam(0x203, icon)),
                Some(TrayInput::DoubleClick)
            );
            assert_eq!(
                decode_battery_msg(at, lparam(0x7B, icon)),
                Some(TrayInput::Menu { x: -1800, y: 1060 })
            );
            assert_eq!(decode_battery_msg(at, lparam(0x202, icon)), None);
        }
        // Whatever one click does on the app's own icon.
        for single_click in [false, true] {
            assert_eq!(mouse.asked(single_click), Some(mouse));
        }
    }

    #[test]
    fn the_mouse_window_opens_like_the_menu_but_not_after_a_double_click() {
        let mouse = TrayInput::Mouse { x: 1, y: 2 };
        let mut clients = Clients::new();
        assert_eq!(
            clients.on_input(mouse, 0),
            TrayAction::LaunchMouse { x: 1, y: 2 }
        );
        assert_eq!(clients.on_input(mouse, 100), TrayAction::Nothing);
        let conn = clients.try_connect().unwrap();
        clients.subscribed(conn, 300);
        let shown = TrayAction::ShowMenu {
            pid: 300,
            x: 1,
            y: 2,
        };
        assert_eq!(clients.on_input(mouse, 5_000), shown);
        clients.on_input(TrayInput::Open, 5_200);
        assert_eq!(clients.on_input(mouse, 5_300), TrayAction::Nothing);
        assert_eq!(clients.on_input(mouse, 5_200 + OPEN_DEBOUNCE_MS), shown);
    }

    #[test]
    fn one_click_opens_the_app_only_when_chosen() {
        let open = Some(TrayInput::Open);
        for single_click in [false, true] {
            assert_eq!(TrayInput::DoubleClick.asked(single_click), open);
            assert_eq!(TrayInput::Open.asked(single_click), open);
            let menu = TrayInput::Menu { x: 1, y: 2 };
            assert_eq!(menu.asked(single_click), Some(menu));
            assert_eq!(TrayInput::Hover { x: 1, y: 2 }.asked(single_click), None);
        }
        assert_eq!(TrayInput::Click.asked(true), open);
        assert_eq!(TrayInput::Click.asked(false), None);
    }

    #[test]
    fn launcher_roles() {
        assert_eq!(role_of("--resident"), Some(Role::Resident));
        assert_eq!(role_of("--startup"), Some(Role::Resident));
        assert_eq!(role_of("--startup --background"), Some(Role::Resident));
        assert_eq!(role_of("--resident --signed-in"), Some(Role::Resident));
        assert_eq!(
            role_of(&format!("--resident --user-sid {SID}")),
            Some(Role::Invalid)
        );
        assert_eq!(role_of("--resident --replace 12"), Some(Role::Invalid));
        assert_eq!(role_of("--startup --lang en"), Some(Role::Invalid));
    }

    #[test]
    fn serve_roles() {
        assert_eq!(
            role_of("--resident-serve"),
            Some(Role::ResidentServe {
                user_sid: None,
                replace: None,
                language: None,
            })
        );
        assert_eq!(
            role_of(&format!(
                "--resident-serve --user-sid {SID} --replace 1234 --lang en"
            )),
            Some(Role::ResidentServe {
                user_sid: Some(SID.to_string()),
                replace: Some(1234),
                language: Some(Language::En),
            })
        );
        assert_eq!(
            role_of("--resident-serve --lang it"),
            Some(Role::ResidentServe {
                user_sid: None,
                replace: None,
                language: Some(Language::It),
            })
        );
        for bad in [
            "--resident-serve --replace abc",
            "--resident-serve --replace -1",
            "--resident-serve --replace 99999999999",
            "--resident-serve --replace",
            "--resident-serve --user-sid x;y",
            "--resident-serve --user-sid S-1-",
            "--resident-serve --user-sid S-1-5-21-1x",
            "--resident-serve --user-sid",
            "--resident-serve --lang de",
            "--resident-serve --lang",
        ] {
            assert_eq!(role_of(bad), Some(Role::Invalid), "{bad}");
        }
        let long = format!("--resident-serve --user-sid S-1-{}", "1".repeat(181));
        assert_eq!(role_of(&long), Some(Role::Invalid));
        assert_eq!(role_of("--resident-task"), Some(Role::ResidentTask));
        assert_eq!(role_of("--resident-exit"), Some(Role::ResidentExit));
    }

    #[test]
    fn menu_and_dev_roles() {
        let menu = |x, y, at_us| Some(Role::Menu { x, y, at_us });
        assert_eq!(role_of("--menu 10 20"), menu(10, 20, None));
        assert_eq!(
            role_of("--menu 10 20 1734000000000000"),
            menu(10, 20, Some(1_734_000_000_000_000))
        );
        assert_eq!(role_of("--menu -1920 1060"), menu(-1920, 1060, None));
        assert_eq!(
            role_of("--menu 100000 -100000"),
            menu(100_000, -100_000, None)
        );
        assert_eq!(role_of("--menu 10"), Some(Role::Invalid));
        assert_eq!(role_of("--menu"), Some(Role::Invalid));
        assert_eq!(role_of("--menu 200000 0"), Some(Role::Invalid));
        assert_eq!(role_of("--menu 0 -100001"), Some(Role::Invalid));
        assert_eq!(role_of("--menu 10 20 soon"), Some(Role::Invalid));
        assert_eq!(
            role_of("--mouse -5 20 7"),
            Some(Role::Mouse {
                x: -5,
                y: 20,
                at_us: Some(7)
            })
        );
        assert_eq!(role_of("--mouse 200000 0"), Some(Role::Invalid));
        assert_eq!(role_of("--spare"), Some(Role::Spare));
        assert_eq!(role_of("--spare --dev-env AFLA_DEV_X=1"), Some(Role::Spare));
        assert_eq!(role_of("--spare --menu 1 2"), Some(Role::Invalid));
        assert_eq!(
            role_of("--dev-tray-click menu 1 2"),
            Some(Role::DevTrayClick {
                input: TrayInput::Menu { x: 1, y: 2 }
            })
        );
        assert_eq!(
            role_of("--dev-tray-click open 0 0"),
            Some(Role::DevTrayClick {
                input: TrayInput::Open,
            })
        );
        assert_eq!(role_of("--dev-tray-click hover 1 2"), Some(Role::Invalid));
        assert_eq!(role_of("--dev-tray-click menu 1"), Some(Role::Invalid));
        assert_eq!(
            role_of("--dev-resident-stats"),
            Some(Role::DevResidentStats)
        );
    }

    #[test]
    fn window_flags_and_dev_env_make_no_role() {
        assert_eq!(role_of("--signed-in"), None);
        assert_eq!(role_of(""), None);
        assert_eq!(role_of("--scheduled"), None);
        assert_eq!(role_of("--background"), None);
        assert_eq!(role_of("--resident-probe --admin"), None);
        assert_eq!(role_of("--dev-env AFLA_DEV_DISPLAY=2"), None);
        // Its value is never read as an argument.
        assert_eq!(role_of("--dev-env --menu"), None);
        assert_eq!(
            role_of("--menu 10 20 1734000000000000 --dev-env AFLA_DEV_DISPLAY=2"),
            Some(Role::Menu {
                x: 10,
                y: 20,
                at_us: Some(1_734_000_000_000_000),
            })
        );
        assert_eq!(
            role_of("--menu 10 20 --dev-env AFLA_DEV_DISPLAY=2"),
            Some(Role::Menu {
                x: 10,
                y: 20,
                at_us: None,
            })
        );
        assert_eq!(
            role_of(&format!(
                r"--resident-serve --user-sid {SID} --lang en --dev-env AFLA_DEV_DATA_DIR=C:\t"
            )),
            Some(Role::ResidentServe {
                user_sid: Some(SID.to_string()),
                replace: None,
                language: Some(Language::En),
            })
        );
        assert_eq!(
            role_of("--resident --dev-env AFLA_DEV_X=1"),
            Some(Role::Resident)
        );
    }

    #[test]
    fn two_roles_are_invalid() {
        assert_eq!(role_of("--resident --menu 1 2"), Some(Role::Invalid));
        assert_eq!(
            role_of("--resident-serve --resident-task"),
            Some(Role::Invalid)
        );
        assert_eq!(role_of("--resident --startup"), Some(Role::Invalid));
    }

    #[test]
    fn dev_env_keeps_only_clean_afla_values() {
        let pairs = parse_dev_env(r"AFLA_DEV_DATA_DIR=C:\t;AFLA_DEV_DISPLAY=2");
        assert_eq!(
            pairs,
            vec![
                ("AFLA_DEV_DATA_DIR".to_string(), r"C:\t".to_string()),
                ("AFLA_DEV_DISPLAY".to_string(), "2".to_string()),
            ]
        );
        assert!(parse_dev_env("PATH=x").is_empty());
        assert_eq!(parse_dev_env("PATH=x;AFLA_DEV_DISPLAY=2").len(), 1);
        assert!(parse_dev_env("AFLA_DEV_DISPLAY=2\n3").is_empty());
        assert!(parse_dev_env("AFLA_DEV_=1;AFLA_DEV_A B=1;AFLA_DEV_X").is_empty());
        let long = format!("AFLA_DEV_X={}", "a".repeat(DEV_ENV_MAX));
        assert!(parse_dev_env(&long).is_empty());
        let clean = r"AFLA_DEV_DATA_DIR=C:\Temp\afla test;AFLA_DEV_DISPLAY=2;AFLA_DEV_EMPTY=";
        assert_eq!(dev_env_value(&parse_dev_env(clean)), clean);
        // What parse_dev_env would drop is never written.
        let pairs = [
            ("PATH".to_string(), "x".to_string()),
            ("AFLA_DEV_A".to_string(), "1;2".to_string()),
            ("AFLA_DEV_B".to_string(), "a".repeat(DEV_ENV_MAX)),
            ("AFLA_DEV_C".to_string(), "3".to_string()),
        ];
        assert_eq!(dev_env_value(&pairs), "AFLA_DEV_C=3");
    }

    fn texts() -> TrayTexts {
        TrayTexts {
            it: TooltipPair {
                base: "base_it".to_string(),
                pro: "pro_it".to_string(),
            },
            en: TooltipPair {
                base: "base_en".to_string(),
                pro: "pro_en".to_string(),
            },
        }
    }

    #[test]
    fn the_tooltip_follows_language_and_elevation() {
        assert_eq!(tooltip(&texts(), Language::It, false), "base_it");
        assert_eq!(tooltip(&texts(), Language::En, true), "pro_en");
        let pro = "AFLA TWEAKS · Pro (amministratore)";
        assert_eq!(tooltip_units(pro), pro.encode_utf16().collect::<Vec<_>>());
        assert_eq!(tooltip_units(&"a".repeat(200)).len(), TIP_MAX_UNITS);
        let straddling = format!("{}\u{1F600}b", "a".repeat(126));
        assert_eq!(tooltip_units(&straddling).len(), 126);
        assert_eq!(
            tooltip_units("a\0b"),
            vec![u16::from(b'a'), u16::from(b'b')]
        );
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RectPx {
        RectPx {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn the_menu_opens_beside_the_icon_inside_the_work_area() {
        let size = (280, 170);
        // Bottom taskbar at 100%.
        assert_eq!(
            menu_origin((1800, 1060), size, rect(0, 0, 1920, 1032)),
            (1640, 862)
        );
        // Right taskbar: to the left of the anchor, clamped.
        let right = rect(0, 0, 1872, 1080);
        assert_eq!(menu_origin((1890, 1000), size, right), (1592, 830));
        assert_eq!(menu_origin((1900, 500), (100, 50), right), (1772, 450));
        // Top taskbar: just under it.
        assert_eq!(
            menu_origin((1800, 20), size, rect(0, 48, 1920, 1080)),
            (1640, 48)
        );
        // Left taskbar: at the work area's left edge.
        assert_eq!(
            menu_origin((20, 1000), size, rect(48, 0, 1920, 1080)),
            (48, 830)
        );
        // Larger than the work area.
        assert_eq!(
            menu_origin((1800, 1060), (4000, 3000), rect(0, 0, 1920, 1032)),
            (0, 0)
        );
        // A monitor left of the main one.
        let negative = rect(-1920, 0, 0, 1032);
        assert_eq!(menu_origin((-120, 1060), size, negative), (-280, 862));
        for work in [
            rect(0, 0, 1920, 1032),
            negative,
            rect(48, 0, 1920, 1080),
            rect(0, 48, 1920, 1080),
            right,
        ] {
            for x in (-2000..2000).step_by(37) {
                for y in (-100..1200).step_by(29) {
                    let (left, top) = menu_origin((x, y), size, work);
                    assert!(left >= work.left && left + size.0 <= work.right, "{x},{y}");
                    assert!(top >= work.top && top + size.1 <= work.bottom, "{x},{y}");
                }
            }
        }
    }

    #[test]
    fn the_popup_is_placed_in_logical_pixels_on_its_monitor() {
        // 1920x1080 logical at 150%, taskbar at the bottom.
        let monitor = Monitor {
            id: 7,
            rect: rect(0, 0, 2880, 1620),
            work: rect(0, 0, 2880, 1548),
        };
        let (scale, margin, panel) = (1.5, 16., (260., 150.));
        let (origin, size) = popup_bounds((2700, 1590), &monitor, panel, margin, scale);
        let (x, y) = menu_origin((2700, 1590), (390, 225), monitor.work);
        assert_eq!(
            origin,
            (x as f32 / scale - margin, y as f32 / scale - margin)
        );
        assert_eq!(origin, (1644., 866.));
        assert_eq!(size, (292., 182.));
        // A second monitor at 150% right of the main one, and one left of it.
        for monitor in [
            monitor,
            Monitor {
                id: 8,
                rect: rect(1920, -200, 4800, 1420),
                work: rect(1920, -200, 4800, 1348),
            },
            Monitor {
                id: 9,
                rect: rect(-2880, 0, 0, 1620),
                work: rect(-2880, 0, 0, 1548),
            },
        ] {
            for anchor in [(2700, 1590), (4700, 1400), (-100, 1600), (0, 0)] {
                let (origin, size) = popup_bounds(anchor, &monitor, panel, margin, scale);
                // GPUI's check_given_bounds: the centre, in physical pixels,
                // must be on this monitor.
                let centre = (
                    ((origin.0 + size.0 / 2.) * scale) as i32,
                    ((origin.1 + size.1 / 2.) * scale) as i32,
                );
                let area = monitor.rect;
                assert!(
                    centre.0 >= area.left
                        && centre.0 < area.right
                        && centre.1 >= area.top
                        && centre.1 < area.bottom,
                    "{anchor:?} on {}",
                    monitor.id
                );
            }
        }
        // A broken scale counts as 100%.
        let (origin, _) = popup_bounds((2700, 1590), &monitor, panel, 0., 0.);
        assert_eq!(origin, (2620., 1398.));
    }

    #[test]
    fn the_x_keeps_the_resident_only_when_it_can() {
        use CloseAction::*;
        assert_eq!(
            close_decision(Background, true, false),
            CloseDecision::KeepResident { show_hint: true }
        );
        assert_eq!(
            close_decision(Background, true, true),
            CloseDecision::KeepResident { show_hint: false }
        );
        for hint in [false, true] {
            assert_eq!(
                close_decision(Background, false, hint),
                CloseDecision::ExitAll
            );
            for ready in [false, true] {
                assert_eq!(close_decision(Exit, ready, hint), CloseDecision::ExitAll);
            }
        }
    }

    #[test]
    fn the_run_value_quotes_the_path() {
        assert_eq!(
            autostart_command(r"C:\Users\A B\AppData\Local\AFLA TWEAKS\afla-tweaks.exe"),
            r#""C:\Users\A B\AppData\Local\AFLA TWEAKS\afla-tweaks.exe" --resident"#
        );
    }

    #[test]
    fn the_launcher_runs_the_task_only_in_pro_with_the_task_ready() {
        use LauncherPlan::*;
        for task in [false, true] {
            assert_eq!(launcher_plan(UiMode::Base, task, true), Serve);
            assert_eq!(
                launcher_plan(UiMode::Base, task, false),
                ServeThenOpenWindow
            );
        }
        assert_eq!(launcher_plan(UiMode::Pro, true, true), RunTask);
        assert_eq!(
            launcher_plan(UiMode::Pro, true, false),
            RunTaskThenOpenWindow
        );
        assert_eq!(launcher_plan(UiMode::Pro, false, true), Serve);
        assert_eq!(
            launcher_plan(UiMode::Pro, false, false),
            ServeThenOpenWindow
        );
    }

    fn hello(admin: bool, build: &str, pid: u32) -> HelloInfo {
        HelloInfo {
            version: "0.1.0".to_string(),
            build: build.to_string(),
            admin,
            pid,
            window_pid: 0,
        }
    }

    fn ctx(want_admin: bool, task_ready: bool, copy_matches: bool) -> StartCtx<'static> {
        StartCtx {
            want_admin,
            version: "0.1.0",
            build: "b1",
            task_ready,
            copy_matches,
            replace: None,
        }
    }

    #[test]
    fn start_plans() {
        use StartStep::*;
        let same = |admin| Found::Trusted(hello(admin, "b1", 50));
        assert_eq!(start_plan(&same(false), &ctx(false, false, false)), [Use]);
        assert_eq!(start_plan(&same(true), &ctx(true, true, true)), [Use]);
        assert_eq!(
            start_plan(&Found::Nothing, &ctx(false, true, true)),
            [LaunchPlain, AwaitHello]
        );
        assert_eq!(
            start_plan(&Found::Nothing, &ctx(true, true, true)),
            [RunTask, AwaitHello]
        );
        assert_eq!(
            start_plan(&Found::Nothing, &ctx(true, true, false)),
            [RecopyAndEndTask, RunTask, AwaitHello]
        );
        assert_eq!(
            start_plan(&Found::Nothing, &ctx(true, false, true)),
            [LaunchElevated, AwaitHello]
        );
        // Switches: the new one first, then the old one goes.
        assert_eq!(
            start_plan(&same(false), &ctx(true, false, false)),
            [LaunchElevated, QuitOld, WaitOldGone, AwaitHello]
        );
        assert_eq!(
            start_plan(&same(false), &ctx(true, true, true)),
            [RunTask, QuitOld, WaitOldGone, AwaitHello]
        );
        assert_eq!(
            start_plan(&same(true), &ctx(false, true, true)),
            [LaunchPlain, QuitOld, WaitOldGone, AwaitHello]
        );
        // Upgrades: the old build goes first.
        let other = Found::Trusted(hello(false, "b0", 50));
        assert_eq!(
            start_plan(&other, &ctx(false, false, false)),
            [QuitOld, WaitOldGone, LaunchPlain, AwaitHello]
        );
        assert_eq!(
            start_plan(&other, &ctx(true, true, false)),
            [QuitOld, WaitOldGone, RecopyAndEndTask, RunTask, AwaitHello]
        );
        let older = Found::Trusted(HelloInfo {
            version: "0.0.9".to_string(),
            ..hello(false, "b1", 50)
        });
        assert_eq!(
            start_plan(&older, &ctx(false, false, false)),
            [QuitOld, WaitOldGone, LaunchPlain, AwaitHello]
        );
        // Riprova never uses the task, even with the same resident found.
        let retry = |want_admin| StartCtx {
            replace: Some(50),
            ..ctx(want_admin, true, true)
        };
        assert_eq!(
            start_plan(&same(true), &retry(true)),
            [LaunchElevated, AwaitHello]
        );
        assert_eq!(
            start_plan(&Found::Nothing, &retry(true)),
            [LaunchElevated, AwaitHello]
        );
        assert_eq!(
            start_plan(&same(false), &retry(false)),
            [LaunchPlain, AwaitHello]
        );
        // An untrusted holder of the name.
        assert_eq!(
            start_plan(&Found::Untrusted, &ctx(true, true, true)),
            [RecopyAndEndTask, RunTask, AwaitHello]
        );
        assert!(start_plan(&Found::Untrusted, &ctx(false, true, true)).is_empty());
        assert!(start_plan(&Found::Untrusted, &ctx(true, false, true)).is_empty());
        assert!(start_plan(&Found::Untrusted, &retry(true)).is_empty());
    }

    #[test]
    fn no_start_plan_quits_before_launching_or_retries_through_the_task() {
        use StartStep::*;
        let launches = [LaunchPlain, LaunchElevated, RunTask];
        for found_admin in [false, true] {
            for build in ["b1", "b0"] {
                let found = [
                    Found::Nothing,
                    Found::Untrusted,
                    Found::Trusted(hello(found_admin, build, 50)),
                ];
                for found in &found {
                    for bits in 0..16u8 {
                        let ctx = StartCtx {
                            replace: (bits & 8 != 0).then_some(50),
                            ..ctx(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0)
                        };
                        let plan = start_plan(found, &ctx);
                        if ctx.replace.is_some() {
                            assert!(!plan.contains(&RunTask), "{found:?} {ctx:?}");
                        }
                        let switch = matches!(found, Found::Trusted(h) if h.build == "b1"
                            && h.admin != ctx.want_admin && ctx.replace.is_none());
                        if switch {
                            let launch = plan.iter().position(|s| launches.contains(s));
                            let quit = plan.iter().position(|s| *s == QuitOld);
                            assert!(launch.unwrap() < quit.unwrap(), "{found:?} {ctx:?}");
                        }
                        if let Some(at) = plan.iter().position(|s| *s == AwaitHello) {
                            assert_eq!(at, plan.len() - 1);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hello_matches_any_trusted_resident_but_the_old_one() {
        let found = hello(true, "b1", 77);
        assert!(hello_matches(&found, true, "0.1.0", "b1", Some(50)));
        assert!(hello_matches(&found, true, "0.1.0", "b1", None));
        assert!(!hello_matches(&found, false, "0.1.0", "b1", None));
        assert!(!hello_matches(&found, true, "0.1.0", "b2", None));
        assert!(!hello_matches(&found, true, "0.2.0", "b1", None));
        assert!(!hello_matches(&found, true, "0.1.0", "b1", Some(77)));
    }

    #[test]
    fn pushes_round_trip_and_malformed_ones_are_refused() {
        for push in [
            Push::ShowMenu {
                x: -1920,
                y: 1060,
                at_us: 1_734_000_000_000_000,
            },
            Push::ShowMouse {
                x: 5,
                y: 1060,
                at_us: 7,
            },
            Push::ShowWindow { page: None },
            Push::ShowWindow {
                page: Some(OpenPage::Mouse),
            },
            Push::ShowWindow {
                page: Some(OpenPage::Settings),
            },
            Push::Exit,
        ] {
            let line = encode_push(&push);
            assert!(!line.contains('\n'), "{line}");
            assert_eq!(decode_push(&line), Some(push), "{line}");
        }
        let line = encode_push(&Push::ShowWindow { page: None });
        assert!(line.contains(r#""page":null"#), "{line}");
        assert!(
            line.contains(r#""v":1"#) && line.contains(r#""id":0"#),
            "{line}"
        );
        assert_eq!(
            decode_push(r#"{"v":1,"id":0,"kind":"show_window","page":"settings"}"#),
            Some(Push::ShowWindow {
                page: Some(OpenPage::Settings),
            })
        );
        let padded = format!(
            r#"{{"v":1,"id":0,"kind":"exit","pad":"{}"}}"#,
            "x".repeat(MAX_LINE)
        );
        for bad in [
            padded.as_str(),
            r#"{"v":1,"id":0,"kind":"show_mouse","x":200000,"y":0,"at_us":0}"#,
            r#"{"v":2,"id":0,"kind":"exit"}"#,
            r#"{"id":0,"kind":"exit"}"#,
            r#"{"v":1,"id":3,"kind":"exit"}"#,
            r#"{"v":1,"kind":"exit"}"#,
            r#"{"v":1,"id":0,"kind":"reboot"}"#,
            r#"{"v":1,"id":0,"kind":"show_window","page":"home"}"#,
            r#"{"v":1,"id":0,"kind":"show_menu","y":1,"at_us":1}"#,
            r#"{"v":1,"id":0,"kind":"show_menu","x":200000,"y":1,"at_us":1}"#,
            r#"{"v":1,"id":0,"kind":"show_menu","x":1,"y":-100001,"at_us":1}"#,
            "not json",
        ] {
            assert_eq!(decode_push(bad), None, "{bad}");
        }
    }

    #[test]
    fn hello_replies_decode_with_their_build() {
        let line = r#"{"v":1,"id":4,"ok":true,"version":"0.1.0","build":"6761a2f0-1c4000","sid":"S-1-5-21-1-2-3-1001","admin":false,"pid":1234,"window_pid":5678}"#;
        assert_eq!(
            decode_hello(line),
            Some(HelloInfo {
                version: "0.1.0".to_string(),
                build: "6761a2f0-1c4000".to_string(),
                admin: false,
                pid: 1234,
                window_pid: 5678,
            })
        );
        let no_window =
            r#"{"v":1,"id":4,"ok":true,"version":"0.1.0","build":"b1","admin":true,"pid":9}"#;
        assert_eq!(decode_hello(no_window).map(|h| h.window_pid), Some(0));
        let long_build = format!(
            r#"{{"ok":true,"version":"0.1.0","build":"{}","admin":true,"pid":9}}"#,
            "b".repeat(65)
        );
        for bad in [
            r#"{"v":1,"id":4,"ok":true,"version":"0.1.0","admin":true,"pid":9}"#,
            r#"{"v":1,"id":4,"ok":false,"err":"unknown_command"}"#,
            r#"{"ok":true,"version":"0.1.0","build":"","admin":true,"pid":9}"#,
            r#"{"ok":true,"version":"0.1.0","build":"bü","admin":true,"pid":9}"#,
            long_build.as_str(),
            r#"{"ok":true,"version":"0.1.0","build":"b1","admin":true,"pid":4294967296}"#,
            r#"{"ok":true,"version":"0.1.0","build":"b1","admin":true,"pid":9,"window_pid":-1}"#,
            r#"{"ok":true,"build":"b1","admin":true,"pid":9}"#,
            "not json",
        ] {
            assert_eq!(decode_hello(bad), None, "{bad}");
        }
    }

    #[test]
    fn control_kinds_never_wait_for_admin_work() {
        for kind in [
            "hello",
            "ping",
            "stats",
            "subscribe",
            "open_window",
            "settings_changed",
            "exit",
            "quit",
            "dev_tray_click",
        ] {
            assert!(is_control_kind(kind), "{kind}");
        }
        for kind in [
            "tweak_state",
            "apply_tweak",
            "restore_tweak",
            "cleanup_scan",
            "cleanup_run",
            "devices_remove",
            "open_window_test",
            "",
        ] {
            assert!(!is_control_kind(kind), "{kind}");
        }
    }

    #[test]
    fn clients_are_capped_and_ids_never_reused() {
        let mut clients = Clients::new();
        let conns: Vec<u64> = (0..MAX_CONNECTIONS)
            .map(|_| clients.try_connect().unwrap())
            .collect();
        assert_eq!(clients.try_connect(), None);
        clients.disconnected(conns[3]);
        // A second report for the same connection frees nothing more.
        clients.disconnected(conns[3]);
        let next = clients.try_connect().unwrap();
        assert!(!conns.contains(&next));
        assert_eq!(clients.try_connect(), None);
        clients.disconnected(999);
        assert_eq!(clients.try_connect(), None);
    }

    #[test]
    fn the_last_window_to_subscribe_gets_the_clicks() {
        let mut clients = Clients::new();
        let (first, second) = (
            clients.try_connect().unwrap(),
            clients.try_connect().unwrap(),
        );
        assert_eq!(clients.window_pid(), None);
        clients.subscribed(first, 100);
        assert_eq!(clients.window_pid(), Some(100));
        clients.subscribed(second, 200);
        assert_eq!(clients.window_pid(), Some(200));
        assert_eq!(clients.window_conns(), [first, second]);
        clients.disconnected(second);
        assert_eq!(clients.window_pid(), Some(100));
        clients.disconnected(first);
        assert_eq!(clients.window_pid(), None);
        // Only a connection that is still there subscribes.
        clients.subscribed(first, 100);
        assert_eq!(clients.window_pid(), None);
    }

    #[test]
    fn open_shows_the_window_or_launches_one_once() {
        let mut clients = Clients::new();
        let t = 1_000_000;
        assert_eq!(
            clients.on_input(TrayInput::Open, t),
            TrayAction::LaunchWindow
        );
        // Waiting for that window.
        assert_eq!(
            clients.on_input(TrayInput::Open, t + 600),
            TrayAction::Nothing
        );
        assert_eq!(
            clients.on_input(TrayInput::Open, t + WINDOW_GRACE_MS - 1),
            TrayAction::Nothing
        );
        assert_eq!(
            clients.on_input(TrayInput::Open, t + WINDOW_GRACE_MS),
            TrayAction::LaunchWindow
        );
        // The window arrives: the next click shows it.
        let conn = clients.try_connect().unwrap();
        clients.subscribed(conn, 300);
        let t = t + WINDOW_GRACE_MS + 1000;
        assert_eq!(
            clients.on_input(TrayInput::Open, t),
            TrayAction::ShowWindow { pid: 300 }
        );
        // A double click acts once.
        assert_eq!(
            clients.on_input(TrayInput::Open, t + 300),
            TrayAction::Nothing
        );
        assert_eq!(
            clients.on_input(TrayInput::Open, t + OPEN_DEBOUNCE_MS),
            TrayAction::ShowWindow { pid: 300 }
        );
        assert_eq!(
            clients.on_input(TrayInput::Hover { x: 1, y: 2 }, t + 2000),
            TrayAction::Nothing
        );
    }

    #[test]
    fn a_subscribe_ends_the_wait_for_a_launched_window() {
        let mut clients = Clients::new();
        assert_eq!(
            clients.on_input(TrayInput::Open, 0),
            TrayAction::LaunchWindow
        );
        let conn = clients.try_connect().unwrap();
        clients.subscribed(conn, 300);
        clients.disconnected(conn);
        assert_eq!(
            clients.on_input(TrayInput::Open, 1000),
            TrayAction::LaunchWindow
        );
    }

    #[test]
    fn a_failed_push_falls_back_to_a_launch_at_once() {
        let mut clients = Clients::new();
        let conn = clients.try_connect().unwrap();
        clients.subscribed(conn, 300);
        let t = 5_000;
        assert_eq!(
            clients.on_input(TrayInput::Open, t),
            TrayAction::ShowWindow { pid: 300 }
        );
        clients.disconnected(conn);
        assert_eq!(
            clients.on_input(TrayInput::Open, t),
            TrayAction::LaunchWindow
        );

        let conn = clients.try_connect().unwrap();
        clients.subscribed(conn, 400);
        let menu = TrayInput::Menu { x: 1800, y: 1060 };
        assert_eq!(
            clients.on_input(menu, t),
            TrayAction::ShowMenu {
                pid: 400,
                x: 1800,
                y: 1060,
            }
        );
        clients.disconnected(conn);
        assert_eq!(
            clients.on_input(menu, t),
            TrayAction::LaunchMenu { x: 1800, y: 1060 }
        );
    }

    #[test]
    fn a_right_click_without_a_window_starts_one_menu() {
        let mut clients = Clients::new();
        let menu = TrayInput::Menu { x: 10, y: 20 };
        assert_eq!(
            clients.on_input(menu, 0),
            TrayAction::LaunchMenu { x: 10, y: 20 }
        );
        assert_eq!(
            clients.on_input(menu, MENU_GRACE_MS - 1),
            TrayAction::Nothing
        );
        assert_eq!(
            clients.on_input(menu, MENU_GRACE_MS),
            TrayAction::LaunchMenu { x: 10, y: 20 }
        );
    }

    #[test]
    fn a_clock_that_went_back_ends_the_waits() {
        let mut clients = Clients::new();
        assert_eq!(
            clients.on_input(TrayInput::Open, 10_000),
            TrayAction::LaunchWindow
        );
        assert_eq!(
            clients.on_input(TrayInput::Open, 9_000),
            TrayAction::LaunchWindow
        );
    }

    /// A Clients with a spare of pid 77 waiting; its connection.
    fn with_spare(clients: &mut Clients) -> u64 {
        let conn = clients.try_connect().unwrap();
        assert!(clients.spare_ready(conn, 77));
        conn
    }

    #[test]
    fn a_click_without_a_window_wakes_the_spare_once() {
        let mut clients = Clients::new();
        let spare = with_spare(&mut clients);
        // Never a window: it gets no clicks as one, nor a place in hello.
        assert_eq!(clients.window_pid(), None);
        assert_eq!(clients.spare_pid(), Some(77));
        let menu = TrayInput::Menu { x: 5, y: 6 };
        assert_eq!(
            clients.on_input(menu, 1000),
            TrayAction::SpareMenu {
                conn: spare,
                pid: 77,
                x: 5,
                y: 6,
            }
        );
        assert_eq!(clients.spare_pid(), None);
        // The next one, after the menu's wait, has no spare left.
        assert_eq!(
            clients.on_input(menu, 1000 + MENU_GRACE_MS),
            TrayAction::LaunchMenu { x: 5, y: 6 }
        );

        let spare = with_spare(&mut clients);
        assert_eq!(
            clients.on_input(TrayInput::Open, 5000),
            TrayAction::SpareWindow {
                conn: spare,
                pid: 77
            }
        );
        // A double click acts once, then the window is on its way.
        assert_eq!(clients.on_input(TrayInput::Open, 5100), TrayAction::Nothing);
        assert_eq!(clients.on_input(TrayInput::Open, 6000), TrayAction::Nothing);
    }

    #[test]
    fn a_window_gets_the_clicks_before_the_spare() {
        let mut clients = Clients::new();
        with_spare(&mut clients);
        let window = clients.try_connect().unwrap();
        clients.subscribed(window, 300);
        assert_eq!(
            clients.on_input(TrayInput::Open, 0),
            TrayAction::ShowWindow { pid: 300 }
        );
        let menu = TrayInput::Menu { x: 1, y: 2 };
        assert_eq!(
            clients.on_input(menu, 0),
            TrayAction::ShowMenu {
                pid: 300,
                x: 1,
                y: 2
            }
        );
        assert_eq!(clients.spare_pid(), Some(77));
    }

    #[test]
    fn one_spare_waits_at_a_time_and_only_while_connected() {
        let mut clients = Clients::new();
        let first = with_spare(&mut clients);
        let second = clients.try_connect().unwrap();
        assert!(!clients.spare_ready(second, 88));
        assert_eq!(clients.spare_conn(), Some(first));
        clients.disconnected(first);
        assert_eq!(clients.spare_pid(), None);
        assert!(!clients.spare_ready(first, 77));
        assert!(clients.spare_ready(second, 88));
    }

    #[test]
    fn a_spare_that_died_before_its_push_leaves_no_wait() {
        let mut clients = Clients::new();
        let spare = with_spare(&mut clients);
        assert_eq!(
            clients.on_input(TrayInput::Open, 5000),
            TrayAction::SpareWindow {
                conn: spare,
                pid: 77
            }
        );
        // The push did not arrive: the same click again starts a window.
        clients.disconnected(spare);
        assert_eq!(
            clients.on_input(TrayInput::Open, 5000),
            TrayAction::LaunchWindow
        );

        let spare = with_spare(&mut clients);
        let menu = TrayInput::Menu { x: 1, y: 2 };
        let t = 5000 + WINDOW_GRACE_MS;
        assert!(matches!(
            clients.on_input(menu, t),
            TrayAction::SpareMenu { .. }
        ));
        clients.disconnected(spare);
        assert_eq!(
            clients.on_input(menu, t),
            TrayAction::LaunchMenu { x: 1, y: 2 }
        );
    }

    #[test]
    fn a_woken_spare_that_ends_later_leaves_newer_waits_alone() {
        let mut clients = Clients::new();
        let spare = with_spare(&mut clients);
        let menu = TrayInput::Menu { x: 1, y: 2 };
        assert!(matches!(
            clients.on_input(menu, 1000),
            TrayAction::SpareMenu { .. }
        ));
        // Its menu closed unused; a later right click starts a menu.
        let t = 1000 + MENU_GRACE_MS;
        assert_eq!(
            clients.on_input(menu, t),
            TrayAction::LaunchMenu { x: 1, y: 2 }
        );
        // The spare's process ends: the new menu is still waited for.
        clients.disconnected(spare);
        assert_eq!(clients.on_input(menu, t + 1), TrayAction::Nothing);
    }

    #[test]
    fn a_spare_starts_a_while_after_its_reason_and_once() {
        let mut clients = Clients::new();
        let t = 1_000_000;
        // The resident's start is the first reason.
        assert!(!clients.spare_due(t));
        assert!(!clients.spare_due(t + SPARE_DELAY_MS - 1));
        assert!(clients.spare_due(t + SPARE_DELAY_MS));
        // On its way.
        assert!(!clients.spare_due(t + SPARE_DELAY_MS + 1000));
        let spare = with_spare(&mut clients);
        assert!(!clients.spare_due(t + SPARE_GRACE_MS * 2));
        // Woken by a menu click: the next one waits the delay again.
        let t = t + SPARE_GRACE_MS * 2;
        assert!(matches!(
            clients.on_input(TrayInput::Menu { x: 0, y: 0 }, t),
            TrayAction::SpareMenu { .. }
        ));
        assert!(!clients.spare_due(t + SPARE_DELAY_MS - 1));
        assert!(clients.spare_due(t + SPARE_DELAY_MS));
        clients.disconnected(spare);
    }

    #[test]
    fn no_spare_starts_while_a_window_is_open_or_on_its_way() {
        let mut clients = Clients::new();
        let t = 1_000_000;
        assert_eq!(
            clients.on_input(TrayInput::Open, t),
            TrayAction::LaunchWindow
        );
        assert!(!clients.spare_due(t));
        assert!(!clients.spare_due(t + SPARE_DELAY_MS));
        let window = clients.try_connect().unwrap();
        clients.subscribed(window, 300);
        let t = t + WINDOW_GRACE_MS;
        assert!(!clients.spare_due(t));
        // It closed: the spare waits the delay from then.
        clients.disconnected(window);
        assert!(!clients.spare_due(t + 1));
        assert!(!clients.spare_due(t + SPARE_DELAY_MS));
        assert!(clients.spare_due(t + 1 + SPARE_DELAY_MS));
    }

    #[test]
    fn spares_that_end_unused_back_off_then_stop() {
        let mut clients = Clients::new();
        let mut t = 0;
        assert!(!clients.spare_due(t));
        t += SPARE_DELAY_MS;
        assert!(clients.spare_due(t));
        // The first one never comes.
        t += SPARE_GRACE_MS;
        assert!(!clients.spare_due(t));
        assert!(!clients.spare_due(t));
        assert!(!clients.spare_due(t + SPARE_DELAY_MS * 2 - 1));
        t += SPARE_DELAY_MS * 2;
        assert!(clients.spare_due(t));
        // The second one comes, then dies unused.
        let spare = with_spare(&mut clients);
        clients.disconnected(spare);
        assert!(!clients.spare_due(t));
        t += SPARE_DELAY_MS * 4;
        assert!(clients.spare_due(t));
        let spare = with_spare(&mut clients);
        clients.disconnected(spare);
        // Three in a row: no more.
        assert!(!clients.spare_due(t));
        assert!(!clients.spare_due(t + SPARE_GRACE_MS * 100));
    }

    #[test]
    fn a_click_on_a_spare_forgives_the_ones_before() {
        let mut clients = Clients::new();
        let first = with_spare(&mut clients);
        clients.disconnected(first);
        let second = with_spare(&mut clients);
        clients.disconnected(second);
        let third = with_spare(&mut clients);
        assert!(matches!(
            clients.on_input(TrayInput::Menu { x: 0, y: 0 }, 0),
            TrayAction::SpareMenu { .. }
        ));
        clients.disconnected(third);
        assert!(!clients.spare_due(10));
        assert!(clients.spare_due(10 + SPARE_DELAY_MS));
    }

    #[test]
    fn now_us_is_after_2025() {
        assert!(now_us() > 1_735_689_600_000_000);
    }

    #[test]
    fn a_window_process_quits_once_its_main_window_closed() {
        assert!(should_quit(true, 1));
        assert!(should_quit(true, 0));
        assert!(!should_quit(false, 1));
        assert!(should_quit(false, 0));
    }
}
