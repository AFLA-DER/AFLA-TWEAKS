//! The chosen screen's colors and NVIDIA's super resolution for videos (the
//! user's request, 25/12/2026). The driver applies and keeps them; what it
//! had goes in the originals first.

use std::sync::{Mutex, PoisonError};

use afla_core::graphics::{Level, Part, ScreenColors, VIDEO_LEVELS, note};
use afla_core::log::LogTag;
use afla_core::originals::Original;
use afla_system::display::Monitor;
use afla_system::graphics;
use gpui_kit::assets::IconName;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::graphics as text;
use crate::settings_store::{self, change_with_original};
use crate::widgets::{
    ButtonKind, Ui, at_base_size, body_text, card, icon_badge, section_title, segmented, size_px,
    small_button,
};

/// Before the changes of this page in the originals.
pub const PREFIX: &str = "screen/";
const VIDEO: &str = "video";

/// One change at a time: each asks the driver, then writes two files.
static CHANGING: Mutex<()> = Mutex::new(());

#[derive(Default)]
pub struct Colors {
    /// The drivers were asked since the page opened.
    pub asked: bool,
    /// `None`: not read yet.
    read: Option<Result<Vec<ScreenColors>, String>>,
    bars: Vec<Bar>,
    /// `None`: no card with super resolution.
    video: Option<u32>,
}

struct Bar {
    device: String,
    part: Part,
    slider: Entity<SliderState>,
    _moved: Subscription,
}

fn key(id: &str, part: Part) -> String {
    format!("{PREFIX}{}/{id}", part.name())
}

fn number(value: i32) -> Option<Original> {
    Some(Original::Number(value as u32))
}

/// Asks the drivers, off the window's thread.
pub fn read(cx: &mut Context<AflaApp>) {
    let colors = cx.background_executor().spawn(async { graphics::colors() });
    let video = cx.background_executor().spawn(async { graphics::video() });
    cx.spawn(async move |this, cx| {
        let colors = colors.await;
        let _ = this.update(cx, |this, cx| shown(this, colors, cx));
        let video = video.await;
        let _ = this.update(cx, |this, cx| {
            this.hardware.colors.video = video.ok().flatten();
            cx.notify();
        });
    })
    .detach();
}

/// Draws what the drivers have, each bar where its value is.
fn shown(app: &mut AflaApp, read: Result<Vec<ScreenColors>, String>, cx: &mut Context<AflaApp>) {
    let mut bars = Vec::new();
    for screen in read.iter().flatten() {
        for level in &screen.levels {
            let slider = cx.new(|_| {
                SliderState::new()
                    .min(level.min as f32)
                    .max(level.max as f32)
                    .step(level.step as f32)
                    .default_value(level.now as f32)
            });
            let (device, part) = (screen.device.clone(), level.part);
            let moved = cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
                if let SliderEvent::Release(value) = event {
                    let asked = vec![(part, value.end().round() as i32)];
                    change(this, &device, asked, cx);
                }
                cx.notify();
            });
            bars.push(Bar {
                device: screen.device.clone(),
                part,
                slider,
                _moved: moved,
            });
        }
    }
    app.hardware.colors.bars = bars;
    app.hardware.colors.read = Some(read);
    cx.notify();
}

/// Sets colors of a screen. The bars stay where they are when it goes well;
/// otherwise they go back to what the driver has.
fn change(app: &mut AflaApp, device: &str, asked: Vec<(Part, i32)>, cx: &mut Context<AflaApp>) {
    let Some(Ok(screens)) = &mut app.hardware.colors.read else {
        return;
    };
    let Some(screen) = screens.iter_mut().find(|screen| screen.device == device) else {
        return;
    };
    let mut changes = Vec::new();
    for (part, value) in asked {
        let level = screen.levels.iter_mut().find(|level| level.part == part);
        if let Some(level) = level.filter(|level| level.now != value) {
            changes.push((level.clone(), value));
            level.now = value;
        }
    }
    if changes.is_empty() {
        return;
    }
    let (id, device) = (screen.id.clone(), device.to_string());
    let task = cx.background_executor().spawn(async move {
        let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        changes
            .into_iter()
            .try_for_each(|(level, value)| set(&id, &device, &level, value))
    });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |_, cx| {
            if let Err(error) = result {
                failed(&error, cx);
                read(cx);
            }
        });
    })
    .detach();
}

fn set(id: &str, device: &str, level: &Level, value: i32) -> Result<(), String> {
    change_with_original(
        &key(id, level.part),
        number(level.now),
        number(value),
        || graphics::set_color(device, level.part, value),
    )?;
    settings_store::edit_colors(|saved| note(saved, id, level, value))
}

fn failed(error: &str, cx: &mut Context<AflaApp>) {
    let said = text::SET_FAILED[crate::i18n::at(cx)];
    settings_store::set_failure_in(cx, LogTag::Windows, format!("{said}: {error}"));
}

fn set_video(app: &mut AflaApp, level: u32, cx: &mut Context<AflaApp>) {
    let Some(before) = app.hardware.colors.video.filter(|now| *now != level) else {
        return;
    };
    app.hardware.colors.video = Some(level);
    cx.notify();
    let task = cx.background_executor().spawn(async move {
        let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let [was, now] = [before, level].map(|level| Some(Original::Number(level)));
        change_with_original(&format!("{PREFIX}{VIDEO}"), was, now, || {
            graphics::set_video(level)
        })
    });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |_, cx| {
            if let Err(error) = result {
                failed(&error, cx);
                read(cx);
            }
        });
    })
    .detach();
}

