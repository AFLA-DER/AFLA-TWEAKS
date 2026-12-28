//! The chosen screen's colors, and what the drivers do to videos (the user's
//! requests, 25/12/2026). A color the driver has goes through the driver; the
//! others go through Windows' curve, so every card has brightness, contrast and
//! gamma. What was there goes in the originals first.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use afla_core::graphics::{Level, Part, ScreenColors, VIDEO_LEVELS, Video, note};
use afla_core::light::{self, Light};
use afla_core::log::LogTag;
use afla_core::night_light::NightLight;
use afla_core::originals::Original;
use afla_system::display::filter::{self, Filter, State as FilterState};
use afla_system::display::hdr::{self, Hdr};
use afla_system::display::profiles::{self, Profiles};
use afla_system::display::{Monitor, curve, layout, night};
use afla_system::graphics;
use gpui_kit::assets::IconName;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};
use crate::i18n::graphics as text;
use crate::i18n::screen as screen_text;
use crate::input_page::reel::{self, Back, Look, Target};
use crate::motion::reveal;
use crate::settings_page::row;
use crate::settings_store::{self, change_with_original};
use crate::switch::switch;
use crate::widgets::{
    ButtonKind, ClickHandler, MONO, Ui, at_base_size, attention, card, choice_card, fitting_grid,
    icon_button, segmented, size_px, small_button,
};

/// Before the changes of this page in the originals.
pub const PREFIX: &str = "screen/";
/// The HDR of one screen, before its path.
pub const HDR: &str = "hdr";
/// Automatic color management for apps on one screen, before its path.
pub const WIDE: &str = "wide";
/// The color profile of one screen, before its path.
pub const PROFILE: &str = "profile";
/// Windows' night light.
pub const NIGHT: &str = "night";
/// HDR in the videos of the web.
const HDR_VIDEO: &str = "hdr-video";
/// Windows' color filter.
const FILTER: &str = "filter";

/// The order of the bars.
const ORDER: [Part; 6] = [
    Part::Brightness,
    Part::Contrast,
    Part::Gamma,
    Part::Vibrance,
    Part::Saturation,
    Part::Hue,
];

/// One change at a time: each asks Windows or a driver, then writes two files.
static CHANGING: Mutex<()> = Mutex::new(());

/// What Windows and the drivers have for every screen.
#[derive(Clone, Default)]
struct Reading {
    screens: Vec<ScreenColors>,
    /// The curve of each screen without our light, by its path.
    found: HashMap<String, Vec<u16>>,
    /// The drivers gave no answer: Windows' part is there all the same.
    failed: Option<String>,
}

