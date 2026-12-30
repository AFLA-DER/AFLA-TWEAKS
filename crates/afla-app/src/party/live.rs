//! What the theme moves inside a page: the lights between the keys, the glass
//! of the Cleanup page, the bubbles of a bar, the fuse of a button. The page
//! only notes where each one is; the shell draws them over its last picture at
//! every frame of the sky, so they are smooth while the page itself is not
//! drawn again. At rest, and with fewer animations, they stand still.

use std::cell::RefCell;
use std::f32::consts::{PI, TAU};

use afla_core::party::Tint;
use afla_core::party::fireworks::{Layer, Pop};
use afla_core::party::letters::Point as Spot;
use gpui_kit::*;

use super::paint::{Brush, tone};
use super::{Party, Stage};

/// The glass of the Cleanup page, in pixels at the usual text size.
pub const GLASS: [f32; 2] = [104., 132.];
/// Between two sparks that run around a panel (seconds).
const EDGE_EVERY: f32 = 1.6;
/// How long the streamer under a title takes to be written (seconds).
const WRITES: f32 = 0.62;
const DIAL: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// It stands over what was drawn before it.
    Cover,
    /// A panel: a spark runs around it when the pointer comes in.
    Card,
    /// What comes next, up to its `Dialog`, is of a dialog.
    Below,
    /// A dialog, by its id: noted after what is in it.
    Dialog(&'static str),
    /// A button that deletes: its dialog has no fireworks.
    Danger,
    /// A bar, and how much of it is full (0-1).
    Bar(f32),
    /// A main button: the fuse at its corner.
    Wick,
    /// A key of the drawn keyboard; `true` with the light under it.
    Key(u16, bool),
    /// How full the glass should be (0-1); `true` while it is being emptied.
    Glass(f32, bool),
    /// The end of a chart's line.
    Tip,
    /// The threads of the processor, how busy each is (0-1).
    Cores(Vec<f32>),
    /// Something goes on and nobody knows how much is left.
    Sparkler,
    /// The seconds to midnight, one light each.
    Dial,
    /// The tab of the menu that is open or in use.
    Here,
    /// Under the title of a page.
    Streamer,
}

struct Live {
    area: Bounds<Pixels>,
    /// The part of the window it is seen in.
    clip: Bounds<Pixels>,
    what: What,
}

thread_local! {
    /// In the order they were drawn, from the last time the page was.
    static SEEN: RefCell<Vec<Live>> = const { RefCell::new(Vec::new()) };
}

fn is_main(window: &Window, cx: &App) -> bool {
    cx.try_global::<Party>()
        .is_some_and(|party| party.0.borrow().is_in(window))
}

/// The first thing the app draws: what was noted before is no longer there.
pub fn begin() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, cx| {
            if is_main(window, cx) {
                SEEN.with_borrow_mut(Vec::clear);
            }
        },
    )
    .absolute()
    .size_0()
}

/// Notes that this piece of the page is one of these.
pub fn mark(what: What) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |area, _, window, cx| note(area, what, window, cx),
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub fn note(area: Bounds<Pixels>, what: What, window: &Window, cx: &App) {
    let clip = window.content_mask().bounds;
    if clip.intersects(&area) && is_main(window, cx) {
        SEEN.with_borrow_mut(|seen| seen.push(Live { area, clip, what }));
    }
}

/// Goes through what is seen, without what a panel hides.
fn each(mut act: impl FnMut(&Live)) {
    SEEN.with_borrow(|seen| {
        // The panels, each with how many pieces were drawn before it.
        let mut below = 0;
        let mut panels = Vec::new();
        for (index, live) in seen.iter().enumerate() {
            match live.what {
                What::Below => below = index,
                What::Cover => panels.push((index, live.area)),
                What::Dialog(_) => panels.push((below, live.area)),
                _ => {}
            }
        }
        for (index, live) in seen.iter().enumerate() {
            let hides = |(before, area): &(usize, Bounds<Pixels>)| {
                index < *before && area.intersects(&live.area)
            };
            if !panels.iter().any(hides) {
                act(live);
            }
        }
    });
}

/// Whether something of the page is at this point.
pub fn is_taken(at: Point<Pixels>) -> bool {
    SEEN.with_borrow(|seen| {
        let solid = |what: &What| matches!(what, What::Cover | What::Card | What::Dialog(_));
        seen.iter()
            .any(|live| solid(&live.what) && live.area.contains(&at) && live.clip.contains(&at))
    })
}

