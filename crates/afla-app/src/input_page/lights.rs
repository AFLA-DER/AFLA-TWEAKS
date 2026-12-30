//! The keyboard's lights, as much as can be changed from here.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use afla_core::asus_boards;
use afla_core::key_lights::{ASUS_LEVELS, AsusEffect, AsusGlow, AsusSpeed, Channel, Value};
use afla_core::key_show::Drawn;
use afla_system::hid::Trouble;
use afla_system::key_lights::{self, Kind, Light};

use super::reel::{self, Back, Look, Target, Told};
use super::*;
use crate::color_picker::{self, For, light};

/// The lights' values among the originals.
pub const PREFIX: &str = "key-lights/";
/// Red, orange, yellow, green, light blue, blue, purple and white, as the
/// hue and the saturation of a keyboard: 0 to 255 each.
const COLORS: [u16; 8] = [
    0x00ff, 0x12ff, 0x28ff, 0x55ff, 0x80ff, 0xaaff, 0xc4ff, 0x0000,
];
/// Brightness and speed go from 0 to 255, shown as a percentage.
const MOST: u32 = 255;
/// The effects a keyboard can have; past its own last one it says no.
const MOST_EFFECTS: u32 = 45;

/// Which ASUS keyboard is lit: the one inside a laptop or one by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lit {
    Laptop,
    Board,
}

impl Lit {
    fn last(self, s: &Settings) -> Option<AsusGlow> {
        match self {
            Lit::Laptop => s.asus_glow,
            Lit::Board => s.asus_board,
        }
    }
}

#[derive(Default)]
pub struct Lights {
    pub asked: bool,
    /// The answer came, whatever it was.
    pub heard: bool,
    list: Vec<Light>,
    /// The ASUS level chosen since the app opened: the keyboard never says it.
    asus: Option<u8>,
}

impl Lights {
    pub fn is_there(&self) -> bool {
        !self.list.is_empty()
    }
}

/// Reads the lights the first time the page needs them.
pub fn follow(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if !app.input.lights.asked {
        read(app, cx);
    }
}

pub fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.lights.asked = true;
    let task = (cx.background_executor()).spawn(async { key_lights::lights() });
    cx.spawn(async move |this, cx| {
        let list = task.await;
        let _ = this.update(cx, |this, cx| {
            this.input.lights.list = list;
            this.input.lights.heard = true;
            reel::settled(cx);
            cx.notify();
        });
    })
    .detach();
}

fn trouble(trouble: Trouble, at: usize) -> String {
    match trouble {
        Trouble::Failed(error) => error,
        _ => text::LIGHT_REFUSED[at].into(),
    }
}

/// Changes a value of the keyboard with this id.
pub fn set(app: &mut AflaApp, id: &str, value: Value, to: u16, cx: &mut Context<AflaApp>) -> Told {
    let light = (app.input.lights.list.iter()).find(|light| light.id == id);
    let Some((light, Kind::Via(_, now))) = light.map(|light| (light, &light.kind)) else {
        return Told::Done;
    };
    let at = crate::i18n::at(cx);
    let Some(was) = now.get(&value).copied().filter(|now| *now != to) else {
        return Told::Done;
    };
    let undo = Back::Light(light.id.clone(), value, was);
    let target = Target::Light(light.id.clone(), value);
    reel::remember(text::light(value)[at], Some(target), undo, cx);
    let before = Some(Original::Number(was.into()));
    let key = format!("{PREFIX}{}/{}", light.id, value.key());
    let id = light.id.clone();
    let log = format!("{}: {}", text::light(value)[at], to);
    let job = move || {
        change_with_original(&key, before, Some(Original::Number(to.into())), || {
            key_lights::change(&id, value, to).map_err(|error| trouble(error, at))
        })
    };
    in_background(job, None, log, read, cx);
    Told::Sent
}

