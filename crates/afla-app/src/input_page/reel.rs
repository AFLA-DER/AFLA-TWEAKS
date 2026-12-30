//! One small control for every value with steps: a short slider, the number,
//! which turns with the mouse's wheel or can be typed, and the button that takes
//! back the last change of this value alone. The device hears only the value it
//! stops on.

use std::collections::BTreeMap;
use std::time::Instant;

use afla_core::key_colors::{Color, Kind};
use afla_core::key_inside::Inside;
use afla_core::key_lights::{AsusGlow, Value};
use afla_core::keyboard::Knob as Own;
use afla_core::keymap::Place;
use afla_core::linux::Limit;
use afla_core::magnetic::{Acts, Pair};
use afla_core::mouse::{Change, Dial};
use afla_core::mouse_profiles::Profiles;
use gpui_kit::component::input::{InputEvent, InputState as Field};

use super::lights::Lit;
use super::*;
use crate::app_measure::{self, Number};
use crate::hardware_page::colors::{self, Knob};
use crate::hardware_page::night;
use crate::linux_page::setup;
use crate::motion::{Motion, REEL_MS, REEL_SHIFT, ease_out_strong};

/// How long the wheel rests before the value is told.
const SETTLE: Duration = Duration::from_millis(350);
/// How often a busy device is tried again.
const AGAIN: Duration = Duration::from_millis(200);
/// A page that was moving a moment ago goes on moving: the pointer only
/// passed over the number.
const PASSING: Duration = Duration::from_millis(400);
/// A touchpad moves by pixels: this many are a step.
const PIXELS: f32 = 24.;
const MOST_BACK: usize = 50;
/// Changes of one number this close are one.
const TOGETHER: Duration = Duration::from_secs(1);

/// Which value a reel turns.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    Dpi,
    Dial(Dial),
    Windows(Setting),
    /// A keyboard's light, by the keyboard's id.
    Light(String, Value),
    /// The color of an ASUS keyboard.
    Glow(Lit),
    /// The other end of the gradient on an ASUS laptop.
    GlowEnd,
    /// A number of the chosen magnetic switches.
    Switch(magnetic::Part),
    /// What a keyboard keeps of itself.
    Inside(Inside),
    /// The same, for one with commands of its own.
    Own(Own),
    /// The color of the chosen keys.
    KeyColor,
    /// A profile's value, by its place; `None` is the DPI.
    Profile(usize, Option<Dial>),
    /// A number of the macro being made.
    Macro(Part),
    /// A number of Windows' color filter.
    Filter(Knob),
    /// A number of Windows' night light.
    Night(night::Knob),
    /// How much of the PC a distribution may use, or all of Linux.
    Linux(Option<String>, Limit),
    /// A number of the measurement made while an app is open.
    Measure(Number),
    /// How long a key stays down to be held.
    Hold,
}

/// A number of a macro; the ones of a step, by its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Times,
    Gap,
    /// Of one step, or of all the chosen ones; so are the next.
    Wait(Option<usize>),
    /// How long the button of a click stays down.
    Hold(Option<usize>),
    /// How long a click is held or a drag lasts.
    Lasts(Option<usize>),
    Notches(Option<usize>),
}

/// What became of a value told.
pub enum Told {
    /// Something else is being told: again in a moment.
    Busy,
    /// It shows when the device is read again.
    Sent,
    Done,
}

