//! The settings inside the mouse, for the mice the app can talk to, and its
//! battery. Every change is read again from the mouse before it is shown.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use super::reel::{self, Back, Look, Target, Told};
use super::*;
use crate::color_picker::{self, For};
use afla_core::battery_icon::{
    BadPicture, EMPTY_ENOUGH, EVERY, Look as ClockLook, Number, PICTURE_BYTES, PICTURE_SIDE,
    PICTURES, Show, Theme, check_picture, draw, how_long, picture_file, time,
};
use afla_core::look::Rgb;
use afla_core::mouse::{
    Battery, Change, Charges, Color, DPI, Dial, MOST_STAGES, NEVER, State, dpi_steps,
};
use afla_core::mouse_profiles::Applied;
use afla_core::originals::Originals;
use afla_system::hid::Trouble;
use afla_system::resident::serde_json;
use afla_system::{mouse_device, mouse_watch};

/// The mouse's values among the originals.
pub const PREFIX: &str = "mouse/";
const PRESETS: [u16; 6] = [400, 800, 1200, 1600, 3200, 6400];
/// The colors to choose for the DPI steps; the last one is no light.
const COLORS: [Color; 9] = [
    [255, 0, 0],
    [255, 90, 0],
    [255, 220, 0],
    [0, 255, 0],
    [0, 255, 255],
    [0, 0, 255],
    [170, 0, 255],
    [255, 255, 255],
    [0, 0, 0],
];
/// The days of the battery's chart.
const DAYS: [u8; 3] = [1, 7, 30];
const BARS: usize = 60;

/// The mouse of this PC, as last read.
#[derive(Default)]
pub struct Device {
    pub asked: bool,
    reading: bool,
    /// `None`: no mouse the app knows.
    pub heard: Option<Result<State, Trouble>>,
    pub charges: Charges,
    /// Clicked while the mouse was being read: it comes after.
    next: Option<Change>,
    /// Looks at the battery while the page is open.
    looking: Option<Task<()>>,
    /// Why the last picture chosen for the icon can't be used.
    pub bad_picture: Option<String>,
    /// The game or program whose profile the mouse has now.
    pub playing: Option<Applied>,
}

impl Device {
    pub fn is_reading(&self) -> bool {
        self.reading
    }

    /// The battery now, or as last read while the mouse sleeps.
    pub fn power(&self) -> Option<Battery> {
        match self.heard.as_ref()? {
            Ok(state) => state.battery,
            Err(_) => self.charges.now(),
        }
    }

    pub fn playing(&self) -> Option<&String> {
        self.playing.as_ref().map(|applied| &applied.profile.name)
    }
}

pub fn trouble(trouble: Trouble, at: usize) -> String {
    match trouble {
        Trouble::Asleep => text::ASLEEP[at].into(),
        Trouble::Refused => text::REFUSED[at].into(),
        Trouble::Busy => text::BUSY[at].into(),
        Trouble::Failed(error) => error,
    }
}

/// Reads the mouse again, off the window's thread; one that sleeps is asked
/// again while the page is open.
pub fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    const AGAIN: Duration = Duration::from_secs(2);
    app.input.device.asked = true;
    if std::mem::replace(&mut app.input.device.reading, true) {
        return;
    }
    let task = cx.background_executor().spawn(async {
        let heard = mouse_device::connect().map(|link| link.and_then(|link| link.read()));
        if let Some(Ok(state)) = &heard
            && let Some(battery) = state.battery
            && let Some(folder) = settings_store::data_dir()
        {
            mouse_watch::note_battery(&folder, &state.name, battery);
        }
        let applied = settings_store::mouse_applied();
        (heard, settings_store::mouse_charges(), applied)
    });
    cx.spawn(async move |this, cx| {
        let (heard, charges, playing) = task.await;
        let asleep = heard == Some(Err(Trouble::Asleep));
        let _ = this.update(cx, |this, cx| {
            let device = &mut this.input.device;
            device.reading = false;
            device.heard = heard;
            device.charges = charges;
            device.playing = playing;
            let next = device.next.take();
            device.looking = matches!(device.heard, Some(Ok(_))).then(|| look_at_battery(cx));
            reel::settled(cx);
            if let Some(next) = next {
                change(this, next, cx);
            }
            cx.notify();
        });
        if asleep {
            cx.background_executor().timer(AGAIN).await;
            let _ = this.update(cx, |this, cx| {
                if this.page == Page::Mouse && this.input.device.asked {
                    read(this, cx);
                }
            });
        }
    })
    .detach();
}

/// The cable goes in and out while the page is open.
fn look_at_battery(cx: &mut Context<AflaApp>) -> Task<()> {
    const EVERY: Duration = Duration::from_secs(5);
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(EVERY).await;
            let open = this.read_with(cx, |this, cx| {
                let device = &this.input.device;
                let open = this.page == Page::Mouse && device.asked;
                open.then(|| (device.reading, cx.active_window().is_some()))
            });
            let Ok(Some((reading, in_front))) = open else {
                return;
            };
            if reading {
                continue;
            }
            let charges = cx.background_executor().spawn(async move {
                // Behind other windows, what `mouse_watch` wrote is enough.
                if in_front
                    && let Some(folder) = settings_store::data_dir()
                    && let Some(Ok(link)) = mouse_device::connect()
                    && let Ok(Some(battery)) = link.battery()
                {
                    mouse_watch::note_battery(&folder, link.name(), battery);
                }
                settings_store::mouse_charges()
            });
            let charges = charges.await;
            let _ = this.update(cx, |this, cx| {
                let device = &mut this.input.device;
                if device.charges == charges {
                    return;
                }
                if let Some(Ok(state)) = &mut device.heard
                    && charges.mouse == state.name
                {
                    state.battery = charges.now().or(state.battery);
                }
                device.charges = charges;
                cx.notify();
            });
        }
    })
}

