//! The pages of the keyboard, the mouse, the macros and the USB ports, which
//! share what is read of the devices. Keys are heard only during a test or a
//! recording, and only while the window is in front.

use std::time::Duration;

use afla_core::board::{Board, FN};
use afla_core::input::{
    Event, Key, KeyTest, KeyboardView, MouseGroup, MouseTest, MouseView, Names, Setting, What,
};
use afla_core::log::LogTag;
use afla_core::macros::{
    Act, Button, Macro, Macros, Repeat, Stroke, Target, Trigger, Way, strokes, without_way_out,
};
use afla_core::originals::Original;
use afla_core::settings::{Settings, UiMode};
use afla_core::tweaks::TweakId;
use afla_system::input::{self, Listen};
use afla_system::macro_player::{Doing, Player};

use gpui_kit::assets::IconName;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, Question, dev_env};
use crate::i18n::{Both, Tr, input as text};
use crate::page_options;
use crate::pages::Page;
use crate::power_page::in_background;
use crate::settings_store::{self, change_with_original};
use crate::switch::switch;
use crate::theme::Palette;
use crate::widgets::*;

pub mod board;
pub mod device;
mod games;
mod key_colors;
mod keyboard;
mod keys;
pub mod lights;
mod macros;
pub mod magnetic;
mod mouse;
mod opposites;
mod own_keys;
pub mod picker;
mod places;
mod ports;
pub mod reel;
mod supported;
mod switch_drawing;
mod wired;

pub use games::profile_notice;
pub use keyboard::options as keyboard_options;

/// The settings of Windows among the originals.
const PREFIX: &str = "input/";
/// Everything these pages change that is among the originals.
pub const PREFIXES: [&str; 8] = [
    PREFIX,
    device::PREFIX,
    lights::PREFIX,
    own_keys::PREFIX,
    key_colors::PREFIX,
    magnetic::PREFIX,
    wired::PREFIX,
    wired::INSIDE,
];
/// How often the page follows a test.
const TICK: Duration = Duration::from_millis(50);
/// A recording ends by itself after this long.
const LONGEST: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hearing {
    Keys,
    Mouse,
    /// A macro being recorded.
    Macro,
    /// The key that starts one.
    Trigger,
    /// The key that stops one, when it is another.
    Stop,
    /// A key to add to one.
    Step,
    /// The key in place of the chosen ones of a macro.
    Rekey,
    /// What another key does from now on.
    Remap,
    /// The key that starts a measurement (Live monitor).
    Measure,
}

enum Ask {
    MacrosOn,
    Delete(usize),
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct InputState {
    /// The settings were read since the page opened.
    pub asked: bool,
    hearing: Option<Hearing>,
    /// While a test hears the keys, they do their own work.
    rest: Option<afla_system::remap::Rest>,
    keys_of: keys::Keys,
    /// The test of the page shows, in place of its parts.
    testing: bool,
    /// The last test ended because another window came to the front.
    lost: bool,
    /// Tells a test from the ones before it.
    turn: u32,
    letters: board::Letters,
    keys: KeyTest,
    last_key: Option<Key>,
    mouse: MouseTest,
    recorded: Vec<Event>,
    draft: Option<macros::Draft>,
    /// What is searched among the macros.
    macro_query: Option<Entity<gpui_kit::component::input::InputState>>,
    /// What Windows says.
    windows: Vec<(Setting, u32)>,

    names: Names,
    macros: Macros,
    player: Option<Player>,
    /// How each macro is doing, looked at while the page is open.
    doing: Vec<Doing>,
    watching: Option<Task<()>>,
    /// The macros were read, in this mode of the app.
    mode: Option<UiMode>,
    ask: Option<Ask>,
    /// The list of the supported mice, or keyboards, is open.
    supported: bool,
    /// Where the menu of the chosen keys is open.
    key_menu: Option<Point<Pixels>>,
    device: device::Device,
    games: games::Games,
    pub picker: picker::Picker,
    ports: ports::Ports,
    lights: lights::Lights,
    each: key_colors::Each,
    magnetic: magnetic::Magnetic,
    wired: wired::Boards,
    own: own_keys::Own,
}

impl InputState {
    /// Closes the question; false when it wasn't open.
    pub fn close_dialog(&mut self) -> bool {
        self.key_menu.take().is_some()
            || self.ask.take().is_some()
            || std::mem::take(&mut self.supported)
            || self.letters.close()
            || self.picker.close()
    }

    /// Another page opens: nothing is heard any more.
    pub fn leave(&mut self) {
        self.hush();
        self.watching = None;
        self.testing = false;
        self.lost = false;
        self.key_menu = None;
        self.supported = false;
        self.keys_of.leave();
        self.letters.close();
        self.picker.close();
        self.macro_query = None;
        // Read again the next time: the mouse has its own buttons for it.
        self.device.asked = false;
        self.device.bad_picture = None;
        self.ports.asked = false;
        self.lights.asked = false;
        self.each.asked = false;
        self.magnetic.asked = false;
        self.wired.asked = false;
        self.own.asked = false;
    }

    pub fn hears(&self, what: Hearing) -> bool {
        self.hearing == Some(what)
    }

    fn hush(&mut self) {
        if self.hearing.take().is_some() {
            input::hush();
        }
        self.rest = None;
        self.keys.held.clear();
        self.mouse.held = Default::default();
    }

