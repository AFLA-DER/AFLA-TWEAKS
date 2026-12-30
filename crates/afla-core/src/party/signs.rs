//! Words written by the fireworks. The sparks of a letter leave from one
//! burst, find their place on its line, twinkle, and fall. The countdown's
//! digits are sparks that move into the next digit.

use std::f32::consts::TAU;

use super::Tint;
use super::fireworks::{Chance, Fireworks, Glow, Layer, Rocket, Spark};
use super::letters::{self, GAP, Point, SPACE};

/// How much may move (Settings › Appearance › Animations).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    All,
    /// Fades only.
    Fades,
    Nothing,
}

/// One spark of a word, to draw now.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub at: Point,
    pub radius: f32,
    pub tint: Tint,
    pub strength: f32,
    /// How strong the light around it is.
    pub halo: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Its sparks fall one by one.
    Fall,
    /// They burst away together, for the number that follows.
    Burst,
}

/// How long a word that swings takes to go up and down once (seconds).
pub const BEAT: f32 = 0.9;

/// How a word comes and goes; times in seconds.
#[derive(Clone, Debug)]
pub struct Style {
    pub tints: Vec<Tint>,
    pub wait: f32,
    /// From a letter to the next.
    pub gap: f32,
    pub pace: f32,
    pub hold: f32,
    pub leave: Leave,
    /// Each letter goes up with a rocket of its own, from this height.
    pub rockets_from: Option<f32>,
    /// The distance between two sparks (pixels).
    pub step: f32,
}

struct Dot {
    /// Its place in the word, and the middle of its letter.
    place: Point,
    middle: f32,
    letter: usize,
    tint: Tint,
    angle: f32,
    far: f32,
    phase: f32,
    gone: bool,
}

pub struct Sign {
    dots: Vec<Dot>,
    at: Point,
    size: f32,
    style: Style,
    letters: usize,
    age: f32,
    /// Where it goes, all together, one place after the other: from when, for
    /// how long, where, how big.
    pub moves_to: Vec<(f32, f32, Point, f32)>,
    /// It goes up and down, once each [`BEAT`]: from when, how many times and
    /// how far (below zero it starts upwards).
    pub swings: Option<(f32, u8, f32)>,
    /// It leaves now.
    pub stop: bool,
}

fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

impl Sign {
    /// `text` as [`letters::written`] gives it, around `at`, `size` the height
    /// of a capital.
    pub fn new(text: &str, at: Point, size: f32, style: Style, show: &mut Fireworks) -> Self {
        let mut pen = -letters::width(text) / 2.;
        let mut dots = Vec::new();
        let mut count = 0;
        for which in text.chars() {
            let Some(letter) = letters::letter(which) else {
                pen += SPACE + GAP;
                continue;
            };
            let tint = style.tints[count % style.tints.len()];
            let middle = pen + letter.width / 2.;
            let many = (letter.length * size / style.step).round().max(6.) as usize;
            for [x, y] in letter.points(many) {
                dots.push(Dot {
                    place: [pen + x, y - 0.5],
                    middle,
                    letter: count,
                    tint,
                    angle: show.chance.next() * TAU,
                    far: show.chance.between(0.35, 1.1),
                    phase: show.chance.next() * 9.,
                    gone: false,
                });
            }
            let opens = style.wait + count as f32 * style.gap;
            let here = [at[0] + middle * size, at[1]];
            if let Some(ground) = style.rockets_from {
                let up = 0.56_f32.min(opens.max(0.12));
                let from = [here[0] + show.chance.around(30.), ground];
                show.rocket(
                    opens - up,
                    up,
                    Rocket {
                        layer: Layer::Over,
                        from,
                        to: here,
                        tint,
                        bright: true,
                        opens: None,
                    },
                );
            }
            pen += letter.width + GAP;
            count += 1;
        }
        Self {
            dots,
            at,
            size,
            style,
            letters: count,
            age: 0.,
            moves_to: Vec::new(),
            swings: None,
            stop: false,
        }
    }

    pub fn over(&self) -> bool {
        self.dots.iter().all(|dot| dot.gone)
    }

