//! The zoom bars: the text size (Settings and the profile menu) and the
//! profile picture's zoom. Each has a magnifying glass for its knob, − on the
//! left and + on the right, and a field where the number can be typed, with
//! arrows (and the wheel over the field) to step it by one (the user's
//! request, 28/11/2026).
//!
//! GPUI's own knob stays under the glass, see-through: it keeps dragging, the
//! keys and the screen reader working. The glass has no handlers, so clicks
//! go through it to the knob.

use crate::widgets::SafeTooltip as _;
use afla_core::settings::{
    GLOW_MAX, GLOW_MIN, GLOW_STEP, TEXT_SCALE_MAX, TEXT_SCALE_MIN, TEXT_SCALE_STEP,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::settings_store;
use crate::widgets::{ClickHandler, MONO, R_CONTROL, Ui, at_base_size, icon_button, size_px};

/// What a zoom bar sets, and between which numbers.
#[derive(Clone, Copy)]
pub struct Zoom {
    /// Starts the keys of its buttons (hover, glow).
    pub key: &'static str,
    pub min: u16,
    pub max: u16,
    /// What − and + add or take away.
    pub step: u16,
    /// Shown after the number: "%", "Mbit/s".
    pub unit: &'static str,
    /// What the bar is, for screen readers.
    pub label: &'static str,
    /// The number now.
    pub get: fn(&AflaApp, &App) -> u16,
    /// Sets the new number, already between `min` and `max`.
    pub set: fn(&mut AflaApp, u16, &mut Window, &mut Context<AflaApp>),
}

impl Zoom {
    pub fn clamp(self, value: i32) -> u16 {
        value.clamp(i32::from(self.min), i32::from(self.max)) as u16
    }
}

/// The text size: 50-200%, − and + by 5.
pub fn text_size(key: &'static str, tr: &'static Tr) -> Zoom {
    Zoom {
        key,
        min: TEXT_SCALE_MIN,
        max: TEXT_SCALE_MAX,
        step: TEXT_SCALE_STEP,
        unit: "%",
        label: tr.text_size,
        get: |_, cx| settings_store::settings(cx).text_scale,
        set: |_, percent, _, cx| settings_store::update(cx, |s| s.text_scale = percent),
    }
}

/// The glow: 0-200%, - and + by 10 (Settings › Appearance).
pub fn glow(tr: &'static Tr) -> Zoom {
    Zoom {
        key: "settings-glow",
        min: GLOW_MIN,
        max: GLOW_MAX,
        step: GLOW_STEP,
        unit: "%",
        label: tr.glow_title,
        get: |_, cx| settings_store::settings(cx).glow,
        set: |_, percent, _, cx| settings_store::update(cx, |s| s.glow = percent),
    }
}

/// How much the profile picture is enlarged: 0 (the whole picture) to 200
/// (three times), − and + by 10.
pub fn picture(tr: &'static Tr) -> Zoom {
    Zoom {
        key: "picture-zoom",
        min: 0,
        max: 200,
        step: 10,
        unit: "%",
        label: tr.profile_zoom,
        get: |app, cx| app.crop_zoom.read(cx).value().end().round() as u16,
        set: |app, percent, window, cx| {
            app.crop_zoom.update(cx, |slider, cx| {
                slider.set_value(f32::from(percent), window, cx)
            });
            app.set_crop_zoom(f32::from(percent));
            cx.notify();
        },
    }
}

/// The picture's zoom (1 = whole) for the bar's number.
pub fn crop_zoom_of(percent: f32) -> f32 {
    1. + percent / 100.
}

/// Sets `zoom` to `value` (kept within its limits) and writes it in `field`.
fn nudge(
    app: &mut AflaApp,
    zoom: Zoom,
    field: &Entity<InputState>,
    value: i32,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) {
    let value = zoom.clamp(value);
    // The same number (a field left untouched, the wheel past a limit): only
    // the field is written again, nothing is saved.
    if value != (zoom.get)(app, cx) {
        (zoom.set)(app, value, window, cx);
    }
    field.update(cx, |input, cx| {
        input.set_value(value.to_string(), window, cx)
    });
}

/// The number typed in `field`, applied (within the limits) once the user
/// presses Enter or leaves the field; an empty field goes back to the number
/// it had.
pub fn apply_typed(
    app: &mut AflaApp,
    zoom: Zoom,
    field: &Entity<InputState>,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) {
    let current = (zoom.get)(app, cx);
    let typed = field.read(cx).value().trim().parse::<i32>().ok();
    nudge(
        app,
        zoom,
        field,
        typed.unwrap_or(i32::from(current)),
        window,
        cx,
    );
}

/// A new field for a zoom's number: digits only, three at most.
pub fn new_field(window: &mut Window, cx: &mut Context<InputState>, value: u16) -> InputState {
    InputState::new(window, cx)
        .default_value(value.to_string())
        .validate(|text, _| text.len() <= 3 && text.chars().all(|c| c.is_ascii_digit()))
}

/// Writes `value` in `field` unless the user is typing there.
pub fn sync_field(field: &Entity<InputState>, value: u16, window: &mut Window, cx: &mut App) {
    let typing = field.read(cx).focus_handle(cx).is_focused(window);
    let text = value.to_string();
    if !typing && field.read(cx).value() != text.as_str() {
        field.update(cx, |input, cx| input.set_value(text, window, cx));
    }
}

/// − then the bar with its glass, then +. `width`: the whole row's, or as wide
/// as the room.
#[allow(clippy::too_many_arguments)]
pub fn bar(
    zoom: Zoom,
    slider: &Entity<SliderState>,
    field: &Entity<InputState>,
    value: u16,
    width: Option<Pixels>,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    // Dim at the limit; the click reads the number then (a number typed just
    // before was applied when the field was left).
    let step = |delta: i32| -> Option<ClickHandler> {
        let field = field.clone();
        (zoom.clamp(i32::from(value) + delta) != value).then(|| -> ClickHandler {
            Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let next = i32::from((zoom.get)(this, cx)) + delta;
                nudge(this, zoom, &field, next, window, cx)
            }))
        })
    };
    let on_minus = step(-i32::from(zoom.step));
    let on_plus = step(i32::from(zoom.step));
    let minus = icon_button(
        format!("{}-minus", zoom.key),
        IconName::Minus,
        tr.zoom_out,
        28.,
        ui.p.surface,
        on_minus,
        ui,
        cx,
    );
    let plus = icon_button(
        format!("{}-plus", zoom.key),
        IconName::Plus,
        tr.zoom_in,
        28.,
        ui.p.surface,
        on_plus,
        ui,
        cx,
    );
    h_flex()
        .when_some(width, |row, width| row.w(width))
        .when(width.is_none(), |row| row.w_full())
        .gap_2()
        .items_center()
        .child(minus)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(glass_slider(zoom, slider, ui, cx)),
        )
        .child(plus)
        .into_any_element()
}

