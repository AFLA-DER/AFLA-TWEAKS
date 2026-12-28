//! Smooth scrolling (Settings › Appearance, on by default): a notch of the
//! mouse wheel glides the page instead of jumping, so text scrolled quickly
//! stays readable (the user's request, 28/11/2026). The touchpad, which
//! scrolls by pixels, is already smooth and is left alone.
//!
//! How: GPUI moves a scrolling area by the wheel's whole step at once. A layer
//! drawn just before the area notes where the area was (capture phase); once
//! the area moved (bubble phase, which reaches the layer last, after the
//! area and anything scrolling inside it) it takes the step back and keeps it
//! as a target, and each frame glides a little closer to it. An area that moved
//! keeps the wheel for itself: the page around it stays still. Anything else
//! that moves the area (scrollbar, wheel button, a search landing) stops the
//! glide.

use std::collections::HashMap;
use std::time::Instant;

use gpui_kit::*;

use crate::settings_store::settings;

/// How fast the glide closes the gap: about 95% of it in three times this.
const GLIDE_SECONDS: f32 = 0.08;

/// One scrolling area's glide.
struct Glide {
    /// Where the area was before the wheel's event moved it.
    before: Option<Pixels>,
    /// Where it is going (the area's offset: 0 at the top, negative below).
    target: Option<f32>,
    /// Where the glide put it last, to notice when something else moved it.
    set: Option<f32>,
    last: Instant,
}

#[derive(Default)]
struct Glides(HashMap<&'static str, Glide>);
impl Global for Glides {}

/// When the wheel last moved an area.
struct Moved(Instant);
impl Global for Moved {}

/// Whether the wheel moved an area less than `time` ago: a control under the
/// pointer that the wheel turns waits for the page to stop.
pub fn moved_within(time: std::time::Duration, cx: &App) -> bool {
    cx.try_global::<Moved>()
        .is_some_and(|moved| moved.0.elapsed() < time)
}

fn glide<'a>(cx: &'a mut App, key: &'static str) -> &'a mut Glide {
    cx.default_global::<Glides>()
        .0
        .entry(key)
        .or_insert_with(|| Glide {
            before: None,
            target: None,
            set: None,
            last: Instant::now(),
        })
}

/// The layer for the scrolling area `key` moved by `handle`. Put it in the
/// area's frame before the area itself; it fills the frame, has no hitbox and
/// draws nothing.
pub fn layer(key: &'static str, handle: &ScrollHandle) -> impl IntoElement {
    layer_along(key, handle, Axis::Vertical)
}

/// The same for an area that scrolls sideways.
pub fn layer_along(key: &'static str, handle: &ScrollHandle, axis: Axis) -> impl IntoElement {
    let step_handle = handle.clone();
    let wheel_handle = handle.clone();
    canvas(
        move |_, window, cx| step(key, &step_handle, axis, window, cx),
        move |bounds, _, window, _| {
            let handle = wheel_handle.clone();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                match phase {
                    DispatchPhase::Capture => {
                        let inside = bounds.contains(&event.position);
                        glide(cx, key).before = inside.then(|| handle.offset().along(axis));
                    }
                    DispatchPhase::Bubble => {
                        let Some(before) = glide(cx, key).before.take() else {
                            return;
                        };
                        let lowest = -f32::from(handle.max_offset().along(axis)).max(0.);
                        let end = f32::from(handle.offset().along(axis)).clamp(lowest, 0.);
                        if end != f32::from(before) {
                            cx.set_global(Moved(Instant::now()));
                            // The page under a list moves only once the list
                            // is at its end.
                            cx.stop_propagation();
                        }
                        let wheel = matches!(event.delta, ScrollDelta::Lines(_));
                        if !wheel || !settings(cx).smooth_scroll {
                            return;
                        }
                        let after = handle.offset();
                        let moved = f32::from(after.along(axis) - before);
                        if moved == 0. {
                            return;
                        }
                        let glide = glide(cx, key);
                        let from = glide.target.unwrap_or(f32::from(before));
                        glide.target = Some((from + moved).clamp(lowest, 0.));
                        glide.set = Some(f32::from(before));
                        glide.last = Instant::now();
                        // The step is taken back; the glide makes it.
                        handle.set_offset(after.apply_along(axis, |_| before));
                        window.refresh();
                    }
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Glides the area to `target` (an offset: 0 at the start, negative after),
/// or puts it there at once with smooth scrolling off.
pub fn glide_to(
    key: &'static str,
    handle: &ScrollHandle,
    axis: Axis,
    target: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    let lowest = -handle.max_offset().along(axis).max(px(0.));
    let target = target.clamp(lowest, px(0.));
    let offset = handle.offset();
    if settings(cx).smooth_scroll {
        let glide = glide(cx, key);
        glide.target = Some(f32::from(target));
        glide.set = Some(f32::from(offset.along(axis)));
        glide.last = Instant::now();
    } else {
        handle.set_offset(offset.apply_along(axis, |_| target));
    }
    window.refresh();
}

/// Where the area is going, or where it is when it rests.
pub fn heading(key: &'static str, handle: &ScrollHandle, axis: Axis, cx: &mut App) -> Pixels {
    let target = glide(cx, key).target;
    target.map_or(handle.offset().along(axis), px)
}

/// Before the area is laid out: one frame of the glide.
fn step(key: &'static str, handle: &ScrollHandle, axis: Axis, window: &mut Window, cx: &mut App) {
    let glide = glide(cx, key);
    let Some(target) = glide.target else {
        return;
    };
    let now = Instant::now();
    let seconds = (now - glide.last).as_secs_f32().min(0.05);
    glide.last = now;
    let offset = handle.offset();
    let current = f32::from(offset.along(axis));
    if glide.set.is_some_and(|set| (current - set).abs() > 0.5) {
        // Moved by something else: that wins.
        glide.target = None;
        glide.set = None;
        return;
    }
    let (next, arrived) = glide_toward(current, target, seconds);
    if arrived {
        glide.target = None;
        glide.set = None;
    } else {
        glide.set = Some(next);
        window.request_animation_frame();
    }
    handle.set_offset(offset.apply_along(axis, |_| px(next)));
}

/// One frame of a glide `seconds` long: where it gets from `current` toward
/// `target`, and whether it arrived (within half a pixel: then exactly there).
fn glide_toward(current: f32, target: f32, seconds: f32) -> (f32, bool) {
    let next = current + (target - current) * (1. - (-seconds / GLIDE_SECONDS).exp());
    if (target - next).abs() < 0.5 {
        (target, true)
    } else {
        (next, false)
    }
}

#[cfg(test)]
mod tests {
    use super::{GLIDE_SECONDS, glide_toward};

    #[test]
    fn a_glide_closes_the_gap_smoothly_then_lands_exactly() {
        // One frame: part of the way, not all of it.
        let (next, arrived) = glide_toward(0., -200., 1. / 60.);
        assert!(next < 0. && next > -200. && !arrived);
        // After three times the glide's time it is about there.
        let mut at = 0.;
        let mut frames = 0;
        loop {
            let (next, arrived) = glide_toward(at, -200., 1. / 60.);
            at = next;
            frames += 1;
            if arrived {
                break;
            }
            assert!(frames < 200, "never arrived");
        }
        assert_eq!(at, -200.);
        assert!((frames as f32 / 60.) < GLIDE_SECONDS * 8.);
    }
}