    /// The shortcuts follow the list, the switch and the mode of the app.
    fn play(&mut self) {
        // The old ones first: two players can't have the same shortcuts.
        self.player = None;
        self.doing.clear();
        if self.mode == Some(UiMode::Pro) && self.macros.on && !self.macros.list.is_empty() {
            self.player = Player::start(&self.macros);
        }
    }
}

/// "Ctrl + Alt + F1", for what isn't a macro.
pub fn trigger_name(trigger: afla_core::macros::Trigger, board: Board, at: usize) -> String {
    let mut letters = board::Letters::default();
    letters.follow(board);
    letters.trigger(trigger, at)
}

/// Reads the macros when the app opens, and rests them in Base.
pub fn follow(app: &mut AflaApp, mode: UiMode) {
    let state = &mut app.input;
    if state.mode != Some(mode) {
        if state.mode.is_none() {
            state.macros = settings_store::macros();
            state.keys_of.all = settings_store::remaps();
            state.keys_of.look_there();
        }
        state.mode = Some(mode);
        state.play();
    }
}

/// Reads settings and devices again, off the window's thread.
pub(crate) fn open(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.asked = true;
    let task = cx.background_executor().spawn(async {
        let now = Setting::ALL.map(|setting| (setting, input::read(setting)));
        (now, afla_system::hid::names())
    });
    cx.spawn(async move |this, cx| {
        let (now, names) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.input.windows = (now.into_iter())
                .filter_map(|(setting, now)| Some((setting, now.ok()?)))
                .collect();
            reel::settled(cx);

            if dev_env("AFLA_DEV_INPUT").is_none() {
                this.input.names = names;
            }
            cx.notify();
        });
    })
    .detach();
}

fn set(app: &mut AflaApp, setting: Setting, value: u32, cx: &mut Context<AflaApp>) -> reel::Told {
    let now = (app.input.windows.iter()).find(|(one, now)| *one == setting && *now != value);
    let Some((_, before)) = now.copied() else {
        return reel::Told::Done;
    };
    let name = text::setting(setting)[crate::i18n::at(cx)];
    // A switch has no button of its own to go back.
    let target = (setting != Setting::SwapButtons).then_some(reel::Target::Windows(setting));
    reel::remember(name, target, reel::Back::Windows(setting, before), cx);
    let log = format!(
        "{}: {before} → {value}",
        text::setting(setting)[crate::i18n::at(cx)]
    );
    let job = move || {
        change_with_original(
            setting.key(),
            Some(Original::Number(before)),
            Some(Original::Number(value)),
            || input::write(setting, value),
        )
    };
    in_background(job, None, log, open, cx);
    reel::Told::Sent
}

fn of_key(key: &str) -> Option<Setting> {
    Setting::ALL
        .into_iter()
        .find(|setting| setting.key() == key)
}

/// Puts back one setting of Windows, by its key in the originals.
fn undo_setting(key: &str) -> Result<(), String> {
    let setting = of_key(key).ok_or("unknown setting")?;
    let originals = settings_store::originals();
    let Some(Some(Original::Number(value))) = originals.get(key) else {
        return Err("no original".into());
    };
    input::write(setting, *value)?;
    settings_store::edit_originals(|all| all.forget(key))
}

/// Puts back one value these pages changed, by its key in the originals;
/// `None` for the key of another page.
/// A value of Windows from a backup.
pub fn give_back(
    key: &str,
    before: Option<Original>,
    value: Option<Original>,
) -> Result<(), String> {
    let (Some(setting), Some(Original::Number(number))) = (of_key(key), &value) else {
        return Err("unknown key".into());
    };
    if !setting.takes(*number) {
        return Err(format!("{number}?"));
    }
    let number = *number;
    change_with_original(key, before, value, || input::write(setting, number))
}

/// After a backup was restored: macros, keys and profiles are read again.
pub fn reread(app: &mut AflaApp) {
    app.input.mode = None;
    app.input.games.reread();
}

pub fn undo(key: &str, at: usize) -> Option<Result<(), String>> {
    let prefix = PREFIXES.into_iter().find(|one| key.starts_with(one))?;
    Some(match prefix {
        device::PREFIX => device::undo(key, at),
        lights::PREFIX => lights::undo(key, at),
        own_keys::PREFIX => own_keys::undo(key, at),
        key_colors::PREFIX => key_colors::undo(key, at),
        magnetic::PREFIX => magnetic::undo(key, at),
        wired::PREFIX | wired::INSIDE => wired::undo(key, at),
        _ => undo_setting(key),
    })
}

/// The page a changed value is on and what it is called there, from its key
/// without the `prefix`.
pub fn change_title(prefix: &str, rest: &str, at: usize) -> (Page, String) {
    match prefix {
        device::PREFIX => (Page::Mouse, device::change_title(rest, at)),
        lights::PREFIX => (Page::Keyboard, lights::change_title(rest, at)),
        own_keys::PREFIX => (Page::Keyboard, own_keys::change_title(rest, at)),
        key_colors::PREFIX => (Page::Keyboard, text::EACH_COLOR[at].into()),
        magnetic::PREFIX => (Page::Keyboard, magnetic::change_title(rest, at)),
        wired::PREFIX | wired::INSIDE => (Page::Keyboard, wired::change_title(prefix, rest, at)),
        _ => match of_key(&format!("{prefix}{rest}")) {
            Some(setting) if setting.is_of_keys() => {
                (Page::Keyboard, text::setting(setting)[at].into())
            }
            Some(setting) => (Page::Mouse, text::setting(setting)[at].into()),
            None => (Page::Mouse, rest.into()),
        },
    }
}