#[derive(Default)]
pub struct Colors {
    /// Read since the page opened.
    pub asked: bool,
    /// `None`: not read yet.
    read: Option<Reading>,
    bars: Vec<Bar>,
    videos: Vec<(Video, u32)>,
    pub hdr: Vec<Hdr>,
    hdr_video: Option<u32>,
    /// Microsoft's app that calibrates HDR, when it is installed.
    calibration: Option<String>,
    /// Windows' night light, once read.
    pub night: Option<Result<NightLight, String>>,
    pub profiles: Vec<Profiles>,
    /// Windows' color filter, once read.
    filter: Option<Result<FilterState, String>>,
    /// The keys of what the app changed here and still knows the original of.
    changed: Vec<String>,
    /// The curve is following a bar.
    following: bool,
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

fn reading() -> Reading {
    let (screens, failed) = match graphics::colors() {
        Ok(screens) => (screens, None),
        Err(error) => {
            let names = layout::names().into_iter();
            let bare = names.map(|(id, device)| ScreenColors {
                id,
                device,
                levels: Vec::new(),
            });
            (bare.collect(), Some(error))
        }
    };
    let saved = settings_store::colors();
    let mut reading = Reading {
        screens,
        failed,
        ..Reading::default()
    };
    for screen in &mut reading.screens {
        if let Some(now) = curve::read(&screen.device) {
            let chosen = Light::saved(&saved.saved, &screen.id);
            let (found, light) = light::read(&now, saved.found(&screen.id), chosen);
            for level in light.levels() {
                if !screen.levels.iter().any(|one| one.part == level.part) {
                    screen.levels.push(level);
                }
            }
            reading.found.insert(screen.id.clone(), found);
        }
        let place = |level: &Level| ORDER.iter().position(|part| *part == level.part);
        screen.levels.sort_by_key(place);
    }
    reading
}

/// The keys of this page in the originals.
fn changed_keys() -> Vec<String> {
    let all = settings_store::originals();
    all.under(PREFIX)
        .map(|(rest, _)| format!("{PREFIX}{rest}"))
        .collect()
}

/// Asks Windows and the drivers, off the window's thread.
pub fn read(cx: &mut Context<AflaApp>) {
    super::custom::read(cx);
    let colors = cx
        .background_executor()
        .spawn(async { (reading(), changed_keys()) });
    let hdr = cx
        .background_executor()
        .spawn(async { (hdr::read(), hdr::video(), filter::read()) });
    let managed = cx
        .background_executor()
        .spawn(async { (night::read(), profiles::read(), hdr::calibration()) });
    let videos = cx.background_executor().spawn(async { graphics::videos() });
    cx.spawn(async move |this, cx| {
        let hdr = hdr.await;
        let _ = this.update(cx, |this, cx| {
            let colors = &mut this.hardware.colors;
            (colors.hdr, colors.hdr_video) = (hdr.0, hdr.1);
            colors.filter = Some(made_up().map_or(hdr.2, Ok));
            reel::settled(cx);
            cx.notify();
        });
        let managed = managed.await;
        let _ = this.update(cx, |this, cx| {
            let colors = &mut this.hardware.colors;
            colors.night = Some(managed.0);
            (colors.profiles, colors.calibration) = (managed.1, managed.2);
            reel::settled(cx);
            cx.notify();
        });
        let (colors, changed) = colors.await;
        let _ = this.update(cx, |this, cx| {
            this.hardware.colors.changed = changed;
            shown(this, colors, cx);
        });
        let videos = videos.await;
        let _ = this.update(cx, |this, cx| {
            this.hardware.colors.videos = videos.unwrap_or_default();
            cx.notify();
        });
    })
    .detach();
}

/// Development builds only: AFLA_DEV_FILTER=on or off shows a made-up filter.
fn made_up() -> Option<FilterState> {
    dev_env("AFLA_DEV_FILTER").map(|what| FilterState {
        on: what == "on",
        filter: Filter::GreenWeak,
        intensity: 100,
        boost: 70,
    })
}

/// After the app changed the resolution, the place or the HDR of a screen:
/// Windows may have dropped the light chosen for it.
pub fn after_switch(cx: &mut Context<AflaApp>) {
    let task = cx.background_executor().spawn(async {
        let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        settings_store::restore_lights();
    });
    cx.spawn(async move |this, cx| {
        task.await;
        let _ = this.update(cx, |_, cx| read(cx));
    })
    .detach();
}

/// Draws what there is, each bar where its value is.
fn shown(app: &mut AflaApp, read: Reading, cx: &mut Context<AflaApp>) {
    let mut bars = Vec::new();
    for screen in &read.screens {
        for level in &screen.levels {
            let slider = cx.new(|_| {
                SliderState::new()
                    .min(level.min as f32)
                    .max(level.max as f32)
                    .step(level.step as f32)
                    .default_value(level.now as f32)
            });
            let (device, part, light) = (screen.device.clone(), level.part, level.light);
            let moved = cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
                match event {
                    SliderEvent::Release(value) => {
                        let asked = vec![(part, value.end().round() as i32)];
                        change(this, &device, asked, cx);
                    }
                    // A driver takes too long to follow the mouse.
                    SliderEvent::Change(_) if light => follow(this, &device, cx),
                    SliderEvent::Change(_) => {}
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

/// The curve the bars of a screen ask for now.
fn asked(app: &AflaApp, device: &str, cx: &App) -> Option<Vec<u16>> {
    let colors = &app.hardware.colors;
    let read = colors.read.as_ref()?;
    let screen = read.screens.iter().find(|one| one.device == device)?;
    let at = |part| {
        let bar = (colors.bars.iter()).find(|bar| bar.device == device && bar.part == part)?;
        Some(bar.slider.read(cx).value().end().round() as i32)
    };
    let light = (screen.levels.iter().filter(|level| level.light))
        .fold(Light::default(), |light, level| {
            light.with(level.part, at(level.part).unwrap_or(level.now))
        });
    Some(light.over(read.found.get(&screen.id)?))
}

/// The screen follows a bar while it moves; what it was set to is noted when
/// the bar is let go (`change`).
fn follow(app: &mut AflaApp, device: &str, cx: &mut Context<AflaApp>) {
    if app.hardware.colors.following {
        return;
    }
    app.hardware.colors.following = true;
    let device = device.to_string();
    cx.spawn(async move |this, cx| {
        let mut last = None;
        loop {
            // Until the bars stand still.
            let next = this.update(cx, |this, cx| {
                let next = asked(this, &device, cx).filter(|next| last.as_ref() != Some(next));
                this.hardware.colors.following = next.is_some();
                next
            });
            let Ok(Some(next)) = next else { break };
            last = Some(next.clone());
            let device = device.clone();
            cx.background_executor()
                .spawn(async move {
                    let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
                    // `change` says it when Windows refuses.
                    let _ = curve::write(&device, &next);
                })
                .await;
        }
    })
    .detach();
}

/// Does a change off the window's thread; when it fails, says it and shows
/// what is there.
pub fn work(cx: &mut Context<AflaApp>, job: impl FnOnce() -> Result<(), String> + Send + 'static) {
    let task = cx.background_executor().spawn(async move {
        let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        (job(), changed_keys())
    });
    cx.spawn(async move |this, cx| {
        let (result, changed) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.hardware.colors.changed = changed;
            cx.notify();
            if let Err(error) = result {
                let said = text::SET_FAILED[crate::i18n::at(cx)];
                settings_store::set_failure_in(cx, LogTag::Windows, format!("{said}: {error}"));
                read(cx);
            }
        });
    })
    .detach();
}

/// Sets colors of a screen. The bars stay where they are when it goes well;
/// otherwise they go back to what there is.
fn change(app: &mut AflaApp, device: &str, asked: Vec<(Part, i32)>, cx: &mut Context<AflaApp>) {
    let Some(read) = &mut app.hardware.colors.read else {
        return;
    };
    let Some(screen) = read.screens.iter_mut().find(|one| one.device == device) else {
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
    let screen = screen.clone();
    let found = read.found.get(&screen.id).cloned();
    work(cx, move || {
        changes.into_iter().try_for_each(|(level, value)| {
            change_with_original(
                &key(&screen.id, level.part),
                number(level.now),
                number(value),
                || put(&screen, &level, value, found.as_deref()),
            )?;
            noted(&screen.id, &level, value, found.as_deref())
        })
    });
}

/// `screen`: with the values asked. The curve holds all of them at once.
fn put(
    screen: &ScreenColors,
    level: &Level,
    value: i32,
    found: Option<&[u16]>,
) -> Result<(), String> {
    if !level.light {
        return graphics::set_color(&screen.device, level.part, value);
    }
    let light = Light::of(&screen.levels).with(level.part, value);
    curve::write(&screen.device, &light.over(found.ok_or("no curve")?))
}

/// Kept for the next sign-in.
fn noted(id: &str, level: &Level, value: i32, found: Option<&[u16]>) -> Result<(), String> {
    settings_store::edit_colors(|all| {
        note(&mut all.saved, id, level, value);
        if let Some(found) = found.filter(|_| level.light) {
            all.set_found(id, found);
        }
    })
}

fn set_video(app: &mut AflaApp, video: Video, level: u32, cx: &mut Context<AflaApp>) {
    let videos = &mut app.hardware.colors.videos;
    let Some(one) = videos.iter_mut().find(|(one, _)| *one == video) else {
        return;
    };
    let before = std::mem::replace(&mut one.1, level);
    if before == level {
        return;
    }
    cx.notify();
    work(cx, move || {
        let [was, now] = [before, level].map(|level| Some(Original::Number(level)));
        change_with_original(&format!("{PREFIX}{}", video.name()), was, now, || {
            graphics::set_video(video, level)
        })
    });
}

/// Turns `HDR` or `WIDE` on or off for a screen.
pub fn set_advanced(
    app: &mut AflaApp,
    id: &str,
    what: &'static str,
    on: bool,
    cx: &mut Context<AflaApp>,
) {
    let Some(one) = app.hardware.colors.hdr.iter_mut().find(|one| one.id == id) else {
        return;
    };
    match what {
        HDR => one.on = on,
        _ => one.wide = on,
    }
    cx.notify();
    let id = id.to_string();
    let task = cx.background_executor().spawn(async move {
        let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let [was, now] = [!on, on].map(|on| Some(Original::Number(on.into())));
        change_with_original(&format!("{PREFIX}{what}/{id}"), was, now, || {
            put_advanced(&id, what, on)
        })
    });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |_, cx| {
            if let Err(error) = result {
                let said = match what {
                    HDR => text::HDR_FAILED,
                    _ => text::SET_FAILED,
                }[crate::i18n::at(cx)];
                settings_store::set_failure_in(cx, LogTag::Windows, format!("{said}: {error}"));
            }
            after_switch(cx);
        });
    })
    .detach();
}

fn put_advanced(id: &str, what: &str, on: bool) -> Result<(), String> {
    match what {
        HDR => hdr::set(id, on),
        _ => hdr::set_wide(id, on),
    }
}

fn set_hdr_video(app: &mut AflaApp, on: bool, cx: &mut Context<AflaApp>) {
    let before = app.hardware.colors.hdr_video.replace(on.into());
    cx.notify();
    work(cx, move || {
        let now = Some(u32::from(on));
        change_with_original(
            &format!("{PREFIX}{HDR_VIDEO}"),
            before.map(Original::Number),
            now.map(Original::Number),
            || hdr::set_video(now),
        )
    });
}

/// Puts back one value of this page, by its key in the originals.
pub fn undo(key: &str) -> Result<(), String> {
    let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let all = settings_store::originals();
    let original = all.get(key).ok_or("no original")?;
    let rest = key.strip_prefix(PREFIX).ok_or("unknown key")?;
    if let Some(Original::Text(before)) = original {
        match rest.split_once('/') {
            Some((PROFILE, id)) => {
                profiles::choose(id, (!before.is_empty()).then_some(before))?;
            }
            None if rest == NIGHT => {
                night::set(NightLight::from_text(before).ok_or("unknown night light")?)?;
            }
            None if rest == FILTER => {
                filter::set(filter::read()?.back_to(before).ok_or("unknown filter")?)?;
            }
            _ => return Err("unknown key".into()),
        }
        return settings_store::edit_originals(|all| all.forget(key));
    }
    let before = match original {
        Some(Original::Number(before)) => Some(*before),
        None => None,
        _ => return Err("not a number".into()),
    };
    if rest == HDR_VIDEO {
        hdr::set_video(before)?;
    } else {
        let before = before.ok_or("no original")?;
        match rest.split_once('/') {
            None => graphics::set_video(Video::of(rest).ok_or("unknown key")?, before)?,
            Some((what @ (HDR | WIDE), id)) => {
                put_advanced(id, what, before != 0)?;
                settings_store::restore_lights();
            }
            Some((part, id)) => {
                let part = Part::of(part).ok_or("unknown color")?;
                let reading = reading();
                // Its monitor has to be connected.
                let screen = reading.screens.iter().find(|screen| screen.id == id);
                let screen = screen.ok_or("this screen is not connected")?;
                let level = screen.levels.iter().find(|level| level.part == part);
                let level = level.ok_or("not offered by the driver")?;
                let found = reading.found.get(id).map(Vec::as_slice);
                put(screen, level, before as i32, found)?;
                noted(id, level, before as i32, found)?;
            }
        }
    }
    settings_store::edit_originals(|all| all.forget(key))
}

/// Puts back the colors of one screen as they were before the app: `keys` are
/// those of its colors in the originals. One that fails does not stop the others.
fn put_back(app: &mut AflaApp, keys: Vec<String>, cx: &mut Context<AflaApp>) {
    // The button goes at once: `read` brings it back for what stays changed.
    app.hardware
        .colors
        .changed
        .retain(|key| !keys.contains(key));
    cx.notify();
    // `undo` takes `CHANGING` by itself.
    let task = cx.background_executor().spawn(async move {
        let failed = keys.iter().filter_map(|key| undo(key).err());
        failed.collect::<Vec<_>>()
    });
    cx.spawn(async move |this, cx| {
        let failed = task.await;
        let _ = this.update(cx, |_, cx| {
            if let Some(error) = failed.first() {
                let said = text::PUT_BACK_FAILED[crate::i18n::at(cx)];
                settings_store::set_failure_in(cx, LogTag::Windows, format!("{said}: {error}"));
            }
            read(cx);
        });
    })
    .detach();
}

/// Of the keys changed, those of the colors of the screen `id`: not its HDR.
fn colors_of(changed: &[String], id: &str) -> Vec<String> {
    ORDER
        .into_iter()
        .map(|part| key(id, part))
        .filter(|key| changed.contains(key))
        .collect()
}

/// What a changed value is called, from its key without `PREFIX`.
pub fn change_title(rest: &str, at: usize) -> String {
    match rest.split_once('/') {
        Some((HDR, _)) => text::HDR_SCREEN[at].to_string(),
        Some((WIDE, _)) => screen_text::WIDE[at].to_string(),
        Some((PROFILE, _)) => screen_text::PROFILE[at].to_string(),
        Some((part, _)) => match Part::of(part) {
            Some(part) => format!("{}: {}", text::COLORS[at], text::part(part)[at]),
            None => text::COLORS[at].to_string(),
        },
        None if rest == HDR_VIDEO => text::HDR_VIDEO[at].to_string(),
        None if rest == FILTER => text::FILTERS[at].to_string(),
        None if rest == NIGHT => screen_text::NIGHT[at].to_string(),
        None => Video::of(rest).map_or(rest.to_string(), |video| {
            text::video(video)[0][at].to_string()
        }),
    }
}

/// HDR on the chosen screen, when Windows can say.
fn hdr_of<'a>(app: &'a AflaApp, monitor: &Monitor) -> Option<&'a Hdr> {
    (app.hardware.colors.hdr.iter()).find(|one| one.device == monitor.device)
}

