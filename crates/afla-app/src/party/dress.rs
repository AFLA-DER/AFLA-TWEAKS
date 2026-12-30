//! What the New Year theme puts on the pieces every page is made of: switches
//! that light a firework, streamers under the titles, sparks from the buttons.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use afla_core::party::Tint;
use afla_core::party::fireworks::{Glow, Layer, Pop, Rocket, Shape, Shell as Opens};
use afla_core::party::letters::{self, Point as Spot};
use afla_core::party::signs::{Leave, Moves, Sign, Style};
use gpui_kit::*;

use super::live::{self, What};
use super::paint::Brush;
use super::{Party, Stage};
use crate::theme::Palette;

/// The fuse of a switch burns this long, then its rocket climbs (seconds).
const FUSE: f32 = 0.22;
const CLIMB: f32 = 0.45;
/// Many switches that go on together leave one after the other, up to these.
const APART: f32 = 0.09;
const TOGETHER: usize = 14;
/// So many typed signs in the sky at once.
const TYPED: usize = 8;
/// Shapes that read well from the size of a switch's firework, and leave no
/// trails that fall.
const SHAPES: [Shape; 6] = [
    Shape::Peony,
    Shape::Ring,
    Shape::Double,
    Shape::Cross,
    Shape::Saturn,
    Shape::Twinkling,
];

/// The switches on the page, and the windows waiting for their firework.
#[derive(Default)]
pub struct Switched {
    drawn: HashMap<SharedString, bool>,
    /// The page they are on: on another one all start again.
    page: Option<SharedString>,
    /// Those that left just now, and since when.
    leaving: Option<(Instant, usize)>,
    late: Vec<(usize, Instant)>,
}

impl Switched {
    /// True when it is another page than before.
    pub fn on_page(&mut self, page: SharedString) -> bool {
        let new = self.page.as_ref() != Some(&page);
        if new {
            self.page = Some(page);
            self.drawn.clear();
        }
        new
    }

    /// The windows whose firework has not opened yet stay dark.
    pub fn hold(&mut self, lit: &mut [bool]) {
        self.late.retain(|(_, then)| *then > Instant::now());
        for (index, _) in &self.late {
            if let Some(window) = lit.get_mut(*index) {
                *window = false;
            }
        }
    }
}

impl Stage {
    pub(super) fn is_in(&self, window: &Window) -> bool {
        self.window == Some(window.window_handle().window_id())
    }

    /// A switch was drawn: when it is not as it was, its firework leaves.
    fn switch(&mut self, key: &SharedString, on: bool, area: Bounds<Pixels>, seen: bool) -> bool {
        let before = self.switched.drawn.insert(key.clone(), on);
        if before.is_none_or(|before| before == on) || !seen || !self.moving {
            return false;
        }
        let index = key
            .strip_prefix("tweak-switch-")
            .and_then(|key| self.tweaks.iter().position(|tweak| *tweak == key));
        let [x, y, wide] = [area.origin.x, area.origin.y, area.size.width].map(f32::from);
        if !on {
            self.show.smoke([x + wide * 0.7, y + 4.], 7);
            if let Some(at) = index.and_then(|index| self.city.window(index)) {
                self.show.smoke(at, 4);
            }
            return true;
        }
        let now = Instant::now();
        let order = match self.switched.leaving {
            Some((since, count)) if since.elapsed() < Duration::from_millis(400) => count + 1,
            _ => 0,
        };
        self.switched.leaving = Some((now, order));
        if order >= TOGETHER {
            return true;
        }
        let wait = order as f32 * APART;
        let from = [x + wide * 0.5, y];
        let chance = &mut self.show.chance;
        let to = [
            (from[0] + chance.between(10., 70.)).min(self.city.size[0] - 90.),
            (from[1] - chance.between(190., 250.)).max(84.),
        ];
        let tint = chance.pick(&[Tint::Red, Tint::Gold, Tint::Green, Tint::Blue]);
        let opens = Opens {
            shape: Some(chance.pick(&SHAPES)),
            tint: Some(tint),
            power: 0.66,
            ambient: false,
        };
        let cord = cord(x, y + f32::from(area.size.height) * 0.5);
        self.show.fuse_after(wait, cord, FUSE);
        let climb = Rocket {
            layer: Layer::Over,
            from,
            to,
            tint,
            bright: true,
            opens: Some(opens),
        };
        self.show.rocket(wait + FUSE, CLIMB, climb);
        // The window of the tweak lights up as it opens.
        if let Some(index) = index {
            let all = Duration::from_secs_f32(wait + FUSE + CLIMB);
            self.switched.late.push((index, now + all));
        }
        true
    }
}