/// A click: while the mouse is being read it waits, and the last one counts.
fn click(app: &mut AflaApp, wanted: Change, cx: &mut Context<AflaApp>) {
    if let Told::Busy = change(app, wanted.clone(), cx) {
        app.input.device.next = Some(wanted);
    }
}

fn key(state: &State, change: &Change) -> String {
    let mouse = state.name.to_lowercase().replace(' ', "-");
    format!("{PREFIX}{mouse}/{}/{}", state.profile, change.key())
}

pub fn change(app: &mut AflaApp, change: Change, cx: &mut Context<AflaApp>) -> Told {
    let device = &mut app.input.device;
    if device.reading {
        return Told::Busy;
    }
    let Some(Ok(state)) = &device.heard else {
        return Told::Done;
    };
    let Some(before) = change.before(state).filter(|before| *before != change) else {
        return Told::Done;
    };
    // One change at a time: `read` puts this back.
    device.reading = true;
    let at = crate::i18n::at(cx);
    let (key, profile) = (key(state, &change), state.profile);
    let log = format!(
        "{}: {} → {}",
        name(&change, at),
        value(&before, at),
        value(&change, at)
    );
    let target = match change {
        Change::Stages(_) => Some(Target::Dpi),
        // Which step is in use has no number to turn.
        Change::Dial(dial, _) if dial != Dial::Stage => Some(Target::Dial(dial)),
        _ => None,
    };
    reel::remember(name(&change, at), target, Back::Mouse(before.clone()), cx);
    // While a game's profile is on, the value to go back to is the one from
    // before the game.
    let before = (device.playing.iter())
        .filter(|applied| applied.mouse == state.name && applied.set == profile)
        .flat_map(|applied| &applied.changes)
        .find(|(_, was)| was.key() == change.key())
        .map_or(before, |(_, was)| was.clone());
    let kept = |change: &Change| serde_json::to_string(change).ok().map(Original::Text);
    let (was, now) = (kept(&before), kept(&change));
    let job = move || {
        change_with_original(&key, was, now, || {
            mouse_device::connect()
                .unwrap_or(Err(Trouble::Asleep))
                .and_then(|link| link.change(profile, &change))
                .map_err(|error| trouble(error, at))
        })
    };
    let after = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
        this.input.device.reading = false;
        read(this, cx);
    };
    in_background(job, None, log, after, cx);
    cx.notify();
    Told::Sent
}

/// Another DPI for the step in use.
pub fn set_dpi(app: &mut AflaApp, dpi: u16, cx: &mut Context<AflaApp>) -> Told {
    let Some(Ok(state)) = &app.input.device.heard else {
        return Told::Done;
    };
    match state.with_dpi(dpi) {
        Some(stages) => change(app, Change::Stages(stages), cx),
        None => Told::Done,
    }
}

fn original(originals: &Originals, key: &str) -> Option<Change> {
    let Some(Some(Original::Text(text))) = originals.get(key) else {
        return None;
    };
    serde_json::from_str(text).ok()
}

/// Puts back one value of the mouse, by its key in the originals.
pub fn undo(key: &str, at: usize) -> Result<(), String> {
    let before = original(&settings_store::originals(), key).ok_or("no original")?;
    let link = mouse_device::connect()
        .unwrap_or(Err(Trouble::Asleep))
        .map_err(|error| trouble(error, at))?;
    let mouse = link.name().to_lowercase().replace(' ', "-");
    let set = (key.strip_prefix(PREFIX))
        .and_then(|rest| rest.strip_prefix(&mouse)?.strip_prefix('/'))
        .and_then(|rest| rest.split('/').next()?.parse().ok());
    let set = set.ok_or_else(|| text::OTHER_MOUSE[at].to_string())?;
    link.change(set, &before)
        .map_err(|error| trouble(error, at))?;
    settings_store::edit_originals(|all| all.forget(key))
}

/// What a changed value is called, from its key without `PREFIX`.
pub fn change_title(rest: &str, at: usize) -> String {
    let key = rest.rsplit('/').next().unwrap_or(rest);
    let dial = Dial::ALL.into_iter().find(|dial| dial.key() == key);
    let title = match (dial, key) {
        (Some(dial), _) => text::dial(dial)[at],
        (_, "colors") => text::DPI_COLORS[at],
        _ => text::DPI_TITLE[at],
    };
    format!("Mouse: {title}")
}

fn restore(cx: &mut Context<AflaApp>) {
    let at = crate::i18n::at(cx);
    let done = text::MOUSE_RESTORED[at].to_string();
    let job = move || {
        let originals = settings_store::originals();
        let mut result = Ok(());
        for (rest, _) in originals.under(PREFIX) {
            result = result.and(undo(&format!("{PREFIX}{rest}"), at));
        }
        result
    };
    in_background(job, Some(done.clone()), done, read, cx);
}

fn name(change: &Change, at: usize) -> &'static str {
    match change {
        Change::Dial(dial, _) => text::dial(*dial)[at],
        Change::Stages(_) => text::DPI_TITLE[at],
        Change::Colors(_) => text::DPI_COLORS[at],
    }
}

fn value(change: &Change, at: usize) -> String {
    match change {
        Change::Dial(dial, value) => dial_value(*dial, *value, at),
        Change::Stages(stages) => {
            let steps: Vec<String> = stages.iter().map(|[x, _]| x.to_string()).collect();
            steps.join(", ")
        }
        Change::Colors(colors) => {
            let hex = |[r, g, b]: &Color| format!("#{r:02X}{g:02X}{b:02X}");
            colors.iter().map(hex).collect::<Vec<_>>().join(", ")
        }
    }
}

/// A number given in tenths.
pub fn tenths(tenths: u32, at: usize) -> String {
    let point = if at == 0 { ',' } else { '.' };
    format!("{}{point}{}", tenths / 10, tenths % 10)
}

pub fn millimeters(value: u32, at: usize) -> String {
    format!("{} mm", tenths(value, at))
}

