//! Scrolling with the wheel button, as in Windows browsers: click the wheel (or
//! hold it) and move the mouse up or down; the page scrolls by itself, faster
//! the farther the mouse is from where it was clicked. Any click, Esc, or
//! releasing the wheel after holding it, stops it. The app's own mark shows
//! where it started, with its arrows; the mouse pointer stays the normal arrow
//! (the user's choice: one scroll sign only, the app's).
//!
//! Lists with their own scrolling (notifications, downloads, release notes…)
//! scroll the same way when the wheel is clicked over them: see [`scroll_list`].

use std::collections::HashMap;
use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::AflaApp;
use crate::pages::Page;
use crate::theme::Palette;
use crate::widgets::size_px;

/// Around the starting point the page stays still (pixels).
const DEAD_ZONE: f32 = 10.;
/// Fastest scroll, in pixels per second.
const MAX_SPEED: f32 = 4000.;
/// Moving farther than this while holding the wheel means "hold to scroll":
/// releasing it then stops.
const DRAG_DISTANCE: f32 = 12.;

pub(super) struct Autoscroll {
    anchor: Point<Pixels>,
    cursor: Point<Pixels>,
    handle: ScrollHandle,
    last: Instant,
    /// The wheel button is held and the mouse moved: releasing it stops.
    held: bool,
}

/// Pixels per second for a mouse `distance` pixels from the start: slow near
/// it, quickly faster farther away.
fn speed(distance: f32) -> f32 {
    let beyond = (distance.abs() - DEAD_ZONE).max(0.);
    ((beyond / 10.).powf(1.6) * 40.).min(MAX_SPEED) * distance.signum()
}

impl AflaApp {
    /// The scroll position of the page on show (Processes keeps its own).
    pub(super) fn page_scroll_handle(&self, cx: &App) -> ScrollHandle {
        if self.page == Page::Processes {
            self.processes.read(cx).scroll_handle()
        } else {
            self.page_scroll.clone()
        }
    }

    /// The wheel button was pressed: starts scrolling `handle` (if it has
    /// anything to scroll), or stops when it is already on.
    pub(crate) fn toggle_autoscroll(
        &mut self,
        at: Point<Pixels>,
        handle: ScrollHandle,
        cx: &mut Context<Self>,
    ) {
        if self.autoscroll.take().is_none() && handle.max_offset().y > px(0.) {
            self.autoscroll = Some(Autoscroll {
                anchor: at,
                cursor: at,
                handle,
                last: Instant::now(),
                held: false,
            });
        }
        cx.notify();
    }

    pub(super) fn stop_autoscroll(&mut self, cx: &mut Context<Self>) {
        if self.autoscroll.take().is_some() {
            cx.notify();
        }
    }

    /// Called on every frame while on: moves the page, then asks for the next frame.
    pub(super) fn step_autoscroll(&mut self, window: &mut Window) {
        let Some(scroll) = &mut self.autoscroll else {
            return;
        };
        let now = Instant::now();
        let seconds = (now - scroll.last).as_secs_f32().min(0.05);
        scroll.last = now;
        let pace = speed(f32::from(scroll.cursor.y - scroll.anchor.y));
        if pace != 0. {
            let offset = scroll.handle.offset();
            let lowest = -f32::from(scroll.handle.max_offset().y);
            let y = (f32::from(offset.y) - pace * seconds).clamp(lowest.min(0.), 0.);
            scroll.handle.set_offset(point(offset.x, px(y)));
        }
        window.request_animation_frame();
    }

