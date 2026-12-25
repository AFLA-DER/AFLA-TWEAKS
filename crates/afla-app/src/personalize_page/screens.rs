//! The screens of this PC as one drawing, all in view at once: each one can
//! be dragged beside another, made bigger or smaller by its corner, and
//! turned. Windows changes only with "Apply": the arrangement is tried and
//! goes back by itself unless it is kept in time (the user's request,
//! 24/12/2026).

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use afla_core::look::{Screen, Wallpaper};
use afla_core::originals::Original;
use afla_core::screens::{Placed, Turn, around, arrange, settle};
use afla_system::display::layout::{self, Spot};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{BACKGROUND, Read, laid, note, reload};
use crate::app::AflaApp;
use crate::i18n::personalize as text;
use crate::settings_store::{self, change_with_original};
use crate::widgets::{
    ButtonKind, R_CONTROL, R_TILE, Ui, button, eyebrow, segmented, size_px, small_button,
};

/// An arrangement tried and not kept goes back after this long.
const KEEP_FOR: Duration = Duration::from_secs(15);
/// The part of the drawing the screens take: the rest is room to drag them.
const FILLED: f32 = 0.78;
/// Which of the originals is the arrangement.
pub const KEY: &str = "screens";

/// Where a drawing is: each has its own size.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Spotted {
    Page,
    Large,
    Window,
}

/// A screen held with the mouse.
struct Drag {
    index: usize,
    /// By its corner: it changes size.
    corner: bool,
    from: Point<Pixels>,
    start: Vec<Placed>,
    /// Pixels of the drawing for a pixel of the desktop.
    scale: f32,
}

struct Trial {
    until: Instant,
    /// The arrangement before, and the one tried.
    before: Vec<Placed>,
    now: Vec<Placed>,
}

#[derive(Default)]
pub struct Arranging {
    /// The arrangement drawn and not applied yet.
    draft: Option<Vec<Placed>>,
    chosen: usize,
    drag: Option<Drag>,
    busy: bool,
    trial: Option<Trial>,
    /// The size of each drawing, once drawn.
    sizes: [Rc<Cell<Size<Pixels>>>; 3],
}

impl Arranging {
    /// An arrangement waits for a yes: nothing else may switch the screens.
    pub fn on_trial(&self) -> bool {
        self.trial.is_some() || self.busy
    }
}

fn spots(app: &AflaApp) -> &[Spot] {
    app.look.read.as_ref().map_or(&[], |read| &read.spots)
}

fn in_use(spots: &[Spot]) -> Vec<Placed> {
    spots.iter().map(|spot| spot.now.clone()).collect()
}

/// The arrangement drawn: the one being made, or Windows' own.
fn drawn(app: &AflaApp) -> Vec<Placed> {
    let spots = spots(app);
    match &app.look.arranging.draft {
        // A screen connected or gone since: the drawing starts again.
        Some(draft)
            if draft.len() == spots.len()
                && draft
                    .iter()
                    .zip(spots)
                    .all(|(one, spot)| one.id == spot.now.id) =>
        {
            draft.clone()
        }
        _ => in_use(spots),
    }
}

/// Puts a changed drawing in order; none left to apply when it is as Windows
/// has it.
fn draw(app: &mut AflaApp, mut screens: Vec<Placed>, cx: &mut Context<AflaApp>) {
    arrange(&mut screens, 0);
    app.look.arranging.draft = (screens != in_use(spots(app))).then_some(screens);
    cx.notify();
}

/// Changes the size or the turn of the chosen screen; its middle stays where
/// it was.
fn reshape(app: &mut AflaApp, change: impl Fn(&mut Placed, &Spot), cx: &mut Context<AflaApp>) {
    if app.look.arranging.on_trial() {
        return;
    }
    let mut screens = drawn(app);
    let index = app.look.arranging.chosen;
    let Some((one, spot)) = screens.get_mut(index).zip(spots(app).get(index)) else {
        return;
    };
    change(one, spot);
    draw(app, screens, cx);
}