pub fn lasts(seconds: u32) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", seconds / 60),
        _ => format!("{} h", seconds / 3600),
    }
}

pub fn dial_value(dial: Dial, value: u16, at: usize) -> String {
    match dial {
        Dial::Rate => format!("{value} Hz"),
        Dial::Stage => value.to_string(),
        Dial::LiftOff => millimeters(value.into(), at),
        Dial::Debounce => format!("{value} ms"),
        Dial::Sleep if value == NEVER => text::NEVER[at].into(),
        Dial::Sleep => lasts(value.into()),
        _ if value == 0 => text::OFF[at].into(),
        _ => text::ON[at].into(),
    }
}

pub fn icon(dial: Dial) -> IconName {
    match dial {
        Dial::Rate => IconName::Gauge,
        Dial::Stage => IconName::Crosshair,
        Dial::LiftOff => IconName::ArrowUp,
        Dial::AngleSnap => IconName::Move,
        Dial::MotionSync => IconName::RefreshCw,
        Dial::Ripple => IconName::Activity,
        Dial::Performance => IconName::Rocket,
        Dial::Hyper => IconName::Zap,
        Dial::Debounce => IconName::Timer,
        Dial::Sleep => IconName::Moon,
    }
}

/// Reads the mouse the first time the page needs it.
pub fn follow(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if !app.input.device.asked {
        read(app, cx);
    }
}

/// What the page says first of the mouse.
pub struct Said {
    pub name: String,
    pub words: String,
    /// DPI, signals a second and battery.
    pub facts: Option<Div>,
    pub warning: Option<&'static str>,
}

/// The button that reads the mouse again.
pub fn again(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    icon_button(
        "mouse-read",
        IconName::RefreshCw,
        text::READ_AGAIN[at],
        30.,
        ui.p.surface,
        Some(Box::new(
            cx.listener(|this, _: &ClickEvent, _, cx| read(this, cx)),
        )),
        ui,
        cx,
    )
}

/// A mouse is there and it is not one the app can speak to.
pub fn unknown(state: &InputState) -> bool {
    let device = &state.device;
    let heard = device.asked && !device.reading;
    heard && device.heard.is_none() && !state.names.mice.is_empty()
}

pub fn told(state: &InputState, at: usize, p: &Palette) -> Said {
    let device = &state.device;
    let plain = |words: String| Said {
        name: joined(&state.names.mice, text::YOUR_MOUSE[at]),
        words,
        facts: None,
        warning: None,
    };
    let state = match &device.heard {
        Some(Ok(state)) => state,
        Some(Err(error)) => return plain(trouble(error.clone(), at)),
        None if device.reading => return plain(text::READING[at].into()),
        None if unknown(state) => return plain(text::NOT_YET[at].into()),
        None => return plain(text::UNKNOWN_MOUSE[at].into()),
    };
    let way = if state.on_cable {
        text::ON_CABLE
    } else {
        text::ON_RECEIVER
    };
    let words = match device.playing() {
        Some(name) => text::PLAYING[at].replace("{name}", name),
        None => way[at].into(),
    };
    let fact = |name: &str, value: String| {
        v_flex()
            .gap_1()
            .child(eyebrow(name, p))
            .child(section_title(value))
    };
    let dpi = (state.stage()).map(|stage| state.stages[stage][0].to_string());
    let rate = state.dials.get(&Dial::Rate);
    let rate = rate.map(|rate| dial_value(Dial::Rate, *rate, at));

    let facts = [(text::DPI_TITLE[at], dpi), (text::RATE_SHORT[at], rate)];
    let facts = (facts.into_iter()).filter_map(|(name, value)| Some(fact(name, value?)));
    let warning = if state.locked {
        Some(text::MOUSE_LOCKED[at])
    } else {
        (!state.tried).then_some(text::UNTRIED[at])
    };
    Said {
        name: state.name.clone(),
        words,
        facts: Some(h_flex().flex_wrap().gap_8().children(facts)),
        warning,
    }
}

/// What the mouse keeps inside, if it can be set.
pub fn inside(state: &InputState) -> Option<&State> {
    let state = state.device.heard.as_ref()?.as_ref().ok()?;
    // Then the page has said it already.
    (!state.locked).then_some(state)
}

/// Brings back what was inside the mouse before the app changed it.
fn back(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    let changed = settings_store::originals().under(PREFIX).next().is_some();
    changed.then(|| {
        small_button(
            "mouse-restore",
            text::BACK[at],
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(|_, _: &ClickEvent, _, cx| restore(cx)),
            ui,
            cx,
        )
    })
}

/// All that is inside the mouse but its DPI.
pub fn sensor(
    state: &State,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let mut rows = v_flex().gap_1();
    for dial in Dial::ALL {
        if dial == Dial::Stage {
            continue;
        }
        let cell = match state.dials.get(&dial) {
            Some(now) => dial_cell(dial, *now, &state.rates, ui, at, window, cx),
            None => continue,
        };
        rows = rows.child(cell);
    }
    let back = back(ui, at, cx);
    group(text::MOUSE_SETTINGS_TEXT[at], back, rows, &ui.p)
}

