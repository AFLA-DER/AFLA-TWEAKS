//! What stands behind every page: the sky with its stars, lanterns and lights
//! that draw figures, and the city with one window lit for each active tweak,
//! its wheel, its clock and the water.

use std::f32::consts::{PI, TAU};

use afla_core::party::Tint;
use afla_core::party::fireworks::{Chance, Glow, Layer};
use afla_core::party::letters::{self, Point as Spot};
use gpui_kit::*;

use super::paint::{Brush, tone};

pub const HEIGHT: f32 = 214.;
const WATER: f32 = 30.;
const GROUND: f32 = HEIGHT - WATER;
/// Between two windows, down.
const FLOOR: f32 = 14.;

#[derive(Clone, Copy)]
enum Part {
    Far,
    Wall,
    Side,
    Edge,
    Dark,
}

struct Star {
    at: Spot,
    side: f32,
    strength: f32,
    phase: f32,
}

/// Something that floats: where it starts (0-1), how fast, how big.
struct Floating {
    at: Spot,
    speed: f32,
    side: f32,
    phase: f32,
}

/// Drawn once for a window's size; y from the top of the city.
pub struct City {
    pub size: Spot,
    blocks: Vec<([f32; 4], Part)>,
    windows: Vec<Spot>,
    roofs: Vec<[f32; 3]>,
    masts: Vec<Spot>,
    tower: Spot,
    wheel: Spot,
    stars: Vec<Star>,
    lanterns: Vec<Floating>,
    papers: Vec<Floating>,
}

const WHEEL: f32 = 58.;

/// What the city shows now.
pub struct Now<'a> {
    /// The clock of the party, which stands still at rest.
    pub clock: f32,
    /// Which windows are lit.
    pub lit: &'a [bool],
    /// The windows go on one after the other from here (seconds).
    pub reveal: f32,
    /// The last ten seconds: the share of windows already dark.
    pub dark: f32,
    /// Midnight: every light is on.
    pub all: bool,
    /// Hours and minutes, for the clock of the tower.
    pub time: (f32, f32),
}

impl City {
    pub fn new(w: f32, h: f32) -> Self {
        let mut chance = Chance::new(2027);
        let mut blocks = Vec::new();
        let mut x = -20.;
        while x < w {
            let (bw, bh) = (chance.between(26., 78.), chance.between(60., 156.));
            blocks.push(([x, GROUND - bh, bw, bh], Part::Far));
            if chance.next() < 0.3 {
                blocks.push(([x + bw / 2. - 2., GROUND - bh - 20., 4., 20.], Part::Far));
            }
            x += bw + chance.next() * 14.;
        }
        let tower = w * 0.285;
        let (mut windows, mut roofs, mut masts) = (Vec::new(), Vec::new(), Vec::new());
        let mut x = -8.;
        while x < w {
            let (columns, rows) = (
                chance.between(3., 6.).floor(),
                chance.between(3., 8.).floor(),
            );
            let (bw, bh) = (columns * 14. + 12., rows * FLOOR + 12.);
            let y = GROUND - bh;
            blocks.push(([x, y, bw, bh], Part::Wall));
            blocks.push(([x + bw * 0.72, y, bw * 0.28, bh], Part::Side));
            blocks.push(([x, y, bw, 2.], Part::Edge));
            roofs.push([x, y, bw]);
            if rows > 5. {
                blocks.push(([x + bw / 2. - 1., y - 18., 2., 18.], Part::Edge));
                masts.push([x + bw / 2., y - 19.]);
            } else if rows == 4. {
                blocks.push(([x + 8., y - 9., 14., 9.], Part::Edge));
                blocks.push(([x + 6., y - 11., 18., 2.], Part::Edge));
            }
            for column in 0..columns as usize {
                for row in 0..rows as usize {
                    let at = [x + 9. + column as f32 * 14., y + 9. + row as f32 * FLOOR];
                    if (at[0] + 3. - tower).abs() > 24. && at[0] > 2. && at[0] < w - 8. {
                        windows.push(at);
                    }
                }
            }
            x += bw + 3. + (chance.next() * 9.).floor();
        }
        for last in (1..windows.len()).rev() {
            windows.swap(last, (chance.next() * (last + 1) as f32) as usize);
        }
        blocks.extend(windows.iter().map(|[x, y]| ([*x, *y, 6., 8.], Part::Dark)));
        for (block, part) in [
            ([tower - 18., GROUND - 146., 36., 146.], Part::Wall),
            ([tower + 8., GROUND - 146., 10., 146.], Part::Side),
            ([tower - 21., GROUND - 148., 42., 4.], Part::Edge),
            ([tower - 21., GROUND - 108., 42., 3.], Part::Edge),
        ] {
            blocks.push((block, part));
        }
        masts.push([tower, GROUND - 184.]);
        let stars = (0..130)
            .map(|_| Star {
                at: [chance.next() * w, chance.next() * (h - 150.)],
                side: if chance.next() < 0.18 { 2. } else { 1.2 },
                strength: chance.between(0.15, 0.65),
                phase: chance.next() * 9.,
            })
            .collect();
        let mut floating = |count, speed: [f32; 2], side: [f32; 2]| -> Vec<Floating> {
            (0..count)
                .map(|_| Floating {
                    at: [chance.next(), chance.next()],
                    speed: chance.between(speed[0], speed[1]),
                    side: chance.between(side[0], side[1]),
                    phase: chance.next() * 9.,
                })
                .collect()
        };
        Self {
            size: [w, h],
            blocks,
            windows,
            roofs,
            masts,
            tower: [tower, GROUND - 128.],
            wheel: [w * 0.735, GROUND - 66.],
            stars,
            lanterns: floating(9, [9., 20.], [8., 15.]),
            papers: floating(44, [16., 42.], [2.6, 4.4]),
        }
    }

