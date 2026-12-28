//! The Mouse page: its drawing, what each button does, its settings, its
//! profiles and its test.

use afla_core::battery_icon::{BOLT, EMPTY_ENOUGH};
use afla_core::mouse::Battery;
use afla_core::remap::When;

use super::keys::Of;
use super::*;

pub fn render(
    app: &mut AflaApp,
    s: &Settings,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    match s.mouse_view {
        _ if app.input.testing => test(app, ui, at, cx),
        MouseView::Settings => {
            device::follow(app, cx);
            // On the left the mouse and its battery, on the right what can be
            // set, starting with the chosen button.
            let mut left = vec![buttons(app, ui, at, cx)];
            left.extend(device::charge(app, s.battery_days, ui, at, cx));
            let panel = keys::panel(app, ui, at, window, cx);
            let mut right: Vec<_> = (panel.into_iter())
                .map(|panel| card(&ui.p).child(panel).into_any_element())
                .collect();
            right.extend(keys::changed(
                &app.input,
                keys::Changed::Buttons,
                ui,
                at,
                cx,
            ));
            let inside = device::settings(app, ui, at, window, cx);
            let pointer = windows(app, false, ui, at, window, cx);
            let mut below = Vec::new();
            // Beside a mouse with nothing to set inside there is room.
            match inside.is_empty() {
                true => right.push(pointer),
                false => below.push(pointer),
            }
            right.extend(inside);
            below.extend(makers(&app.input, ui, at, cx));
            vec![
                beside(left, right, s.text_factor(), cx),
                v_flex().gap_5().children(below).into_any_element(),
            ]
        }
        MouseView::Games => vec![games::render(app, ui, at, window, cx)],
    }
}

/// How wide the card with the drawing is.
const CARD: f32 = WIDE + 42.;

/// Two columns, or one under the other in a narrow window.
fn beside(left: Vec<AnyElement>, right: Vec<AnyElement>, text_factor: f32, cx: &App) -> AnyElement {
    let (columns, measure) = fitting_columns("mouse-columns", 2, 430. * text_factor, cx);
    let (left, right) = (
        v_flex().gap_5().children(left),
        v_flex().gap_5().min_w_0().children(right),
    );
    let both = div().relative().w_full().flex().gap_5().child(measure);
    if columns == 1 {
        return both.flex_col().child(left).child(right).into_any_element();
    }
    both.items_start()
        .child(left.flex_shrink_0().w(size_px(CARD)))
        .child(right.flex_1())
        .into_any_element()
}

/// The mouse to click on.
fn buttons(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let state = &app.input;
    let on = state.keys_of.all.on;
    let drawing = drawn(
        |button| {
            let of = Of::Button(button);
            let does = state.keys_of.does(of, When::Pressed).filter(|_| on);
            let chosen = state.keys_of.chosen.contains(&of);
            let colors = if chosen {
                Some((p.accent_fill, p.accent, p.on_accent))
            } else {
                does.map(|_| (p.raised.blend(p.accent.opacity(0.22)), p.accent, p.text))
            };
            Part {
                words: does.map_or(text::DOES[0][at].into(), |does| {
                    keys::note(&state.letters, does, at).into()
                }),
                words_color: does.map_or(p.muted, |_| p.accent_text),
                colors,
                chosen,
                // The left one always clicks: no hand could take it back.
                clicks: button != Button::Left,
            }
        },
        plugged(state),
        ui,
        at,
        cx,
    );
    let told = device::told(state, at, &p);
    let low = (state.device.power())
        .filter(|now| !now.charging && now.percent <= EMPTY_ENOUGH)
        .map(|now| text::LOW[at].replace("{n}", &now.percent.to_string()));
    card(&p)
        .gap_5()
        .child(
            headline(IconName::Mouse, told.name, told.words, &p).child(device::again(ui, at, cx)),
        )
        .children(low.map(|words| attention(words, &p)))
        .children(told.warning.map(|words| attention(words, &p)))
        .child(h_flex().justify_center().child(drawing))
        .children(told.facts)
        .child(body_text(text::BUTTONS_HINT[at], &p))
        .into_any_element()
}

/// The battery while it charges: the drawing shows it.
fn plugged(state: &InputState) -> Option<Battery> {
    let heard = state.device.heard.as_ref()?.as_ref().ok()?;
    heard.battery.filter(|battery| battery.charging)
}

/// A button of the drawing.
struct Part {
    /// Under its name.
    words: SharedString,
    words_color: Hsla,
    /// Its top, its edge and its sign; at rest without.
    colors: Option<(Hsla, Hsla, Hsla)>,
    chosen: bool,
    /// A click on its name chooses it.
    clicks: bool,
}