/// The icon by the clock, and how the battery is followed for it.
pub fn clock(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Vec<AnyElement> {
    let device = &app.input.device;
    let power = device.power();
    let unknown = power.is_none() && !device.is_reading();
    // Without a mouse the choices show a charge made up.
    let now = power.unwrap_or(Battery {
        percent: 70,
        charging: false,
    });
    let look = settings_store::settings(cx).battery_icon.whole();
    let bad = device.bad_picture.clone();
    let mut cards = vec![clock_icon(look, now, unknown, bad, ui, at, cx).into_any_element()];
    if look.shown() != Show::Nothing {
        cards.push(watching(look, ui, at, cx).into_any_element());
    }
    cards
}

pub fn dpi(
    state: &State,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let Some(stage) = state.stage() else {
        return body_text(text::REFUSED[at], &p);
    };
    let now = state.stages[stage][0];
    let number = reel::render(
        Target::Dpi,
        Look {
            name: text::DPI_TITLE[at],
            values: dpi_steps(state.dpi),
            now: now.into(),
            exact: true,
            show: &|dpi| dpi.to_string(),
        },
        ui,
        at,
        window,
        cx,
    );
    let presets = (PRESETS.into_iter())
        .filter(|dpi| (state.dpi.0..=state.dpi.1).contains(dpi))
        .map(|dpi| (dpi, dpi.to_string().into()))
        .collect();
    let this = cx.entity();
    let presets = segmented("mouse-presets", presets, now, ui, cx, move |dpi, cx| {
        this.update(cx, |this, cx| {
            set_dpi(this, dpi, cx);
        });
    });
    let all = v_flex()
        .gap_5()
        .child(number)
        .child(under(text::DPI_USUAL[at], presets, &p))
        .when(state.most_stages > 1, |all| {
            all.children(stages(state, stage, ui, at, window, cx))
        });
    group(text::DPI_TEXT[at], back(ui, at, cx), all, &p)
}

/// Choices with their name above: the column is narrow.
fn under(name: &'static str, side: impl IntoElement, p: &Palette) -> Div {
    v_flex()
        .gap_2()
        .child(div().text_sm().text_color(p.muted).child(name))
        .child(h_flex().child(side))
}

/// The color of the light of a DPI step, from the color picker.
pub fn set_light(app: &mut AflaApp, step: usize, color: Color, cx: &mut Context<AflaApp>) -> Told {
    let Some(Ok(state)) = &app.input.device.heard else {
        return Told::Done;
    };
    let Some(mut colors) = state.colors else {
        return Told::Done;
    };
    colors[step] = color;
    change(app, Change::Colors(colors), cx)
}

/// The DPI values the mouse's own button goes through, and the light of the
/// one in use.
fn stages(
    state: &State,
    stage: usize,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Vec<Div> {
    let p = ui.p;
    let steps: Vec<_> = (state.stages.iter().enumerate())
        .map(|(step, [x, _])| {
            let key = format!("mouse-step-{step}");
            let light = state.colors.map(|colors| dot(colors[step], 12., &p));
            let content = h_flex()
                .id(SharedString::from(key.clone()))
                .role(Role::Button)
                .h(size_px(38.))
                .px_3()
                .gap_2()
                .children(light)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(x.to_string()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    click(this, Change::Dial(Dial::Stage, step as u16 + 1), cx);
                }));
            choice_card(key, step == stage, content, ui, cx)
        })
        .collect();
    let mut with = |id: &'static str, icon, words: Both, stages: Vec<[u16; 2]>| {
        icon_button(
            id,
            icon,
            words[at],
            30.,
            p.surface,
            Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                click(this, Change::Stages(stages.clone()), cx);
            }))),
            ui,
            cx,
        )
    };
    let add = (state.stages.len() < state.most_stages).then(|| {
        let mut stages = state.stages.clone();
        stages.push(stages[stage]);
        with("mouse-step-add", IconName::Plus, text::STEP_ADD, stages)
    });
    // The step in use can't be the one that goes.
    let remove = (stage + 1 < state.stages.len()).then(|| {
        let mut stages = state.stages.clone();
        stages.pop();
        with("mouse-step-less", IconName::Minus, text::STEP_LESS, stages)
    });
    let steps = h_flex()
        .flex_wrap()
        .gap_2()
        .items_center()
        .children(steps)
        .children(add)
        .children(remove);
    let mut rows = vec![under(text::STEPS[at], steps, &p)];
    if let Some(colors) = state.colors {
        let palette = COLORS.into_iter().enumerate().map(|(index, color)| {
            // The ring stays apart from the color, or red would hide it.
            div()
                .id(("mouse-palette", index))
                .role(Role::Button)
                .aria_label(text::COLOR_NAMES[index][at])
                .p(size_px(2.))
                .rounded_full()
                .border_2()
                .border_color(if colors[stage] == color {
                    p.accent
                } else {
                    p.accent.opacity(0.)
                })
                .cursor_pointer()
                .hover(|ring| ring.border_color(p.accent.opacity(0.6)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let mut colors = colors;
                    colors[stage] = color;
                    click(this, Change::Colors(colors), cx);
                }))
                .child(dot(color, 20., &p))
        });
        let palette = h_flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .children(palette);
        let other = color_picker::chip(For::Dpi(stage), Rgb(colors[stage]), ui, at, window, cx);
        let palette = h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(palette)
            .child(other);
        rows.push(under(text::DPI_COLORS[at], palette, &p));
    }
    rows.push(body_text(
        text::STEPS_TEXT[usize::from(state.colors.is_some())][at],
        &p,
    ));
    rows
}

fn dot([r, g, b]: Color, wide: f32, p: &Palette) -> Div {
    div()
        .size(size_px(wide))
        .rounded_full()
        .border_1()
        .border_color(p.border_strong)
        .bg(rgb(u32::from_be_bytes([0, r, g, b])))
}

/// The values to choose from; empty for a switch.
pub fn choices(dial: Dial, rates: &[u16]) -> &[u16] {
    match dial {
        Dial::Rate => rates,
        Dial::LiftOff => &[7, 10, 20],
        Dial::Debounce => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        Dial::Sleep => &[10, 30, 60, 120, 300, 600, NEVER],
        _ => &[],
    }
}

fn dial_cell(
    dial: Dial,
    now: u16,
    rates: &[u16],
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let values = choices(dial, rates);
    let control = if values.is_empty() {
        let on = now != 0;
        Control::Beside(switch(
            dial.key(),
            on,
            move |this, _, cx| {
                click(this, Change::Dial(dial, u16::from(!on)), cx);
            },
            ui,
            cx,
        ))
    } else {
        let turned = dial_reel(Target::Dial(dial), dial, values, now, ui, at, window, cx);
        Control::Below(turned.into_any_element())
    };
    let advice = dial.advised().map(|best| {
        if values.is_empty() {
            let words = dial_value(dial, best, at).to_lowercase();
            return suggested(now == best, &words, at, &p);
        }
        advice(
            dial.key(),
            now == best,
            dial_value(dial, best, at),
            move |this, cx| {
                click(this, Change::Dial(dial, best), cx);
            },
            ui,
            at,
            cx,
        )
    });
    compact(
        icon(dial),
        text::dial(dial)[at],
        text::dial_text(dial)[at],
        control,
        advice,
        &p,
        cx,
    )
}

