//! What a keyboard with commands of its own lets change of itself: its lights
//! in their part of the page, the rest below the keys.

use afla_core::key_lights::{color_of_rgb, full_rgb};
use afla_core::keyboard::{Knob, Setting as Now, State};
use afla_system::hid::Trouble;
use afla_system::keyboard_device;

use super::reel::{self, Back, Look, Target, Told};
use super::*;

/// The values among the originals.
pub const PREFIX: &str = "own-keyboard/";

#[derive(Default)]
pub struct Own {
    pub asked: bool,
    /// The answer came, whatever it was.
    pub heard: bool,
    state: Option<State>,
    /// A change is on its way.
    busy: bool,
}

impl Own {
    pub fn is_there(&self) -> bool {
        self.state.is_some()
    }
}

/// Reads the keyboard the first time the page needs it.
pub fn follow(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if !app.input.own.asked {
        read(app, cx);
    }
}

fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.own.asked = true;
    let task = (cx.background_executor()).spawn(async { keyboard_device::read().ok() });
    cx.spawn(async move |this, cx| {
        let state = task.await;
        let _ = this.update(cx, |this, cx| {
            let own = &mut this.input.own;
            own.state = state;
            own.heard = true;
            own.busy = false;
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

/// A keyboard's name as a part of a key of the originals.
fn id(name: &str) -> String {
    name.replace('/', "-")
}

pub fn set(app: &mut AflaApp, knob: Knob, value: u32, cx: &mut Context<AflaApp>) -> Told {
    let at = crate::i18n::at(cx);
    let own = &mut app.input.own;
    let Some((state, before)) =
        (own.state.as_ref()).and_then(|state| Some((state, state.knobs.get(&knob)?.now)))
    else {
        return Told::Done;
    };
    if own.busy {
        return Told::Busy;
    }
    if before == value {
        return Told::Done;
    }
    let keyboard = state.name.clone();
    own.busy = true;
    let name = text::knob(knob)[at];
    // A switch has no button of its own to go back.
    let target = (!knob.is_switch()).then_some(Target::Own(knob));
    reel::remember(name, target, Back::Own(knob, before), cx);
    let key = format!("{PREFIX}{}/{}", id(&keyboard), knob.key());
    let number = |value| Some(Original::Number(value));
    let job = move || {
        change_with_original(&key, number(before), number(value), || {
            keyboard_device::change(&keyboard, knob, value).map_err(|error| trouble(error, at))
        })
    };
    in_background(job, None, format!("{name}: {before} → {value}"), read, cx);
    Told::Sent
}

/// Puts back one value, by its key in the originals.
pub fn undo(key: &str, at: usize) -> Result<(), String> {
    let originals = settings_store::originals();
    let parts = key
        .strip_prefix(PREFIX)
        .and_then(|rest| rest.split_once('/'));
    let (Some((of, knob)), Some(Some(Original::Number(to)))) = (parts, originals.get(key)) else {
        return Err("no original".into());
    };
    let knob = Knob::from_key(knob).ok_or("no such value")?;
    let keyboard = keyboard_device::read().map_err(|error| trouble(error, at))?;
    if id(&keyboard.name) != of {
        return Err(trouble(Trouble::Asleep, at));
    }
    keyboard_device::change(&keyboard.name, knob, *to).map_err(|error| trouble(error, at))?;
    settings_store::edit_originals(|all| all.forget(key))
}

/// What a changed value is called, from its key without `PREFIX`.
pub fn change_title(rest: &str, at: usize) -> String {
    let knob = (rest.rsplit('/').next()).and_then(Knob::from_key);
    knob.map_or(rest, |knob| text::knob(knob)[at]).into()
}

fn show(state: &State, knob: Knob, value: u32, at: usize) -> String {
    match knob {
        Knob::Brightness | Knob::Speed => format!("{value}%"),
        Knob::Effect => {
            let name = state.effects.get(value as usize).copied();
            name.map_or_else(|| value.to_string(), |name| text::effect(name)[at].into())
        }
        Knob::Rate => format!("{value} Hz"),
        Knob::Debounce if value == 0 => text::OFF[at].into(),
        Knob::Debounce => format!("{value} ms"),
        Knob::Sleep if value == 0 => text::NEVER[at].into(),
        Knob::Sleep => device::lasts(value),
        Knob::Depth | Knob::Press | Knob::Release => {
            let depth = format!("{}.{:02} mm", value / 100, value % 100);
            if at == 0 {
                depth.replace('.', ",")
            } else {
                depth
            }
        }
        Knob::Color | Knob::NoWindowsKey | Knob::RapidTrigger => value.to_string(),
    }
}

/// The lights, or everything else.
pub fn render(
    app: &mut AflaApp,
    lights: bool,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    follow(app, cx);
    let p = ui.p;
    let state = app.input.own.state.clone()?;
    let mut knobs = state.knobs.iter();
    knobs.clone().find(|(knob, _)| knob.is_light() == lights)?;
    let mut grid = tuners(if lights { "own-lights" } else { "own-inside" }, cx);
    for (knob, now) in knobs.by_ref().filter(|(knob, _)| knob.is_light() == lights) {
        grid = grid.child(cell(&state, *knob, now, ui, at, window, cx));
    }
    let head = headline(
        IconName::SlidersHorizontal,
        text::INSIDE_TITLE[at].replace("{name}", &state.name),
        text::INSIDE_TEXT[at],
        &p,
    );
    Some(card(&p).gap_5().child(head).child(grid).into_any_element())
}

fn cell(
    state: &State,
    knob: Knob,
    setting: &Now,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let name = text::knob(knob)[at];
    let now = setting.now;
    let icon = match knob {
        Knob::Brightness => IconName::Sun,
        Knob::Effect => IconName::Sparkles,
        Knob::Speed | Knob::Rate => IconName::Gauge,
        Knob::Color => IconName::Palette,
        Knob::Debounce => IconName::Timer,
        Knob::Sleep => IconName::Moon,
        Knob::NoWindowsKey => IconName::Keyboard,
        Knob::Depth | Knob::Press => IconName::ArrowDownToLine,
        Knob::RapidTrigger => IconName::Zap,
        Knob::Release => IconName::ArrowUp,
    };
    let control = if knob.is_switch() {
        let turn = move |this: &mut AflaApp, _: &mut Window, cx: &mut Context<AflaApp>| {
            set(this, knob, u32::from(now == 0), cx);
        };
        let id = if knob == Knob::RapidTrigger {
            "own-rapid"
        } else {
            "own-no-win"
        };
        Control::Beside(switch(id, now != 0, turn, ui, cx))
    } else if knob == Knob::Color {
        let pick = move |this: &mut AflaApp, to: u16, cx: &mut Context<AflaApp>| {
            set(this, knob, full_rgb(to), cx);
        };
        let chosen = Some(color_of_rgb(now));
        let target = Target::Own(knob);
        let colors = lights::colors("own", target, chosen, pick, ui, at, window, cx);
        Control::Below(colors)
    } else {
        let look = Look {
            name,
            values: setting.choices.clone(),
            now,
            exact: false,
            show: &|value| show(state, knob, value, at),
        };
        let turned = reel::render(Target::Own(knob), look, ui, at, window, cx);
        Control::Below(turned.into_any_element())
    };
    tuner(icon, name, text::knob_text(knob)[at], control, None, &p).into_any_element()
}

/// Development builds only: a keyboard that isn't there.
pub fn made_up(state: &mut InputState) {
    let knob = |knob, now, choices: Vec<u32>| (knob, Now { now, choices });
    let percent = || (0..=4).map(|step| step * 25).collect();
    let depths = || (1..=40).map(|step| step * 10).collect();
    state.own = Own {
        asked: true,
        heard: true,
        busy: false,
        state: Some(State {
            name: "Wooting 60HE".into(),
            battery: None,
            knobs: [
                knob(Knob::Brightness, 75, percent()),
                knob(Knob::Effect, 1, vec![0, 1, 2]),
                knob(Knob::Speed, 50, percent()),
                knob(Knob::Color, 0x00ff00, Vec::new()),
                knob(Knob::Rate, 8000, vec![1000, 2000, 4000, 8000]),
                knob(Knob::Sleep, 300, vec![0, 60, 300, 600]),
                knob(Knob::NoWindowsKey, 0, vec![0, 1]),
                knob(Knob::Depth, 120, depths()),
                knob(Knob::RapidTrigger, 1, vec![0, 1]),
                knob(Knob::Press, 10, depths()),
                knob(Knob::Release, 20, depths()),
            ]
            .into(),
            effects: vec!["Static", "Breathing", "Wave"],
        }),
    };
}