    fn top(&self) -> f32 {
        self.size[1] - HEIGHT
    }

    /// The middle of the window of a tweak, where the user sees it.
    pub fn window(&self, index: usize) -> Option<Spot> {
        let [x, y] = self.windows.get(index)?;
        Some([x + 3., self.top() + y + 4.])
    }

    pub fn sky(&self, brush: &mut Brush, clock: f32, pace: f32) {
        let [w, h] = self.size;
        let light = brush.light();
        let oled = brush.p.background.l < 0.01;
        let (color, strength) = if light {
            (tone(0xF6B868), 0.62)
        } else {
            (tone(0xFF0033), if oled { 0.13 } else { 0.2 })
        };
        brush.rect(
            0.,
            h * 0.35,
            w,
            h * 0.65,
            linear_gradient(
                180.,
                linear_color_stop(color.opacity(0.), 0.),
                linear_color_stop(color.opacity(strength), 1.),
            ),
        );
        if !light {
            brush.layer(|brush| {
                for star in &self.stars {
                    let shine = (clock * 1.7 + star.phase * 5.).sin().max(0.) * 0.5;
                    let color = tone(0xFFF3D6).opacity((star.strength + shine).min(1.));
                    brush.dot(star.at, star.side + shine * 1.6, color);
                }
            });
            brush.layer(|brush| {
                for index in 0..4 {
                    let i = index as f32;
                    let x = w * [0.06, 0.4, 0.61, 0.95][index];
                    let y = h - 110.;
                    let angle = -PI / 2. + (clock * (0.21 + i * 0.05) + i * 2.1).sin() * 0.5;
                    let long = h * 0.95;
                    let far = |angle: f32| [x + angle.cos() * long, y + angle.sin() * long];
                    let (color, strength) = if index % 2 == 1 {
                        (tone(0xFF0033), 0.17)
                    } else {
                        (tone(0xF2C14E), 0.13)
                    };
                    brush.polygon(
                        &[
                            [x - 3., y],
                            far(angle - 0.07),
                            far(angle + 0.07),
                            [x + 3., y],
                        ],
                        linear_gradient(
                            0.,
                            linear_color_stop(color.opacity(strength), 0.),
                            linear_color_stop(color.opacity(0.), 1.),
                        ),
                    );
                }
            });
        }
        brush.layer(|brush| {
            for lantern in &self.lanterns {
                let around = h * 1.2;
                let y =
                    h - 60. - (lantern.at[1] * around + clock * lantern.speed).rem_euclid(around);
                let x = lantern.at[0] * w + (clock * 0.4 + lantern.phase).sin() * 26.;
                let s = lantern.side;
                brush.glow([x, y], s * 3.4, tone(0xFF8A1F), 0.34);
                let red = tone(if light { 0xD0402A } else { 0xC22A12 });
                brush.round(
                    x - s * 0.68,
                    y - s,
                    s * 1.36,
                    s * 1.9,
                    s * 0.55,
                    linear_gradient(
                        180.,
                        linear_color_stop(red.opacity(0.95), 0.),
                        linear_color_stop(tone(0xFFCF66).opacity(0.95), 1.),
                    ),
                );
            }
            for (index, paper) in self.papers.iter().enumerate() {
                let around = h + 60.;
                let y = (paper.at[1] * around + clock * paper.speed).rem_euclid(around) - 30.;
                let x = paper.at[0] * w + (clock * 0.7 + paper.phase).sin() * 24.;
                let color = brush.color(Tint::BRIGHT[index % 5]);
                let turn = clock * 1.1 + paper.phase;
                brush.paper([x, y], paper.side, turn, color, 0.8);
            }
        });
        // At rest the fireworks stand still in the sky.
        if pace < 1. {
            brush.layer(|brush| {
                let still = 1. - pace;
                for (x, y, radius, tint, strength, seed) in [
                    (0.1, 0.36, 80., Tint::Red, 0.75, 1.3),
                    (0.9, 0.42, 96., Tint::Gold, 0.7, 2.1),
                    (0.17, 0.66, 42., Tint::Blue, 0.6, 0.7),
                    (0.83, 0.68, 36., Tint::Green, 0.55, 4.),
                ] {
                    still_burst(brush, [w * x, h * y], radius, tint, strength * still, seed);
                }
            });
        }
    }

