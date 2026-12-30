//! The two small windows by the clock with the New Year theme: over their rows
//! a strip of sky with a string of lights, the city and a few fireworks, which
//! end by themselves, and how long is left.

use std::time::Instant;

use afla_core::party::fireworks::{Chance, Fireworks, Layer, Pop, Rocket, Shape, Shell as Opens};
use afla_core::party::{Left, Tint};
use gpui_kit::*;

use super::city::string_of_lights;
use super::options::{eve_now, to_midnight};
use super::paint::{Brush, tone};
use crate::i18n::party as text;
use crate::motion::Motion;
use crate::theme::Palette;

/// How tall the sky is, at 100% text size.
pub const SKY: f32 = 80.;
/// The lights stop, and the fireworks have ended, after this long (seconds).
const LASTS: f32 = 5.;

pub struct Small {
    show: Fireworks,
    clock: f32,
    last: Option<Instant>,
    /// The fireworks were sent up.
    sent: bool,
    moves: bool,
}

impl Small {
    pub fn new(flashes: bool) -> Self {
        let mut show = Fireworks::new(Instant::now().elapsed().subsec_nanos() ^ 0x31);
        show.no_flashes = !flashes;
        Self {
            show,
            clock: 0.,
            last: None,
            sent: false,
            moves: false,
        }
    }

    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// Goes on to now; false when nothing moves any more.
    pub fn step(&mut self, m: Motion, [w, h]: [f32; 2]) -> bool {
        if !m.full() {
            self.show.clear();
            self.moves = false;
            return false;
        }
        let now = Instant::now();
        let gone = self
            .last
            .replace(now)
            .map_or(0., |last| (now - last).as_secs_f32().min(0.05));
        if !self.sent {
            self.sent = true;
            let shapes = [Shape::Peony, Shape::Ring, Shape::Double, Shape::Peony];
            for (index, shape) in shapes.into_iter().enumerate() {
                let x = w * [0.2, 0.78, 0.5, 0.9][index];
                let tint = [Tint::Gold, Tint::Red, Tint::Ivory, Tint::Green][index];
                let opens = Opens {
                    shape: Some(shape),
                    tint: Some(tint),
                    ..Opens::of(0.2)
                };
                let rocket = Rocket {
                    layer: Layer::Sky,
                    from: [x, h],
                    to: [x, h * [0.4, 0.34, 0.3, 0.45][index]],
                    tint,
                    bright: false,
                    opens: Some(opens),
                };
                self.show.rocket(0.1 + index as f32 * 0.75, 0.35, rocket);
            }
        }
        self.clock += gone;
        self.show.step(gone);
        self.moves = self.clock < LASTS || !self.show.quiet();
        if !self.moves {
            self.last = None;
        }
        self.moves
    }

    /// The pointer came on a row: sparks from its icon.
    pub fn lights(&mut self, at: [f32; 2]) {
        let pop = Pop {
            count: 14,
            speed: 80.,
            life: 0.45,
            tints: [Tint::Gold, Tint::Red],
        };
        self.show.pop(0., Layer::Over, at, pop);
    }

    pub fn paint_sky(&self, brush: &mut Brush, [w, h]: [f32; 2]) {
        let light = brush.light();
        let (top, foot) = if light {
            (tone(0xFFF4E2), tone(0xF6C98A))
        } else {
            (tone(0x0B0B12), tone(0x3A0914))
        };
        brush.rect(
            0.,
            0.,
            w,
            h,
            linear_gradient(
                180.,
                linear_color_stop(top, 0.),
                linear_color_stop(foot, 1.),
            ),
        );
        let mut chance = Chance::new(27);
        if !light {
            brush.layer(|brush| {
                for index in 0..34 {
                    let at = [chance.next() * w, 12. + chance.next() * (h - 30.)];
                    // None among the words.
                    if (0.28..0.6).contains(&(at[1] / h)) && (0.1..0.9).contains(&(at[0] / w)) {
                        continue;
                    }
                    let shine = 0.35 + 0.4 * (self.clock * 2. + index as f32).sin().abs();
                    brush.dot(at, 1.3, tone(0xFFF3D6).opacity(shine));
                }
            });
        }
        brush.layer(|brush| brush.lights(&self.show.glows, &self.show.heads, Layer::Sky));
        brush.layer(|brush| brush.sparks(&self.show.sparks, Layer::Sky));
        brush.layer(|brush| {
            let wall = tone(if light { 0x8D7A73 } else { 0x15131A });
            let window = brush.color(Tint::Gold);
            let mut x = 0.;
            while x < w {
                let wide = chance.between(16., 30.);
                let high = chance.between(9., 26.);
                brush.rect(x, h - high, wide, high, wall);
                let (across, down) = ((wide / 6.) as usize, (high / 7.) as usize);
                for index in 0..across * down {
                    if chance.next() < 0.4 {
                        let at = [
                            x + 3. + (index % across) as f32 * 6.,
                            h - high + 3. + (index / across) as f32 * 7.,
                        ];
                        brush.rect(at[0], at[1], 2.4, 3., window.opacity(0.9));
                    }
                }
                x += wide + 1.;
            }
        });
        let pace = if self.moves { 1. } else { 0. };
        string_of_lights(brush, 0., w, self.clock, pace, 99., None);
        // Where the sky ends.
        brush.rect(0., h - 1., w, 1., brush.color(Tint::Gold).opacity(0.7));
    }

    pub fn paint_over(&self, brush: &mut Brush) {
        brush.layer(|brush| brush.lights(&self.show.glows, &self.show.heads, Layer::Over));
        brush.layer(|brush| brush.sparks(&self.show.sparks, Layer::Over));
    }
}

/// What is written in the sky.
pub fn words(at: usize) -> String {
    let eve = eve_now();
    let year = eve.year.to_string();
    if eve.here {
        return text::HAPPY[at].replace("{year}", &year);
    }
    let left = Left::of(to_midnight(eve.year)).words(text::DAY[at], false);
    format!("{} {left}", text::LEFT_FOR[at].replace("{year}", &year))
}

/// The champagne of the mouse's battery: bubbles along what is full.
pub fn bubbles(clock: f32, p: &Palette) -> impl IntoElement + use<> {
    let p = *p;
    canvas(
        |_, _, _| {},
        move |area, _, window, _| {
            let [x, y, w, h] = [
                area.origin.x,
                area.origin.y,
                area.size.width,
                area.size.height,
            ]
            .map(f32::from);
            let brush = &mut Brush { window, p };
            brush.layer(|brush| {
                for index in 0..(w / 14.) as usize {
                    let i = index as f32;
                    let at = (i * 14. + clock * (12. + (index % 3) as f32 * 5.)).rem_euclid(w);
                    let up = (clock * 2.6 + i * 1.7).sin() * h * 0.2;
                    let color = tone(0xFFF3D6).opacity(0.8);
                    brush.dot([x + at, y + h / 2. + up], 2.2, color);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