/// Some colors of a screen go to their first values, and their bars too.
fn to_defaults(
    app: &mut AflaApp,
    device: &str,
    parts: Vec<(Part, i32)>,
    cx: &mut Context<AflaApp>,
) {
    change(app, device, parts, cx);
    if let Some(read) = app.hardware.colors.read.clone() {
        shown(app, read, cx);
    }
}

/// The colors of the chosen monitor, beside a picture that shows them.
/// `number`: the one it has in the drawing.
pub fn colors_card(
    app: &AflaApp,
    monitor: &Monitor,
    number: Option<usize>,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let state = &app.hardware.colors;
    let screen = (state.read.iter().flat_map(|read| &read.screens))
        .find(|screen| screen.device == monitor.device);
    let name = super::named(monitor, number);
    let said = match (&state.read, screen) {
        (None, _) => text::READING[at].to_string(),
        (_, Some(screen)) if !screen.levels.is_empty() => {
            text::COLORS_TEXT[at].replace("{name}", &name)
        }
        _ => text::COLORS_NONE[at].to_string(),
    };
    let hdr = hdr_of(app, monitor).is_some_and(|hdr| hdr.on);
    let offered = |part: Part| {
        let level = screen?.levels.iter().find(|level| level.part == part)?;
        // With HDR on Windows does not use the curve as it is.
        (!(hdr && level.light)).then_some(level)
    };
    let changed: Vec<(Part, i32)> = (ORDER.into_iter().filter_map(offered))
        .filter(|level| level.now != level.default)
        .map(|level| (level.part, level.default))
        .collect();
    let device = monitor.device.clone();
    let defaults = (!changed.is_empty()).then(|| {
        small_button(
            "hw-colors-defaults",
            text::DEFAULTS[at],
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                to_defaults(this, &device, changed.clone(), cx)
            }),
            ui,
            cx,
        )
    });
    let before = (screen.map(|screen| colors_of(&state.changed, &screen.id)))
        .filter(|keys| !keys.is_empty())
        .map(|keys| {
            small_button(
                "hw-colors-before",
                text::PUT_BACK[at],
                Some(IconName::Undo2),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| put_back(this, keys.clone(), cx)),
                ui,
                cx,
            )
        });
    let bars: Vec<Div> = (state.bars.iter())
        .filter(|bar| bar.device == monitor.device)
        .filter_map(|bar| Some((bar, offered(bar.part)?)))
        .map(|(bar, level)| {
            let light = level.light;
            let value = bar.slider.read(cx).value().end().round();
            let value = match bar.part {
                Part::Gamma => {
                    let value = format!("{:.2}", value / 100.);
                    if at == 0 {
                        value.replace('.', ",")
                    } else {
                        value
                    }
                }
                Part::Hue => format!("{value}°"),
                Part::Vibrance => format!("{value}%"),
                Part::Brightness | Part::Contrast if light => format!("{value}%"),
                // As AMD's own program writes them.
                Part::Brightness | Part::Contrast | Part::Saturation => format!("{value}"),
            };
            let name = text::part(bar.part)[at];
            let back = (level.now != level.default).then(|| -> ClickHandler {
                let (device, first) = (bar.device.clone(), vec![(level.part, level.default)]);
                Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    to_defaults(this, &device, first.clone(), cx)
                }))
            });
            // One short row each, like the values of the mouse.
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .child(div().w(size_px(170.)).flex_shrink_0().child(at_base_size(
                    Slider::new(&bar.slider).accessibility_label(name),
                )))
                .child(
                    div()
                        .w(size_px(52.))
                        .flex_shrink_0()
                        .text_right()
                        .font_family(MONO)
                        .text_sm()
                        .text_color(p.muted)
                        .child(value),
                )
                .child(icon_button(
                    format!("hw-color-back-{name}"),
                    IconName::Undo2,
                    text::DEFAULT_ONE[at],
                    30.,
                    p.surface,
                    back,
                    ui,
                    cx,
                ))
        })
        .collect();
    let failed = (state.read.as_ref())
        .and_then(|read| read.failed.as_ref())
        .map(|error| attention(format!("{}: {error}", text::COLORS_FAILED[at]), &p));
    // Which ones go through Windows depends on the card.
    let light: Vec<String> = (screen.iter().flat_map(|screen| &screen.levels))
        .filter(|level| level.light)
        .map(|level| text::part(level.part)[at].to_lowercase())
        .collect();
    let brightness = offered(Part::Brightness).map(|_| text::BRIGHTNESS_NOTE[at].to_string());
    let lost = (!light.is_empty()).then(|| {
        let said = if hdr {
            text::LIGHT_IN_HDR
        } else {
            text::LIGHT_NOTE
        };
        said[at].replace("{parts}", &light.join(", "))
    });
    let notes = brightness.into_iter().chain(lost);
    let notes = notes.map(|said| div().text_xs().text_color(p.dim).child(said));
    let sides = h_flex()
        .flex_wrap()
        .gap_6()
        .items_start()
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(400.))
                .gap_3()
                .children(bars)
                .children(notes),
        )
        .child(super::picture::small(ui, at, cx));
    card(&p)
        .gap_5()
        .child(
            crate::widgets::headline(IconName::Palette, text::COLORS[at], said, &ui.p)
                .children(before)
                .children(defaults),
        )
        .children(failed)
        // Another screen's colors come in as a page does.
        .child(reveal(
            sides,
            ElementId::Name(format!("hw-colors-{}-{}", monitor.device, screen.is_some()).into()),
            ui.m,
        ))
}