/// How big the drawing is, with the names beside the mouse.
const WIDE: f32 = 440.;
const TALL: f32 = 268.;
/// Where the name of each button is, from its top left corner.
const NAMES: [(Button, f32, f32); 5] = [
    (Button::Left, 0., 36.),
    (Button::Forward, 0., 98.),
    (Button::Back, 0., 160.),
    (Button::Middle, 312., 0.),
    (Button::Right, 312., 98.),
];
const NAME_WIDE: f32 = 128.;
const NAME_TALL: f32 = 48.;

/// The mouse seen from above, with the name of each button beside it.
fn drawn(
    mut part: impl FnMut(Button) -> Part,
    plugged: Option<Battery>,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let parts = NAMES.map(|(button, left, top)| (button, left, top, part(button)));
    let colors = Button::ALL.map(|button| {
        let part = (parts.iter()).find(|(one, ..)| *one == button);
        part.and_then(|(.., part)| part.colors)
    });
    let names = parts.map(|(button, left, top, part)| {
        let key = format!("mouse-{button:?}");
        let content = v_flex()
            .id(SharedString::from(key.clone()))
            .size_full()
            .px_3()
            .justify_center()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text::BUTTONS[button as usize][at]),
            )
            .child(
                div()
                    .truncate()
                    .text_xs()
                    .text_color(part.words_color)
                    .child(part.words),
            );
        let name = if part.clicks {
            let choose = cx.listener(move |this, _: &ClickEvent, _, cx| {
                keys::choose(this, Of::Button(button), false, cx);
            });
            let content = content.role(Role::Button).on_click(choose);
            choice_card(key, part.chosen, content, ui, cx)
        } else {
            content
                .rounded(px(R_TILE))
                .border_1()
                .border_color(part.colors.map_or(p.border, |(_, edge, _)| edge))
                .into_any_element()
        };
        div()
            .absolute()
            .left(size_px(left))
            .top(size_px(top))
            .w(size_px(NAME_WIDE))
            .h(size_px(NAME_TALL))
            .child(name)
    });
    div()
        .relative()
        .flex_shrink_0()
        .w(size_px(WIDE))
        .h(size_px(TALL))
        .child(
            canvas(
                |_, _, _| {},
                move |area, _, window, _| paint(area, colors, plugged.is_some(), &p, window),
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .children(plugged.map(|battery| {
            // Under the bolt.
            div()
                .absolute()
                .left(size_px(170.))
                .top(size_px(202.))
                .w(size_px(100.))
                .text_center()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.accent_text)
                .child(format!("{}%", battery.percent))
        }))
        .children(names)
}

