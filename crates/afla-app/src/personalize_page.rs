//! Personalization: the desktop background, the selection rectangle, how
//! Windows and File Explorer look, and Windows' visual effects. All of the
//! user's own, so the window changes it by itself; what was there goes in the
//! originals first. Switches that are optimizations keep the Tweak page's way.
//!
//! Each part has its tab, with the options on the left and a picture of
//! Windows on the right (the user's request, 23/12/2026). The picture shows
//! what the choice under the mouse would do; after a click it changes first
//! and Windows follows.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use afla_core::log::LogTag;
use afla_core::look::{
    COLORS, EFFECTS_CHOICE, FILES, Fit, LookTab, PERFORMANCE, Part, Place, Rgb, SUGGESTED_ON,
    Screen, Switch, TASKBAR, WINDOWS, Wallpaper,
};
use afla_core::originals::{Original, Originals};
use afla_core::settings::{Settings, UiMode};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

mod preview;
pub(crate) mod screens;
pub(crate) mod window;

pub use window::{large, open as open_window};

use crate::app::AflaApp;
use crate::color_picker::{self, For};
use crate::details::{self, Detail};
use crate::i18n::details as full;
use crate::i18n::personalize as text;
use crate::input_page::reel::Told;
use crate::pages::Page;
use crate::power_page::in_background;
use crate::settings_store::{self, change_with_original};
use crate::switch::{Switches, switch};
use crate::widgets::*;

/// The page's cards that can be put back, as the originals name them.
const BACKGROUND: &str = "look/background/";
const SELECTION: &str = "look/selection/";
const WINDOWS_CARD: &str = "look/windows/";
const TASKBAR_CARD: &str = "look/taskbar/";
const FILES_CARD: &str = "look/files/";
const PERFORMANCE_CARD: &str = "look/performance/";

/// The width in pixels of a background's preview.
const PREVIEW: u32 = 960;
/// How long the picture shows a change before Windows makes it.
const PICTURE_FIRST: Duration = Duration::from_millis(250);
/// Each of the two columns has at least this room, or there is only one.
const COLUMN_MIN_WIDTH: f32 = 420.;
/// Both columns together.
const COLUMNS_MAX_WIDTH: f32 = 1500.;
/// In a window shorter than this, two columns would scroll a few lines each:
/// the page is one column that scrolls whole.
const TWO_COLUMNS_HEIGHT: f32 = 600.;

#[derive(Clone)]
struct Read {
    wallpaper: Result<Wallpaper, String>,
    /// Where the screens are and what each can be; none: not read.
    spots: Vec<afla_system::display::layout::Spot>,
    /// The small copy of each screen's picture, by its path.
    previews: HashMap<String, Arc<Image>>,
    /// Fill and border; none: Windows' own.
    selection: [Option<Rgb>; 2],
    /// Windows' accent color, for the pictures.
    accent: Option<Rgb>,
    /// The value of each one that isn't an optimization; none: missing. One
    /// that is, only while a click on it waits for Windows.
    switches: HashMap<&'static str, Result<Option<u32>, String>>,
    originals: Originals,
}

