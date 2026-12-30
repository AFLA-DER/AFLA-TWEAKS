//! The on/off switch of the whole app ("Scia rossa", archived DESIGN-2026-11.md 9.10): a pill
//! track with a round knob that pulls a red trail behind it, and ON/OFF written
//! on the free side.
//!
//! Pressing sinks the knob; a click (on the switch, or on the card it belongs
//! to) flips it, through GPUI's own click, so even the quickest click counts. The
//! knob can also be dragged: a short push is enough to land on the other side. The motion is driven by the clock
//! (`afla_core::slider`), not by GPUI animations, so a hover or a new frame never
//! restarts it; it starts whenever the drawn state changes, also when the change
//! came from elsewhere (a shortcut, Ctrl+Z, Windows).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use afla_core::slider::{self, Frame, Move};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};
use crate::motion::Motion;
use crate::theme::{Palette, REM_PX};
use crate::widgets::{Hover, Ui, glow_shadow, hover_tint, size_px, text_px, tint};

/// Sizes at 100% text size. All multiples of 4 px, so that at 125% Windows
/// scaling every edge of the switch lands on a whole screen pixel.
const WIDTH: f32 = 64.;
const HEIGHT: f32 = 28.;
const PAD: f32 = 4.;
const KNOB: f32 = 20.;
/// How far the knob slides.
const TRAVEL: f32 = WIDTH - 2. * PAD - KNOB;

/// What a switch does when flipped.
pub type Toggle = Rc<dyn Fn(&mut AflaApp, &mut Window, &mut Context<AflaApp>)>;

/// A change in progress.
struct Moving {
    step: Move,
    since: Instant,
}

/// A switch (or the card around it) held down with the mouse.
struct Held {
    key: SharedString,
    since: Instant,
    /// Where the mouse went down (window pixels).
    x0: f32,
    was_on: bool,
    /// Pressed on the switch itself: it can be dragged.
    draggable: bool,
    /// The knob's travel in window pixels at the current text size.
    travel_px: f32,
    /// Knob position (0-1) once the mouse moved far enough to drag.
    drag: Option<f32>,
    /// It went far enough to flip, even if it came back (`slider::drag_flips`).
    far: bool,
    toggle: Toggle,
    /// Shown for a screenshot (AFLA_DEV_SLIDER): never moves, never flips anything.
    preview: bool,
}

/// Motion of every switch, by key (a global, so any page can draw switches).
#[derive(Default)]
pub struct Switches {
    /// The switch under the mouse. Kept apart from the app's hover, so the card
    /// around a switch keeps glowing too. The icons inside `layout_choice`
    /// glow through it for the same reason (widgets.rs).
    pub hover: Hover,
    moving: RefCell<HashMap<SharedString, Moving>>,
    /// The state each switch was last drawn with, to notice changes.
    drawn: RefCell<HashMap<SharedString, bool>>,
    /// Where a drag left the knob, for the move that follows the change.
    released: RefCell<HashMap<SharedString, Frame>>,
    held: Option<Held>,
    /// A drag just ended on this switch: the click that follows it is not a click.
    just_dragged: Option<SharedString>,
    /// The switch let go last, while its knob grows back.
    let_go: Option<(SharedString, Instant)>,
}

impl Global for Switches {}

/// How far an animation of `ms` milliseconds (at 1x) has gone, 0-1.
fn progress(since: Instant, ms: f32, m: Motion) -> f32 {
    if m.off() {
        return 1.0;
    }
    (since.elapsed().as_secs_f32() / m.ms(ms).as_secs_f32()).min(1.0)
}

impl Switches {
    /// Development builds only: `AFLA_DEV_SLIDER=<tweak key>[:<position 0-1>]`
    /// shows that optimization's switch held down (and dragged there), for screenshots.
    pub fn from_dev() -> Self {
        // AFLA_DEV_INNER_HOVER=<element key> lights any element of this hover
        // (e.g. an icon inside layout_choice, "catalog-layout-Grid").
        let hover = Hover::new(
            dev_env("AFLA_DEV_SLIDER_HOVER")
                .map(|key| SharedString::from(format!("tweak-switch-{key}")))
                .or_else(|| dev_env("AFLA_DEV_INNER_HOVER").map(SharedString::from)),
        );
        let Some(value) = dev_env("AFLA_DEV_SLIDER") else {
            return Self {
                hover,
                ..Self::default()
            };
        };
        let (key, drag) = match value.split_once(':') {
            Some((key, position)) => (key.to_string(), position.parse::<f32>().ok()),
            None => (value, None),
        };
        Self {
            held: Some(Held {
                key: format!("tweak-switch-{key}").into(),
                since: Instant::now(),
                x0: 0.,
                was_on: false,
                draggable: true,
                travel_px: TRAVEL,
                drag: drag.map(|position| position.clamp(0., 1.)),
                far: false,
                toggle: Rc::new(|_, _, _| {}),
                preview: true,
            }),
            hover,
            ..Self::default()
        }
    }