pub fn tell(app: &mut AflaApp, target: &Target, value: u32, cx: &mut Context<AflaApp>) -> Told {
    match target {
        Target::Dpi => device::set_dpi(app, value as u16, cx),
        Target::Dial(dial) => device::change(app, Change::Dial(*dial, value as u16), cx),
        Target::Windows(setting) => set(app, *setting, value, cx),
        Target::Light(id, light) => lights::set(app, id, *light, value as u16, cx),
        Target::Glow(which) => lights::color(*which, value as u16, cx),
        Target::GlowEnd => lights::second(value as u16, cx),
        Target::Switch(part) => magnetic::set(app, *part, value, cx),
        Target::Inside(which) => wired::set_inside(app, *which, value, cx),
        Target::Own(knob) => own_keys::set(app, *knob, value, cx),
        Target::KeyColor => key_colors::color(app, value as u16, cx),
        Target::Profile(place, dial) => {
            games::set(app, *place, *dial, Some(value as u16), cx);
            Told::Done
        }
        Target::Macro(part) => {
            macros::set(app, *part, value, cx);
            Told::Done
        }
        Target::Filter(knob) => {
            colors::set_knob(app, *knob, value, cx);
            Told::Done
        }
        Target::Night(knob) => {
            night::set_knob(app, *knob, value, cx);
            Told::Done
        }
        Target::Measure(number) => {
            app_measure::set(app, *number, value, false, cx);
            Told::Done
        }
        Target::Hold => {
            keys::set_hold(app, value, cx);
            Told::Done
        }
        Target::Linux(name, limit) => {
            setup::set_limit(app, name.as_deref(), *limit, value, cx);
            Told::Done
        }
    }
}

struct Reel {
    values: Vec<u32>,
    slider: Entity<SliderState>,
    _moved: Subscription,
    /// What the device has.
    now: u32,
    /// Chosen by hand; not told yet, or not read back.
    chosen: Option<u32>,
    told: bool,
    /// The last turn went up.
    up: bool,
    /// Tells a choice from the ones before it; 0 before the first.
    turn: u32,
    /// What a touchpad moved toward the next step.
    rest: f32,
}

impl Reel {
    fn shown(&self) -> u32 {
        self.chosen.unwrap_or(self.now)
    }

    fn next(&self, up: bool) -> Option<u32> {
        let shown = self.shown();
        if up {
            self.values.iter().copied().find(|value| *value > shown)
        } else {
            (self.values.iter().rev().copied()).find(|value| *value < shown)
        }
    }

    /// Where the shown value stands on the slider.
    fn place(&self) -> f32 {
        let shown = self.shown();
        self.values.partition_point(|value| *value < shown) as f32
    }
}

/// What the last changes were, to go back.
#[derive(Clone)]
pub enum Back {
    Mouse(Change),
    Windows(Setting, u32),
    Light(String, Value, u16),
    Glow(Lit, AsusGlow),
    /// What it is about, the keys and the pairs as they were.
    Switches(String, Vec<(Place, Acts)>, Option<Vec<Pair>>),
    /// Keys inside a keyboard and what they meant.
    Wired(Vec<wired::Coded>),
    Inside(Inside, u32),
    Own(Own, u32),
    /// What the colors of the keys do, and the colors.
    Colors(Kind, Vec<Color>),
    Profile(usize, Option<Dial>, Option<u16>),
    Profiles(Profiles),
    Number(Part, u32),
    /// The macro being made, as it was.
    Draft(Macro),
    Macros(Macros),
    Remaps(afla_core::remap::Remaps),
    Filter(Knob, u32),
    Night(night::Knob, u32),
    Linux(Option<String>, Limit, Option<u32>),
    Measure(Number, u32),
}

struct Step {
    what: String,
    /// The control that takes it back; without one, the button at the top does.
    target: Option<Target>,
    /// The page it was made on: the button at the top is only there.
    page: Option<Page>,
    before: Back,
    at: Instant,
}

#[derive(Default)]
struct Reels {
    all: BTreeMap<Target, Reel>,
    /// The number being typed.
    typing: Option<(Target, Entity<Field>, Subscription)>,
    back: Vec<Step>,
    /// The page with the button at the top that is open.
    page: Option<Page>,
}

impl Global for Reels {}

/// The page that shows now.
pub fn on(page: Page, cx: &mut App) {
    cx.default_global::<Reels>().page = Some(page);
}

/// The devices were read again: what they say is what shows.
pub fn settled(cx: &mut App) {
    for reel in cx.default_global::<Reels>().all.values_mut() {
        if std::mem::take(&mut reel.told) {
            reel.chosen = None;
        }
    }
}

