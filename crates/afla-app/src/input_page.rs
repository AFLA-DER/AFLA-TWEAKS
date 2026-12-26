//! Keyboard and mouse: tests of the keys and of the mouse, a few settings of
//! Windows and, in Pro, simple macros. Keys are heard only during a test or a
//! recording, and only while the window is in front.

use std::time::Duration;

use afla_core::input::{
    BOARD, BOARD_WIDTH, Event, InputTab, Key, KeyTest, Macro, Macros, Maker, MouseTest, Setting,
    Stroke, What, on_board, strokes, without_way_out,
};
use afla_core::log::LogTag;
use afla_core::originals::Original;
use afla_core::settings::{Settings, UiMode};
use afla_core::tweaks::TweakId;
use afla_system::input::{self, Listen, Player};
use afla_system::maker_apps::{self, Opens};
use gpui_kit::assets::IconName;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, Question, dev_env};
use crate::i18n::{Tr, input as text};
use crate::pages::Page;
use crate::power_page::in_background;
use crate::settings_store::{self, change_with_original};
use crate::switch::switch;
use crate::theme::Palette;
use crate::widgets::*;

/// The page's values among the originals.
pub const PREFIX: &str = "input/";
/// How often the page follows a test.
const TICK: Duration = Duration::from_millis(50);
/// A recording ends by itself after this long.
const LONGEST: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hearing {
    Keys,
    Mouse,
    Macro,
}

enum Ask {
    MacrosOn,
    Delete(u8),
}

struct Bar {
    setting: Setting,
    /// What Windows says.
    now: u32,
    slider: Entity<SliderState>,
    _moved: Subscription,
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
    keys: KeyTest,
    last_key: Option<Key>,
    mouse: MouseTest,
    recorded: Vec<Event>,
    draft: Option<Vec<Stroke>>,
    bars: Vec<Bar>,
    changed: bool,
    makers: Vec<(Maker, Option<Opens>)>,
    macros: Macros,
    player: Option<Player>,
    /// The macros were read, in this mode of the app.
    mode: Option<UiMode>,
    ask: Option<Ask>,
}

impl InputState {
    /// Closes the question; false when it wasn't open.
    pub fn close_dialog(&mut self) -> bool {
        self.ask.take().is_some()
    }

    /// Another page opens: nothing is heard any more.
    pub fn leave(&mut self) {
        self.hush();
        self.lost = false;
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
        (now, changed, makers)
    });
    cx.spawn(async move |this, cx| {
        let (now, changed, makers) = task.await;
        let _ = this.update(cx, |this, cx| {
            let bars = now.into_iter().filter_map(|(setting, now)| {
                let now = now.ok()?;
                let (least, most) = setting.range();
                let slider = cx.new(|_| {
                    SliderState::new()
                        .min(least as f32)
                        .max(most as f32)
                        .step(1.)
                        .default_value(now as f32)
                });
                // Windows is told once, when the bar is let go.
                let moved = cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
                    if let SliderEvent::Release(value) = event {
                        set(this, setting, value.end().round() as u32, cx);
                    }
                    cx.notify();
                });
                Some(Bar {
                    setting,
                    now,
                    slider,
                    _moved: moved,
                })
            });
            this.input.bars = bars.collect();
            this.input.changed = changed;
            this.input.makers = makers;
            cx.notify();
        });
    })
    .detach();
}