/// HDR on the chosen screen and in the videos, and Microsoft's app that
/// calibrates it.
pub fn hdr_card(
    app: &AflaApp,
    monitor: &Monitor,
    number: Option<usize>,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let state = &app.hardware.colors;
    let hdr = hdr_of(app, monitor)?;
    let any = state.hdr.iter().any(|one| one.can);
    let installed = state.calibration.clone();
    let calibrate = small_button(
        "hw-hdr-calibrate",
        match installed {
            Some(_) => screen_text::HDR_CALIBRATE[at],
            None => screen_text::HDR_GET[at],
        },
        Some(match installed {
            Some(_) => IconName::Play,
            None => IconName::ExternalLink,
        }),
        ButtonKind::Secondary,
        move |_, _, cx| match &installed {
            Some(app) => {
                let _ = std::process::Command::new("explorer.exe").arg(app).spawn();
            }
            None => cx.open_url(hdr::CALIBRATION),
        },
        ui,
        cx,
    );
    let said = if hdr.can {
        text::HDR_TEXT[at].to_string()
    } else {
        text::HDR_NONE[at].replace("{name}", &super::named(monitor, number))
    };

    let screen = hdr.can.then(|| {
        let id = hdr.id.clone();
        let on = hdr.on;
        let toggle = switch(
            format!("hw-hdr-{}", hdr.device),
            on,
            move |this, _, cx| set_advanced(this, &id, HDR, !on, cx),
            ui,
            cx,
        );
        row(text::HDR_SCREEN[at], text::HDR_SCREEN_NOTE[at], toggle, &p)
    });
    let video = {
        let on = state.hdr_video.unwrap_or_default() != 0;
        let toggle = switch(
            "hw-hdr-video",
            on,
            move |this, _, cx| set_hdr_video(this, !on, cx),
            ui,
            cx,
        );
        row(
            text::HDR_VIDEO[at],
            if any {
                text::HDR_VIDEO_NOTE[at]
            } else {
                screen_text::HDR_VIDEO_NO_SCREEN[at]
            },
            toggle,
            &p,
        )
    };
    let rtx = (any.then(|| video_row(app, Video::RtxHdr, ui, at, cx))).flatten();
    Some(
        card(&p)
            .gap_4()
            .child(crate::widgets::headline(IconName::Sun, "HDR", said, &ui.p).child(calibrate))
            .children(screen)
            .child(video)
            .children(rtx),
    )
}

