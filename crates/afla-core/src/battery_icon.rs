//! The icon by the clock with the mouse's battery: its themes, and how each
//! one is drawn. The page shows the same drawings.

use serde::{Deserialize, Serialize};

use crate::mouse::{Battery, Charge, Charges};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// No icon.
    #[default]
    Off,
    Battery,
    Bars,
    Ring,
    Mouse,
    Number,
}

impl Theme {
    pub const ALL: [Self; 6] = [
        Self::Off,
        Self::Battery,
        Self::Bars,
        Self::Ring,
        Self::Mouse,
        Self::Number,
    ];
}

/// How the user wants it, and what it reminds of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    /// Green, amber and red by charge; otherwise white or black.
    pub colors: bool,
    /// Tells to unplug the cable at `FULL_ENOUGH`.
    pub tell_full: bool,
    /// Tells to charge at `EMPTY_ENOUGH`.
    pub tell_low: bool,
}

/// Between these two a battery wears out less.
pub const FULL_ENOUGH: u8 = 80;
pub const EMPTY_ENOUGH: u8 = 20;

impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Off,
            colors: true,
            tell_full: true,
            tell_low: true,
        }
    }
}

/// The words the resident shows, in one language.
#[derive(Clone, Copy, Debug)]
pub struct Words {
    /// "{time}" left.
    pub left: &'static str,
    /// Full in "{time}".
    pub full_in: &'static str,
    pub full: &'static str,
    pub charging: &'static str,
    /// Not enough readings yet to say how long it lasts.
    pub unknown: &'static str,
    /// "{n}" days.
    pub days: &'static str,
    /// Title and text of each notice, with "{mouse}" and "{n}".
    pub tell_full: [&'static str; 2],
    pub tell_low: [&'static str; 2],
}

/// What the pointer over the icon reads: the mouse, its charge, and how long
/// it lasts or takes to fill.
pub fn tip(charges: &Charges, now: Battery, words: &Words) -> String {
    let time = charges.minutes(now).map(|minutes| time(minutes, words));
    let how_long = match (now.charging, time) {
        (true, _) if now.percent >= 100 => words.full.to_string(),
        (true, Some(time)) => words.full_in.replace("{time}", &time),
        (true, None) => words.charging.to_string(),
        (false, Some(time)) => words.left.replace("{time}", &time),
        (false, None) => words.unknown.to_string(),
    };
    format!("{} · {}%\n{how_long}", charges.mouse, now.percent)
}

/// A time that is only an estimate: "25 min", "1 h 20 min", "35 h", "6 days".
pub fn time(minutes: u32, words: &Words) -> String {
    let near = (minutes.div_ceil(5) * 5).max(5);
    match (near / 60, near % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours @ 1..5, minutes) if minutes > 0 => format!("{hours} h {minutes} min"),
        (..48, _) => format!("{} h", (minutes + 30) / 60),
        (hours, _) => words.days.replace("{n}", &((hours + 12) / 24).to_string()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    Unplug,
    Recharge,
}

/// What to tell for the readings written after `since`: once for each charge
/// and each discharge, even if the percent goes back and forth.
pub fn notice(charges: &Charges, since: u64, look: Look) -> Option<Notice> {
    let list = &charges.list;
    let last = list.last().filter(|last| last.at > since)?;
    let there = |one: &Charge| match one.charging {
        true => one.percent >= FULL_ENOUGH,
        false => one.percent <= EMPTY_ENOUGH,
    };
    // Back to where this charge or discharge began. A large step the other way
    // is one that happened with the app closed.
    const LARGE: u8 = 5;
    let mut newer = last;
    let before = list
        .iter()
        .rev()
        .take_while(|one| {
            let (more, less) = match last.charging {
                true => (one.percent, newer.percent),
                false => (newer.percent, one.percent),
            };
            newer = one;
            one.charging == last.charging && more <= less.saturating_add(LARGE)
        })
        .any(|one| one.at <= since && there(one));
    let (wanted, notice) = match last.charging {
        true => (look.tell_full, Notice::Unplug),
        false => (look.tell_low, Notice::Recharge),
    };
    (wanted && there(last) && !before).then_some(notice)
}

/// At most this is low, and at most this is half gone.
const LOW: u8 = 15;
const MIDDLE: u8 = 35;
/// The drawings' own units, whatever the size in pixels.
const SIDE: f32 = 16.;

type Point = (f32, f32);
type Color = [f32; 3];

/// The icon as RGBA, `px` by `px`; empty for `Theme::Off`. `light`: it stands
/// on a light taskbar.
pub fn draw(look: Look, battery: Battery, light: bool, px: u32) -> Vec<u8> {
    let ink = if light { [0.1; 3] } else { [1.; 3] };
    let percent = battery.percent.min(100);
    let level = f32::from(percent) / 100.;
    let color = match (look.colors, light) {
        (false, _) => ink,
        (_, true) if battery.charging || percent > MIDDLE => [0., 0.54, 0.26],
        (_, true) if percent > LOW => [0.7, 0.4, 0.],
        (_, true) => [0.8, 0.05, 0.1],
        (_, false) if battery.charging || percent > MIDDLE => [0.1, 0.88, 0.45],
        (_, false) if percent > LOW => [1., 0.72, 0.2],
        (_, false) => [1., 0.3, 0.32],
    };
    let mut to = Canvas::new(px);
    let mut bolt = None;
    match look.theme {
        Theme::Off => return Vec::new(),
        Theme::Battery => {
            to.paint(ink, 1., |at| edge(slab(at, (0., 3.), (14., 13.), 2.5), 1.3));
            to.paint(ink, 1., |at| slab(at, (14.6, 6.), (16., 10.), 0.7));
            let end = 2.2 + 9.6 * level;
            to.paint(color, 1., |at| {
                slab(at, (2.2, 5.2), (11.8, 10.8), 0.8).max(at.0 - end)
            });
            bolt = Some((7., 8.));
        }
        Theme::Bars => {
            let lit = percent.div_ceil(25);
            for bar in 0..4 {
                let (left, high) = (f32::from(bar) * 4., 5. + f32::from(bar) * 3.);
                let shape = |at| slab(at, (left, 15. - high), (left + 3., 15.), 0.8);
                match bar < lit {
                    true => to.paint(color, 1., shape),
                    false => to.paint(ink, 0.3, shape),
                }
            }
            bolt = Some((3.4, 4.4));
        }
        Theme::Ring => {
            let ring = |at: Point| ((at.0 - 8.).hypot(at.1 - 8.) - 6.4).abs() - 1.3;
            to.paint(ink, 0.3, ring);
            to.paint(color, 1., |at| {
                // From the top, clockwise.
                let turn = (at.0 - 8.)
                    .atan2(8. - at.1)
                    .rem_euclid(std::f32::consts::TAU);
                let inside = turn <= level * std::f32::consts::TAU;
                if inside { ring(at) } else { f32::MAX }
            });
            bolt = Some((8., 8.));
        }
        Theme::Mouse => {
            to.paint(ink, 1., |at| {
                edge(slab(at, (2.8, 0.), (13.2, 16.), 5.2), 1.3)
            });
            let top = 13.8 - 11.6 * level;
            to.paint(color, 1., |at| {
                slab(at, (5., 2.2), (11., 13.8), 3.).max(top - at.1)
            });
            // One mark at a time: this small, two are a blur.
            if !battery.charging {
                let wheel = |at| line(at, (8., 4.), (8., 5.6)) - 0.7;
                to.erase(|at| wheel(at) - 0.8);
                to.paint(ink, 1., wheel);
            }
            bolt = Some((8., 8.));
        }
        Theme::Number => {
            // Charging, a line below: a bolt would cover the digits.
            let bottom = if battery.charging { 11.6 } else { 14. };
            digits(&mut to, percent, color, (bottom - 11., bottom));
            if battery.charging {
                to.paint(color, 1., |at| slab(at, (1., 13.8), (15., 15.6), 0.9));
            }
        }
    }
    if let Some(center) = bolt.filter(|_| battery.charging) {
        let shape = |at: Point| bolt_at((at.0 - center.0, at.1 - center.1));
        to.erase(|at| shape(at) - 1.1);
        to.paint(ink, 1., shape);
    }
    to.pixels()
}

/// The strokes of a digit, in a cell 1 wide and 2 high.
fn strokes(digit: u8) -> &'static [&'static [Point]] {
    match digit {
        0 => &[&[(0., 0.), (1., 0.), (1., 2.), (0., 2.), (0., 0.)]],
        1 => &[&[(0., 0.4), (0.7, 0.), (0.7, 2.)]],
        2 => &[&[(0., 0.), (1., 0.), (1., 1.), (0., 1.), (0., 2.), (1., 2.)]],
        3 => &[
            &[(0., 0.), (1., 0.), (1., 2.), (0., 2.)],
            &[(0.2, 1.), (1., 1.)],
        ],
        4 => &[&[(0., 0.), (0., 1.), (1., 1.)], &[(1., 0.), (1., 2.)]],
        5 => &[&[(1., 0.), (0., 0.), (0., 1.), (1., 1.), (1., 2.), (0., 2.)]],
        6 => &[&[(1., 0.), (0., 0.), (0., 2.), (1., 2.), (1., 1.), (0., 1.)]],
        7 => &[&[(0., 0.), (1., 0.), (0.4, 2.)]],
        8 => &[
            &[(0., 0.), (1., 0.), (1., 2.), (0., 2.), (0., 0.)],
            &[(0., 1.), (1., 1.)],
        ],
        _ => &[&[(1., 1.), (0., 1.), (0., 0.), (1., 0.), (1., 2.), (0., 2.)]],
    }
}

fn digits(to: &mut Canvas, percent: u8, color: Color, (top, bottom): (f32, f32)) {
    // Where each digit starts, and how wide it is.
    let cells: &[(u8, f32, f32)] = match percent {
        100.. => &[(1, 0.9, 2.2), (0, 5.3, 3.6), (0, 11.3, 3.6)],
        10.. => &[(percent / 10, 1.2, 5.), (percent % 10, 9.6, 5.)],
        _ => &[(percent, 5.2, 5.6)],
    };
    for (digit, left, wide) in cells {
        let place = |(x, y): Point| (left + x * wide, top + 0.9 + y * (bottom - top - 1.8) / 2.);
        to.paint(color, 1., |at| {
            strokes(*digit)
                .iter()
                .flat_map(|stroke| stroke.windows(2))
                .map(|pair| line(at, place(pair[0]), place(pair[1])))
                .fold(f32::MAX, f32::min)
                - 0.9
        });
    }
}

// Shapes, as the distance of a point from their edge: negative inside.

/// A rectangle with round corners.
fn slab(at: Point, from: Point, to: Point, round: f32) -> f32 {
    let half = ((to.0 - from.0) / 2., (to.1 - from.1) / 2.);
    let x = (at.0 - from.0 - half.0).abs() - half.0 + round;
    let y = (at.1 - from.1 - half.1).abs() - half.1 + round;
    x.max(0.).hypot(y.max(0.)) + x.max(y).min(0.) - round
}

/// Only the border of a shape, inside it.
fn edge(distance: f32, wide: f32) -> f32 {
    distance.max(-distance - wide)
}

fn line(at: Point, from: Point, to: Point) -> f32 {
    let (along, off) = (
        (to.0 - from.0, to.1 - from.1),
        (at.0 - from.0, at.1 - from.1),
    );
    let long = along.0 * along.0 + along.1 * along.1;
    let part = ((off.0 * along.0 + off.1 * along.1) / long).clamp(0., 1.);
    (off.0 - along.0 * part).hypot(off.1 - along.1 * part)
}

/// A bolt around (0, 0).
fn bolt_at(at: Point) -> f32 {
    const CORNERS: [Point; 6] = [
        (0.9, -4.),
        (-2.5, 0.7),
        (-0.3, 0.7),
        (-0.9, 4.),
        (2.5, -0.7),
        (0.3, -0.7),
    ];
    let (mut near, mut inside) = (f32::MAX, false);
    for (one, from) in CORNERS.iter().enumerate() {
        let to = CORNERS[(one + 1) % CORNERS.len()];
        near = near.min(line(at, *from, to));
        if (from.1 > at.1) != (to.1 > at.1)
            && at.0 < (to.0 - from.0) * (at.1 - from.1) / (to.1 - from.1) + from.0
        {
            inside = !inside;
        }
    }
    if inside { -near } else { near }
}

struct Canvas {
    px: u32,
    /// Color and opacity of each pixel.
    dots: Vec<(Color, f32)>,
}

impl Canvas {
    fn new(px: u32) -> Self {
        Self {
            px,
            dots: vec![([0.; 3], 0.); (px * px) as usize],
        }
    }

    /// Each pixel with how much of it the shape covers.
    fn covered(
        &mut self,
        shape: impl Fn(Point) -> f32,
        mut then: impl FnMut(&mut (Color, f32), f32),
    ) {
        let unit = SIDE / self.px as f32;
        let px = self.px as usize;
        for (place, dot) in self.dots.iter_mut().enumerate() {
            let at = (
                ((place % px) as f32 + 0.5) * unit,
                ((place / px) as f32 + 0.5) * unit,
            );
            let much = (0.5 - shape(at) / unit).clamp(0., 1.);
            if much > 0. {
                then(dot, much);
            }
        }
    }

    fn paint(&mut self, color: Color, opacity: f32, shape: impl Fn(Point) -> f32) {
        self.covered(shape, |(under, solid), much| {
            let over = much * opacity;
            let all = over + *solid * (1. - over);
            for (under, over_it) in under.iter_mut().zip(color) {
                *under = (over_it * over + *under * *solid * (1. - over)) / all;
            }
            *solid = all;
        });
    }

    fn erase(&mut self, shape: impl Fn(Point) -> f32) {
        self.covered(shape, |(_, solid), much| *solid *= 1. - much);
    }

    fn pixels(&self) -> Vec<u8> {
        let byte = |part: f32| (part.clamp(0., 1.) * 255.).round() as u8;
        self.dots
            .iter()
            .flat_map(|([red, green, blue], solid)| [*red, *green, *blue, *solid].map(byte))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(theme: Theme, percent: u8, charging: bool) -> Vec<u8> {
        let look = Look {
            theme,
            ..Look::default()
        };
        draw(look, Battery { percent, charging }, false, 32)
    }

    #[test]
    fn every_theme_shows_the_charge_and_the_cable() {
        for theme in Theme::ALL.into_iter().skip(1) {
            let full = drawn(theme, 100, false);
            assert_eq!(full.len(), 32 * 32 * 4, "{theme:?}");
            for (percent, charging) in [(60, false), (10, false), (0, false), (100, true)] {
                assert_ne!(full, drawn(theme, percent, charging), "{theme:?} {percent}");
            }
        }
        assert!(drawn(Theme::Off, 50, false).is_empty());
    }

    #[test]
    fn a_low_battery_is_red_and_only_with_the_colors_on() {
        let red = |look| {
            let battery = Battery {
                percent: 10,
                charging: false,
            };
            let pixels = draw(look, battery, false, 16);
            let (dots, _) = pixels.as_chunks::<4>();
            dots.iter()
                .any(|dot| dot[3] > 200 && dot[0].abs_diff(dot[1]) > 100)
        };
        let theme = Theme::Number;
        assert!(red(Look {
            theme,
            ..Look::default()
        }));
        assert!(!red(Look {
            theme,
            colors: false,
            ..Look::default()
        }));
    }

    const WORDS: Words = Words {
        left: "{time} left",
        full_in: "full in {time}",
        full: "full",
        charging: "charging",
        unknown: "unknown",
        days: "{n} days",
        tell_full: [""; 2],
        tell_low: [""; 2],
    };

    fn read(minute: u64, percent: u8, charging: bool) -> Charge {
        Charge {
            at: minute * 60,
            percent,
            charging,
        }
    }

    fn mouse(list: Vec<Charge>) -> Charges {
        Charges {
            mouse: "M".into(),
            list,
        }
    }

    #[test]
    fn the_pointer_reads_how_long_it_lasts_or_takes_to_fill() {
        let on = |percent, charging| Battery { percent, charging };
        let mut all = mouse(vec![read(0, 90, false)]);
        assert_eq!(tip(&all, on(90, false), &WORDS), "M · 90%\nunknown");
        assert_eq!(tip(&all, on(90, true), &WORDS), "M · 90%\ncharging");
        // Two in an hour.
        all.list.push(read(300, 80, false));
        assert_eq!(tip(&all, on(80, false), &WORDS), "M · 80%\n40 h left");
        // One in a minute.
        all.list.push(read(310, 80, true));
        all.list.push(read(320, 90, true));
        assert_eq!(tip(&all, on(90, true), &WORDS), "M · 90%\nfull in 10 min");
        assert_eq!(tip(&all, on(100, true), &WORDS), "M · 100%\nfull");
        // Just unplugged: as it went the last time.
        all.list.push(read(330, 90, false));
        assert_eq!(tip(&all, on(90, false), &WORDS), "M · 90%\n45 h left");
        assert_eq!(time(80, &WORDS), "1 h 20 min");
        assert_eq!(time(5 * 60 + 50, &WORDS), "6 h");
        assert_eq!(time(6 * 24 * 60, &WORDS), "6 days");
    }

    #[test]
    fn each_charge_and_discharge_is_told_once() {
        let look = Look::default();
        let all = mouse(vec![read(1, 78, true), read(2, 80, true)]);
        assert_eq!(notice(&all, 60, look), Some(Notice::Unplug));
        // Read already, or turned off.
        assert_eq!(notice(&all, 120, look), None);
        let off = Look {
            tell_full: false,
            ..look
        };
        assert_eq!(notice(&all, 60, off), None);
        // Back and forth around the number.
        let list = [(21, false), (20, false), (21, false), (20, false)];
        let list = (1..)
            .zip(list)
            .map(|(at, (percent, on))| read(at, percent, on));
        let all = mouse(list.collect());
        assert_eq!(notice(&all, 60, look), Some(Notice::Recharge));
        assert_eq!(notice(&all, 180, look), None);
        // Charged with the app closed: the next time it is low is another one.
        let all = mouse(vec![
            read(1, 15, false),
            read(2, 90, false),
            read(3, 20, false),
        ]);
        assert_eq!(notice(&all, 120, look), Some(Notice::Recharge));
        // Half charged says nothing, either way.
        assert_eq!(notice(&mouse(vec![read(1, 50, true)]), 0, look), None);
    }

    #[test]
    fn a_percent_out_of_range_is_drawn_as_full() {
        assert_eq!(
            drawn(Theme::Number, 200, false),
            drawn(Theme::Number, 100, false)
        );
    }
}