/// Its body, its buttons and the lines to their names.
fn paint(
    area: Bounds<Pixels>,
    colors: [Option<(Hsla, Hsla, Hsla)>; 5],
    plugged: bool,
    p: &Palette,
    window: &mut Window,
) {
    let one = area.size.width / WIDE;
    let to = |x: f32, y: f32| area.origin + point(one * x, one * y);
    let of =
        |button: Button| colors[button as usize].unwrap_or((p.selected, p.border_strong, p.text));
    // Both sides are the same: the right one is the left one in a mirror.
    let shape =
        |points: &[[(f32, f32); 3]], from: (f32, f32), flipped: bool, line: Option<Pixels>| {
            let to = |(x, y): (f32, f32)| to(if flipped { WIDE - x } else { x }, y);
            let mut path = line.map_or_else(PathBuilder::fill, PathBuilder::stroke);
            path.move_to(to(from));
            for [a, b, end] in points {
                path.cubic_bezier_to(to(*end), to(*a), to(*b));
            }
            path.close();
            path.build().ok()
        };
    // Straight sides are curves too, with their handles on the way.
    let straight = |(ax, ay): (f32, f32), (bx, by): (f32, f32)| [(ax, ay), (bx, by), (bx, by)];
    let left = [
        [(182., 40.), (162., 62.), (161., 100.)],
        [(160., 124.), (167., 142.), (166., 164.)],
        [(164., 222.), (186., 258.), (220., 258.)],
    ];
    let right = [
        [(254., 258.), (276., 222.), (274., 164.)],
        [(273., 142.), (280., 124.), (279., 100.)],
        [(278., 62.), (258., 40.), (220., 40.)],
    ];
    let body: Vec<_> = left.into_iter().chain(right).collect();
    // Its shadow on the table.
    let table = Bounds::new(to(164., 60.), size(one * 112., one * 196.));
    let mut shadows = p.card_shadow();
    let edge = if plugged {
        shadows.push(BoxShadow {
            color: p.accent.opacity(0.35),
            offset: point(px(0.), px(0.)),
            blur_radius: one * 22.,
            spread_radius: px(0.),
            inset: false,
        });
        (Some(px(2.5)), p.accent)
    } else {
        (Some(px(1.5)), p.border_strong)
    };
    window.paint_drop_shadows(table, Corners::all(one * 56.), &shadows);
    for (line, color) in [(None, p.raised), edge] {
        if let Some(path) = shape(&body, (220., 40.), false, line) {
            window.paint_path(path, color);
        }
    }
    // The two big buttons, a hair inside the body.
    let button = [
        [(184., 43.), (165., 64.), (164., 101.)],
        straight((164., 101.), (164., 122.)),
        [(180., 133.), (202., 136.), (218.5, 136.)],
        straight((218.5, 136.), (218.5, 42.5)),
    ];
    for (which, flipped) in [(Button::Left, false), (Button::Right, true)] {
        let (top, edge, _) = of(which);
        for (line, color) in [(None, top), (Some(px(1.)), edge)] {
            if let Some(path) = shape(&button, (218.5, 42.5), flipped, line) {
                window.paint_path(path, color);
            }
        }
    }
    if plugged {
        // In the palm, 40 high.
        let corner = |(x, y): (f32, f32)| to(220. + x * 5., 172. + y * 5.);
        let mut bolt = PathBuilder::fill();
        bolt.move_to(corner(BOLT[0]));
        for one in &BOLT[1..] {
            bolt.line_to(corner(*one));
        }
        bolt.close();
        if let Ok(bolt) = bolt.build() {
            window.paint_path(bolt, p.accent);
        }
    }
    let mut round = |x: f32, y: f32, wide: f32, tall: f32, color: Hsla, edge: Hsla| {
        let area = Bounds::new(to(x, y), size(one * wide, one * tall));
        let corners = Corners::all(one * (wide.min(tall) / 2.));
        window.paint_quad(quad(area, corners, color, px(1.), edge, BorderStyle::Solid));
    };
    // The wheel in its slot.
    let (wheel, edge, sign) = of(Button::Middle);
    round(210., 56., 20., 60., p.background, p.border_strong);
    round(213.5, 66., 13., 40., wheel, edge);
    for ridge in 0..5 {
        round(
            216.5,
            73. + ridge as f32 * 6.,
            7.,
            1.5,
            sign.opacity(0.45),
            sign.opacity(0.),
        );
    }
    for (which, x, y) in [(Button::Forward, 157., 126.), (Button::Back, 159.5, 157.)] {
        let (top, edge, _) = of(which);
        round(x, y, 8., 28., top, edge);
    }
    // The lines from the names, each with its end on the button.
    let ends: [(Button, &[(f32, f32)]); 5] = [
        (Button::Left, &[(NAME_WIDE, 60.), (142., 60.), (188., 84.)]),
        (
            Button::Forward,
            &[(NAME_WIDE, 122.), (142., 122.), (160., 138.)],
        ),
        (
            Button::Back,
            &[(NAME_WIDE, 184.), (142., 184.), (163., 172.)],
        ),
        (Button::Middle, &[(312., 24.), (220., 24.), (220., 62.)]),
        (Button::Right, &[(312., 122.), (298., 122.), (252., 84.)]),
    ];
    for (which, way) in ends {
        let color = colors[which as usize].map_or(p.dim, |(_, edge, _)| edge);
        let mut line = PathBuilder::stroke(px(1.25));
        for (step, (x, y)) in way.iter().enumerate() {
            if step == 0 {
                line.move_to(to(*x, *y));
            } else {
                line.line_to(to(*x, *y));
            }
        }
        if let Ok(line) = line.build() {
            window.paint_path(line, color);
        }
        if let Some((x, y)) = way.last() {
            let dot = Bounds::new(to(x - 3., y - 3.), size(one * 6., one * 6.));
            window.paint_quad(quad(
                dot,
                Corners::all(one * 3.),
                color,
                px(1.),
                p.surface,
                BorderStyle::Solid,
            ));
        }
    }
}