/// The size of the panel nearest to `width` on the desktop.
fn nearest(spot: &Spot, turn: Turn, width: f32) -> (i32, i32) {
    let sizes = spot.sizes.iter().map(|&size| turn.size(size));
    sizes
        .min_by_key(|(wide, _)| (*wide as f32 - width).abs() as i32)
        .unwrap_or((spot.now.width, spot.now.height))
}

fn drag_to(app: &mut AflaApp, to: Point<Pixels>, cx: &mut Context<AflaApp>) {
    let Some(drag) = &app.look.arranging.drag else {
        return;
    };
    let mut screens = drag.start.clone();
    let across = f32::from(to.x - drag.from.x) / drag.scale;
    let down = f32::from(to.y - drag.from.y) / drag.scale;
    let Some((one, spot)) = screens.get_mut(drag.index).zip(spots(app).get(drag.index)) else {
        return;
    };
    if drag.corner {
        (one.width, one.height) = nearest(spot, one.turn, one.width as f32 + across);
    } else {
        one.x += across as i32;
        one.y += down as i32;
    }
    app.look.arranging.draft = Some(screens);
    cx.notify();
}

fn drop_it(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(drag) = app.look.arranging.drag.take() else {
        return;
    };
    let mut screens = drawn(app);
    if !drag.corner && screens.len() > 1 && drag.index < screens.len() {
        // The one let go finds its place first, the others then follow.
        let held = screens.remove(drag.index);
        let place = settle(&held, &screens);
        screens.insert(drag.index, held);
        (screens[drag.index].x, screens[drag.index].y) = place;
    }
    draw(app, screens, cx);
}

/// Tries the arrangement drawn.
fn apply(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if let Some(now) = app.look.arranging.draft.clone() {
        try_out(app, in_use(spots(app)), now, cx);
    }
}

/// Turns one screen from the Display page; the others make room for it.
pub(crate) fn turn(app: &mut AflaApp, id: &str, turn: Turn, cx: &mut Context<AflaApp>) {
    let before = in_use(&app.hardware.spots);
    let mut now = before.clone();
    let Some(one) = now.iter_mut().find(|one| one.id == id) else {
        return;
    };
    turned(one, turn);
    arrange(&mut now, 0);
    if now != before {
        try_out(app, before, now, cx);
    }
}

fn turned(one: &mut Placed, turn: Turn) {
    let panel = one.turn.size((one.width, one.height));
    (one.width, one.height) = turn.size(panel);
    one.turn = turn;
}

/// The ways a screen can be turned, for a choice.
pub(crate) fn turns(at: usize) -> Vec<(Turn, SharedString)> {
    Turn::ALL
        .into_iter()
        .zip(text::TURNS)
        .map(|(turn, name)| (turn, name[at].into()))
        .collect()
}

/// The question about an arrangement on trial, if there is one.
pub(crate) fn pending(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Option<Div> {
    let trial = app.look.arranging.trial.as_ref()?;
    Some(question(trial, ui, at, cx))
}

fn try_out(app: &mut AflaApp, before: Vec<Placed>, now: Vec<Placed>, cx: &mut Context<AflaApp>) {
    // The Monitors page has a mode on trial: one at a time.
    if app.look.arranging.on_trial() || app.hardware.on_trial() {
        return;
    }
    app.look.arranging.busy = true;
    cx.notify();
    cx.spawn(async move |this, cx| {
        let asked = now.clone();
        let result = cx
            .background_executor()
            .spawn(async move {
                layout::place(&asked).inspect_err(|_| {
                    let _ = layout::put_back();
                })
            })
            .await;
        let _ = this.update(cx, |app, cx| {
            app.look.arranging.busy = false;
            match result {
                Ok(()) => {
                    app.look.arranging.draft = None;
                    app.look.arranging.trial = Some(Trial {
                        until: Instant::now() + KEEP_FOR,
                        before,
                        now,
                    });
                    watch(cx);
                }
                Err(code) => failed(code, cx),
            }
            app.hardware.refresh();
            reload(app, cx);
        });
    })
    .detach();
}

fn failed(code: i32, cx: &mut Context<AflaApp>) {
    let said = text::SCREENS_FAILED[crate::i18n::at(cx)].replace("{code}", &code.to_string());
    settings_store::set_notice_in(cx, afla_core::log::LogTag::Windows, said, false);
}

/// Counts the seconds down and goes back when they run out.
fn watch(cx: &mut Context<AflaApp>) {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let more = this.update(cx, |app, cx| {
                let Some(trial) = &app.look.arranging.trial else {
                    return false;
                };
                if Instant::now() >= trial.until {
                    go_back(app, true, cx);
                }
                cx.notify();
                true
            });
            if !matches!(more, Ok(true)) {
                break;
            }
        }
    })
    .detach();
}