/// The reel of a value with steps, for the mouse or for a profile.
#[allow(clippy::too_many_arguments)]
pub fn dial_reel(
    target: Target,
    dial: Dial,
    values: &[u16],
    now: u16,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let look = Look {
        name: text::dial(dial)[at],
        values: values.iter().map(|value| u32::from(*value)).collect(),
        now: now.into(),
        exact: false,
        show: &|value| dial_value(dial, value as u16, at),
    };
    reel::render(target, look, ui, at, window, cx)
}

/// The battery in the corner of the drawing, for a mouse that has one: its
/// charge, how long it lasts or takes to fill, and how it went down.
pub fn battery(
    device: &Device,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let now = device.power()?;
    let settings = settings_store::settings(cx);
    let days = settings.battery_days;
    let low = now.percent <= EMPTY_ENOUGH && !now.charging;
    let words = text::battery_words(settings.language);
    let whole = how_long(&device.charges, now, &words);
    let left = device.charges.minutes(now);
    let short = match (now.charging, left) {
        (true, _) if now.percent >= 100 => words.full.to_string(),
        (true, None) => words.charging.to_string(),
        (true, Some(left)) => text::FULL_IN[at].replace("{time}", &time(left, &words)),
        (false, Some(left)) => text::TIME_LEFT[at].replace("{time}", &time(left, &words)),
        (false, None) => text::NO_TIME[at].to_string(),
    };
    // The days of the chart, one after the other.
    let range = DAYS.iter().position(|one| *one == days).unwrap_or(0);
    let next = DAYS[(range + 1) % DAYS.len()];
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |now| now.as_secs());
    let values = device.charges.over(unix, u64::from(days) * 24, BARS);

    let bars = h_flex()
        .w_full()
        .h(size_px(26.))
        .items_end()
        .gap(px(1.))
        .border_b_1()
        .border_color(p.border)
        .children(values.into_iter().map(|value| {
            let percent = value.unwrap_or(0.);
            div()
                .flex_1()
                .min_w_0()
                .h(relative(percent / 100.))
                .rounded_t(px(1.))
                .bg(if percent <= f32::from(EMPTY_ENOUGH) {
                    p.danger
                } else {
                    p.green
                }
                .opacity(0.75))
        }));
    let sign = Icon::new(match (now.charging, low) {
        (true, _) => IconName::BatteryCharging,
        (_, true) => IconName::BatteryLow,
        _ => IconName::BatteryFull,
    });
    let color = if low { p.danger_text } else { p.green_text };
    let head = h_flex()
        .gap_1()
        .items_center()
        .child(sign.size(size_px(16.)).text_color(color))
        .child(
            div()
                .flex_1()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{}%", now.percent)),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.dim)
                .child(text::DAYS[range][at]),
        );
    let name = format!("{}% · {whole}", now.percent);
    Some(
        mouse::corner()
            .id("mouse-battery")
            .role(Role::Button)
            .aria_label(name)
            .tab_index(0)
            .cursor_pointer()
            .gap_1()
            .px_2()
            .py_1()
            .rounded(px(R_TILE))
            .border_1()
            .border_color(p.border)
            .hover(|one| one.border_color(p.muted))
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                settings_store::save_view(cx, |s| s.battery_days = next)
            })
            .safe_tooltip(cx, move |window, cx| {
                let whole = whole.clone();
                Tooltip::element(move |_, _| {
                    v_flex()
                        .max_w(size_px(300.))
                        .gap_1()
                        .child(whole.clone())
                        .child(text::BATTERY_TEXT[at])
                })
                .build(window, cx)
            })
            .child(head)
            .child(div().truncate().text_xs().text_color(p.muted).child(short))
            .child(bars)
            .into_any_element(),
    )
}

/// One of the drawings to choose from: the drawing and its name.
#[allow(clippy::too_many_arguments)]
fn drawing(
    key: String,
    picture: AnyElement,
    name: &'static str,
    chosen: bool,
    on_click: impl Fn(&mut AflaApp, &mut Context<AflaApp>) + 'static,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let content = v_flex()
        .w_full()
        .px_1()
        .py_3()
        .gap_2()
        .items_center()
        .child(h_flex().h(size_px(28.)).items_center().child(picture))
        .child(div().max_w_full().truncate().text_xs().child(name))
        .id(SharedString::from(key.clone()))
        .role(Role::RadioButton)
        .aria_label(name)
        .aria_selected(chosen)
        .tab_index(0)
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| on_click(this, cx)));
    choice_card(key, chosen, content, ui, cx)
}

/// A choice with its name on the left and its control on the right.
fn line(words: &'static str, control: AnyElement) -> Div {
    h_flex()
        .gap_4()
        .items_center()
        .child(div().flex_1().min_w_0().text_sm().child(words))
        .child(control)
}

/// What a group of choices is about.
fn heading(title: Both, words: Both, at: usize, p: &Palette) -> Div {
    v_flex()
        .gap_1()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title[at]))
        .child(body_text(words[at], p))
}

