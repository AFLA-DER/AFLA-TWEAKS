//! Where a macro clicks: a picture of its window, or of the screens, taken
//! once and kept only in memory. A gesture on it is a step of the macro.
//! Nothing outside the app is listened to.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use afla_core::macros::{Act, Button, Point as Place};
use afla_system::macro_player::Trouble;
use afla_system::program_window::{Picture, Window as ProgramWindow};

use super::*;

/// A press that moves less than this is a click, not a drag.
const STILL: f32 = 6.;
const DRAG_MS: u32 = 300;
/// A game can look at the mouse only once a frame: this is three of them at 60 a
/// second.
const HOLD_MS: u32 = 50;
const TALLEST: f32 = 520.;

/// A picture, and what is being done on it.
pub struct View {
    image: Arc<Image>,
    corner: Place,
    size: (i32, i32),
    /// Where it is drawn.
    area: Rc<Cell<Bounds<Pixels>>>,
    /// The button that is down, and where it went down.
    pressed: Option<(Button, Point<Pixels>)>,
    /// The pointer while a button is down.
    pointer: Point<Pixels>,
}

impl View {
    fn place(&self, at: Point<Pixels>) -> Place {
        let area = self.area.get();
        let part = |at: Pixels, from: Pixels, of: Pixels, real: i32| {
            let part = ((at - from) / of.max(px(1.))).clamp(0., 1.);
            ((part * real as f32) as i32).min(real - 1)
        };
        Place {
            x: self.corner.x + part(at.x, area.origin.x, area.size.width, self.size.0),
            y: self.corner.y + part(at.y, area.origin.y, area.size.height, self.size.1),
        }
    }

    /// The part of the picture where a place is.
    fn part(&self, place: Place) -> (f32, f32) {
        (
            (place.x - self.corner.x) as f32 / self.size.0 as f32,
            (place.y - self.corner.y) as f32 / self.size.1 as f32,
        )
    }

    fn drags(&self) -> bool {
        self.pressed.is_some_and(|(_, from)| {
            let far = self.pointer - from;
            f32::from(far.x).hypot(f32::from(far.y)) > STILL
        })
    }

    pub fn drop_picture(&self, cx: &mut App) {
        self.image.clone().remove_asset(cx);
    }
}

pub fn trouble(trouble: &Trouble, at: usize) -> String {
    match trouble {
        Trouble::NotOpen => text::NOT_OPEN[at].into(),
        Trouble::Minimized => text::MINIMIZED[at].into(),
        Trouble::Refused => text::AS_ADMIN[at].into(),
        Trouble::Failed(why) => why.clone(),
    }
}

/// Takes the picture, again if there was one.
pub fn look(app: &mut AflaApp, window: &Window, cx: &mut Context<AflaApp>) {
    let Some(draft) = &mut app.input.draft else {
        return;
    };
    let target = (draft.one.target.as_ref()).map(|one| (one.file.clone(), one.folder));
    let own = crate::tray_menu::hwnd(window).unwrap_or_default();
    let made_up = dev_env("AFLA_DEV_INPUT").is_some();
    let task = cx.background_executor().spawn(async move {
        match target {
            // Development builds only: never what is on the user's screen.
            _ if made_up => ProgramWindow::own(own).picture(),
            Some((file, folder)) => {
                ProgramWindow::find(&file, folder).and_then(ProgramWindow::picture)
            }
            None => Picture::of_screens(own),
        }
    });
    cx.spawn(async move |this, cx| {
        let taken = task.await;
        let _ = this.update(cx, |this, cx| {
            let Some(draft) = &mut this.input.draft else {
                return;
            };
            if let Some(old) = draft.view.take() {
                old.drop_picture(cx);
            }
            match taken {
                Ok(picture) => {
                    draft.view = Some(View {
                        image: Arc::new(Image::from_bytes(ImageFormat::Png, picture.png)),
                        corner: picture.corner,
                        size: picture.size,
                        area: Default::default(),
                        pressed: None,
                        pointer: Default::default(),
                    });
                }
                Err(why) => {
                    let words = trouble(&why, crate::i18n::at(cx));
                    settings_store::show_notice(cx, words.into(), false);
                }
            }
            cx.notify();
        });
    })
    .detach();
}

fn press(app: &mut AflaApp, event: &MouseDownEvent, cx: &mut Context<AflaApp>) {
    let button = match event.button {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
        MouseButton::Middle => Button::Middle,
        MouseButton::Navigate(_) => return,
    };
    if let Some(view) = app.input.draft.as_mut().and_then(|one| one.view.as_mut()) {
        view.pressed = Some((button, event.position));
        view.pointer = event.position;
        cx.stop_propagation();
        cx.notify();
    }
}