    pub fn paint(&self, brush: &mut Brush, now: &Now, glows: &[Glow]) {
        let [w, _] = self.size;
        let top = self.top();
        let ground = top + GROUND;
        let light = brush.light();
        let oled = brush.p.background.l < 0.01;
        let shade = |part: Part| {
            let [dark, black, white] = match part {
                Part::Far => [0x19161B, 0x0D0B0E, 0xE3D5C6],
                Part::Wall => [0x221E25, 0x141116, 0xCFC4BA],
                Part::Side => [0x19161C, 0x0C0A0D, 0xBDB0A5],
                Part::Edge => [0x37303B, 0x37303B, 0xA99B8F],
                Part::Dark => [0x0F0D11, 0x0F0D11, 0xA99D92],
            };
            tone(if light {
                white
            } else if oled {
                black
            } else {
                dark
            })
        };
        let clock = now.clock;
        let sky: Vec<&Glow> = glows
            .iter()
            .filter(|glow| glow.layer == Layer::Sky)
            .collect();
        let (blocks, roofs) = (&self.blocks, &self.roofs);
        let mut layer = |draw: &mut dyn FnMut(&mut Brush)| brush.layer(draw);
        layer(&mut |brush| {
            for ([x, y, w, h], part) in blocks {
                brush.rect(*x, top + y, *w, *h, shade(*part));
            }
        });
        layer(&mut |brush| {
            let [x, _] = self.tower;
            brush.polygon(
                &[
                    [x - 20., ground - 148.],
                    [x, ground - 182.],
                    [x + 20., ground - 148.],
                ],
                shade(Part::Edge),
            );
            // Every firework lights the roofs under it.
            for glow in &sky {
                let color = brush.color(glow.tint);
                for [x, y, bw] in roofs {
                    let near = 1. - (x + bw / 2. - glow.at[0]).abs() / 340.;
                    if near > 0. {
                        let a = (glow.now() * 2. * near).min(1.);
                        brush.rect(*x, top + y, *bw, 2.5, color.opacity(a));
                        brush.rect(*x, top + y, *bw, GROUND - y, color.opacity(a * 0.13));
                    }
                }
            }
        });
        layer(&mut |brush| {
            let water = [[0x120E14, 0x070508][usize::from(oled)], 0x050406];
            let [a, b] = if light { [0xE9CFA9, 0xF3DFC0] } else { water };
            brush.rect(
                0.,
                ground,
                w,
                WATER,
                linear_gradient(
                    180.,
                    linear_color_stop(tone(a), 0.),
                    linear_color_stop(tone(b), 1.),
                ),
            );
            brush.rect(0., ground, w, 2., shade(Part::Edge));
        });
        layer(&mut |brush| self.lamps(brush, now, ground));
        layer(&mut |brush| self.turning(brush, clock, ground));
        layer(&mut |brush| self.clock_face(brush, now.time));
        // The fireworks in the water.
        layer(&mut |brush| {
            for glow in &sky {
                let color = brush.color(glow.tint);
                for line in 0..9 {
                    let i = line as f32;
                    let long = 70. - i * 4. + (clock * 4. + i * 2.).sin() * 14.;
                    let x = glow.at[0] - long / 2. + (clock * 3. + i).sin() * 6.;
                    let a = (glow.now() * 1.5 * (1. - i / 10.)).min(1.);
                    brush.rect(x, ground + 4. + i * 3., long, 1.6, color.opacity(a));
                }
            }
        });
    }

