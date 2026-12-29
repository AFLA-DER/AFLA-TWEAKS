//! The color picker, one for the whole app: a small button with the color in
//! use opens a panel over the page, with the table of the colors, a bar for
//! each part, the colors kept and the code. What is chosen is told when the
//! mouse lets go or the typing rests.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use afla_core::hsv::Hsv;
use afla_core::look::{Part, Rgb};
use afla_core::settings::Accent;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Both;
use crate::i18n::color_picker as text;
use crate::input_page::device;
use crate::input_page::reel::{self, Target, Told};
use crate::personalize_page;
use crate::settings_store::{self, settings};
use crate::theme::{GRAPHICS, Palette, from_rgb, ready_accents, to_rgb};
use crate::widgets::*;

/// How long the typing and the arrows rest before the color is told.
const SETTLE: Duration = Duration::from_millis(350);
/// How often one that is busy is tried again.
const AGAIN: Duration = Duration::from_millis(200);
const WIDTH: f32 = 300.;
const TABLE: f32 = 168.;
const KNOB: f32 = 16.;
/// The hue around, from red to red.
const HUES: [u32; 7] = [
    0xFF0000, 0xFFFF00, 0x00FF00, 0x00FFFF, 0x0000FF, 0xFF00FF, 0xFF0000,
];

/// What gets the color.
#[derive(Clone, Debug, PartialEq)]
pub enum For {
    /// The app's own color.
    Accent,
    /// The desktop behind its picture.
    Behind,
    Selection(Part),
    /// Lights with a hue and a saturation: how bright they are is not theirs
    /// to choose.
    Lights(Target),
    /// The light of a DPI step of the mouse.
    Dpi(usize),
}

impl For {
    fn has_value(&self) -> bool {
        !matches!(self, Self::Lights(_))
    }

    fn title(&self) -> Both {
        match self {
            Self::Accent => crate::i18n::settings::ACCENT,
            Self::Behind => crate::i18n::personalize::BEHIND,
            Self::Selection(part) => crate::i18n::personalize::PARTS[*part as usize],
            Self::Lights(_) | Self::Dpi(_) => text::LIGHT,
        }
    }
}

/// The hue and the saturation of a keyboard's lights, 0 to 255 each.
pub fn light(code: u16) -> Rgb {
    let [hue, saturation] = code.to_be_bytes().map(|part| f32::from(part) / 255.);
    let value = 1.;
    Hsv {
        hue,
        saturation,
        value,
    }
    .rgb()
}

/// What can be held with the mouse or moved with the arrows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    Table,
    Hue,
    Saturation,
    Value,
}

impl Piece {
    const BARS: [Self; 3] = [Self::Hue, Self::Saturation, Self::Value];
}

struct Open {
    who: For,
    color: Hsv,
    /// Under this point of the window.
    spot: Point<Pixels>,
    field: Entity<InputState>,
    _typing: Subscription,
    held: Option<Piece>,
    /// Where each piece was drawn, in the order of `Piece`.
    places: [Rc<Cell<Bounds<Pixels>>>; 4],
    focus: [FocusHandle; 4],
}

#[derive(Default)]
struct Picker {
    open: Option<Open>,
    /// Chosen and not told yet.
    waiting: Option<(For, Hsv)>,
    /// Tells a choice from the ones before it.
    turn: u32,
    /// Development builds only: opened by AFLA_DEV_PICKER already.
    shown: bool,
}

impl Global for Picker {}

pub fn is_for(who: &For, cx: &App) -> bool {
    let open = |picker: &Picker| picker.open.as_ref().is_some_and(|open| open.who == *who);
    cx.try_global::<Picker>().is_some_and(open)
}

fn plain(color: Rgb) -> String {
    color.hex().trim_start_matches('#').to_string()
}

