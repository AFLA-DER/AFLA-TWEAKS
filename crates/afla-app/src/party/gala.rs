//! The countdown: the app steps aside and the window is all sky. Days, hours,
//! minutes and seconds are made of sparks; the last sixty numbers are
//! fireworks, inside a fuse that burns once around; at zero the fireworks
//! write the year, the wish and the user's name.

use std::f32::consts::TAU;
use std::time::Instant;

use afla_core::party::fireworks::{Glow, Layer, Rocket, Shape, Shell as Opens, Spark};
use afla_core::party::letters::{self, Point as Spot};
use afla_core::party::signs::{Digits, Leave, Mark, Moves, Sign, Style};
use afla_core::party::{FINAL, LAST, Left, Tint};
use afla_core::settings::{AnimationLevel, Settings};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use super::city::HEIGHT as CITY;
use super::paint::Brush;
use super::{Party, Stage};
use crate::app::AflaApp;
use crate::i18n::party as text;
use crate::widgets::{MONO, R_PANEL, Ui, size_px, text_px};

/// How long the scene after midnight lasts, with all the animations and
/// without (seconds).
const AFTER: f32 = 18.6;
const AFTER_STILL: f32 = 9.6;
/// From 2026 to 2027 the 6 and the 7 go up and down on two hands first, as in
/// the "six seven" joke; then the 7 takes its place in the year. The rest of
/// the scene comes this much later (seconds).
const SIX_SEVEN: f32 = 3.7;
const SWINGS: u8 = 3;

/// How the way back is told: how long, and how long it takes to come and go
/// (seconds).
const NOTICE: f32 = 7.;
const NOTICE_FADE: f32 = 0.4;
/// The dots of the fuse.
const FUSE: usize = 180;

/// What the fireworks write at midnight.
pub struct Wish {
    pub year: i32,
    pub words: &'static str,
    pub name: Option<String>,
}

pub struct Gala {
    /// It has the whole screen: the user opened it.
    pub wide: bool,
    opened: Instant,
    digits: Digits,
    /// The number now, then the wishes.
    signs: Vec<Sign>,
    marks: Vec<Mark>,
    /// The number of the last minute written last, or the seconds shown.
    said: Option<u64>,
    /// The fuse: its middle, its radius and the part still to burn.
    fuse: Option<(Spot, f32, f32)>,
    /// The words under the digits: where, and which of `text::UNITS`.
    units: Vec<(f32, usize)>,
    /// Where the digits stand: their middle and their height.
    row: (f32, f32),
    /// Seconds since midnight.
    since: Option<f32>,
    /// How much later the wishes come.
    late: f32,
    /// A name the fireworks have no letters for, written as text.
    plain: Option<String>,
    /// The mouse went down on the sky here, and when.
    held: Option<(Spot, Instant)>,
}

impl Gala {
    fn new(wide: bool) -> Self {
        Self {
            wide,
            opened: Instant::now(),
            digits: Digits::default(),
            signs: Vec::new(),
            marks: Vec::new(),
            said: None,
            fuse: None,
            units: Vec::new(),
            row: (0., 0.),
            since: None,
            late: 0.,
            plain: None,
            held: None,
        }
    }

    /// The part of the city already dark, before midnight.
    pub fn dark(&self) -> f32 {
        match self.said {
            Some(said) if self.since.is_none() && self.fuse.is_some() && said <= FINAL => {
                (FINAL + 1 - said) as f32 / FINAL as f32
            }
            _ => 0.,
        }
    }

    pub fn midnight(&self) -> bool {
        self.since.is_some()
    }

    /// How much of the notice shows (0-1).
    fn notice(&self) -> f32 {
        let gone = self.opened.elapsed().as_secs_f32();
        (gone.min(NOTICE - gone) / NOTICE_FADE).clamp(0., 1.)
    }

    /// The notice comes or goes now.
    pub fn notice_moves(&self) -> bool {
        let gone = self.opened.elapsed().as_secs_f32();
        gone < NOTICE_FADE || (NOTICE - NOTICE_FADE..NOTICE + 0.2).contains(&gone)
    }

