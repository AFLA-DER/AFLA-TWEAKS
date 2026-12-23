//! Personalization: the desktop background, the selection rectangle, how
//! Windows and File Explorer look, and Windows' visual effects. All of the
//! user's own, so the window changes it by itself; what was there goes in the
//! originals first. Switches that are optimizations keep the Tweak page's way.

use std::collections::HashMap;
use std::sync::Arc;

use afla_core::log::LogTag;
use afla_core::look::{
    COLORS, EFFECTS_CHOICE, FILES, Fit, PERFORMANCE, Part, Place, Rgb, SUGGESTED_ON, Screen,
    Switch, TASKBAR, WINDOWS, Wallpaper,
};
use afla_core::originals::{Original, Originals};
use afla_core::settings::{Settings, UiMode};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

mod preview;

use crate::app::AflaApp;
use crate::i18n::personalize as text;
use crate::pages::Page;
use crate::power_page::in_background;
use crate::settings_store::{self, change_with_original};
use crate::switch::switch;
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

struct Read {
    wallpaper: Result<Wallpaper, String>,
    /// The small copy of each screen's picture, by its path.
    previews: HashMap<String, Arc<Image>>,
    /// Fill and border; none: Windows' own.
    selection: [Option<Rgb>; 2],
    /// Windows' accent color, for the pictures.
    accent: Option<Rgb>,
    /// The value of each one that isn't an optimization; none: missing.
    switches: HashMap<&'static str, Result<Option<u32>, String>>,
    originals: Originals,
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct LookState {
    read: Option<Read>,
    /// Asked to read it since the page opened.
    pub asked: bool,
    busy: bool,
}

/// The colors typed: fill and border.
pub struct LookFields([Entity<InputState>; 2]);

impl LookFields {
    pub fn new(window: &mut Window, cx: &mut Context<AflaApp>) -> (Self, Vec<Subscription>) {
        let fields = [(); 2].map(|()| cx.new(|cx| InputState::new(window, cx)));
        let subscriptions = fields
            .iter()
            .zip(Part::BOTH)
            .map(|(field, part)| {
                cx.subscribe_in(
                    field,
                    window,
                    move |this: &mut AflaApp, field, event, window, cx| {
                        if !matches!(event, InputEvent::PressEnter { .. }) {
                            return;
                        }
                        let typed = Rgb::from_hex(&field.read(cx).value());
                        if let Some(color) = typed {
                            field.update(cx, |field, cx| field.set_value("", window, cx));
                            set_selection(this, &[(part, color)], cx);
                        }
                    },
                )
            })
            .collect();
        (Self(fields), subscriptions)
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
fn reload(app: &AflaApp, cx: &mut Context<AflaApp>) {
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
        Read {
            wallpaper,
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
        }
    });
    cx.spawn(async move |this, cx| {
        let read = task.await;
        let _ = this.update(cx, |this, cx| {
            this.look.busy = false;
            this.look.read = Some(read);
            cx.notify();
        });
    })
    .detach();
}

fn change(
    app: &mut AflaApp,
    job: impl FnOnce() -> Result<(), String> + Send + 'static,
    done: Option<String>,
    log: String,
    cx: &mut Context<AflaApp>,
) {
    if !std::mem::replace(&mut app.look.busy, true) {
        in_background(job, done, log, |this, cx| reload(this, cx), cx);
    }
}

/// Whether a switch is on now.
fn is_on(app: &AflaApp, switch: &Switch) -> Result<bool, String> {
    let missing = || Err(String::new());
    match switch.place {
        Place::Tweak { id, applied } => app
            .tweaks
            .iter()
            .find(|(found, _)| *found == id)
            .map_or_else(missing, |(_, state)| {
                state.clone().map(|state| state == applied)
            }),
        _ => app
            .look
            .read
            .as_ref()
            .and_then(|read| read.switches.get(switch.key).cloned())
            .unwrap_or_else(|| Err(String::new()))
            .map(|value| switch.is_on(value)),
    }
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
        app.refresh_tweaks();
        cx.notify();
    }
}

