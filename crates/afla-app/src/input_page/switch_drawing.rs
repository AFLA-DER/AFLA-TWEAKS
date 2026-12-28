//! A magnetic switch cut in half, with its key pressed to where it acts. The
//! key goes up and down with the mouse, and its number with it.

use afla_core::magnetic::{LEAST, MOST, TRAVEL};

use super::device::millimeters;
use super::magnetic::Part;
use super::reel::{self, Target};
use super::*;

const WIDE: f32 = 264.;
const TALL: f32 = 262.;
/// The middle of the key, and where its foot is at rest.
const MIDDLE: f32 = 92.;
const REST: f32 = 58.;
/// A tenth of a millimeter.
const TENTH: f32 = 1.9;
const STEM: f32 = 104.;
/// The box around the stem, and the board it stands on.
const CASE: f32 = 140.;
const FLOOR: f32 = 244.;
const RULER: f32 = 190.;

fn down(depth: u32) -> f32 {
    REST + depth as f32 * TENTH
}

/// A point of the way being dragged, where from and what it was.
#[derive(Clone, Copy)]
pub struct Drag {
    part: Part,
    from: Pixels,
    was: u32,
    /// Its value before, and whether it changed since: a click alone must not
    /// give all the chosen keys what the first one has.
    old: u32,
    moved: bool,
}

/// `marks` are the points where something happens, the first one the depth of
/// the key; `rapid`: how far down it counts again and how far up it lets go.
pub fn render(
    marks: Vec<(Part, u32)>,
    rapid: Option<(u32, u32)>,
    sign: String,
    state: &magnetic::Magnetic,
    at: usize,
    p: Palette,
    cx: &mut Context<AflaApp>,
) -> Div {
    let dragged = state.drag.map(|drag| drag.part);
    let depth = (marks.iter())
        .find(|(part, _)| Some(*part) == dragged)
        .or(marks.first())
        .map_or(0, |(_, depth)| *depth);
    let area = state.area.clone();
    let measure = canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {});
    let lines: Vec<u32> = marks.iter().map(|(_, depth)| *depth).collect();
    let picture = canvas(
        |_, _, _| {},
        move |area, _, window, _| paint(area, depth, &lines, rapid, &p, window),
    );
    let text = |left: f32, middle: f32, wide: f32| {
        div()
            .absolute()
            .left(size_px(left))
            .top(size_px(middle - 9.))
            .w(size_px(wide))
            .h(size_px(18.))
            .flex()
            .items_center()
    };
    // Not where the line of a point passes.
    let free = |one: &u32| marks.iter().all(|(_, depth)| depth.abs_diff(one * 10) > 3);
    let whole: Vec<u32> = (0..=u32::from(TRAVEL / 10)).filter(free).collect();
    let millimeter = whole.into_iter().map(|one| {
        text(RULER - 26., down(one * 10), 14.)
            .justify_end()
            .text_xs()
            .text_color(p.dim)
            .child(one.to_string())
    });
    // Close numbers move apart.
    let mut sorted: Vec<u32> = marks.iter().map(|(_, depth)| *depth).collect();
    sorted.sort_unstable();
    sorted.dedup();
    let mut last = f32::MIN;
    let numbers = sorted.into_iter().map(|depth| {
        last = down(depth).max(last + 16.);
        text(RULER + 14., last, WIDE - RULER - 14.)
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .child(millimeters(depth, at))
    });
    let start = cx.listener(move |this, event: &MouseDownEvent, _, cx| {
        let state = &mut this.input.magnetic;
        let area = state.area.get();
        let one = area.size.width / WIDE;
        let place = |from: Pixels, start: Pixels| (from - start) / one;
        let y = place(event.position.y, area.top());
        let near = |(_, depth): &&(Part, u32)| (down(*depth) - y).abs() as u32;
        let Some((part, old)) = marks.iter().min_by_key(near).copied() else {
            return;
        };
        // On the ruler the point goes where the click is.
        let on_ruler = place(event.position.x, area.left()) > RULER - 28.;
        let there = ((y - REST) / TENTH)
            .round()
            .clamp(LEAST.into(), MOST.into()) as u32;
        let was = if on_ruler { there } else { old };
        state.drag = Some(Drag {
            part,
            from: event.position.y,
            was,
            old,
            moved: was != old,
        });
        if was != old {
            reel::slide(&Target::Switch(part), was, false, cx);
        }
        cx.notify();
    });
    let moved = |app: &mut AflaApp, y: Pixels, let_go: bool, cx: &mut Context<AflaApp>| {
        let state = &mut app.input.magnetic;
        let Some(mut drag) = state.drag else { return };
        let one = state.area.get().size.width / WIDE;
        let by = ((y - drag.from) / one / TENTH).round();
        let value = (drag.was as f32 + by).clamp(LEAST.into(), MOST.into()) as u32;
        drag.moved |= value != drag.old;
        state.drag = (!let_go).then_some(drag);
        let target = Target::Switch(drag.part);
        match drag.moved {
            true if let_go && value == drag.old => reel::let_be(&target, cx),
            true => reel::slide(&target, value, let_go, cx),
            false => {}
        }
        cx.notify();
    };
    let end =
        move |this: &mut AflaApp,
              event: &MouseUpEvent,
              _: &mut Window,
              cx: &mut Context<AflaApp>| moved(this, event.position.y, true, cx);
    let drawing = div()
        .id("switch-drawing")
        .relative()
        .w(size_px(WIDE))
        .h(size_px(TALL))
        .cursor_row_resize()
        .child(picture.absolute().size_full())
        .child(measure.absolute().size_full())
        .child(
            text(MIDDLE - 46., down(depth) - 26., 92.)
                .justify_center()
                .font_weight(FontWeight::SEMIBOLD)
                .child(div().truncate().child(sign)),
        )
        .children(millimeter)
        .children(numbers)
        .on_mouse_down(MouseButton::Left, start)
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            // Let go of out of the window, it still counts.
            let held = event.pressed_button == Some(MouseButton::Left);
            moved(this, event.position.y, !held, cx);
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(end))
        .on_mouse_up_out(MouseButton::Left, cx.listener(end));
    v_flex()
        .flex_shrink_0()
        .w(size_px(WIDE))
        .gap_2()
        .child(drawing)
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(text::SWITCH_DRAG[at]),
        )
}