/// The settings of the keyboard, or the ones of the mouse, that are not as
/// they were.
fn changed(of_keys: bool) -> Vec<Setting> {
    let originals = settings_store::originals();
    (Setting::ALL.into_iter())
        .filter(|one| one.is_of_keys() == of_keys && originals.get(one.key()).is_some())
        .collect()
}

fn restore(of_keys: bool, cx: &mut Context<AflaApp>) {
    let done = text::RESTORED[crate::i18n::at(cx)].to_string();
    let job = move || {
        // Every one is tried, whatever becomes of the ones before.
        let all = changed(of_keys).into_iter();
        let all: Vec<_> = all.map(|setting| undo_setting(setting.key())).collect();
        all.into_iter().collect()
    };
    in_background(job, Some(done.clone()), done, open, cx);
}

/// Starts to listen, until the user stops, clicks a field to write in it, or
/// another window comes in front.
pub fn start(app: &mut AflaApp, hearing: Hearing, window: &mut Window, cx: &mut Context<AflaApp>) {
    let Some(handle) = crate::tray_menu::hwnd(window) else {
        return;
    };
    app.input.hush();
    let to = match hearing {
        Hearing::Mouse => Listen::Mouse,
        _ => Listen::Keyboard,
    };
    if let Err(error) = input::listen(handle, to) {
        settings_store::set_failure_in(cx, LogTag::App, error);
        return;
    }
    let state = &mut app.input;
    state.hearing = Some(hearing);
    state.rest = afla_system::remap::Rest::start();
    if to == Listen::Keyboard {
        // No field hears the keys now.
        window.focus(&app.focus, cx);
    }
    state.lost = false;
    state.keys.new_clock();
    state.mouse.new_clock();
    if hearing == Hearing::Mouse {
        // The panel of the test, under the title and the views: the wheel
        // won't move the page any more.
        app.page_scroll.scroll_to_top_of_item(2);
    }
    let state = &mut app.input;
    state.turn += 1;
    let turn = state.turn;
    if !matches!(hearing, Hearing::Keys | Hearing::Mouse) {
        state.recorded.clear();
        state.keys = KeyTest::default();
    }
    cx.notify();
    cx.spawn_in(window, async move |this, cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            let goes_on = this.update_in(cx, |this, window, cx| {
                if this.input.turn != turn || this.input.hearing.is_none() {
                    return false;
                }
                let goes_on = follow_test(this, cx);
                // A field was clicked: it wants the keys back.
                if goes_on && to == Listen::Keyboard && !this.focus.is_focused(window) {
                    // Without a notice, if nothing was heard yet.
                    finish(this, false, cx);
                    return false;
                }
                goes_on
            });
            if !goes_on.unwrap_or(false) {
                break;
            }
        }
    })
    .detach();
}

/// Takes what was heard; false when the test ends.
fn follow_test(app: &mut AflaApp, cx: &mut Context<AflaApp>) -> bool {
    let Some((mut events, now)) = input::heard() else {
        return false;
    };
    if app.input.hearing != Some(Hearing::Keys) {
        // Only to try it: Windows can neither send Fn nor start anything with it.
        events.retain(|one| !matches!(one.what, What::Key { key: FN, .. }));
    }
    if !events.is_empty() {
        cx.notify();
    }
    let mut done = false;
    for event in &events {
        let state = &mut app.input;
        state.lost |= event.what == What::Lost;
        if state.hearing == Some(Hearing::Mouse) {
            state.mouse.hear(*event);
        } else {
            if let What::Key { key, down: true } = event.what {
                state.last_key = Some(key);
                if state.hearing == Some(Hearing::Keys) {
                    crate::party::dress::typed(key, &state.letters.label(key), cx);
                }
                if let Some(
                    hearing @ (Hearing::Trigger
                    | Hearing::Stop
                    | Hearing::Step
                    | Hearing::Rekey
                    | Hearing::Measure),
                ) = state.hearing
                {
                    // Esc leaves without choosing.
                    let held = state.keys.held.clone();
                    done |= key == afla_core::input::ESC
                        || !done && macros::hear(app, hearing, key, &held, cx);
                }
            }
            if app.input.hearing == Some(Hearing::Remap)
                && let What::Key { key, down } = event.what
            {
                let held = app.input.keys.held.clone();
                done |= done || keys::hear(app, key, down, &held, cx);
            }
            app.input.keys.hear(*event);
        }
    }
    let state = &mut app.input;
    let recording = state.hearing == Some(Hearing::Macro);
    if recording {
        state.recorded.extend(events);
    }
    let out = state.keys.wants_out(now);
    if out && recording {
        without_way_out(&mut state.recorded);
    }
    let ends = state.lost || out || done || recording && now > LONGEST;
    if ends {
        stop(app, cx);
    }
    !ends
}

fn stop(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    finish(app, true, cx);
}

/// The test or the recording ends; `says`: also when nothing was recorded.
fn finish(app: &mut AflaApp, says: bool, cx: &mut Context<AflaApp>) {
    let state = &mut app.input;
    if !matches!(state.hearing, Some(Hearing::Keys | Hearing::Mouse)) {
        // What was typed stays only in the macro to confirm.
        let made = strokes(&std::mem::take(&mut state.recorded));
        state.keys = KeyTest::default();
        state.last_key = None;
        if state.hearing == Some(Hearing::Macro) {
            if !made.is_empty() {
                macros::recorded(app, &made, cx);
            } else if says {
                let text = text::NO_KEYS[crate::i18n::at(cx)];
                settings_store::show_notice(cx, text.into(), false);
            }
        }
    }
    app.input.hush();
    cx.notify();
}

pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    if app.input.supported {
        let mice = app.page == Page::Mouse;
        return Some(supported::dialog(mice, s.supported, ui, at, cx));
    }
    let close = |this: &mut AflaApp| {
        this.input.close_dialog();
    };
    Some(match *app.input.ask.as_ref()? {
        Ask::MacrosOn => crate::app::ask(
            Question {
                id: "input-macros-ask",
                icon: IconName::TriangleAlert,
                title: text::ON_TITLE[at].into(),
                yes: text::ON_YES[at].into(),
                kind: ButtonKind::Primary,
            },
            body_text(text::ANTICHEAT[at], &p),
            close,
            |this, cx| {
                this.input.ask = None;
                macros::turn(this, true, cx);
            },
            ui,
            tr,
            cx,
        ),
        Ask::Delete(which) => {
            let title =
                text::DELETE_TITLE[at].replace("{keys}", &macros::title(&app.input, which, at));
            crate::app::ask(
                Question {
                    id: "input-delete-ask",
                    icon: IconName::Trash,
                    title: title.into(),
                    yes: text::DELETE[at].into(),
                    kind: ButtonKind::Danger,
                },
                body_text(text::DELETE_TEXT[at], &p),
                close,
                move |this, cx| {
                    this.input.ask = None;
                    macros::delete(this, which, cx);
                },
                ui,
                tr,
                cx,
            )
        }
    })
}

/// Development builds only: AFLA_DEV_INPUT shows a page in use. Nothing is
/// heard, changed or played.
fn made_up(app: &mut AflaApp, what: &str, window: &mut Window, cx: &mut Context<AflaApp>) {
    let page = app.page;
    let state = &mut app.input;
    let mut at = Duration::ZERO;
    state.names = Names {
        keyboards: vec!["Keychron K8 Pro".into()],
        mice: vec!["R5 Ultra Mouse 2.4G".into()],
    };
    let battery = afla_core::mouse::Battery {
        percent: if what == "low" { 14 } else { 58 },
        charging: what == "plugged",
    };
    let mut press = |key, down, after: u64| {
        at += Duration::from_millis(after);
        let what = What::Key { key, down };
        Event { at, what }
    };
    match what {
        "keys" => {
            state.testing = true;
            state.hearing = Some(Hearing::Keys);
            for key in (0x02..0x0c).chain(0x10..0x1a).chain([0x120]) {
                state.keys.hear(press(key, true, 300));
                state.keys.hear(press(key, false, 80));
            }
            state.keys.hear(press(0x19, true, 200));
            state.keys.hear(press(0x19, false, 60));
            state.keys.hear(press(0x19, true, 9));
            state.keys.hear(press(0x19, false, 60));
            for key in [0x1e, 0x1f, 0x20] {
                state.keys.hear(press(key, true, 10));
                state.last_key = Some(key);
            }
        }
        "device" | "plugged" | "low" => device::made_up(state, false, false, battery),
        "remap" => {
            let of = match page {
                Page::Mouse => keys::Of::Button(Button::Back),
                _ => keys::Of::Key(0x3a),
            };
            device::made_up(state, false, false, battery);
            keys::made_up(state, of);
        }
        "lights" => {
            lights::made_up(state);
            key_colors::made_up(state);
        }
        "switches" | "steps" | "pad" | "pair" => magnetic::made_up(state, what),
        "wired" => wired::made_up(state),
        "own" => own_keys::made_up(state),
        "supported" => state.supported = true,
        "ports" => ports::made_up(state),
        "pick" => picker::toggle(app, picker::For::Profile, window, cx),
        "asleep" => device::made_up(state, true, false, battery),
        "locked" => device::made_up(state, false, true, battery),
        "games" => {
            device::made_up(state, false, false, battery);
            games::made_up(state);
        }
        // Neither the mouse nor the keyboard is one the app knows.
        "unknown" => {
            state.device.asked = true;
            state.lights.asked = true;
            state.wired.asked = true;
            state.magnetic.asked = true;
            state.own.asked = true;
            state.lights.heard = true;
            state.own.heard = true;
            state.wired.heard = true;
            state.magnetic.heard = true;
        }
        "picture" => {
            device::made_up(state, false, false, battery);
            let at = crate::i18n::at(cx);
            state.device.bad_picture = Some(text::PICTURE_UNREAD[at].into());
        }
        "mouse" => {
            state.testing = true;
            device::made_up(state, false, false, battery);
            state.hearing = Some(Hearing::Mouse);
            let mut hear = |ms, what| {
                let at = Duration::from_millis(ms);
                state.mouse.hear(Event { at, what });
            };
            for ms in 0..1200 {
                hear(ms, What::Move { device: 1, far: 9 });
            }
            for (ms, button, down) in [(0, 0, true), (70, 0, false), (85, 0, true), (99, 1, true)] {
                hear(2000 + ms, What::Button { button, down });
            }
            for step in 0..14 {
                hear(3000 + step * 90, What::Wheel(120));
            }
        }
        "macros" | "delete" | "macro-on" | "draft" | "recording" | "trigger" | "macro-mouse" => {
            let one = |name: &str, key, repeat, pairs: usize| {
                let mut one = Macro {
                    name: name.into(),
                    trigger: Trigger {
                        key,
                        ctrl: repeat == Repeat::Once,
                        alt: repeat == Repeat::Once,
                        shift: false,
                    },
                    repeat,
                    ..Default::default()
                };
                one.strokes = (0..pairs * 2)
                    .map(|at| Stroke::key(0x1e + (at / 2 % 6) as Key, at % 2 == 0, 140))
                    .collect();
                one
            };
            let aimed = Target {
                name: "Notepad".into(),
                file: r"C:\Windows\notepad.exe".into(),
                folder: false,
                way: Way::Window,
            };
            state.macros = Macros {
                on: what != "macro-on",
                list: vec![
                    one("Email", 0x3b, Repeat::Once, 12),
                    one("", 0x40, Repeat::Held, 5),
                    Macro {
                        target: Some(aimed.clone()),
                        ..one("Farm", 0x42, Repeat::Loop, 1)
                    },
                ],
            };
            state.doing = vec![Doing::default(); 3];
            state.doing[1].taken = true;
            state.doing[2].playing = true;
            let new = one("Combo", 0x41, Repeat::Times(5), 6);
            for key in [0x1e, 0x1f, 0x39, 0x20, 0x21] {
                state.recorded.push(press(key, true, 90));
                state.recorded.push(press(key, false, 60));
            }
            state.hearing = match what {
                "recording" => Some(Hearing::Macro),
                "trigger" => Some(Hearing::Trigger),
                _ => None,
            };
            state.ask = match what {
                "delete" => Some(Ask::Delete(0)),
                "macro-on" => Some(Ask::MacrosOn),
                _ => None,
            };
            if matches!(what, "draft" | "recording" | "trigger") {
                let mut draft = macros::Draft::new(None, new, window, cx);
                draft.chosen = [2].into();
                app.input.draft = Some(draft);
            }
            if what == "macro-mouse" {
                let mut new = one("Farm", 0x42, Repeat::Loop, 0);
                new.target = Some(aimed);
                new.gap_ms = 500;
                let at = |x, y| afla_core::macros::Point { x, y };
                for act in [
                    places::click(Button::Left, 1, Some(at(420, 310))),
                    places::click(Button::Left, 2, Some(at(700, 520))),
                    places::click(Button::Right, 1, Some(at(1100, 700))),
                    Act::Drag {
                        drag: Button::Left,
                        from: at(500, 800),
                        to: at(1200, 420),
                        ms: 300,
                    },
                ] {
                    new.insert_act(act, None);
                }
                let mut draft = macros::Draft::new(None, new, window, cx);
                draft.chosen = if dev_env("AFLA_DEV_MACRO_MANY").is_some() {
                    [0, 1, 2].into()
                } else {
                    [1].into()
                };
                app.input.draft = Some(draft);
                places::look(app, window, cx);
            }
        }
        _ => {}
    }
}

