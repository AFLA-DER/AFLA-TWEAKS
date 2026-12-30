//! The fireworks: sparks that fall and fade, rockets that open, the light of
//! what bursts. All of it stops by itself, and there is never more than
//! [`MAX_SPARKS`]. Positions in pixels, times in seconds.

use std::f32::consts::TAU;

use super::Tint;
use super::letters::Point;

pub const MAX_SPARKS: usize = 1200;
/// Of these, the background takes at most this many: what the user does always
/// has some left.
pub const MAX_AMBIENT: usize = 520;
/// Flashes a second, whatever is in the sky (WCAG 2.3.1): the light of what
/// bursts after them is slow and faint.
pub const MAX_FLASHES: usize = 3;

/// Numbers by chance, the same again from the same seed.
#[derive(Clone, Debug)]
pub struct Chance(u32);

impl Chance {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    /// From 0 to 1, 1 left out (mulberry32).
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) >> 8) as f32 / 16_777_216.
    }

    /// Around zero, up to `width` on each side.
    pub fn around(&mut self, width: f32) -> f32 {
        (self.next() * 2. - 1.) * width
    }

    pub fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.next()
    }

    pub fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[(self.next() * all.len() as f32) as usize]
    }
}

/// Behind the pages, or over them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Sky,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A dot and the smaller ones where it was.
    Spark,
    /// The same, twinkling near its end.
    Twinkle,
    /// A piece of paper that turns as it falls.
    Paper,
    Smoke,
}

#[derive(Clone, Debug)]
pub struct Spark {
    pub layer: Layer,
    pub kind: Kind,
    pub at: Point,
    pub speed: Point,
    /// How much it falls (pixels a second, each second).
    pub pull: f32,
    /// How much the air slows it.
    pub drag: f32,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    /// The dots of its tail, and the seconds from one to the next.
    pub trail: u8,
    pub tail: f32,
    pub tint: Tint,
    pub ambient: bool,
    pub turn: f32,
    pub spin: f32,
    /// Then it breaks in four.
    pub breaks: Option<f32>,
}

impl Spark {
    pub fn new(layer: Layer, at: Point, speed: Point, tint: Tint) -> Self {
        Self {
            layer,
            kind: Kind::Spark,
            at,
            speed,
            pull: 0.,
            drag: 0.,
            age: 0.,
            life: 1.,
            size: 2.4,
            trail: 3,
            tail: 0.02,
            tint,
            ambient: false,
            turn: 0.,
            spin: 0.,
            breaks: None,
        }
    }

    /// How bright it is now, 0-1.
    pub fn strength(&self) -> f32 {
        let t = self.age / self.life;
        match self.kind {
            Kind::Smoke => 0.28 * (1. - t),
            Kind::Paper => ((1. - t) * 3.).min(1.),
            Kind::Spark | Kind::Twinkle => {
                let fades = if t < 0.55 { 1. } else { 1. - (t - 0.55) / 0.45 };
                let twinkle = if self.kind == Kind::Twinkle && t > 0.35 {
                    0.45 + 0.55 * (self.age * 7.7 + self.turn).sin()
                } else {
                    1.
                };
                (fades * twinkle).max(0.)
            }
        }
    }
}

/// A round light that goes away.
#[derive(Clone, Debug)]
pub struct Glow {
    pub layer: Layer,
    pub at: Point,
    pub tint: Tint,
    pub age: f32,
    pub life: f32,
    pub radius: f32,
    pub strength: f32,
}

impl Glow {
    pub fn new(layer: Layer, at: Point, tint: Tint, life: f32, radius: f32, strength: f32) -> Self {
        Self {
            layer,
            at,
            tint,
            age: 0.,
            life,
            radius,
            strength,
        }
    }

    pub fn now(&self) -> f32 {
        self.strength * (1. - self.age / self.life).max(0.)
    }
}

/// The shapes a rocket opens in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Peony,
    Ring,
    Willow,
    Palm,
    Cross,
    Saturn,
    Double,
    Twinkling,
    Heart,
}

impl Shape {
    pub const ALL: [Self; 9] = [
        Self::Peony,
        Self::Ring,
        Self::Willow,
        Self::Palm,
        Self::Cross,
        Self::Saturn,
        Self::Double,
        Self::Twinkling,
        Self::Heart,
    ];
}

/// How a rocket opens; what is not said is left to chance.
#[derive(Clone, Copy, Debug)]
pub struct Shell {
    pub shape: Option<Shape>,
    pub tint: Option<Tint>,
    pub power: f32,
    pub ambient: bool,
}