/// Another page or another device: nothing is half typed or half chosen.
pub fn forget(cx: &mut App) {
    let reels = cx.default_global::<Reels>();
    reels.all.clear();
    reels.typing = None;
}

/// These places mean something else now: their half chosen values and their
/// last changes go.
pub fn forget_if(cx: &mut App, gone: impl Fn(&Target) -> bool) {
    let reels = cx.default_global::<Reels>();
    reels.all.retain(|target, _| !gone(target));
    (reels.back).retain(|one| !one.target.as_ref().is_some_and(&gone));
}

/// Another set of values of the magnetic switches is in use.
pub fn forget_switches(cx: &mut App) {
    forget_if(cx, |target| matches!(target, Target::Switch(_)));
    let back = &mut cx.default_global::<Reels>().back;
    back.retain(|one| !matches!(one.before, Back::Switches(..)));
}

/// The macro being made is saved or left: its changes can't be taken back.
pub fn forget_draft(cx: &mut App) {
    forget_if(cx, |target| matches!(target, Target::Macro(_)));
    let back = &mut cx.default_global::<Reels>().back;
    back.retain(|one| !matches!(one.before, Back::Draft(_)));
}

/// Before a change: `what` it is about, the control it was made with and what
/// is there now.
pub fn remember(what: impl Into<String>, target: Option<Target>, before: Back, cx: &mut App) {
    let reels = cx.default_global::<Reels>();
    let (back, page) = (&mut reels.back, reels.page);
    // The numbers of a macro change at every step of the wheel: together they
    // are one change.
    if let (Some(last), Back::Number(..) | Back::Draft(_)) = (back.last_mut(), &before)
        && target.is_some()
        && last.target == target
        && last.at.elapsed() < TOGETHER
    {
        last.at = Instant::now();
        return;
    }
    if back.len() == MOST_BACK {
        back.remove(0);
    }
    back.push(Step {
        what: what.into(),
        target,
        page,
        before,
        at: Instant::now(),
    });
}

fn last_of(target: Option<&Target>, cx: &App) -> Option<usize> {
    let reels = cx.try_global::<Reels>()?;
    let here = |one: &Step| target.is_some() || one.page == reels.page;
    (reels.back.iter()).rposition(|one| one.target.as_ref() == target && here(one))
}

fn go_back(app: &mut AflaApp, target: Option<&Target>, cx: &mut Context<AflaApp>) {
    let Some(place) = last_of(target, cx) else {
        return;
    };
    let back = &mut cx.default_global::<Reels>().back;
    let one = back.remove(place);
    let left = back.len();
    let told = match one.before.clone() {
        Back::Mouse(change) => device::change(app, change, cx),
        Back::Windows(setting, value) => set(app, setting, value, cx),
        Back::Light(id, light, value) => lights::set(app, &id, light, value, cx),
        Back::Glow(which, glow) => lights::glow(which, glow, None, cx),
        Back::Switches(what, keys, pairs) => magnetic::put(app, &what, keys, pairs, None, cx),
        Back::Wired(keys) => wired::put(app, keys, cx),
        Back::Inside(which, value) => wired::set_inside(app, which, value, cx),
        Back::Own(knob, value) => own_keys::set(app, knob, value, cx),
        Back::Colors(kind, colors) => key_colors::put(app, kind, colors, None, cx),
        Back::Profile(place, dial, value) => {
            games::set(app, place, dial, value, cx);
            Told::Done
        }
        Back::Profiles(all) => {
            games::put(app, all, cx);
            Told::Done
        }
        Back::Number(part, value) => {
            macros::set(app, part, value, cx);
            Told::Done
        }
        Back::Draft(one) => {
            macros::put_draft(app, one, cx);
            Told::Done
        }
        Back::Macros(all) => {
            macros::put(app, all, cx);
            Told::Done
        }
        Back::Remaps(all) => {
            keys::put(app, all, cx);
            Told::Done
        }
        Back::Filter(knob, value) => {
            colors::set_knob(app, knob, value, cx);
            Told::Done
        }
        Back::Night(knob, value) => {
            night::set_knob(app, knob, value, cx);
            Told::Done
        }
        Back::Measure(number, value) => {
            app_measure::set(app, number, value, true, cx);
            Told::Done
        }
        Back::Linux(name, limit, value) => {
            setup::put_limit(app, name.as_deref(), limit, value, cx);
            Told::Done
        }
    };
    // Going back is not a change to go back from.
    let reels = cx.default_global::<Reels>();
    reels.back.truncate(left);
    if matches!(told, Told::Busy) {
        reels.back.insert(place.min(left), one);
    } else if let Some(reel) = target.and_then(|target| reels.all.get_mut(target)) {
        // What was half chosen goes too.
        reel.chosen = None;
        reel.turn += 1;
    }
    cx.notify();
}