/// The effect of a keyboard's lights: its key in the originals, and what it is
/// now.
pub fn effect_of(app: &AflaApp, id: &str) -> (String, Option<Original>) {
    let light = (app.input.lights.list.iter()).find(|light| light.id == id);
    let now = light.and_then(|light| match &light.kind {
        Kind::Via(_, now) => now.get(&Value::Effect).copied(),
        _ => None,
    });
    let key = format!("{PREFIX}{id}/{}", Value::Effect.key());
    (key, now.map(|now| Original::Number(now.into())))
}

/// Puts back one value of a keyboard's lights, by its key in the originals.
pub fn undo(key: &str, at: usize) -> Result<(), String> {
    let originals = settings_store::originals();
    let (Some((id, value)), Some(Some(Original::Number(to)))) = (
        key.strip_prefix(PREFIX)
            .and_then(|rest| rest.split_once('/')),
        originals.get(key),
    ) else {
        return Err("no original".into());
    };
    let value = Value::from_key(value).ok_or("no such light")?;
    key_lights::change(id, value, *to as u16).map_err(|error| trouble(error, at))?;
    settings_store::edit_originals(|all| all.forget(key))
}

/// What a changed value is called, from its key without `PREFIX`.
pub fn change_title(rest: &str, at: usize) -> String {
    let value = (rest.rsplit('/').next()).and_then(Value::from_key);
    let name = value.map_or(text::LIGHTS[at], |value| text::light(value)[at]);
    format!("{}: {name}", text::LIGHTS[at])
}

/// The color a keyboard shows; `None` when it is off or has many.
fn color_of(light: &Light, s: &Settings) -> Option<Hsla> {
    let (color, bright) = match &light.kind {
        Kind::Via(_, now) => {
            let part = now.get(&Value::Brightness).copied().unwrap_or(255);
            (*now.get(&Value::Color)?, f32::from(part) / 255.)
        }
        Kind::Asus { effects: true, .. } => {
            let glow = s.asus_glow.filter(|glow| one_color(*glow))?;
            (glow.color, 1.)
        }
        Kind::Board(_) => {
            let glow = s.asus_board.filter(|glow| glow.effect.has_color())?;
            let most = f32::from(ASUS_LEVELS - 1);
            (glow.color, f32::from(glow.level) / most)
        }
        _ => return None,
    };
    (bright > 0.).then(|| shade(color).opacity(0.25 + bright * 0.75))
}

/// Whether the chosen color is the only one it shows.
fn one_color(glow: AsusGlow) -> bool {
    let own = glow.effect.has_color();
    (glow.drawn).map_or(own, |drawn| drawn == Drawn::Beat)
}

/// A keyboard's hue and saturation, as a color of the screen.
pub fn shade(color: u16) -> Hsla {
    let [hue, saturation] = color.to_be_bytes().map(|one| f32::from(one) / 255.);
    hsla(hue, saturation, 1. - saturation / 2., 1.)
}

pub fn render(
    app: &mut AflaApp,
    s: &Settings,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    follow(app, cx);
    let lights = &app.input.lights;
    let words = if lights.list.is_empty() {
        text::LIGHTS_NONE
    } else {
        text::LIGHTS_TEXT
    };
    let mut shown = card(&p).gap_5().child(headline(
        IconName::Lightbulb,
        text::LIGHTS[at],
        words[at],
        &p,
    ));
    if lights.heard && !lights.is_there() {
        shown = shown.child(tell_us("lights-tell-us", text::TELL_US, ui, at, cx));
    }
    if let Some(first) = lights.list.first() {
        let color = color_of(first, s);
        let letters = &app.input.letters;
        let rows = letters.rows(s.board);
        shown = shown.child(board::draw(letters, &rows, window, at, &p, cx, |key, _| {
            let skin = board::Skin::plain(key, &p);
            match color {
                Some(color) => skin.lit(color, &p),
                None => skin,
            }
        }));
    }
    for light in &lights.list {
        let one = match &light.kind {
            Kind::Via(channel, now) => via(light, *channel, now, ui, at, window, cx),
            Kind::Asus { effects, zones } => {
                let effects = effects.then_some(*zones);
                asus(light, effects, lights.asus, ui, at, window, cx)
            }
            Kind::Board(model) => board(light, model.effects(), ui, at, window, cx),
            Kind::Windows => {
                let open = small_button(
                    format!("lights-windows-{}", light.id),
                    text::LIGHTS_OPEN[at],
                    Some(IconName::ExternalLink),
                    ButtonKind::Secondary,
                    |_, _, cx| cx.open_url("ms-settings:personalization-lighting"),
                    ui,
                    cx,
                );
                titled(light, text::LIGHTS_WINDOWS[at], &p).child(h_flex().child(open))
            }
        };
        // Two keyboards have the same choices: each under its own name.
        shown = shown.child(v_flex().id(SharedString::from(light.id.clone())).child(one));
    }
    shown
}