/// Something of the icon to turn on and off.
fn turn(
    key: &'static str,
    on: bool,
    words: &'static str,
    flip: fn(&mut ClockLook),
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Div {
    let control = switch(
        key,
        on,
        move |_, _, cx| settings_store::update(cx, |s| flip(&mut s.battery_icon)),
        ui,
        cx,
    );
    line(words, control.into_any_element())
}

/// The icons by the clock, each as it would be now.
fn clock_icon(
    look: ClockLook,
    now: Battery,
    unknown: bool,
    bad_picture: Option<String>,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let sign = |icon| {
        Icon::new(icon)
            .size(size_px(22.))
            .text_color(p.muted)
            .into_any_element()
    };
    let shown = |mut look: ClockLook, show, now| {
        look.choose(show);
        img(picture(look, now, !p.is_dark))
            .size(size_px(28.))
            .into_any_element()
    };
    let mut shows = Vec::new();
    for (show, name) in Show::ALL.into_iter().zip(text::CLOCK_SHOWS) {
        let picture = match show {
            Show::Nothing => sign(IconName::EyeOff),
            _ => shown(look, show, now),
        };
        let choose = move |_: &mut AflaApp, cx: &mut Context<AflaApp>| {
            settings_store::update(cx, |s| s.battery_icon.choose(show))
        };
        let key = format!("mouse-show-{show:?}");
        let chosen = look.shown() == show;
        shows.push(drawing(key, picture, name[at], chosen, choose, ui, cx));
    }
    // What each choice below looks like with the rest as it is.
    let show = look.shown();
    let mut themes = Vec::new();
    for (theme, name) in Theme::ALL.into_iter().zip(text::CLOCK_THEMES) {
        let own = theme == Theme::Custom && look.pictures == [0; PICTURES];
        let picture = match own {
            true => sign(IconName::ImagePlus),
            false => shown(ClockLook { theme, ..look }, show, now),
        };
        let choose = move |_: &mut AflaApp, cx: &mut Context<AflaApp>| match own {
            true => browse(0, cx),
            false => settings_store::update(cx, |s| s.battery_icon.theme = theme),
        };
        let key = format!("mouse-clock-{theme:?}");
        let chosen = look.theme == theme;
        themes.push(drawing(key, picture, name[at], chosen, choose, ui, cx));
    }
    let mut numbers = Vec::new();
    for (number, name) in Number::ALL.into_iter().zip(text::CLOCK_NUMBERS) {
        let picture = shown(ClockLook { number, ..look }, show, now);
        let choose = move |_: &mut AflaApp, cx: &mut Context<AflaApp>| {
            settings_store::update(cx, |s| s.battery_icon.number = number)
        };
        let key = format!("mouse-number-{number:?}");
        let chosen = look.number == number;
        numbers.push(drawing(key, picture, name[at], chosen, choose, ui, cx));
    }

    let sign = (show == Show::Percent).then(|| {
        let signs = segmented(
            "mouse-clock-sign",
            vec![
                (false, now.percent.to_string().into()),
                (true, format!("{}%", now.percent).into()),
            ],
            look.sign,
            ui,
            cx,
            |sign, cx| settings_store::update(cx, |s| s.battery_icon.sign = sign),
        );
        line(text::CLOCK_SIGN[at], signs.into_any_element())
    });
    let custom =
        (show == Show::Drawing && look.theme == Theme::Custom).then(|| pictures(look, ui, at, cx));
    let colors = (show != Show::Nothing).then(|| {
        let words = text::CLOCK_COLORS[at];
        let flip = |look: &mut ClockLook| look.colors = !look.colors;
        turn("mouse-clock-colors", look.colors, words, flip, ui, cx)
    });
    card(&p)
        .gap_5()
        .child(headline(
            IconName::AppWindow,
            text::CLOCK[at],
            text::CLOCK_TEXT[at],
            &p,
        ))
        .when(unknown, |card| {
            card.child(attention(text::CLOCK_NO_MOUSE[at], &p))
        })
        .child(div().grid().grid_cols(3).gap_2().children(shows))
        .when(show == Show::Drawing, |card| {
            card.child(heading(
                text::CLOCK_DRAWING,
                text::CLOCK_DRAWING_TEXT,
                at,
                &p,
            ))
            .child(div().grid().grid_cols(6).gap_2().children(themes))
            .children(bad_picture.map(|words| attention(words, &p)))
        })
        .children(custom)
        .when(show == Show::Percent, |card| {
            card.child(heading(text::CLOCK_NUMBER, text::CLOCK_NUMBER_TEXT, at, &p))
                .child(div().grid().grid_cols(6).gap_2().children(numbers))
        })
        .children(sign)
        .children(colors)
}

/// How often the battery is read for the icon, and its reminders.
fn watching(look: ClockLook, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let every = EVERY.map(|every| (every, lasts(every.into()).into()));
    let every = segmented(
        "mouse-battery-every",
        every.into(),
        look.every,
        ui,
        cx,
        |every, cx| settings_store::update(cx, |s| s.battery_icon.every = every),
    );
    let full = |look: &mut ClockLook| look.tell_full = !look.tell_full;
    let low = |look: &mut ClockLook| look.tell_low = !look.tell_low;
    card(&p)
        .gap_5()
        .child(heading(text::CLOCK_EVERY, text::CLOCK_EVERY_TEXT, at, &p))
        .child(h_flex().child(every))
        .child(heading(text::TELL, text::TELL_TEXT, at, &p))
        .child(turn(
            "mouse-tell-full",
            look.tell_full,
            text::TELL_FULL[at],
            full,
            ui,
            cx,
        ))
        .child(turn(
            "mouse-tell-low",
            look.tell_low,
            text::TELL_LOW[at],
            low,
            ui,
            cx,
        ))
}

/// The user's own pictures: one for always, two for their moments.
fn pictures(look: ClockLook, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    // Each by itself, as it is in its moment.
    let alone = |which: usize| {
        let mut pictures = [0; PICTURES];
        pictures[which] = look.pictures[which];
        ClockLook { pictures, ..look }
    };
    let moments = [(100, false), (100, true), (EMPTY_ENOUGH, false)];
    let mut slots = Vec::new();
    for (which, (percent, charging)) in moments.into_iter().enumerate() {
        let there = look.pictures[which] != 0;
        let name = text::CLOCK_PICTURES[which][at];
        let shown = match there {
            true => img(picture(
                alone(which),
                Battery { percent, charging },
                !p.is_dark,
            ))
            .size(size_px(28.))
            .into_any_element(),
            false => Icon::new(IconName::ImagePlus)
                .size(size_px(22.))
                .text_color(p.muted)
                .into_any_element(),
        };
        let choose = move |_: &mut AflaApp, cx: &mut Context<AflaApp>| browse(which, cx);
        let key = format!("mouse-picture-{which}");
        let slot = drawing(key.clone(), shown, name, false, choose, ui, cx);
        let remove = there.then(|| {
            div().absolute().top_1().right_1().child(icon_button(
                format!("{key}-remove"),
                IconName::X,
                text::CLOCK_PICTURE_REMOVE[at],
                22.,
                p.surface,
                Some(Box::new(
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        settings_store::update(cx, |s| s.battery_icon.remove_picture(which));
                        // The app's own small copy: the user's file stays.
                        if let Some(folder) = settings_store::data_dir() {
                            let _ = std::fs::remove_file(folder.join(picture_file(which)));
                        }
                    },
                )),
                ui,
                cx,
            ))
        });
        slots.push(div().relative().child(slot).children(remove));
    }
    v_flex()
        .gap_2()
        .child(
            div()
                .text_sm()
                .text_color(p.muted)
                .child(text::CLOCK_PICTURES_TEXT[at]),
        )
        .child(div().grid().grid_cols(3).gap_2().children(slots))
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(text::CLOCK_PICTURE_RULES[at]),
        )
}