    /// The word goes on by `dt` seconds; `marks` gets what to draw.
    pub fn step(&mut self, dt: f32, moves: Moves, show: &mut Fireworks, marks: &mut Vec<Mark>) {
        let before = self.age;
        self.age += dt;
        let style = &self.style;
        let radius = (style.step * 0.33).max(1.6);
        let end = if self.stop {
            0.
        } else {
            style.wait + self.letters as f32 * style.gap + style.hold
        };
        let (mut at, mut size) = (self.at, self.size);
        if let Some((from, times, far)) = self.swings
            && moves == Moves::All
        {
            let long = f32::from(times) * BEAT;
            let gone = (self.age - from).clamp(0., long);
            // It starts and ends softly.
            let soft = (gone.min(long - gone) / 0.3).min(1.);
            at[1] += far * soft * (gone / BEAT * TAU).sin();
        }
        for &(from, long, there, big) in &self.moves_to {
            let e = match moves {
                Moves::All => smooth(((self.age - from) / long).clamp(0., 1.)),
                _ => f32::from(self.age >= from),
            };
            at = [
                at[0] + (there[0] - at[0]) * e,
                at[1] + (there[1] - at[1]) * e,
            ];
            size += (big - size) * e;
        }
        let mut lit = None;
        for dot in self.dots.iter_mut().filter(|dot| !dot.gone) {
            let opens = style.wait + dot.letter as f32 * style.gap;
            let gone = self.age - opens;
            if gone < 0. {
                if self.stop {
                    dot.gone = true;
                }
                continue;
            }
            let middle = [at[0] + dot.middle * size, at[1]];
            let place = [at[0] + dot.place[0] * size, at[1] + dot.place[1] * size];
            if moves != Moves::All {
                dot.gone = self.age > end;
                if !dot.gone {
                    marks.push(Mark {
                        at: place,
                        radius,
                        tint: dot.tint,
                        strength: if moves == Moves::Fades {
                            (gone / 0.2).min(1.)
                        } else {
                            1.
                        },
                        halo: 0.5,
                    });
                }
                continue;
            }
            // Its letter opens now: the light of the burst, once.
            if before < opens && lit != Some(dot.letter) {
                lit = Some(dot.letter);
                show.flash(&[Glow::new(
                    Layer::Over,
                    middle,
                    dot.tint,
                    0.45,
                    size * 1.1,
                    0.42,
                )]);
            }
            let quick = gone * style.pace;
            let far = size * 0.95 * dot.far * (1. - (-quick * 6.).exp());
            let e = 1. - (1. - ((quick - 0.12) / 0.55).clamp(0., 1.)).powi(3);
            let thrown = [
                middle[0] + dot.angle.cos() * far,
                middle[1] + dot.angle.sin() * far + quick * quick * 26.,
            ];
            let now = [
                thrown[0] + (place[0] - thrown[0]) * e,
                thrown[1] + (place[1] - thrown[1]) * e,
            ];
            let late = match style.leave {
                Leave::Burst => 0.,
                Leave::Fall => dot.phase * 0.1,
            };
            if self.age > end + late {
                dot.gone = true;
                let spark = leaving(
                    now,
                    middle,
                    size,
                    radius,
                    dot,
                    style.leave,
                    &mut show.chance,
                );
                show.add(spark);
                continue;
            }
            let twinkle = 0.72 + 0.28 * (self.age * 7. + dot.phase * 3.).sin();
            marks.push(Mark {
                at: now,
                radius: radius * (0.85 + 0.3 * twinkle),
                tint: dot.tint,
                strength: 0.75 + 0.25 * twinkle,
                halo: if e > 0.9 { 0.5 * twinkle } else { 0.75 },
            });
        }
    }
}

/// The spark a dot becomes when its word goes.
fn leaving(
    now: Point,
    middle: Point,
    size: f32,
    radius: f32,
    dot: &Dot,
    leave: Leave,
    chance: &mut Chance,
) -> Spark {
    let away = (now[1] - middle[1]).atan2(now[0] - middle[0]);
    let burst = leave == Leave::Burst;
    let speed = if burst { size * (0.5 + dot.far) } else { 26. };
    let mut spark = Spark::new(
        Layer::Over,
        now,
        [
            away.cos() * speed + chance.around(10.),
            away.sin() * speed - 12.,
        ],
        dot.tint,
    );
    spark.pull = if burst { 170. } else { 120. };
    spark.drag = 1.1;
    spark.life = if burst {
        0.75
    } else {
        chance.between(1.1, 1.9)
    };
    spark.size = radius * 1.7;
    spark.trail = if burst { 3 } else { 5 };
    spark.tail = 0.03;
    spark
}

