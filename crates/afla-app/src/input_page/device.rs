//! The settings inside the mouse, for the mice the app can talk to, and its
//! battery. Every change is read again from the mouse before it is shown.

use afla_core::mouse::{Change, Charges, Color, DPI, Dial, MOST_STAGES, NEVER, State};
use afla_core::mouse_profiles::Applied;
use afla_core::originals::Originals;
use afla_system::hid::Trouble;
use afla_system::resident::serde_json;
use afla_system::{mouse_device, mouse_watch};
use gpui_kit::component::input::{InputEvent, InputState as Field};

use super::*;

/// The mouse's values among the originals.
pub const PREFIX: &str = "mouse/";
const PRESETS: [u16; 6] = [400, 800, 1200, 1600, 3200, 6400];
const DPI_STEP: u16 = 50;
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
    /// The game or program whose profile the mouse has now.
    playing: Option<Applied>,
    /// The DPI step whose color is being chosen.
    coloring: Option<usize>,
    dpi: Option<(Entity<Field>, Subscription)>,
}

impl Device {
    pub fn is_reading(&self) -> bool {
        self.reading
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
            cx.notify();
        });
        if asleep {
            cx.background_executor().timer(AGAIN).await;
            let _ = this.update(cx, |this, cx| {
                if this.page == Page::Input && this.input.device.asked {
                    read(this, cx);
                }
            });
        }
    })
    .detach();
}

fn key(state: &State, change: &Change) -> String {
    let mouse = state.name.to_lowercase().replace(' ', "-");
    format!("{PREFIX}{mouse}/{}/{}", state.profile, change.key())
}

fn change(app: &mut AflaApp, change: Change, cx: &mut Context<AflaApp>) {
    let device = &mut app.input.device;
    let Some(Ok(state)) = &device.heard else {
        return;
    };
    let Some(before) = change.before(state) else {
        return;
    };
    if device.reading || before == change {
        return;
    }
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

pub fn dial_value(dial: Dial, value: u16, at: usize) -> String {
    match dial {
        Dial::Rate => format!("{value} Hz"),
        Dial::Stage => value.to_string(),
        Dial::LiftOff => {
            let height = format!("{:.1} mm", f32::from(value) / 10.);
            if at == 0 {
                height.replace('.', ",")
            } else {
                height
            }
        }
        Dial::Debounce => format!("{value} ms"),
        Dial::Sleep if value == NEVER => text::NEVER[at].into(),
        Dial::Sleep if value < 60 => format!("{value} s"),
        Dial::Sleep => format!("{} min", value / 60),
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
        Dial::Hyper => IconName::Rocket,
        Dial::Debounce => IconName::Timer,
        Dial::Sleep => IconName::Moon,
    }
}

pub fn render(
    app: &mut AflaApp,
    days: u8,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    if !app.input.device.asked {
        read(app, cx);
    }
    if app.input.device.dpi.is_none() {
        let field = cx.new(|cx| Field::new(window, cx).placeholder(text::DPI_FIELD[at]));
        // Enter tells the mouse.
        let entered = cx.subscribe(&field, |this, _, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } = event {
                typed_dpi(this, cx);
            }
        });
        app.input.device.dpi = Some((field, entered));
    }
    let device = &app.input.device;
    let again = small_button(
        "mouse-read",
        text::READ_AGAIN[at],
        Some(IconName::RefreshCw),
        ButtonKind::Ghost,
        cx.listener(|this, _: &ClickEvent, _, cx| read(this, cx)),
        ui,
        cx,
    );
    let plain = |title: String, words: String| {
        card(&p).child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(
                    headline(IconName::Mouse, title, words, &p)
                        .flex_1()
                        .min_w(size_px(260.)),
                )
                .child(again),
        )
    };
    let state = match &device.heard {
        Some(Ok(state)) => state,
        Some(Err(error)) => {
            let card = plain(text::MOUSE_INSIDE[at].into(), trouble(error.clone(), at));
            return card.into_any_element();
        }
        None if device.reading => {
            let card = plain(text::MOUSE_INSIDE[at].into(), text::READING[at].into());
            return card.into_any_element();
        }
        None => {
            let card = plain(
                text::MOUSE_INSIDE[at].into(),
                text::UNKNOWN_MOUSE[at].into(),
            );
            return card.into_any_element();
        }
    };
    let way = if state.on_cable {
        text::ON_CABLE
    } else {
        text::ON_RECEIVER
    };
    let changed = settings_store::originals().under(PREFIX).next().is_some();
    let back = changed.then(|| {
        small_button(
            "mouse-restore",
            text::BACK[at],
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(|_, _: &ClickEvent, _, cx| restore(cx)),
            ui,
            cx,
        )
    });
    let head = plain(state.name.clone(), way[at].into())
        .when(!state.tried, |card| {
            card.child(attention(text::UNTRIED[at], &p))
        })
        .children(
            device
                .playing()
                .map(|name| body_text(text::PLAYING[at].replace("{name}", name), &p)),
        )
        .children(back.map(|back| h_flex().child(back)));
    if state.locked {
        // Only what it is set to.
        let told = [
            state.stage().map(|stage| {
                let dpi = state.stages[stage][0].to_string();
                (IconName::Crosshair, text::DPI_TITLE[at], dpi)
            }),
            state.dials.get(&Dial::Rate).map(|rate| {
                let rate = dial_value(Dial::Rate, *rate, at);
                (icon(Dial::Rate), text::dial(Dial::Rate)[at], rate)
            }),
        ];
        let told = told.into_iter().flatten().map(|(icon, name, value)| {
            let value = badge(value, Tone::Neutral, &p).into_any_element();
            setting_row(icon, name, "", value, &p)
        });
        return v_flex()
            .gap_4()
            .child(head.child(attention(text::MOUSE_LOCKED[at], &p)))
            .child(card(&p).gap_5().children(told))
            .children((state.battery).map(|_| battery(device, state, days, ui, at, cx)))
            .into_any_element();
    }
    let mut dials = card(&p)
        .gap_5()
        .child(section_title(text::MOUSE_SETTINGS[at]));
    for dial in Dial::ALL {
        if dial == Dial::Stage {
            continue;
        }
        let row = match state.dials.get(&dial) {
            Some(now) => dial_row(dial, *now, &state.rates, ui, at, cx),
            None if dial == Dial::Hyper && state.most_stages > 1 => setting_row(
                icon(dial),
                text::dial(dial)[at],
                text::UNREADABLE[at],
                badge("–", Tone::Neutral, &p).into_any_element(),
                &p,
            ),
            None => continue,
        };
        dials = dials.child(row);
    }
    v_flex()
        .gap_4()
        .child(head)
        .child(dpi(device, state, ui, at, window, cx))
        .child(dials)
        .children((state.colors.as_ref()).map(|colors| lights(device, state, colors, ui, at, cx)))
        .children((state.battery).map(|_| battery(device, state, days, ui, at, cx)))
        .into_any_element()
}