pub fn render(
    app: &mut AflaApp,
    window: &mut Window,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let at = s.language as usize;
    let page = app.page;
    reel::on(page, cx);
    if !app.input.asked {
        open(app, cx);
        if let Some(what) = dev_env("AFLA_DEV_INPUT") {
            made_up(app, &what, window, cx);
        }
    }
    app.input.letters.follow(s.board);
    if page == Page::Keyboard {
        magnetic::follow(app, cx);
        wired::follow(app, cx);
    }
    let subtitle = match page {
        Page::Keyboard => text::KEYBOARD_SUBTITLE,
        Page::Mouse => text::MOUSE_SUBTITLE,
        Page::Macros => text::MACROS_SUBTITLE,
        _ => text::USB_SUBTITLE,
    };
    let this = cx.entity();
    let turned = move |cx: &mut App| {
        this.update(cx, |this, _| this.input.leave());
        reel::forget(cx);
        cx.set_global(settings_store::AppNotice(None));
    };
    let views = match page {
        _ if app.input.testing => Some(leave_test(page, ui, at, cx)),
        Page::Keyboard => {
            let views = [
                (KeyboardView::Keys, IconName::Keyboard),
                (KeyboardView::Depth, IconName::ArrowDownToLine),
                (KeyboardView::Lights, IconName::Lightbulb),
            ];
            let views = (views.into_iter().zip(text::KEYBOARD_VIEWS))
                .filter(|((view, _), _)| {
                    *view != KeyboardView::Depth || app.input.magnetic.is_there()
                })
                .map(|((view, icon), name)| (view, name[at].into(), icon))
                .collect();
            let views = segmented_with_icons(
                "keyboard-views",
                views,
                keyboard::shown(app, &s),
                ui,
                cx,
                move |view, cx| {
                    turned(cx);
                    settings_store::save_view(cx, |s| s.keyboard_view = view);
                },
            );
            Some(views.into_any_element())
        }
        Page::Mouse => {
            let views = [
                (MouseView::Settings, IconName::SlidersHorizontal),
                (MouseView::Games, IconName::Gamepad2),
                (MouseView::Icon, IconName::AppWindow),
            ];
            let views = (views.into_iter().zip(text::MOUSE_VIEWS))
                .map(|((view, icon), name)| (view, name[at].into(), icon))
                .collect();
            let views = segmented_with_icons(
                "mouse-views",
                views,
                s.mouse_view,
                ui,
                cx,
                move |view, cx| {
                    turned(cx);
                    settings_store::save_view(cx, |s| s.mouse_view = view);
                },
            );
            Some(views.into_any_element())
        }
        _ => None,
    };
    let back = reel::back_button(ui, at, cx);
    let tests = matches!(page, Page::Keyboard | Page::Mouse) && !app.input.testing;
    let tests = tests.then(|| {
        [
            supported::open_button(page, ui, at, cx),
            test_button(page, ui, at, cx),
        ]
    });
    let title = page.info(s.language, s.mode).title;
    let subtitle = s.explain.pick(subtitle)[at];
    let head = if page == Page::Keyboard {
        let options = page_options::PageOptions::Keyboard;
        page_options::header(title, subtitle, options, ui, crate::i18n::tr(cx), cx)
    } else {
        page_header(title, subtitle, &p)
    };
    let mut blocks = vec![head.into_any_element()];
    if views.is_some() || back.is_some() {
        blocks.push(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .justify_between()
                .children(views)
                .child(
                    h_flex()
                        .gap_3()
                        .children(back)
                        .children(tests.into_iter().flatten()),
                )
                .into_any_element(),
        );
    }
    // What went wrong, or was put back.
    let notice = notice_banner(settings_store::notice(cx), &p);
    blocks.extend(notice.map(IntoElement::into_any_element));
    blocks.extend(match page {
        Page::Keyboard => keyboard::render(app, &s, ui, at, window, cx),
        Page::Mouse => mouse::render(app, &s, ui, at, window, cx),
        Page::Macros => vec![macros::render(app, ui, at, window, cx)],
        _ => ports::render(app, ui, at, cx),
    });
    // Beside the drawing of the mouse each setting stays on one line.
    let wide = match page {
        Page::Mouse => 1120.,
        _ => PAGE_MAX_WIDTH,
    };
    crate::widgets::page(page.id(), Some(wide), blocks, &ui.scroll)
}