/// "Go back", or no answer in time.
fn go_back(app: &mut AflaApp, late: bool, cx: &mut Context<AflaApp>) {
    if app.look.arranging.busy {
        return;
    }
    finish(
        app,
        |_| layout::put_back(),
        if late {
            text::SCREENS_LATE
        } else {
            text::SCREENS_BACK
        },
        cx,
    );
}

/// "Keep": saved in Windows, the arrangement before among the originals.
fn keep(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.look.arranging.busy {
        return;
    }
    let save = |trial: &Trial| {
        let texts = [&trial.before, &trial.now]
            .map(|screens| Some(Original::Text(afla_core::screens::to_text(screens))));
        let [before, now] = texts;
        let mut code = 0;
        change_with_original(&format!("{BACKGROUND}{KEY}"), before, now, || {
            layout::keep().map_err(|error| {
                code = error;
                String::new()
            })
        })
        .map_err(|_| code)
    };
    finish(app, save, text::SCREENS_KEPT, cx);
}

fn finish(
    app: &mut AflaApp,
    job: impl FnOnce(&Trial) -> Result<(), i32> + Send + 'static,
    done: crate::i18n::Both,
    cx: &mut Context<AflaApp>,
) {
    let Some(trial) = app.look.arranging.trial.take() else {
        return;
    };
    app.look.arranging.busy = true;
    cx.notify();
    cx.spawn(async move |this, cx| {
        let result = cx.background_executor().spawn(async move { job(&trial) });
        let result = result.await;
        let _ = this.update(cx, |app, cx| {
            app.look.arranging.busy = false;
            match result {
                Ok(()) => {
                    let done = done[crate::i18n::at(cx)];
                    settings_store::set_notice_in(cx, afla_core::log::LogTag::Windows, done, true)
                }
                Err(code) => {
                    // Not saved: Windows goes back rather than staying half way.
                    let _ = layout::put_back();
                    failed(code, cx)
                }
            }
            app.hardware.refresh();
            reload(app, cx);
        });
    })
    .detach();
}

/// Puts back the arrangement the app found, from the originals.
pub fn restore(before: &str) -> Result<(), String> {
    let screens = afla_core::screens::from_text(before).ok_or("no arrangement")?;
    layout::place(&screens)
        .and_then(|()| layout::keep())
        .map_err(|code| format!("Windows: {code}"))
}