/// The sparks of one digit of the countdown.
const DIGIT_DOTS: usize = 44;
/// How wide a digit is, and the room between two groups, for a capital 1 high.
const DIGIT: f32 = 0.78;
const GROUP_GAP: f32 = 0.75;
const TURN: f32 = 0.42;

struct Slot {
    /// Its group from the right and its place in it from the right, so that a
    /// digit less on the left moves nothing else.
    id: (usize, usize),
    which: char,
    at: Point,
    size: f32,
    tint: Tint,
    points: Vec<Point>,
    before: Option<Vec<Point>>,
    age: f32,
}

/// Days, hours, minutes and seconds, each a group of digits.
#[derive(Default)]
pub struct Digits(Vec<Slot>);

/// How wide some groups are, for a capital 1 high.
pub fn digits_width(groups: &[String]) -> f32 {
    let digits: usize = groups.iter().map(String::len).sum();
    digits as f32 * DIGIT + GROUP_GAP * groups.len().saturating_sub(1) as f32
}

impl Digits {
    /// Shows these groups around `at`; gives the middle of each.
    pub fn set(&mut self, groups: &[String], at: Point, size: f32) -> Vec<f32> {
        let mut pen = at[0] - digits_width(groups) * size / 2.;
        let mut middles = Vec::new();
        let mut old = std::mem::take(&mut self.0);
        for (group, text) in groups.iter().enumerate() {
            middles.push(pen + text.len() as f32 * DIGIT * size / 2.);
            for (index, which) in text.chars().enumerate() {
                let id = (groups.len() - group, text.len() - index);
                let x = pen + (index as f32 + 0.5) * DIGIT * size;
                let found = old.iter().position(|slot| slot.id == id);
                let was = found.map(|index| old.swap_remove(index));
                if let Some(same) = was.as_ref()
                    && same.which == which
                    && (same.at[0] - x).abs() < 1.
                    && same.at[1] == at[1]
                    && same.size == size
                {
                    self.0.extend(was);
                    continue;
                }
                let Some(letter) = letters::letter(which) else {
                    continue;
                };
                self.0.push(Slot {
                    id,
                    which,
                    at: [x, at[1]],
                    size,
                    tint: [Tint::Red, Tint::Gold][group % 2],
                    points: letter
                        .points(DIGIT_DOTS)
                        .into_iter()
                        .map(|[px, py]| {
                            [
                                x + (px - letter.width / 2.) * size,
                                at[1] + (py - 0.5) * size,
                            ]
                        })
                        .collect(),
                    before: was.map(|slot| slot.points),
                    age: 0.,
                });
            }
            pen += (text.len() as f32 * DIGIT + GROUP_GAP) * size;
        }
        middles
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// They burst: the last minute begins, or midnight.
    pub fn scatter(&mut self, show: &mut Fireworks) {
        for slot in std::mem::take(&mut self.0) {
            for at in slot.points {
                let speed = [show.chance.around(130.), show.chance.around(130.)];
                let mut spark = Spark::new(Layer::Over, at, speed, slot.tint);
                spark.pull = 120.;
                spark.drag = 1.;
                spark.life = 0.9;
                spark.size = 3.;
                show.add(spark);
            }
        }
    }

    pub fn step(&mut self, dt: f32, clock: f32, moves: Moves, marks: &mut Vec<Mark>) {
        for slot in &mut self.0 {
            slot.age += dt;
            let all = moves == Moves::All;
            let m = if all { (slot.age / TURN).min(1.) } else { 1. };
            let e = 1. - (1. - m).powi(3);
            let radius = (slot.size * 0.021).max(1.6);
            for (index, place) in slot.points.iter().enumerate() {
                let turn = index as f32 * 2.4;
                let mut at = *place;
                let mut strength = 1.;
                if m < 1. {
                    let from = match &slot.before {
                        Some(before) => before[index],
                        None => {
                            strength = e;
                            [
                                slot.at[0] + turn.cos() * slot.size,
                                slot.at[1] + turn.sin() * slot.size,
                            ]
                        }
                    };
                    let bow = (e * std::f32::consts::PI).sin() * slot.size * 0.12;
                    at = [
                        from[0] + (at[0] - from[0]) * e + bow * turn.cos(),
                        from[1] + (at[1] - from[1]) * e + bow * turn.sin(),
                    ];
                }
                let twinkle = if all {
                    0.78 + 0.22 * (clock * 6. + index as f32 * 0.7 + slot.at[0]).sin()
                } else {
                    1.
                };
                marks.push(Mark {
                    at,
                    radius,
                    tint: slot.tint,
                    strength: strength * twinkle,
                    halo: 0.45 * twinkle,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(leave: Leave) -> Style {
        Style {
            tints: vec![Tint::Red, Tint::Gold],
            wait: 0.,
            gap: 0.1,
            pace: 1.,
            hold: 1.5,
            leave,
            rockets_from: None,
            step: 6.,
        }
    }

    fn at_rest(moves: Moves) -> Vec<Mark> {
        let mut show = Fireworks::new(1);
        let mut sign = Sign::new("2027", [400., 200.], 100., style(Leave::Fall), &mut show);
        let mut marks = Vec::new();
        for _ in 0..80 {
            marks.clear();
            sign.step(1. / 60., moves, &mut show, &mut marks);
        }
        marks
    }

    #[test]
    fn the_sparks_of_a_word_end_on_its_letters() {
        for moves in [Moves::All, Moves::Fades, Moves::Nothing] {
            let marks = at_rest(moves);
            assert!(marks.len() > 100, "{moves:?}");
            let half = letters::width("2027") * 50. + 4.;
            for mark in marks {
                assert!((mark.at[0] - 400.).abs() <= half, "{moves:?} {mark:?}");
                assert!((mark.at[1] - 200.).abs() <= 60., "{moves:?} {mark:?}");
            }
        }
    }

    #[test]
    fn two_words_swing_against_each_other_and_come_back() {
        let height = |far: f32, age: f32| {
            let mut show = Fireworks::new(1);
            let still = Style {
                hold: 9.,
                ..style(Leave::Fall)
            };
            let mut sign = Sign::new("7", [0., 0.], 80., still, &mut show);
            sign.swings = Some((1., 3, far));
            let mut marks = Vec::new();
            for _ in 0..(age * 60.) as usize {
                marks.clear();
                sign.step(1. / 60., Moves::All, &mut show, &mut marks);
            }
            marks.iter().map(|mark| mark.at[1]).sum::<f32>() / marks.len() as f32
        };
        let rest = height(0., 5.);
        // A quarter of the second beat: one down, the other up.
        let quarter = 1. + BEAT * 1.25;
        assert!(height(20., quarter) > rest + 17.);
        assert!(height(-20., quarter) < rest - 17.);
        assert!((height(20., 5.) - rest).abs() < 0.5);
    }

    #[test]
    fn a_word_goes_and_leaves_nothing() {
        for (moves, leave) in [
            (Moves::All, Leave::Fall),
            (Moves::All, Leave::Burst),
            (Moves::Nothing, Leave::Fall),
        ] {
            let mut show = Fireworks::new(1);
            let mut sign = Sign::new("7", [0., 0.], 80., style(leave), &mut show);
            let mut marks = Vec::new();
            for _ in 0..240 {
                sign.step(1. / 60., moves, &mut show, &mut marks);
                show.step(1. / 60.);
            }
            assert!(sign.over(), "{moves:?} {leave:?}");
            for _ in 0..240 {
                show.step(1. / 60.);
            }
            assert!(show.quiet());
        }
    }

    #[test]
    fn a_stopped_word_also_forgets_the_letters_still_to_come() {
        let mut show = Fireworks::new(1);
        let mut sign = Sign::new("2027", [0., 0.], 80., style(Leave::Burst), &mut show);
        let mut marks = Vec::new();
        sign.step(0.05, Moves::All, &mut show, &mut marks);
        sign.stop = true;
        sign.step(0.05, Moves::All, &mut show, &mut marks);
        assert!(sign.over());
    }

    #[test]
    fn only_the_digits_that_change_move() {
        let groups = |seconds: &str| vec!["06".to_string(), seconds.to_string()];
        let mut digits = Digits::default();
        let middles = digits.set(&groups("42"), [500., 100.], 100.);
        assert_eq!(middles.len(), 2);
        assert!((middles[0] + middles[1] - 1000.).abs() < 0.01);
        digits.step(1., 0., Moves::All, &mut Vec::new());
        digits.set(&groups("41"), [500., 100.], 100.);
        let moving: Vec<char> = digits
            .0
            .iter()
            .filter(|slot| slot.age == 0.)
            .map(|slot| slot.which)
            .collect();
        assert_eq!(moving, ['1']);
        // A day less on the left: the others stay.
        digits.set(&["42".to_string()], [middles[1], 100.], 100.);
        assert_eq!(digits.0.len(), 2);
    }
}
