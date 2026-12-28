//! The icon by the clock with the mouse's battery: its themes, and how each
//! one is drawn. The page shows the same drawings.

use serde::{Deserialize, Serialize};

use crate::mouse::{Battery, Charge, Charges};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// None was chosen yet.
    #[default]
    Off,
    Battery,
    Bars,
    Ring,
    Mouse,
    /// A battery and a mouse standing, full up to the charge.
    Standing,
    Solid,
    Pie,
    Bolt,
    Heart,
    Drop,
    Star,
    /// The user's own pictures.
    Custom,
}

/// One this version doesn't know is none.
impl<'de> Deserialize<'de> for Theme {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = String::deserialize(from)?;
        let known = |one: &Self| serde_json::to_value(one).is_ok_and(|one| one == text.as_str());
        Ok(Self::ALL.into_iter().find(known).unwrap_or_default())
    }
}

impl Theme {
    pub const ALL: [Self; 12] = [
        Self::Battery,
        Self::Standing,
        Self::Bars,
        Self::Mouse,
        Self::Solid,
        Self::Ring,
        Self::Pie,
        Self::Bolt,
        Self::Heart,
        Self::Drop,
        Self::Star,
        Self::Custom,
    ];
}

/// How the percent is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Number {
    /// None was chosen yet.
    #[default]
    Off,
    Bold,
    Thin,
    /// With curves, as on paper.
    Round,
    Slanted,
    /// Cut out of a full square.
    Full,
    /// Inside a border.
    Framed,
}

impl Number {
    pub const ALL: [Self; 6] = [
        Self::Round,
        Self::Bold,
        Self::Thin,
        Self::Slanted,
        Self::Full,
        Self::Framed,
    ];
}

/// What the icon holds: it is always one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Show {
    Nothing,
    Drawing,
    Percent,
    Both,
}

impl Show {
    pub const ALL: [Self; 4] = [Self::Nothing, Self::Drawing, Self::Percent, Self::Both];

    pub fn has_drawing(self) -> bool {
        matches!(self, Self::Drawing | Self::Both)
    }

    pub fn has_percent(self) -> bool {
        matches!(self, Self::Percent | Self::Both)
    }
}

/// When each of the user's pictures shows: the first always, the others in
/// its place on the cable and with little charge, if there are.
pub const PICTURES: usize = 3;
/// The app keeps each picture as RGBA, this many pixels wide and high.
pub const PICTURE_SIDE: u32 = 64;
pub const PICTURE_BYTES: usize = (PICTURE_SIDE * PICTURE_SIDE * 4) as usize;

/// The file of a picture, in the app's folder.
pub fn picture_file(which: usize) -> String {
    format!("battery-picture-{}.rgba", which + 1)
}

/// What a picture must be to be taken.
pub const PICTURE_LEAST: u32 = 32;
pub const PICTURE_MOST: u32 = 1024;
pub const PICTURE_HEAVIEST: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadPicture {
    Heavy,
    Small,
    Large,
}

/// Whether a file of `bytes` with a picture of this size can be taken.
pub fn check_picture(bytes: u64, (wide, high): (u32, u32)) -> Result<(), BadPicture> {
    match (wide.min(high), wide.max(high)) {
        _ if bytes > PICTURE_HEAVIEST => Err(BadPicture::Heavy),
        (short, _) if short < PICTURE_LEAST => Err(BadPicture::Small),
        (_, long) if long > PICTURE_MOST => Err(BadPicture::Large),
        _ => Ok(()),
    }
}

/// How the user wants it, and what it reminds of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// `None` until it is chosen: then what `theme` and `number` say.
    pub show: Option<Show>,
    pub theme: Theme,
    pub number: Number,
    /// With the drawing, the percent is on its left; otherwise on its right.
    pub percent_left: bool,
    /// The number has its % sign.
    pub sign: bool,
    /// Green, amber and red by charge; otherwise white or black. Under the
    /// user's own picture, a line as long as the charge.
    pub colors: bool,
    /// When each of the user's pictures was chosen; 0: there is none.
    pub pictures: [u32; PICTURES],
    /// Seconds between two readings of the battery.
    pub every: u16,
    /// Tells to unplug the cable at `FULL_ENOUGH`.
    pub tell_full: bool,
    /// Tells to charge at `EMPTY_ENOUGH`.
    pub tell_low: bool,
}

/// The choices for `Look::every`.
pub const EVERY: [u16; 5] = [10, 30, 60, 300, 600];