    /// How the switch `key` looks now (`on`: its current state) and how far its
    /// knob has sunk (0-1). A state different from the last one drawn starts a move.
    fn frame(&self, key: &SharedString, on: bool, m: Motion) -> (Frame, f32) {
        let before = self.drawn.borrow_mut().insert(key.clone(), on);
        if let Some(before) = before
            && before != on
        {
            if m.off() {
                self.moving.borrow_mut().remove(key);
            } else {
                let from =
                    self.released.borrow_mut().remove(key).unwrap_or_else(|| {
                        self.moving_frame(key, m).unwrap_or(Frame::resting(before))
                    });
                self.moving.borrow_mut().insert(
                    key.clone(),
                    Moving {
                        step: Move { from, to_on: on },
                        since: Instant::now(),
                    },
                );
            }
        }
        let frame = match &self.held {
            Some(Held {
                key: held,
                drag: Some(position),
                ..
            }) if held == key => Frame::dragged(*position, TRAVEL),
            _ => self.moving_frame(key, m).unwrap_or(Frame::resting(on)),
        };
        let sink = match (&self.held, &self.let_go) {
            (Some(held), _) if held.key == *key => {
                slider::sink(true, progress(held.since, slider::SINK_MS, m))
            }
            (_, Some((gone, since))) if gone == key => {
                slider::sink(false, progress(*since, slider::SINK_MS, m))
            }
            _ => 0.,
        };
        (frame, sink)
    }

    fn moving_frame(&self, key: &SharedString, m: Motion) -> Option<Frame> {
        self.moving
            .borrow()
            .get(key)
            .map(|moving| moving.step.at(progress(moving.since, slider::MOVE_MS, m)))
    }

    /// Something is still moving, so the window must draw the next frame.
    pub fn animating(&self, m: Motion) -> bool {
        self.moving
            .borrow()
            .values()
            .any(|moving| progress(moving.since, slider::MOVE_MS, m) < 1.)
            || self
                .held
                .as_ref()
                .is_some_and(|held| progress(held.since, slider::SINK_MS, m) < 1.)
            || self
                .let_go
                .as_ref()
                .is_some_and(|(_, since)| progress(*since, slider::SINK_MS, m) < 1.)
    }

    /// Forgets the motions that are over.
    pub fn prune(&mut self, m: Motion) {
        self.moving
            .borrow_mut()
            .retain(|_, moving| progress(moving.since, slider::MOVE_MS, m) < 1.);
        if self
            .let_go
            .as_ref()
            .is_some_and(|(_, since)| progress(*since, slider::SINK_MS, m) >= 1.)
        {
            self.let_go = None;
        }
    }
}