/// The screens in one drawing, and what can be done with the chosen one.
/// `read`: what to draw, the choice under the mouse included.
pub(super) fn map(
    app: &AflaApp,
    read: &Read,
    place: Spotted,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let arranging = &app.look.arranging;
    let screens = drawn(app);
    let chosen = arranging.chosen.min(screens.len().saturating_sub(1));
    let free = !arranging.on_trial();
    let measured = arranging.sizes[place as usize].clone();
    let area = measured.get();
    // While one is held the drawing keeps its scale.
    let start = arranging.drag.as_ref().map(|drag| &drag.start);
    let (left, top, wide, high) = around(start.unwrap_or(&screens));
    let (room_x, room_y) = (f32::from(area.width), f32::from(area.height));
    let scale = (room_x / wide as f32).min(room_y / high as f32) * FILLED;
    let corner = (
        (room_x - wide as f32 * scale) / 2.,
        (room_y - high as f32 * scale) / 2.,
    );
    let found = read.wallpaper.as_ref().ok();
    let desktop = Wallpaper {
        screens: screens
            .iter()
            .map(|one| Screen {
                id: one.id.clone(),
                x: one.x,
                y: one.y,
                width: one.width,
                height: one.height,
                picture: found
                    .and_then(|found| {
                        let same = |screen: &&Screen| screen.id.eq_ignore_ascii_case(&one.id);
                        Some(found.screens.iter().find(same)?.picture.clone())
                    })
                    .unwrap_or_default(),
            })
            .collect(),
        fit: found.map_or(afla_core::look::Fit::Fill, |found| found.fit),
        color: found.map_or(afla_core::look::Rgb([0x2B, 0x4A, 0x6B]), |found| {
            found.color
        }),
        slideshow: false,
    };
    let mut boxes = Vec::new();
    if scale > 0. {
        for (index, screen) in desktop.screens.iter().enumerate() {
            let here = index == chosen;
            let picture = read
                .previews
                .get(&screen.picture)
                .map(|image| laid(image.clone(), screen, &desktop));
            let me = cx.entity();
            let hold = move |corner: bool| {
                let me = me.clone();
                move |event: &MouseDownEvent, _: &mut Window, cx: &mut App| {
                    cx.stop_propagation();
                    me.update(cx, |this, cx| {
                        this.look.arranging.chosen = index;
                        if !this.look.arranging.on_trial() {
                            this.look.arranging.drag = Some(Drag {
                                index,
                                corner,
                                from: event.position,
                                start: drawn(this),
                                scale,
                            });
                        }
                        cx.notify();
                    });
                }
            };
            let label = format!("{}", index + 1);
            let size = format!("{} × {}", screen.width, screen.height);
            let handle = (here && free).then(|| {
                div()
                    .id(("look-corner", index))
                    .absolute()
                    .right(px(3.))
                    .bottom(px(3.))
                    .size(size_px(16.))
                    .rounded(px(4.))
                    .bg(p.accent)
                    .border_2()
                    .border_color(white())
                    .cursor(CursorStyle::ResizeUpLeftDownRight)
                    .on_mouse_down(MouseButton::Left, hold(true))
            });
            boxes.push(
                div()
                    .id(("look-screen", index))
                    .role(Role::Button)
                    .aria_label(format!("{} {label}, {size}", text::SCREEN[at]))
                    .absolute()
                    .left(px(corner.0 + (screen.x - left) as f32 * scale))
                    .top(px(corner.1 + (screen.y - top) as f32 * scale))
                    .w(px(screen.width as f32 * scale))
                    .h(px(screen.height as f32 * scale))
                    .overflow_hidden()
                    .rounded(px(R_CONTROL))
                    .border_2()
                    .border_color(if here { p.accent } else { p.border_strong })
                    .bg(rgb(desktop.color.number()))
                    .when(free, |one| one.cursor_grab())
                    .on_mouse_down(MouseButton::Left, hold(false))
                    .children(picture)
                    .child(
                        v_flex()
                            .absolute()
                            .left(size_px(6.))
                            .top(size_px(6.))
                            .px_2()
                            .py_1()
                            .rounded(px(6.))
                            .bg(black().opacity(0.65))
                            .text_color(white())
                            .child(div().text_sm().font_weight(FontWeight::BOLD).child(label))
                            .child(div().text_xs().child(size)),
                    )
                    .children(handle),
            );
        }
    }
    let measure = {
        let measured = measured.clone();
        canvas(
            move |bounds, window, _| {
                if measured.replace(bounds.size) != bounds.size {
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    };
    let drawing = div()
        .id("look-map")
        .role(Role::Group)
        .aria_label(text::SCREENS[at])
        .relative()
        .w_full()
        .h(size_px(290.))
        .overflow_hidden()
        .rounded(px(R_TILE))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .child(measure)
        .children(boxes)
        .children(arranging.drag.is_some().then(|| follow(cx)));
    let mut panel = v_flex()
        .gap_4()
        .child(drawing)
        .child(super::sub_title(text::SCREENS, at, &p))
        .child(note(text::SCREENS_TEXT[at], &p));
    if let Some(trial) = &arranging.trial {
        return panel.child(question(trial, ui, at, cx)).into_any_element();
    }
    let Some((one, spot)) = screens.get(chosen).zip(spots(app).get(chosen)) else {
        return panel.into_any_element();
    };
    let sizes = spot
        .sizes
        .iter()
        .map(|&(wide, high)| ((wide, high), format!("{wide} × {high}").into()))
        .collect();
    let me = cx.entity().downgrade();
    let resize = segmented(
        "look-screen-size",
        sizes,
        one.turn.size((one.width, one.height)),
        ui,
        cx,
        move |size, cx| {
            let _ = me.update(cx, |this, cx| {
                reshape(
                    this,
                    |one, _| (one.width, one.height) = one.turn.size(size),
                    cx,
                )
            });
        },
    );
    let me = cx.entity().downgrade();
    let turn = segmented(
        "look-screen-turn",
        turns(at),
        one.turn,
        ui,
        cx,
        move |turn, cx| {
            let _ = me.update(cx, |this, cx| reshape(this, |one, _| turned(one, turn), cx));
        },
    );
    let field = |name: crate::i18n::Both, control: Div| {
        v_flex()
            .gap_2()
            .child(eyebrow(name[at], &p))
            .child(h_flex().child(control))
    };
    panel = panel
        .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
            "{} {} · {}",
            text::SCREEN[at],
            chosen + 1,
            spot.name
        )))
        .child(field(text::SCREEN_SIZE, resize))
        .child(field(text::SCREEN_TURN, turn));
    if arranging.draft.is_some() && arranging.drag.is_none() {
        panel = panel.child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(
                    note(text::SCREENS_APPLY_TEXT[at], &p)
                        .flex_1()
                        .min_w(size_px(200.)),
                )
                .child(small_button(
                    "look-screens-cancel",
                    crate::i18n::tr(cx).cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.look.arranging.draft = None;
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .child(small_button(
                    "look-screens-apply",
                    crate::i18n::tr(cx).opt_bulk_apply,
                    Some(IconName::Check),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| apply(this, cx)),
                    ui,
                    cx,
                )),
        );
    }
    panel.into_any_element()
}