pub fn open(
    who: For,
    now: Rgb,
    spot: Point<Pixels>,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) {
    let field = cx.new(|cx| InputState::new(window, cx).default_value(plain(now)));
    let typing = cx.subscribe_in(&field, window, |this, field, event, window, cx| {
        let Some(open) = &mut cx.default_global::<Picker>().open else {
            return;
        };
        let now = open.color.rgb();
        match event {
            InputEvent::Change => {
                let typed = Rgb::from_hex(&field.read(cx).value());
                if let Some(typed) = typed.filter(|typed| *typed != now) {
                    take(this, typed, cx);
                    tell(SETTLE, cx);
                }
            }
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                // What isn't a color goes, and so does a "#".
                write(window, cx);
                if cx.default_global::<Picker>().waiting.is_some() {
                    tell(Duration::ZERO, cx);
                }
            }
            InputEvent::Focus => {}
        }
    });
    let start = Hsv {
        saturation: 1.,
        value: 1.,
        ..Hsv::default()
    };
    let focus = [(); 4].map(|()| cx.focus_handle());
    cx.default_global::<Picker>().open = Some(Open {
        who,
        color: Hsv::of(now, start),
        spot,
        field,
        _typing: typing,
        held: None,
        places: Default::default(),
        focus,
    });
    cx.notify();
}

/// False when it wasn't open.
pub fn close(app: &mut AflaApp, cx: &mut Context<AflaApp>) -> bool {
    let picker = cx.default_global::<Picker>();
    if picker.open.take().is_none() {
        return false;
    }
    if picker.waiting.is_some() {
        tell(Duration::ZERO, cx);
    } else {
        personalize_page::show_color(app, None);
    }
    cx.notify();
    true
}

/// The code of the color in use, in its field.
fn write(window: &mut Window, cx: &mut Context<AflaApp>) {
    let Some(open) = &cx.default_global::<Picker>().open else {
        return;
    };
    let (field, code) = (open.field.clone(), plain(open.color.rgb()));
    if field.read(cx).value() != code {
        field.update(cx, |field, cx| field.set_value(code, window, cx));
    }
}

/// `color` shows in the panel and in the picture of Windows, not told yet.
fn hold(app: &mut AflaApp, color: Hsv, cx: &mut Context<AflaApp>) {
    let picker = cx.default_global::<Picker>();
    let Some(open) = &mut picker.open else {
        return;
    };
    open.color = color;
    let who = open.who.clone();
    picker.waiting = Some((who.clone(), color));
    personalize_page::show_color(app, Some((&who, color.rgb())));
    cx.notify();
}

fn take(app: &mut AflaApp, color: Rgb, cx: &mut Context<AflaApp>) {
    let Some(open) = &cx.default_global::<Picker>().open else {
        return;
    };
    let mut color = Hsv::of(color, open.color);
    if !open.who.has_value() {
        color.value = 1.;
    }
    hold(app, color, cx);
}

/// Tells the color chosen last after `wait`, unless another one comes before.
fn tell(wait: Duration, cx: &mut Context<AflaApp>) {
    let picker = cx.default_global::<Picker>();
    picker.turn += 1;
    let turn = picker.turn;
    cx.spawn(async move |this, cx| {
        if !wait.is_zero() {
            cx.background_executor().timer(wait).await;
        }
        loop {
            let busy = this.update(cx, |this, cx| {
                let picker = cx.default_global::<Picker>();
                if picker.turn != turn {
                    return false;
                }
                let Some((who, color)) = picker.waiting.clone() else {
                    return false;
                };
                if matches!(give(this, &who, color, cx), Told::Busy) {
                    return true;
                }
                cx.default_global::<Picker>().waiting = None;
                cx.notify();
                false
            });
            if !busy.unwrap_or(false) {
                break;
            }
            cx.background_executor().timer(AGAIN).await;
        }
    })
    .detach();
}