/// A change to show, made or only under the mouse.
#[derive(Clone)]
enum Shown {
    /// The values of switches and choices, by key.
    Values(Vec<(&'static str, u32)>),
    Fit(Fit),
    Behind(Rgb),
    /// The screens' names and the picture they get.
    Picture(Vec<String>, String),
    Selection(Vec<(Part, Rgb)>),
}

impl Shown {
    fn one(switch: &Switch, on: bool) -> Self {
        Self::Values(vec![(switch.key, switch.value(on))])
    }

    fn put(&self, read: &mut Read) {
        match self {
            Self::Values(values) => {
                for (key, value) in values {
                    read.switches.insert(key, Ok(Some(*value)));
                }
            }
            Self::Selection(colors) => {
                for (part, color) in colors {
                    read.selection[*part as usize] = Some(*color);
                }
            }
            Self::Fit(fit) => {
                if let Ok(found) = &mut read.wallpaper {
                    found.fit = *fit;
                }
            }
            Self::Behind(color) => {
                if let Ok(found) = &mut read.wallpaper {
                    found.color = *color;
                }
            }
            Self::Picture(names, picture) => {
                for screen in read.wallpaper.iter_mut().flat_map(|all| &mut all.screens) {
                    if names.contains(&screen.id) {
                        screen.picture.clone_from(picture);
                    }
                }
            }
        }
    }
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct LookState {
    read: Option<Read>,
    /// Asked to read it since the page opened.
    pub asked: bool,
    busy: bool,
    /// Switches clicked while a change was being made: they come after it.
    waiting: Vec<(&'static str, Switch, bool)>,
    /// The color under the mouse: which one, and what it would do.
    over: Option<(ElementId, Shown)>,
    /// The switch clicked last, until the mouse leaves it: the picture shows
    /// what was chosen, not what another click would do.
    clicked: Option<String>,
    /// The mouse was last on an option of the Start menu: its picture comes
    /// before the taskbar's, so it is in view in a small window too.
    start_first: Cell<bool>,
    /// The screens, moved and not applied yet.
    pub(crate) arranging: screens::Arranging,
    /// The pictures are open over the page.
    pub(crate) large: bool,
    /// The window with the pictures.
    window: Option<AnyWindowHandle>,
}

impl LookState {
    /// Shows a change in the page before Windows makes it; false while another
    /// one is being made.
    fn show_first(&mut self, shown: &Shown) -> bool {
        if std::mem::replace(&mut self.busy, true) {
            return false;
        }
        self.over = None;
        if let Some(read) = &mut self.read {
            shown.put(read);
        }
        true
    }
}

/// The part of the page behind a tab: its key in the originals, its title and
/// its switches.
fn group(tab: LookTab) -> (&'static str, crate::i18n::Both, &'static [Switch]) {
    match tab {
        LookTab::Background => (BACKGROUND, text::BACKGROUND, &[]),
        LookTab::Selection => (SELECTION, text::SELECTION, &[]),
        LookTab::Windows => (WINDOWS_CARD, text::WINDOWS, &WINDOWS),
        LookTab::Taskbar => (TASKBAR_CARD, text::TASKBAR, &TASKBAR),
        LookTab::Files => (FILES_CARD, text::FILES, &FILES),
        LookTab::Performance => (PERFORMANCE_CARD, text::PERFORMANCE, &PERFORMANCE),
    }
}

/// A small copy of a picture; none when it can't be read.
fn preview(path: &str) -> Option<Arc<Image>> {
    let mut png = std::io::Cursor::new(Vec::new());
    image::open(path)
        .ok()?
        .thumbnail(PREVIEW, PREVIEW)
        .to_rgb8()
        .write_to(&mut png, image::ImageFormat::Png)
        .ok()?;
    Some(Arc::new(Image::from_bytes(
        ImageFormat::Png,
        png.into_inner(),
    )))
}

/// Reads it all again, off the window's thread.
pub(crate) fn reload(app: &AflaApp, cx: &mut Context<AflaApp>) {
    let known = app
        .look
        .read
        .as_ref()
        .map(|read| read.previews.clone())
        .unwrap_or_default();
    let task = cx.background_executor().spawn(async move {
        let wallpaper = afla_system::look::wallpaper();
        let mut previews = HashMap::new();
        for screen in wallpaper.iter().flat_map(|found| &found.screens) {
            let path = &screen.picture;
            if path.is_empty() || previews.contains_key(path) {
                continue;
            }
            if let Some(image) = known.get(path).cloned().or_else(|| preview(path)) {
                previews.insert(path.clone(), image);
            }
        }
        let read = Read {
            wallpaper,
            spots: afla_system::display::layout::spots().unwrap_or_default(),
            previews,
            selection: Part::BOTH.map(|part| {
                let text = afla_system::look::selection(part).ok().flatten()?;
                Rgb::from_registry(&text)
            }),
            accent: afla_system::look::accent(),
            switches: afla_core::look::all()
                .filter(|switch| !matches!(switch.place, Place::Tweak { .. }))
                .map(|switch| (switch.key, afla_system::look::read(switch)))
                .collect(),
            originals: settings_store::originals(),
        };
        (read, settings_store::screen_sizes())
    });
    cx.spawn(async move |this, cx| {
        let (read, sizes) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.look.busy = false;
            this.hardware.know_sizes(sizes);
            let first = this.look.read.replace(read).is_none();
            if first {
                screens::dev_draft(this);
            }
            next(this, cx);
            cx.notify();
        });
    })
    .detach();
}

/// Makes a change: `shown` in the page at once, then `job` in Windows.
fn change(
    app: &mut AflaApp,
    shown: Option<Shown>,
    job: impl FnOnce() -> Result<(), String> + Send + 'static,
    done: Option<String>,
    log: String,
    cx: &mut Context<AflaApp>,
) {
    let wait = shown.is_some();
    if app
        .look
        .show_first(&shown.unwrap_or(Shown::Values(Vec::new())))
    {
        let job = move || {
            if wait {
                std::thread::sleep(PICTURE_FIRST);
            }
            job()
        };
        in_background(job, done, log, |this, cx| reload(this, cx), cx);
    }
}

/// Whether a switch is on now.
fn is_on(app: &AflaApp, read: &Read, switch: &Switch) -> Result<bool, String> {
    if let Some(value) = read.switches.get(switch.key) {
        return value.clone().map(|value| switch.is_on(value));
    }
    let state = match switch.place {
        Place::Tweak { id, applied } => app
            .tweaks
            .iter()
            .find(|(found, _)| *found == id)
            .map(|(_, state)| state.clone().map(|state| state == applied)),
        _ => None,
    };
    state.unwrap_or_else(|| Err(String::new()))
}

/// Writes a switch that isn't an optimization, its original saved first.
fn write(card: &str, switch: &Switch, value: u32) -> Result<(), String> {
    let number = |value: Option<u32>| value.map(Original::Number);
    let before = afla_system::look::read(switch)?;
    let now = Some(value);
    if before.is_some_and(|before| Some(before) == now) {
        return Ok(());
    }
    change_with_original(
        &format!("{card}{}", switch.key),
        number(before),
        number(now),
        || afla_system::look::write(switch, now),
    )
}

fn set_tweak(app: &mut AflaApp, switch: &Switch, on: bool, cx: &mut Context<AflaApp>) {
    if let Place::Tweak { id, applied } = switch.place {
        let apply = on == applied;
        settings_store::remember_hand_switch(cx, id, apply);
        settings_store::set_tweak(cx, id, apply);
        app.refresh_tweaks(cx);
        cx.notify();
    }
}

/// The switch clicked first among those that wait.
fn next(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.look.waiting.is_empty() {
        return;
    }
    let (card, switch, on) = app.look.waiting.remove(0);
    set(app, card, switch, on, cx);
    // The others go on showing what they will be.
    if let Some(read) = &mut app.look.read {
        for (_, switch, on) in &app.look.waiting {
            Shown::one(switch, *on).put(read);
        }
    }
}

fn set(app: &mut AflaApp, card: &'static str, switch: Switch, on: bool, cx: &mut Context<AflaApp>) {
    let shown = Shown::one(&switch, on);
    app.look.clicked = Some(format!("{card}{}", switch.key));
    if app.look.busy {
        let waiting = &mut app.look.waiting;
        waiting.retain(|(_, other, _)| other.key != switch.key);
        waiting.push((card, switch, on));
        if let Some(read) = &mut app.look.read {
            shown.put(read);
        }
        cx.notify();
        return;
    }
    if matches!(switch.place, Place::Tweak { .. }) {
        if app.look.show_first(&shown) {
            cx.notify();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PICTURE_FIRST).await;
                let _ = this.update(cx, |this, cx| {
                    this.look.busy = false;
                    // From here on the switch says what Windows says.
                    if let Some(read) = &mut this.look.read {
                        read.switches.remove(switch.key);
                    }
                    set_tweak(this, &switch, on, cx);
                    next(this, cx);
                });
            })
            .detach();
        }
        return;
    }
    let at = crate::i18n::at(cx);
    let log = format!(
        "{}: {}",
        text::switch(switch.key)[0][at],
        if on { "ON" } else { "OFF" }
    );
    let job = move || {
        write(card, &switch, switch.value(on))?;
        if card == PERFORMANCE_CARD {
            write(card, &EFFECTS_CHOICE, EFFECTS_CHOICE.value(true))?;
        }
        afla_system::look::refresh();
        Ok(())
    };
    change(app, Some(shown), job, None, log, cx);
}