/// The two numbers of a filter for who confuses some colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Knob {
    Intensity,
    Boost,
}

/// Asks Windows for a filter, or for none; the page shows it at once.
fn set_filter(app: &mut AflaApp, to: FilterState, cx: &mut Context<AflaApp>) {
    let Some(Ok(now)) = &mut app.hardware.colors.filter else {
        return;
    };
    let before = std::mem::replace(now, to);
    if before == to {
        return;
    }
    cx.notify();
    work(cx, move || {
        let [was, now] = [before, to].map(|state| Some(Original::Text(state.saved())));
        change_with_original(&format!("{PREFIX}{FILTER}"), was, now, || filter::set(to))
    });
}

/// One of its numbers, from its reel.
pub fn set_knob(app: &mut AflaApp, knob: Knob, value: u32, cx: &mut Context<AflaApp>) {
    let Some(Ok(now)) = app.hardware.colors.filter else {
        return;
    };
    let mut to = now;
    let (place, name) = match knob {
        Knob::Intensity => (&mut to.intensity, text::INTENSITY),
        Knob::Boost => (&mut to.boost, text::BOOST),
    };
    let before = std::mem::replace(place, value);
    if before != value {
        let name = name[crate::i18n::at(cx)];
        let target = Some(Target::Filter(knob));
        reel::remember(name, target, Back::Filter(knob, before), cx);
        set_filter(app, to, cx);
    }
}