/// Asks for a picture of the user's.
fn browse(which: usize, cx: &mut Context<AflaApp>) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(crate::i18n::tr(cx).choose_image.into()),
    });
    let at = crate::i18n::at(cx);
    cx.spawn(async move |this, cx| {
        let path = match paths.await {
            Ok(Ok(Some(paths))) => paths.into_iter().next(),
            Ok(Err(error)) => {
                let _ = this.update(cx, |this, cx| {
                    this.input.device.bad_picture = Some(error.to_string());
                    cx.notify();
                });
                None
            }
            _ => None,
        };
        let Some(path) = path else {
            return;
        };
        let taken = cx
            .background_executor()
            .spawn(async move { take_picture(&path, which, at) })
            .await;
        let _ = this.update(cx, |this, cx| {
            if taken.is_ok() {
                settings_store::update(cx, |s| {
                    let look = &mut s.battery_icon;
                    let now = crate::settings_store::now_unix() as u32;
                    look.theme = Theme::Custom;
                    look.pictures[which] = now.max(look.pictures[which] + 1);
                });
            }
            this.input.device.bad_picture = taken.err();
            cx.notify();
        });
    })
    .detach();
}

/// Keeps a small copy of a picture, if it can be used.
fn take_picture(path: &std::path::Path, which: usize, at: usize) -> Result<(), String> {
    let picture = read_picture(path, at)?;
    let folder = settings_store::data_dir().ok_or(text::PICTURE_UNREAD[at])?;
    afla_system::atomic_file::write(&folder.join(picture_file(which)), &small(picture))
        .map_err(|error| error.to_string())
}

/// Opens a picture by what is inside the file, whatever its name says: many
/// from the web are called .png and are not.
fn read_picture(path: &std::path::Path, at: usize) -> Result<image::DynamicImage, String> {
    use image::{DynamicImage, ImageDecoder as _, ImageReader};
    let unread = || text::PICTURE_UNREAD[at].to_string();
    let bytes = std::fs::metadata(path).map_err(|_| unread())?.len();
    let mut decoder = (ImageReader::open(path).and_then(ImageReader::with_guessed_format))
        .map_err(|_| unread())?
        .into_decoder()
        .map_err(|_| unread())?;
    let (wide, high) = decoder.dimensions();
    check_picture(bytes, (wide, high)).map_err(|bad| match bad {
        BadPicture::Heavy => {
            let size = tenths((bytes * 10).div_ceil(1024 * 1024) as u32, at);
            text::PICTURE_HEAVY[at].replace("{n}", &size)
        }
        BadPicture::Small | BadPicture::Large => text::PICTURE_SIZE[at]
            .replace("{wide}", &wide.to_string())
            .replace("{high}", &high.to_string()),
    })?;
    // A phone writes down which way it was held.
    let turned = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|_| unread())?;
    // Before anything else is done with it: a photo takes a lot of memory.
    const ENOUGH: u32 = 1024;
    if wide.max(high) > ENOUGH {
        picture = picture.thumbnail(ENOUGH, ENOUGH);
    }
    if let Some(turned) = turned {
        picture.apply_orientation(turned);
    }
    Ok(picture)
}

/// A picture in the middle of a clear square, as the icon keeps it.
fn small(picture: image::DynamicImage) -> Vec<u8> {
    use image::imageops::{FilterType, replace, resize};
    let mut picture = picture.into_rgba32f();
    // What is clear has a color too, and must not stain the edges.
    for dot in picture.pixels_mut() {
        let [r, g, b, a] = dot.0;
        dot.0 = [r * a, g * a, b * a, a];
    }
    let (wide, high) = picture.dimensions();
    let side = |one: u32| (one * PICTURE_SIDE).div_ceil(wide.max(high));
    let (new_wide, new_high) = (side(wide), side(high));
    let picture = resize(&picture, new_wide, new_high, FilterType::CatmullRom);
    let mut square = image::Rgba32FImage::new(PICTURE_SIDE, PICTURE_SIDE);
    let middle = |one: u32| i64::from((PICTURE_SIDE - one) / 2);
    replace(&mut square, &picture, middle(new_wide), middle(new_high));
    let byte = |part: f32| (part.clamp(0., 1.) * 255.).round() as u8;
    let mut pixels = Vec::with_capacity(PICTURE_BYTES);
    for dot in square.pixels() {
        let [r, g, b, a] = dot.0;
        let whole = a.max(f32::EPSILON);
        pixels.extend([r / whole, g / whole, b / whole, a].map(byte));
    }
    pixels
}