/// Changes one with more than two values.
fn set_number(
    app: &mut AflaApp,
    card: &'static str,
    switch: Switch,
    (value, label): (u32, &'static str),
    cx: &mut Context<AflaApp>,
) {
    let log = format!(
        "{}: {label}",
        text::switch(switch.key)[0][crate::i18n::at(cx)]
    );
    let job = move || {
        write(card, &switch, value)?;
        afla_system::look::refresh();
        Ok(())
    };
    let shown = Shown::Values(vec![(switch.key, value)]);
    change(app, Some(shown), job, None, log, cx);
}

fn suggested(switch: &Switch) -> bool {
    SUGGESTED_ON.contains(&switch.key)
}

/// Every effect as suggested, for the picture.
fn all_suggested() -> Shown {
    let values = PERFORMANCE
        .iter()
        .map(|switch| (switch.key, switch.value(suggested(switch))));
    Shown::Values(values.collect())
}

/// Every effect as suggested.
fn use_suggested(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(read) = app.look.read.as_ref().filter(|_| !app.look.busy) else {
        return;
    };
    let tweaks: Vec<&Switch> = PERFORMANCE
        .iter()
        .filter(|switch| {
            matches!(switch.place, Place::Tweak { .. })
                && is_on(app, read, switch) == Ok(!suggested(switch))
        })
        .collect();
    for switch in tweaks {
        set_tweak(app, switch, suggested(switch), cx);
    }
    let done = text::SUGGESTED_DONE[crate::i18n::at(cx)].to_string();
    let log = done.clone();
    let job = move || {
        let mut result = Ok(());
        for switch in &PERFORMANCE {
            if !matches!(switch.place, Place::Tweak { .. }) {
                // One that fails doesn't stop the others.
                let name = switch.key;
                result = result.and(
                    write(PERFORMANCE_CARD, switch, switch.value(suggested(switch)))
                        .map_err(|error| format!("{name}: {error}")),
                );
            }
        }
        result = result.and(write(
            PERFORMANCE_CARD,
            &EFFECTS_CHOICE,
            EFFECTS_CHOICE.value(true),
        ));
        afla_system::look::refresh();
        result
    };
    change(app, Some(all_suggested()), job, Some(done), log, cx);
}

fn set_selection(app: &mut AflaApp, colors: &[(Part, Rgb)], cx: &mut Context<AflaApp>) {
    let colors = colors.to_vec();
    let shown = Shown::Selection(colors.clone());
    let names: Vec<String> = colors.iter().map(|(_, color)| color.hex()).collect();
    let log = format!(
        "{}: {}",
        text::SELECTION_DONE[crate::i18n::at(cx)],
        names.join(", ")
    );
    let job = move || {
        for (part, color) in colors {
            let color = color.registry();
            change_with_original(
                &format!("{SELECTION}{}", part.name()),
                afla_system::look::selection(part)?.map(Original::Text),
                Some(Original::Text(color.clone())),
                || afla_system::look::set_selection(part, Some(&color)),
            )?;
        }
        Ok(())
    };
    change(app, Some(shown), job, None, log, cx);
}

/// A picture for these screens; empty: only the color.
fn set_picture(
    app: &mut AflaApp,
    screens: Vec<Screen>,
    picture: String,
    cx: &mut Context<AflaApp>,
) {
    let done = text::PICTURE_DONE[crate::i18n::at(cx)].to_string();
    let log = done.clone();
    let names = screens.iter().map(|screen| screen.id.clone()).collect();
    let shown = Shown::Picture(names, picture.clone());
    let job = move || {
        for screen in screens {
            change_with_original(
                &format!("{BACKGROUND}picture/{}", screen.id),
                Some(Original::Text(screen.picture)),
                Some(Original::Text(picture.clone())),
                || afla_system::look::set_picture(&screen.id, &picture),
            )?;
        }
        Ok(())
    };
    change(app, Some(shown), job, Some(done), log, cx);
}

fn choose_picture(screens: Vec<Screen>, cx: &mut Context<AflaApp>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(crate::i18n::tr(cx).choose_image.into()),
    });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        // Its small copy first, so the page shows it before Windows does.
        let path = path.display().to_string();
        let file = path.clone();
        let small = cx.background_executor().spawn(async move {
            crate::profile::image_size(std::path::Path::new(&file))?;
            Some(preview(&file))
        });
        let small = small.await;
        let _ = this.update(cx, |this, cx| {
            // Windows takes any file here and shows black for what isn't one.
            let Some(small) = small else {
                let text = crate::i18n::tr(cx).image_not_supported;
                return settings_store::set_failure_in(cx, LogTag::Windows, text.to_string());
            };
            if let Some((read, small)) = this.look.read.as_mut().zip(small) {
                read.previews.insert(path.clone(), small);
            }
            set_picture(this, screens, path, cx);
        });
    })
    .detach();
}

/// The fit or the color of the background, kept as numbers.
fn set_background(
    app: &mut AflaApp,
    what: &'static str,
    before: u32,
    now: u32,
    cx: &mut Context<AflaApp>,
) {
    let log = text::PICTURE_DONE[crate::i18n::at(cx)].to_string();
    let shown = match (what, Fit::of(now as i32)) {
        ("fit", Some(fit)) => Shown::Fit(fit),
        _ => Shown::Behind(Rgb::from_colorref(now)),
    };
    let job = move || {
        change_with_original(
            &format!("{BACKGROUND}{what}"),
            Some(Original::Number(before)),
            Some(Original::Number(now)),
            || put_background(what, now),
        )
    };
    change(app, Some(shown), job, None, log, cx);
}

/// What the color picker shows before it is chosen, in the picture.
pub fn show_color(app: &mut AflaApp, chosen: Option<(&For, Rgb)>) {
    app.look.over = chosen.and_then(|(who, color)| {
        let shown = match who {
            For::Behind => Shown::Behind(color),
            For::Selection(part) => Shown::Selection(vec![(*part, color)]),
            _ => return None,
        };
        Some(("color-picker".into(), shown))
    });
}