fn set(app: &mut AflaApp, setting: Setting, value: u32, cx: &mut Context<AflaApp>) {
    let Some(bar) = app.input.bars.iter().find(|bar| bar.setting == setting) else {
        return;
    };
    let before = bar.now;
    if before == value {
        return;
    }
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
        Hearing::Keys | Hearing::Macro => Listen::Keyboard,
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
    if hearing == Hearing::Macro {
        state.recorded.clear();
        state.draft = None;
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
    let state = &mut app.input;
    let Some((events, now)) = input::heard() else {
        return false;
    };
    if !events.is_empty() {
        cx.notify();
    }
    for event in &events {
        state.lost |= event.what == What::Lost;
        if state.hearing == Some(Hearing::Mouse) {
            state.mouse.hear(*event);
        } else {
            if let What::Key { key, down: true } = event.what {
                state.last_key = Some(key);
            }
            state.keys.hear(*event);
        }
    }
    let recording = state.hearing == Some(Hearing::Macro);
    if recording {
        state.recorded.extend(events);
    }
    let out = state.keys.wants_out(now);
    if out && recording {
        without_way_out(&mut state.recorded);
    }
    let ends = state.lost || out || recording && now > LONGEST;
    if ends {
        stop(app, cx);
    }
    !ends
}

fn stop(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let state = &mut app.input;
    if state.hearing == Some(Hearing::Macro) {
        // What was typed is kept only as the macro to confirm.
        let made = strokes(&std::mem::take(&mut state.recorded));
        state.keys = KeyTest::default();
        state.last_key = None;
        if made.is_empty() {
            let text = text::NO_KEYS[crate::i18n::at(cx)];
            settings_store::show_notice(cx, text.into(), false);
        } else {
            state.draft = Some(made);
        }
    }
    state.hush();
    cx.notify();
}

/// Changes the macros, saves them and makes their shortcuts ready.
fn edit_macros(
    app: &mut AflaApp,
    log: String,
    edit: impl FnOnce(&mut Macros),
    cx: &mut Context<AflaApp>,
) {
    edit(&mut app.input.macros);
    match settings_store::save_macros(&app.input.macros) {
        // Never the keys: only which macro.
        Ok(()) => crate::logs::info(cx, LogTag::App, log),
        Err(error) => settings_store::set_failure_in(cx, LogTag::App, format!("{log}: {error}")),
    }
    app.input.play();
    cx.notify();
}

fn turn_macros(app: &mut AflaApp, on: bool, cx: &mut Context<AflaApp>) {
    let log = format!(
        "{}: {}",
        text::MACROS_ON[crate::i18n::at(cx)],
        if on { "ON" } else { "OFF" }
    );
    edit_macros(app, log, |all| all.on = on, cx);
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
                turn_macros(this, true, cx);
            },
            ui,
            tr,
            cx,
        ),
        Ask::Delete(slot) => {
            let title = text::DELETE_TITLE[at].replace("{keys}", &Macro::shortcut(slot));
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
                    let log = format!("{}: {}", text::DELETE[at], Macro::shortcut(slot));
                    let edit = |all: &mut Macros| all.list.retain(|one| one.slot != slot);
                    edit_macros(this, log, edit, cx);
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
fn made_up(app: &mut AflaApp, what: &str) {
    let state = &mut app.input;
    let mut at = Duration::ZERO;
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
        "mouse" => {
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
        "recording" => {
            state.hearing = Some(Hearing::Macro);
            state.last_key = Some(0x1e);
        }
        "macros" | "delete" | "macro-on" | "draft" => {
            let one = |slot, pairs: usize| Macro {
                slot,
                strokes: [true, false]
                    .repeat(pairs)
                    .into_iter()
                    .map(|down| Stroke {
                        key: 0x1e,
                        down,
                        wait_ms: 140,
                    })
                    .collect(),
            };
            state.macros = Macros {
                on: what != "macro-on",
                list: vec![one(1, 12), one(2, 5)],
            };
            state.draft = (what == "draft").then(|| one(3, 8).strokes);
            state.ask = match what {
                "delete" => Some(Ask::Delete(2)),
                "macro-on" => Some(Ask::MacrosOn),
                _ => None,
            };
        }
        _ => {}
    }
}

pub fn render(
    app: &mut AflaApp,
    window: &Window,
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
            made_up(app, &what);
        }
    }
    let pro = s.mode == UiMode::Pro;
    let tab = match s.input_tab {
        InputTab::Macros if !pro => InputTab::Keyboard,
        tab => tab,
    };
    let mut tabs = vec![InputTab::Keyboard, InputTab::Mouse, InputTab::Adjust];
    if pro {
        tabs.push(InputTab::Macros);
    }
    let tabs = tabs
        .into_iter()
        .map(|tab| (tab, text::TABS[tab as usize][at].into()))
        .collect();
    let this = cx.entity();
    let tabs = segmented("input-tabs", tabs, tab, ui, cx, move |tab, cx| {
        this.update(cx, |this, _| this.input.leave());
        settings_store::save_view(cx, |s| s.input_tab = tab);
    });
    let mut blocks = vec![
        page_header(info.title, s.explain.pick(text::SUBTITLE)[at], &p).into_any_element(),
        h_flex().child(tabs).into_any_element(),
    ];
    match tab {
        InputTab::Keyboard => blocks.push(keyboard(&app.input, ui, at, window, cx)),
        InputTab::Mouse => blocks.push(mouse(&app.input, ui, at, cx)),
        InputTab::Adjust => {
            blocks.push(adjust(app, ui, at, cx));
            blocks.push(makers(&app.input, ui, at, cx));
        }
        InputTab::Macros => blocks.push(macros(&app.input, ui, at, cx)),
    }
    page("input", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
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
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let test = &state.keys;
    let on = state.hearing == Some(Hearing::Keys);
    let words = if on { text::KEYS_ON } else { text::KEYS_TEXT };
    // The drawing keeps its proportions: its signs follow the window and not
    // the text size, or they would not fit. The last key is written big below.
    let sign = (f32::from(window.viewport_size().width) / 110.).clamp(8., 12.);
    let rows = BOARD.iter().map(|row| {
        h_flex().w_full().children(row.iter().map(|(key, width)| {
            let cell = div()
                .w(relative(width / BOARD_WIDTH))
                .h(px(sign * 3.2))
                .p(px(1.5));
            if *key == 0 {
                return cell;
            }
            let switch = test.keys.get(key);
            let (back, edge, front) = if test.held.contains(key) {
                (p.accent_fill, p.accent, p.on_accent)
            } else if switch.is_some_and(|switch| switch.bounces > 0) {
                (p.danger.opacity(0.18), p.danger, p.danger_text)
            } else if switch.is_some() {
                (p.green.opacity(0.18), p.green.opacity(0.6), p.green_text)
            } else {
                (p.track, p.border, p.muted)
            };
            cell.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .rounded(px(5.))
                    .bg(back)
                    .border_1()
                    .border_color(edge)
                    .text_color(front)
                    .text_size(px(sign))
                    .child(input::label(*key)),
            )
        }))
    });
    let board = v_flex().w_full().children(rows);
    let others: Vec<Div> = test
        .keys
        .keys()
        .filter(|key| !on_board(**key))
        .map(|key| badge(input::label(*key), Tone::Neutral, &p))
        .collect();
    let bounced: Vec<String> = test
        .bounces()
        .map(|(key, times)| {
            let name = match input::label(key) {
                name if name.is_empty() => format!("{key:X}"),
                name => name,
            };
            format!("{name} × {times}")
        })
        .collect();
    let last = state.last_key.map_or("–".to_string(), |key| {
        let label = input::label(key);
        // The space bar has no sign.
        if label.is_empty() {
            "␣".into()
        } else {
            label
        }
    });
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
    let hertz = |value: f32| format!("{value:.0}");
    let rate = &test.rate;
    grid = grid.child(tile(
        text::RATE[at],
        rate.now
            .map_or("–".to_string(), |now| format!("{} Hz", hertz(now))),
        Some(match rate.best {
            Some(best) => {
                let best = text::RATE_BEST[at].replace("{n}", &hertz(best));
                format!("{best}. {}", text::RATE_TEXT[at]).into()
            }
            None => text::RATE_TEXT[at].into(),
        }),
        false,
        &p,
    ));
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
            card(&p)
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
        .child(grid)
        .into_any_element()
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