/// The icon, drawn once each: a new picture on every frame would fill the
/// graphics card.
fn picture(look: ClockLook, now: Battery, light: bool) -> Arc<RenderImage> {
    type All = HashMap<(ClockLook, u8, bool, bool), Arc<RenderImage>>;
    thread_local! {
        static DRAWN: RefCell<All> = RefCell::default();
    }
    const PX: u32 = 84;
    DRAWN.with_borrow_mut(|drawn| {
        let key = (look, now.percent, now.charging, light);
        let new = || {
            let own = look.picture(now).and_then(|which| {
                let folder = settings_store::data_dir()?;
                std::fs::read(folder.join(picture_file(which))).ok()
            });
            let pixels = draw(look, now, light, PX, own.as_deref());
            let mut pixels = image::RgbaImage::from_raw(PX, PX, pixels)
                .unwrap_or_else(|| image::RgbaImage::new(PX, PX));
            // The graphics card's order.
            for dot in pixels.pixels_mut() {
                dot.0.swap(0, 2);
            }
            Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
        };
        drawn.entry(key).or_insert_with(new).clone()
    })
}

/// Development builds only: a mouse that isn't there.
pub fn made_up(state: &mut InputState, asleep: bool, locked: bool, now: Battery) {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |now| now.as_secs());
    let charges = (0..60).map(|step| afla_core::mouse::Charge {
        at: unix - (60 - step) * 1200,
        percent: if step < 20 {
            60 + step as u8 * 2
        } else {
            118 - step as u8
        },
        charging: step < 20,
    });
    state.device = Device {
        asked: true,
        heard: Some(if asleep {
            Err(Trouble::Asleep)
        } else {
            Ok(State {
                name: "Attack Shark R5 Ultra".into(),
                tried: true,
                on_cable: false,
                battery: Some(now),
                profile: 1,
                dials: [
                    (Dial::Rate, 1000),
                    (Dial::Stage, 2),
                    (Dial::LiftOff, 7),
                    (Dial::AngleSnap, 1),
                    (Dial::MotionSync, 1),
                    (Dial::Ripple, 0),
                    (Dial::Performance, 1),
                    (Dial::Debounce, 0),
                    (Dial::Sleep, 60),
                ]
                .into(),
                stages: vec![[800, 800], [1600, 1600], [3200, 3200]],
                colors: Some([
                    COLORS[0], COLORS[3], COLORS[5], COLORS[7], COLORS[4], COLORS[2],
                ]),
                rates: afla_core::mouse::rates(false).to_vec(),
                dpi: DPI,
                most_stages: MOST_STAGES,
                locked: false,
            })
        }),
        charges: Charges {
            mouse: "Attack Shark R5 Ultra".into(),
            list: charges.collect(),
        },
        playing: Some(Applied {
            profile: afla_core::mouse_profiles::Profile {
                name: "Apex Legends".into(),
                ..Default::default()
            },
            mouse: String::new(),
            set: 1,
            changes: Vec::new(),
        }),
        ..Default::default()
    };
    if locked && let Some(Ok(mouse)) = &mut state.device.heard {
        mouse.name = "G502 X LIGHTSPEED".into();
        mouse.tried = false;
        mouse.locked = true;
        state.device.playing = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{PICTURE_BYTES, PICTURE_SIDE, read_picture, small, text};

    #[test]
    fn a_picture_is_known_by_its_content_and_a_bad_one_says_why() {
        use image::ImageFormat::{Jpeg, Png};
        let folder = std::env::temp_dir().join(format!("afla-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let green = |wide, high| image::RgbImage::from_pixel(wide, high, image::Rgb([0, 200, 0]));
        for (name, format, wide, high) in [
            ("photo.jpg", Jpeg, 3000, 2000),
            ("icon.png", Png, 64, 64),
            // Called by the name of another kind, or by none.
            ("really a png.jpg", Png, 200, 100),
            ("really a jpg.PNG", Jpeg, 200, 100),
            ("no name", Png, 40, 40),
        ] {
            let path = folder.join(name);
            green(wide, high).save_with_format(&path, format).unwrap();
            let picture = read_picture(&path, 0).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(picture.width().max(picture.height()) <= 1024, "{name}");
            let small = small(picture);
            let middle = &small[(32 * 64 + 32) * 4..][..4];
            assert!(
                middle[1] > 190 && middle[0] < 10 && middle[3] == 255,
                "{name}"
            );
        }
        let broken = folder.join("broken.png");
        std::fs::write(&broken, b"not a picture").unwrap();
        assert_eq!(
            read_picture(&broken, 1).unwrap_err(),
            text::PICTURE_UNREAD[1]
        );
        assert!(read_picture(&folder.join("missing.png"), 1).is_err());
        let tiny = folder.join("tiny.png");
        green(8, 8).save(&tiny).unwrap();
        assert!(read_picture(&tiny, 1).unwrap_err().contains("8 × 8"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_picture_is_centered_and_keeps_its_color_to_the_edge() {
        // Twice as wide as high, green, with a clear half whose color is red.
        let mut wide = image::RgbaImage::from_pixel(128, 64, image::Rgba([0, 255, 0, 255]));
        for (x, _, dot) in wide.enumerate_pixels_mut() {
            if x >= 64 {
                *dot = image::Rgba([255, 0, 0, 0]);
            }
        }
        let small = small(wide.into());
        assert_eq!(small.len(), PICTURE_BYTES);
        let (dots, _) = small.as_chunks::<4>();
        let side = PICTURE_SIDE as usize;
        assert_eq!(dots[0][3], 0);
        assert_eq!(dots[32 * side + 5], [0, 255, 0, 255]);
        assert_eq!(dots[32 * side + 60][3], 0);
        assert!(dots.iter().all(|dot| dot[3] == 0 || dot[0] == 0));
    }
}