    /// The last minute writes over the middle of the sky: no rockets there.
    pub fn busy(&self) -> bool {
        self.fuse.is_some() || self.since.is_some()
    }

    pub fn paint(&self, brush: &mut Brush) {
        if let Some(([x, y], r, left)) = self.fuse {
            let (gold, red, pale) = (
                brush.color(Tint::Gold),
                brush.color(Tint::Red),
                brush.color(Tint::Ivory).opacity(0.14),
            );
            let live = (left * FUSE as f32).ceil() as usize;
            for index in 0..FUSE {
                let angle = -TAU / 4. - index as f32 / FUSE as f32 * TAU;
                let at = [x + angle.cos() * r, y + angle.sin() * r];
                let knot = index % 3 == 0;
                let color = match (index < live, knot) {
                    (false, _) => pale,
                    (true, true) => red,
                    (true, false) => gold,
                };
                brush.dot(at, if knot { 3.8 } else { 2.6 }, color);
            }
            let end = burning([x, y], r, left);
            brush.glow(end, 34., gold, 0.9);
            let heart = brush.heart();
            brush.dot(end, 6., heart);
        }
        brush.layer(|brush| brush.marks(&self.marks));
    }
}

/// Where the fuse burns now.
fn burning([x, y]: Spot, r: f32, left: f32) -> Spot {
    let angle = -TAU / 4. - left * TAU;
    [x + angle.cos() * r, y + angle.sin() * r]
}

impl Stage {
    /// `wide`: in the whole screen.
    pub fn open_gala(&mut self, wide: bool) {
        if self.gala.is_none() {
            self.show.clear();
            self.gala = Some(Gala::new(wide));
        }
    }

    /// The window has another size: what is written is written again in its
    /// place.
    pub fn resized(&mut self) {
        if let Some(gala) = self.gala.as_mut().filter(|gala| gala.since.is_none()) {
            gala.digits = Digits::default();
            gala.signs.clear();
            gala.units.clear();
            (gala.said, gala.fuse) = (None, None);
        }
    }

    /// The countdown goes on by `dt`; `ms` to midnight.
    pub fn step_gala(&mut self, dt: f32, level: AnimationLevel, ms: i64, wish: &Wish) {
        let Some(mut gala) = self.gala.take() else {
            return;
        };
        let moves = match level {
            AnimationLevel::Full => Moves::All,
            AnimationLevel::Minimal => Moves::Fades,
            _ => Moves::Nothing,
        };
        let left = Left::of(ms);
        if ms <= 0 || gala.since.is_some() {
            if gala.since.is_none() {
                self.midnight(&mut gala, moves, wish);
            }
            let since = gala.since.get_or_insert(0.);
            *since += dt;
            // Shut by itself, or found over when the window comes back.
            let after = if moves == Moves::All {
                AFTER + gala.late
            } else {
                AFTER_STILL
            };
            if *since > after {
                self.show.clear();
                return;
            }
        } else if gala.said != Some(left.all) {
            if left.all > LAST {
                self.digits(&mut gala, &left);
            } else {
                self.number(&mut gala, left.all, moves);
            }
            gala.said = Some(left.all);
        }
        if let Some((at, r, part)) = &mut gala.fuse {
            *part = (ms as f32 / (LAST * 1000) as f32).clamp(0., 1.);
            if moves == Moves::All {
                let end = burning(*at, *r, *part);
                self.show.spit(Layer::Over, end, 3, 0.3);
            }
        }
        gala.marks.clear();
        gala.digits.step(dt, self.clock, moves, &mut gala.marks);
        for sign in &mut gala.signs {
            sign.step(dt, moves, &mut self.show, &mut gala.marks);
        }
        gala.signs.retain(|sign| !sign.over());
        self.gala = Some(gala);
    }