/// The button comes up: the gesture is whole, and it is a step.
fn release(app: &mut AflaApp, event: &MouseUpEvent, cx: &mut Context<AflaApp>) {
    let Some(draft) = &mut app.input.draft else {
        return;
    };
    let Some(view) = &mut draft.view else {
        return;
    };
    view.pointer = event.position;
    let drags = view.drags();
    let Some((button, from)) = view.pressed.take() else {
        return;
    };
    let (from, to) = (view.place(from), view.place(event.position));
    // Not only a new step: the places of the chosen one.
    if draft.replacing {
        let chosen = draft.chosen.clone();
        // A click for a drag: the page goes on asking for one.
        let is_drag = |at: &usize| {
            let act = draft.one.strokes.get(*at).map(|one| one.act);
            matches!(act, Some(Act::Drag { .. }))
        };
        draft.replacing = !drags && !chosen.is_empty() && chosen.iter().all(is_drag);
        let all = |one: &mut Macro| {
            for step in chosen {
                replace(one, step, from, to, drags);
            }
        };
        macros::change(app, all, cx);
        cx.notify();
        return;
    }
    if drags {
        let act = Act::Drag {
            drag: button,
            from,
            to,
            ms: DRAG_MS,
        };
        macros::add(app, act, cx);
        return;
    }
    // The second click of a double one makes the first double.
    let only = draft.only();
    let before = only.and_then(|at| draft.one.strokes.get(at));
    let more = match before.map(|one| one.act) {
        Some(Act::Click { click, times, .. }) if click == button && event.click_count > 1 => {
            (times < 3).then_some(times + 1)
        }
        _ => None,
    };
    if let (Some(more), Some(chosen)) = (more, only) {
        let grow = move |one: &mut Macro| {
            if let Act::Click { times, .. } = &mut one.strokes[chosen].act {
                *times = more;
            }
        };
        macros::change(app, grow, cx);
        return;
    }
    macros::add(app, click(button, 1, Some(from)), cx);
}

pub fn click(click: Button, times: u8, at: Option<Place>) -> Act {
    Act::Click {
        click,
        times,
        hold_ms: HOLD_MS,
        at,
    }
}

fn replace(one: &mut Macro, step: usize, from: Place, to: Place, drags: bool) {
    let Some(stroke) = one.strokes.get_mut(step) else {
        return;
    };
    match &mut stroke.act {
        Act::Click { at, .. } | Act::Wheel { at, .. } => *at = Some(from),
        Act::Move { go, .. } => *go = from,
        Act::Drag {
            from: start,
            to: end,
            ..
        } if drags => (*start, *end) = (from, to),
        Act::Drag { .. } | Act::Key { .. } => {}
    }
}

/// The line of a drag and its tip, which tells where it ends.
fn arrow(from: Point<Pixels>, to: Point<Pixels>) -> [Option<Path>; 2] {
    const TIP: f32 = 12.;
    let way = to - from;
    let long = f32::from(way.x).hypot(f32::from(way.y));
    if long < 1. {
        return [None, None];
    }
    let (x, y) = (f32::from(way.x) / long, f32::from(way.y) / long);
    let tip = TIP.min(long);
    let foot = to - point(px(x * tip), px(y * tip));
    let side = point(px(-y * tip * 0.5), px(x * tip * 0.5));
    let mut line = PathBuilder::stroke(px(2.5));
    line.move_to(from);
    line.line_to(foot);
    let mut head = PathBuilder::fill();
    head.move_to(to);
    head.line_to(foot + side);
    head.line_to(foot - side);
    head.close();
    [line.build().ok(), head.build().ok()]
}