/// The number a reel shows now, also while it turns.
pub fn shown(target: &Target, cx: &App) -> Option<u32> {
    let reel = cx.try_global::<Reels>()?.all.get(target)?;
    Some(reel.shown())
}

/// The button that takes back the last change without a control of its own,
/// while there is one.
pub fn back_button(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    let place = last_of(None, cx)?;
    let what = &cx.global::<Reels>().back[place].what;
    let label = text::UNDO_LAST[at].replace("{what}", what);
    Some(small_button(
        "input-undo",
        label,
        Some(IconName::Undo2),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| go_back(this, None, cx)),
        ui,
        cx,
    ))
}

/// The small button that takes back the last change of one value. Its place
/// stays when there is nothing to take back.
pub fn undo_button(target: &Target, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let has = last_of(Some(target), cx).is_some();
    let of = target.clone();
    let click = has.then(|| -> ClickHandler {
        Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| go_back(this, Some(&of), cx)))
    });
    icon_button(
        format!("undo-{target:?}"),
        IconName::Undo2,
        text::UNDO_ONE[at],
        30.,
        ui.p.surface,
        click,
        ui,
        cx,
    )
}

/// A value was chosen: it shows at once and is told when the choice rests.
fn choose(target: &Target, value: u32, at_once: bool, cx: &mut Context<AflaApp>) {
    let Some(reel) = cx.default_global::<Reels>().all.get_mut(target) else {
        return;
    };
    let shown = reel.shown();
    if value != shown {
        reel.up = value > shown;
    }
    reel.chosen = Some(value);
    reel.told = false;
    reel.turn += 1;
    let (turn, target) = (reel.turn, target.clone());
    cx.notify();
    cx.spawn(async move |this, cx| {
        if !at_once && !matches!(target, Target::Macro(_)) {
            cx.background_executor().timer(SETTLE).await;
        }
        loop {
            let again = this.update(cx, |this, cx| {
                let reels = cx.default_global::<Reels>();
                if reels.all.get(&target).is_none_or(|reel| reel.turn != turn) {
                    return false;
                }
                let told = tell(this, &target, value, cx);
                if let Some(reel) = cx.default_global::<Reels>().all.get_mut(&target) {
                    match told {
                        Told::Busy => return true,
                        Told::Sent => reel.told = true,
                        Told::Done => reel.chosen = None,
                    }
                }
                cx.notify();
                false
            });
            if !again.unwrap_or(false) {
                break;
            }
            cx.background_executor().timer(AGAIN).await;
        }
    })
    .detach();
}

/// The thumb goes to a value, or what moves it in its place: told when it is
/// let go.
pub fn slide(target: &Target, value: u32, let_go: bool, cx: &mut Context<AflaApp>) {
    if let_go {
        return choose(target, value, true, cx);
    }
    // Only shown while it moves; a choice at rest waits for it.
    if let Some(reel) = cx.default_global::<Reels>().all.get_mut(target) {
        reel.up = value > reel.shown();
        reel.chosen = Some(value);
        reel.told = false;
        reel.turn += 1;
        cx.notify();
    }
}

/// Moved and put back where it was: nothing to tell.
pub fn let_be(target: &Target, cx: &mut Context<AflaApp>) {
    if let Some(reel) = cx.default_global::<Reels>().all.get_mut(target) {
        reel.chosen = None;
        reel.turn += 1;
        cx.notify();
    }
}