    fn digits(&mut self, gala: &mut Gala, left: &Left) {
        let [w, h] = self.city.size;
        let mut groups = Vec::new();
        if left.days > 0 {
            groups.push((0, left.days.to_string()));
        }
        if left.all >= 3_600 {
            groups.push((1, format!("{:02}", left.hours)));
        }
        groups.push((2, format!("{:02}", left.minutes)));
        groups.push((3, format!("{:02}", left.seconds)));
        let (units, words): (Vec<usize>, Vec<String>) = groups.into_iter().unzip();
        let wide = afla_core::party::signs::digits_width(&words);
        let size = (h * 0.2).min((w - 56.) / wide);
        let y = (h - CITY) * 0.52;
        let middles = gala.digits.set(&words, [w / 2., y], size);
        gala.units = middles.into_iter().zip(units).collect();
        gala.row = (y, size);
    }

    /// One of the last sixty: two rockets go up, open, and their sparks are
    /// its digits.
    fn number(&mut self, gala: &mut Gala, n: u64, moves: Moves) {
        let [w, h] = self.city.size;
        let r = ((h - CITY - 70.) / 2.).min(w * 0.43);
        let at = [w / 2., 56. + r];
        let last = n <= FINAL;
        let size = |n: u64| {
            if n <= FINAL {
                (r * 1.12).min(r * 1.5 / letters::width(&n.to_string()))
            } else {
                r * 0.86
            }
        };
        let hue = |n: u64| {
            if n <= FINAL {
                Tint::Red
            } else {
                Tint::BRIGHT[(LAST - n.min(LAST)) as usize % 5]
            }
        };
        if gala.fuse.is_none() {
            gala.digits.scatter(&mut self.show);
            gala.units.clear();
            gala.fuse = Some((at, r, 1.));
        }
        for sign in &mut gala.signs {
            sign.stop = true;
        }
        let style = Style {
            tints: vec![hue(n)],
            wait: 0.,
            gap: 0.,
            pace: 2.1,
            hold: 1.1,
            leave: Leave::Burst,
            rockets_from: None,
            step: (size(n) / if last { 32. } else { 26. }).max(6.),
        };
        gala.signs.push(Sign::new(
            &n.to_string(),
            at,
            size(n),
            style,
            &mut self.show,
        ));
        if moves != Moves::All {
            return;
        }
        // The rockets of the next number leave before it is due.
        if n > 1 {
            let (next, size) = ((n - 1).to_string(), size(n - 1));
            let mut pen = -letters::width(&next) / 2.;
            for letter in next.chars().filter_map(letters::letter) {
                let x = at[0] + (pen + letter.width / 2.) * size;
                let from = [x + self.show.chance.around(40.), h - 110.];
                self.show.rocket(
                    0.5,
                    0.46,
                    Rocket {
                        layer: Layer::Over,
                        from,
                        to: [x, at[1]],
                        tint: hue(n - 1),
                        bright: true,
                        opens: None,
                    },
                );
                pen += letter.width + letters::GAP;
            }
        }
        self.beside(n.is_multiple_of(2), if last { 1.05 } else { 0.8 }, 0.);
        if last {
            self.beside(!n.is_multiple_of(2), 1.05, 0.12);
            self.show
                .flash(&[Glow::new(Layer::Over, at, Tint::Red, 0.6, r * 1.7, 0.28)]);
            self.crown(at, r, 60, 210., 0.7);
        }
    }

    /// Sparks thrown all around from a circle.
    fn crown(&mut self, [x, y]: Spot, r: f32, count: usize, speed: f32, life: f32) {
        for index in 0..count {
            let (sin, cos) = (index as f32 / count as f32 * TAU).sin_cos();
            let mut spark = Spark::new(
                Layer::Over,
                [x + cos * r, y + sin * r],
                [cos * speed, sin * speed],
                [Tint::Red, Tint::Gold][index % 2],
            );
            spark.drag = 1.6;
            spark.life = life;
            spark.size = 2.8;
            spark.trail = 5;
            self.show.add(spark);
        }
    }

    /// A firework at one side of what is written.
    fn beside(&mut self, left: bool, power: f32, delay: f32) {
        let [w, h] = self.city.size;
        let chance = &mut self.show.chance;
        let edge = w * chance.between(0.04, 0.2);
        let to = [
            if left { edge } else { w - edge },
            h * chance.between(0.14, 0.52),
        ];
        self.go_up(to, Opens::of(power), delay);
    }

