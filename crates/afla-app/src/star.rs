//! What follows a click on "Star it on GitHub" (the author's request of
//! 28/12/2026): a rocket takes off from the button and leaves through the top
//! of the window, then the project's page opens and the app says thanks.

use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::links;
use crate::motion::{
    Motion, STAR_FLIGHT_MS as FLIGHT, STAR_IGNITION_MS as IGNITION, STAR_SMOKE_MS as SMOKE,
    ease_out, pop_in,
};
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::{R_CONTROL, R_TILE, STAR, STAR_INK, Ui, size_px};

/// How long the thanks stay, counted only while the app is in front: the
/// browser opens over it.
const THANKS_SECONDS: u32 = 12;

/// Development builds only: <ms> holds the flight at that point, "thanks" shows
/// the thanks; with anything set, a click doesn't open the browser.
const HELD: &str = "AFLA_DEV_STAR";

#[derive(Default)]
pub struct Star {
    /// When the rocket was lit and where it stands.
    flight: Option<(Instant, Point<Pixels>)>,
    thanks: bool,
    /// Tells a click from the ones before it.
    turn: u32,
}

impl Star {
    /// False when the thanks weren't there.
    pub fn close(&mut self) -> bool {
        std::mem::take(&mut self.thanks)
    }
}

/// `pad`: the middle of the top of the button.
pub fn launch(app: &mut AflaApp, pad: Option<Point<Pixels>>, cx: &mut Context<AflaApp>) {
    settings_store::save_view(cx, |s| s.home.starred = true);
    let m = Motion::of(cx);
    let star = &mut app.star;
    star.turn += 1;
    star.thanks = false;
    let turn = star.turn;
    // Only Full moves things: otherwise the thanks come at once.
    star.flight = pad.filter(|_| m.full()).map(|pad| (Instant::now(), pad));
    let wait = star.flight.map(|_| m.ms(IGNITION + FLIGHT));
    cx.notify();
    cx.spawn(async move |this, cx| {
        if let Some(wait) = wait {
            cx.background_executor().timer(wait).await;
        }
        let here = this.update(cx, |app, cx| {
            if app.star.turn != turn {
                return false;
            }
            let dev = crate::app::dev_env(HELD).is_some();
            if let Some(url) = links::GITHUB.filter(|_| !dev) {
                cx.open_url(url);
            }
            app.star.thanks = true;
            cx.notify();
            true
        });
        if !here.unwrap_or(false) {
            return;
        }
        let mut left = THANKS_SECONDS;
        while left > 0 {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let Ok(in_front) = this.read_with(cx, |_, cx| cx.active_window().is_some()) else {
                return;
            };
            left -= u32::from(in_front);
        }
        let _ = this.update(cx, |app, cx| {
            if app.star.turn == turn && app.star.close() {
                cx.notify();
            }
        });
    })
    .detach();
}

/// The rocket and the thanks, over every page. `below`: where the bars end.
pub fn overlay(
    app: &mut AflaApp,
    below: f32,
    pad: Option<Point<Pixels>>,
    ui: &Ui,
    tr: &'static Tr,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let mut layers = Vec::new();
    let held = crate::app::dev_env(HELD);
    let age = |since: Instant| since.elapsed().as_secs_f32() * 1000. * ui.m.speed;
    let flight = match held.as_deref().map(str::parse::<f32>) {
        Some(Ok(at)) => pad.map(|pad| (at, pad)),
        _ => (app.star.flight).map(|(since, pad)| (age(since), pad)),
    };
    if let Some((age, pad)) = flight {
        if age < IGNITION + FLIGHT + SMOKE {
            window.request_animation_frame();
            let p = ui.p;
            let paint = move |area: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
                draw(age, pad, area.size.width, &p, window);
            };
            let layer = canvas(|_, _, _| (), paint).absolute().top_0().left_0();
            layers.push(layer.size_full().into_any_element());
        } else {
            app.star.flight = None;
        }
    }
    if app.star.thanks || held.as_deref() == Some("thanks") {
        layers.push(
            h_flex()
                .absolute()
                .top(size_px(below + 12.))
                .left_0()
                .right_0()
                .justify_center()
                .child(thanks(ui, tr, cx))
                .into_any_element(),
        );
    }
    layers
}

