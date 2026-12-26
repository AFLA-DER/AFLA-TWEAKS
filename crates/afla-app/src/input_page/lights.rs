//! The keyboard's lights and its switches: what can be changed from here, and
//! what each kind of switch is about.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use afla_core::board::Switches;
use afla_core::key_lights::{ASUS_LEVELS, Channel, Value};
use afla_system::hid::Trouble;
use afla_system::key_lights::{self, Kind, Light};

use super::reel::{self, Back, Look, Target, Told};
use super::*;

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

#[derive(Default)]
pub struct Lights {
    pub asked: bool,
    list: Vec<Light>,
    /// The ASUS level chosen since the app opened: the keyboard never says it.
    asus: Option<u8>,
}

fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.lights.asked = true;
    let task = (cx.background_executor()).spawn(async { key_lights::lights() });
    cx.spawn(async move |this, cx| {
        let list = task.await;
        let _ = this.update(cx, |this, cx| {
            this.input.lights.list = list;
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
    reel::remember(text::light(value)[at], undo, cx);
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

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    if !app.input.lights.asked {
        read(app, cx);
    }
    let switches = settings_store::settings(cx).board.switches;
    let kinds = [Switches::Mechanical, Switches::Magnetic, Switches::Other]
        .into_iter()
        .zip(text::SWITCH_KINDS.map(|name| name[at].into()))
        .collect();
    let kinds = segmented("input-switches", kinds, switches, ui, cx, |kind, cx| {
        settings_store::save_view(cx, |s| s.board.switches = kind);
    });
    let words = text::SWITCH_WORDS[switches as usize];
    let switches = card(&p)
        .child(headline(
            IconName::Keyboard,
            text::SWITCHES[at],
            text::SWITCHES_TEXT[at],
            &p,
        ))
        .child(h_flex().child(kinds))
        .children(words.iter().map(|(name, words)| {
            v_flex()
                .gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(name[at]))
                .child(body_text(words[at], &p))
        }));
    let lights = &app.input.lights;
    let mut shown = card(&p).gap_5().child(headline(
        IconName::Lightbulb,
        text::LIGHTS[at],
        if lights.list.is_empty() {
            text::LIGHTS_NONE[at]
        } else {
            text::LIGHTS_TEXT[at]
        },
        &p,
    ));
    for light in &lights.list {
        let one = match &light.kind {
            Kind::Via(channel, now) => via(light, *channel, now, ui, at, window, cx),
            Kind::Asus => asus(light, lights.asus, ui, at, cx),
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
    v_flex().gap_4().child(shown).child(switches)
}

fn titled(light: &Light, words: &'static str, p: &Palette) -> Div {
    v_flex()
        .gap_3()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(light.name.clone()),
        )
        .child(body_text(words, p))
}

fn asus(light: &Light, chosen: Option<u8>, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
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
    titled(light, text::LIGHTS_ASUS[at], &ui.p).child(setting_row(
        IconName::Sun,
        text::light(Value::Brightness)[at],
        "",
        levels.into_any_element(),
        &ui.p,
    ))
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
    let mut whole = titled(light, text::LIGHTS_VIA[at], &p).gap_5();
    for (value, now) in now {
        let (value, now) = (*value, *now);
        let id = |place: usize| format!("lights-{}-{}-{place}", light.id, value.key());
        let values: Option<Vec<u32>> = match value {
            Value::Brightness | Value::Speed => {
                // Not a step that would show the same number as the value in use.
                let steps = (0..=20).map(|step| step * MOST / 20);
                Some(steps.filter(|step| step.abs_diff(now.into()) > 2).collect())
            }
            Value::Effect => Some((0..=MOST_EFFECTS).collect()),
            Value::Color => None,
        };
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
            let target = Target::Light(light.id.clone(), value);
            reel::render(target, look, ui, at, window, cx)
        });
        let side = match value {
            Value::Brightness | Value::Speed | Value::Effect => div().into_any_element(),
            Value::Color => h_flex()
                .flex_wrap()
                .gap_3()
                .children(COLORS.into_iter().enumerate().map(|(place, color)| {
                    let of = light.id.clone();
                    let [hue, saturation] = color.to_be_bytes().map(|one| f32::from(one) / 255.);
                    div()
                        .id(SharedString::from(id(place)))
                        .role(Role::Button)
                        .aria_label(text::COLOR_NAMES[place][at])
                        .size(size_px(26.))
                        .rounded_full()
                        .border_2()
                        .border_color(if color == now {
                            p.accent
                        } else {
                            p.border_strong
                        })
                        .bg(hsla(hue, saturation, 1. - saturation / 2., 1.))
                        .cursor_pointer()
                        .hover(|dot| dot.border_color(p.accent))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            set(this, &of, value, color, cx);
                        }))
                }))
                .into_any_element(),
        };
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
        let row = setting_row(icon, text::light(value)[at], words, side, &p);
        whole = whole.child(row.children(turned));
    }
    whole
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
            light("N-KEY Device", "0b05-19b6", Kind::Asus),
        ],
        asus: Some(2),
    };
}