impl Shell {
    pub fn of(power: f32) -> Self {
        Self {
            shape: None,
            tint: None,
            power,
            ambient: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rocket {
    pub layer: Layer,
    pub from: Point,
    pub to: Point,
    pub tint: Tint,
    /// It carries a light of its own, as those that go up to a word.
    pub bright: bool,
    pub opens: Option<Shell>,
}

/// A small burst: switches, buttons, the end of a job.
#[derive(Clone, Copy, Debug)]
pub struct Pop {
    pub count: usize,
    pub speed: f32,
    pub life: f32,
    pub tints: [Tint; 2],
}

impl Default for Pop {
    fn default() -> Self {
        Self {
            count: 26,
            speed: 165.,
            life: 0.65,
            tints: [Tint::Red, Tint::Gold],
        }
    }
}

#[derive(Clone, Debug)]
enum Act {
    Rocket(Rocket),
    Pop(Layer, Point, Pop),
    Paper(Point, usize, f32),
    /// Sparks spat from a point that goes along a line: a fuse that burns.
    Fuse(Vec<Point>),
    /// Two lights that run along the edge of a box, from the middle of its top.
    Edge {
        corner: Point,
        size: Point,
    },
    /// Paper that keeps falling from the top, this wide.
    Rain(f32),
}

#[derive(Clone, Debug)]
struct Timed {
    start: f64,
    length: f32,
    act: Act,
}

/// The light at the head of what is going up or around.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub layer: Layer,
    pub at: Point,
    pub tint: Tint,
}

/// Everything in the air now.
pub struct Fireworks {
    pub sparks: Vec<Spark>,
    pub glows: Vec<Glow>,
    pub heads: Vec<Head>,
    pub chance: Chance,
    /// The user turned the flashes off: only sparks.
    pub no_flashes: bool,
    acts: Vec<Timed>,
    ambient: usize,
    now: f64,
    flashes: Vec<f64>,
}

fn ease_up(t: f32) -> f32 {
    1. - (1. - t).powi(2)
}

impl Fireworks {
    pub fn new(seed: u32) -> Self {
        Self {
            sparks: Vec::new(),
            glows: Vec::new(),
            heads: Vec::new(),
            chance: Chance::new(seed),
            no_flashes: false,
            acts: Vec::new(),
            ambient: 0,
            now: 0.,
            flashes: Vec::new(),
        }
    }

    /// Nothing left to draw.
    pub fn quiet(&self) -> bool {
        self.sparks.is_empty() && self.glows.is_empty() && self.acts.is_empty()
    }

    pub fn clear(&mut self) {
        self.sparks.clear();
        self.glows.clear();
        self.heads.clear();
        self.acts.clear();
        self.ambient = 0;
    }

    pub fn add(&mut self, spark: Spark) {
        if self.sparks.len() >= MAX_SPARKS || (spark.ambient && self.ambient >= MAX_AMBIENT) {
            return;
        }
        self.ambient += usize::from(spark.ambient);
        self.sparks.push(spark);
    }

    /// The light of something that bursts, its main glow first.
    pub fn flash(&mut self, glows: &[Glow]) {
        if self.no_flashes {
            return;
        }
        self.flashes.retain(|then| self.now - then < 1.);
        if self.flashes.len() < MAX_FLASHES {
            self.flashes.push(self.now);
            self.glows.extend_from_slice(glows);
        } else if let Some(main) = glows.first() {
            let mut faint = main.clone();
            faint.strength *= 0.3;
            faint.life += 0.6;
            self.glows.push(faint);
        }
    }

    fn plan(&mut self, delay: f32, length: f32, act: Act) {
        self.acts.push(Timed {
            start: self.now + f64::from(delay),
            length,
            act,
        });
    }

    pub fn rocket(&mut self, delay: f32, length: f32, rocket: Rocket) {
        self.plan(delay, length, Act::Rocket(rocket));
    }

    pub fn pop(&mut self, delay: f32, layer: Layer, at: Point, pop: Pop) {
        self.plan(delay, 0., Act::Pop(layer, at, pop));
    }

    /// Pieces of paper thrown up from a point.
    pub fn paper(&mut self, delay: f32, at: Point, count: usize, up: f32) {
        self.plan(delay, 0., Act::Paper(at, count, up));
    }

    pub fn fuse_after(&mut self, delay: f32, line: Vec<Point>, length: f32) {
        self.plan(delay, length, Act::Fuse(line));
    }

    pub fn edge(&mut self, corner: Point, size: Point, length: f32) {
        self.plan(0., length, Act::Edge { corner, size });
    }

    pub fn rain(&mut self, delay: f32, length: f32, wide: f32) {
        self.plan(delay, length, Act::Rain(wide));
    }

    /// A few short sparks from a point, as from a fuse.
    pub fn spit(&mut self, layer: Layer, at: Point, count: usize, life: f32) {
        for index in 0..count {
            let (angle, speed) = (self.chance.next() * TAU, self.chance.between(40., 140.));
            let tint = [Tint::Gold, Tint::Ivory][index % 2];
            let mut spark = Spark::new(
                layer,
                at,
                [angle.cos() * speed, angle.sin() * speed - 20.],
                tint,
            );
            spark.pull = 150.;
            spark.life = life * self.chance.between(1., 2.);
            spark.size = 1.8;
            spark.tail = 0.014;
            self.add(spark);
        }
    }

    pub fn smoke(&mut self, at: Point, count: usize) {
        for _ in 0..count {
            let mut puff = Spark::new(
                Layer::Over,
                [at[0] + self.chance.around(4.), at[1]],
                [self.chance.around(7.), -self.chance.between(26., 42.)],
                Tint::Smoke,
            );
            puff.kind = Kind::Smoke;
            puff.life = self.chance.between(0.6, 1.);
            puff.size = 3.6;
            self.add(puff);
        }
    }

    fn scatter(&mut self, at: Point, count: usize, up: f32) {
        for index in 0..count {
            let speed = [
                self.chance.around(190.),
                -up * self.chance.between(0.45, 1.05),
            ];
            let mut paper = Spark::new(Layer::Over, at, speed, Tint::BRIGHT[index % 5]);
            paper.kind = Kind::Paper;
            paper.pull = 420.;
            paper.drag = 1.5;
            paper.life = self.chance.between(1.1, 1.8);
            paper.size = 3.4;
            paper.turn = self.chance.next() * 6.;
            paper.spin = self.chance.around(6.);
            self.add(paper);
        }
    }

    fn burst(&mut self, layer: Layer, at: Point, pop: Pop) {
        self.flash(&[Glow::new(layer, at, pop.tints[0], 0.4, 60., 0.45)]);
        for index in 0..pop.count {
            let angle = index as f32 / pop.count as f32 * TAU + self.chance.next() * 0.15;
            let speed = pop.speed * (0.2 + 0.8 * self.chance.next().sqrt());
            let mut spark = Spark::new(
                layer,
                at,
                [angle.cos() * speed, angle.sin() * speed],
                pop.tints[index % 2],
            );
            spark.pull = 110.;
            spark.drag = 1.9;
            spark.life = pop.life * self.chance.between(0.7, 1.);
            spark.size = 2.3;
            spark.trail = 4;
            self.add(spark);
        }
    }

    /// A rocket opens here.
    pub fn open(&mut self, layer: Layer, at: Point, shell: Shell) {
        let shape = shell.shape.unwrap_or_else(|| self.chance.pick(&Shape::ALL));
        let mut tint = shell
            .tint
            .unwrap_or_else(|| self.chance.pick(&Tint::BRIGHT));
        let mut second = self.chance.pick(&Tint::BRIGHT);
        if second == tint {
            second = if tint == Tint::Gold {
                Tint::Ivory
            } else {
                Tint::Gold
            };
        }
        if matches!(shape, Shape::Willow | Shape::Palm) {
            tint = Tint::Gold;
        }
        let power = shell.power;
        self.flash(&[
            Glow::new(layer, at, tint, 1.1, 260. * power, 0.46),
            Glow::new(layer, at, Tint::Ivory, 0.28, 90. * power, 0.9),
        ]);
        let mut out: Vec<Spark> = Vec::with_capacity(90);
        let mut push = |chance: &mut Chance, angle: f32, speed: f32| {
            let mut spark = Spark::new(
                layer,
                at,
                [angle.cos() * speed * power, angle.sin() * speed * power],
                tint,
            );
            spark.ambient = shell.ambient;
            spark.pull = 72.;
            spark.drag = 1.65;
            spark.life = chance.between(1.3, 1.8);
            spark.size = 3.1;
            spark.tail = 0.017;
            spark.trail = 6;
            out.push(spark);
            out.len() - 1
        };
        // Changes made to the sparks after they are all thrown.
        let chance = &mut self.chance;
        let circle = |count: usize| (0..count).map(move |i| (i, i as f32 / count as f32 * TAU));
        match shape {
            Shape::Peony => {
                for (_, angle) in circle(84) {
                    let speed = 268. * (0.15 + 0.85 * chance.next().sqrt());
                    let lean = chance.next() * 0.12;
                    push(chance, angle + lean, speed);
                }
                for spark in out.iter_mut().step_by(5) {
                    spark.tint = Tint::Ivory;
                }
            }
            Shape::Ring => {
                for (_, angle) in circle(56) {
                    push(chance, angle, 265.);
                }
                for (_, angle) in circle(18) {
                    let speed = chance.between(20., 100.);
                    push(chance, angle, speed);
                }
                for spark in &mut out[56..] {
                    spark.tint = Tint::Ivory;
                    spark.kind = Kind::Twinkle;
                }
            }
            Shape::Willow => {
                for (_, angle) in circle(68) {
                    let (lean, speed) = (chance.next() * 0.1, chance.between(120., 295.));
                    push(chance, angle + lean, speed);
                }
                for spark in &mut out {
                    spark.pull = 105.;
                    spark.drag = 1.45;
                    spark.life = chance.between(2.1, 2.9);
                    spark.tail = 0.034;
                    spark.trail = 9;
                    spark.size = 2.6;
                }
            }
            Shape::Palm => {
                for (_, angle) in circle(9) {
                    for step in 0..7 {
                        push(chance, angle, 120. + step as f32 * 24.);
                    }
                }
                for (index, spark) in out.iter_mut().enumerate() {
                    let tip = index % 7 == 6;
                    spark.pull = 110.;
                    spark.life = 1.4 + (index % 7) as f32 * 0.05;
                    spark.trail = 5;
                    spark.tail = 0.03;
                    spark.size = if tip { 3.6 } else { 2.5 };
                    if tip {
                        spark.tint = second;
                    }
                }
            }
            Shape::Cross => {
                for (_, angle) in circle(14) {
                    push(chance, angle, 210.);
                }
                for (index, spark) in out.iter_mut().enumerate() {
                    spark.breaks = Some(0.42);
                    spark.turn = index as f32 / 14. * TAU;
                }
            }
            Shape::Saturn => {
                for (_, angle) in circle(34) {
                    let speed = 40. + 100. * chance.next().sqrt();
                    push(chance, angle, speed);
                }
                for (_, angle) in circle(34) {
                    let (x, y) = (angle.cos() * 270., angle.sin() * 78.);
                    push(
                        chance,
                        (y * 0.95 + x * 0.3).atan2(x * 0.95 - y * 0.3),
                        x.hypot(y),
                    );
                }
                for spark in &mut out[34..] {
                    spark.tint = second;
                }
            }
            Shape::Double => {
                for (count, speed) in [(46, 262.), (30, 140.), (12, 60.)] {
                    for (_, angle) in circle(count) {
                        push(chance, angle, speed);
                    }
                }
                for (index, spark) in out.iter_mut().enumerate().skip(46) {
                    spark.tint = if index < 76 { second } else { Tint::Ivory };
                }
            }
            Shape::Twinkling => {
                for (_, angle) in circle(70) {
                    let speed = 262. * chance.next().sqrt();
                    push(chance, angle, speed);
                }
                for (index, spark) in out.iter_mut().enumerate() {
                    spark.kind = Kind::Twinkle;
                    spark.life = chance.between(1.7, 2.1);
                    spark.turn = chance.next() * 6.;
                    if index % 3 == 0 {
                        spark.tint = Tint::Ivory;
                    }
                }
            }
            Shape::Heart => {
                for (_, a) in circle(44) {
                    let x = 16. * a.sin().powi(3);
                    let y = -(13. * a.cos()
                        - 5. * (2. * a).cos()
                        - 2. * (3. * a).cos()
                        - (4. * a).cos());
                    push(chance, y.atan2(x), x.hypot(y) * 13.);
                }
                for spark in &mut out {
                    spark.tint = Tint::Red;
                    spark.pull = 45.;
                }
            }
        }
        for spark in out {
            self.add(spark);
        }
    }

    /// Everything goes on by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        self.now += f64::from(dt);
        self.glows.retain_mut(|glow| {
            glow.age += dt;
            glow.age < glow.life
        });
        self.heads.clear();
        for timed in std::mem::take(&mut self.acts) {
            let gone = (self.now - timed.start) as f32;
            if gone < 0. {
                self.acts.push(timed);
                continue;
            }
            let t = if timed.length > 0. {
                (gone / timed.length).min(1.)
            } else {
                1.
            };
            self.act(&timed.act, t);
            if t < 1. {
                self.acts.push(timed);
            }
        }
        self.ambient = 0;
        for mut spark in std::mem::take(&mut self.sparks) {
            spark.age += dt;
            if spark.age >= spark.life {
                continue;
            }
            let drag = (-spark.drag * dt).exp();
            spark.speed = [
                spark.speed[0] * drag,
                spark.speed[1] * drag + spark.pull * dt,
            ];
            spark.at[0] += spark.speed[0] * dt;
            spark.at[1] += spark.speed[1] * dt;
            spark.turn += spark.spin * dt;
            if spark.breaks.is_some_and(|then| spark.age > then) {
                for index in 0..4 {
                    let angle = spark.turn + index as f32 * TAU / 4.;
                    let mut piece = Spark::new(
                        spark.layer,
                        spark.at,
                        [
                            spark.speed[0] * 0.3 + angle.cos() * 105.,
                            spark.speed[1] * 0.3 + angle.sin() * 105.,
                        ],
                        Tint::Ivory,
                    );
                    piece.ambient = spark.ambient;
                    piece.pull = 60.;
                    piece.drag = 1.8;
                    piece.life = 0.75;
                    piece.size = 2.2;
                    self.add(piece);
                }
                continue;
            }
            self.ambient += usize::from(spark.ambient);
            self.sparks.push(spark);
        }
        // What the acts and the pieces added on top of those still flying.
        self.sparks.truncate(MAX_SPARKS);
    }

    fn act(&mut self, act: &Act, t: f32) {
        match act {
            Act::Rocket(rocket) => self.climb(rocket, t),
            Act::Pop(layer, at, pop) => self.burst(*layer, *at, *pop),
            Act::Paper(at, count, up) => self.scatter(*at, *count, *up),
            Act::Fuse(line) => {
                // From its free end to what it lights.
                let last = line.len().saturating_sub(1);
                let at = line[((1. - t) * last as f32).round() as usize];
                self.spit(Layer::Over, at, 3, 0.16);
            }
            Act::Edge { corner, size } => {
                let around = 2. * (size[0] + size[1]);
                let gone = (1. - (1. - t).powi(3)) * around / 2.;
                for way in [1., -1.] {
                    let at = on_edge(*corner, *size, size[0] / 2. + way * gone);
                    self.heads.push(Head {
                        layer: Layer::Over,
                        at,
                        tint: Tint::Gold,
                    });
                    self.spit(Layer::Over, at, 2, 0.2);
                }
            }
            Act::Rain(wide) => {
                if self.chance.next() < 0.45 {
                    let at = [self.chance.next() * wide, -10.];
                    let speed = [self.chance.around(30.), self.chance.between(90., 150.)];
                    let tint = self.chance.pick(&Tint::BRIGHT);
                    let mut paper = Spark::new(Layer::Over, at, speed, tint);
                    paper.kind = Kind::Paper;
                    paper.pull = 26.;
                    paper.drag = 0.4;
                    paper.life = 5.;
                    paper.size = 4.;
                    paper.turn = self.chance.next() * 6.;
                    paper.spin = self.chance.around(3.5);
                    self.add(paper);
                }
            }
        }
    }

    fn climb(&mut self, rocket: &Rocket, t: f32) {
        let up = ease_up(t);
        let at = [
            rocket.from[0] + (rocket.to[0] - rocket.from[0]) * up + (t * 25.).sin() * 1.5,
            rocket.from[1] + (rocket.to[1] - rocket.from[1]) * up,
        ];
        if rocket.bright {
            self.heads.push(Head {
                layer: rocket.layer,
                at,
                tint: rocket.tint,
            });
        }
        let ambient = rocket.opens.is_some_and(|shell| shell.ambient);
        for tint in [
            Tint::Ivory,
            if rocket.bright {
                rocket.tint
            } else {
                Tint::Gold
            },
        ] {
            let speed = [self.chance.around(8.), self.chance.between(40., 90.)];
            let mut spark = Spark::new(rocket.layer, at, speed, tint);
            spark.ambient = ambient;
            spark.life = 0.4;
            spark.trail = 1;
            self.add(spark);
        }
        if t >= 1.
            && let Some(shell) = rocket.opens
        {
            self.open(rocket.layer, rocket.to, shell);
        }
    }
}

/// The point this far along the edge of a box, from its top left corner.
fn on_edge(corner: Point, [wide, high]: Point, along: f32) -> Point {
    let [x, y] = corner;
    let mut left = along.rem_euclid(2. * (wide + high));
    if left < wide {
        return [x + left, y];
    }
    left -= wide;
    if left < high {
        return [x + wide, y + left];
    }
    left -= high;
    if left < wide {
        return [x + wide - left, y + high];
    }
    [x, y + high - (left - wide)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;

    fn run(show: &mut Fireworks, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            show.step(DT);
        }
    }

    #[test]
    fn everything_ends_by_itself() {
        for shape in Shape::ALL {
            let mut show = Fireworks::new(7);
            show.rocket(
                0.2,
                0.6,
                Rocket {
                    layer: Layer::Sky,
                    from: [100., 600.],
                    to: [120., 200.],
                    tint: Tint::Blue,
                    bright: true,
                    opens: Some(Shell {
                        shape: Some(shape),
                        ..Shell::of(1.)
                    }),
                },
            );
            run(&mut show, 0.9);
            assert!(show.sparks.len() > 10, "{shape:?} opens");
            run(&mut show, 4.);
            assert!(show.quiet(), "{shape:?} ends");
        }
    }

    #[test]
    fn a_rocket_opens_above_where_it_left_and_not_before() {
        let mut show = Fireworks::new(1);
        show.rocket(
            0.,
            0.5,
            Rocket {
                layer: Layer::Over,
                from: [300., 500.],
                to: [310., 290.],
                tint: Tint::Red,
                bright: true,
                opens: Some(Shell::of(0.6)),
            },
        );
        show.step(0.1);
        let early = show.heads[0].at[1];
        assert!(early < 500. && show.glows.is_empty());
        show.step(0.2);
        assert!(show.heads[0].at[1] < early, "it goes up");
        run(&mut show, 0.25);
        assert!(show.glows.iter().all(|glow| glow.at == [310., 290.]));
        assert!(!show.glows.is_empty());
    }

    #[test]
    fn there_is_a_limit_to_the_sparks_and_the_background_leaves_room() {
        let mut show = Fireworks::new(3);
        for _ in 0..40 {
            show.open(
                Layer::Sky,
                [0., 0.],
                Shell {
                    ambient: true,
                    ..Shell::of(1.)
                },
            );
        }
        assert!(show.sparks.len() <= MAX_AMBIENT);
        for _ in 0..40 {
            show.open(Layer::Over, [0., 0.], Shell::of(1.));
        }
        assert_eq!(show.sparks.len(), MAX_SPARKS);
        run(&mut show, 0.5);
        assert!(show.sparks.len() <= MAX_SPARKS);
    }

    /// WCAG 2.3.1: at most three flashes in any second.
    #[test]
    fn at_most_three_flashes_in_any_second() {
        let mut show = Fireworks::new(5);
        let mut bright = Vec::new();
        for frame in 0..240 {
            let before = show.glows.len();
            show.open(Layer::Sky, [0., 0.], Shell::of(1.));
            // A true flash has its white heart too.
            if show.glows.len() == before + 2 {
                bright.push(frame as f32 * DT);
            }
            show.step(DT);
        }
        assert!(bright.len() >= 9);
        for (index, start) in bright.iter().enumerate() {
            let within = bright[index..]
                .iter()
                .filter(|then| *then - start < 0.98)
                .count();
            assert!(within <= MAX_FLASHES, "{within} flashes from {start}");
        }
    }

    #[test]
    fn without_flashes_only_the_sparks_stay() {
        let mut show = Fireworks::new(5);
        show.no_flashes = true;
        show.open(Layer::Sky, [0., 0.], Shell::of(1.));
        show.pop(0., Layer::Over, [0., 0.], Pop::default());
        show.step(DT);
        assert!(show.glows.is_empty() && show.sparks.len() > 40);
    }

    #[test]
    fn the_lights_run_all_around_a_box() {
        let (corner, size) = ([10., 20.], [100., 50.]);
        assert_eq!(on_edge(corner, size, 50.), [60., 20.]);
        assert_eq!(on_edge(corner, size, 125.), [110., 45.]);
        assert_eq!(on_edge(corner, size, 200.), [60., 70.]);
        assert_eq!(on_edge(corner, size, -25.), [10., 45.]);
    }
}