fn thanks(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    let ink: Hsla = rgb(STAR_INK).into();
    let close = div()
        .id("star-thanks-close")
        .role(Role::Button)
        .aria_label(tr.close)
        .flex_shrink_0()
        .size(size_px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(R_CONTROL))
        .cursor_pointer()
        .hover(move |x| x.bg(ink.opacity(0.14)))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.star.close();
            cx.notify();
        }))
        .child(Icon::new(IconName::X).size(size_px(14.)).text_color(ink));
    let card = h_flex()
        .id("star-thanks")
        .role(Role::Status)
        .occlude()
        .max_w(size_px(420.))
        .gap_3()
        .items_start()
        .pl_4()
        .pr_2()
        .py_3()
        .rounded(px(R_TILE))
        .bg(rgb(STAR))
        .text_color(ink)
        .shadow(ui.p.card_shadow())
        .child(
            svg()
                .path(crate::assets::STAR_ICON)
                .flex_shrink_0()
                .mt(size_px(1.))
                .size(size_px(20.))
                .text_color(ink),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().font_weight(FontWeight::BOLD).child(tr.star_thanks))
                .child(div().text_sm().italic().child(tr.star_quote))
                .child(div().text_xs().child(tr.star_quote_by)),
        )
        .child(close);
    pop_in(card, "star-thanks-in", -8., ui.m)
}

/// Where the rocket's foot is after `age` ms, and how far it leans, in
/// radians. It stands, then goes up faster and faster, bending to the right.
fn place(age: f32, pad: Point<Pixels>, wide: Pixels) -> (Point<f32>, f32) {
    let (x, y) = (f32::from(pad.x), f32::from(pad.y));
    let part = ((age - IGNITION) / FLIGHT).clamp(0., 1.).powf(2.2);
    let (side, top) = ((f32::from(wide) * 0.25).min(340.), -90.);
    let bend = y * 0.4;
    let rest = 1. - part;
    let at = point(
        x + side * part * part,
        y * rest * rest + 2. * bend * rest * part + top * part * part,
    );
    let across = 2. * side * part;
    let up = 2. * rest * (y - bend) + 2. * part * (bend - top);
    (at, across.atan2(up))
}

/// Even, but different for each `seed`: from -1 to 1.
fn scatter(seed: u32) -> f32 {
    let mixed = seed.wrapping_mul(0x9E37_79B9) ^ (seed.wrapping_mul(0x85EB_CA6B) >> 13);
    (mixed >> 16) as f32 / 32767.5 - 1.
}