/// The color behind the picture, from the color picker.
pub fn set_behind(app: &mut AflaApp, color: Rgb, cx: &mut Context<AflaApp>) -> Told {
    let read = app.look.read.as_ref();
    let Some(Ok(found)) = read.map(|read| &read.wallpaper) else {
        return Told::Done;
    };
    if app.look.busy {
        return Told::Busy;
    }
    let before = found.color.colorref();
    set_background(app, "color", before, color.colorref(), cx);
    Told::Sent
}

/// A color of the selection, from the color picker.
pub fn set_part(app: &mut AflaApp, part: Part, color: Rgb, cx: &mut Context<AflaApp>) -> Told {
    if app.look.busy {
        return Told::Busy;
    }
    set_selection(app, &[(part, color)], cx);
    Told::Sent
}

fn put_background(what: &str, value: u32) -> Result<(), String> {
    match what {
        "fit" => afla_system::look::set_fit(Fit::of(value as i32).ok_or("unknown fit")?),
        _ => afla_system::look::set_background(Rgb::from_colorref(value)),
    }
}

/// Puts back one value of a card; `rest`: its key without the card's.
fn put_back(card: &str, rest: &str, original: &Option<Original>) -> Result<(), String> {
    if let Some(screen) = rest.strip_prefix("picture/") {
        let Some(Original::Text(picture)) = original else {
            return Err("no picture".into());
        };
        return afla_system::look::set_picture(screen, picture);
    }
    if card == BACKGROUND && rest == screens::KEY {
        let Some(Original::Text(before)) = original else {
            return Err("no arrangement".into());
        };
        return screens::restore(before);
    }
    if card == SELECTION {
        let part = Part::BOTH.into_iter().find(|part| part.name() == rest);
        let color = match original {
            Some(Original::Text(color)) => Some(color.as_str()),
            _ => None,
        };
        return afla_system::look::set_selection(part.ok_or("unknown color")?, color);
    }
    let number = match original {
        Some(Original::Number(number)) => Some(*number),
        _ => None,
    };
    if card == BACKGROUND {
        return put_background(rest, number.ok_or("no value")?);
    }
    let switch = afla_core::look::all()
        .chain(Some(&EFFECTS_CHOICE))
        .find(|switch| switch.key == rest)
        .ok_or("unknown switch")?;
    afla_system::look::write(switch, number)
}

/// Writes a value by its key in the originals.
fn write_key(key: &str, value: &Option<Original>) -> Result<(), String> {
    let at = key.rfind('/').ok_or("unknown key")?;
    // A screen's name may hold anything: the card is the known part.
    let card = [
        BACKGROUND,
        SELECTION,
        WINDOWS_CARD,
        TASKBAR_CARD,
        FILES_CARD,
        PERFORMANCE_CARD,
    ]
    .into_iter()
    .find(|card| key.starts_with(card))
    .unwrap_or(&key[..=at]);
    put_back(card, &key[card.len()..], value)
}

/// Puts back one value the page changed, by its key in the originals.
pub(crate) fn undo(key: &str) -> Result<(), String> {
    let all = settings_store::originals();
    write_key(key, all.get(key).ok_or("no original")?)?;
    settings_store::edit_originals(|all| all.forget(key))?;
    afla_system::look::refresh();
    Ok(())
}

/// For a backup: the switches, the colors and the background. Not the pictures
/// Windows changes by itself, nor how the screens are arranged.
pub(crate) fn keep(all: &mut Originals) {
    let number = |value: Option<u32>| value.map(Original::Number);
    let cards = [
        (WINDOWS_CARD, &WINDOWS[..]),
        (TASKBAR_CARD, &TASKBAR[..]),
        (FILES_CARD, &FILES[..]),
        (PERFORMANCE_CARD, &PERFORMANCE[..]),
        (PERFORMANCE_CARD, std::slice::from_ref(&EFFECTS_CHOICE)),
    ];
    for (card, switches) in cards {
        for switch in switches {
            // An optimization is kept with the others.
            if !matches!(switch.place, Place::Tweak { .. })
                && let Ok(value) = afla_system::look::read(switch)
            {
                all.before(&format!("{card}{}", switch.key), number(value));
            }
        }
    }
    for part in Part::BOTH {
        if let Ok(color) = afla_system::look::selection(part) {
            all.before(
                &format!("{SELECTION}{}", part.name()),
                color.map(Original::Text),
            );
        }
    }
    let Ok(wallpaper) = afla_system::look::wallpaper() else {
        return;
    };
    let mut background = |what: &str, value| all.before(&format!("{BACKGROUND}{what}"), value);
    background("fit", number(Some(wallpaper.fit as u32)));
    background("color", number(Some(wallpaper.color.colorref())));
    if !wallpaper.slideshow {
        for screen in wallpaper.screens {
            let picture = Some(Original::Text(screen.picture));
            background(&format!("picture/{}", screen.id), picture);
        }
    }
}

/// A picture that is no longer where it was.
pub(crate) fn is_gone(key: &str, value: &Option<Original>) -> bool {
    match value {
        Some(Original::Text(picture)) if key.starts_with(&format!("{BACKGROUND}picture/")) => {
            !picture.is_empty() && !std::path::Path::new(picture).is_file()
        }
        _ => false,
    }
}

/// A value of a backup. The taskbar and the windows follow with
/// `look::refresh`, once after the last one.
pub(crate) fn give_back(
    key: &str,
    before: Option<Original>,
    value: Option<Original>,
) -> Result<(), String> {
    change_with_original(key, before, value.clone(), || write_key(key, &value))
}

/// What a changed value is called, from its key without "look/".
pub(crate) fn change_title(rest: &str, at: usize) -> String {
    let (card, name) = rest.split_once('/').unwrap_or(("", rest));
    let title = match card {
        "background" if name == screens::KEY => text::SCREENS[at],
        "background" => text::BACKGROUND[at],
        "selection" => {
            let part = Part::BOTH.iter().position(|part| part.name() == name);
            return match part {
                Some(part) => format!("{}: {}", text::SELECTION[at], text::PARTS[part][at]),
                None => text::SELECTION[at].to_string(),
            };
        }
        _ => text::switch(name)[0][at],
    };
    // The choice of "Performance options" has no switch of its own.
    if title.is_empty() {
        text::PERFORMANCE[at]
    } else {
        title
    }
    .to_string()
}

