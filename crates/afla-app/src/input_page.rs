//! Keyboard and mouse: tests of the keys and of the mouse, a few settings of
//! Windows and, in Pro, simple macros. Keys are heard only during a test or a
//! recording, and only while the window is in front.

use std::time::Duration;

use afla_core::board::Board;
use afla_core::input::{Event, InputTab, Key, KeyTest, Maker, MouseTest, Names, Setting, What};
use afla_core::log::LogTag;
use afla_core::macros::{
    Act, Button, Macro, Macros, Repeat, Stroke, Target, Trigger, Way, strokes, without_way_out,
};
use afla_core::originals::Original;
use afla_core::settings::{Settings, UiMode};
use afla_core::tweaks::TweakId;
use afla_system::input::{self, Listen};
use afla_system::macro_player::{Doing, Player};
use afla_system::maker_apps::{self, Opens};
use gpui_kit::assets::IconName;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, Question, dev_env};
use crate::i18n::{Both, Tr, input as text};
use crate::pages::Page;
use crate::power_page::in_background;
use crate::settings_store::{self, change_with_original};
use crate::switch::switch;
use crate::theme::Palette;
use crate::widgets::*;

mod board;
pub mod device;
mod games;
pub mod lights;
mod macros;
pub mod magnetic;
mod picker;
mod places;
mod ports;
mod reel;

/// The page's values among the originals.
pub const PREFIX: &str = "input/";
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
    /// A key to add to one.
    Step,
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
    /// What Windows says.
    windows: Vec<(Setting, u32)>,
    changed: bool,
    makers: Vec<(Maker, Option<Opens>)>,
    names: Names,
    macros: Macros,
    player: Option<Player>,
    /// How each macro is doing, looked at while the page is open.
    doing: Vec<Doing>,
    watching: Option<Task<()>>,
    /// The macros were read, in this mode of the app.
    mode: Option<UiMode>,
    ask: Option<Ask>,
    device: device::Device,
    games: games::Games,
    picker: picker::Picker,
    ports: ports::Ports,
    lights: lights::Lights,
    magnetic: magnetic::Magnetic,
}

impl InputState {
    /// Closes the question; false when it wasn't open.
    pub fn close_dialog(&mut self) -> bool {
        self.ask.take().is_some() || self.letters.close() || self.picker.close()
    }

    /// Another page opens: nothing is heard any more.
    pub fn leave(&mut self) {
        self.hush();
        self.watching = None;
        self.lost = false;
        self.letters.close();
        self.picker.close();
        // Read again the next time: the mouse has its own buttons for it.
        self.device.asked = false;
        self.ports.asked = false;
        self.lights.asked = false;
        self.magnetic.asked = false;
    }

    fn hush(&mut self) {
        if self.hearing.take().is_some() {
            input::hush();
        }
        self.keys.held.clear();
        self.mouse.held = Default::default();
    }

    /// The shortcuts follow the list, the switch and the mode of the app.
    fn play(&mut self) {
        // The old ones first: two players can't have the same shortcuts.
        self.player = None;
        self.doing.clear();
        if self.mode == Some(UiMode::Pro) && self.macros.on && !self.macros.list.is_empty() {
            self.player = Player::start(self.macros.list.clone());
        }
    }
}

/// Reads the macros when the app opens, and rests them in Base.
pub fn follow(app: &mut AflaApp, mode: UiMode) {
    let state = &mut app.input;
    if state.mode != Some(mode) {
        if state.mode.is_none() {
            state.macros = settings_store::macros();
        }
        state.mode = Some(mode);
        state.play();
    }
}