/// Where to write about a device: `words` says why.
fn tell_us(key: &'static str, words: Both, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let tr = crate::i18n::tr(cx);
    h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(body_text(words[at], &ui.p).flex_1().min_w(size_px(220.)))
        .child(link_button(
            key,
            tr.join_discord,
            Mark::Brand(crate::assets::DISCORD_ICON),
            crate::links::DISCORD,
            false,
            tr.link_soon,
            ui,
            cx,
        ))
}

/// The menu of a right click on the drawing, for all the chosen keys.
pub fn key_menu(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let position = app.input.key_menu?;
    let s = settings_store::settings(cx);
    let at = s.language as usize;
    let (title, rows) = match keyboard::shown(app, &s) {
        KeyboardView::Depth => magnetic::menu(app, ui, at, cx),
        _ => keys::menu(app, ui, at, cx),
    };
    let close = |this: &mut AflaApp| this.input.key_menu = None;
    Some(crate::widgets::context_menu(
        position,
        270.,
        Some(title.into()),
        rows,
        close,
        window,
        &ui.p,
        cx,
    ))
}

/// A row of that menu.
fn key_menu_row(
    id: &'static str,
    icon: IconName,
    name: &'static str,
    act: impl Fn(&mut AflaApp, &mut Context<AflaApp>) + 'static,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let click = cx.listener(move |this, _: &ClickEvent, _, cx| {
        this.input.key_menu = None;
        act(this, cx);
        cx.notify();
    });
    menu_row(id, icon, name, click, ui, cx)
}

/// The button that opens the test of the page, which starts at once.
fn test_button(page: Page, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let (hearing, name) = match page {
        Page::Keyboard => (Hearing::Keys, text::TRY_KEYBOARD),
        _ => (Hearing::Mouse, text::TRY_MOUSE),
    };
    button(
        "input-test",
        name[at],
        Some(IconName::Play),
        ButtonKind::Primary,
        cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.input.keys_of.leave();
            this.input.testing = true;
            start(this, hearing, window, cx);
            cx.notify();
        }),
        ui,
        cx,
    )
}

/// Back from the test to the parts of the page.
fn leave_test(page: Page, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let name = match page {
        Page::Keyboard => text::BACK_KEYBOARD,
        _ => text::BACK_MOUSE,
    };
    button(
        "input-test-leave",
        name[at],
        Some(IconName::ArrowLeft),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.input.leave();
            cx.notify();
        }),
        ui,
        cx,
    )
}

/// The names some devices give themselves; `other` when they don't.
fn joined<N: AsRef<str>>(names: &[N], other: &str) -> String {
    if names.is_empty() {
        return other.into();
    }
    let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    names.join(" · ")
}

/// Where the control of a setting goes.
enum Control {
    /// Beside its name: a switch, or something as small.
    Beside(AnyElement),
    /// Under its name.
    Below(AnyElement),
}

/// The grid of a panel's settings: two beside each other when there is room.
fn tuners(id: &'static str, cx: &App) -> Div {
    let factor = settings_store::settings(cx).text_factor();
    fitting_grid(id, 2, 340. * factor, cx).gap_x_8().gap_y_6()
}

/// A setting in a grid: its name, its control and, small, what it does.
fn tuner(
    icon: IconName,
    name: impl Into<SharedString>,
    words: impl Into<SharedString>,
    control: Control,
    advice: Option<AnyElement>,
    p: &Palette,
) -> Div {
    let (beside, below) = match control {
        Control::Beside(control) => (Some(control), None),
        Control::Below(control) => (None, Some(control)),
    };
    let words: SharedString = words.into();
    v_flex()
        .gap_2()
        .child(
            h_flex()
                .min_h(size_px(28.))
                .gap_2()
                .items_center()
                .child(Icon::new(icon).size(size_px(16.)).text_color(p.accent))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name.into()),
                )
                .children(beside),
        )
        .children(below)
        .when(!words.is_empty(), |one| {
            one.child(div().text_xs().text_color(p.muted).child(words))
        })
        .children(advice)
}