fn give(app: &mut AflaApp, who: &For, color: Hsv, cx: &mut Context<AflaApp>) -> Told {
    let rgb = color.rgb();
    match who {
        For::Accent => {
            // One that doesn't show stays in the panel, which says so.
            let theme = settings(cx).theme;
            if Palette::new(theme).accent_contrast(from_rgb(rgb)) >= GRAPHICS {
                let ready = ready_accents(theme)
                    .into_iter()
                    .find(|(_, color)| to_rgb(*color) == rgb);
                let accent = ready.map_or(Accent::Custom(rgb), |(accent, _)| accent);
                settings_store::update(cx, |s| s.accent = accent);
            }
            Told::Done
        }
        For::Behind => personalize_page::set_behind(app, rgb, cx),
        For::Selection(part) => personalize_page::set_part(app, *part, rgb, cx),
        For::Lights(target) => {
            let code = [color.hue, color.saturation].map(|part| (part * 255.).round() as u8);
            let code = u16::from_be_bytes(code);
            let value = match target {
                // It wants red, green and blue.
                Target::Own(_) => afla_core::key_lights::full_rgb(code),
                _ => code.into(),
            };
            reel::tell(app, target, value, cx)
        }
        For::Dpi(step) => device::set_light(app, *step, rgb.0, cx),
    }
}

/// Moves the piece held to the mouse.
fn follow(app: &mut AflaApp, mouse: Point<Pixels>, window: &mut Window, cx: &mut Context<AflaApp>) {
    let Some(open) = &cx.default_global::<Picker>().open else {
        return;
    };
    let Some(piece) = open.held else {
        return;
    };
    let place = open.places[piece as usize].get();
    let part = |at: Pixels, from: Pixels, long: Pixels| {
        (f32::from(at - from) / f32::from(long).max(1.)).clamp(0., 1.)
    };
    let across = part(mouse.x, place.origin.x, place.size.width);
    let up = 1. - part(mouse.y, place.origin.y, place.size.height);
    let mut color = open.color;
    match piece {
        Piece::Table if open.who.has_value() => (color.saturation, color.value) = (across, up),
        Piece::Table => (color.hue, color.saturation) = (across, up),
        Piece::Hue => color.hue = across,
        Piece::Saturation => color.saturation = across,
        Piece::Value => color.value = across,
    }
    if color != open.color {
        hold(app, color, cx);
        write(window, cx);
    }
}

fn let_go(cx: &mut Context<AflaApp>) {
    let picker = cx.default_global::<Picker>();
    let held = picker.open.as_mut().and_then(|open| open.held.take());
    if held.is_some() && picker.waiting.is_some() {
        tell(Duration::ZERO, cx);
    }
    cx.notify();
}