/// The fuse of a switch, from the switch to its free end.
fn cord(x: f32, y: f32) -> Vec<Spot> {
    (0..=10)
        .map(|index| {
            let t = index as f32 / 10.;
            [x - t * 13., y - (t * 4.).sin() * 5.]
        })
        .collect()
}

/// Over the track of a switch: its fuse while it is off, a burst that stays
/// around the knob once it is on. `knob` is the middle of the knob when on, a
/// share of the track's width.
pub fn switch(key: SharedString, on: bool, knob: f32, p: Palette) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |area, _, window, cx| {
            let middle = area.center();
            let seen = window.content_mask().bounds.contains(&middle);
            if let Some(party) = cx.try_global::<Party>()
                && party.0.borrow().is_in(window)
                && party.0.borrow_mut().switch(&key, on, area, seen)
            {
                super::wake(window);
            }
            let brush = &mut Brush { window, p };
            let [x, y, wide] = [area.origin.x, middle.y, area.size.width].map(f32::from);
            brush.layer(|brush| {
                if !on {
                    let color = brush.color(Tint::Gold).opacity(0.75);
                    let line = cord(x, y);
                    for at in &line[1..] {
                        brush.dot(*at, 2., color);
                    }
                    return;
                }
                for ray in 0..14 {
                    let (sin, cos) = (ray as f32 / 14. * TAU).sin_cos();
                    let long = if ray % 2 == 0 { 3 } else { 2 };
                    for step in 0..long {
                        let far = wide * (0.19 + step as f32 * 0.055);
                        let tint = if step + 1 == long {
                            Tint::Ivory
                        } else {
                            Tint::Gold
                        };
                        let color = brush.color(tint).opacity(1. - step as f32 * 0.2);
                        brush.dot([x + wide * knob + cos * far, y + sin * far], 2., color);
                    }
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Under the title of a page: a spark writes it when the page comes.
pub fn streamer() -> impl IntoElement {
    div()
        .relative()
        .h(px(9.))
        .w(px(150.))
        .child(live::mark(What::Streamer))
}

/// What a panel has with the theme: a firework in its corner, and the spark
/// that runs around it under the mouse.
pub fn on_card(p: &Palette) -> Vec<AnyElement> {
    if !p.party {
        return Vec::new();
    }
    vec![
        corner(p).into_any_element(),
        live::mark(What::Card).into_any_element(),
    ]
}

/// In the corner of a panel: a firework, half of it out of sight.
fn corner(p: &Palette) -> impl IntoElement + use<> {
    let p = *p;
    canvas(
        |_, _, _| {},
        move |area, _, window, _| {
            let brush = &mut Brush { window, p };
            let (x, y) = (f32::from(area.right()) - 7., f32::from(area.origin.y) + 7.);
            brush.layer(|brush| {
                for ray in 0..6 {
                    let (sin, cos) = (TAU / 4. + ray as f32 / 5. * TAU / 4.).sin_cos();
                    for step in 1..=4 {
                        let far = step as f32 * if ray % 2 == 0 { 7. } else { 5.4 };
                        let tint = [Tint::Red, Tint::Gold][ray % 2];
                        let color = brush.color(tint).opacity(0.62 - step as f32 * 0.09);
                        brush.dot([x + cos * far, y + sin * far], 2.2, color);
                    }
                }
            });
        },
    )
    .absolute()
    .top_0()
    .right_0()
    .size(px(44.))
}

/// A button was pressed: a main one throws sparks and paper from under the
/// mouse, the others a little paper.
pub fn pressed(main: bool, event: &ClickEvent, window: &Window, cx: &App) {
    let Some(party) = cx.try_global::<Party>() else {
        return;
    };
    let mut stage = party.0.borrow_mut();
    if stage.moving && stage.is_in(window) {
        let at = event.position();
        let at = [f32::from(at.x), f32::from(at.y)];
        if main {
            stage.show.pop(0., Layer::Over, at, Pop::default());
        }
        let count = if main { 16 } else { 7 };
        stage.show.paper(0., at, count, 300.);
        super::wake(window);
    }
}

/// A key was pressed in the test: its sign goes up from it, written by a
/// firework.
pub fn typed(key: u16, sign: &str, cx: &App) {
    let Some(party) = cx.try_global::<Party>() else {
        return;
    };
    let mut stage = party.0.borrow_mut();
    let stage = &mut *stage;
    let Some(at) = live::key(key).filter(|_| stage.moving) else {
        return;
    };
    let pop = Pop {
        count: 14,
        speed: 120.,
        life: 0.5,
        ..Pop::default()
    };
    stage.show.pop(0., Layer::Over, at, pop);
    let Some(sign) = letters::written(sign).filter(|_| stage.typed.len() < TYPED) else {
        return;
    };
    let chance = &mut stage.show.chance;
    let tint = chance.pick(&[Tint::Red, Tint::Gold, Tint::Green, Tint::Blue]);
    let to = [
        at[0] + chance.around(60.),
        (at[1] - chance.between(150., 230.)).max(120.),
    ];
    let style = Style {
        tints: vec![tint],
        wait: 0.,
        gap: 0.05,
        pace: 0.25,
        hold: 0.5,
        leave: Leave::Fall,
        rockets_from: Some(at[1]),
        step: 7.,
    };
    let size = letters::fit(&sign, 260., 54.);
    let sign = Sign::new(&sign, to, size, style, &mut stage.show);
    stage.typed.push(sign);
}

impl Stage {
    pub(super) fn step_typed(&mut self, dt: f32) {
        self.marks.clear();
        for sign in &mut self.typed {
            sign.step(dt, Moves::All, &mut self.show, &mut self.marks);
        }
        self.typed.retain(|sign| !sign.over());
    }
}

/// The cleanup is done: the cork flies from the glass and the sky answers.
pub fn uncork(cx: &App) {
    let Some(party) = cx.try_global::<Party>() else {
        return;
    };
    let mut stage = party.0.borrow_mut();
    let Some(at) = live::rim().filter(|_| stage.moving && stage.gala.is_none()) else {
        return;
    };
    let pop = Pop {
        count: 46,
        speed: 250.,
        life: 0.9,
        tints: [Tint::Gold, Tint::Ivory],
    };
    stage.show.pop(0., Layer::Over, at, pop);
    stage.show.paper(0.05, at, 40, 460.);
    for index in 0..4 {
        let side = stage.city.size[0] * 0.2;
        stage.launch(true, side, 0.2 + index as f32 * 0.25);
    }
}

/// Something went well: paper thrown from both sides of the window.
pub fn cheer(cx: &App) {
    let Some(party) = cx.try_global::<Party>() else {
        return;
    };
    let mut stage = party.0.borrow_mut();
    if stage.moving && stage.gala.is_none() {
        let [w, h] = stage.city.size;
        for (index, x) in [w * 0.12, w * 0.88].into_iter().enumerate() {
            stage
                .show
                .paper(index as f32 * 0.12, [x, h - 60.], 26, 620.);
            let glow = Glow::new(Layer::Over, [x, h - 60.], Tint::Gold, 0.5, 70., 0.4);
            stage.show.flash(&[glow]);
        }
    }
}
