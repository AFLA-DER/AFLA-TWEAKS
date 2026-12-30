//! How the party is drawn: dots, rectangles, soft round lights and a few plain
//! shapes, all made by code.

use afla_core::party::Tint;
use afla_core::party::fireworks::{Glow, Head, Kind, Layer, Spark};
use afla_core::party::letters::Point as Spot;
use afla_core::party::signs::Mark;
use gpui_kit::*;

use crate::theme::Palette;

/// Over this many dots in a frame the tails get shorter.
const MANY_DOTS: usize = 4500;

pub struct Brush<'a> {
    pub window: &'a mut Window,
    pub p: Palette,
}

pub fn tone(hex: u32) -> Hsla {
    rgb(hex).into()
}

impl Brush<'_> {
    pub fn light(&self) -> bool {
        !self.p.is_dark
    }

    /// Draws all of a group at one height: much lighter than each on its own.
    /// In a group the lights come first, then the rectangles, then the paths.
    pub fn layer(&mut self, draw: impl FnOnce(&mut Brush)) {
        let p = self.p;
        self.window
            .paint_layer(|window| draw(&mut Brush { window, p }));
    }

    pub fn color(&self, tint: Tint) -> Hsla {
        let [dark, light] = match tint {
            Tint::Red => [0xFF0033, 0xD0002A],
            Tint::Gold => [0xF2C14E, 0xA97400],
            Tint::Ivory => [0xFFF3D6, 0x7A5200],
            Tint::Green => [0x00E070, 0x008A43],
            Tint::Blue => [0x4F7BFF, 0x2952E3],
            Tint::Smoke => [0xADADB2, 0x545459],
        };
        tone(if self.light() { light } else { dark })
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: impl Into<Background>) {
        self.window
            .paint_quad(fill(bounds(point(px(x), px(y)), size(px(w), px(h))), color));
    }

    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: impl Into<Background>) {
        self.window.paint_quad(quad(
            bounds(point(px(x), px(y)), size(px(w), px(h))),
            px(r),
            color,
            px(0.),
            transparent_black(),
            BorderStyle::default(),
        ));
    }

    pub fn dot(&mut self, [x, y]: Spot, side: f32, color: Hsla) {
        let half = side / 2.;
        if side < 3. {
            self.rect(x - half, y - half, side, side, color);
        } else {
            self.round(x - half, y - half, side, side, half, color);
        }
    }

    /// A soft round light: the shadow of a circle.
    pub fn glow(&mut self, [x, y]: Spot, radius: f32, color: Hsla, strength: f32) {
        if strength < 0.01 {
            return;
        }
        let side = radius * 0.7;
        self.window.paint_drop_shadows(
            bounds(
                point(px(x - side / 2.), px(y - side / 2.)),
                size(px(side), px(side)),
            ),
            Corners::all(px(side / 2.)),
            &[BoxShadow {
                color: color.opacity(strength.min(1.)),
                offset: point(px(0.), px(0.)),
                blur_radius: px(radius * 0.24),
                spread_radius: px(0.),
                inset: false,
            }],
        );
    }

    pub fn path(&mut self, builder: PathBuilder, color: impl Into<Background>) {
        if let Ok(path) = builder.build() {
            self.window.paint_path(path, color);
        }
    }

    pub fn polygon(&mut self, corners: &[Spot], color: impl Into<Background>) {
        let mut builder = PathBuilder::fill();
        let corners: Vec<Point<Pixels>> =
            corners.iter().map(|[x, y]| point(px(*x), px(*y))).collect();
        builder.add_polygon(&corners, true);
        self.path(builder, color);
    }

    pub fn lights(&mut self, glows: &[Glow], heads: &[Head], layer: Layer) {
        let soft = if self.light() { 0.45 } else { 1. };
        for glow in glows.iter().filter(|glow| glow.layer == layer) {
            let opens = 0.6 + 0.4 * (1. - (1. - glow.age / glow.life).powi(3));
            let color = self.color(glow.tint);
            self.glow(glow.at, glow.radius * opens, color, glow.now() * soft);
        }
        for head in heads.iter().filter(|head| head.layer == layer) {
            let color = self.color(head.tint);
            self.glow(head.at, 15., color, 0.8);
            let heart = self.heart();
            self.dot(head.at, 3.4, heart);
        }
    }

    /// The white-hot middle of a spark.
    pub fn heart(&self) -> Hsla {
        tone(if self.light() { 0xFFFFFF } else { 0xFFF3D6 })
    }

    pub fn sparks(&mut self, sparks: &[Spark], layer: Layer) {
        let dots: usize = sparks.iter().map(|spark| usize::from(spark.trail)).sum();
        for spark in sparks.iter().filter(|spark| spark.layer == layer) {
            let strength = spark.strength();
            if strength < 0.02 {
                continue;
            }
            let color = self.color(spark.tint);
            let [x, y] = spark.at;
            match spark.kind {
                Kind::Smoke => {
                    let side = spark.size * 2. * (1. + spark.age / spark.life);
                    self.dot(spark.at, side, color.opacity(strength));
                }
                Kind::Paper => self.paper(spark.at, spark.size, spark.turn, color, strength),
                Kind::Spark | Kind::Twinkle => {
                    let trail = if dots > MANY_DOTS {
                        spark.trail.div_ceil(2)
                    } else {
                        spark.trail
                    };
                    for index in 0..trail {
                        let back = f32::from(index) * spark.tail;
                        let share = f32::from(index) / f32::from(trail);
                        let side = spark.size * (1. - f32::from(index) / f32::from(trail + 1));
                        self.dot(
                            [x - spark.speed[0] * back, y - spark.speed[1] * back],
                            side,
                            color.opacity(strength * (1. - share)),
                        );
                    }
                }
            }
        }
    }

    /// A piece of paper seen from a side that changes as it turns.
    pub fn paper(&mut self, [x, y]: Spot, side: f32, turn: f32, color: Hsla, strength: f32) {
        let wide = (side * 2. * turn.cos().abs()).max(1.2);
        let high = (side * 1.7 * (turn * 1.7).sin().abs()).max(1.2);
        self.rect(
            x - wide / 2.,
            y - high / 2.,
            wide,
            high,
            color.opacity(strength),
        );
    }

    pub fn marks(&mut self, marks: &[Mark]) {
        let heart = self.heart();
        let soft = if self.light() { 0.5 } else { 1. };
        for mark in marks {
            let color = self.color(mark.tint);
            self.glow(
                mark.at,
                mark.radius * 3.4,
                color,
                mark.strength * mark.halo * soft,
            );
        }
        for mark in marks {
            let color = self.color(mark.tint).opacity(mark.strength);
            self.dot(mark.at, mark.radius * 2., color);
            self.dot(mark.at, mark.radius * 0.9, heart.opacity(mark.strength));
        }
    }
}