    /// A firework of the sky that opens at `to`.
    pub fn go_up(&mut self, to: Spot, opens: Opens, delay: f32) {
        let chance = &mut self.show.chance;
        let from = [to[0] + chance.around(35.), self.city.size[1] - 120.];
        let up = chance.between(0.62, 0.88);
        let tint = opens.tint.unwrap_or_else(|| chance.pick(&Tint::BRIGHT));
        self.show.rocket(
            delay,
            up,
            Rocket {
                layer: Layer::Sky,
                from,
                to,
                tint,
                bright: false,
                opens: Some(Opens {
                    tint: Some(tint),
                    ..opens
                }),
            },
        );
    }

    /// Zero: the number breaks and opens as the year; then the wish, then the
    /// name, a rocket for each letter.
    fn midnight(&mut self, gala: &mut Gala, moves: Moves, wish: &Wish) {
        let [w, h] = self.city.size;
        let sky = h - CITY;
        let x = w / 2.;
        let still = moves != Moves::All;
        for sign in &mut gala.signs {
            sign.stop = true;
        }
        gala.digits = Digits::default();
        gala.units.clear();
        gala.fuse = None;
        gala.since = Some(0.);
        self.reveal = 0.;
        let year = wish.year.to_string();
        let late = if wish.year == 2027 && !still {
            SIX_SEVEN
        } else {
            0.
        };
        gala.late = late;
        let ground = Some(h - 110.);
        let mut style = Style {
            tints: vec![Tint::Gold, Tint::Ivory],
            wait: 0.,
            gap: 0.07,
            pace: 1.1,
            hold: if still { 9. } else { 15.4 },
            leave: Leave::Fall,
            rockets_from: None,
            step: 6.,
        };
        let big = letters::fit(&year, w * 0.8, sky * 0.5);
        let small = letters::fit(&year, w * 0.6, sky * 0.17);
        // Under the title bar.
        let top = [x, 44. + sky * 0.11];
        style.step = (big / 26.).max(6.);
        let centre = [x, sky * 0.5];
        if still {
            let sign = Sign::new(&year, top, small, style, &mut self.show);
            gala.signs.push(sign);
        } else if late > 0. {
            self.six_seven(gala, (centre, big), (top, small), style);
        } else {
            let mut sign = Sign::new(&year, centre, big, style, &mut self.show);
            sign.moves_to.push((2.9, 0.9, top, small));
            gala.signs.push(sign);
        }
        let name = wish.name.as_deref();
        let written = name.and_then(letters::written);
        gala.plain = name.filter(|_| written.is_none()).map(str::to_string);
        let mut line = |text: &str, high: f32, tall: f32, wait: f32, gap: f32, tint, part: f32| {
            let size = letters::fit(text, w * 0.84, sky * tall);
            let (wait, gap) = if still { (0., 0.) } else { (wait + late, gap) };
            let style = Style {
                tints: vec![tint],
                wait,
                gap,
                pace: 1.,
                hold: if still {
                    9.
                } else {
                    15.4 + late - wait - gap * text.len() as f32
                },
                leave: Leave::Fall,
                rockets_from: ground,
                step: (size / part).max(5.),
            };
            gala.signs.push(Sign::new(
                text,
                [x, sky * high],
                size,
                style,
                &mut self.show,
            ));
        };
        let alone = name.is_none();
        let (high, tall) = if alone { (0.62, 0.3) } else { (0.42, 0.18) };
        line(wish.words, high, tall, 3.7, 0.17, Tint::Gold, 15.);
        if let Some(name) = written {
            line(&name, 0.76, 0.28, 5.9, 0.32, Tint::Red, 22.);
        }
        if still {
            return;
        }
        let wide = w.max(h);
        let middle = [x, sky * 0.5];
        self.show.flash(&[
            Glow::new(Layer::Over, middle, Tint::Ivory, 0.9, wide, 0.5),
            Glow::new(Layer::Over, middle, Tint::Gold, 1.6, wide * 0.8, 0.4),
        ]);
        self.crown(middle, 4., 150, 620., 1.5);
        // At the sides, two by two; then golden willows, when the words fall.
        for index in 0..24 + (late / 1.05) as usize * 2 {
            let wait = 0.7 + (index / 2) as f32 * 1.05;
            let power = self.show.chance.between(0.9, 1.3);
            self.beside(index % 2 == 0, power, wait);
        }
        for index in 0..7 {
            let i = index as f32;
            let to = [
                w * (0.07 + i * 0.143),
                h * (0.14 + (index % 2) as f32 * 0.09),
            ];
            let willow = Opens {
                shape: Some(Shape::Willow),
                ..Opens::of(1.25)
            };
            self.go_up(to, willow, 14.6 + late);
        }
        self.show.rain(0.9, 9. + late, w);
    }