    /// While on: a layer over the window that follows the mouse, stops on any
    /// click, and shows the starting point with its arrows.
    pub(super) fn autoscroll_layer(
        &self,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let scroll = self.autoscroll.as_ref()?;
        let distance = f32::from(scroll.cursor.y - scroll.anchor.y);
        let up = distance < -DEAD_ZONE;
        let down = distance > DEAD_ZONE;
        let mark = scroll_mark(up, down, p)
            .absolute()
            .left(scroll.anchor.x - px(MARK_SIZE / 2.))
            .top(scroll.anchor.y - px(MARK_SIZE / 2.));
        Some(
            div()
                .id("autoscroll")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .cursor(CursorStyle::Arrow)
                .child(mark)
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, _| {
                    if let Some(scroll) = &mut this.autoscroll {
                        scroll.cursor = event.position;
                        if event.pressed_button == Some(MouseButton::Middle)
                            && (event.position.y - scroll.anchor.y).abs() > px(DRAG_DISTANCE)
                        {
                            scroll.held = true;
                        }
                    }
                }))
                .on_any_mouse_down(cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.stop_autoscroll(cx);
                    cx.stop_propagation();
                }))
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(|this, _: &MouseUpEvent, _, cx| {
                        if this.autoscroll.as_ref().is_some_and(|scroll| scroll.held) {
                            this.stop_autoscroll(cx);
                        }
                    }),
                )
                .on_scroll(cx.listener(|this, _: &ScrollEvent, _, cx| {
                    this.stop_autoscroll(cx);
                }))
                .into_any_element(),
        )
    }
}

/// Size of the mark of the starting point (px).
const MARK_SIZE: f32 = 30.;

/// The mark of the starting point: a round disc with a dot and two arrows; the
/// arrow of the way the page is scrolling turns red (none while still).
pub(super) fn scroll_mark(up: bool, down: bool, p: &Palette) -> Div {
    let arrow = |icon: IconName, lit: bool| {
        Icon::new(icon)
            .size(px(12.))
            .text_color(if lit { p.accent } else { p.dim })
    };
    v_flex()
        .size(px(MARK_SIZE))
        .rounded_full()
        .items_center()
        .justify_center()
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .shadow(p.card_shadow())
        .child(arrow(IconName::ChevronUp, up))
        .child(div().size(px(3.)).rounded_full().bg(p.muted))
        .child(arrow(IconName::ChevronDown, down))
}

/// Scroll positions of the lists that scroll by themselves, by id.
#[derive(Default)]
struct ListScrolls(HashMap<&'static str, ScrollHandle>);

impl Global for ListScrolls {}

/// A list that scrolls by itself inside a page or a panel: with the wheel, its
/// scrollbar, or the wheel button (when it has more than fits; otherwise the
/// page under it scrolls). `area` holds the rows and its size (a `max_h`, or
/// `size_full` inside a sized frame); the returned frame carries the scrollbar,
/// `shift` px to the right of the rows.
pub(crate) fn scroll_list(
    id: &'static str,
    area: Div,
    shift: f32,
    cx: &mut Context<AflaApp>,
) -> Div {
    let handle = cx
        .default_global::<ListScrolls>()
        .0
        .entry(id)
        .or_default()
        .clone();
    let wheel = handle.clone();
    let area = area
        .id(id)
        .when(shift > 0., |area| area.pr(size_px(shift)))
        .overflow_y_scroll()
        .track_scroll(&handle)
        .on_mouse_down(
            MouseButton::Middle,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if wheel.max_offset().y > px(0.) {
                    this.toggle_autoscroll(event.position, wheel.clone(), cx);
                    cx.stop_propagation();
                }
            }),
        );
    div()
        .relative()
        .when(shift > 0., |frame| frame.mr(size_px(-shift)))
        // The wheel glides it, as the pages (smooth_scroll.rs).
        .child(crate::smooth_scroll::layer(id, &handle))
        .child(area)
        .child(crate::widgets::ScrollRail::new(id, &handle))
}

#[cfg(test)]
mod tests {
    use super::{DEAD_ZONE, MAX_SPEED, speed};

    #[test]
    fn still_near_the_start_faster_farther_away() {
        assert_eq!(speed(DEAD_ZONE - 1.), 0.);
        assert_eq!(speed(-(DEAD_ZONE - 1.)), 0.);
        assert!(speed(60.) > speed(30.));
        assert!(speed(-60.) < 0.);
        assert_eq!(speed(100_000.), MAX_SPEED);
    }
}