/// A setting on one line: its name on the left and its control on the right.
/// What it does shows with the mouse over the name.
fn compact(
    icon: IconName,
    name: &'static str,
    words: &'static str,
    control: Control,
    advice: Option<AnyElement>,
    p: &Palette,
    cx: &App,
) -> Div {
    let (Control::Beside(control) | Control::Below(control)) = control;
    let title = h_flex()
        .id(name)
        .gap_2()
        .items_center()
        .child(Icon::new(icon).size(size_px(16.)).text_color(p.accent))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
        .when(!words.is_empty(), |title| {
            let sign = Icon::new(IconName::Info).size(size_px(13.));
            (title.child(sign.flex_shrink_0().text_color(p.dim))).safe_tooltip(
                cx,
                move |window, cx| {
                    Tooltip::element(move |_, _| div().max_w(size_px(300.)).child(words))
                        .build(window, cx)
                },
            )
        });
    h_flex()
        .flex_wrap()
        .gap_x_4()
        .gap_y_1()
        .min_h(size_px(38.))
        .items_center()
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(190.))
                .items_start()
                .child(title)
                // Under the name, not under its icon.
                .children(advice.map(|advice| div().pl(size_px(24.)).child(advice))),
        )
        .child(control)
}

/// A group of settings: what they are, the button that brings back the
/// original ones, and the settings.
fn group(words: &'static str, back: Option<AnyElement>, all: Div, p: &Palette) -> Div {
    v_flex()
        .gap_4()
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .child(body_text(words, p).flex_1().min_w_0())
                .children(back),
        )
        .child(all)
}

/// How tall the rows of small buttons, of buttons and of joined choices are.
const CHIPS: f32 = 28.;
const BUTTON: f32 = 34.;
const CHOICES: f32 = 42.;

/// A choice on one line: its name and, beside, what to choose from; `tall` is
/// the height of one row of it.
fn line(name: &'static str, tall: f32, side: impl IntoElement, p: &Palette) -> Div {
    let tall = size_px(tall);
    h_flex()
        .flex_wrap()
        .gap_3()
        // Beside the first line of what there is to choose from.
        .items_start()
        .child(
            h_flex()
                .w(size_px(120.))
                .h(tall)
                .text_sm()
                .text_color(p.muted)
                .child(name),
        )
        .child(
            h_flex()
                .flex_1()
                .min_w(size_px(200.))
                .min_h(tall)
                .child(side),
        )
}

/// A setting: its icon, its name, what it does and its control, which goes
/// below when there is no room beside.
fn setting_row(
    icon: IconName,
    name: &'static str,
    words: &'static str,
    side: AnyElement,
    p: &Palette,
) -> Div {
    setting_row_beside(icon, name, words, 220., side, p)
}

/// The same, with a `side` so wide that the words can have as little as `least`.
fn setting_row_beside(
    icon: IconName,
    name: &'static str,
    words: &'static str,
    least: f32,
    side: AnyElement,
    p: &Palette,
) -> Div {
    v_flex().gap_2().child(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(Icon::new(icon).size(size_px(20.)).text_color(p.accent))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(least))
                    .gap_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                    .when(!words.is_empty(), |text| text.child(body_text(words, p))),
            )
            .child(side),
    )
}

/// What the app suggests for a setting, green when it is so.
fn suggested(done: bool, best: &str, at: usize, p: &Palette) -> AnyElement {
    let color = if done { p.green_text } else { p.muted };
    let words = text::ADVISED[at].replace("{value}", best);
    h_flex()
        .gap_1p5()
        .items_center()
        .when(done, |line| {
            let mark = Icon::new(IconName::Check).size(size_px(13.));
            line.child(mark.text_color(color))
        })
        .child(div().text_xs().text_color(color).child(words))
        .into_any_element()
}

/// The same, with the button to make it so.
fn advice(
    id: &str,
    done: bool,
    best: String,
    apply: impl Fn(&mut AflaApp, &mut Context<AflaApp>) + 'static,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if done {
        return suggested(done, &best, at, &ui.p);
    }
    let button = small_button(
        format!("advice-{id}"),
        text::ADVISED_USE[at].replace("{value}", &best),
        Some(IconName::Check),
        ButtonKind::Secondary,
        cx.listener(move |this, _: &ClickEvent, _, cx| apply(this, cx)),
        ui,
        cx,
    );
    h_flex().child(button).into_any_element()
}

/// What a test is, and its buttons.
fn test_head(
    state: &InputState,
    hearing: Hearing,
    words: &'static str,
    used: bool,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let on = state.hearing == Some(hearing);
    let action = if on {
        stop_button(ui, at, cx)
    } else {
        button(
            "input-start",
            text::START[at],
            Some(IconName::Play),
            ButtonKind::Primary,
            cx.listener(move |this, _: &ClickEvent, window, cx| start(this, hearing, window, cx)),
            ui,
            cx,
        )
    };
    v_flex()
        .gap_3()
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(body_text(words, &p).flex_1().min_w(size_px(260.)))
                .child(
                    h_flex()
                        .gap_3()
                        .children((used && !on).then(|| {
                            button(
                                "input-reset",
                                text::RESET[at],
                                Some(IconName::RotateCcw),
                                ButtonKind::Secondary,
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.input.keys = Default::default();
                                    this.input.mouse = Default::default();
                                    this.input.last_key = None;
                                    this.input.lost = false;
                                    cx.notify();
                                }),
                                ui,
                                cx,
                            )
                        }))
                        .child(action),
                ),
        )
        .when(state.lost && !on, |head| {
            head.child(attention(text::LOST[at], &p))
        })
}

pub fn stop_button(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    button(
        "input-stop",
        text::STOP[at],
        Some(IconName::Square),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| stop(this, cx)),
        ui,
        cx,
    )
}