    /// The last digit changes: the 6 and the 7 on two open hands, one up while
    /// the other is down. The 6 bursts, the 7 goes where the year is written.
    /// `first` and `then`: the middle and the height of the year.
    fn six_seven(&mut self, gala: &mut Gala, first: (Spot, f32), then: (Spot, f32), style: Style) {
        let [w, h] = self.city.size;
        let sky = h - CITY;
        let [x, y] = first.0;
        let size = (sky * 0.36).min(w * 0.24);
        let swing = |far: f32| Some((0.6, SWINGS, far * size));
        for (side, digit, hand, tint) in [
            (-1., "6", letters::LEFT_HAND, Tint::Red),
            (1., "7", letters::RIGHT_HAND, Tint::Gold),
        ] {
            let at = [x + side * size * 0.72, y - size * 0.2];
            let mut look = Style {
                tints: vec![tint],
                gap: 0.,
                hold: SIX_SEVEN - 0.25,
                leave: Leave::Burst,
                step: (size / 24.).max(5.),
                ..style.clone()
            };
            // The digit stands over the palm, clear of the thumb.
            let wide = size * 0.56;
            let palm = [at[0] - side * wide * 0.2, at[1] + size * 0.54 + wide * 0.2];
            let mut held = Style {
                tints: vec![Tint::Ivory],
                leave: Leave::Fall,
                step: (size / 46.).max(4.),
                ..look.clone()
            };
            held.hold -= 0.1;
            let mut hand = Sign::new(hand, palm, wide, held, &mut self.show);
            hand.swings = swing(side * 0.2);
            if digit == "7" {
                look.hold = style.hold + SIX_SEVEN;
                look.leave = style.leave;
            }
            let mut sign = Sign::new(digit, at, size, look, &mut self.show);
            sign.swings = swing(side * 0.2);
            if digit == "7" {
                // The end of the year, wherever that is.
                let end = |([x, y], size): (Spot, f32)| {
                    let part = letters::width("2027") - letters::width("7");
                    [x + part / 2. * size, y]
                };
                sign.moves_to = vec![
                    (SIX_SEVEN - 0.25, 0.6, end(first), first.1),
                    (SIX_SEVEN + 2.9, 0.9, end(then), then.1),
                ];
            }
            gala.signs.extend([hand, sign]);
        }
        let start = |([x, y], size): (Spot, f32)| {
            let part = letters::width("2027") - letters::width("202");
            [x - part / 2. * size, y]
        };
        let rest = Style {
            tints: vec![Tint::Ivory, Tint::Gold],
            wait: SIX_SEVEN,
            ..style
        };
        let mut sign = Sign::new("202", start(first), first.1, rest, &mut self.show);
        sign.moves_to
            .push((SIX_SEVEN + 2.9, 0.9, start(then), then.1));
        gala.signs.push(sign);
    }
}

/// Opens the countdown, in the whole screen.
pub fn open(app: &AflaApp, window: &mut Window, cx: &mut App) {
    if let Some(party) = cx.try_global::<Party>() {
        let mut stage = party.0.borrow_mut();
        stage.replay();
        stage.open_gala(true);
    }
    // From a field that goes away with its page: Esc has to be heard.
    window.focus(&app.focus, cx);
    super::touch();
    cx.refresh_windows();
}

/// It has the whole screen, without the title bar.
pub fn is_wide(cx: &App) -> bool {
    cx.try_global::<Party>()
        .is_some_and(|party| party.0.borrow().gala.as_ref().is_some_and(|gala| gala.wide))
}