/// Puts back a whole card, the optimizations the app turned on included.
fn restore(
    app: &mut AflaApp,
    card: &'static str,
    title: &str,
    switches: &'static [Switch],
    cx: &mut Context<AflaApp>,
) {
    for id in ours(switches, cx) {
        settings_store::remember_hand_switch(cx, id, false);
        settings_store::set_tweak(cx, id, false);
        app.refresh_tweaks(cx);
    }
    let done = format!("{}: {title}", text::RESTORED[crate::i18n::at(cx)]);
    let log = done.clone();
    let job = move || {
        let mut result = Ok(());
        for (rest, original) in settings_store::originals().under(card) {
            let back = put_back(card, rest, original).and_then(|()| {
                settings_store::edit_originals(|all| all.forget(&format!("{card}{rest}")))
            });
            result = result.and(back);
        }
        afla_system::look::refresh();
        result
    };
    change(app, None, job, Some(done), log, cx);
}

/// The optimizations among these switches that the app turned on.
fn ours(switches: &[Switch], cx: &App) -> Vec<afla_core::tweaks::TweakId> {
    let journal = settings_store::tweak_journal(cx);
    switches
        .iter()
        .filter_map(|switch| match switch.place {
            Place::Tweak { id, .. } => journal.contains(id).then_some(id),
            _ => None,
        })
        .collect()
}

pub fn render(
    app: &mut AflaApp,
    window: &mut Window,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if !std::mem::replace(&mut app.look.asked, true) {
        reload(app, cx);
    }
    let p = ui.p;
    let at = s.language as usize;
    let tab = tab(s);
    let (name, title, switches) = group(tab);
    let left = |key: &String| !cx.global::<Switches>().hover.is(key);
    if app.look.clicked.as_ref().is_some_and(left) {
        app.look.clicked = None;
    }
    let info = Page::Personalize.info(s.language, s.mode);
    let shows_pictures = !s.look.no_preview;
    // In their own window the page doesn't show them twice.
    let apart = app.look.window.is_some();
    let side = if apart {
        window::put_back_button(ui, at, cx).into_any_element()
    } else {
        h_flex()
            .gap_3()
            .items_center()
            .child(div().text_sm().child(text::PREVIEW[at]))
            .child(switch(
                "look-preview",
                shows_pictures,
                move |_, _, cx| {
                    settings_store::save_view(cx, |s| s.look.no_preview = shows_pictures)
                },
                ui,
                cx,
            ))
            .into_any_element()
    };
    let head = page_header_with(info.title, text::SUBTITLE[at], side, &p);
    let this = cx.entity().downgrade();
    let tabs = segmented_with_icons(
        "look-tabs",
        LookTab::ALL
            .into_iter()
            .zip(text::TABS)
            .map(|(tab, name)| {
                let icon = match tab {
                    LookTab::Background => IconName::Image,
                    LookTab::Selection => IconName::MousePointer2,
                    LookTab::Windows => IconName::AppWindow,
                    LookTab::Taskbar => IconName::PanelTop,
                    LookTab::Files => IconName::FolderOpen,
                    LookTab::Performance => IconName::Gauge,
                };
                (tab, name[at].into(), icon)
            })
            .collect(),
        tab,
        ui,
        cx,
        move |tab, cx| {
            settings_store::save_view(cx, |s| s.look.tab = tab);
            // Each part starts from its top.
            let _ = this.update(cx, |this, _| this.page_scroll = ScrollHandle::new());
        },
    );
    let head = vec![
        head.into_any_element(),
        h_flex().child(tabs).into_any_element(),
    ];
    let Some(read) = &app.look.read else {
        let reading = card(&p).child(status_line(IconName::Palette, text::READING[at], &p));
        let blocks = vec![reading.into_any_element()];
        let width = Some(PAGE_MAX_WIDTH);
        return page_with_head("personalize", width, head, blocks, &ui.scroll, &p, cx);
    };
    let preview = (shows_pictures && !apart).then(|| {
        card(&p)
            .child(
                h_flex()
                    .items_center()
                    .child(section_title(text::PREVIEW[at]).flex_1())
                    .child(window::buttons(ui, at, cx)),
            )
            .child(note(text::PREVIEW_TEXT[at], &p))
            .child(pictures(app, read, tab, screens::Spotted::Page, ui, at, cx))
            .when(tab == LookTab::Performance, |panel| {
                panel.child(note(text::PIC_UNSEEN[at], &p))
            })
            .into_any_element()
    });
    let mut blocks = vec![
        match tab {
            LookTab::Background => background_card(read, ui, at, window, cx),
            LookTab::Selection => selection_card(read, ui, at, window, cx),
            _ => switches_card(app, read, (name, title[at], switches), ui, s, cx),
        }
        .into_any_element(),
    ];
    blocks.push(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .justify_between()
            .child(
                body_text(text::WINDOWS_SETTINGS[at], &p)
                    .flex_1()
                    .min_w(size_px(240.)),
            )
            .child(small_button(
                "look-windows",
                text::OPEN_WINDOWS[at],
                Some(IconName::ExternalLink),
                ButtonKind::Link,
                |_, _, cx| cx.open_url("ms-settings:personalization"),
                ui,
                cx,
            ))
            .into_any_element(),
    );
    let (columns, measure) = fitting_columns("look-columns", 2, COLUMN_MIN_WIDTH, cx);
    let tall = f32::from(window.viewport_size().height) >= TWO_COLUMNS_HEIGHT * s.text_factor();
    let content = match preview {
        // The picture stays in view while the options scroll.
        Some(preview) if columns == 2 && tall => v_flex()
            .size_full()
            .max_w(size_px(COLUMNS_MAX_WIDTH))
            .mx_auto()
            .child(v_flex().px_7().pt_7().pb_4().gap_4().children(head))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(div().flex_1().min_w_0().h_full().child(page(
                        "personalize",
                        None,
                        blocks,
                        &ui.scroll,
                    )))
                    .child(crate::app::scroll_area(
                        "look-preview-column",
                        div()
                            .id("look-preview-column")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .py_7()
                            .pr_7()
                            .child(preview),
                    )),
            )
            .into_any_element(),
        preview => {
            blocks.splice(0..0, preview);
            let width = Some(PAGE_MAX_WIDTH);
            page_with_head("personalize", width, head, blocks, &ui.scroll, &p, cx)
        }
    };
    div()
        .relative()
        .size_full()
        .child(content)
        .child(measure)
        .into_any_element()
}

