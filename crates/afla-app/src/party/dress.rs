//! What the New Year theme puts on the pieces every page is made of: switches
//! that light a firework, streamers under the titles, sparks from the buttons.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use afla_core::party::Tint;
use afla_core::party::fireworks::{Glow, Layer, Pop, Rocket, Shape, Shell as Opens};
use afla_core::party::letters::Point as Spot;
use gpui_kit::*;

use super::paint::Brush;
use super::{Party, Stage};
use crate::theme::Palette;

/// The fuse of a switch burns this long, then its rocket climbs (seconds).
const FUSE: f32 = 0.22;
const CLIMB: f32 = 0.45;
/// Many switches that go on together leave one after the other, up to these.
const APART: f32 = 0.09;
const TOGETHER: usize = 14;
/// Shapes that read well from the size of a switch's firework.
const SHAPES: [Shape; 7] = [
    Shape::Peony,
    Shape::Ring,
    Shape::Double,
    Shape::Palm,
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
    pub fn on_page(&mut self, page: SharedString) {
        if self.page.as_ref() != Some(&page) {
            self.page = Some(page);
            self.drawn.clear();
        }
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
    fn is_in(&self, window: &Window) -> bool {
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
        // A light of it goes to the window of the tweak.
        if let Some((index, at)) = index.and_then(|index| Some((index, self.city.window(index)?))) {
            let falls = Rocket {
                from: to,
                to: at,
                tint: Tint::Gold,
                opens: None,
                ..climb
            };
            self.show.rocket(wait + FUSE + CLIMB, 0.6, falls);
            let all = Duration::from_secs_f32(wait + FUSE + CLIMB + 0.6);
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

/// Under the title of a page.
pub fn streamer(p: &Palette) -> impl IntoElement + use<> {
    let p = *p;
    canvas(
        |_, _, _| {},
        move |area, _, window, _| {
            let brush = &mut Brush { window, p };
            let [x, y] = [area.origin.x, area.origin.y].map(f32::from);
            brush.layer(|brush| {
                for index in 0..42 {
                    let i = index as f32;
                    let tint = [Tint::Red, Tint::Gold][index / 3 % 2];
                    let color = brush.color(tint).opacity(1. - i / 60.);
                    brush.dot(
                        [x + 2. + i * 3.4, y + 4. + (i * 0.62).sin() * 2.6],
                        2.6,
                        color,
                    );
                }
            });
        },
    )
    .h(px(9.))
    .w(px(150.))
}

/// In the corner of a panel: a firework, half of it out of sight.
pub fn corner(p: &Palette) -> impl IntoElement + use<> {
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

/// A main button was pressed: sparks from under the mouse.
pub fn pressed(event: &ClickEvent, window: &Window, cx: &App) {
    let Some(party) = cx.try_global::<Party>() else {
        return;
    };
    let mut stage = party.0.borrow_mut();
    if stage.moving && stage.is_in(window) {
        let at = event.position();
        let at = [f32::from(at.x), f32::from(at.y)];
        stage.show.pop(0., Layer::Over, at, Pop::default());
        super::wake(window);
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