/// A number of a test: its name, the value and what it means.
fn tile(
    name: impl Into<SharedString>,
    value: impl Into<SharedString>,
    note: Option<SharedString>,
    bad: bool,
    p: &Palette,
) -> Div {
    card(p)
        .gap_2()
        .child(div().child(name.into()))
        .child(
            div()
                .text_size(text_px(22.))
                .line_height(text_px(28.))
                .font_weight(FontWeight::BOLD)
                .when(bad, |value| value.text_color(p.danger_text))
                .child(value.into()),
        )
        .children(note.map(|note| div().text_xs().text_color(p.muted).child(note)))
}

/// What a value means; about, for the keyboard: Windows gives only the ends.
fn value(setting: Setting, now: u32, at: usize) -> String {
    match setting {
        Setting::PointerSpeed => format!("{now} / 20"),
        Setting::WheelLines => match now {
            1 => text::LINES_ONE[at].into(),
            Setting::WHOLE_SCREEN => text::LINES_SCREEN[at].into(),
            _ => text::LINES_MANY[at].replace("{n}", &now.to_string()),
        },
        Setting::DoubleClick => format!("{now} ms"),
        Setting::SwapButtons if now == 0 => text::OFF[at].into(),
        Setting::SwapButtons => text::ON[at].into(),
        Setting::RepeatDelay => format!("{} ms", (now + 1) * 250),
        Setting::RepeatSpeed => {
            let times = 2.5 + now as f32 * 27.5 / 31.;
            text::A_SECOND[at].replace("{n}", &format!("{times:.0}"))
        }
    }
}

/// The settings of Windows for the keyboard, or for the mouse.
fn windows(
    app: &AflaApp,
    of_keys: bool,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let rows = (app.input.windows.iter()).filter(|(setting, _)| setting.is_of_keys() == of_keys);
    let mut grid = match of_keys {
        true => tuners("windows-keys", cx),
        false => v_flex().gap_2(),
    };
    for (setting, now) in rows {
        let (setting, now) = (*setting, *now);
        let (icon, best) = match setting {
            // Every step of the mouse is one of the pointer.
            Setting::PointerSpeed => (IconName::MousePointer2, Some(10)),
            Setting::WheelLines => (IconName::ArrowUpDown, None),
            Setting::DoubleClick => (IconName::MousePointerClick, None),
            Setting::SwapButtons => (IconName::ArrowLeftRight, None),
            Setting::RepeatDelay => (IconName::Timer, None),
            Setting::RepeatSpeed => (IconName::Repeat, None),
        };
        let best = best.map(|best| {
            let set = move |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
                set(this, setting, best, cx);
            };
            let words = best.to_string();
            advice(setting.key(), now == best, words, set, ui, at, cx)
        });
        let name = text::setting(setting)[at];
        let control = if setting == Setting::SwapButtons {
            let turn = move |this: &mut AflaApp, _: &mut Window, cx: &mut Context<AflaApp>| {
                set(this, setting, 1 - now.min(1), cx);
            };
            Control::Beside(switch("input-swap", now != 0, turn, ui, cx))
        } else {
            let (least, most) = setting.range();
            let step = if setting == Setting::DoubleClick {
                50
            } else {
                1
            };
            let look = reel::Look {
                name,
                values: (least..=most).step_by(step).collect(),
                now,
                exact: false,
                show: &|now| value(setting, now, at),
            };
            let turned = reel::render(reel::Target::Windows(setting), look, ui, at, window, cx);
            Control::Below(turned.into_any_element())
        };
        let words = text::setting_text(setting)[at];
        grid = grid.child(match of_keys {
            true => tuner(icon, name, words, control, best, &p),
            false => compact(icon, name, words, control, best, &p, cx),
        });
        if setting == Setting::PointerSpeed {
            grid = grid.children(acceleration(app, ui, at, cx));
        }
    }
    let back = (!changed(of_keys).is_empty()).then(|| {
        small_button(
            "input-restore",
            text::BACK[at],
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(move |_, _: &ClickEvent, _, cx| restore(of_keys, cx)),
            ui,
            cx,
        )
    });
    if !of_keys {
        return group(text::POINTER_TEXT[at], back, grid, &p).into_any_element();
    }
    let (name, words) = (text::REPEATING[at], text::REPEATING_TEXT[at]);
    card(&p)
        .gap_5()
        .child(headline(IconName::Repeat, name, words, &p).children(back))
        .child(grid)
        .into_any_element()
}

/// The optimization turns the acceleration off.
fn acceleration(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Option<Div> {
    let steady = (app.tweaks.iter())
        .find(|(id, _)| *id == TweakId::PointerPrecision)
        .and_then(|(_, state)| state.clone().ok())?;
    let turn = |this: &mut AflaApp, steady: bool, cx: &mut Context<AflaApp>| {
        let id = TweakId::PointerPrecision;
        settings_store::remember_hand_switch(cx, id, steady);
        settings_store::set_tweak(cx, id, steady);
        this.refresh_tweaks(cx);
        cx.notify();
    };
    let toggle = switch(
        "input-acceleration",
        !steady,
        move |this, _, cx| turn(this, !steady, cx),
        ui,
        cx,
    );
    let best = suggested(steady, &text::OFF[at].to_lowercase(), at, &ui.p);
    Some(compact(
        IconName::Activity,
        text::ACCELERATION[at],
        text::ACCELERATION_TEXT[at],
        Control::Beside(toggle),
        Some(best),
        &ui.p,
        cx,
    ))
}