    fn lamps(&self, brush: &mut Brush, now: &Now, ground: f32) {
        let on = tone(if brush.light() { 0xE08E00 } else { 0xF2C14E });
        let (top, clock) = (self.top(), now.clock);
        for (index, [x, y]) in self.windows.iter().enumerate() {
            let i = index as f32;
            let lit = now.all || now.lit.get(index).copied().unwrap_or(false);
            // In the last ten seconds the city goes dark, a window after the other.
            if !lit || i * 0.014 > now.reveal || (index * 37 % 100) as f32 / 100. < now.dark {
                continue;
            }
            let flicker = 1. - 0.55 * (clock * 0.9 + i * 7.3).sin().max(0.).powi(14);
            brush.round(
                x - 2.5,
                top + y - 2.5,
                11.,
                13.,
                3.,
                on.opacity(0.16 * flicker),
            );
            brush.rect(*x, top + y, 6., 8., on.opacity(flicker));
            let wave = (clock * 2. + i).sin() * 2.5;
            brush.rect(
                x + wave,
                ground + 5. + (index % 6) as f32 * 4.,
                7.,
                1.5,
                on.opacity(0.2 * flicker),
            );
        }
        for [x, y] in &self.masts {
            let a = 0.35 + 0.65 * (clock * 3. + x).sin().max(0.);
            brush.dot([*x, top + y], 3.6, tone(0xFF0033).opacity(a));
        }
    }

    /// The big wheel.
    fn turning(&self, brush: &mut Brush, clock: f32, ground: f32) {
        let light = brush.light();
        let [x, y] = [self.wheel[0], self.top() + self.wheel[1]];
        let spin = clock * 0.22;
        let at = |angle: f32, radius: f32| [x + angle.cos() * radius, y + angle.sin() * radius];
        let mut frame = PathBuilder::stroke(px(1.2));
        let line = |path: &mut PathBuilder, points: &[Spot]| {
            let points: Vec<Point<Pixels>> =
                points.iter().map(|[x, y]| point(px(*x), px(*y))).collect();
            path.add_polygon(&points, false);
        };
        for spoke in 0..8 {
            let angle = spin + spoke as f32 * PI / 8.;
            line(&mut frame, &[at(angle, -WHEEL), at(angle, WHEEL)]);
        }
        for radius in [WHEEL, WHEEL * 0.62] {
            let ring: Vec<Spot> = (0..=48).map(|i| at(i as f32 / 48. * TAU, radius)).collect();
            line(&mut frame, &ring);
        }
        brush.path(frame, tone(if light { 0x8F8276 } else { 0x4A4150 }));
        let mut legs = PathBuilder::stroke(px(3.));
        line(&mut legs, &[[x - 30., ground], [x, y], [x + 30., ground]]);
        brush.path(legs, tone(if light { 0xA99B8F } else { 0x37303B }));
        // The lights run around it, slowly: never a flash.
        for index in 0..48 {
            let bright = (index + (clock * 2.5) as usize).is_multiple_of(4);
            let tint = [Tint::Red, Tint::Gold][index / 4 % 2];
            let color = brush.color(tint).opacity(if bright { 1. } else { 0.45 });
            brush.dot(at(spin + index as f32 * TAU / 48., WHEEL), 2.8, color);
        }
        for index in 0..24 {
            let bright = (index + (clock * 2.) as usize).is_multiple_of(3);
            let color = brush
                .color(Tint::Ivory)
                .opacity(if bright { 1. } else { 0.35 });
            brush.dot(
                at(-spin * 1.6 + index as f32 * TAU / 24., WHEEL * 0.62),
                2.,
                color,
            );
        }
        for index in 0..16 {
            let [x, y] = at(spin + index as f32 * TAU / 16., WHEEL);
            let tint = [Tint::Red, Tint::Gold, Tint::Blue, Tint::Green][index % 4];
            let color = brush.color(tint);
            brush.round(x - 4., y + 1., 8., 7., 2., color);
        }
    }