/// The middle of a key on the page.
pub fn key(wanted: u16) -> Option<Spot> {
    SEEN.with_borrow(|seen| {
        let key = seen
            .iter()
            .find(|live| matches!(live.what, What::Key(key, _) if key == wanted))?;
        let middle = key.area.center();
        Some([f32::from(middle.x), f32::from(middle.y)])
    })
}

/// The glass, where its cork flies from.
pub fn rim() -> Option<Spot> {
    SEEN.with_borrow(|seen| {
        let glass = seen
            .iter()
            .find(|live| matches!(live.what, What::Glass(..)))?;
        let [x, y, w, _] = boxed(&glass.area);
        Some([x + w / 2., y + 6.])
    })
}

/// The tab of the menu whose lights stay on: from where to where.
pub fn here() -> Option<[f32; 2]> {
    lit_tab().map(|[x, _, w, _]| [x, x + w])
}

fn lit_tab() -> Option<[f32; 4]> {
    SEEN.with_borrow(|seen| {
        let tab = seen.iter().rev().find(|live| live.what == What::Here)?;
        Some(boxed(&tab.area))
    })
}

/// How these things go on.
#[derive(Default)]
pub struct Goes {
    /// The panel the pointer is in, by its place across and its size, and
    /// since when no spark ran around one.
    card: Option<[i32; 3]>,
    ran: f32,
    dialog: Option<&'static str>,
    /// Where the tab with the lights on begins.
    tab: Option<i32>,
    /// How full the glass is, and whether it is being emptied.
    cup: f32,
    /// Since the page came.
    pub since: f32,
}

fn boxed(area: &Bounds<Pixels>) -> [f32; 4] {
    [
        area.origin.x,
        area.origin.y,
        area.size.width,
        area.size.height,
    ]
    .map(f32::from)
}

/// Where the fuse of a button burns.
fn wick([x, y, w, _]: [f32; 4], t: f32) -> Spot {
    [x + w - 12. + t * 9., y - (t * PI * 0.62).sin() * 7.]
}

/// Half the width of the glass, `u` from its rim (0) to its foot (1).
fn half(u: f32) -> f32 {
    3. + 41. * (1. - u.clamp(0., 1.)).powf(0.36)
}

/// The bowl in its drawing: its top and its height, as shares of the glass.
const RIM: f32 = 0.1;
const BOWL: f32 = 0.6;

/// What is drawn inside the same part of the window.
type Group = (Bounds<Pixels>, Vec<([f32; 4], What)>);