/// Turns one step; true when there was one.
fn turn(target: &Target, up: bool, window: &mut Window, cx: &mut Context<AflaApp>) -> bool {
    let reel = cx.default_global::<Reels>().all.get(target);
    let Some(next) = reel.and_then(|reel| reel.next(up)) else {
        return false;
    };
    choose(target, next, false, cx);
    align(target, window, cx);
    true
}

/// Puts the slider where the number is.
fn align(target: &Target, window: &mut Window, cx: &mut App) {
    let Some(reel) = cx.default_global::<Reels>().all.get(target) else {
        return;
    };
    let (slider, place) = (reel.slider.clone(), reel.place());
    if slider.read(cx).value().end() != place {
        slider.update(cx, |slider, cx| slider.set_value(place, window, cx));
    }
}

fn new_reel(target: &Target, values: Vec<u32>, now: u32, cx: &mut Context<AflaApp>) -> Reel {
    let last = values.len().saturating_sub(1).max(1) as f32;
    let place = values.partition_point(|value| *value < now) as f32;
    let slider = cx.new(|_| {
        SliderState::new()
            .min(0.)
            .max(last)
            .step(1.)
            .default_value(place)
    });
    let of = target.clone();
    let moved = cx.subscribe(&slider, move |_, _, event: &SliderEvent, cx| {
        let (place, let_go) = match event {
            SliderEvent::Change(place) => (place.end(), false),
            SliderEvent::Release(place) => (place.end(), true),
        };
        let reel = cx.default_global::<Reels>().all.get(&of);
        let value = reel.and_then(|reel| reel.values.get(place.round() as usize).copied());
        if let Some(value) = value {
            slide(&of, value, let_go, cx);
        }
    });
    Reel {
        values,
        slider,
        _moved: moved,
        now,
        chosen: None,
        told: false,
        up: true,
        turn: 0,
        rest: 0.,
    }
}

/// Opens the field over the number.
fn type_it(target: &Target, window: &mut Window, cx: &mut Context<AflaApp>) {
    let Some(reel) = cx.default_global::<Reels>().all.get(target) else {
        return;
    };
    let shown = reel.shown().to_string();
    let field = cx.new(|cx| Field::new(window, cx).default_value(shown));
    let of = target.clone();
    let typed = cx.subscribe(
        &field,
        move |_, field, event: &InputEvent, cx| match event {
            InputEvent::PressEnter { .. } => {
                let typed = field.read(cx).value().trim().parse::<u32>().ok();
                let reels = cx.default_global::<Reels>();
                reels.typing = None;
                let ends = (reels.all.get(&of))
                    .and_then(|reel| Some((*reel.values.first()?, *reel.values.last()?)));
                if let (Some(typed), Some((least, most))) = (typed, ends) {
                    choose(&of, typed.clamp(least, most), true, cx);
                }
                cx.notify();
            }
            InputEvent::Blur => {
                cx.default_global::<Reels>().typing = None;
                cx.notify();
            }
            _ => {}
        },
    );
    field.update(cx, |field, cx| field.focus(window, cx));
    cx.default_global::<Reels>().typing = Some((target.clone(), field, typed));
    cx.notify();
}

/// A setting of a dialog or a card: its icon, its name, a few words when it
/// needs them and its control, under a line.
pub fn row(
    icon: IconName,
    name: &'static str,
    note: impl Into<SharedString>,
    control: impl IntoElement,
    p: &Palette,
) -> Div {
    let note: SharedString = note.into();
    h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .pt_3()
        .border_t_1()
        .border_color(p.border)
        .child(Icon::new(icon).size(size_px(17.)).text_color(p.accent))
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(220.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                .when(!note.is_empty(), |words| {
                    words.child(div().text_xs().text_color(p.muted).child(note))
                }),
        )
        .child(control)
}

/// What a reel shows.
pub struct Look<'a> {
    pub name: &'static str,
    /// In order; the value in use is added when it is not one of them.
    pub values: Vec<u32>,
    pub now: u32,
    /// Any number between the ends can also be typed.
    pub exact: bool,
    pub show: &'a dyn Fn(u32) -> String,
}