fn adjust(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let line = |name: &'static str, words: &'static str, side: AnyElement| {
        h_flex()
            .gap_4()
            .items_center()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(body_text(words, &p)),
            )
            .child(side)
    };
    let bars: Vec<Div> = app
        .input
        .bars
        .iter()
        .map(|bar| {
            let shown = bar.slider.read(cx).value().end().round() as u32;
            let name = text::setting(bar.setting)[at];
            let shown = div()
                .flex_shrink_0()
                .font_family(MONO)
                .text_sm()
                .child(value(bar.setting, shown, at))
                .into_any_element();
            v_flex()
                .gap_3()
                .child(line(name, text::setting_text(bar.setting)[at], shown))
                .child(at_base_size(
                    Slider::new(&bar.slider).accessibility_label(name),
                ))
        })
        .collect();
    // The optimization turns the acceleration off.
    let steady = (app.tweaks.iter())
        .find(|(id, _)| *id == TweakId::PointerPrecision)
        .and_then(|(_, state)| state.clone().ok());
    let acceleration = steady.map(|steady| {
        let toggle = switch(
            "input-acceleration",
            !steady,
            move |this, _, cx| {
                let id = TweakId::PointerPrecision;
                settings_store::remember_hand_switch(cx, id, !steady);
                settings_store::set_tweak(cx, id, !steady);
                this.refresh_tweaks();
                cx.notify();
            },
            ui,
            cx,
        );
        line(text::ACCELERATION[at], text::ACCELERATION_TEXT[at], toggle)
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
                    v_flex()
                        .flex_1()
                        .min_w(size_px(240.))
                        .gap_1()
                        .child(section_title(text::POINTER[at]))
                        .child(body_text(text::POINTER_TEXT[at], &p)),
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
        .child(
            v_flex()
                .gap_1()
                .child(section_title(text::MAKERS[at]))
                .child(body_text(text::MAKERS_TEXT[at], &p)),
        )
        .children(rows)
        .child(body_text(text::MAKER_UNKNOWN[at], &p))
        .into_any_element()
}

fn length(strokes: &[Stroke], at: usize) -> String {
    let one = Macro {
        slot: 1,
        strokes: strokes.to_vec(),
    };
    let mut time = format!("{:.1}", one.lasts().as_secs_f32());
    if at == 0 {
        time = time.replace('.', ",");
    }
    text::LENGTH[at]
        .replace("{n}", &one.presses().to_string())
        .replace("{time}", &time)
}

fn macros(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let on = state.macros.on;
    let toggle = switch(
        "input-macros",
        on,
        move |this, _, cx| {
            if on {
                turn_macros(this, false, cx);
            } else {
                this.input.ask = Some(Ask::MacrosOn);
                cx.notify();
            }
        },
        ui,
        cx,
    );
    let head = card(&p)
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .child(section_title(text::MACROS_ON[at]).flex_1())
                .child(toggle),
        )
        .child(body_text(text::MACROS_TEXT[at], &p))
        .child(attention(text::ANTICHEAT[at], &p));
    v_flex()
        .gap_4()
        .child(head)
        .child(recorder(state, ui, at, cx))
        .child(list(state, ui, at, cx))
        .into_any_element()
}