/// Reads settings and devices again, off the window's thread.
fn open(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.asked = true;
    let task = cx.background_executor().spawn(async {
        let now = Setting::ALL.map(|setting| (setting, input::read(setting)));
        let changed = settings_store::originals().under(PREFIX).next().is_some();
        let mut makers: Vec<Maker> = input::vendors()
            .into_iter()
            .filter_map(Maker::from_vendor)
            .collect();
        makers.sort_unstable();
        let makers: Vec<_> = makers
            .into_iter()
            .map(|maker| (maker, maker_apps::find_input(maker)))
            .collect();
        (now, changed, makers, afla_system::hid::names())
    });
    cx.spawn(async move |this, cx| {
        let (now, changed, makers, names) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.input.windows = (now.into_iter())
                .filter_map(|(setting, now)| Some((setting, now.ok()?)))
                .collect();
            reel::settled(cx);
            this.input.changed = changed;
            this.input.makers = makers;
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
    let target = reel::Target::Windows(setting);
    reel::remember(name, Some(target), reel::Back::Windows(setting, before), cx);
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

/// Puts back one value the page changed, by its key in the originals.
pub fn undo(key: &str) -> Result<(), String> {
    let setting = Setting::ALL
        .into_iter()
        .find(|setting| setting.key() == key)
        .ok_or("unknown setting")?;
    let originals = settings_store::originals();
    let Some(Some(Original::Number(value))) = originals.get(key) else {
        return Err("no original".into());
    };
    input::write(setting, *value)?;
    settings_store::edit_originals(|all| all.forget(key))
}

/// What a changed value is called, from its key without `PREFIX`.
pub fn change_title(rest: &str, at: usize) -> String {
    Setting::ALL
        .into_iter()
        .find(|setting| setting.key().strip_prefix(PREFIX) == Some(rest))
        .map_or(rest, |setting| text::setting(setting)[at])
        .to_string()
}

fn restore(cx: &mut Context<AflaApp>) {
    let done = text::RESTORED[crate::i18n::at(cx)].to_string();
    let job = || {
        let originals = settings_store::originals();
        let mut result = Ok(());
        for (rest, _) in originals.under(PREFIX) {
            result = result.and(undo(&format!("{PREFIX}{rest}")));
        }
        result
    };
    in_background(job, Some(done.clone()), done, open, cx);
}

/// Starts to listen, until the user stops or another window comes in front.
fn start(app: &mut AflaApp, hearing: Hearing, window: &Window, cx: &mut Context<AflaApp>) {
    let Some(handle) = crate::tray_menu::hwnd(window) else {
        return;
    };
    app.input.hush();
    let to = match hearing {
        Hearing::Mouse => Listen::Mouse,
        Hearing::Keys | Hearing::Macro | Hearing::Trigger | Hearing::Step => Listen::Keyboard,
    };
    if let Err(error) = input::listen(handle, to) {
        settings_store::set_failure_in(cx, LogTag::App, error);
        return;
    }
    let state = &mut app.input;
    state.hearing = Some(hearing);
    state.lost = false;
    state.keys.new_clock();
    state.mouse.new_clock();
    state.turn += 1;
    let turn = state.turn;
    if !matches!(hearing, Hearing::Keys | Hearing::Mouse) {
        state.recorded.clear();
        state.keys = KeyTest::default();
    }
    cx.notify();
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            let goes_on = this.update(cx, |this, cx| {
                this.input.turn == turn && this.input.hearing.is_some() && follow_test(this, cx)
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
    let Some((events, now)) = input::heard() else {
        return false;
    };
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
                if let Some(hearing @ (Hearing::Trigger | Hearing::Step)) = state.hearing {
                    // Esc leaves without choosing.
                    let held = state.keys.held.clone();
                    done |= key == afla_core::input::ESC
                        || !done && macros::hear(app, hearing, key, &held, cx);
                }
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
    let state = &mut app.input;
    if !matches!(state.hearing, Some(Hearing::Keys | Hearing::Mouse)) {
        // What was typed stays only in the macro to confirm.
        let made = strokes(&std::mem::take(&mut state.recorded));
        state.keys = KeyTest::default();
        state.last_key = None;
        if state.hearing == Some(Hearing::Macro) {
            if made.is_empty() {
                let text = text::NO_KEYS[crate::i18n::at(cx)];
                settings_store::show_notice(cx, text.into(), false);
            } else {
                macros::recorded(app, made, cx);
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
    let state = &mut app.input;
    let mut at = Duration::ZERO;
    state.names = Names {
        keyboards: vec!["Keychron K8 Pro".into()],
        mice: vec!["R5 Ultra Mouse 2.4G".into()],
    };
    let mut press = |key, down, after: u64| {
        at += Duration::from_millis(after);
        let what = What::Key { key, down };
        Event { at, what }
    };
    match what {
        "keys" => {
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
        "device" => device::made_up(state, false, false),
        "lights" => lights::made_up(state),
        "switches" => magnetic::made_up(state),
        "ports" => ports::made_up(state),
        "pick" => picker::toggle(app, picker::For::Profile, window, cx),
        "asleep" => device::made_up(state, true, false),
        "locked" => device::made_up(state, false, true),
        "games" => {
            device::made_up(state, false, false);
            games::made_up(state);
        }
        "mouse" => {
            device::made_up(state, false, false);
            state.hearing = Some(Hearing::Mouse);
            let mut hear = |ms, what| {
                let at = Duration::from_millis(ms);
                state.mouse.hear(Event { at, what });
            };
            for ms in 0..1200 {
                hear(ms, What::Move(1));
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
                draft.chosen = Some(2);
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
                draft.chosen = Some(1);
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
    let info = Page::Input.info(s.language, s.mode);
    if !app.input.asked {
        open(app, cx);
        if let Some(what) = dev_env("AFLA_DEV_INPUT") {
            made_up(app, &what, window, cx);
        }
    }
    app.input.letters.follow(s.board);
    let pro = s.mode == UiMode::Pro;
    let tab = match s.input_tab {
        InputTab::Macros if !pro => InputTab::Keyboard,
        tab => tab,
    };
    let mut tabs = vec![
        InputTab::Keyboard,
        InputTab::Mouse,
        InputTab::Games,
        InputTab::Ports,
        InputTab::Adjust,
    ];
    if pro {
        tabs.push(InputTab::Macros);
    }
    let tabs = tabs
        .into_iter()
        .map(|tab| {
            let icon = match tab {
                InputTab::Keyboard => IconName::Keyboard,
                InputTab::Mouse => IconName::Mouse,
                InputTab::Games => IconName::Gamepad2,
                InputTab::Ports => IconName::Usb,
                InputTab::Adjust => IconName::SlidersHorizontal,
                InputTab::Macros => IconName::Repeat,
            };
            (tab, text::TABS[tab as usize][at].into(), icon)
        })
        .collect();
    let this = cx.entity();
    let tabs = segmented_with_icons("input-tabs", tabs, tab, ui, cx, move |tab, cx| {
        this.update(cx, |this, _| this.input.leave());
        reel::forget(cx);
        settings_store::save_view(cx, |s| s.input_tab = tab);
    });
    let mut blocks = vec![
        page_header(info.title, s.explain.pick(text::SUBTITLE)[at], &p).into_any_element(),
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .justify_between()
            .child(tabs)
            .children(reel::back_button(ui, at, cx))
            .into_any_element(),
    ];
    match tab {
        InputTab::Keyboard => {
            blocks.push(keyboard(&app.input, s.board, ui, at, window, cx));
            let switches = magnetic::render(app, ui, at, window, cx);
            blocks.extend(switches.map(IntoElement::into_any_element));
            blocks.push(lights::render(app, ui, at, window, cx).into_any_element());
        }
        InputTab::Mouse => {
            let names = &app.input.names.mice;
            let names = connected(IconName::Mouse, text::DEVICE_MOUSE, names, at, &p);
            blocks.extend(names.map(IntoElement::into_any_element));
            blocks.push(device::render(app, s.battery_days, ui, at, window, cx));
            blocks.push(mouse(&app.input, ui, at, cx));
        }
        InputTab::Games => blocks.push(games::render(app, ui, at, window, cx)),
        InputTab::Ports => blocks.push(ports::render(app, ui, at, cx)),
        InputTab::Adjust => {
            blocks.push(adjust(app, ui, at, window, cx));
            blocks.push(makers(&app.input, ui, at, cx));
        }
        InputTab::Macros => blocks.push(macros::render(app, ui, at, window, cx)),
    }
    page("input", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// The top of a card: what it is about, whole at any text size.
fn headline(
    icon: IconName,
    title: impl Into<SharedString>,
    words: impl Into<SharedString>,
    p: &Palette,
) -> Div {
    h_flex()
        .gap_4()
        .items_center()
        .child(icon_badge(icon, p.accent, 40., p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(section_title(title))
                .child(body_text(words, p)),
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
    v_flex().gap_2().child(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(Icon::new(icon).size(size_px(20.)).text_color(p.accent))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(220.))
                    .gap_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                    .when(!words.is_empty(), |text| text.child(body_text(words, p))),
            )
            .child(side),
    )
}

/// Whether a setting is as the app suggests, or the button to make it so.
fn advice(
    id: &str,
    done: bool,
    best: String,
    apply: impl Fn(&mut AflaApp, &mut Context<AflaApp>) + 'static,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let label = text::ADVISED[at].replace("{value}", &best);
    h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        // Under the name, past the icon.
        .pl(size_px(36.))
        .child(badge(
            label,
            if done { Tone::Success } else { Tone::Accent },
            &ui.p,
        ))
        .children((!done).then(|| {
            small_button(
                format!("advice-{id}"),
                text::ADVISED_USE[at],
                Some(IconName::Check),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| apply(this, cx)),
                ui,
                cx,
            )
        }))
}

/// The names of the connected devices, as they give them.
fn connected(icon: IconName, title: Both, names: &[String], at: usize, p: &Palette) -> Option<Div> {
    (!names.is_empty()).then(|| {
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(Icon::new(icon).size(size_px(18.)).text_color(p.accent))
            .child(div().text_sm().text_color(p.muted).child(title[at]))
            .children((names.iter()).map(|name| badge(name.clone(), Tone::Neutral, p)))
    })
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

fn stop_button(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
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

fn keyboard(
    state: &InputState,
    chosen: Board,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let test = &state.keys;
    let on = state.hearing == Some(Hearing::Keys);
    let words = if on { text::KEYS_ON } else { text::KEYS_TEXT };
    let rows = state.letters.rows(chosen);
    let board = board::draw(&state.letters, &rows, window, board::tried(test, p));
    let others: Vec<Div> = test
        .keys
        .keys()
        .filter(|key| !afla_core::board::has(&rows, **key))
        .map(|key| badge(state.letters.name(*key, at), Tone::Neutral, &p))
        .collect();
    let bounced: Vec<String> = test
        .bounces()
        .map(|(key, times)| {
            let name = state.letters.name(key, at);
            format!("{name} × {times}")
        })
        .collect();
    let last = state
        .last_key
        .map_or("–".to_string(), |key| state.letters.name(key, at));
    let bad = !bounced.is_empty();
    let grid = fitting_grid("input-keys", 3, 220., cx)
        .gap_4()
        .child(tile(
            text::LAST_KEY[at],
            last,
            Some(format!("{}: {}", text::TRIED[at], test.keys.len()).into()),
            false,
            &p,
        ))
        .child(tile(
            text::TOGETHER_MOST[at],
            test.together.to_string(),
            Some(
                format!(
                    "{}: {}. {}",
                    text::TOGETHER_NOW[at],
                    test.held.len(),
                    text::TOGETHER_TEXT[at]
                )
                .into(),
            ),
            false,
            &p,
        ))
        .child(tile(
            text::BOUNCES[at],
            if bad {
                bounced.join(", ")
            } else {
                text::BOUNCES_NONE[at].to_string()
            },
            Some(text::BOUNCES_TEXT[at].into()),
            bad,
            &p,
        ));
    let used = !test.keys.is_empty();
    v_flex()
        .gap_4()
        .children(connected(
            IconName::Keyboard,
            text::DEVICE_KEYBOARD,
            &state.names.keyboards,
            at,
            &p,
        ))
        .child(board::choices(&state.letters, chosen, ui, at, window, cx))
        .child(
            card(&p)
                .child(test_head(state, Hearing::Keys, words[at], used, ui, at, cx))
                .child(board)
                .when(!others.is_empty(), |card| {
                    card.child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .items_center()
                            .child(body_text(text::OTHER_KEYS[at], &p))
                            .children(others),
                    )
                }),
        )
        .child(grid)
        .into_any_element()
}

fn mouse(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let test = &state.mouse;
    let mut grid = fitting_grid("input-mouse", 3, 220., cx).gap_4();
    for (which, (name, switch)) in text::BUTTONS.iter().zip(test.buttons).enumerate() {
        let bad = switch.bounces > 0;
        let note = (switch.presses > 0)
            .then(|| text::DOUBLE[at].replace("{n}", &switch.bounces.to_string()));
        let tile = tile(
            name[at],
            switch.presses.to_string(),
            note.map(Into::into),
            bad,
            &p,
        );
        grid = grid.child(tile.when(test.held[which], |tile| tile.border_color(p.accent)));
    }
    let turned = test.up + test.down > 0;
    grid = grid.child(tile(
        text::WHEEL[at],
        format!("↑ {}   ↓ {}", test.up, test.down),
        turned.then(|| {
            text::WHEEL_SKIPS[at]
                .replace("{n}", &test.skips.to_string())
                .into()
        }),
        test.skips > 0,
        &p,
    ));
    let used = *test != MouseTest::default();
    v_flex()
        .gap_4()
        .child(
            card(&p).child(
                h_flex()
                    .flex_wrap()
                    .gap_6()
                    .items_center()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(size_px(260.))
                            .gap_4()
                            .child(test_head(
                                state,
                                Hearing::Mouse,
                                text::MOUSE_TEXT[at],
                                used,
                                ui,
                                at,
                                cx,
                            ))
                            .child(body_text(text::DOUBLE_TEXT[at], &p)),
                    )
                    .child(mouse_drawn(test, &p)),
            ),
        )
        .child(pace(state, ui, at, cx))
        .child(grid)
        .into_any_element()
}

/// The mouse seen from above: each button lights up as the test hears it.
fn mouse_drawn(test: &MouseTest, p: &Palette) -> Div {
    let part = |which: usize| {
        let (back, edge, _) = board::marks(test.held[which], Some(&test.buttons[which]), p);
        div().absolute().bg(back).border_1().border_color(edge)
    };
    let (half, tall) = (size_px(50.), size_px(64.));
    let side = |which: usize, top: f32| {
        part(which)
            .left(size_px(0.))
            .top(size_px(top))
            .w(size_px(10.))
            .h(size_px(24.))
            .rounded(px(4.))
    };
    div()
        .relative()
        .flex_shrink_0()
        .w(size_px(112.))
        .h(size_px(164.))
        .child(
            div()
                .absolute()
                .left(size_px(6.))
                .top_0()
                .w(size_px(100.))
                .h_full()
                .rounded(size_px(48.))
                .bg(p.background)
                .border_1()
                .border_color(p.border_strong),
        )
        .child(
            part(0)
                .left(size_px(6.))
                .top_0()
                .w(half)
                .h(tall)
                .rounded_tl(size_px(48.))
                .rounded_br(px(4.)),
        )
        .child(
            part(1)
                .left(size_px(56.))
                .top_0()
                .w(half)
                .h(tall)
                .rounded_tr(size_px(48.))
                .rounded_bl(px(4.)),
        )
        .child(
            part(2)
                .left(size_px(49.))
                .top(size_px(18.))
                .w(size_px(14.))
                .h(size_px(32.))
                .rounded_full(),
        )
        .child(side(4, 72.))
        .child(side(3, 100.))
}

/// How often the mouse really speaks, how even it is and the wait it adds.
fn pace(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let rate = &state.mouse.rate;
    let pace = rate.pace();
    let number = |value: f32, digits: usize| {
        let number = format!("{value:.digits$}");
        if at == 0 {
            number.replace('.', ",")
        } else {
            number
        }
    };
    let none = || "–".to_string();
    // What the mouse is set to, when the app can read it.
    let set = (state.device.heard.as_ref())
        .and_then(|heard| heard.as_ref().ok())
        .and_then(|heard| heard.dials.get(&afla_core::mouse::Dial::Rate).copied());
    let best = rate.best.map(|best| {
        let best = text::RATE_BEST[at].replace("{n}", &number(best, 0));
        match set {
            Some(set) => format!(
                "{best}. {}",
                text::RATE_SET[at].replace("{n}", &set.to_string())
            ),
            None => best,
        }
    });
    let tiles = fitting_grid("input-pace", 4, 200., cx)
        .gap_4()
        .child(tile(
            text::RATE[at],
            rate.now
                .map_or_else(none, |now| format!("{} Hz", number(now, 0))),
            best.map(Into::into),
            false,
            &p,
        ))
        .child(tile(
            text::PACE_USUAL[at],
            pace.map_or_else(none, |pace| format!("{} ms", number(pace.usual, 2))),
            pace.map(|pace| {
                text::PACE_WORST[at]
                    .replace("{n}", &number(pace.worst, 1))
                    .into()
            }),
            false,
            &p,
        ))
        .child(tile(
            text::PACE_MISSING[at],
            pace.map_or_else(none, |pace| format!("{}%", number(pace.missing, 1))),
            Some(text::PACE_MISSING_TEXT[at].into()),
            pace.is_some_and(|pace| pace.missing >= 5.),
            &p,
        ))
        .child(tile(
            text::DELAY[at],
            // A movement waits on average half of the time between two signals.
            pace.map_or_else(none, |pace| format!("{} ms", number(pace.usual / 2., 2))),
            Some(text::DELAY_TEXT[at].into()),
            false,
            &p,
        ));
    let history = rate.history();
    let top = history.iter().copied().fold(125., f32::max);
    let bars = h_flex()
        .w_full()
        .h(size_px(80.))
        .items_end()
        .gap(px(2.))
        .border_b_1()
        .border_color(p.border)
        .children(history.map(|value| {
            div()
                .flex_1()
                .min_w_0()
                .h(relative(value / top))
                .rounded_t(px(2.))
                .bg(p.accent.opacity(0.75))
        }));
    v_flex()
        .gap_4()
        .child(
            card(&p)
                .child(headline(
                    IconName::Gauge,
                    text::PACE[at],
                    text::RATE_TEXT[at],
                    &p,
                ))
                .child(bars)
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(text::PACE_CHART[at].replace("{n}", &number(top, 0))),
                )
                .child(body_text(text::DELAY_WHOLE[at], &p)),
        )
        .child(tiles)
}

/// What a value means; about, for the keyboard: Windows gives only the ends.
fn value(setting: Setting, now: u32, at: usize) -> String {
    match setting {
        Setting::PointerSpeed => format!("{now} / 20"),
        Setting::RepeatDelay => format!("{} ms", (now + 1) * 250),
        Setting::RepeatSpeed => {
            let times = 2.5 + now as f32 * 27.5 / 31.;
            text::A_SECOND[at].replace("{n}", &format!("{times:.0}"))
        }
    }
}

fn adjust(
    app: &AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let bars: Vec<Div> = (app.input.windows.iter())
        .map(|(setting, now)| {
            let (setting, now) = (*setting, *now);
            let name = text::setting(setting)[at];
            let (icon, best) = match setting {
                // Every step of the mouse is one of the pointer.
                Setting::PointerSpeed => (IconName::MousePointer2, Some(10)),
                Setting::RepeatDelay => (IconName::Timer, None),
                Setting::RepeatSpeed => (IconName::Repeat, None),
            };
            let best = best.map(|best| {
                advice(
                    setting.key(),
                    now == best,
                    best.to_string(),
                    move |this, cx| {
                        set(this, setting, best, cx);
                    },
                    ui,
                    at,
                    cx,
                )
            });
            let (least, most) = setting.range();
            let look = reel::Look {
                name,
                values: (least..=most).collect(),
                now,
                exact: false,
                show: &|now| value(setting, now, at),
            };
            let turned = reel::render(reel::Target::Windows(setting), look, ui, at, window, cx);
            let words = text::setting_text(setting)[at];
            setting_row(icon, name, words, turned.into_any_element(), &p).children(best)
        })
        .collect();
    // The optimization turns the acceleration off.
    let steady = (app.tweaks.iter())
        .find(|(id, _)| *id == TweakId::PointerPrecision)
        .and_then(|(_, state)| state.clone().ok());
    let acceleration = steady.map(|steady| {
        let turn = |this: &mut AflaApp, steady: bool, cx: &mut Context<AflaApp>| {
            let id = TweakId::PointerPrecision;
            settings_store::remember_hand_switch(cx, id, steady);
            settings_store::set_tweak(cx, id, steady);
            this.refresh_tweaks();
            cx.notify();
        };
        let toggle = switch(
            "input-acceleration",
            !steady,
            move |this, _, cx| turn(this, !steady, cx),
            ui,
            cx,
        );
        let best = advice(
            "acceleration",
            steady,
            text::OFF[at].into(),
            move |this, cx| turn(this, true, cx),
            ui,
            at,
            cx,
        );
        setting_row(
            IconName::Activity,
            text::ACCELERATION[at],
            text::ACCELERATION_TEXT[at],
            toggle,
            &p,
        )
        .child(best)
    });
    let back = app.input.changed.then(|| {
        small_button(
            "input-restore",
            text::BACK[at],
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(|_, _: &ClickEvent, _, cx| restore(cx)),
            ui,
            cx,
        )
    });
    card(&p)
        .gap_5()
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(
                    headline(
                        IconName::SlidersHorizontal,
                        text::POINTER[at],
                        text::POINTER_TEXT[at],
                        &p,
                    )
                    .flex_1()
                    .min_w(size_px(240.)),
                )
                .children(back),
        )
        .children(bars)
        .children(acceleration)
        .into_any_element()
}

fn makers(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let rows: Vec<Div> = state
        .makers
        .iter()
        .map(|(maker, opens)| {
            let maker = *maker;
            let action = if let Some(opens) = opens.clone() {
                small_button(
                    format!("input-open-{}", maker.name()),
                    text::MAKER_OPEN[at],
                    Some(IconName::ExternalLink),
                    ButtonKind::Secondary,
                    cx.listener(move |_, _: &ClickEvent, _, cx| {
                        let opens = opens.clone();
                        let job = move || maker_apps::open(&opens);
                        in_background(job, None, maker.program().into(), |_, _| {}, cx);
                    }),
                    ui,
                    cx,
                )
            } else {
                small_button(
                    format!("input-search-{}", maker.name()),
                    text::MAKER_SEARCH[at],
                    Some(IconName::Search),
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        settings_store::save_view(cx, |s| {
                            s.programs.startup_view = false;
                            s.programs.installed_view = false;
                        });
                        this.navigate(Page::Programs, cx);
                        this.program_query.update(cx, |query, cx| {
                            query.set_value(maker.program(), window, cx);
                        });
                        crate::programs_page::search(this, maker.program().into(), true, cx);
                    }),
                    ui,
                    cx,
                )
            };
            h_flex()
                .gap_4()
                .items_center()
                .child(row_text(
                    maker.program(),
                    text::MAKER_FOUND[at].replace("{maker}", maker.name()),
                    &p,
                ))
                .child(action)
        })
        .collect();
    card(&p)
        .child(headline(
            IconName::Package,
            text::MAKERS[at],
            text::MAKERS_TEXT[at],
            &p,
        ))
        .children(rows)
        .child(body_text(text::MAKER_UNKNOWN[at], &p))
        .into_any_element()
}