/// GPUI's bar with the magnifying glass for its knob: the app's own search
/// glass (the user's request: coherent with the app), its ring filled with the
/// panel's color over GPUI's knob, which stays see-through under it.
fn glass_slider(
    zoom: Zoom,
    slider: &Entity<SliderState>,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    // The glass is drawn this wide; Lucide's ring is centered at 11/24 of it
    // and 9/24 wide, over GPUI's 16 px knob, which sits in the middle of the
    // bar's 24 px row.
    const GLASS: f32 = 24.;
    const RING_CENTER: f32 = GLASS * 11. / 24.;
    const RING_RADIUS: f32 = GLASS * 9. / 24.;
    let p = ui.p;
    let value = slider.read(cx).value().end();
    let span = f32::from(zoom.max - zoom.min).max(1.);
    let at = ((value - f32::from(zoom.min)) / span).clamp(0., 1.);
    let glass = div()
        .absolute()
        .left(relative(at))
        .ml(px(-RING_CENTER))
        .top(px(12. - RING_CENTER))
        .size(px(GLASS))
        .child(
            div()
                .absolute()
                .left(px(RING_CENTER - RING_RADIUS))
                .top(px(RING_CENTER - RING_RADIUS))
                .size(px(RING_RADIUS * 2.))
                .rounded_full()
                .bg(p.surface),
        )
        .child(
            Icon::new(IconName::Search)
                .size(px(GLASS))
                .text_color(p.text),
        );
    at_base_size(
        // Room on both sides, so the glass stays inside the row.
        div().px(px(GLASS / 2.)).child(
            div()
                .relative()
                .child(
                    Slider::new(slider)
                        .text_color(transparent_black())
                        .accessibility_label(zoom.label),
                )
                .child(glass),
        ),
    )
    .into_any_element()
}