fn typed_dpi(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let device = &app.input.device;
    let (Some((field, _)), Some(Ok(state))) = (&device.dpi, &device.heard) else {
        return;
    };
    let Ok(dpi) = field.read(cx).value().trim().parse::<u32>() else {
        return;
    };
    let dpi = dpi.clamp(state.dpi.0.into(), state.dpi.1.into()) as u16;
    if let Some(stages) = state.with_dpi(dpi) {
        change(app, Change::Stages(stages), cx);
    }
}

fn dpi(
    device: &Device,
    state: &State,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let whole = card(&p).gap_5().child(headline(
        IconName::Crosshair,
        text::DPI_TITLE[at],
        text::DPI_TEXT[at],
        &p,
    ));
    let Some(stage) = state.stage() else {
        return whole.child(body_text(text::REFUSED[at], &p));
    };
    let now = state.stages[stage][0];
    let by = |id: &'static str, icon, stages: Option<Vec<[u16; 2]>>, cx: &mut Context<AflaApp>| {
        stages.map(|stages| {
            small_button(
                id,
                format!("{DPI_STEP}"),
                Some(icon),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    change(this, Change::Stages(stages.clone()), cx);
                }),
                ui,
                cx,
            )
        })
    };
    let less = state.with_dpi(now.saturating_sub(DPI_STEP).max(state.dpi.0));
    let more = state.with_dpi(now.saturating_add(DPI_STEP).min(state.dpi.1));
    let number = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .children(by("mouse-dpi-less", IconName::Minus, less, cx))
        .child(
            div()
                .min_w(size_px(90.))
                .text_center()
                .text_size(text_px(26.))
                .line_height(text_px(32.))
                .font_weight(FontWeight::BOLD)
                .child(now.to_string()),
        )
        .children(by("mouse-dpi-more", IconName::Plus, more, cx))
        .children(device.dpi.as_ref().map(|(field, _)| {
            text_field(text::DPI_EXACT[at], field, window, &p, cx).w(size_px(190.))
        }));
    let presets = (PRESETS.into_iter())
        .filter(|dpi| (state.dpi.0..=state.dpi.1).contains(dpi))
        .map(|dpi| (dpi, dpi.to_string().into()))
        .collect();
    let this = cx.entity();
    let presets = segmented("mouse-presets", presets, now, ui, cx, move |dpi, cx| {
        this.update(cx, |this, cx| {
            if let Some(Ok(state)) = &this.input.device.heard
                && let Some(stages) = state.with_dpi(dpi)
            {
                change(this, Change::Stages(stages), cx);
            }
        });
    });
    let steps = (state.stages.iter().enumerate())
        .map(|(step, [x, _])| (step, format!("{}: {x}", step + 1).into()))
        .collect();
    let this = cx.entity();
    let steps = segmented("mouse-steps", steps, stage, ui, cx, move |step, cx| {
        this.update(cx, |this, cx| {
            change(this, Change::Dial(Dial::Stage, step as u16 + 1), cx);
        });
    });
    let with = |id: &'static str, label, icon, stages: Vec<[u16; 2]>, cx: &mut Context<AflaApp>| {
        small_button(
            id,
            label,
            Some(icon),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                change(this, Change::Stages(stages.clone()), cx);
            }),
            ui,
            cx,
        )
    };
    let add = (state.stages.len() < state.most_stages).then(|| {
        let mut stages = state.stages.clone();
        stages.push([now, now]);
        with(
            "mouse-step-add",
            text::STEP_ADD[at],
            IconName::Plus,
            stages,
            cx,
        )
    });
    // The step in use can't be the one that goes.
    let remove = (stage + 1 < state.stages.len()).then(|| {
        let mut stages = state.stages.clone();
        stages.pop();
        with(
            "mouse-step-less",
            text::STEP_LESS[at],
            IconName::Minus,
            stages,
            cx,
        )
    });
    let steps = (state.most_stages > 1).then(|| {
        v_flex()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text::STEPS[at]),
            )
            .child(body_text(text::STEPS_TEXT[at], &p))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_3()
                    .items_center()
                    .child(steps)
                    .children(add)
                    .children(remove),
            )
    });
    whole
        .child(number)
        .child(h_flex().child(presets))
        .children(steps)
}