/// Windows' filters for who confuses some colors: which one, and how strong.
pub fn filter_card(
    app: &AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let head = |said| crate::widgets::headline(IconName::Eye, text::FILTERS[at], said, &p);
    let now = match app.hardware.colors.filter.as_ref()? {
        Ok(now) => *now,
        Err(error) => {
            let said = format!("{}: {error}", text::FILTERS_UNREADABLE[at]);
            return Some(
                card(&p)
                    .child(head(text::FILTERS_TEXT[at]))
                    .child(attention(said, &p)),
            );
        }
    };
    let turn = switch(
        "hw-filter",
        now.on,
        move |this, _, cx| set_filter(this, FilterState { on: !now.on, ..now }, cx),
        ui,
        cx,
    );
    let mut grid = fitting_grid("hw-filters", 3, 240., cx).gap_3();
    for filter in Filter::ALL {
        let [name, note] = text::filter(filter);
        let selected = now.filter == filter;
        let to = FilterState {
            on: true,
            filter,
            ..now
        };
        let key = format!("hw-filter-{filter:?}");
        let content = v_flex()
            .px_4()
            .py_3()
            .gap_1()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(name[at]))
            .child(div().text_xs().text_color(p.muted).child(note[at]))
            .id(SharedString::from(key.clone()))
            .role(Role::RadioButton)
            .aria_label(name[at])
            .aria_selected(selected)
            .tab_index(0)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| set_filter(this, to, cx)));
        grid = grid.child(choice_card(key, selected, content, ui, cx));
    }
    let knobs = (now.on && now.filter.adjustable()).then(|| {
        [
            (
                Knob::Intensity,
                text::INTENSITY,
                text::INTENSITY_NOTE,
                now.intensity,
            ),
            (Knob::Boost, text::BOOST, text::BOOST_NOTE, now.boost),
        ]
        .map(|(knob, name, note, value)| {
            let look = Look {
                name: name[at],
                values: (0..=100).step_by(5).collect(),
                now: value,
                exact: true,
                show: &|value| format!("{value}%"),
            };
            let reel = reel::render(Target::Filter(knob), look, ui, at, window, cx);
            super::setting(name[at], note[at], h_flex().justify_end().child(reel), &p)
        })
    });
    Some(
        card(&p)
            .gap_4()
            .child(head(text::FILTERS_TEXT[at]).child(turn))
            .child(grid)
            .children(knobs.into_iter().flatten()),
    )
}