/// The field with the number, "%" and the arrows: a click on an arrow, or the
/// wheel over the field, adds or takes away one.
pub fn field(
    zoom: Zoom,
    input: &Entity<InputState>,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let arrow = |up: bool, cx: &mut Context<AflaApp>| {
        let input = input.clone();
        let delta = if up { 1 } else { -1 };
        let key = format!("{}-{}", zoom.key, if up { "up" } else { "down" });
        div()
            .id(ElementId::Name(key.into()))
            // A button for screen readers, named as its tooltip.
            .role(Role::Button)
            .aria_label(if up { tr.zoom_in } else { tr.zoom_out })
            .h(size_px(13.))
            .w(size_px(16.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .cursor_pointer()
            .text_color(p.muted)
            .hover(|arrow| arrow.text_color(p.accent).bg(p.raised))
            .safe_tooltip(cx, move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(if up {
                    tr.zoom_in
                } else {
                    tr.zoom_out
                })
                .build(window, cx)
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let next = i32::from((zoom.get)(this, cx)) + delta;
                nudge(this, zoom, &input, next, window, cx)
            }))
            .child(
                Icon::new(if up {
                    IconName::ChevronUp
                } else {
                    IconName::ChevronDown
                })
                .size(size_px(12.)),
            )
    };
    let wheel_input = input.clone();
    h_flex()
        .id(ElementId::Name(format!("{}-field", zoom.key).into()))
        .flex_shrink_0()
        .h(size_px(30.))
        // Room for the unit: "%" or "Mbit/s".
        .w(size_px(if zoom.unit.len() > 1 { 112. } else { 78. }))
        .pl_2()
        .pr(size_px(2.))
        .gap_1()
        .items_center()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.border_strong)
        // The wheel steps the number: up adds one, down takes one away.
        .on_scroll(cx.listener(move |this, event: &ScrollEvent, window, cx| {
            let dy = f32::from(event.delta.pixel_delta(px(20.)).y);
            if dy != 0. {
                let current = (zoom.get)(this, cx);
                let next = i32::from(current) + if dy > 0. { 1 } else { -1 };
                nudge(this, zoom, &wheel_input, next, window, cx);
            }
            cx.stop_propagation();
        }))
        .child(
            div().flex_1().min_w_0().child(
                Input::new(input)
                    // Named for screen readers, with its limits (it shows only the number).
                    .aria_label(format!(
                        "{} ({}): {}",
                        zoom.label,
                        zoom.unit,
                        tr.zoom_range
                            .replace("{min}", &zoom.min.to_string())
                            .replace("{max}", &zoom.max.to_string())
                    ))
                    .appearance(false)
                    .px_0()
                    .text_sm()
                    .font_family(MONO)
                    // The digits end next to the "%".
                    .text_align(TextAlign::Right),
            ),
        )
        .child(div().text_xs().text_color(p.dim).child(zoom.unit))
        .child(
            v_flex()
                .flex_shrink_0()
                .child(arrow(true, cx))
                .child(arrow(false, cx)),
        )
        .into_any_element()
}

/// Turns Ctrl + wheel movements into text size steps: a notch of the mouse
/// wheel is one step; a touchpad's small moves add up to one step every
/// `PIXELS_PER_STEP`.
#[derive(Default)]
pub struct WheelZoom {
    pixels: f32,
}

impl WheelZoom {
    pub const PIXELS_PER_STEP: f32 = 60.;

    /// Steps for this movement: positive (up, bigger) or negative.
    pub fn steps(&mut self, delta: ScrollDelta) -> i32 {
        match delta {
            ScrollDelta::Lines(lines) => {
                self.pixels = 0.;
                if lines.y > 0. {
                    1
                } else if lines.y < 0. {
                    -1
                } else {
                    0
                }
            }
            ScrollDelta::Pixels(moved) => {
                self.pixels += f32::from(moved.y);
                let steps = (self.pixels / Self::PIXELS_PER_STEP).trunc();
                self.pixels -= steps * Self::PIXELS_PER_STEP;
                steps as i32
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{WheelZoom, Zoom, crop_zoom_of};
    use gpui_kit::{ScrollDelta, point, px};

    fn zoom(key_set: (u16, u16)) -> Zoom {
        Zoom {
            key: "test",
            min: key_set.0,
            max: key_set.1,
            step: 5,
            unit: "%",
            label: "",
            get: |_, _| 0,
            set: |_, _, _, _| {},
        }
    }

    #[test]
    fn typed_numbers_stay_within_the_limits() {
        let text = zoom((50, 200));
        assert_eq!(text.clamp(123), 123);
        assert_eq!(text.clamp(10), 50);
        assert_eq!(text.clamp(999), 200);
        let picture = zoom((0, 200));
        assert_eq!(picture.clamp(-5), 0);
    }

    #[test]
    fn the_picture_number_is_how_much_more_it_is_enlarged() {
        assert_eq!(crop_zoom_of(0.), 1.);
        assert_eq!(crop_zoom_of(100.), 2.);
        assert_eq!(crop_zoom_of(200.), afla_core::profile::Crop::MAX_ZOOM);
    }

    #[test]
    fn a_wheel_notch_is_one_step_and_touchpad_moves_add_up() {
        let mut wheel = WheelZoom::default();
        assert_eq!(wheel.steps(ScrollDelta::Lines(point(0., 3.))), 1);
        assert_eq!(wheel.steps(ScrollDelta::Lines(point(0., -1.))), -1);
        assert_eq!(wheel.steps(ScrollDelta::Pixels(point(px(0.), px(40.)))), 0);
        assert_eq!(wheel.steps(ScrollDelta::Pixels(point(px(0.), px(40.)))), 1);
        assert_eq!(
            wheel.steps(ScrollDelta::Pixels(point(px(0.), px(-150.)))),
            -2
        );
    }
}