/// The values to choose from; empty for a switch.
pub fn choices(dial: Dial, rates: &[u16]) -> &[u16] {
    match dial {
        Dial::Rate => rates,
        Dial::LiftOff => &[7, 10, 20],
        Dial::Debounce => &[0, 1, 2, 4, 8, 12, 15],
        Dial::Sleep => &[10, 30, 60, 120, 300, 600, NEVER],
        _ => &[],
    }
}

fn dial_row(
    dial: Dial,
    now: u16,
    rates: &[u16],
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let values = choices(dial, rates);
    let side = if values.is_empty() {
        let on = now != 0;
        switch(
            dial.key(),
            on,
            move |this, _, cx| change(this, Change::Dial(dial, u16::from(!on)), cx),
            ui,
            cx,
        )
    } else {
        // A value set by another program has its place too.
        let mut values = values.to_vec();
        if !values.contains(&now) {
            values.push(now);
            values.sort_unstable();
        }
        let values = values
            .into_iter()
            .map(|value| (value, dial_value(dial, value, at).into()))
            .collect();
        let this = cx.entity();
        segmented(dial.key(), values, now, ui, cx, move |value, cx| {
            this.update(cx, |this, cx| change(this, Change::Dial(dial, value), cx));
        })
        .into_any_element()
    };
    let advice = dial.advised().map(|best| {
        advice(
            dial.key(),
            now == best,
            dial_value(dial, best, at),
            move |this, cx| change(this, Change::Dial(dial, best), cx),
            ui,
            at,
            cx,
        )
    });
    setting_row(
        icon(dial),
        text::dial(dial)[at],
        text::dial_text(dial)[at],
        side,
        &p,
    )
    .children(advice)
}