/// The part of the page that is open.
fn tab(s: Settings) -> LookTab {
    // Development builds only: AFLA_DEV_LOOK_TAB=<0-5> opens that part.
    crate::app::dev_env("AFLA_DEV_LOOK_TAB")
        .and_then(|place| LookTab::ALL.get(place.parse::<usize>().ok()?).copied())
        .unwrap_or(s.look.tab)
}

/// The pictures of a part, with what the choice under the mouse would do.
fn pictures(
    app: &AflaApp,
    read: &Read,
    tab: LookTab,
    place: screens::Spotted,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let mut seen = None;
    if let Some(shown) = under_mouse(app, read, tab, cx) {
        if let (LookTab::Taskbar, Shown::Values(values)) = (tab, &shown) {
            let start = values.iter().any(|(key, _)| key.starts_with("start_"));
            app.look.start_first.set(start);
        }
        shown.put(seen.insert(read.clone()));
    }
    let read = seen.as_ref().unwrap_or(read);
    if tab == LookTab::Background && !read.spots.is_empty() {
        return screens::map(app, read, place, ui, at, cx);
    }
    let look = preview::Look::new(app, read, at, ui.m);
    div()
        .children(preview::picture(&look, group(tab).0))
        .into_any_element()
}

/// What a click on the element under the mouse would change.
fn under_mouse(app: &AflaApp, read: &Read, tab: LookTab, cx: &App) -> Option<Shown> {
    if app.look.busy {
        return None;
    }
    if let Some((_, shown)) = &app.look.over {
        return Some(shown.clone());
    }
    let (card, _, switches) = group(tab);
    let lit = |id: &str, count: usize| (0..count).find(|n| app.hover.is(&format!("{id}-{n}")));
    if tab == LookTab::Background {
        return lit("look-fit", Fit::ALL.len()).map(|place| Shown::Fit(Fit::ALL[place]));
    }
    if tab == LookTab::Performance && app.hover.is("look-suggested") {
        return Some(all_suggested());
    }
    let hover = &cx.global::<Switches>().hover;
    switches.iter().find_map(|one| {
        if let Place::Number { values, .. } = one.place {
            return lit(one.key, values.len())
                .map(|place| Shown::Values(vec![(one.key, values[place])]));
        }
        let key = format!("{card}{}", one.key);
        if !hover.is(&key) || app.look.clicked.as_ref() == Some(&key) {
            return None;
        }
        Some(Shown::one(one, !is_on(app, read, one).ok()?))
    })
}

fn note(text: impl Into<SharedString>, p: &crate::theme::Palette) -> Div {
    div().text_xs().text_color(p.dim).child(text.into())
}

/// The name of an option and what it does, on as many lines as they need;
/// `now`: how it is, for its details.
fn about(
    one: Switch,
    now: Option<&'static str>,
    more: String,
    s: Settings,
    p: &crate::theme::Palette,
) -> Div {
    let title = text::switch(one.key)[0][s.language as usize];
    let short = more.clone();
    v_flex()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(details::title(
                    title,
                    move |_| switch_detail(one, now, short.clone(), s),
                    p,
                )),
        )
        .child(note(more, p))
}

/// Everything about a switch or a choice, for its details.
fn switch_detail(
    one: Switch,
    now: Option<&'static str>,
    short: String,
    s: Settings,
) -> Option<Detail> {
    let at = s.language as usize;
    let mut facts = Vec::new();
    if let Some(now) = now {
        facts.push((IconName::Eye, full::NOW[at], now.into()));
    }
    if PERFORMANCE.contains(&one) {
        let word = if suggested(&one) { full::ON } else { full::OFF };
        facts.push((IconName::BadgeCheck, full::SUGGESTED[at], word[at].into()));
    }
    let undo = match one.place {
        Place::Tweak { .. } => full::UNDO_TWEAK,
        _ => full::UNDO_LOOK,
    };
    facts.push((IconName::RotateCcw, full::UNDO[at], undo[at].into()));
    let writes = (s.mode == UiMode::Pro).then_some(()).and(match one.place {
        Place::Registry {
            path,
            name,
            on,
            off,
            ..
        } => Some(format!("HKCU\\{path}\n{name} = {on} / {off}")),
        Place::Number {
            path, name, values, ..
        } => {
            let names: Vec<_> = values
                .iter()
                .zip(text::choices(one.key))
                .map(|(value, label)| format!("{value}: {}", label[at]))
                .collect();
            Some(format!("HKCU\\{path}\n{name} = {}", names.join(", ")))
        }
        Place::Param(param) => Some(format!("SystemParametersInfo · {param:?}")),
        Place::Tweak { .. } => None,
    });
    Some(Detail {
        title: text::switch(one.key)[0][at].into(),
        short: short.into(),
        more: full::look(one.key)?[at].into(),
        facts,
        writes,
    })
}

/// Opens the details of a switch by its key, or of a setting by its title.
pub fn dev_details(key: &str, cx: &mut App) {
    let s = settings_store::settings(cx);
    let found = afla_core::look::all().find(|one| one.key == key);
    let detail = match found {
        Some(one) => {
            let short = text::switch(one.key)[1][s.language as usize].to_string();
            switch_detail(*one, None, short, s)
        }
        None => details::option_detail(key, "", crate::i18n::tr(cx)),
    };
    if let Some(detail) = detail {
        details::open(detail, cx);
    }
}

/// The name of a part that isn't a switch: it opens like one.
fn part_title(name: crate::i18n::Both, at: usize, p: &crate::theme::Palette) -> Stateful<Div> {
    details::title(
        name[at],
        move |_| {
            Some(Detail {
                title: name[at].into(),
                short: SharedString::default(),
                more: full::look_part(name)?[at].into(),
                facts: vec![(
                    IconName::RotateCcw,
                    full::UNDO[at],
                    full::UNDO_LOOK[at].into(),
                )],
                writes: None,
            })
        },
        p,
    )
}