impl AflaApp {
    /// The mouse went down on a switch (`draggable`) or on the card around it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn press_switch(
        &mut self,
        key: SharedString,
        on: bool,
        draggable: bool,
        toggle: Toggle,
        x: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // The made-up states of a screenshot run (AFLA_DEV_TWEAKS_OFF) can't be flipped.
        if key.starts_with("tweak-") && dev_env("AFLA_DEV_TWEAKS_OFF").is_some() {
            return;
        }
        let rem = f32::from(window.rem_size());
        cx.global_mut::<Switches>().hover.press(key.clone());
        cx.global_mut::<Switches>().held = Some(Held {
            key,
            since: Instant::now(),
            x0: x,
            was_on: on,
            draggable,
            travel_px: TRAVEL * rem / REM_PX,
            drag: None,
            far: false,
            toggle,
            preview: false,
        });
        let switches = cx.global_mut::<Switches>();
        switches.let_go = None;
        switches.just_dragged = None;
        cx.notify();
    }

    /// A click on a switch or its card: flips it, unless it was the end of a drag
    /// (the drag decided already).
    pub(crate) fn click_switch(
        &mut self,
        key: SharedString,
        toggle: Toggle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if key.starts_with("tweak-") && dev_env("AFLA_DEV_TWEAKS_OFF").is_some() {
            return;
        }
        let switches = cx.global_mut::<Switches>();
        switches.hover.release();
        if switches.just_dragged.as_ref() == Some(&key) {
            switches.just_dragged = None;
            return;
        }
        if switches
            .held
            .as_ref()
            .is_some_and(|held| held.key == key && held.drag.is_some())
        {
            return;
        }
        switches.held = None;
        switches.let_go = Some((key, Instant::now()));
        toggle(self, window, cx);
        cx.notify();
    }

    fn drag_switch(&mut self, x: f32, cx: &mut Context<Self>) {
        let changed = {
            let Some(held) = cx.global_mut::<Switches>().held.as_mut() else {
                return;
            };
            if !held.draggable || held.preview {
                return;
            }
            let dx = x - held.x0;
            if held.drag.is_none() && dx.abs() <= slider::DRAG_THRESHOLD_PX {
                return;
            }
            held.far |= slider::went_far(dx, held.travel_px);
            let position = slider::drag_position(held.was_on, dx, held.travel_px);
            let changed = held.drag != Some(position);
            held.drag = Some(position);
            changed
        };
        if changed {
            cx.notify();
        }
    }

    /// The mouse button came up at `x` after a press on a switch or its card.
    fn release_switch(&mut self, x: f32, window: &mut Window, cx: &mut Context<Self>) {
        // A quick push can end before any of its moves was seen.
        self.drag_switch(x, cx);
        if cx
            .global::<Switches>()
            .held
            .as_ref()
            .is_some_and(|held| held.preview)
        {
            return;
        }
        let Some(held) = cx.global_mut::<Switches>().held.take() else {
            return;
        };
        cx.global_mut::<Switches>().hover.release();
        let now = Instant::now();
        cx.global_mut::<Switches>().let_go = Some((held.key.clone(), now));
        // A plain click is handled by `click_switch`; here only a drag ends.
        let Some(position) = held.drag else {
            cx.notify();
            return;
        };
        let flips = slider::drag_flips(held.was_on, x - held.x0, held.travel_px, held.far);
        cx.global_mut::<Switches>().just_dragged = Some(held.key.clone());
        {
            let from = Frame::dragged(position, TRAVEL);
            // Back where it was, unless the state changes (then the move starts
            // from here: `Switches::frame`).
            cx.global_mut::<Switches>().moving.borrow_mut().insert(
                held.key.clone(),
                Moving {
                    step: Move {
                        from,
                        to_on: held.was_on,
                    },
                    since: now,
                },
            );
            cx.global_mut::<Switches>()
                .released
                .borrow_mut()
                .insert(held.key.clone(), from);
        }
        if flips {
            (held.toggle)(self, window, cx);
        }
        cx.notify();
    }
}

/// Follows the mouse over the whole window while a switch is held down, until
/// the button comes up, wherever the mouse is. Always there: added only once a
/// switch is down, it would miss a push quicker than the next frame. It hears
/// the mouse first (capture phase), before what the button came up on.
pub fn tracker(cx: &mut Context<AflaApp>) -> AnyElement {
    let this = cx.entity().downgrade();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let on_move = this.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let _ = on_move.update(cx, |app, cx| {
                    app.drag_switch(f32::from(event.position.x), cx)
                });
            });
            let on_up = this.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                    return;
                }
                let x = f32::from(event.position.x);
                let _ = on_up.update(cx, |app, cx| app.release_switch(x, window, cx));
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// An on/off switch that flips by itself on a click or a drag.
pub fn switch(
    key: impl Into<SharedString>,
    on: bool,
    toggle: impl Fn(&mut AflaApp, &mut Window, &mut Context<AflaApp>) + 'static,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    switch_over(key, on, Rc::new(toggle), ui, cx)
}