/// The colors the mouse shows when the DPI changes.
fn lights(
    device: &Device,
    state: &State,
    colors: &[Color; MOST_STAGES],
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let dot = |[r, g, b]: Color| {
        let color = rgb(u32::from_be_bytes([0, r, g, b]));
        div()
            .size(size_px(26.))
            .rounded_full()
            .border_2()
            .border_color(p.border_strong)
            .bg(color)
    };
    let steps = (colors.iter().zip(&state.stages).enumerate()).map(|(step, (color, [x, _]))| {
        let chosen = device.coloring == Some(step);
        v_flex()
            .id(("mouse-color", step))
            .role(Role::Button)
            .aria_label(format!("{} {}", text::DPI_COLORS[at], step + 1))
            .gap_1()
            .p_2()
            .items_center()
            .cursor_pointer()
            .rounded(px(R_CONTROL))
            .border_1()
            .border_color(if chosen { p.accent } else { p.border })
            .hover(|step| step.bg(p.raised))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.input.device.coloring = (!chosen).then_some(step);
                cx.notify();
            }))
            .child(dot(*color))
            .child(div().text_xs().text_color(p.muted).child(x.to_string()))
    });
    let steps = h_flex().flex_wrap().gap_3().children(steps);
    let palette = device.coloring.map(|step| {
        let colors = *colors;
        h_flex()
            .flex_wrap()
            .gap_3()
            .children(COLORS.into_iter().enumerate().map(|(index, color)| {
                dot(color)
                    .id(("mouse-palette", index))
                    .role(Role::Button)
                    .aria_label(text::COLOR_NAMES[index][at])
                    .cursor_pointer()
                    .hover(|dot| dot.border_color(p.accent))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let mut colors = colors;
                        colors[step] = color;
                        change(this, Change::Colors(colors), cx);
                    }))
            }))
    });
    card(&p)
        .child(headline(
            IconName::Palette,
            text::DPI_COLORS[at],
            text::DPI_COLORS_TEXT[at],
            &p,
        ))
        .child(steps)
        .children(palette)
}

fn battery(
    device: &Device,
    state: &State,
    days: u8,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let now = state.battery.unwrap_or(afla_core::mouse::Battery {
        percent: 0,
        charging: false,
    });
    let low = now.percent <= 15 && !now.charging;
    let drain = device.charges.drain().filter(|_| !now.charging);
    let words = match drain {
        _ if now.charging => text::CHARGING[at].to_string(),
        Some(drain) => {
            let left = f32::from(now.percent) / drain;
            let mut drain = format!("{drain:.1}");
            if at == 0 {
                drain = drain.replace('.', ",");
            }
            text::DRAIN[at]
                .replace("{n}", &drain)
                .replace("{hours}", &format!("{left:.0}"))
        }
        None => text::DRAIN_UNKNOWN[at].to_string(),
    };
    let ranges = DAYS.into_iter().zip(text::DAYS.map(|name| name[at].into()));
    let ranges = segmented("mouse-days", ranges.collect(), days, ui, cx, |days, cx| {
        settings_store::save_view(cx, |s| s.battery_days = days);
    });
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |now| now.as_secs());
    let values = device.charges.over(unix, u64::from(days) * 24, BARS);
    let empty = values.iter().all(Option::is_none);
    let bars = h_flex()
        .w_full()
        .h(size_px(90.))
        .items_end()
        .gap(px(2.))
        .border_b_1()
        .border_color(p.border)
        .children(values.into_iter().map(|value| {
            let percent = value.unwrap_or(0.);
            div()
                .flex_1()
                .min_w_0()
                .h(relative(percent / 100.))
                .rounded_t(px(2.))
                .bg(if percent <= 15. { p.danger } else { p.green }.opacity(0.75))
        }));
    card(&p)
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(
                    headline(
                        if low {
                            IconName::BatteryLow
                        } else {
                            IconName::BatteryCharging
                        },
                        format!("{} {}%", text::BATTERY[at], now.percent),
                        words,
                        &p,
                    )
                    .flex_1()
                    .min_w(size_px(260.)),
                )
                .child(ranges),
        )
        .child(if empty {
            body_text(text::BATTERY_EMPTY[at], &p)
        } else {
            bars
        })
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(text::BATTERY_TEXT[at]),
        )
}

/// Development builds only: a mouse that isn't there.
pub fn made_up(state: &mut InputState, asleep: bool, locked: bool) {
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
                battery: Some(afla_core::mouse::Battery {
                    percent: 58,
                    charging: false,
                }),
                profile: 1,
                dials: [
                    (Dial::Rate, 1000),
                    (Dial::Stage, 2),
                    (Dial::LiftOff, 7),
                    (Dial::AngleSnap, 1),
                    (Dial::MotionSync, 1),
                    (Dial::Ripple, 0),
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
        coloring: Some(1),
        ..Default::default()
    };
    if locked && let Some(Ok(mouse)) = &mut state.device.heard {
        mouse.name = "G502 X LIGHTSPEED".into();
        mouse.tried = false;
        mouse.locked = true;
        state.device.playing = None;
    }
}