fn paint(
    area: Bounds<Pixels>,
    depth: u32,
    marks: &[u32],
    rapid: Option<(u32, u32)>,
    p: &Palette,
    window: &mut Window,
) {
    let one = area.size.width / WIDE;
    let to = |x: f32, y: f32| area.origin + point(one * x, one * y);
    let slab = |window: &mut Window, [x, y, wide, tall]: [f32; 4], round, color, edge| {
        let area = Bounds::new(to(x, y), size(one * wide, one * tall));
        let corners = Corners::all(one * round);
        window.paint_quad(quad(area, corners, color, px(1.), edge, BorderStyle::Solid));
    };
    let line = |window: &mut Window, points: &[(f32, f32)], wide: f32, color: Hsla| {
        let mut line = PathBuilder::stroke(px(wide));
        for (step, (x, y)) in points.iter().enumerate() {
            match step {
                0 => line.move_to(to(*x, *y)),
                _ => line.line_to(to(*x, *y)),
            }
        }
        if let Ok(line) = line.build() {
            window.paint_path(line, color);
        }
    };
    let clear = p.border.opacity(0.);
    // The board with the sensor that feels the magnet.
    slab(
        window,
        [16., FLOOR, 152., 9.],
        2.,
        p.green.opacity(0.35),
        clear,
    );
    slab(
        window,
        [MIDDLE - 9., FLOOR + 2., 18., 5.],
        1.5,
        p.accent,
        clear,
    );
    // The case and the room inside it.
    let tall = FLOOR - CASE;
    slab(
        window,
        [MIDDLE - 58., CASE, 116., tall],
        8.,
        p.raised,
        p.border_strong,
    );
    let inside = [MIDDLE - 27., CASE, 54., tall - 5.];
    slab(window, inside, 4., p.background, p.border);
    let foot = down(depth);
    let end = foot + STEM;
    // The spring, shorter the more it is pressed.
    let floor = FLOOR - 6.;
    let turns = 9;
    let coil = |step: i32| {
        let side = if step % 2 == 0 { -19. } else { 19. };
        let part = step as f32 / turns as f32;
        (MIDDLE + side, end + (floor - end) * part)
    };
    let coils: Vec<_> = (0..=turns).map(coil).collect();
    line(window, &coils, 1.5, p.muted);
    // The stem with its magnet.
    slab(
        window,
        [MIDDLE - 15., foot - 6., 30., STEM + 6.],
        3.,
        p.selected,
        p.border_strong,
    );
    slab(
        window,
        [MIDDLE - 11., end - 17., 22., 13.],
        2.,
        p.accent,
        clear,
    );
    // The key, and where it is at rest.
    let cap = |foot: f32, line: Option<Pixels>| {
        let mut cap = line.map_or_else(PathBuilder::fill, PathBuilder::stroke);
        let (top, half, half_top, round) = (foot - 42., 64., 50., 7.);
        cap.move_to(to(MIDDLE - half, foot));
        cap.line_to(to(MIDDLE - half_top - 2., top + round));
        cap.curve_to(
            to(MIDDLE - half_top + round, top),
            to(MIDDLE - half_top, top),
        );
        cap.line_to(to(MIDDLE + half_top - round, top));
        cap.curve_to(
            to(MIDDLE + half_top + 2., top + round),
            to(MIDDLE + half_top, top),
        );
        cap.line_to(to(MIDDLE + half, foot));
        cap.close();
        cap.build().ok()
    };
    if let Some(rest) = cap(REST, Some(px(1.))) {
        window.paint_path(rest, p.border_strong.opacity(0.7));
    }
    let light = if p.is_dark { p.selected } else { p.surface };
    for (width, color) in [(None, light), (Some(px(1.5)), p.accent)] {
        if let Some(cap) = cap(foot, width) {
            window.paint_path(cap, color);
        }
    }
    // The ruler, a mark every half millimeter.
    line(
        window,
        &[(RULER, down(0)), (RULER, down(TRAVEL.into()))],
        1.,
        p.border_strong,
    );
    for half in 0..=TRAVEL / 5 {
        let y = down(u32::from(half) * 5);
        let long = if half % 2 == 0 { 8. } else { 5. };
        line(
            window,
            &[(RULER - long, y), (RULER, y)],
            1.,
            p.border_strong,
        );
    }
    // Up to where it lets go and down to where it counts again.
    if let Some((press, release)) = rapid {
        let y = down(depth);
        let (up, below) = (release as f32 * TENTH, press as f32 * TENTH);
        let top = (y - up).max(REST);
        slab(
            window,
            [RULER - 4., top, 8., y - top],
            0.,
            p.green.opacity(0.6),
            clear,
        );
        let below = below.min(down(TRAVEL.into()) - y);
        slab(
            window,
            [RULER - 4., y, 8., below],
            0.,
            p.accent.opacity(0.45),
            clear,
        );
    }
    for depth in marks {
        let y = down(*depth);
        line(window, &[(MIDDLE + 64., y), (RULER, y)], 1.25, p.accent);
        slab(
            window,
            [RULER - 5., y - 5., 10., 10.],
            5.,
            p.accent,
            p.surface,
        );
    }
}
