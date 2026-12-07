//! The fields the user types in, in "Automatic updates" and "Later…" (the
//! user's request, 29/11/2026): the check's time, the speed limit (with its
//! bar), the search among the programs that never update by themselves, the
//! day and time of a put-off job and how long before it starts to tell.
//!
//! What is typed counts on Enter or when the field is left; something that
//! isn't a time, a date or a number puts the field back as it was. While the
//! user isn't typing, each field shows the value the window holds.

use afla_core::schedule::{NOTICE_MAX_MINUTES, SpeedLimit, civil, days_from_civil, local_parts};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::programs_bar::{LaterPick, clock};
use crate::widgets::{MONO, R_CONTROL, Ui, size_px};

/// How far ahead a put-off job can be: a year.
pub const LATER_DAYS: i64 = 365;

/// The fields, made once with the window.
pub struct SchedFields {
    /// "Automatic updates": the time of the check.
    pub time: Entity<InputState>,
    /// The speed limit's bar and number.
    pub speed_slider: Entity<SliderState>,
    pub speed: Entity<InputState>,
    /// The search in the list of programs to add to "never by themselves".
    pub search: Entity<InputState>,
    /// "Later…": day, time, and how long before to tell.
    pub later_date: Entity<InputState>,
    pub later_time: Entity<InputState>,
    pub notice: Entity<InputState>,
    /// "Automatic updates": how long before to tell.
    pub auto_notice: Entity<InputState>,
}

/// "dd/mm/yyyy" of a day counted from 1/1/1970.
pub fn date_text(days: i64) -> String {
    let (year, month, day) = civil(days);
    format!("{day:02}/{month:02}/{year:04}")
}

/// The speed limit as the zoom bars' field takes it: 1-100 Mbit/s.
pub fn speed_zoom(tr: &'static Tr) -> crate::zoom_bar::Zoom {
    crate::zoom_bar::Zoom {
        key: "sched-speed",
        min: SpeedLimit::MIN_MBPS,
        max: SpeedLimit::MAX_MBPS,
        step: 5,
        unit: "Mbit/s",
        label: tr.sched_limit,
        get: |app, _| {
            app.sched_panel
                .as_ref()
                .map_or(20, |draft| draft.speed.mbps)
        },
        set: |app, mbps, window, cx| {
            if let Some(draft) = app.sched_panel.as_mut() {
                draft.speed.mbps = mbps;
            }
            app.sched_fields.speed_slider.update(cx, |slider, cx| {
                slider.set_value(f32::from(mbps), window, cx)
            });
            cx.notify();
        },
    }
}

/// How long before a put-off job its notice comes: 1-1440 minutes or 1-24
/// hours.
pub fn notice_zoom(tr: &'static Tr, hours: bool) -> crate::zoom_bar::Zoom {
    crate::zoom_bar::Zoom {
        key: "later-notice",
        min: 1,
        max: clamp_notice(u16::MAX, hours),
        step: 5,
        unit: if hours {
            tr.later_hours
        } else {
            tr.later_minutes
        },
        label: tr.later_notice_amount,
        get: |app, _| app.programs.later.notice_amount,
        set: |app, amount, _, cx| {
            app.programs.later.notice_amount = amount;
            app.programs.later.notice = true;
            cx.notify();
        },
    }
}

/// How long before automatic updates their notice comes.
pub fn auto_notice_zoom(tr: &'static Tr, hours: bool) -> crate::zoom_bar::Zoom {
    crate::zoom_bar::Zoom {
        key: "sched-notice",
        min: 1,
        max: clamp_notice(u16::MAX, hours),
        step: 5,
        unit: if hours {
            tr.later_hours
        } else {
            tr.later_minutes
        },
        label: tr.later_notice_amount,
        get: |app, _| {
            app.sched_panel
                .as_ref()
                .map_or(30, |draft| draft.notice_amount)
        },
        set: |app, amount, _, cx| {
            if let Some(draft) = app.sched_panel.as_mut() {
                draft.notice_amount = amount;
                draft.notice_on = true;
            }
            cx.notify();
        },
    }
}

/// A field that takes a time or a date: digits and separators, a few.
fn short_field(window: &mut Window, cx: &mut Context<InputState>, placeholder: &str) -> InputState {
    InputState::new(window, cx)
        .placeholder(placeholder.to_string())
        .validate(|text, _| {
            text.chars().count() <= 10
                && text
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, ':' | '.' | '/' | '-' | ' ' | ','))
        })
}

fn typed(event: &InputEvent) -> bool {
    matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur)
}