/// The arrows move a piece by a hundredth, with Shift by ten.
fn step(
    app: &mut AflaApp,
    piece: Piece,
    keys: &Keystroke,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> bool {
    let Some(open) = &cx.default_global::<Picker>().open else {
        return false;
    };
    let by = if keys.modifiers.shift { 0.1 } else { 0.01 };
    let (across, up) = match keys.key.as_str() {
        "left" => (-by, 0.),
        "right" => (by, 0.),
        "down" => (0., -by),
        "up" => (0., by),
        _ => return false,
    };
    let mut color = open.color;
    let add = |part: &mut f32, by: f32| *part = (*part + by).clamp(0., 1.);
    match piece {
        Piece::Table if open.who.has_value() => {
            add(&mut color.saturation, across);
            add(&mut color.value, up);
        }
        Piece::Table => {
            add(&mut color.hue, across);
            add(&mut color.saturation, up);
        }
        Piece::Hue => add(&mut color.hue, across + up),
        Piece::Saturation => add(&mut color.saturation, across + up),
        Piece::Value => add(&mut color.value, across + up),
    }
    hold(app, color, cx);
    write(window, cx);
    tell(SETTLE, cx);
    true
}

/// The button with the color in use, which opens the picker below itself.
pub fn chip(
    who: For,
    now: Rgb,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let key = SharedString::from(format!("color-{who:?}"));
    let place = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let under = {
        let place = place.clone();
        move || point(place.get().left(), place.get().bottom() + px(8.))
    };
    // Development builds only: AFLA_DEV_PICKER=<RRGGBB> opens the page's first
    // picker on that color.
    let first = !std::mem::replace(&mut cx.default_global::<Picker>().shown, true);
    if let Some(color) = crate::app::dev_env("AFLA_DEV_PICKER")
        .filter(|_| first)
        .and_then(|hex| Rgb::from_hex(&hex))
    {
        let (who, under) = (who.clone(), under.clone());
        cx.on_next_frame(window, move |_, window, cx| {
            open(who, color, under(), window, cx)
        });
    }
    let shown = is_for(&who, cx);
    let element = h_flex()
        .id(ElementId::Name(key.clone()))
        .role(Role::Button)
        .aria_label(format!("{}: {}", text::OTHER[at], now.hex()))
        .relative()
        .flex_shrink_0()
        .h(size_px(34.))
        .px(size_px(8.))
        .gap(size_px(8.))
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .child(measure(place))
        .child(
            div()
                .size(size_px(18.))
                .rounded(px(5.))
                .border_1()
                .border_color(p.border_strong)
                .bg(from_rgb(now)),
        )
        .child(
            div()
                .font_family(MONO)
                .text_sm()
                .text_color(p.text)
                .child(plain(now)),
        )
        .child(Icon::new(IconName::Pipette).size(size_px(14.)).text_color(
            if shown || ui.hover.is(&key) {
                p.accent
            } else {
                p.muted
            },
        ))
        .on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
            open(who.clone(), now, under(), window, cx)
        }));
    glow(
        element,
        key,
        GlowKind::Control,
        if shown {
            Rest::selected(&p)
        } else {
            Rest::on(p.raised)
        },
        ui,
        cx,
    )
}

/// Notes where its parent is drawn.
fn measure(place: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(move |bounds, _, _| place.set(bounds), |_, _, _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}

fn across(from: Hsla, to: Hsla) -> Background {
    linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.))
}

fn down(from: Hsla, to: Hsla) -> Background {
    linear_gradient(180., linear_color_stop(from, 0.), linear_color_stop(to, 1.))
}

/// Every hue in a row, with round corners of `round`.
fn hues(round: f32) -> Div {
    let last = HUES.len() - 2;
    h_flex()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .children(HUES.windows(2).enumerate().map(|(place, pair)| {
            div()
                .flex_1()
                .h_full()
                .bg(across(rgb(pair[0]).into(), rgb(pair[1]).into()))
                .when(place == 0, |part| part.rounded_l(px(round)))
                .when(place == last, |part| part.rounded_r(px(round)))
        }))
}

/// The round handle, `left` and `top` from 0 to 1 of what it moves on.
fn knob(color: Hsla, left: f32, top: f32, p: &Palette) -> Div {
    div()
        .absolute()
        .left(relative(left))
        .top(relative(top))
        .size_0()
        .child(
            div()
                .absolute()
                .left(size_px(-KNOB / 2.))
                .top(size_px(-KNOB / 2.))
                .size(size_px(KNOB))
                .rounded_full()
                .border_2()
                .border_color(white())
                .bg(color)
                .shadow(vec![BoxShadow {
                    color: p.knob_shadow,
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(4.),
                    spread_radius: px(1.),
                    inset: false,
                }]),
        )
}

/// What every piece hears: the mouse on it and the arrows.
fn piece(
    which: Piece,
    name: &'static str,
    value: f32,
    open: &Open,
    p: &Palette,
    cx: &mut Context<AflaApp>,
) -> Stateful<Div> {
    let handle = open.focus[which as usize].clone();
    div()
        .id(("color-piece", which as usize))
        .role(Role::Slider)
        .aria_label(name)
        .aria_numeric_value(f64::from((value * 100.).round()))
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(100.)
        .track_focus(&handle.tab_stop(true))
        .rounded(px(R_INNER))
        .border_2()
        .border_color(transparent_black())
        .focus_visible(|piece| piece.border_color(p.accent))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                if let Some(open) = &mut cx.default_global::<Picker>().open {
                    open.held = Some(which);
                }
                follow(this, event.position, window, cx);
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if step(this, which, &event.keystroke, window, cx) {
                cx.stop_propagation();
            }
        }))
}