fn draw(age: f32, pad: Point<Pixels>, wide: Pixels, p: &Palette, window: &mut Window) {
    // It grows with the text, as the button does.
    let unit = f32::from(window.rem_size()) / 16.;
    let star: Hsla = rgb(STAR).into();
    let ball = |window: &mut Window, x: f32, y: f32, round: f32, color: Hsla| {
        let area = Bounds::new(
            point(px(x - round), px(y - round)),
            size(px(2. * round), px(2. * round)),
        );
        window.paint_quad(fill(area, color).corner_radii(px(round)));
    };
    // A ring leaves the button as it is pressed.
    let spread = age / IGNITION;
    if spread < 1. {
        let round = px((20. + 26. * ease_out(spread)) * unit);
        let middle = pad + point(px(0.), px(20. * unit));
        let area = Bounds::new(middle - point(round, round), size(round * 2., round * 2.));
        let color = star.opacity(0.8 * (1. - spread));
        let none = star.opacity(0.);
        let ring = quad(area, round, none, px(2.), color, BorderStyle::Solid);
        window.paint_quad(ring);
    }
    // The smoke, a puff every few milliseconds, each on its own from there on.
    const STEP: f32 = 4.;
    let first = ((age - SMOKE).max(0.) / STEP).ceil() as u32;
    let last = (age.min(IGNITION + FLIGHT) / STEP) as u32;
    for puff in first..=last {
        let born = puff as f32 * STEP;
        let life = ((age - born) / SMOKE).clamp(0., 1.);
        let (from, _) = place(born, pad, wide);
        // On the button it can only go sideways.
        let standing = born < IGNITION;
        let aside = scatter(puff) * life * if standing { 34. } else { 13. };
        let down = if standing { -5. } else { 16. } * life;
        let color = if life < 0.12 { star } else { p.muted };
        ball(
            window,
            from.x + aside * unit,
            from.y + down * unit,
            (2.5 + 8. * ease_out(life)) * unit,
            color.opacity(if life < 0.12 { 0.3 } else { 0.13 } * (1. - life).powf(1.4)),
        );
    }
    if age >= IGNITION + FLIGHT {
        return;
    }
    let (foot, lean) = place(age, pad, wide);
    let grown = unit * (0.6 + 0.4 * ease_out(age / 160.));
    let shake = if age < IGNITION {
        (age * 0.11).sin() * 0.9
    } else {
        0.
    };
    let (sin, cos) = lean.sin_cos();
    let to = |(x, y): (f32, f32)| {
        let (x, y) = (x * grown + shake, y * grown);
        point(
            px(foot.x + x * cos - y * sin),
            px(foot.y + x * sin + y * cos),
        )
    };
    // From a point on, each next one with what bends the line towards it.
    type Bend = ((f32, f32), Option<(f32, f32)>);
    let shape = |window: &mut Window, from, points: &[Bend], line: Option<f32>, color: Hsla| {
        let mut path = line.map_or_else(PathBuilder::fill, |wide| PathBuilder::stroke(px(wide)));
        path.move_to(to(from));
        for (next, bend) in points {
            match bend {
                Some(bend) => path.curve_to(to(*next), to(*bend)),
                None => path.line_to(to(*next)),
            }
        }
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    let flicker = 1. + 0.18 * (age * 0.05).sin() + 0.1 * (age * 0.083).sin();
    let push = if age < IGNITION { 0.55 } else { 1. } * flicker;
    for (half, long, color) in [(5.5, 26., star), (2.8, 14., rgb(0xFFF1B8).into())] {
        let end = (0., long * push);
        let bends = [
            (end, Some((-half * 1.3, long * 0.4))),
            ((half, -7.), Some((half * 1.3, long * 0.4))),
        ];
        shape(window, (-half, -7.), &bends, None, color);
    }
    for side in [-1., 1.] {
        let fin = [
            ((16. * side, -5.), Some((15. * side, -16.))),
            ((15. * side, 1.), None),
            ((6. * side, -7.), None),
        ];
        shape(window, (8. * side, -22.), &fin, None, p.accent);
    }
    let body = [
        ((9.5, -27.), Some((9.5, -42.))),
        ((6.5, -6.), Some((9.5, -14.))),
        ((-6.5, -6.), None),
        ((-9.5, -27.), Some((-9.5, -14.))),
        ((0., -52.), Some((-9.5, -42.))),
    ];
    shape(window, (0., -52.), &body, None, white());
    let nose = [
        ((8.2, -36.), Some((7., -45.))),
        ((-8.2, -36.), None),
        ((0., -52.), Some((-7., -45.))),
    ];
    shape(window, (0., -52.), &nose, None, p.accent);
    let ink: Hsla = rgb(STAR_INK).into();
    shape(window, (0., -52.), &body, Some(1.), ink.opacity(0.35));
    // The star it carries.
    let corner = |step: u32| {
        let round = if step.is_multiple_of(2) { 6.4 } else { 2.8 };
        let turn = step as f32 * std::f32::consts::PI / 5.;
        (round * turn.sin(), -24. - round * turn.cos())
    };
    let corners: Vec<Bend> = (1..10).map(|step| (corner(step), None)).collect();
    shape(window, corner(0), &corners, None, star);
}

#[cfg(test)]
mod tests {
    use super::{FLIGHT, IGNITION, place};
    use gpui_kit::{point, px};

    #[test]
    fn the_rocket_starts_on_the_button_and_leaves_through_the_top() {
        let pad = point(px(120.), px(900.));
        let at = |age| place(age, pad, px(1280.)).0;
        for age in [0., IGNITION] {
            assert_eq!((at(age).x, at(age).y), (120., 900.));
        }
        let mut last = at(IGNITION);
        for step in 1..=20 {
            let now = at(IGNITION + FLIGHT * step as f32 / 20.);
            assert!(now.y < last.y && now.x >= last.x);
            last = now;
        }
        assert!(last.y < -60. && last.x < 1280.);
    }
}