/// A card's title, with "Put it back" once the app changed something in it.
fn head(
    read: &Read,
    (name, title, switches): (&'static str, &'static str, &'static [Switch]),
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let changed = read.originals.under(name).next().is_some() || !ours(switches, cx).is_empty();
    h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(
            // The background and the rectangle say more; the lists of switches
            // say it row by row.
            div()
                .flex_1()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    match [text::BACKGROUND, text::SELECTION]
                        .into_iter()
                        .find(|part| part[at] == title)
                    {
                        Some(part) => part_title(part, at, &ui.p).into_any_element(),
                        None => title.into_any_element(),
                    },
                ),
        )
        .when(changed, |row| {
            row.child(small_button(
                format!("restore-{name}"),
                text::RESTORE[at],
                Some(IconName::RotateCcw),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    restore(this, name, title, switches, cx)
                }),
                ui,
                cx,
            ))
        })
}

/// How Windows lays a background, as GPUI draws it.
fn object_fit(fit: Fit) -> ObjectFit {
    match fit {
        Fit::Stretch => ObjectFit::Fill,
        Fit::Fit => ObjectFit::Contain,
        Fit::Center => ObjectFit::ScaleDown,
        _ => ObjectFit::Cover,
    }
}

/// The picture as `screen` shows it, in a box that stands for the screen.
fn laid(image: Arc<Image>, screen: &Screen, found: &Wallpaper) -> impl IntoElement + use<> {
    let part = match found.fit {
        Fit::Span => afla_core::look::span(screen, &found.screens),
        _ => [0., 0., 1., 1.],
    };
    let [left, top, wide, high] = part.map(relative);
    img(image)
        .absolute()
        .left(left)
        .top(top)
        .w(wide)
        .h(high)
        .object_fit(object_fit(found.fit))
}

fn background_card(
    read: &Read,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let panel = card(&p).child(head(
        read,
        (BACKGROUND, text::BACKGROUND[at], &[]),
        ui,
        at,
        cx,
    ));
    let found = match &read.wallpaper {
        Ok(found) => found,
        Err(error) => return panel.child(body_text(error.clone(), &p)),
    };
    let mut grid = fitting_grid("look-screens", 2, 320., cx).gap_4();
    for (index, screen) in found.screens.iter().enumerate() {
        let picture = std::path::Path::new(&screen.picture)
            .file_name()
            .map_or_else(
                || text::NO_PICTURE[at].to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
        let (one, bare) = (screen.clone(), screen.clone());
        grid = grid.child(
            v_flex()
                .gap_3()
                .child(row_text(
                    format!(
                        "{} {} · {} × {}",
                        text::SCREEN[at],
                        index + 1,
                        screen.width,
                        screen.height
                    ),
                    picture,
                    &p,
                ))
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child(small_button(
                            format!("look-choose-{index}"),
                            text::CHOOSE[at],
                            Some(IconName::Image),
                            ButtonKind::Secondary,
                            cx.listener(move |_, _: &ClickEvent, _, cx| {
                                choose_picture(vec![one.clone()], cx)
                            }),
                            ui,
                            cx,
                        ))
                        .when(!screen.picture.is_empty(), |row| {
                            row.child(small_button(
                                format!("look-remove-{index}"),
                                text::REMOVE[at],
                                Some(IconName::X),
                                ButtonKind::Ghost,
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    set_picture(this, vec![bare.clone()], String::new(), cx)
                                }),
                                ui,
                                cx,
                            ))
                        }),
                ),
        );
    }
    let app = cx.entity().downgrade();
    let fit = found.fit;
    let fits = segmented(
        "look-fit",
        Fit::ALL
            .into_iter()
            .zip(text::FITS)
            .map(|(fit, name)| (fit, name[at].into()))
            .collect(),
        fit,
        ui,
        cx,
        move |new, cx| {
            let _ = app.update(cx, |this, cx| {
                set_background(this, "fit", fit as u32, new as u32, cx)
            });
        },
    );
    let before = found.color;
    let black = Rgb([0, 0, 0]);
    let colors = swatches(
        "look-back",
        &[&[black], &COLORS[..]].concat(),
        Some(before),
        Shown::Behind,
        move |this, color, cx| {
            set_background(this, "color", before.colorref(), color.colorref(), cx)
        },
        &p,
        cx,
    );
    let other = color_picker::chip(For::Behind, before, ui, at, window, cx);
    let all = found.screens.clone();
    panel
        .when(found.slideshow, |panel| {
            panel.child(body_text(text::SLIDESHOW[at], &p))
        })
        .child(grid)
        .when(all.len() > 1, |panel| {
            panel.child(h_flex().child(small_button(
                "look-choose-all",
                text::CHOOSE_ALL[at],
                Some(IconName::Monitor),
                ButtonKind::Secondary,
                cx.listener(move |_, _: &ClickEvent, _, cx| choose_picture(all.clone(), cx)),
                ui,
                cx,
            )))
        })
        .child(
            v_flex()
                .gap_2()
                .child(sub_title(text::FIT, at, &p))
                .child(h_flex().child(fits)),
        )
        .child(
            v_flex()
                .gap_2()
                .child(sub_title(text::BEHIND, at, &p))
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_3()
                        .items_center()
                        .child(colors)
                        .child(other),
                ),
        )
        .child(div().text_sm().text_color(p.dim).child(text::LIVE[at]))
}

fn sub_title(name: crate::i18n::Both, at: usize, p: &crate::theme::Palette) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .child(part_title(name, at, p))
}

/// Round colors to click, a ring around the one in use; `shown`: what the
/// picture shows with the mouse on one.
fn swatches(
    id: &'static str,
    colors: &[Rgb],
    now: Option<Rgb>,
    shown: impl Fn(Rgb) -> Shown + Clone + 'static,
    choose: impl Fn(&mut AflaApp, Rgb, &mut Context<AflaApp>) + Clone + 'static,
    p: &crate::theme::Palette,
    cx: &mut Context<AflaApp>,
) -> Div {
    h_flex()
        .flex_wrap()
        .gap_2()
        .children(colors.iter().enumerate().map(|(index, &color)| {
            let (shown, choose) = (shown.clone(), choose.clone());
            div()
                .id((id, index))
                .role(Role::Button)
                .aria_label(color.hex())
                .size(size_px(34.))
                .p(px(3.))
                .rounded_full()
                .border_2()
                .border_color(if now == Some(color) {
                    p.text
                } else {
                    transparent_black()
                })
                .cursor_pointer()
                .hover(|ring| ring.border_color(p.border_strong))
                .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                    let key = ElementId::from((id, index));
                    if *over {
                        this.look.over = Some((key, shown(color)));
                    } else if this.look.over.as_ref().is_some_and(|(lit, _)| *lit == key) {
                        this.look.over = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| choose(this, color, cx)))
                .child(
                    div()
                        .size_full()
                        .rounded_full()
                        .border_1()
                        .border_color(p.border)
                        .bg(rgb(color.number())),
                )
        }))
}