/// Follows the mouse over the whole window, and past it, while a piece is held.
fn tracker(cx: &mut Context<AflaApp>) -> impl IntoElement + use<> {
    let this = cx.entity().downgrade();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let app = this.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = app.update(cx, |app, cx| {
                        if event.pressed_button == Some(MouseButton::Left) {
                            follow(app, event.position, window, cx);
                        } else {
                            let_go(cx);
                        }
                    });
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let _ = this.update(cx, |_, cx| let_go(cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// The panel, over any page.
pub fn panel(ui: &Ui, window: &Window, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    let p = ui.p;
    let at = crate::i18n::at(cx);
    // The panel is drawn with the page's own context: it is put back below.
    let open = cx.default_global::<Picker>().open.take()?;
    let color = open.color;
    let rgb_now = color.rgb();
    let pure = |saturation, value| {
        from_rgb(
            Hsv {
                saturation,
                value,
                ..color
            }
            .rgb(),
        )
    };
    let full = open.who.has_value();
    let clear = |color: Hsla| color.opacity(0.);

    let place = |which: Piece| measure(open.places[which as usize].clone());
    let layer = || {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(px(R_INNER))
    };
    let table = div().relative().h(size_px(TABLE)).w_full();
    let table = if full {
        table
            .child(layer().bg(pure(1., 1.)))
            .child(layer().bg(across(white(), clear(white()))))
            .child(layer().bg(down(clear(black()), black())))
            .child(place(Piece::Table))
            .child(knob(
                from_rgb(rgb_now),
                color.saturation,
                1. - color.value,
                &p,
            ))
    } else {
        table
            .child(hues(R_INNER))
            .child(layer().bg(down(clear(white()), white())))
            .child(place(Piece::Table))
            .child(knob(
                from_rgb(rgb_now),
                color.hue,
                1. - color.saturation,
                &p,
            ))
    };
    let table = piece(
        Piece::Table,
        text::TABLE[at],
        color.saturation,
        &open,
        &p,
        cx,
    )
    .child(table);

    let mut bars = v_flex().gap(size_px(6.));
    for (which, name) in Piece::BARS.into_iter().zip(text::PARTS) {
        let (value, back) = match which {
            Piece::Hue => (color.hue, None),
            Piece::Saturation => {
                let value = if full { color.value } else { 1. };
                let back = across(pure(0., value), pure(1., value));
                (color.saturation, Some(back))
            }
            _ if !full => continue,
            _ => {
                let back = across(black(), pure(color.saturation, 1.));
                (color.value, Some(back))
            }
        };
        let shown = match which {
            Piece::Hue => format!("{:.0}°", value * 360.),
            _ => format!("{:.0}%", value * 100.),
        };
        let ball = match which {
            Piece::Hue => pure_hue(color.hue),
            _ => from_rgb(rgb_now),
        };
        let bar = div()
            .relative()
            .w_full()
            .h(size_px(10.))
            .child(match back {
                None => hues(5.),
                Some(back) => layer().rounded_full().bg(back),
            })
            // White ends on a white panel.
            .child(layer().rounded_full().border_1().border_color(p.border))
            .child(place(which))
            .child(knob(ball, value, 0.5, &p));
        let bar = piece(which, name[at], value, &open, &p, cx)
            .flex_1()
            .min_w_0()
            .px(size_px(KNOB / 2.))
            .py(size_px(6.))
            .child(bar);
        bars = bars.child(
            h_flex()
                .gap(size_px(6.))
                .items_center()
                .child(
                    div()
                        .w(size_px(70.))
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(p.muted)
                        .child(name[at]),
                )
                .child(bar)
                .child(
                    div()
                        .w(size_px(36.))
                        .flex_shrink_0()
                        .font_family(MONO)
                        .text_xs()
                        .text_right()
                        .child(shown),
                ),
        );
    }

    let kept = saved(&open, ui, at, cx);
    let focused = open.field.read(cx).focus_handle(cx).is_focused(window);
    let code = h_flex()
        .gap(size_px(10.))
        .items_center()
        .child(
            div()
                .flex_1()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text::CODE[at]),
        )
        .child(
            h_flex()
                .h(size_px(34.))
                .w(size_px(132.))
                .px(size_px(10.))
                .gap(size_px(6.))
                .items_center()
                .rounded(px(R_CONTROL))
                .bg(p.background)
                .border_1()
                .border_color(if focused { p.accent } else { p.border_strong })
                .font_family(MONO)
                .text_sm()
                .child(div().text_color(p.dim).child("#"))
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(&open.field)
                            .appearance(false)
                            .px_0()
                            .text_sm()
                            .font_family(MONO),
                    ),
                ),
        );
    let ready = (open.who == For::Accent).then(|| ready(rgb_now, &p, at, cx));
    let verdict = (open.who == For::Accent).then(|| verdict(rgb_now, ui, at, cx));

    let head = h_flex()
        .gap(size_px(8.))
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::BOLD)
                .child(open.who.title()[at]),
        )
        .child(icon_button(
            "color-close",
            IconName::X,
            text::CLOSE[at],
            30.,
            p.surface,
            Some(Box::new(cx.listener(|this, _: &ClickEvent, _, cx| {
                close(this, cx);
            }))),
            ui,
            cx,
        ));
    let tall = window.viewport_size().height - px(24.);
    let body = floating_panel(&p)
        .id("color-panel")
        .role(Role::Dialog)
        .aria_label(open.who.title()[at])
        .occlude()
        .w(size_px(WIDTH))
        .max_h(tall)
        .p(size_px(14.))
        .gap(size_px(12.))
        .child(head)
        .child(table)
        .child(bars)
        .children(ready)
        .child(kept)
        .child(code)
        .children(verdict);
    let layer = div()
        .id("color-backdrop")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                close(this, cx);
            }),
        )
        .child(
            anchored()
                .position(open.spot)
                .snap_to_window_with_margin(px(12.))
                .child(
                    div()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(crate::app::scroll_area("color-panel", body)),
                ),
        )
        .children(open.held.map(|_| tracker(cx)))
        .into_any_element();
    cx.default_global::<Picker>().open = Some(open);
    Some(layer)
}