/// Records a macro, or asks what to do with the one just recorded.
fn recorder(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let free = state.macros.free();
    let row = |title: String, words: String| {
        h_flex().flex_wrap().gap_4().items_center().child(
            v_flex()
                .flex_1()
                .min_w(size_px(260.))
                .gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(body_text(words, &p)),
        )
    };
    let card = card(&p);
    if state.hearing == Some(Hearing::Macro) {
        return card.child(
            row(text::RECORDING[at].into(), text::RECORDING_TEXT[at].into())
                .child(stop_button(ui, at, cx)),
        );
    }
    let Some(slot) = free else {
        return card.child(body_text(text::FULL[at], &p));
    };
    if let Some(draft) = &state.draft {
        let title = text::NEW[at].replace("{keys}", &Macro::shortcut(slot));
        return card.child(
            row(title, length(draft, at)).child(
                h_flex()
                    .gap_3()
                    .child(button(
                        "input-discard",
                        text::DISCARD[at],
                        None,
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.input.draft = None;
                            cx.notify();
                        }),
                        ui,
                        cx,
                    ))
                    .child(button(
                        "input-save",
                        text::SAVE[at],
                        Some(IconName::Check),
                        ButtonKind::Primary,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if let Some(strokes) = this.input.draft.take() {
                                let log = text::NEW[at].replace("{keys}", &Macro::shortcut(slot));
                                edit_macros(this, log, |all| all.add(Macro { slot, strokes }), cx);
                            }
                        }),
                        ui,
                        cx,
                    )),
            ),
        );
    }
    card.child(
        row(text::RECORD[at].into(), text::PASSWORDS[at].into()).child(button(
            "input-record",
            text::RECORD[at],
            Some(IconName::Keyboard),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, window, cx| {
                start(this, Hearing::Macro, window, cx);
            }),
            ui,
            cx,
        )),
    )
}

fn list(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let all = &state.macros.list;
    if all.is_empty() {
        return card(&p).child(body_text(text::NONE[at], &p));
    }
    let taken = state.player.as_ref().map_or(&[][..], |one| &one.taken);
    let rows: Vec<Div> = all
        .iter()
        .map(|one| {
            let slot = one.slot;
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .gap_4()
                        .items_center()
                        .child(row_text(
                            Macro::shortcut(slot),
                            length(&one.strokes, at),
                            &p,
                        ))
                        .child(small_button(
                            format!("input-delete-{slot}"),
                            text::DELETE[at],
                            Some(IconName::Trash),
                            ButtonKind::Ghost,
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.input.ask = Some(Ask::Delete(slot));
                                cx.notify();
                            }),
                            ui,
                            cx,
                        )),
                )
                .when(taken.contains(&slot), |row| {
                    row.child(attention(text::TAKEN[at], &p))
                })
        })
        .collect();
    card(&p)
        .children(rows)
        .child(body_text(text::HOW_TO_STOP[at], &p))
}