    /// The clock of the tower tells the time.
    fn clock_face(&self, brush: &mut Brush, (hours, minutes): (f32, f32)) {
        let [x, y] = [self.tower[0], self.top() + self.tower[1]];
        if !brush.light() {
            brush.glow([x, y], 34., tone(0xF2C14E), 0.4);
        }
        brush.round(x - 14., y - 14., 28., 28., 14., tone(0xFFF3D6));
        for (turn, long, wide) in [
            ((hours % 12. + minutes / 60.) / 12., 7.5, 2.4),
            (minutes / 60., 11., 1.7),
        ] {
            let mut hand = PathBuilder::stroke(px(wide));
            let angle = turn * TAU;
            hand.move_to(point(px(x), px(y)));
            hand.line_to(point(
                px(x + angle.sin() * long),
                px(y - angle.cos() * long),
            ));
            brush.path(hand, tone(0x1A1300));
        }
    }
}

/// The burst that stands still, for a sky at rest.
fn still_burst(brush: &mut Brush, [x, y]: Spot, r: f32, tint: Tint, strength: f32, seed: f32) {
    let (color, tip) = (brush.color(tint), brush.color(Tint::Ivory));
    for ray in 0..18 {
        let angle = ray as f32 / 18. * TAU + seed;
        let long = r * if ray % 2 == 1 { 0.66 } else { 0.96 };
        for dot in 1..=7 {
            let k = dot as f32 / 7.;
            let d = long * (0.18 + 0.82 * k);
            let at = [
                x + angle.cos() * d,
                y + angle.sin() * d + (d / r).powi(2) * r * 0.07,
            ];
            let color = if dot == 7 { tip } else { color };
            brush.dot(
                at,
                1. + k * 1.5,
                color.opacity(strength * (0.35 + 0.65 * k)),
            );
        }
    }
}

/// The string of lights under the menu.
/// `here`: from where to where its lights stay on, over the tab in use.
pub fn string_of_lights(
    brush: &mut Brush,
    y: f32,
    w: f32,
    clock: f32,
    pace: f32,
    reveal: f32,
    here: Option<[f32; 2]>,
) {
    let light = brush.light();
    let count = (w / 150.).round().max(3.) as usize;
    let step = w / count as f32;
    let mut wire = PathBuilder::stroke(px(1.4));
    let sag = |i: usize| 22. + (clock * 1.3 + i as f32 * 1.7).sin() * 3.5;
    for i in 0..count {
        let x = i as f32 * step;
        wire.move_to(point(px(x), px(y)));
        wire.curve_to(
            point(px(x + step), px(y)),
            point(
                px(x + step / 2. + (clock * 0.9 + i as f32).sin() * 4.),
                px(y + sag(i)),
            ),
        );
    }
    brush.path(wire, tone(if light { 0xA9A9B0 } else { 0x3F3A40 }));
    for bulb in 0..count * 6 {
        let (i, u) = (bulb / 6, 0.1 + (bulb % 6) as f32 * 0.16);
        let at = [
            (i as f32 + u) * step + (clock * 0.9 + i as f32).sin() * 2.,
            y + 2. * u * (1. - u) * sag(i) + 4.,
        ];
        let tint = [Tint::Red, Tint::Gold, Tint::Blue, Tint::Green][bulb % 4];
        let tint = if tint == Tint::Blue && !light {
            Tint::Ivory
        } else {
            tint
        };
        let color = brush.color(tint);
        let up = bulb as f32 * 0.018 < reveal;
        let run = bulb % 6 == (clock * 2.5) as usize % 6;
        let stays = here.is_some_and(|[from, to]| (from..=to).contains(&at[0]));
        if up && (stays || run && pace > 0.) {
            brush.glow(at, 13., color, if light { 0.4 } else { 0.6 });
        }
        let strength = match (up, pace > 0.) {
            (false, _) => 0.12,
            (true, false) => {
                if stays {
                    1.
                } else {
                    0.75
                }
            }
            (true, true) => {
                if run || stays {
                    1.
                } else {
                    0.5
                }
            }
        };
        brush.round(at[0] - 3., at[1] - 4., 6., 8., 3., color.opacity(strength));
    }
}

/// Lights that fly in formation and draw a figure, then another.
pub struct Drones(Vec<Vec<Spot>>);