impl SchedFields {
    pub fn new(window: &mut Window, cx: &mut Context<AflaApp>) -> (Self, Vec<Subscription>) {
        let tr = crate::i18n::tr(cx);
        let time = cx.new(|cx| short_field(window, cx, "20:00"));
        let later_date = cx.new(|cx| short_field(window, cx, tr.later_date_hint));
        let later_time = cx.new(|cx| short_field(window, cx, "14:30"));
        let speed = cx.new(|cx| crate::zoom_bar::new_field(window, cx, 20));
        // Up to 1440 minutes: four digits.
        let notice = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value("30")
                .validate(|text, _| text.len() <= 4 && text.chars().all(|c| c.is_ascii_digit()))
        });
        let auto_notice = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value("30")
                .validate(|text, _| text.len() <= 4 && text.chars().all(|c| c.is_ascii_digit()))
        });
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr.programs_search_installed));
        let speed_slider = cx.new(|_| {
            SliderState::new()
                .min(f32::from(SpeedLimit::MIN_MBPS))
                .max(f32::from(SpeedLimit::MAX_MBPS))
                .step(1.)
                .default_value(20.)
        });
        let subscriptions = vec![
            cx.subscribe_in(
                &auto_notice,
                window,
                |this: &mut AflaApp, field, event, window, cx| {
                    if typed(event) {
                        let typed = field.read(cx).value().trim().parse::<u16>().ok();
                        if let Some(draft) = this.sched_panel.as_mut() {
                            if let Some(amount) = typed {
                                draft.notice_amount = clamp_notice(amount, draft.notice_hours);
                                draft.notice_on = true;
                            }
                            let text = draft.notice_amount.to_string();
                            field.update(cx, |input, cx| input.set_value(text, window, cx));
                        }
                        cx.notify();
                    }
                },
            ),
            cx.subscribe_in(
                &time,
                window,
                |this: &mut AflaApp, field, event, window, cx| {
                    if typed(event) {
                        let typed = afla_core::schedule::parse_clock(&field.read(cx).value());
                        if let (Some(minutes), Some(draft)) = (typed, this.sched_panel.as_mut()) {
                            draft.auto.minutes = minutes;
                        }
                        if let Some(draft) = &this.sched_panel {
                            let text = clock(draft.auto.minutes);
                            field.update(cx, |input, cx| input.set_value(text, window, cx));
                        }
                        cx.notify();
                    }
                },
            ),
            cx.subscribe_in(
                &speed,
                window,
                |this: &mut AflaApp, field, event, window, cx| {
                    if typed(event) {
                        let zoom = speed_zoom(crate::i18n::tr(cx));
                        crate::zoom_bar::apply_typed(this, zoom, field, window, cx);
                    }
                },
            ),
            cx.subscribe(
                &speed_slider,
                |this: &mut AflaApp, _, event: &SliderEvent, cx| {
                    let value = match event {
                        SliderEvent::Change(value) | SliderEvent::Release(value) => value.end(),
                    };
                    if let Some(draft) = this.sched_panel.as_mut() {
                        draft.speed.mbps = (value.round() as u16)
                            .clamp(SpeedLimit::MIN_MBPS, SpeedLimit::MAX_MBPS);
                    }
                    cx.notify();
                },
            ),
            cx.subscribe(&search, |_: &mut AflaApp, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe_in(
                &later_date,
                window,
                |this: &mut AflaApp, field, event, window, cx| {
                    if typed(event) {
                        let (now, offset) =
                            (crate::schedule::now(), crate::schedule::local_offset());
                        let (today, _, _) = local_parts(now, offset);
                        let typed =
                            afla_core::schedule::parse_date(&field.read(cx).value(), civil(today));
                        let draft = &mut this.programs.later;
                        if let Some((year, month, day)) = typed {
                            let shift = days_from_civil(year, month, day) - today;
                            if (0..=LATER_DAYS).contains(&shift) {
                                draft.day_shift = shift;
                                draft.pick = LaterPick::Custom;
                            }
                        }
                        let text = date_text(today + draft.day_shift);
                        field.update(cx, |input, cx| input.set_value(text, window, cx));
                        cx.notify();
                    }
                },
            ),
            cx.subscribe_in(
                &later_time,
                window,
                |this: &mut AflaApp, field, event, window, cx| {
                    if typed(event) {
                        let draft = &mut this.programs.later;
                        if let Some(minutes) =
                            afla_core::schedule::parse_clock(&field.read(cx).value())
                        {
                            draft.minutes = minutes;
                            draft.pick = LaterPick::Custom;
                        }
                        let text = clock(draft.minutes);
                        field.update(cx, |input, cx| input.set_value(text, window, cx));
                        cx.notify();
                    }
                },
            ),
            cx.subscribe_in(
                &notice,
                window,
                |this: &mut AflaApp, field, event, window, cx| {
                    if typed(event) {
                        let draft = &mut this.programs.later;
                        if let Ok(amount) = field.read(cx).value().trim().parse::<u16>() {
                            draft.notice_amount = clamp_notice(amount, draft.notice_hours);
                            draft.notice = true;
                        }
                        let text = draft.notice_amount.to_string();
                        field.update(cx, |input, cx| input.set_value(text, window, cx));
                        cx.notify();
                    }
                },
            ),
        ];
        (
            Self {
                time,
                speed_slider,
                speed,
                search,
                later_date,
                later_time,
                notice,
                auto_notice,
            },
            subscriptions,
        )
    }

    /// Each field shows what the window holds, unless the user is typing in it.
    pub fn sync(app: &AflaApp, window: &mut Window, cx: &mut App) {
        let fields = &app.sched_fields;
        if let Some(draft) = &app.sched_panel {
            write_unless_typing(&fields.time, clock(draft.auto.minutes), window, cx);
            crate::zoom_bar::sync_field(&fields.speed, draft.speed.mbps, window, cx);
            crate::zoom_bar::sync_field(&fields.auto_notice, draft.notice_amount, window, cx);
            let shown = fields.speed_slider.read(cx).value().end();
            let wanted = f32::from(draft.speed.mbps);
            if (shown - wanted).abs() > 0.5 {
                fields
                    .speed_slider
                    .update(cx, |slider, cx| slider.set_value(wanted, window, cx));
            }
        }
        if app.programs.popup.is_some() {
            let later = app.programs.later;
            let (now, offset) = (crate::schedule::now(), crate::schedule::local_offset());
            let (today, _, _) = local_parts(now, offset);
            write_unless_typing(
                &fields.later_date,
                date_text(today + later.day_shift),
                window,
                cx,
            );
            write_unless_typing(&fields.later_time, clock(later.minutes), window, cx);
            crate::zoom_bar::sync_field(&fields.notice, later.notice_amount, window, cx);
        }
    }
}