fn pure_hue(hue: f32) -> Hsla {
    from_rgb(
        Hsv {
            hue,
            saturation: 1.,
            value: 1.,
        }
        .rgb(),
    )
}

/// A color to choose with a click, with a ring when it is the one in use.
fn ball(
    id: impl Into<ElementId>,
    color: Rgb,
    chosen: bool,
    p: &Palette,
    cx: &mut Context<AflaApp>,
) -> Stateful<Div> {
    let accent = p.accent;
    div()
        .id(id)
        .role(Role::Button)
        .flex_shrink_0()
        .size(size_px(24.))
        .p(size_px(2.))
        .rounded_full()
        .border_2()
        .border_color(if chosen { accent } else { transparent_black() })
        .cursor_pointer()
        .hover(|dot| dot.border_color(accent.opacity(0.6)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            take(this, color, cx);
            write(window, cx);
            tell(Duration::ZERO, cx);
        }))
        .child(
            div()
                .size_full()
                .rounded_full()
                .border_1()
                .border_color(p.border_strong)
                .bg(from_rgb(color)),
        )
}

/// The app's two ready colors, by name.
fn ready(now: Rgb, p: &Palette, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let names = crate::i18n::settings::ACCENTS;
    let ready = ready_accents(settings(cx).theme);
    let choices = ready.into_iter().zip(names).enumerate();
    let choices = choices.map(|(place, ((_, color), name))| {
        let color = to_rgb(color);
        let ball = ball(("color-ready", place), color, color == now, p, cx);
        h_flex()
            .gap(size_px(6.))
            .items_center()
            .child(ball.aria_label(name[at]))
            .child(div().text_sm().child(name[at]))
    });
    let choices: Vec<_> = choices.collect();
    h_flex()
        .gap(size_px(14.))
        .items_center()
        .child(
            div()
                .flex_1()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text::READY[at]),
        )
        .children(choices)
}