/// Follows the mouse over the whole window, and past it, while a screen is
/// held.
fn follow(cx: &mut Context<AflaApp>) -> impl IntoElement + use<> {
    let this = cx.entity().downgrade();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let app = this.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = app.update(cx, |app, cx| {
                        if event.pressed_button == Some(MouseButton::Left) {
                            drag_to(app, event.position, cx);
                        } else {
                            drop_it(app, cx);
                        }
                    });
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let _ = this.update(cx, drop_it);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// "Do you see everything well?", with the seconds left.
fn question(trial: &Trial, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let left = trial.until.saturating_duration_since(Instant::now());
    let seconds = left.as_secs_f32().ceil().to_string();
    v_flex()
        .p_4()
        .gap_3()
        .rounded(px(R_TILE))
        .bg(p.accent_wash(0.1))
        .border_1()
        .border_color(p.accent)
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .child(text::SCREENS_ASK[at]),
        )
        .child(
            div()
                .text_sm()
                .child(text::SCREENS_ASK_TEXT[at].replace("{seconds}", &seconds)),
        )
        .child(
            h_flex()
                .gap_3()
                .child(button(
                    "look-screens-keep",
                    text::SCREENS_KEEP[at],
                    Some(IconName::Check),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| keep(this, cx)),
                    ui,
                    cx,
                ))
                .child(button(
                    "look-screens-back",
                    text::SCREENS_UNDO[at],
                    Some(IconName::RotateCcw),
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| go_back(this, false, cx)),
                    ui,
                    cx,
                )),
        )
}

/// Development builds only: AFLA_DEV_SCREENS=draft|ask draws a change, or the
/// question after it, for the screenshots; Windows is left alone.
pub fn dev_draft(app: &mut AflaApp) {
    let Some(what) = crate::app::dev_env("AFLA_DEV_SCREENS") else {
        return;
    };
    let before = in_use(spots(app));
    let mut now = before.clone();
    if let Some(last) = now.last_mut() {
        last.turn = Turn::Portrait;
        (last.width, last.height) = (last.height, last.width);
    }
    arrange(&mut now, 0);
    app.look.arranging.chosen = now.len().saturating_sub(1);
    if what == "ask" {
        app.look.arranging.trial = Some(Trial {
            until: Instant::now() + KEEP_FOR,
            before,
            now,
        });
    } else {
        app.look.arranging.draft = Some(now);
    }
}