/// Between these two a battery wears out less.
pub const FULL_ENOUGH: u8 = 80;
pub const EMPTY_ENOUGH: u8 = 20;

impl Default for Look {
    fn default() -> Self {
        Self {
            show: None,
            theme: Theme::Off,
            number: Number::Off,
            percent_left: false,
            sign: false,
            colors: true,
            pictures: [0; PICTURES],
            every: 30,
            tell_full: true,
            tell_low: true,
        }
    }
}

impl Look {
    pub fn shown(&self) -> Show {
        self.show.unwrap_or(match (self.theme, self.number) {
            (Theme::Off, Number::Off) => Show::Nothing,
            (_, Number::Off) => Show::Drawing,
            (Theme::Off, _) => Show::Percent,
            _ => Show::Both,
        })
    }

    /// Chooses what it holds; the drawing and the number chosen before stay.
    pub fn choose(&mut self, show: Show) {
        self.show = Some(show);
        if show.has_drawing() && self.theme == Theme::Off {
            self.theme = Theme::Battery;
        }
        if show.has_percent() && self.number == Number::Off {
            self.number = Number::Round;
        }
    }

    /// The ways to write the number that there is room for: a square around it
    /// leaves none for the drawing or the sign.
    pub fn numbers(&self) -> &'static [Number] {
        match self.shown() == Show::Both || self.sign {
            true => &Number::ALL[..4],
            false => &Number::ALL,
        }
    }

    /// How the number is written.
    pub fn written(&self) -> Number {
        match self.numbers().contains(&self.number) {
            true => self.number,
            false => Number::Round,
        }
    }

    /// Takes away one of the user's pictures; after the last one the drawing
    /// is the battery again.
    pub fn remove_picture(&mut self, which: usize) {
        self.pictures[which] = 0;
        if self.theme == Theme::Custom && self.pictures == [0; PICTURES] {
            self.theme = Theme::Battery;
        }
    }

    /// Which of the user's pictures shows with this charge.
    pub fn picture(&self, battery: Battery) -> Option<usize> {
        let wanted = match battery.charging {
            true => 1,
            false if battery.percent <= EMPTY_ENOUGH => 2,
            false => 0,
        };
        let there = |which: &usize| self.theme == Theme::Custom && self.pictures[*which] != 0;
        [wanted, 0, 1, 2].into_iter().find(there)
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

/// The drawing's own color, and the one that says the charge.
fn inks(look: Look, battery: Battery, light: bool) -> [Color; 2] {
    let ink = if light { [0.1; 3] } else { [1.; 3] };
    let percent = battery.percent.min(100);
    let color = match (look.colors, light) {
        (false, _) => ink,
        (_, true) if battery.charging || percent > MIDDLE => [0., 0.54, 0.26],
        (_, true) if percent > LOW => [0.7, 0.4, 0.],
        (_, true) => [0.8, 0.05, 0.1],
        (_, false) if battery.charging || percent > MIDDLE => [0.1, 0.88, 0.45],
        (_, false) if percent > LOW => [1., 0.72, 0.2],
        (_, false) => [1., 0.3, 0.32],
    };
    [ink, color]
}

/// The icon as RGBA, `px` by `px`; empty when there is none. `light`: it
/// stands on a light taskbar. `picture`: the pixels of [`Look::picture`].
pub fn draw(look: Look, battery: Battery, light: bool, px: u32, picture: Option<&[u8]>) -> Vec<u8> {
    match look.shown() {
        Show::Nothing => Vec::new(),
        Show::Drawing => draw_theme(look, battery, light, px, picture),
        Show::Percent => draw_number(look, battery, light, px),
        Show::Both => draw_both(look, battery, light, px, picture),
    }
}

/// The percent and a narrow drawing side by side: an icon is always a square,
/// so the two share its width. Charging, a line below as under the percent
/// alone: a bolt would cover them.
fn draw_both(
    look: Look,
    battery: Battery,
    light: bool,
    px: u32,
    picture: Option<&[u8]>,
) -> Vec<u8> {
    /// How wide the drawing is.
    const WIDE: f32 = 5.8;
    let [ink, color] = inks(look, battery, light);
    let percent = battery.percent.min(100);
    let level = f32::from(percent) / 100.;
    // A picture for the cable says it by itself.
    let charging = battery.charging && look.picture(battery) != Some(1);
    let (top, low) = if charging { (0., 12.6) } else { (1.7, 14.3) };
    let (left, digits_at) = match look.percent_left {
        true => (SIDE - WIDE, 0.),
        false => (0., WIDE + 0.8),
    };
    let mut to = Canvas::new(px);
    if look.theme == Theme::Custom {
        let Some(picture) = picture.filter(|all| all.len() == PICTURE_BYTES) else {
            return Vec::new();
        };
        to.picture(picture, (left, (top + low - WIDE) / 2.), WIDE);
    } else {
        to.stand(
            look.theme,
            [left, top, left + WIDE, low],
            level,
            [ink, color],
        );
    }
    let stroke = match (percent, look.written()) {
        // Three digits leave less room for each.
        (100, _) => 0.45,
        (_, Number::Thin) => 0.5,
        _ => 0.7,
    };
    let (from, to_right) = (digits_at, digits_at + SIDE - WIDE - 0.8);
    // The sign goes under the digits: beside them none could be read.
    let end = if look.sign { low - 5.4 } else { low - 0.8 };
    let start = if look.sign { top } else { top + 0.8 };
    let area = [from, start, to_right, end];
    to.paint(color, 1., digits(percent, area, stroke, look.written()));
    if look.sign {
        let middle = (from + to_right) / 2.;
        let area = [middle - 2.4, low - 4.6, middle + 2.4, low];
        to.paint(color, 1., sign(area));
    }
    if charging {
        to.paint(color, 1., |at| slab(at, (1., 14.), (15., 15.8), 0.9));
    }
    to.pixels()
}

/// The drawing alone.
fn draw_theme(
    look: Look,
    battery: Battery,
    light: bool,
    px: u32,
    picture: Option<&[u8]>,
) -> Vec<u8> {
    let [ink, color] = inks(look, battery, light);
    let percent = battery.percent.min(100);
    let level = f32::from(percent) / 100.;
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
        // A bolt on a bolt can't be seen: a line below, as under the number.
        Theme::Bolt => {
            let low = if battery.charging { 12.8 } else { SIDE };
            to.stand(look.theme, [0., 0., SIDE, low], level, [ink, color]);
            if battery.charging {
                to.paint(color, 1., |at| slab(at, (1., 14.), (15., 15.8), 0.9));
            }
        }
        Theme::Standing | Theme::Solid => {
            to.stand(look.theme, [3., 0., 13., SIDE], level, [ink, color]);
            bolt = Some((8., 8.6));
        }
        Theme::Pie | Theme::Heart | Theme::Drop | Theme::Star => {
            to.stand(look.theme, [0., 0., SIDE, SIDE], level, [ink, color]);
            bolt = Some((8., 8.6));
        }
        Theme::Custom => {
            let Some(picture) = picture.filter(|all| all.len() == PICTURE_BYTES) else {
                return Vec::new();
            };
            // Room for the line below.
            let side = if look.colors { 13. } else { SIDE };
            to.picture(picture, ((SIDE - side) / 2., 0.), side);
            if look.colors {
                to.paint(ink, 0.3, |at| slab(at, (0.5, 13.9), (15.5, 15.9), 1.));
                let end = 0.5 + 15. * level;
                to.paint(color, 1., |at| {
                    slab(at, (0.5, 13.9), (15.5, 15.9), 1.).max(at.0 - end)
                });
            }
            // A picture for the cable says it by itself.
            if look.picture(battery) != Some(1) {
                bolt = Some((8., side / 2.));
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

/// The percent alone.
fn draw_number(look: Look, battery: Battery, light: bool, px: u32) -> Vec<u8> {
    let [_, color] = inks(look, battery, light);
    let mut to = Canvas::new(px);
    // Charging, a line below: a bolt would cover the digits.
    let (top, bottom) = match battery.charging {
        true => (0., 12.6),
        false => (1.2, 14.8),
    };
    let frame = |at| slab(at, (0., top), (SIDE, bottom), 3.);
    let percent = battery.percent.min(100);
    let number = look.written();
    let (inside, stroke) = match number {
        Number::Off => return Vec::new(),
        Number::Thin => (0.6, 0.6),
        Number::Full | Number::Framed => (2.4, 0.65),
        _ if look.sign => (0.1, 0.75),
        _ => (0.3, 0.95),
    };
    // Beside the sign, three digits leave less room for each.
    let stroke = if look.sign && percent == 100 {
        0.5
    } else {
        stroke
    };
    let right = if look.sign { SIDE - 5. } else { SIDE - inside };
    // One digit and its sign stay close, in the middle.
    let nearer = if look.sign && percent < 10 { 1.6 } else { 0. };
    let area = [
        inside + nearer,
        top + inside,
        right + nearer,
        bottom - inside,
    ];
    let shape = digits(percent, area, stroke, number);
    if number == Number::Full {
        to.paint(color, 1., frame);
        to.erase(shape);
    } else {
        to.paint(color, 1., shape);
    }
    if number == Number::Framed {
        to.paint(color, 1., |at| edge(frame(at), 1.));
    }
    if look.sign {
        let (right, low) = (SIDE - nearer, bottom - inside);
        to.paint(color, 1., sign([right - 4.5, low - 6., right, low]));
    }
    if battery.charging {
        to.paint(color, 1., |at| slab(at, (1., 14.), (15., 15.8), 0.9));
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

/// The same with curves.
fn curves(digit: u8) -> Vec<Vec<Point>> {
    // From the right, clockwise, in degrees.
    let arc = |middle: Point, half: Point, from: i32, to: i32| {
        (from..=to).step_by(30).map(move |turn| {
            let (sin, cos) = (turn as f32).to_radians().sin_cos();
            (middle.0 + half.0 * cos, middle.1 + half.1 * sin)
        })
    };
    let high = |from, to| arc((0.5, 0.5), (0.5, 0.5), from, to);
    let low = |from, to| arc((0.5, 1.5), (0.5, 0.5), from, to);
    match digit {
        0 => vec![
            high(180, 360)
                .chain(low(0, 180))
                .chain([(0., 0.5)])
                .collect(),
        ],
        2 => vec![high(180, 390).chain([(0., 2.), (1., 2.)]).collect()],
        3 => vec![high(210, 450).chain(low(270, 510)).collect()],
        4 => vec![vec![(0.75, 2.), (0.75, 0.), (0., 1.35), (1., 1.35)]],
        5 => {
            let belly = arc((0.5, 1.38), (0.5, 0.62), 240, 510);
            vec![
                [(0.95, 0.), (0.12, 0.), (0.05, 0.95)]
                    .into_iter()
                    .chain(belly)
                    .collect(),
            ]
        }
        6 => {
            let ring = arc((0.5, 1.42), (0.5, 0.58), 180, 540);
            vec![[(0.8, 0.), (0.25, 0.65)].into_iter().chain(ring).collect()]
        }
        8 => vec![
            arc((0.5, 0.48), (0.43, 0.48), 0, 360).collect(),
            arc((0.5, 1.48), (0.5, 0.52), 0, 360).collect(),
        ],
        9 => {
            let turned = |(x, y)| (1. - x, 2. - y);
            curves(6)
                .into_iter()
                .map(|line| line.into_iter().map(turned).collect())
                .collect()
        }
        _ => strokes(digit).iter().map(|line| line.to_vec()).collect(),
    }
}

/// The % sign, inside left, top, right and bottom.
fn sign(area: [f32; 4]) -> impl Fn(Point) -> f32 {
    const DOT: f32 = 1.05;
    let [left, top, right, bottom] = area;
    let dots = [(left + DOT, top + DOT), (right - DOT, bottom - DOT)];
    let (from, to) = ((right - 0.7, top + 0.5), (left + 0.7, bottom - 0.5));
    move |at| {
        let dots = dots
            .iter()
            .map(|dot| (at.0 - dot.0).hypot(at.1 - dot.1) - DOT);
        dots.fold(line(at, from, to) - 0.5, f32::min)
    }
}

/// The digits of a percent, `stroke` thick on each side of their lines, inside
/// left, top, right and bottom.
fn digits(percent: u8, area: [f32; 4], stroke: f32, number: Number) -> impl Fn(Point) -> f32 {
    let [left, top] = [area[0] + stroke, area[1] + stroke];
    let high = area[3] - area[1] - 2. * stroke;
    // How far to the right the top of a digit leans.
    // Three narrow ones would run into each other.
    let tight = percent >= 100 && area[2] - area[0] < 12.;
    let lean = if number == Number::Slanted && !tight {
        high * 0.16
    } else {
        0.
    };
    let wide = area[2] - area[0] - 2. * stroke - lean;
    // How wide each digit is, with the space between two: a 1 takes half.
    let cells = match percent {
        100.. => {
            let gap = 2. * stroke + 0.6;
            let one = (wide - 2. * gap) / 2.5;
            vec![
                (1, 0., one / 2.),
                (0, one / 2. + gap, one),
                (0, one * 1.5 + 2. * gap, one),
            ]
        }
        10.. => {
            let gap = 2. * stroke + 1.2;
            let one = (wide - gap) / 2.;
            vec![(percent / 10, 0., one), (percent % 10, one + gap, one)]
        }
        _ => vec![(percent, wide * 0.29, wide * 0.42)],
    };
    let lines: Vec<[Point; 2]> = cells
        .into_iter()
        .flat_map(|(digit, from, one)| {
            let place = move |(x, y): Point| {
                let lean = lean * (1. - y / 2.);
                (left + from + x * one + lean, top + y * high / 2.)
            };
            let lines = match number {
                Number::Round => curves(digit),
                _ => strokes(digit).iter().map(|line| line.to_vec()).collect(),
            };
            lines.into_iter().flat_map(move |line| {
                let pairs = line.windows(2).map(|pair| [place(pair[0]), place(pair[1])]);
                pairs.collect::<Vec<_>>()
            })
        })
        .collect();
    move |at| {
        let far = lines.iter().map(|[from, to]| line(at, *from, *to));
        far.fold(f32::MAX, f32::min) - stroke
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

/// The corners of a bolt around (0, 0), 8 high.
pub const BOLT: [(f32, f32); 6] = [
    (0.9, -4.),
    (-2.5, 0.7),
    (-0.3, 0.7),
    (-0.9, 4.),
    (2.5, -0.7),
    (0.3, -0.7),
];

fn bolt_at(at: Point) -> f32 {
    polygon(at, &BOLT)
}

fn polygon(at: Point, corners: &[Point]) -> f32 {
    let (mut near, mut inside) = (f32::MAX, false);
    for (one, from) in corners.iter().enumerate() {
        let to = corners[(one + 1) % corners.len()];
        near = near.min(line(at, *from, to));
        if (from.1 > at.1) != (to.1 > at.1)
            && at.0 < (to.0 - from.0) * (at.1 - from.1) / (to.1 - from.1) + from.0
        {
            inside = !inside;
        }
    }
    if inside { -near } else { near }
}

/// The corners of the drawings that are one shape, in any size.
fn corners(theme: Theme) -> Vec<Point> {
    let turns = |many: u8| (0..many).map(move |one| f32::from(one) / f32::from(many));
    match theme {
        Theme::Heart => turns(40)
            .map(|turn| {
                let turn = turn * std::f32::consts::TAU;
                let [one, two, three, four] = [1., 2., 3., 4.].map(|by| (by * turn).cos());
                let y = 13. * one - 5. * two - 2. * three - four;
                (16. * turn.sin().powi(3), -y)
            })
            .collect(),
        // A tip over three quarters of a circle.
        Theme::Drop => std::iter::once((0., -1.9))
            .chain((0..=24).map(|one| {
                let (sin, cos) = (-30. + f32::from(one as u8) * 10.).to_radians().sin_cos();
                (cos, sin)
            }))
            .collect(),
        Theme::Star => turns(10)
            .enumerate()
            .map(|(one, turn)| {
                let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                let far = if one % 2 == 0 { 1. } else { 0.5 };
                (far * sin, -far * cos)
            })
            .collect(),
        _ => BOLT.to_vec(),
    }
}

/// The corners moved and grown to fill left, top, right and bottom.
fn fitted(mut corners: Vec<Point>, area: [f32; 4]) -> Vec<Point> {
    let ends = |all: &[Point], part: fn(&Point) -> f32| {
        let (least, most) = (f32::MAX, f32::MIN);
        all.iter()
            .map(part)
            .fold((least, most), |(least, most), one| {
                (least.min(one), most.max(one))
            })
    };
    let (across, down) = (ends(&corners, |at| at.0), ends(&corners, |at| at.1));
    let [left, top, right, bottom] = area;
    let grow = ((right - left) / (across.1 - across.0)).min((bottom - top) / (down.1 - down.0));
    for at in &mut corners {
        at.0 = (left + right) / 2. + (at.0 - (across.0 + across.1) / 2.) * grow;
        at.1 = (top + bottom) / 2. + (at.1 - (down.0 + down.1) / 2.) * grow;
    }
    corners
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

    /// A picture of the user's, `side` wide from `corner`: each pixel is the
    /// average of what it covers.
    fn picture(&mut self, picture: &[u8], corner: Point, side: f32) {
        let unit = SIDE / self.px as f32;
        let scale = PICTURE_SIDE as f32 / side;
        // From where to where a pixel is in the picture.
        let span = |place: usize, corner: f32| {
            let from = ((place as f32 + 0.01) * unit - corner) * scale;
            let to = from + 0.98 * unit * scale;
            let last = PICTURE_SIDE as f32;
            (from.floor().clamp(0., last) as usize)..(to.ceil().clamp(0., last) as usize)
        };
        let px = self.px as usize;
        for (place, dot) in self.dots.iter_mut().enumerate() {
            let (across, down) = (span(place % px, corner.0), span(place / px, corner.1));
            let whole = (across.len() * down.len()) as f32;
            let (mut color, mut solid) = ([0.; 3], 0.);
            for y in down {
                for x in across.clone() {
                    let at = (y * PICTURE_SIDE as usize + x) * 4;
                    let alpha = f32::from(picture[at + 3]) / 255.;
                    solid += alpha;
                    for (sum, part) in color.iter_mut().zip(&picture[at..at + 3]) {
                        *sum += f32::from(*part) / 255. * alpha;
                    }
                }
            }
            if solid > 0. {
                *dot = (color.map(|part| part / solid), (solid / whole).min(1.));
            }
        }
    }

    /// A drawing as full as the charge, inside left, top, right and bottom:
    /// `inks` as from [`inks`].
    fn stand(&mut self, theme: Theme, area: [f32; 4], level: f32, [ink, color]: [Color; 2]) {
        let [left, top, right, low] = area;
        let (wide, middle) = (right - left, ((left + right) / 2., (top + low) / 2.));
        let half = wide.min(low - top) / 2.;
        let far = |at: Point| (at.0 - middle.0).hypot(at.1 - middle.1);
        // The part of a turn from the top, clockwise, that is charged.
        let turned = |at: Point| {
            let turn = (at.0 - middle.0).atan2(middle.1 - at.1);
            turn.rem_euclid(std::f32::consts::TAU) <= level * std::f32::consts::TAU
        };
        match theme {
            Theme::Off | Theme::Custom => {}
            Theme::Battery | Theme::Standing => {
                let cap = (low - top) * 0.1;
                let body = |at| slab(at, (left, top + cap), (right, low), wide * 0.27);
                let tip = |at| {
                    let side = wide * 0.29;
                    slab(at, (left + side, top), (right - side, top + cap + 0.2), 0.4)
                };
                self.paint(ink, 1., tip);
                if theme == Theme::Standing {
                    self.fill(body, (top + cap, low), level, [ink, color]);
                } else {
                    self.paint(ink, 1., |at| edge(body(at), 1.));
                    let inner = |at| body(at) + 1.6;
                    self.fill(inner, (top + cap + 1.6, low - 1.6), level, [ink, color]);
                }
            }
            Theme::Mouse | Theme::Solid => {
                let body = |at| slab(at, (left, top), (right, low), wide / 2.);
                if theme == Theme::Solid {
                    self.fill(body, (top, low), level, [ink, color]);
                    let (from, to) = ((low - top) * 0.2, (low - top) * 0.32);
                    let wheel =
                        |at| line(at, (middle.0, top + from), (middle.0, top + to)) - wide * 0.085;
                    self.erase(|at| wheel(at) - 0.7);
                    self.paint(ink, 1., wheel);
                } else {
                    self.paint(ink, 1., |at| edge(body(at), 1.));
                    let inner = |at| body(at) + 1.6;
                    self.fill(inner, (top + 1.6, low - 1.6), level, [ink, color]);
                }
            }
            Theme::Bars => {
                let lit = (level * 4.).ceil() as u8;
                let step = (low - top + 0.9) / 4.;
                for bar in 0..4 {
                    let low = low - f32::from(bar) * step;
                    let shape = |at| slab(at, (left, low - step + 0.9), (right, low), 0.6);
                    match bar < lit {
                        true => self.paint(color, 1., shape),
                        false => self.paint(ink, 0.3, shape),
                    }
                }
            }
            Theme::Ring => {
                let ring = |at: Point| (far(at) - half + 0.8).abs() - 0.8;
                self.paint(ink, 0.3, ring);
                self.paint(color, 1., |at| if turned(at) { ring(at) } else { f32::MAX });
            }
            Theme::Pie => {
                let disc = |at: Point| far(at) - half;
                self.paint(ink, 0.3, disc);
                self.paint(color, 1., |at| if turned(at) { disc(at) } else { f32::MAX });
            }
            Theme::Bolt | Theme::Heart | Theme::Drop | Theme::Star => {
                let shape = fitted(corners(theme), area);
                let ends = shape.iter().map(|at| at.1);
                let ends = (ends.clone().fold(low, f32::min), ends.fold(top, f32::max));
                self.fill(|at| polygon(at, &shape), ends, level, [ink, color]);
            }
        }
    }

    /// A shape from `top` to `low`, colored from the bottom up to the level.
    fn fill(
        &mut self,
        shape: impl Fn(Point) -> f32,
        (top, low): (f32, f32),
        level: f32,
        [ink, color]: [Color; 2],
    ) {
        let from = low - (low - top) * level;
        self.paint(ink, 0.3, &shape);
        self.paint(color, 1., |at| shape(at).max(from - at.1));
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
            pictures: [1, 0, 0],
            ..Look::default()
        };
        let picture = [200; PICTURE_BYTES];
        draw(
            look,
            Battery { percent, charging },
            false,
            32,
            Some(&picture),
        )
    }

    #[test]
    fn every_theme_shows_the_charge_and_the_cable() {
        for theme in Theme::ALL {
            let full = drawn(theme, 100, false);
            assert_eq!(full.len(), 32 * 32 * 4, "{theme:?}");
            for (percent, charging) in [(60, false), (10, false), (0, false), (100, true)] {
                assert_ne!(full, drawn(theme, percent, charging), "{theme:?} {percent}");
            }
        }
        assert!(drawn(Theme::Off, 50, false).is_empty());
    }

    #[test]
    fn one_icon_holds_the_drawing_the_percent_or_both() {
        let mut look = Look {
            pictures: [1, 0, 0],
            ..Look::default()
        };
        assert_eq!(look.shown(), Show::Nothing);
        // Before there was the choice, each could be on.
        look.number = Number::Thin;
        assert_eq!(look.shown(), Show::Percent);
        look.theme = Theme::Ring;
        assert_eq!(look.shown(), Show::Both);
        // Turned off and on again, it is as it was.
        look.choose(Show::Nothing);
        look.choose(Show::Both);
        assert_eq!((look.theme, look.number), (Theme::Ring, Number::Thin));
        let mut new = Look::default();
        new.choose(Show::Both);
        assert_eq!((new.theme, new.number), (Theme::Battery, Number::Round));

        let picture = [200; PICTURE_BYTES];
        let on = |percent, charging| Battery { percent, charging };
        for theme in Theme::ALL {
            let of = |show, battery| {
                let look = Look {
                    show: Some(show),
                    theme,
                    ..look
                };
                draw(look, battery, false, 20, Some(&picture))
            };
            let all = Show::ALL.map(|show| of(show, on(47, false)));
            assert!(all[0].is_empty());
            for (place, one) in all.iter().enumerate().skip(1) {
                assert_eq!(one.len(), 20 * 20 * 4, "{theme:?}");
                assert!(!all[..place].contains(one), "{theme:?} {place}");
            }
            for other in [on(48, false), on(47, true), on(100, false), on(7, false)] {
                assert_ne!(all[3], of(Show::Both, other), "{theme:?} {other:?}");
            }
        }
    }

    #[test]
    fn the_percent_is_on_the_side_that_was_chosen() {
        // The picture is gray and the digits are green.
        let picture = [200; PICTURE_BYTES];
        let battery = Battery {
            percent: 88,
            charging: false,
        };
        for percent_left in [false, true] {
            let look = Look {
                show: Some(Show::Both),
                theme: Theme::Custom,
                pictures: [1, 0, 0],
                percent_left,
                ..Look::default()
            };
            let pixels = draw(look, battery, false, 32, Some(&picture));
            let (dots, _) = pixels.as_chunks::<4>();
            let green = |place: usize| {
                let dot = dots[16 * 32 + place];
                dot[3] > 0 && dot[1].abs_diff(dot[0]) > 100
            };
            let (left, right) = ((0..10).any(green), (22..32).any(green));
            assert_eq!((left, right), (percent_left, !percent_left));
        }
    }

    #[test]
    fn the_sign_changes_every_number_and_leaves_no_room_for_a_square() {
        for show in [Show::Percent, Show::Both] {
            for number in Number::ALL {
                for percent in [8, 47, 100] {
                    let battery = Battery {
                        percent,
                        charging: false,
                    };
                    let of = |sign| {
                        let look = Look {
                            show: Some(show),
                            theme: Theme::Heart,
                            number,
                            sign,
                            ..Look::default()
                        };
                        draw(look, battery, false, 16, None)
                    };
                    assert_ne!(of(false), of(true), "{show:?} {number:?} {percent}");
                }
            }
        }
        let mut look = Look {
            show: Some(Show::Percent),
            number: Number::Framed,
            ..Look::default()
        };
        assert_eq!(look.written(), Number::Framed);
        look.sign = true;
        assert_eq!(look.written(), Number::Round);
        // The choice comes back with the room.
        look.sign = false;
        assert_eq!(look.written(), Number::Framed);
    }

    #[test]
    fn every_picture_can_be_taken_away() {
        let low = Battery {
            percent: 10,
            charging: false,
        };
        let full = Battery {
            percent: 90,
            charging: false,
        };
        let mut look = Look {
            theme: Theme::Custom,
            pictures: [5, 0, 7],
            ..Look::default()
        };
        look.remove_picture(0);
        // The one left takes its place.
        assert_eq!(look.theme, Theme::Custom);
        assert_eq!([look.picture(low), look.picture(full)], [Some(2); 2]);
        look.remove_picture(2);
        assert_eq!((look.theme, look.picture(full)), (Theme::Battery, None));
    }

    #[test]
    fn a_low_battery_is_red_and_only_with_the_colors_on() {
        let red = |look| {
            let battery = Battery {
                percent: 10,
                charging: false,
            };
            let pixels = draw(look, battery, false, 16, None);
            let (dots, _) = pixels.as_chunks::<4>();
            dots.iter()
                .any(|dot| dot[3] > 200 && dot[0].abs_diff(dot[1]) > 100)
        };
        let theme = Theme::Bars;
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

    #[test]
    fn every_number_is_written_its_own_way() {
        let drawn = |number, percent, charging| {
            let look = Look {
                number,
                ..Look::default()
            };
            draw_number(look, Battery { percent, charging }, false, 16)
        };
        let all = Number::ALL.map(|number| drawn(number, 47, false));
        for (place, one) in all.iter().enumerate() {
            assert_eq!(one.len(), 16 * 16 * 4);
            assert!(!all[..place].contains(one), "{place}");
        }
        for number in Number::ALL {
            let one = drawn(number, 47, false);
            for (percent, charging) in [(47, true), (48, false), (100, false), (7, false)] {
                assert_ne!(
                    one,
                    drawn(number, percent, charging),
                    "{number:?} {percent}"
                );
            }
        }
    }

    #[test]
    fn a_picture_has_rules_and_its_moment() {
        let small = 10_000;
        assert_eq!(check_picture(small, (256, 200)), Ok(()));
        assert_eq!(check_picture(small, (256, 20)), Err(BadPicture::Small));
        assert_eq!(check_picture(small, (4000, 200)), Err(BadPicture::Large));
        assert_eq!(check_picture(2 << 20, (256, 256)), Err(BadPicture::Heavy));

        let on = |percent, charging| Battery { percent, charging };
        let mut look = Look {
            theme: Theme::Custom,
            pictures: [5, 6, 0],
            ..Look::default()
        };
        assert_eq!(look.picture(on(50, false)), Some(0));
        assert_eq!(look.picture(on(50, true)), Some(1));
        // None for a low battery: the first one stays.
        assert_eq!(look.picture(on(10, false)), Some(0));
        look.pictures = [0; PICTURES];
        assert_eq!(look.picture(on(50, false)), None);
        assert!(draw(look, on(50, false), false, 16, None).is_empty());
    }

    #[test]
    fn a_picture_keeps_its_colors_in_the_small() {
        let look = Look {
            theme: Theme::Custom,
            colors: false,
            pictures: [1, 0, 0],
            ..Look::default()
        };
        let battery = Battery {
            percent: 50,
            charging: false,
        };
        let picture = [10, 200, 30, 255].repeat(PICTURE_BYTES / 4);
        let small = draw(look, battery, false, 16, Some(&picture));
        assert_eq!(small, [10, 200, 30, 255].repeat(16 * 16));
    }

    #[test]
    fn a_theme_of_another_version_is_none() {
        let look: Look = serde_json::from_str(r#"{"theme":"number","colors":false}"#).unwrap();
        assert_eq!((look.theme, look.colors), (Theme::Off, false));
        let look: Look = serde_json::from_str(r#"{"theme":"custom"}"#).unwrap();
        assert_eq!(look.theme, Theme::Custom);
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
            drawn(Theme::Battery, 200, false),
            drawn(Theme::Battery, 100, false)
        );
    }
}