/// What the driver does to videos, for all the screens; nothing on the cards
/// without.
pub fn video_card(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Option<Div> {
    let rows: Vec<Div> = [Video::RtxSuper, Video::AmdSuper, Video::AmdUpscale]
        .into_iter()
        .filter_map(|video| video_row(app, video, ui, at, cx))
        .collect();
    (!rows.is_empty()).then(|| {
        let said = text::VIDEOS_TEXT[at].to_string();
        card(&ui.p)
            .gap_4()
            .child(crate::widgets::headline(
                IconName::Sparkles,
                text::VIDEOS[at],
                said,
                &ui.p,
            ))
            .children(rows)
    })
}

/// Levels for NVIDIA's super resolution, a switch for the others.
fn video_row(
    app: &AflaApp,
    video: Video,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let videos = &app.hardware.colors.videos;
    let level = videos.iter().find(|(one, _)| *one == video)?.1;
    let [name, note] = text::video(video);
    let control = if video == Video::RtxSuper {
        let this = cx.entity().downgrade();
        let options = VIDEO_LEVELS
            .into_iter()
            .map(|level| (level, text::video_level(level)[at].into()));
        h_flex().flex_wrap().child(segmented(
            "hw-video",
            options.collect(),
            level,
            ui,
            cx,
            move |level, cx| {
                let _ = this.update(cx, |this, cx| set_video(this, video, level, cx));
            },
        ))
    } else {
        let on = level != 0;
        h_flex().justify_end().child(switch(
            format!("hw-video-{}", video.name()),
            on,
            move |this, _, cx| set_video(this, video, (!on).into(), cx),
            ui,
            cx,
        ))
    };
    Some(super::setting(name[at], note[at], control, &ui.p))
}

#[cfg(test)]
mod tests {
    use super::{HDR, HDR_VIDEO, Part, Video, change_title, colors_of, key};

    #[test]
    fn putting_back_takes_only_the_colors_of_that_screen() {
        let gamma = key("a", Part::Gamma);
        let changed = [
            gamma.clone(),
            key("b", Part::Gamma),
            format!("{}{HDR}/a", super::PREFIX),
        ];
        assert_eq!(colors_of(&changed, "a"), [gamma]);
        assert!(colors_of(&changed, "c").is_empty());
    }

    #[test]
    fn every_change_has_its_own_name_in_backup() {
        let mut keys: Vec<String> = Part::ALL.map(|part| format!("{}/x", part.name())).into();
        keys.extend(Video::ALL.map(|video| video.name().to_string()));
        keys.extend([format!("{HDR}/x"), HDR_VIDEO.to_string()]);
        for at in [0, 1] {
            let titles: Vec<String> = keys.iter().map(|key| change_title(key, at)).collect();
            let different: std::collections::HashSet<_> = titles.iter().collect();
            assert_eq!(different.len(), keys.len(), "{titles:?}");
        }
    }
}