pub fn render(
    target: Target,
    look: Look,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let Look {
        name,
        mut values,
        now,
        exact,
        show,
    } = look;
    if let Err(place) = values.binary_search(&now) {
        values.insert(place, now);
    }
    let reels = cx.default_global::<Reels>();
    match reels.all.get_mut(&target) {
        Some(reel) if reel.values == values => {
            if reel.now != now {
                reel.now = now;
                if std::mem::take(&mut reel.told) {
                    reel.chosen = None;
                }
            }
        }
        // A value typed or read makes a new row of values: what was chosen
        // before it goes with the old one.
        _ => {
            let reel = new_reel(&target, values, now, cx);
            cx.default_global::<Reels>()
                .all
                .insert(target.clone(), reel);
        }
    }
    align(&target, window, cx);
    let reels = cx.global::<Reels>();
    let typing = (reels.typing.as_ref())
        .filter(|(of, ..)| *of == target)
        .map(|(_, field, _)| field.clone());
    let Some(reel) = reels.all.get(&target) else {
        return div();
    };
    let (shown, up, turned) = (reel.shown(), reel.up, reel.turn);
    let waits = reel.chosen.is_some_and(|chosen| chosen != reel.now);
    let slider = reel.slider.clone();
    let id = format!("reel-{target:?}");
    let m = Motion::of(cx);
    let number = div()
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .when(waits, |number| number.text_color(p.accent_text))
        .child(show(shown));
    // It comes from the side the wheel turned; still the first time.
    let number = if m.off() || turned == 0 {
        number.into_any_element()
    } else {
        let from = match (m.full(), up) {
            (false, _) => 0.,
            (true, true) => -REEL_SHIFT,
            (true, false) => REEL_SHIFT,
        };
        number
            .relative()
            .with_animation(
                SharedString::from(format!("{id}-{shown}")),
                Animation::new(m.pick(REEL_MS)).with_easing(ease_out_strong),
                move |number, t| number.opacity(0.3 + 0.7 * t).top(px(from * (1. - t))),
            )
            .into_any_element()
    };
    let typed = typing.is_some();
    let of = target.clone();
    let turned = target.clone();
    let number = div()
        .id(SharedString::from(id))
        .flex_shrink_0()
        .w(size_px(96.))
        .h(size_px(32.))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(if waits { p.accent } else { p.border })
        .hover(|number| number.border_color(p.accent.opacity(0.6)))
        .on_scroll(cx.listener(move |_, event: &ScrollEvent, window, cx| {
            if crate::smooth_scroll::moved_within(PASSING, cx) {
                return;
            }
            // The page stays still, also at the ends.
            cx.stop_propagation();
            let steps = match event.delta {
                ScrollDelta::Lines(lines) => lines.y.signum(),
                ScrollDelta::Pixels(pixels) => {
                    let Some(reel) = cx.default_global::<Reels>().all.get_mut(&turned) else {
                        return;
                    };
                    reel.rest += f32::from(pixels.y) / PIXELS;
                    let whole = reel.rest.trunc();
                    reel.rest -= whole;
                    whole
                }
            };
            for _ in 0..steps.abs() as usize {
                turn(&turned, steps > 0., window, cx);
            }
        }))
        .child(match typing {
            Some(field) => gpui_kit::component::input::Input::new(&field)
                .appearance(false)
                .w_full()
                .text_center()
                .into_any_element(),
            None => number,
        })
        .when(exact && !typed, |number| {
            number
                .role(Role::Button)
                .aria_label(format!("{name}: {}", text::TYPE_IT[at]))
                .cursor_text()
                .on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
                    type_it(&of, window, cx);
                }))
        });
    h_flex()
        .flex_shrink_0()
        .gap_3()
        .items_center()
        .child(
            div()
                .w(size_px(170.))
                .child(at_base_size(Slider::new(&slider).accessibility_label(name))),
        )
        .child(number)
        .child(undo_button(&target, ui, at, cx))
}