/// An on/off switch with a shared `Toggle`, so a card around it can flip it too
/// (the card calls [`AflaApp::press_switch`] and [`AflaApp::click_switch`]).
pub fn switch_over(
    key: impl Into<SharedString>,
    on: bool,
    toggle: Toggle,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let key: SharedString = key.into();
    let (frame, sink) = cx.global::<Switches>().frame(&key, on, m);
    let listen_key = key.clone();
    let press_key = key.clone();
    let click_key = key.clone();
    let click_toggle = toggle.clone();
    let track = div()
        .id(ElementId::Name(key.clone()))
        .relative()
        .flex_shrink_0()
        .w(size_px(WIDTH))
        .h(size_px(HEIGHT))
        .rounded_full()
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                // A card under it must not take the press too.
                cx.stop_propagation();
                this.press_switch(
                    press_key.clone(),
                    on,
                    true,
                    toggle.clone(),
                    f32::from(event.position.x),
                    window,
                    cx,
                );
            }),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.click_switch(click_key.clone(), click_toggle.clone(), window, cx);
        }))
        .on_hover(cx.listener(move |_, hovered: &bool, _, cx| {
            if cx
                .global_mut::<Switches>()
                .hover
                .set(listen_key.clone(), *hovered)
            {
                cx.notify();
            }
        }));
    let paint = move |track: Stateful<Div>, glow: f32| paint(track, frame, sink, glow, &p);
    let glow = cx.global::<Switches>().hover.level(&key);
    paint(track, glow)
        .when(p.party, |track| {
            let knob = (PAD + TRAVEL + KNOB / 2.) / WIDTH;
            track.child(crate::party::dress::switch(key, on, knob, p))
        })
        .into_any_element()
}

/// Draws the switch at one moment; `glow` is the hover glow, 0-1.
fn paint(track: Stateful<Div>, f: Frame, sink: f32, glow: f32, p: &Palette) -> Stateful<Div> {
    let fill = p.accent_fill.blend(p.accent_hover.opacity(glow));
    let ground = if f.track_red {
        fill
    } else {
        tint(p.raised, p.accent, hover_tint(p) * glow)
    };
    // The outline takes the color together with the trail, so the color never
    // sits inside a grey ring.
    let edge =
        tint(p.border_strong, p.accent, 0.6 * glow).blend(fill.opacity(f.trail.clamp(0., 1.)));
    let mut shadow = Vec::new();
    if glow > 0.001 {
        let strength = if p.is_dark { 0.40 } else { 0.24 };
        shadow.push(glow_shadow(
            p.accent.opacity(strength * glow * p.glow_factor),
            16.,
            false,
        ));
    }
    // The knob shrinks around its center while held.
    let knob = KNOB * (1. - slider::SINK * sink);
    let inset = (KNOB - knob) / 2.;
    // The trail runs from the start of the track to just past the knob; its
    // round end wraps the knob like the track does.
    let trail = (2. * PAD + TRAVEL * f.knob + KNOB).clamp(0., WIDTH);
    let word = |text: &'static str, left: f32, width: f32, color: Hsla| {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(size_px(left))
            .w(size_px(width))
            .flex()
            .items_center()
            .justify_center()
            .text_size(text_px(11.))
            .font_weight(FontWeight::BOLD)
            .text_color(color)
            .child(text)
    };
    track
        .bg(edge)
        .shadow(shadow)
        .child(
            div()
                .absolute()
                .top(size_px(1.))
                .left(size_px(1.))
                .w(size_px(WIDTH - 2.))
                .h(size_px(HEIGHT - 2.))
                .rounded_full()
                .bg(ground),
        )
        .when(f.trail > 0.001, |track| {
            track.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .w(size_px(trail))
                    .rounded_full()
                    .bg(fill.opacity(f.trail.clamp(0., 1.))),
            )
        })
        // The words slide 6 px as they swap.
        .child(word(
            "ON",
            -6. * (1. - f.word_on),
            PAD + TRAVEL,
            p.on_accent.opacity(f.word_on * f.words),
        ))
        .child(word(
            "OFF",
            PAD + KNOB + 6. * f.word_on,
            WIDTH - PAD - KNOB,
            p.muted.opacity((1. - f.word_on) * f.words),
        ))
        .child(
            div()
                .absolute()
                .top(size_px(PAD + inset))
                .left(size_px(PAD + TRAVEL * f.knob + inset))
                .size(size_px(knob))
                .rounded_full()
                .bg(gpui_kit::white())
                .shadow(vec![BoxShadow {
                    color: p.knob_shadow,
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                }]),
        )
}