/// The colors kept, the same in every picker, and the button that keeps the
/// one in use or lets it go.
fn saved(open: &Open, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let now = open.color.rgb();
    let all = settings(cx).saved_colors;
    let kept = all.has(now);
    let dots = all.0.into_iter().enumerate().map(|(place, color)| {
        let Some(color) = color else {
            return div()
                .size(size_px(24.))
                .p(size_px(4.))
                .child(
                    div()
                        .size_full()
                        .rounded_full()
                        .border_1()
                        .border_dashed()
                        .border_color(p.border_strong),
                )
                .into_any_element();
        };
        ball(("color-kept", place), color, color == now, &p, cx)
            .aria_label(color.hex())
            .into_any_element()
    });
    let dots: Vec<_> = dots.collect();
    let (icon, words) = if kept {
        (IconName::Trash, text::DROP)
    } else {
        (IconName::Save, text::KEEP)
    };
    let click: ClickHandler = Box::new(move |_, _, cx| {
        settings_store::save_view(cx, |s| s.saved_colors = s.saved_colors.keep(now));
    });
    v_flex()
        .gap(size_px(4.))
        .child(
            h_flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::SAVED[at]),
                )
                .child(icon_button(
                    "color-keep",
                    icon,
                    words[at],
                    30.,
                    p.surface,
                    Some(click),
                    ui,
                    cx,
                )),
        )
        .child(h_flex().justify_between().children(dots))
}

/// Whether the app's color shows well enough: one that doesn't isn't used.
fn verdict(color: Rgb, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let ratio = p.accent_contrast(from_rgb(color));
    let fits = ratio >= GRAPHICS;
    let nearest = to_rgb(p.nearest_readable(from_rgb(color)));
    // Rounded down: 2.96 must not read as the 3 it fails to reach.
    let mut number = format!("{:.1}", (ratio * 10.).floor() / 10.);
    if at == 0 {
        number = number.replace('.', ",");
    }
    let words = if fits { text::GOOD } else { text::BAD }[at]
        .replace("{ratio}", &number)
        .replace("{least}", &format!("{GRAPHICS:.0}"));
    v_flex()
        .gap(size_px(10.))
        .child(
            div()
                .id("accent-verdict")
                .role(Role::Status)
                .text_xs()
                .text_color(if fits { p.green_text } else { p.danger_text })
                .child(words),
        )
        .when(!fits, |part| {
            part.child(small_button(
                "accent-nearest",
                text::NEAREST[at],
                Some(IconName::Palette),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    take(this, nearest, cx);
                    write(window, cx);
                    tell(Duration::ZERO, cx);
                }),
                ui,
                cx,
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::{Hsv, light};

    #[test]
    fn a_keyboard_s_code_is_the_same_color_there_and_back() {
        for code in [0x00ff_u16, 0x12ff, 0x55ff, 0xaaff, 0x8080] {
            let color = Hsv::of(light(code), Hsv::default());
            let [hue, saturation] = code.to_be_bytes().map(f32::from);
            assert!((color.hue * 255. - hue).abs() < 1.5);
            assert!((color.saturation * 255. - saturation).abs() < 1.5);
        }
    }
}