impl Stage {
    /// Goes on by `dt`; `pointer` is where the mouse is, `asks` that a dialog
    /// is open.
    pub fn step_live(&mut self, dt: f32, pointer: Point<Pixels>, asks: bool) {
        let mut goes = std::mem::take(&mut self.goes);
        goes.since += dt;
        goes.ran += dt;
        let show = &mut self.show;
        let mut card = None;
        let mut dialog = None;
        let mut sober = false;
        let mut cup = None;
        // So many a second, whatever the frames.
        let mut budget = 14;
        each(|live| {
            let area @ [x, y, w, h] = boxed(&live.area);
            let near = live.area.contains(&pointer) && live.clip.contains(&pointer);
            let mut often = |show: &mut afla_core::party::fireworks::Fireworks, a_second: f32| {
                let now = budget > 0 && show.chance.next() < a_second * dt;
                budget -= usize::from(now);
                now
            };
            let inside = |[x, y]: Spot| live.clip.contains(&point(px(x), px(y)));
            match &live.what {
                What::Card if near && !asks => card = Some(area),
                What::Below => sober = false,
                What::Dialog(id) => dialog = Some((*id, area, sober)),
                What::Danger => sober = true,
                What::Wick => {
                    let tip = wick(area, 1.);
                    if inside(tip) && often(show, if near { 34. } else { 8. }) {
                        show.spit(Layer::Over, tip, 1, 0.22);
                    }
                }
                What::Bar(part) if *part > 0.01 => {
                    let end = [x + w * part, y + h / 2.];
                    if inside(end) && often(show, 5.) {
                        show.spit(Layer::Over, end, 1, 0.24);
                    }
                }
                What::Tip => {
                    let end = [x + w / 2., y + h / 2.];
                    if often(show, 22.) {
                        show.spit(Layer::Over, end, 1, 0.26);
                    }
                }
                What::Sparkler => {
                    let end = [x + w / 2., y + h * 0.3];
                    if inside(end) && often(show, 40.) {
                        show.spit(Layer::Over, end, 2, 0.24);
                    }
                }
                What::Cores(busy) => {
                    let each = w / busy.len().max(1) as f32;
                    for (index, busy) in busy.iter().enumerate() {
                        let top = [x + (index as f32 + 0.5) * each, y + h * (1. - busy)];
                        if inside(top) && often(show, busy * 9.) {
                            show.spit(Layer::Over, top, 1, 0.16 + busy * 0.12);
                        }
                    }
                }
                What::Glass(goal, empties) => cup = Some((*goal, *empties)),
                What::Streamer if goes.since < WRITES => {
                    let end = streamer([x, y], goes.since / WRITES * 41.);
                    show.spit(Layer::Over, end, 1, 0.3);
                }
                _ => {}
            }
        });
        let name = card.map(|[x, _, w, h]| [x as i32, w as i32, h as i32]);
        if name != goes.card {
            goes.card = name;
            if let Some([x, y, w, h]) = card
                && goes.ran > EDGE_EVERY
            {
                goes.ran = 0.;
                show.edge([x, y], [w, h], 0.9);
            }
        }
        if dialog.map(|(id, ..)| id) != goes.dialog {
            goes.dialog = dialog.map(|(id, ..)| id);
            if let Some((_, [x, y, w, h], false)) = dialog {
                show.edge([x, y], [w, h], 1.1);
                let pop = Pop {
                    count: 30,
                    speed: 210.,
                    tints: [Tint::Gold, Tint::Red],
                    ..Pop::default()
                };
                show.pop(0.82, Layer::Over, [x + w / 2., y + h], pop);
            }
        }
        // Another tab opens: sparks fall from the lights over it.
        let lit = lit_tab();
        let tab = lit.map(|[x, ..]| x as i32);
        if tab != goes.tab {
            if let (Some([x, y, w, h]), Some(_)) = (lit, goes.tab) {
                let pop = Pop {
                    count: 12,
                    speed: 90.,
                    life: 0.5,
                    tints: [Tint::Gold, Tint::Red],
                };
                show.pop(0., Layer::Over, [x + w / 2., y + h + 8.], pop);
            }
            goes.tab = tab;
        }
        if let Some((goal, empties)) = cup {
            // It is filled at once and emptied slowly.
            let way = if empties { 0.55 } else { 3.4 };
            goes.cup += (goal - goes.cup) * (dt * way).min(1.);
        }
        self.goes = goes;
    }

    /// Without the animations everything is at its place at once.
    pub fn settle_live(&mut self) {
        self.goes.since = WRITES;
        each(|live| {
            if let What::Glass(goal, _) = live.what {
                self.goes.cup = goal;
            }
        });
    }

    pub fn paint_live(&self, brush: &mut Brush) {
        let (clock, pace) = (self.clock, self.pace);
        let left = afla_core::party::Left::of(self.to_midnight());
        let mut last: Option<Group> = None;
        let mut groups = Vec::new();
        each(|live| {
            let area = boxed(&live.area);
            match &mut last {
                Some((clip, group)) if *clip == live.clip => group.push((area, live.what.clone())),
                _ => {
                    groups.extend(last.replace((live.clip, vec![(area, live.what.clone())])));
                }
            }
        });
        groups.extend(last);
        let p = brush.p;
        for (clip, group) in groups {
            let mask = Some(ContentMask { bounds: clip });
            brush.window.with_content_mask(mask, |window| {
                let brush = &mut Brush { window, p };
                // The glass and the lights around it are more than one group.
                for (area, what) in &group {
                    if let What::Glass(..) = what {
                        brush.layer(|brush| glass(brush, *area, self.goes.cup, clock, pace));
                    }
                }
                brush.layer(|brush| {
                    for (area, what) in &group {
                        paint(
                            brush,
                            *area,
                            what,
                            clock,
                            pace,
                            self.goes.since,
                            left.seconds,
                        );
                    }
                });
            });
        }
    }
}

/// The streamer under a title: its point `i` of 42.
fn streamer([x, y]: Spot, i: f32) -> Spot {
    [x + 2. + i * 3.4, y + 4. + (i * 0.62).sin() * 2.6]
}