/// What is typed in "Later…" counts even if "Schedule" is clicked before
/// Enter or leaving the field: day, time and the notice's number.
pub fn take_typed_later(app: &mut AflaApp, cx: &App) {
    let fields = &app.sched_fields;
    let draft = &mut app.programs.later;
    if draft.pick == LaterPick::Custom {
        let (now, offset) = (crate::schedule::now(), crate::schedule::local_offset());
        let (today, _, _) = local_parts(now, offset);
        if let Some((year, month, day)) =
            afla_core::schedule::parse_date(&fields.later_date.read(cx).value(), civil(today))
        {
            let shift = days_from_civil(year, month, day) - today;
            if (0..=LATER_DAYS).contains(&shift) {
                draft.day_shift = shift;
            }
        }
        if let Some(minutes) = afla_core::schedule::parse_clock(&fields.later_time.read(cx).value())
        {
            draft.minutes = minutes;
        }
    }
    if draft.notice
        && let Ok(amount) = fields.notice.read(cx).value().trim().parse::<u16>()
    {
        draft.notice_amount = clamp_notice(amount, draft.notice_hours);
    }
}

/// The same for "Automatic updates": the time and the speed typed.
pub fn take_typed_schedule(app: &mut AflaApp, cx: &App) {
    let notice = app
        .sched_fields
        .auto_notice
        .read(cx)
        .value()
        .trim()
        .parse::<u16>()
        .ok();
    let time = afla_core::schedule::parse_clock(&app.sched_fields.time.read(cx).value());
    let speed = app
        .sched_fields
        .speed
        .read(cx)
        .value()
        .trim()
        .parse::<u16>()
        .ok();
    if let Some(draft) = app.sched_panel.as_mut() {
        if let Some(minutes) = time {
            draft.auto.minutes = minutes;
        }
        if let Some(mbps) = speed {
            draft.speed.mbps = mbps.clamp(SpeedLimit::MIN_MBPS, SpeedLimit::MAX_MBPS);
        }
        if draft.notice_on
            && let Some(amount) = notice
        {
            draft.notice_amount = clamp_notice(amount, draft.notice_hours);
        }
    }
}

/// Minutes 1-1440, or hours 1-24: up to 24 hours before.
pub fn clamp_notice(amount: u16, hours: bool) -> u16 {
    let most = if hours {
        (NOTICE_MAX_MINUTES / 60) as u16
    } else {
        NOTICE_MAX_MINUTES as u16
    };
    amount.clamp(1, most)
}

fn write_unless_typing(
    field: &Entity<InputState>,
    text: String,
    window: &mut Window,
    cx: &mut App,
) {
    let typing = field.read(cx).focus_handle(cx).is_focused(window);
    if !typing && field.read(cx).value() != text.as_str() {
        field.update(cx, |input, cx| input.set_value(text, window, cx));
    }
}

/// A field for a time or a date, as tall as the buttons beside it.
pub fn text_box(
    key: &'static str,
    field: &Entity<InputState>,
    label: &'static str,
    width: f32,
    ui: &Ui,
) -> Stateful<Div> {
    let p = ui.p;
    div()
        .id(key)
        .w(size_px(width))
        .h(size_px(30.))
        .px_2()
        .flex()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .border_color(p.border_strong)
        .bg(p.background)
        .child(
            Input::new(field)
                .aria_label(label)
                .appearance(false)
                .px_0()
                .text_sm()
                .font_family(MONO)
                .text_align(TextAlign::Center),
        )
}

#[cfg(test)]
mod tests {
    use super::{clamp_notice, date_text};

    #[test]
    fn notices_stay_within_a_day() {
        assert_eq!(clamp_notice(0, false), 1);
        assert_eq!(clamp_notice(90, false), 90);
        assert_eq!(clamp_notice(2000, false), 1440);
        assert_eq!(clamp_notice(30, true), 24);
        assert_eq!(date_text(20_785), "28/11/2026");
    }
}