fn titled(light: &Light, words: &'static str, p: &Palette) -> Div {
    v_flex()
        .gap_4()
        .pt_5()
        .border_t_1()
        .border_color(p.border)
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(light.name.clone()),
                )
                .child(body_text(words, p)),
        )
}

/// Changes how the ASUS keyboard is lit. What it had before the first time is
/// its own secret.
pub fn glow(which: Lit, glow: AsusGlow, target: Option<Target>, cx: &mut Context<AflaApp>) -> Told {
    let at = crate::i18n::at(cx);
    let was = which.last(&settings_store::settings(cx));
    if was == Some(glow) {
        return Told::Done;
    }
    let before = was.unwrap_or_default();
    let value = if (glow.color, glow.second) != (before.color, before.second) {
        Value::Color
    } else if glow.speed != before.speed {
        Value::Speed
    } else if glow.level != before.level {
        Value::Brightness
    } else {
        Value::Effect
    };
    let name = text::light(value)[at];
    if let Some(was) = was {
        reel::remember(name, target, Back::Glow(which, was), cx);
    }
    // The icon by the clock draws it: it follows the settings.
    if glow.drawn.is_some() {
        settings_store::save_view(cx, |s| s.asus_glow = Some(glow));
        cx.notify();
        return Told::Done;
    }
    let taken = Arc::new(AtomicBool::new(false));
    let done = taken.clone();
    let job = move || {
        let told = match which {
            Lit::Laptop => key_lights::asus_effect(glow),
            Lit::Board => key_lights::asus_board(glow),
        };
        told.map_err(|error| trouble(error, at))?;
        done.store(true, Ordering::Relaxed);
        Ok(())
    };
    let after = move |_: &mut AflaApp, cx: &mut Context<AflaApp>| {
        if taken.load(Ordering::Relaxed) {
            settings_store::save_view(cx, |s| match which {
                Lit::Laptop => s.asus_glow = Some(glow),
                Lit::Board => s.asus_board = Some(glow),
            });
        }
        reel::settled(cx);
        cx.notify();
    };
    in_background(job, None, format!("{name}: {glow:?}"), after, cx);
    Told::Sent
}

pub fn color(which: Lit, color: u16, cx: &mut Context<AflaApp>) -> Told {
    let last = which.last(&settings_store::settings(cx));
    let now = last.unwrap_or_default();
    glow(
        which,
        AsusGlow { color, ..now },
        Some(Target::Glow(which)),
        cx,
    )
}

/// The other end of the gradient of a laptop.
pub fn second(second: u16, cx: &mut Context<AflaApp>) -> Told {
    let now = Lit::Laptop.last(&settings_store::settings(cx));
    let to = AsusGlow {
        second,
        ..now.unwrap_or_default()
    };
    glow(Lit::Laptop, to, Some(Target::GlowEnd), cx)
}