fn test(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Vec<AnyElement> {
    let p = ui.p;
    let state = &app.input;
    let test = &state.mouse;
    let drawing = drawn(
        |button| {
            let which = button as usize;
            let switch = &test.buttons[which];
            let mut words = match switch.presses {
                1 => text::HEARD_ONE[at].into(),
                n => text::HEARD_MANY[at].replace("{n}", &n.to_string()),
            };
            let bad = switch.bounces > 0;
            if bad {
                let double = text::DOUBLE[at].replace("{n}", &switch.bounces.to_string());
                words = format!("{words} · {double}");
            }
            Part {
                words: words.into(),
                words_color: if bad { p.danger_text } else { p.muted },
                colors: board::marks(test.held[which], Some(switch), &p),
                chosen: false,
                clicks: false,
            }
        },
        plugged(state),
        ui,
        at,
        cx,
    );
    let used = *test != MouseTest::default();
    let turned = test.up + test.down > 0;
    let skips = text::WHEEL_SKIPS[at].replace("{n}", &test.skips.to_string());
    // In the empty corner of the drawing, under the names on its right.
    let wheel = v_flex()
        .absolute()
        .left(size_px(NAMES[4].1))
        .top(size_px(172.))
        .w(size_px(NAME_WIDE))
        .px_3()
        .gap_1()
        .child(eyebrow(text::WHEEL[at], &p))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("↑ {}   ↓ {}", test.up, test.down)),
        )
        .when(turned, |one| {
            let bad = test.skips > 0;
            let color = if bad { p.danger_text } else { p.muted };
            one.child(div().text_xs().text_color(color).child(skips))
        });
    let words = text::MOUSE_TEXT[at];
    // One panel with everything: while it listens the wheel doesn't move the
    // page, so nothing can wait further down.
    let hero = card(&p)
        .gap_5()
        .child(test_head(state, Hearing::Mouse, words, used, ui, at, cx))
        .child(
            h_flex()
                .flex_wrap()
                .gap_8()
                .items_start()
                .child(drawing.child(wheel))
                .child(pace(state, at, &p).flex_1().min_w(size_px(300.))),
        )
        .child(div().text_xs().text_color(p.muted).child(format!(
            "{} {}",
            text::DOUBLE_TEXT[at],
            text::DELAY_WHOLE[at]
        )));
    vec![hero.into_any_element()]
}

/// How often the mouse really speaks, how even it is and the wait it adds.
fn pace(state: &InputState, at: usize, p: &Palette) -> Div {
    let rate = &state.mouse.rate;
    let pace = rate.pace();
    let number = |value: f32, digits: usize| {
        let number = format!("{value:.digits$}");
        if at == 0 {
            number.replace('.', ",")
        } else {
            number
        }
    };
    let none = || "–".to_string();
    // What the mouse is set to, when the app can read it.
    let set = (state.device.heard.as_ref())
        .and_then(|heard| heard.as_ref().ok())
        .and_then(|heard| heard.dials.get(&afla_core::mouse::Dial::Rate).copied())
        .map(|set| text::RATE_SET[at].replace("{n}", &set.to_string()));
    let best = rate
        .best
        .map(|best| text::RATE_BEST[at].replace("{n}", &number(best, 0)));
    let best = [best, set].into_iter().flatten().collect::<Vec<_>>();
    let worst = pace.map(|pace| text::PACE_WORST[at].replace("{n}", &number(pace.worst, 1)));
    let tiles = [
        (
            text::RATE[at],
            rate.now
                .map_or_else(none, |now| format!("{} Hz", number(now, 0))),
            best.join(" · "),
            false,
        ),
        (
            text::PACE_USUAL[at],
            pace.map_or_else(none, |pace| format!("{} ms", number(pace.usual, 2))),
            worst.unwrap_or_default(),
            false,
        ),
        (
            text::PACE_MISSING[at],
            pace.map_or_else(none, |pace| format!("{}%", number(pace.missing, 1))),
            text::PACE_MISSING_TEXT[at].into(),
            pace.is_some_and(|pace| pace.missing >= 5.),
        ),
        (
            text::DELAY[at],
            // A movement waits on average half of the time between two signals.
            pace.map_or_else(none, |pace| format!("{} ms", number(pace.usual / 2., 2))),
            text::DELAY_TEXT[at].into(),
            false,
        ),
    ];
    let tiles = tiles.map(|(name, value, note, bad)| {
        v_flex()
            .p_3()
            .gap_1()
            .rounded(px(R_TILE))
            .border_1()
            .border_color(p.border)
            .bg(p.background)
            .child(div().text_xs().text_color(p.muted).child(name))
            .child(section_title(value).when(bad, |value| value.text_color(p.danger_text)))
            .child(div().text_xs().text_color(p.muted).child(note))
    });
    let history = rate.history();
    let top = history.iter().copied().fold(125., f32::max);
    let bars = h_flex()
        .w_full()
        .h(size_px(48.))
        .items_end()
        .gap(px(2.))
        .border_b_1()
        .border_color(p.border)
        .children(history.map(|value| {
            div()
                .flex_1()
                .min_w_0()
                .h(relative(value / top))
                .rounded_t(px(2.))
                .bg(p.accent.opacity(0.75))
        }));
    let words = text::PACE_CHART[at].replace("{n}", &number(top, 0));
    v_flex()
        .gap_3()
        .child(div().grid().grid_cols(2).gap_3().children(tiles))
        .child(bars)
        .child(div().text_xs().text_color(p.muted).child(words))
}