fn set(app: &mut AflaApp, card: &'static str, switch: Switch, on: bool, cx: &mut Context<AflaApp>) {
    if matches!(switch.place, Place::Tweak { .. }) {
        return set_tweak(app, &switch, on, cx);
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
    change(app, job, None, log, cx);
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
    change(app, job, None, log, cx);
}

/// Every effect as suggested.
fn use_suggested(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let suggested = |switch: &Switch| SUGGESTED_ON.contains(&switch.key);
    for switch in &PERFORMANCE {
        if matches!(switch.place, Place::Tweak { .. })
            && is_on(app, switch) == Ok(!suggested(switch))
        {
            set_tweak(app, switch, suggested(switch), cx);
        }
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
    change(app, job, Some(done), log, cx);
}

fn set_selection(app: &mut AflaApp, colors: &[(Part, Rgb)], cx: &mut Context<AflaApp>) {
    let colors = colors.to_vec();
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
    change(app, job, None, log, cx);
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
    change(app, job, Some(done), log, cx);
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
        let _ = this.update(cx, |this, cx| {
            // Windows takes any file here and shows black for what isn't one.
            if crate::profile::image_size(&path).is_none() {
                let text = crate::i18n::tr(cx).image_not_supported;
                return settings_store::set_failure_in(cx, LogTag::Windows, text.to_string());
            }
            set_picture(this, screens, path.display().to_string(), cx);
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
    let job = move || {
        change_with_original(
            &format!("{BACKGROUND}{what}"),
            Some(Original::Number(before)),
            Some(Original::Number(now)),
            || put_background(what, now),
        )
    };
    change(app, job, None, log, cx);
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

/// Puts back one value the page changed, by its key in the originals.
pub(crate) fn undo(key: &str) -> Result<(), String> {
    let all = settings_store::originals();
    let original = all.get(key).ok_or("no original")?;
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
    put_back(card, &key[card.len()..], original)?;
    settings_store::edit_originals(|all| all.forget(key))?;
    afla_system::look::refresh();
    Ok(())
}

/// What a changed value is called, from its key without "look/".
pub(crate) fn change_title(rest: &str, at: usize) -> String {
    let (card, name) = rest.split_once('/').unwrap_or(("", rest));
    let title = match card {
        "background" => text::BACKGROUND[at],
        "selection" => {
            let part = Part::BOTH.iter().position(|part| part.name() == name);
            return match part {
                // "Inside, for example #C8001E": only the part's name.
                Some(part) => format!(
                    "{}: {}",
                    text::SELECTION[at],
                    text::PARTS[part][at].split(',').next().unwrap_or_default()
                ),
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
        app.refresh_tweaks();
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
    change(app, job, Some(done), log, cx);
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
    window: &Window,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if !std::mem::replace(&mut app.look.asked, true) {
        reload(app, cx);
    }
    let p = ui.p;
    let at = s.language as usize;
    let info = Page::Personalize.info(s.language, s.mode);
    let mut blocks = vec![page_header(info.title, text::SUBTITLE[at], &p).into_any_element()];
    let Some(read) = &app.look.read else {
        blocks.push(
            card(&p)
                .child(body_text(text::READING[at], &p))
                .into_any_element(),
        );
        return page("personalize", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll);
    };
    blocks.push(background_card(read, ui, at, cx).into_any_element());
    blocks.push(selection_card(app, read, window, ui, at, cx).into_any_element());
    let look = preview::Look::new(app, read, at, ui.m);
    for (name, title, switches) in [
        (WINDOWS_CARD, text::WINDOWS[at], &WINDOWS[..]),
        (TASKBAR_CARD, text::TASKBAR[at], &TASKBAR[..]),
        (FILES_CARD, text::FILES[at], &FILES[..]),
        (PERFORMANCE_CARD, text::PERFORMANCE[at], &PERFORMANCE[..]),
    ] {
        blocks.push(
            switches_card(app, read, (name, title, switches), &look, ui, s, cx).into_any_element(),
        );
    }
    blocks.push(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .justify_between()
            .child(body_text(text::WINDOWS_SETTINGS[at], &p))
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
    page("personalize", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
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
        .child(section_title(title).flex_1())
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

fn background_card(read: &Read, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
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
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(size_px(170.))
                        .rounded(px(R_TILE))
                        .overflow_hidden()
                        .border_1()
                        .border_color(p.border)
                        .bg(rgb(found.color.number()))
                        .children(
                            read.previews
                                .get(&screen.picture)
                                .map(|image| laid(image.clone(), screen, found)),
                        ),
                )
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
        move |this, color, cx| {
            set_background(this, "color", before.colorref(), color.colorref(), cx)
        },
        &p,
        cx,
    );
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
                .child(eyebrow(text::FIT[at], &p))
                .child(h_flex().child(fits)),
        )
        .child(
            v_flex()
                .gap_2()
                .child(eyebrow(text::BEHIND[at], &p))
                .child(colors),
        )
        .child(div().text_sm().text_color(p.dim).child(text::LIVE[at]))
}

/// Round colors to click, a ring around the one in use.
fn swatches(
    id: &'static str,
    colors: &[Rgb],
    now: Option<Rgb>,
    choose: impl Fn(&mut AflaApp, Rgb, &mut Context<AflaApp>) + Clone + 'static,
    p: &crate::theme::Palette,
    cx: &mut Context<AflaApp>,
) -> Div {
    h_flex()
        .flex_wrap()
        .gap_2()
        .children(colors.iter().enumerate().map(|(index, &color)| {
            let choose = choose.clone();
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
    app: &AflaApp,
    read: &Read,
    window: &Window,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let [fill, border] =
        Part::BOTH.map(|part| read.selection[part as usize].unwrap_or(part.default()));
    let mut fields = h_flex().flex_wrap().gap_4();
    for part in Part::BOTH {
        let now = [fill, border][part as usize];
        fields = fields.child(
            v_flex()
                .gap_1()
                .w(size_px(250.))
                .child(text_field(
                    text::PARTS[part as usize][at],
                    &app.look_fields.0[part as usize],
                    window,
                    &p,
                    cx,
                ))
                .child(div().text_xs().text_color(p.dim).child(format!(
                    "{} · {}",
                    now.hex(),
                    text::ENTER[at]
                ))),
        );
    }
    let colors = swatches(
        "look-selection",
        &COLORS,
        Some(fill),
        |this, color, cx| {
            // Windows' own blue has its own darker border.
            let edge = if color == Part::Fill.default() {
                Part::Border.default()
            } else {
                color
            };
            set_selection(this, &[(Part::Fill, color), (Part::Border, edge)], cx)
        },
        &p,
        cx,
    );
    let fill_color: Hsla = rgb(fill.number()).into();
    let windows = Part::BOTH.map(|part| (part, part.default()));
    let as_windows = (windows != [(Part::Fill, fill), (Part::Border, border)]).then(|| {
        small_button(
            "look-selection-windows",
            text::SELECTION_WINDOWS[at],
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| set_selection(this, &windows, cx)),
            ui,
            cx,
        )
    });
    card(&p)
        .child(head(read, (SELECTION, text::SELECTION[at], &[]), ui, at, cx).children(as_windows))
        .child(body_text(text::SELECTION_TEXT[at], &p))
        .child(
            h_flex()
                .flex_wrap()
                .gap_5()
                .items_center()
                .child(
                    div()
                        .w(size_px(220.))
                        .h(size_px(110.))
                        .flex_shrink_0()
                        .border_1()
                        .border_color(rgb(border.number()))
                        .bg(fill_color.opacity(0.35)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(size_px(280.))
                        .gap_4()
                        .child(colors)
                        .child(fields),
                ),
        )
        .when(fill.too_light(), |panel| {
            panel.child(body_text(text::TOO_LIGHT[at], &p))
        })
}

fn switches_card(
    app: &AflaApp,
    read: &Read,
    group: (&'static str, &'static str, &'static [Switch]),
    look: &preview::Look,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let (name, _, switches) = group;
    let mut grid = fitting_grid(name, 2, 360., cx).gap_x_8();
    let mut choices = v_flex();
    for &one in switches {
        if let Place::Number { values, absent, .. } = one.place {
            choices = choices.child(number_row(read, name, one, (values, absent), ui, at, cx));
            continue;
        }
        let state = is_on(app, &one);
        let [title, more] = text::switch(one.key).map(|both| both[at]);
        // An administrator's change, like on the Tweak page.
        let locked =
            s.mode == UiMode::Base && matches!(one.place, Place::Tweak { id, .. } if id.pro_only());
        let more = match (&state, locked) {
            (Err(_), _) => text::NOT_READ[at].to_string(),
            (_, true) => format!("{more} {}", text::PRO_ONLY[at]),
            _ => more.to_string(),
        };
        grid = grid.child(
            h_flex()
                .min_h(size_px(56.))
                .py_2()
                .gap_4()
                .items_center()
                .border_t_1()
                .border_color(p.border)
                .child(row_text(title, more, &p))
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
        let suggested = switches
            .iter()
            .all(|switch| is_on(app, switch) == Ok(SUGGESTED_ON.contains(&switch.key)));
        panel = panel
            .child(body_text(text::PERFORMANCE_TEXT[at], &p))
            .child(h_flex().child(if suggested {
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
        .children(preview::picture(look, name))
        .when(name == PERFORMANCE_CARD, |panel| {
            panel.child(
                div()
                    .text_xs()
                    .text_color(p.dim)
                    .child(text::PIC_UNSEEN[at]),
            )
        })
        .child(choices)
        .child(grid)
}

/// A value with more than two choices, on a row of its own.
fn number_row(
    read: &Read,
    card: &'static str,
    one: Switch,
    (values, absent): (&'static [u32], Option<u32>),
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let [title, more] = text::switch(one.key).map(|both| both[at]);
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
        return row.child(row_text(title, text::NOT_READ[at].to_string(), &p));
    };
    let options = values
        .iter()
        .zip(text::choices(one.key))
        .map(|(value, label)| (Some(*value), label[at].into()))
        .collect();
    let app = cx.entity();
    row.child(row_text(title, more.to_string(), &p))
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