/// The colors to click, and the color picker for any other.
#[expect(
    clippy::too_many_arguments,
    reason = "one part of three kinds of lights"
)]
pub fn colors(
    id: &str,
    target: Target,
    chosen: Option<u16>,
    pick: impl Fn(&mut AflaApp, u16, &mut Context<AflaApp>) + Clone + 'static,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let dots = COLORS.into_iter().enumerate().map(|(place, color)| {
        let pick = pick.clone();
        // The ring stays apart from the color, or red would hide it.
        div()
            .id(SharedString::from(format!("lights-{id}-color-{place}")))
            .role(Role::Button)
            .aria_label(text::COLOR_NAMES[place][at])
            .size(size_px(28.))
            .p(size_px(2.))
            .rounded_full()
            .border_2()
            .border_color(if chosen == Some(color) {
                p.accent
            } else {
                p.accent.opacity(0.)
            })
            .cursor_pointer()
            .hover(|dot| dot.border_color(p.accent.opacity(0.6)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| pick(this, color, cx)))
            .child(
                div()
                    .size_full()
                    .rounded_full()
                    .border_1()
                    .border_color(p.border_strong)
                    .bg(shade(color)),
            )
    });
    let dots = h_flex().flex_wrap().gap_1().children(dots);
    let now = light(chosen.unwrap_or(COLORS[0]));
    let undo = reel::undo_button(&target, ui, at, cx);
    h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(dots)
        .child(color_picker::chip(
            For::Lights(target),
            now,
            ui,
            at,
            window,
            cx,
        ))
        .child(undo)
        .into_any_element()
}

/// `effects`: whether it has zones, for a keyboard that takes the effects.
fn asus(
    light: &Light,
    effects: Option<bool>,
    chosen: Option<u8>,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let levels = (0..ASUS_LEVELS)
        .zip(text::ASUS_LEVELS)
        .map(|(level, name)| (Some(level), name[at].into()))
        .collect();
    let this = cx.entity();
    let levels = segmented("lights-asus", levels, chosen, ui, cx, move |level, cx| {
        let Some(level) = level else { return };
        this.update(cx, |_, cx| {
            let log = format!("{}: {level}", text::light(Value::Brightness)[at]);
            let taken = Arc::new(AtomicBool::new(false));
            let done = taken.clone();
            let job = move || {
                key_lights::asus(level).map_err(|error| trouble(error, at))?;
                done.store(true, Ordering::Relaxed);
                Ok(())
            };
            let after = move |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
                if taken.load(Ordering::Relaxed) {
                    this.input.lights.asus = Some(level);
                }
                cx.notify();
            };
            in_background(job, None, log, after, cx);
        });
    });
    let whole = titled(light, text::LIGHTS_ASUS[at], &p);
    let levels = levels.into_any_element();
    let grid = tuners("lights-asus", cx).child(cell(Value::Brightness, "", levels, at, &p));
    let Some(zones) = effects else {
        return whole.child(grid);
    };
    let last = settings_store::settings(cx).asus_glow;
    let now = last.unwrap_or_default();
    let own = AsusEffect::LAPTOP.map(|effect| AsusGlow {
        effect,
        drawn: None,
        ..now
    });
    let drawn = (Drawn::ALL.into_iter())
        .filter(|drawn| zones || *drawn != Drawn::Zones)
        .map(|drawn| AsusGlow {
            drawn: Some(drawn),
            ..now
        });
    let name = |glow: AsusGlow| match glow.drawn {
        Some(drawn) => text::drawn(drawn)[at],
        None => text::asus_effect(glow.effect)[at],
    };
    let flashes = |glow: AsusGlow| match glow.drawn {
        Some(drawn) => drawn.flashes(),
        None => glow.effect == AsusEffect::Pulse,
    };
    let costs = |glow: AsusGlow| glow.drawn == Some(Drawn::Ambient);
    // Said before it is chosen: it starts at once.
    let note = |glow| match (flashes(glow), costs(glow)) {
        (true, _) => Some(text::FLASHES_NOTE[at].into()),
        (_, true) => Some(text::COSTS_NOTE[at].into()),
        _ => None,
    };
    let all = own.into_iter().chain(drawn);
    let choice = dropdown(
        "asus-effect",
        last.map_or(text::EFFECT_CHOOSE[at], name),
        all.map(|glow| (glow, name(glow).into(), note(glow)))
            .collect(),
        last,
        ui,
        cx,
        |_, to, _, cx| {
            glow(Lit::Laptop, to, None, cx);
        },
    );
    let words = match now.drawn {
        Some(drawn) => text::drawn_text(drawn)[at],
        None if last.is_none() => "",
        None => text::asus_effect_text(now.effect)[at],
    };
    whole
        .child(grid.children(effect_cells(Lit::Laptop, choice, words, ui, at, window, cx)))
        .children(flashes(now).then(|| attention(text::FLASHES[at], &p)))
        .children(costs(now).then(|| attention(text::AMBIENT_COSTS[at], &p)))
        .children(now.drawn.map(|_| body_text(text::DRAWN_BY_APP[at], &p)))
}