const DRONES: usize = 110;
const FIGURE: f32 = 7.5;

impl Drones {
    /// The new year, a clock, two glasses and a bolt, with the same number of
    /// lights each.
    pub fn new(year: i32) -> Self {
        let ring = |r: f32| -> Vec<Spot> {
            (0..=40)
                .map(|i| {
                    let a = i as f32 / 40. * TAU;
                    [a.cos() * r, a.sin() * r]
                })
                .collect()
        };
        let mut clock = vec![
            ring(0.95),
            vec![[0., 0.], [0., -0.72]],
            vec![[0., 0.], [-0.24, -0.42]],
        ];
        clock.extend((0..12).map(|i| {
            let a = i as f32 / 12. * TAU;
            vec![
                [a.cos() * 0.78, a.sin() * 0.78],
                [a.cos() * 0.86, a.sin() * 0.86],
            ]
        }));
        let flute = |cx: f32, tilt: f32| -> Vec<Spot> {
            [
                [-0.17, -0.9],
                [-0.16, -0.5],
                [-0.12, -0.2],
                [0., -0.05],
                [0., 0.6],
                [-0.18, 0.66],
                [0.18, 0.66],
                [0., 0.6],
                [0., -0.05],
                [0.12, -0.2],
                [0.16, -0.5],
                [0.17, -0.9],
                [-0.17, -0.9],
            ]
            .map(|[x, y]: Spot| {
                let (sin, cos) = tilt.sin_cos();
                [cx + x * cos - y * sin, x * sin + y * cos]
            })
            .to_vec()
        };
        let flutes = vec![
            flute(-0.42, 0.3),
            flute(0.42, -0.3),
            vec![[0., -1.12], [0., -0.98]],
            vec![[-0.13, -1.08], [-0.07, -0.96]],
            vec![[0.13, -1.08], [0.07, -0.96]],
        ];
        let bolt = vec![vec![
            [0.18, -1.],
            [-0.5, 0.12],
            [-0.03, 0.12],
            [-0.18, 1.],
            [0.5, -0.12],
            [0.03, -0.12],
            [0.18, -1.],
        ]];
        let mut figures: Vec<Vec<Spot>> = [clock, flutes, bolt]
            .iter()
            .map(|lines| letters::along(lines, DRONES))
            .collect();
        let digits = year.to_string();
        let size = 2. / letters::width(&digits);
        let mut pen = -1.;
        let mut written = Vec::with_capacity(DRONES);
        for (index, which) in digits.chars().enumerate() {
            if let Some(letter) = letters::letter(which) {
                let share = DRONES / digits.len() + usize::from(index < DRONES % digits.len());
                written.extend(
                    letter
                        .points(share)
                        .iter()
                        .map(|[x, y]| [pen + x * size, (y - 0.5) * size]),
                );
                pen += (letter.width + letters::GAP) * size;
            }
        }
        figures.insert(1, written);
        Self(figures)
    }

    pub fn paint(&self, brush: &mut Brush, [x, y]: Spot, radius: f32, clock: f32) {
        let turn = (clock / FIGURE) as usize;
        let t = clock / FIGURE - turn as f32;
        let (from, to) = (
            &self.0[turn % self.0.len()],
            &self.0[(turn + 1) % self.0.len()],
        );
        let (gold, red) = (brush.color(Tint::Gold), brush.color(Tint::Red));
        let heart = brush.heart();
        for (index, (a, b)) in from.iter().zip(to).enumerate() {
            let i = index as f32;
            let m = ((t - 0.62 - i / DRONES as f32 * 0.1) / 0.26).clamp(0., 1.);
            let e = m * m * (3. - 2. * m);
            let bow = (e * PI).sin() * 0.35;
            let place = |a: f32, b: f32, way: f32| (a + (b - a) * e + bow * way) * radius;
            let at = [
                x + place(a[0], b[0], (i * 2.4).cos()) + (clock * 0.8).sin() * 5.,
                y + place(a[1], b[1], (i * 2.4).sin()) + (clock * 0.6).cos() * 6.,
            ];
            let strength = 0.78 + 0.22 * (clock * 3. + i * 0.6).sin();
            let color = if (index + turn).is_multiple_of(3) {
                red
            } else {
                gold
            };
            brush.dot(at, 3.2, color.opacity(strength));
            brush.dot(at, 1.4, heart.opacity(0.9));
        }
    }
}