/// The picture with the places of the steps on it.
pub fn render(draft: &macros::Draft, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Option<Div> {
    let p = ui.p;
    let view = draft.view.as_ref()?;
    let area = view.area.clone();
    let mut lines: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut marks = Vec::new();
    for (step, stroke) in draft.one.strokes.iter().enumerate() {
        let places = stroke.act.places();
        if let [from, to] = places[..] {
            let ((a, b), (c, d)) = (view.part(from), view.part(to));
            lines.push((a, b, c, d));
        }
        let Some((x, y)) = places.first().map(|place| view.part(*place)) else {
            continue;
        };
        let chosen = draft.chosen.contains(&step);
        marks.push(
            div()
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .ml(size_px(-10.))
                .mt(size_px(-10.))
                .size(size_px(20.))
                .rounded_full()
                .border_2()
                .border_color(gpui_kit::white())
                .bg(if chosen { p.accent } else { gpui_kit::black() })
                .flex()
                .items_center()
                .justify_center()
                .text_size(text_px(10.))
                .font_weight(FontWeight::BOLD)
                .text_color(gpui_kit::white())
                .child((step + 1).to_string()),
        );
    }
    let now = view.pressed.filter(|_| view.drags());
    let now = now.map(|(_, from)| (from, view.pointer));
    let color = p.accent;
    // Also says where the picture is.
    let drawn = canvas(
        move |bounds, _, _| area.set(bounds),
        move |bounds, _, window, _| {
            let on = |x: f32, y: f32| {
                bounds.origin + point(bounds.size.width * x, bounds.size.height * y)
            };
            let all = (lines.iter()).map(|(a, b, c, d)| (on(*a, *b), on(*c, *d)));
            for (from, to) in all.chain(now) {
                for path in arrow(from, to).into_iter().flatten() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    let shape = view.size.0 as f32 / view.size.1.max(1) as f32;
    let picture = div()
        .id("macro-picture")
        .relative()
        .w_full()
        .aspect_ratio(shape)
        .overflow_hidden()
        .rounded(px(R_CONTROL))
        .border_1()
        .border_color(p.border_strong)
        .cursor(CursorStyle::Crosshair)
        .child(img(view.image.clone()).size_full())
        .child(drawn)
        .children(marks)
        .on_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, _, cx| {
            press(this, event, cx);
        }))
        .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
            let view = this.input.draft.as_mut().and_then(|one| one.view.as_mut());
            if let Some(view) = view.filter(|view| view.pressed.is_some()) {
                view.pointer = event.position;
                cx.notify();
            }
        }));
    let picture = [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
        .into_iter()
        .fold(picture, |picture, button| {
            let up = |this: &mut AflaApp,
                      event: &MouseUpEvent,
                      _: &mut Window,
                      cx: &mut Context<AflaApp>| release(this, event, cx);
            picture
                .on_mouse_up(button, cx.listener(up))
                .on_mouse_up_out(button, cx.listener(up))
        });
    let words = if draft.replacing {
        text::PLACE_AGAIN
    } else {
        text::GESTURES
    };
    Some(
        v_flex()
            .gap_3()
            .child(body_text(words[at], &p))
            // The limit is around it: its height follows its own width.
            .child(
                div()
                    .w_full()
                    .max_w(size_px(TALLEST * shape))
                    .child(picture),
            )
            .child(
                h_flex()
                    .gap_3()
                    .child(small_button(
                        "macro-look-again",
                        text::LOOK_AGAIN[at],
                        Some(IconName::RefreshCw),
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, window, cx| look(this, window, cx)),
                        ui,
                        cx,
                    ))
                    .child(small_button(
                        "macro-look-close",
                        text::LOOK_CLOSE[at],
                        None,
                        ButtonKind::Ghost,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            if let Some(draft) = &mut this.input.draft {
                                draft.close_picture(cx);
                                cx.notify();
                            }
                        }),
                        ui,
                        cx,
                    )),
            ),
    )
}

#[cfg(test)]
mod tests {
    // Not everything: gpui has a `test` of its own.
    use super::{
        Act, Arc, Bounds, Button, Cell, Image, ImageFormat, Macro, Place, Rc, View, click, point,
        px, replace,
    };

    fn view(corner: Place, size: (i32, i32)) -> View {
        let area = Bounds::new(point(px(100.), px(50.)), gpui_kit::size(px(400.), px(200.)));
        View {
            image: Arc::new(Image::from_bytes(ImageFormat::Png, Vec::new())),
            corner,
            size,
            area: Rc::new(Cell::new(area)),
            pressed: None,
            pointer: Default::default(),
        }
    }

    #[test]
    fn a_place_on_the_picture_is_the_one_in_the_window() {
        let view = view(Place { x: -1920, y: 0 }, (3840, 1080));
        let place = view.place(point(px(300.), px(150.)));
        assert_eq!(place, Place { x: 0, y: 540 });
        assert_eq!(view.part(place), (0.5, 0.5));
        // Outside, the nearest edge.
        let far = view.place(point(px(9000.), px(0.)));
        assert_eq!(far, Place { x: 1919, y: 0 });
    }

    #[test]
    fn a_small_move_is_still_a_click() {
        let mut view = view(Place::default(), (400, 200));
        let from = point(px(200.), px(100.));
        view.pressed = Some((Button::Left, from));
        view.pointer = from + point(px(3.), px(3.));
        assert!(!view.drags());
        view.pointer = from + point(px(30.), px(3.));
        assert!(view.drags());
    }

    #[test]
    fn a_new_place_goes_to_the_step_it_is_for() {
        let [here, there] = [1, 2].map(|at| Place { x: at, y: at });
        let mut one = Macro::default();
        one.insert_act(click(Button::Left, 2, None), None);
        let drag = Act::Drag {
            drag: Button::Left,
            from: here,
            to: here,
            ms: 90,
        };
        one.insert_act(drag, None);
        replace(&mut one, 0, there, there, false);
        assert_eq!(one.strokes[0].act.places(), [there]);
        // A drag needs a drag.
        replace(&mut one, 1, there, there, false);
        assert_eq!(one.strokes[1].act, drag);
        replace(&mut one, 1, here, there, true);
        assert_eq!(one.strokes[1].act.places(), [here, there]);
    }
}