fn paint(
    brush: &mut Brush,
    area: [f32; 4],
    what: &What,
    clock: f32,
    pace: f32,
    since: f32,
    seconds: u64,
) {
    let [x, y, w, h] = area;
    let gold = brush.color(Tint::Gold);
    match what {
        What::Wick => {
            for index in 0..6 {
                let t = index as f32 / 5.;
                brush.dot(wick(area, t), 2., gold.opacity(0.85));
            }
            let shine = 0.55 + 0.35 * (clock * 9. + x).sin() * pace;
            let tip = wick(area, 1.);
            brush.glow(tip, 9., gold, shine);
            let heart = brush.heart();
            brush.dot(tip, 2.6, heart);
        }
        What::Bar(part) if *part > 0.01 => {
            let end = w * part;
            let ivory = brush.color(Tint::Ivory);
            let shine = 0.6 + 0.3 * (clock * 5. + y).sin() * pace;
            brush.glow([x + end, y + h / 2.], 12., gold, shine);
            // Champagne: the bubbles go along it.
            for index in 0..(end / 26.) as usize {
                let i = index as f32;
                let at = (i * 26. + clock * (13. + (index % 3) as f32 * 5.)).rem_euclid(end);
                let up = (clock * 2.6 + i * 1.7).sin() * (h * 0.22);
                let side = (h * 0.42).clamp(1.2, 3.);
                brush.dot([x + at, y + h / 2. + up], side, ivory.opacity(0.75));
            }
        }
        What::Key(_, true) => {
            // The light under the keys goes across the board as a wave.
            let wave = x * 0.0105 + y * 0.016 - clock * 1.15;
            let tint = [Tint::Red, Tint::Gold, Tint::Ivory][wave.rem_euclid(3.) as usize];
            // Dim where a color gives way to the next.
            let breath = 0.45 + 0.55 * (wave.rem_euclid(1.) * PI).sin();
            let color = brush.color(tint);
            brush.glow(
                [x + w / 2., y + h - 3.],
                w.min(44.) * 0.55,
                color,
                0.28 * breath,
            );
            brush.round(
                x + 6.,
                y + h - 3.6,
                (w - 12.).max(3.),
                2.2,
                1.1,
                color.opacity(breath),
            );
        }
        What::Tip => {
            let at = [x + w / 2., y + h / 2.];
            brush.glow(at, 18., gold, 0.7 + 0.2 * (clock * 7.).sin() * pace);
            let heart = brush.heart();
            brush.dot(at, 5., heart);
        }
        What::Cores(busy) => {
            let each = w / busy.len().max(1) as f32;
            for (index, busy) in busy.iter().enumerate() {
                let top = y + h * (1. - busy.clamp(0.04, 1.));
                brush.rect(
                    x + index as f32 * each + 2.,
                    top,
                    (each - 4.).max(1.),
                    2.,
                    gold,
                );
            }
        }
        What::Sparkler => {
            let at = [x + w / 2., y + h * 0.3];
            brush.glow(at, 16., gold, 0.6 + 0.3 * (clock * 11.).sin() * pace);
        }
        What::Dialog(_) => {
            // Half a firework over its upper edge.
            let middle = [x + w / 2., y + 1.];
            for ray in 0..19 {
                let angle = PI + ray as f32 / 18. * PI;
                let long = if ray % 2 == 0 { 58. } else { 40. };
                let color = brush.color([Tint::Gold, Tint::Red][ray % 2]);
                for step in 0..6 {
                    let far = 14. + (long - 14.) * step as f32 / 5.;
                    let at = [
                        middle[0] + angle.cos() * far * 1.6,
                        middle[1] + angle.sin() * far,
                    ];
                    let shine =
                        0.95 - step as f32 * 0.1 + 0.1 * (clock * 6. - step as f32).sin() * pace;
                    brush.dot(at, 2.6, color.opacity(shine.clamp(0., 1.)));
                }
            }
        }
        What::Dial => {
            let (middle, radius) = ([x + w / 2., y + h / 2.], w.min(h) * 0.44);
            // A light goes out each second; at the full minute all are on.
            let lit = if seconds == 0 { DIAL } else { seconds as usize };
            for index in 0..DIAL {
                let (sin, cos) = (index as f32 / DIAL as f32 * TAU - PI / 2.).sin_cos();
                let at = [middle[0] + cos * radius, middle[1] + sin * radius];
                let side = if index % 5 == 0 { 3.2 } else { 1.9 };
                let on = index < lit;
                if on && index + 1 == lit {
                    brush.glow(at, 9., gold, 0.9);
                }
                let color = gold.opacity(if on { 1. } else { 0.22 });
                brush.dot(at, side, color);
            }
            let hand = brush.color(Tint::Red);
            let angle = lit as f32 / DIAL as f32 * TAU - PI / 2.;
            for step in 0..7 {
                let far = step as f32 / 6. * radius * 0.72;
                let at = [middle[0] + angle.cos() * far, middle[1] + angle.sin() * far];
                brush.dot(at, 2., hand);
            }
            let heart = brush.heart();
            brush.dot(middle, 3.4, heart);
        }
        What::Streamer => {
            let written = (since / WRITES * 42.).min(42.) as usize;
            for index in 0..written {
                let i = index as f32;
                let tint = [Tint::Red, Tint::Gold][index / 3 % 2];
                let run = (clock * 9.).rem_euclid(60.) as usize;
                let strong = if index.abs_diff(run) < 3 && pace > 0. {
                    1.
                } else {
                    1. - i / 60.
                };
                let color = brush.color(tint).opacity(strong);
                brush.dot(streamer([x, y], i), 2.6, color);
            }
        }
        _ => {}
    }
}