fn cell(value: Value, words: &'static str, side: AnyElement, at: usize, p: &Palette) -> AnyElement {
    named_cell(value, text::light(value)[at], words, side, p)
}

fn named_cell(
    value: Value,
    name: &'static str,
    words: &'static str,
    side: AnyElement,
    p: &Palette,
) -> AnyElement {
    let icon = match value {
        Value::Brightness => IconName::Sun,
        Value::Effect => IconName::Sparkles,
        Value::Speed => IconName::Gauge,
        Value::Color => IconName::Palette,
    };
    let side = Control::Below(h_flex().child(side).into_any_element());
    tuner(icon, name, words, side, None, p).into_any_element()
}

/// An ASUS keyboard sold by itself: every packet has the brightness too.
fn board(
    light: &Light,
    effects: &[AsusEffect],
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let last = settings_store::settings(cx).asus_board;
    let now = last.unwrap_or_default();
    let names = effects
        .iter()
        .map(|effect| (Some(*effect), text::asus_effect(*effect)[at].into()))
        .collect();
    let this = cx.entity();
    let chosen = last.map(|last| last.effect);
    let effect = segmented("board-effect", names, chosen, ui, cx, move |effect, cx| {
        let Some(effect) = effect else { return };
        this.update(cx, |_, cx| {
            glow(Lit::Board, AsusGlow { effect, ..now }, None, cx);
        });
    });
    let effect = effect.into_any_element();
    let effect = effect_cells(Lit::Board, effect, "", ui, at, window, cx);

    let whole = titled(light, text::LIGHTS_BOARD[at], &p);
    let grid = tuners("lights-board", cx);
    // The brightness goes with the effect: until one is chosen, changing it
    // would put out the one the keyboard has.
    let Some(now) = last else {
        return whole.child(grid.children(effect));
    };
    let levels = (0..ASUS_LEVELS)
        .zip(text::ASUS_LEVELS)
        .map(|(level, name)| (level, name[at].into()))
        .collect();
    let this = cx.entity();
    let levels = segmented(
        "lights-board",
        levels,
        now.level,
        ui,
        cx,
        move |level, cx| {
            this.update(cx, |_, cx| {
                glow(Lit::Board, AsusGlow { level, ..now }, None, cx);
            });
        },
    );
    let bright = cell(Value::Brightness, "", levels.into_any_element(), at, &p);
    whole.child(grid.child(bright).children(effect))
}