pub fn is_open(cx: &App) -> bool {
    cx.try_global::<Party>()
        .is_some_and(|party| party.0.borrow().gala.is_some())
}

/// Back to the app; false when it was not open.
pub fn close(cx: &mut App) -> bool {
    let open = is_open(cx);
    if open {
        cx.global::<Party>().0.borrow_mut().close_gala();
        cx.refresh_windows();
    }
    open
}

/// What stands over the sky during the countdown: the words and, for a moment,
/// how to go back. `bar`: the title bar is over it.
pub fn page(bar: bool, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> AnyElement {
    let at = s.language as usize;
    let p = ui.p;
    let f = s.text_factor();
    let up = if bar {
        crate::app::TITLE_BAR_HEIGHT * f
    } else {
        0.
    };
    let stage = cx.global::<Party>().0.clone();
    let stage = stage.borrow();
    let mut words: Vec<AnyElement> = Vec::new();
    let line = |y: f32| {
        div()
            .absolute()
            .top(px(y - up))
            .left_0()
            .w_full()
            .text_center()
    };
    let mut told = 0.;
    if let Some(gala) = &stage.gala {
        told = gala.notice();
        if !ui.m.full() {
            told = told.ceil();
        }
        let (y, size) = gala.row;
        if !gala.units.is_empty() {
            let title = text::LEFT_TO[at].replace("{year}", &stage.year.to_string());
            words.push(
                line(y - size * 0.5 - 70. * f)
                    .text_size(text_px(20.))
                    .font_weight(FontWeight::BOLD)
                    .child(title)
                    .into_any_element(),
            );
        }
        for (x, unit) in &gala.units {
            words.push(
                div()
                    .absolute()
                    .top(px(y + size * 0.5 + 18. - up))
                    .left(px(x - 80. * f))
                    .w(size_px(160.))
                    .text_center()
                    .text_size(text_px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child(text::UNITS[*unit][at])
                    .into_any_element(),
            );
        }
        if let (Some(name), Some(since)) = (&gala.plain, gala.since)
            && (since > 5.9 + gala.late || !ui.m.full())
        {
            let sky = stage.city.size[1] - CITY;
            words.push(
                line(sky * 0.76 - 40. * f)
                    .text_size(text_px(64.))
                    .line_height(text_px(80.))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(p.accent)
                    .child(name.clone())
                    .into_any_element(),
            );
        }
    }
    let spot = |at: Point<Pixels>| [f32::from(at.x), f32::from(at.y)];
    div()
        .id("party-countdown-page")
        .size_full()
        .relative()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |_, event: &MouseDownEvent, _, cx| {
                let at = spot(event.position);
                if let Some(gala) = &mut cx.global::<Party>().0.borrow_mut().gala {
                    gala.held = Some((at, Instant::now()));
                }
            }),
        )
        // Held down it is charged: the longer, the bigger.
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(move |_, event: &MouseUpEvent, _, cx| {
                let to = spot(event.position);
                let mut stage = cx.global::<Party>().0.borrow_mut();
                let held = stage.gala.as_mut().and_then(|gala| gala.held.take());
                if let Some((_, since)) = held {
                    let power = 0.7 + since.elapsed().as_secs_f32().min(1.6) * 0.6;
                    stage.go_up(to, Opens::of(power), 0.);
                }
            }),
        )
        .children(words)
        .children((told > 0.).then(|| {
            h_flex()
                .absolute()
                .bottom(size_px(28.))
                .left_0()
                .w_full()
                .justify_center()
                .opacity(told)
                .child(
                    h_flex()
                        .max_w(relative(0.92))
                        .px_5()
                        .py_3()
                        .gap_4()
                        .items_center()
                        .rounded(px(R_PANEL))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.warm())
                        .shadow(p.card_shadow())
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(6.))
                                .border_1()
                                .border_color(p.border_strong)
                                .bg(p.raised)
                                .font_family(MONO)
                                .text_sm()
                                .child("Esc"),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(text::PRESS_ESC[at]),
                                )
                                .child(
                                    div().text_sm().text_color(p.muted).child(text::GOES_ON[at]),
                                ),
                        ),
                )
        }))
        .into_any_element()
}