fn selection_card(
    read: &Read,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let now = Part::BOTH.map(|part| read.selection[part as usize].unwrap_or(part.default()));
    let own = Part::BOTH.map(Part::default);
    let as_windows = (now != own).then(|| {
        small_button(
            "look-selection-windows",
            text::SELECTION_WINDOWS[at],
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                set_selection(this, &Part::BOTH.map(|part| (part, part.default())), cx)
            }),
            ui,
            cx,
        )
    });
    let mut panel = card(&p)
        .child(head(read, (SELECTION, text::SELECTION[at], &[]), ui, at, cx).children(as_windows))
        .child(body_text(text::SELECTION_TEXT[at], &p));
    for part in Part::BOTH {
        let color = now[part as usize];
        // Windows' own color first.
        let colors = swatches(
            part.name(),
            &[&[part.default()], &COLORS[..]].concat(),
            Some(color),
            move |color| Shown::Selection(vec![(part, color)]),
            move |this, color, cx| set_selection(this, &[(part, color)], cx),
            &p,
            cx,
        );
        let other = color_picker::chip(For::Selection(part), color, ui, at, window, cx);
        panel = panel.child(
            v_flex()
                .gap_2()
                .child(sub_title(text::PARTS[part as usize], at, &p))
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_3()
                        .items_center()
                        .child(colors)
                        .child(other),
                ),
        );
    }
    panel.when(now[Part::Border as usize].too_light(), |panel| {
        panel.child(body_text(text::TOO_LIGHT[at], &p))
    })
}

fn switches_card(
    app: &AflaApp,
    read: &Read,
    group: (&'static str, &'static str, &'static [Switch]),
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let (name, _, switches) = group;
    let mut grid = fitting_grid(name, 2, 360., cx).gap_x_8();
    let mut choices = Vec::new();
    for &one in switches {
        if let Place::Number { values, absent, .. } = one.place {
            choices.push(number_row(read, name, one, (values, absent), ui, s, cx));
            continue;
        }
        let state = is_on(app, read, &one);
        let more = text::switch(one.key)[1][at];
        // An administrator's change, like on the Tweak page.
        let locked =
            s.mode == UiMode::Base && matches!(one.place, Place::Tweak { id, .. } if id.pro_only());
        let more = match (&state, locked) {
            (Err(_), _) => text::NOT_READ[at].to_string(),
            (_, true) => format!("{more} {}", text::PRO_ONLY[at]),
            _ => more.to_string(),
        };
        let now = state
            .as_ref()
            .ok()
            .map(|on| if *on { full::ON } else { full::OFF }[at]);
        grid = grid.child(
            h_flex()
                .min_h(size_px(56.))
                .py_2()
                .gap_4()
                .items_center()
                .border_t_1()
                .border_color(p.border)
                .child(about(one, now, more, s, &p))
                .when(!locked, |row| {
                    row.children(state.ok().map(|on| {
                        switch(
                            format!("{name}{}", one.key),
                            on,
                            move |this, _, cx| set(this, name, one, !on, cx),
                            ui,
                            cx,
                        )
                    }))
                }),
        );
    }
    let mut panel = card(&p).child(head(read, group, ui, at, cx));
    if name == PERFORMANCE_CARD {
        let as_suggested = switches
            .iter()
            .all(|switch| is_on(app, read, switch) == Ok(suggested(switch)));
        panel = panel
            .child(body_text(text::PERFORMANCE_TEXT[at], &p))
            .child(h_flex().child(if as_suggested {
                badge(text::SUGGESTED_NOW[at], Tone::Success, &p).into_any_element()
            } else {
                button(
                    "look-suggested",
                    text::SUGGESTED[at],
                    Some(IconName::Check),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| use_suggested(this, cx)),
                    ui,
                    cx,
                )
            }));
    }
    if name == TASKBAR_CARD {
        panel = panel.child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .justify_between()
                .child(body_text(text::TASKBAR_TEXT[at], &p))
                .child(small_button(
                    "look-taskbar",
                    text::OPEN_WINDOWS[at],
                    Some(IconName::ExternalLink),
                    ButtonKind::Link,
                    |_, _, cx| cx.open_url("ms-settings:taskbar"),
                    ui,
                    cx,
                )),
        );
    }
    panel
        .when(!choices.is_empty(), |panel| {
            panel.child(v_flex().children(choices))
        })
        .child(grid)
}

/// A value with more than two choices, on a row of its own.
fn number_row(
    read: &Read,
    card: &'static str,
    one: Switch,
    (values, absent): (&'static [u32], Option<u32>),
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let more = text::switch(one.key)[1][at];
    let row = h_flex()
        .flex_wrap()
        .min_h(size_px(56.))
        .py_2()
        .gap_x_4()
        .gap_y_2()
        .items_center()
        .border_t_1()
        .border_color(p.border);
    let Some(Ok(value)) = read.switches.get(one.key) else {
        return row.child(about(one, None, text::NOT_READ[at].to_string(), s, &p));
    };
    let now = values
        .iter()
        .position(|known| Some(*known) == value.or(absent))
        .map(|place| text::choices(one.key)[place][at]);
    let options = values
        .iter()
        .zip(text::choices(one.key))
        .map(|(value, label)| (Some(*value), label[at].into()))
        .collect();
    let app = cx.entity();
    // Its own line for the choices when they leave the name too little room.
    row.child(about(one, now, more.to_string(), s, &p).min_w(size_px(230.)))
        .child(segmented(
            one.key,
            options,
            value.or(absent),
            ui,
            cx,
            move |chosen, cx| {
                let place = values.iter().position(|value| Some(*value) == chosen);
                let Some((value, label)) = chosen.zip(place.map(|n| text::choices(one.key)[n]))
                else {
                    return;
                };
                app.update(cx, |this, cx| {
                    set_number(this, card, one, (value, label[at]), cx)
                });
            },
        ))
}