/// The effect, and its color and its speed when it has them.
fn effect_cells(
    which: Lit,
    effect: AnyElement,
    words: &'static str,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let p = ui.p;
    let (color_id, speed_id) = match which {
        Lit::Laptop => ("asus-effect", "asus-speed"),
        Lit::Board => ("board-effect", "board-speed"),
    };
    let last = which.last(&settings_store::settings(cx));
    let now = last.unwrap_or_default();
    let this = cx.entity();
    let (has_color, has_speed) = match now.drawn {
        Some(drawn) => (drawn.has_color(), false),
        None => (now.effect.has_color(), now.effect.has_speed()),
    };
    let speed = has_speed.then(|| {
        let names = AsusSpeed::ALL
            .into_iter()
            .zip(text::ASUS_SPEEDS)
            .map(|(speed, name)| (speed, name[at].into()))
            .collect();
        segmented(speed_id, names, now.speed, ui, cx, move |speed, cx| {
            this.update(cx, |_, cx| {
                glow(which, AsusGlow { speed, ..now }, None, cx);
            });
        })
    });
    let shade = has_color.then(|| {
        let pick = move |_: &mut AflaApp, to: u16, cx: &mut Context<AflaApp>| {
            color(which, to, cx);
        };
        let color = last.map(|last| last.color);
        colors(
            color_id,
            Target::Glow(which),
            color,
            pick,
            ui,
            at,
            window,
            cx,
        )
    });
    let gradient = now.drawn == Some(Drawn::Gradient);
    let end = gradient.then(|| {
        let pick = |_: &mut AflaApp, to: u16, cx: &mut Context<AflaApp>| {
            second(to, cx);
        };
        let chosen = Some(now.second);
        colors(
            "asus-end",
            Target::GlowEnd,
            chosen,
            pick,
            ui,
            at,
            window,
            cx,
        )
    });
    let [start, finish] = match gradient {
        true => text::GRADIENT_ENDS.map(|name| name[at]),
        false => [text::light(Value::Color)[at]; 2],
    };
    let speed = speed.map(|side| cell(Value::Speed, "", side.into_any_element(), at, &p));
    [
        Some(cell(Value::Effect, words, effect, at, &p)),
        shade.map(|side| named_cell(Value::Color, start, "", side, &p)),
        end.map(|side| named_cell(Value::Color, finish, "", side, &p)),
        speed,
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn via(
    light: &Light,
    channel: Channel,
    now: &BTreeMap<Value, u16>,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let mut grid = tuners("lights-via", cx);
    for (value, now) in now {
        let (value, now) = (*value, *now);
        let values: Option<Vec<u32>> = match value {
            Value::Brightness | Value::Speed => {
                // Not a step that would show the same number as the value in use.
                let steps = (0..=20).map(|step| step * MOST / 20);
                Some(steps.filter(|step| step.abs_diff(now.into()) > 2).collect())
            }
            Value::Effect => Some((0..=MOST_EFFECTS).collect()),
            Value::Color => None,
        };
        let target = Target::Light(light.id.clone(), value);
        let turned = values.map(|values| {
            let look = Look {
                name: text::light(value)[at],
                values,
                now: now.into(),
                exact: false,
                show: &|now| match value {
                    Value::Effect => now.to_string(),
                    _ => format!("{}%", (now * 100 + MOST / 2) / MOST),
                },
            };
            reel::render(target.clone(), look, ui, at, window, cx).into_any_element()
        });
        let side = turned.unwrap_or_else(|| {
            let of = light.id.clone();
            let pick = move |this: &mut AflaApp, to: u16, cx: &mut Context<AflaApp>| {
                set(this, &of, value, to, cx);
            };
            colors(&light.id, target, Some(now), pick, ui, at, window, cx)
        });
        let icon = match value {
            Value::Brightness => IconName::Sun,
            Value::Effect => IconName::Sparkles,
            Value::Speed => IconName::Gauge,
            Value::Color => IconName::Palette,
        };
        // Zero turns off the lights with colors, and no effect has a name.
        let words = match (value, channel) {
            (Value::Effect, _) => text::LIGHT_EFFECT_TEXT[at],
            _ => "",
        };
        let name = text::light(value)[at];
        grid = grid.child(tuner(icon, name, words, Control::Below(side), None, &p));
    }
    titled(light, text::LIGHTS_VIA[at], &p).child(grid)
}

/// Development builds only: keyboards that aren't there.
pub fn made_up(state: &mut InputState) {
    let light = |name: &str, id: &str, kind| Light {
        name: name.into(),
        id: id.into(),
        kind,
    };
    state.lights = Lights {
        asked: true,
        heard: true,
        list: vec![
            light(
                "Keychron K8 Pro",
                "3434-0280",
                Kind::Via(
                    Channel::RgbMatrix,
                    [
                        (Value::Brightness, 128),
                        (Value::Effect, 5),
                        (Value::Speed, 191),
                        (Value::Color, 0x55ff),
                    ]
                    .into(),
                ),
            ),
            light(
                "N-KEY Device",
                "0b05-19b6",
                Kind::Asus {
                    effects: true,
                    zones: true,
                },
            ),
            light(
                "ROG Azoth",
                "0b05-1a83",
                Kind::Board(&asus_boards::MODELS[0]),
            ),
        ],
        asus: Some(2),
    };
}