/// A glass of champagne, this full.
fn glass(brush: &mut Brush, area: [f32; 4], full: f32, clock: f32, pace: f32) {
    let [x, y, w, h] = area;
    let scale = w / GLASS[0];
    let cx = x + w / 2.;
    let (rim, bowl) = (y + h * RIM, h * BOWL);
    let foot = rim + bowl;
    let wide = |at: f32| half((at - rim) / bowl) * scale;
    let level = foot - full.clamp(0., 1.) * bowl * 0.94;
    if full > 0.01 {
        let wave = 2.2 * scale * pace * (full * 6.).min(1.);
        let edge = wide(level) - 3. * scale;
        let mut corners = Vec::new();
        for index in 0..=14 {
            let i = index as f32;
            let up = (clock * 4. + i * 0.9).sin() * wave;
            corners.push([cx - edge + 2. * edge * i / 14., level + up]);
        }
        let steps = 14;
        for index in 1..=steps {
            let at = level + (foot - level) * index as f32 / steps as f32;
            corners.push([cx + (wide(at) - 3. * scale).max(0.6), at]);
        }
        for index in (1..=steps).rev() {
            let at = level + (foot - level) * index as f32 / steps as f32;
            corners.push([cx - (wide(at) - 3. * scale).max(0.6), at]);
        }
        brush.glow([cx, (level + foot) / 2.], bowl * 0.8, tone(0xF2C14E), 0.25);
        brush.layer(|brush| {
            brush.polygon(
                &corners,
                linear_gradient(
                    180.,
                    linear_color_stop(tone(0xF2C14E), 0.),
                    linear_color_stop(tone(0xB97A12), 1.),
                ),
            );
        });
        brush.layer(|brush| {
            let foam = tone(0xFFF3D6);
            for index in 0..26 {
                let i = index as f32;
                let speed = 0.16 + (index % 5) as f32 * 0.04;
                let up = (clock * speed + i * 0.137).rem_euclid(1.);
                let at = foot - 6. * scale - up * (foot - level - 8. * scale);
                if at < level + 3. * scale {
                    continue;
                }
                let sway = (i * 2.4 + clock).sin() * (wide(at) - 9. * scale).max(0.) * 0.8;
                let side = (2. + (index % 3) as f32 * 1.2) * scale;
                brush.dot([cx + sway, at], side, foam.opacity(0.8));
            }
        });
    }
    let line = brush.p.muted;
    brush.layer(|brush| {
        let mut shape = PathBuilder::stroke(px(2. * scale));
        let to = |x: f32, y: f32| point(px(x), px(y));
        shape.move_to(to(cx - wide(rim), rim));
        for index in 1..=16 {
            let at = rim + bowl * index as f32 / 16.;
            shape.line_to(to(cx - wide(at), at));
        }
        let stem = foot + 4. * scale;
        shape.line_to(to(cx, stem));
        for index in (0..=16).rev() {
            let at = rim + bowl * index as f32 / 16.;
            shape.line_to(to(cx + wide(at), at));
        }
        shape.move_to(to(cx, stem));
        shape.line_to(to(cx, y + h - 10. * scale));
        shape.move_to(to(cx - 30. * scale, y + h - 6. * scale));
        shape.curve_to(
            to(cx + 30. * scale, y + h - 6. * scale),
            to(cx, y + h - 16. * scale),
        );
        brush.path(shape, line);
        let mut shine = PathBuilder::stroke(px(2. * scale));
        shine.move_to(to(cx - 32. * scale, rim + 14. * scale));
        shine.line_to(to(cx - 29. * scale, rim + bowl * 0.4));
        brush.path(shine, line.opacity(0.5));
    });
}