/// Puts back one value of this page, by its key in the originals.
pub fn undo(key: &str) -> Result<(), String> {
    let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let all = settings_store::originals();
    let Some(Some(Original::Number(before))) = all.get(key) else {
        return Err("no original".into());
    };
    let rest = key.strip_prefix(PREFIX).ok_or("unknown key")?;
    if rest == VIDEO {
        graphics::set_video(*before)?;
    } else {
        let (part, id) = rest.split_once('/').ok_or("unknown key")?;
        let part = Part::of(part).ok_or("unknown color")?;
        let before = *before as i32;
        let screens = graphics::colors()?;
        // Its monitor has to be connected.
        let screen = screens.iter().find(|screen| screen.id == id);
        let screen = screen.ok_or("this screen is not connected")?;
        let level = screen.levels.iter().find(|level| level.part == part);
        let level = level.ok_or("not offered by the driver")?;
        graphics::set_color(&screen.device, part, before)?;
        settings_store::edit_colors(|saved| note(saved, id, level, before))?;
    }
    settings_store::edit_originals(|all| all.forget(key))
}

/// What a changed value is called, from its key without `PREFIX`.
pub fn change_title(rest: &str, at: usize) -> String {
    let part = rest.split_once('/').and_then(|(part, _)| Part::of(part));
    match part {
        Some(part) => format!("{}: {}", text::COLORS[at], text::part(part)[at]),
        None => text::VIDEO[at].to_string(),
    }
}

/// The colors of the chosen monitor.
pub fn colors_card(
    app: &AflaApp,
    monitor: &Monitor,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let state = &app.hardware.colors;
    let screen = match &state.read {
        Some(Ok(screens)) => screens
            .iter()
            .find(|screen| screen.device == monitor.device)
            .filter(|screen| !screen.levels.is_empty()),
        _ => None,
    };
    let said = match (&state.read, screen) {
        (None, _) => text::READING[at].to_string(),
        (Some(Err(error)), _) => format!("{}: {error}", text::COLORS_FAILED[at]),
        (_, None) => text::COLORS_NONE[at].replace("{adapter}", &monitor.adapter),
        (_, Some(_)) => text::COLORS_TEXT[at].replace("{name}", &monitor.name),
    };
    let changed = screen
        .map(|screen| {
            screen
                .levels
                .iter()
                .filter(|level| level.now != level.default)
                .map(|level| (level.part, level.default))
                .collect::<Vec<_>>()
        })
        .filter(|changed| !changed.is_empty());
    let device = monitor.device.clone();
    let defaults = changed.map(|changed| {
        small_button(
            "hw-colors-defaults",
            text::DEFAULTS[at],
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                change(this, &device, changed.clone(), cx);
                // The bars go to the new values.
                if let Some(read) = this.hardware.colors.read.clone() {
                    shown(this, read, cx);
                }
            }),
            ui,
            cx,
        )
    });
    let bars: Vec<Div> = state
        .bars
        .iter()
        .filter(|bar| screen.is_some() && bar.device == monitor.device)
        .map(|bar| {
            let value = bar.slider.read(cx).value().end().round();
            let unit = match bar.part {
                Part::Vibrance => "%",
                Part::Hue => "°",
                _ => "",
            };
            let name = text::part(bar.part)[at];
            h_flex()
                .gap_4()
                .items_center()
                .child(div().w(size_px(96.)).flex_shrink_0().text_sm().child(name))
                .child(div().flex_1().max_w(size_px(420.)).child(at_base_size(
                    Slider::new(&bar.slider).accessibility_label(name),
                )))
                .child(
                    div()
                        .w(size_px(48.))
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(p.muted)
                        .child(format!("{value}{unit}")),
                )
        })
        .collect();
    card(&p)
        .gap_4()
        .child(head(IconName::Palette, text::COLORS[at], said, ui).children(defaults))
        .children(bars)
}

/// NVIDIA's super resolution, for all the screens; nothing on cards without.
pub fn video_card(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Option<Div> {
    let level = app.hardware.colors.video?;
    let this = cx.entity().downgrade();
    let picker = segmented(
        "hw-video",
        VIDEO_LEVELS
            .into_iter()
            .map(|level| (level, text::video_level(level)[at].into()))
            .collect(),
        level,
        ui,
        cx,
        move |level, cx| {
            let _ = this.update(cx, |this, cx| set_video(this, level, cx));
        },
    );
    let said = text::VIDEO_TEXT[at].to_string();
    Some(
        card(&ui.p)
            .gap_4()
            .child(head(IconName::Sparkles, text::VIDEO[at], said, ui))
            .child(h_flex().flex_wrap().child(picker)),
    )
}

fn head(icon: IconName, title: &'static str, said: String, ui: &Ui) -> Div {
    let p = ui.p;
    h_flex()
        .gap_3()
        .items_center()
        .child(icon_badge(icon, p.accent, 40., &p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(section_title(title))
                .child(body_text(said, &p)),
        )
}
