//! The keyboard with magnetic switches: how deep each key acts and what else it
//! does, one by one or many together.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use afla_core::keymap::{Means, plain};
use afla_core::magnetic::{
    Act, Acts, Extra, LEAST, MOST, Mode, PAD_BUTTONS, POINTS, PRESSED, PadMode, Pair, Place, Setup,
    Steps, Switch, TRAVEL, Wins,
};
use afla_core::remap::Does;
use afla_system::magnetic::{self as keys_of, Keyboard};

use super::board::Skin;
use super::device::{millimeters, tenths};
use super::keys::Of;
use super::reel::{self, Back, Look, Target, Told};
use super::wired::trouble;
use super::*;

/// The saved values among the originals.
pub const PREFIX: &str = "magnetic/";
/// How the keyboard works as a game controller, among them.
const PAD: &str = "pad";
/// The keys that move in games: W, A, S and D by their places.
const MOVES: [Key; 4] = [0x11, 0x1e, 0x1f, 0x20];

/// A number of a switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Depth,
    Press,
    Release,
    /// One of the points of a key that presses others on its way.
    Point(usize),
}

impl Part {
    fn of(self, acts: Acts) -> u8 {
        match (self, acts.extra) {
            (Part::Depth, _) => acts.switch.depth,
            (Part::Press, _) => acts.switch.press,
            (Part::Release, _) => acts.switch.release,
            (Part::Point(point), Extra::Steps(steps)) => steps.depths[point],
            (Part::Point(_), _) => LEAST,
        }
    }

    fn put(self, acts: &mut Acts, value: u8) {
        match (self, &mut acts.extra) {
            (Part::Depth, _) => acts.switch.depth = value,
            (Part::Press, _) => acts.switch.press = value,
            (Part::Release, _) => acts.switch.release = value,
            (Part::Point(point), Extra::Steps(steps)) => steps.move_point(point, value),
            (Part::Point(_), _) => {}
        }
    }
}

#[derive(Default)]
pub struct Magnetic {
    pub asked: bool,
    /// The answer came, whatever it was.
    pub heard: bool,
    now: Option<Keyboard>,
    /// Which key of the drawing each place is.
    seats: BTreeMap<Place, Key>,
    /// What each set of values was when it was first read or last saved.
    saved: BTreeMap<u8, Setup>,
    chosen: BTreeSet<Place>,
    /// The key of the drawing goes up and down with the mouse.
    pub drag: Option<switch_drawing::Drag>,
    /// Where that drawing is.
    pub area: Rc<Cell<Bounds<Pixels>>>,
    /// A change is on its way.
    busy: bool,
}

fn values(keyboard: &Keyboard) -> Setup {
    Setup {
        keys: keyboard.keys.clone(),
        pairs: keyboard.pairs.clone(),
    }
}

impl Magnetic {
    /// There is a keyboard this app can set.
    pub fn is_there(&self) -> bool {
        self.now.is_some()
    }

    /// The keys being changed.
    fn those(&self) -> impl Iterator<Item = &(Place, Acts)> {
        (self.now.iter())
            .flat_map(|keyboard| &keyboard.keys)
            .filter(|(place, _)| self.chosen.contains(place))
    }

    fn took(&mut self, now: Option<Keyboard>, seats: BTreeMap<Place, Key>) {
        self.busy = false;
        self.heard = true;
        self.seats = seats;
        if let Some(keyboard) = &now {
            let first = || values(keyboard);
            self.saved.entry(keyboard.profile).or_insert_with(first);
        }
        self.now = now;
    }

    /// The set of values in use has changes the keyboard would forget.
    fn unsaved(&self) -> bool {
        (self.now.as_ref()).is_some_and(|now| self.saved.get(&now.profile) != Some(&values(now)))
    }

    fn choose(&mut self, which: impl Fn(Option<Key>) -> bool) {
        let keys = self.now.iter().flat_map(|keyboard| &keyboard.keys);
        let keys = keys.map(|(place, _)| *place);
        self.chosen = (keys.filter(|place| which(self.seats.get(place).copied()))).collect();
    }

    /// What this key types by itself, for a key that presses others.
    fn types(&self, place: Place) -> u16 {
        let map = self.now.as_ref().map(|now| &now.keymap);
        map.and_then(|map| map.at(map.base, place))
            .filter(|code| *code <= MOST_CODE)
            .unwrap_or(0)
    }
}

/// The last number of a plain key: only those can be pressed on the way.
const MOST_CODE: u16 = 0xe7;

/// Reads the keyboard the first time the page needs it.
pub fn follow(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if !app.input.magnetic.asked {
        read(app, cx);
    }
}

fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.magnetic.asked = true;
    let task = (cx.background_executor()).spawn(async {
        let now = keys_of::keyboard();
        let seats = now
            .as_ref()
            .map(|now| wired::seats_of(&now.id, &now.keymap));
        (now, seats.unwrap_or_default())
    });
    cx.spawn(async move |this, cx| {
        let (now, seats) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.input.magnetic.took(now, seats);
            reel::settled(cx);
            cx.notify();
        });
    })
    .detach();
}

/// Gives their values to some keys and, when there are any, leaves only these
/// `pairs`; `target` is the control it was made with.
pub fn put(
    app: &mut AflaApp,
    what: &str,
    keys: Vec<(Place, Acts)>,
    pairs: Option<Vec<Pair>>,
    target: Option<Target>,
    cx: &mut Context<AflaApp>,
) -> Told {
    let at = crate::i18n::at(cx);
    let state = &mut app.input.magnetic;
    let Some(keyboard) = &state.now else {
        return Told::Done;
    };
    if state.busy {
        return Told::Busy;
    }
    let same = |place: &Place| keys.iter().any(|(other, _)| other == place);
    let (before, others): (Vec<_>, Vec<_>) =
        (keyboard.keys.iter().copied()).partition(|(place, _)| same(place));
    let pairs = pairs.filter(|pairs| *pairs != keyboard.pairs);
    if keys.iter().all(|key| before.contains(key)) && pairs.is_none() {
        return Told::Done;
    }
    let steps = |(_, acts): &&(Place, Acts)| matches!(acts.extra, Extra::Steps(_));
    let steps = others.iter().filter(steps).count() + keys.iter().filter(steps).count();
    let (most, most_pairs) = keyboard.most;
    if steps > most || pairs.as_ref().is_some_and(|pairs| pairs.len() > most_pairs) {
        let words = text::SWITCHES_FULL[at].replace("{n}", &most.to_string());
        settings_store::show_notice(cx, words.into(), false);
        return Told::Done;
    }
    let was = pairs.as_ref().map(|_| keyboard.pairs.clone());
    let (id, profile) = (keyboard.id.clone(), keyboard.profile);
    state.busy = true;
    reel::remember(what, target, Back::Switches(what.into(), before, was), cx);
    // Development builds only: the made-up keyboard takes the change at once.
    if crate::app::dev_env("AFLA_DEV_INPUT").is_some() {
        let state = &mut app.input.magnetic;
        state.busy = false;
        for (place, acts) in state.now.iter_mut().flat_map(|now| &mut now.keys) {
            if let Some((_, new)) = keys.iter().find(|(other, _)| other == place) {
                *acts = *new;
            }
        }
        return Told::Done;
    }
    let log = format!("{what}: {}", keys.len());
    let job = move || {
        keys_of::change(&id, profile, &keys, pairs.as_deref(), false)
            .map_err(|error| trouble(error, at))
    };
    in_background(job, None, log, read, cx);
    Told::Sent
}

/// Changes the chosen keys, each from the values it acts with.
fn change(
    app: &mut AflaApp,
    what: &str,
    target: Option<Target>,
    change: impl Fn(&mut Acts, Place),
    cx: &mut Context<AflaApp>,
) -> Told {
    let keys = (app.input.magnetic.those())
        .map(|(place, acts)| {
            let mut acts = *acts;
            change(&mut acts, *place);
            (*place, acts)
        })
        .collect();
    put(app, what, keys, None, target, cx)
}

fn whole(app: &AflaApp) -> Option<Switch> {
    Some(app.input.magnetic.now.as_ref()?.whole)
}

pub fn set(app: &mut AflaApp, part: Part, value: u32, cx: &mut Context<AflaApp>) -> Told {
    let name = text::switch_part(part)[crate::i18n::at(cx)];
    let Some(whole) = whole(app) else {
        return Told::Done;
    };
    let turn = |acts: &mut Acts, _| {
        if !matches!(part, Part::Point(_)) {
            acts.switch = acts.switch.real(whole);
        }
        part.put(acts, value as u8);
    };
    change(app, name, Some(Target::Switch(part)), turn, cx)
}

/// Changes the steps of the chosen keys that have them.
fn set_steps(app: &mut AflaApp, to: impl Fn(&mut Steps), cx: &mut Context<AflaApp>) {
    let name = text::EXTRAS[1][crate::i18n::at(cx)];
    let turn = |acts: &mut Acts, _| {
        if let Extra::Steps(steps) = &mut acts.extra {
            to(steps);
        }
    };
    change(app, name, None, turn, cx);
}

/// The key heard for one of the places of a key that presses others.
pub fn set_pressed(app: &mut AflaApp, slot: usize, does: Option<Does>, cx: &mut Context<AflaApp>) {
    app.input.keys_of.leave();
    let code = match does {
        Some(Does::Keys(keys)) => plain(keys.key).filter(|code| *code <= MOST_CODE),
        _ => Some(0),
    };
    let Some(code) = code else {
        let words = text::KEY_UNKNOWN[crate::i18n::at(cx)];
        settings_store::show_notice(cx, words.into(), false);
        return;
    };
    set_steps(app, |steps| steps.keys[slot] = code, cx);
}

/// Writes the set of values in the keyboard's own memory.
fn save(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let state = &mut app.input.magnetic;
    let Some(keyboard) = state.now.as_ref().filter(|_| !state.busy) else {
        return;
    };
    let (id, profile, now) = (keyboard.id.clone(), keyboard.profile, values(keyboard));
    let was = state.saved.get(&profile).map(Setup::to_text);
    state.busy = true;
    let at = crate::i18n::at(cx);
    let key = format!("{PREFIX}{id}/{profile}");
    let after = Original::Text(now.to_text());
    let done = Arc::new(AtomicBool::new(false));
    let kept = done.clone();
    let job = move || {
        change_with_original(&key, was.map(Original::Text), Some(after), || {
            keys_of::change(&id, profile, &[], None, true).map_err(|error| trouble(error, at))
        })?;
        done.store(true, Ordering::Relaxed);
        Ok(())
    };
    let after = move |app: &mut AflaApp, cx: &mut Context<AflaApp>| {
        if kept.load(Ordering::Relaxed) {
            app.input.magnetic.saved.insert(profile, now);
        }
        read(app, cx);
    };
    let words = text::SWITCHES_SAVED[at];
    in_background(job, Some(words.into()), words.into(), after, cx);
}

/// Uses another of the keyboard's sets of values.
fn use_profile(app: &mut AflaApp, profile: u8, cx: &mut Context<AflaApp>) {
    let state = &mut app.input.magnetic;
    let Some(id) = state.now.as_ref().map(|now| now.id.clone()) else {
        return;
    };
    if std::mem::replace(&mut state.busy, true) {
        return;
    }
    // What was changed is of the other one.
    reel::forget_switches(cx);
    let at = crate::i18n::at(cx);
    let log = text::PROFILE_NUMBER[at].replace("{n}", &(profile + 1).to_string());
    let job = move || keys_of::choose(&id, profile).map_err(|error| trouble(error, at));
    in_background(job, None, log, read, cx);
}

fn pad_number(mode: PadMode) -> u32 {
    u32::from(mode.xbox) | u32::from(mode.types) << 1
}

fn set_pad(app: &mut AflaApp, before: PadMode, mode: PadMode, cx: &mut Context<AflaApp>) {
    let state = &mut app.input.magnetic;
    let Some(id) = state.now.as_ref().map(|now| now.id.clone()) else {
        return;
    };
    if std::mem::replace(&mut state.busy, true) {
        return;
    }
    let at = crate::i18n::at(cx);
    let key = format!("{PREFIX}{id}/{PAD}");
    let number = |mode| Some(Original::Number(pad_number(mode)));
    let job = move || {
        change_with_original(&key, number(before), number(mode), || {
            keys_of::set_pad(&id, mode).map_err(|error| trouble(error, at))
        })
    };
    in_background(job, None, text::PAD_MODE[at].into(), read, cx);
}

/// Puts back the keys of a keyboard, by its key in the originals.
pub fn undo(key: &str, at: usize) -> Result<(), String> {
    let originals = settings_store::originals();
    let parts = (key.strip_prefix(PREFIX)).and_then(|rest| rest.split_once('/'));
    let (Some((id, which)), Some(Some(was))) = (parts, originals.get(key)) else {
        return Err("no original".into());
    };
    match was {
        Original::Number(mode) => {
            let mode = PadMode {
                xbox: mode & 1 != 0,
                types: mode & 2 != 0,
            };
            keys_of::set_pad(id, mode)
        }
        Original::Text(keys) => {
            let Setup { keys, pairs } = Setup::from_text(keys).ok_or("no such keys")?;
            let profile = which.parse().map_err(|_| "no such profile")?;
            keys_of::change(id, profile, &keys, Some(&pairs), true)
        }
    }
    .map_err(|error| trouble(error, at))?;
    settings_store::edit_originals(|all| all.forget(key))
}

/// What saved keys are called, from their key without `PREFIX`.
pub fn change_title(rest: &str, at: usize) -> String {
    let which = rest.rsplit('/').next().unwrap_or(rest);
    match which.parse::<u8>() {
        Ok(profile) => text::SWITCHES_CHANGED[at].replace("{n}", &(profile + 1).to_string()),
        Err(_) => text::PAD_MODE[at].into(),
    }
}

/// As the whole keyboard, with nothing of its own.
const BASE: Acts = Acts {
    switch: Switch {
        mode: Mode::Whole,
        depth: 0,
        press: 0,
        release: 0,
    },
    extra: Extra::None,
};

/// The chosen keys go back to following the whole keyboard.
fn reset(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let what = text::KEY_RESET[crate::i18n::at(cx)];
    change(app, what, None, |acts: &mut Acts, _| *acts = BASE, cx);
}

/// Rapid trigger on or off for the chosen keys.
fn set_rapid(app: &mut AflaApp, on: bool, cx: &mut Context<AflaApp>) {
    let Some(whole) = whole(app) else { return };
    let turn = |acts: &mut Acts, _| {
        acts.switch = acts.switch.real(whole);
        acts.switch.mode = if on { Mode::Rapid } else { Mode::Fixed };
    };
    change(app, text::RAPID[crate::i18n::at(cx)], None, turn, cx);
}

/// The panel of the chosen keys, after the head, the views and the drawing.
const PANEL: usize = 3;

/// From what the keys type to their switches: the same keys are chosen there.
pub fn configure(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let state = &mut app.input;
    let (mut keys, mut places) = (Vec::new(), BTreeSet::new());
    for of in &state.keys_of.chosen {
        match of {
            Of::Key(key) => keys.push(*key),
            Of::Wired(_, place) => {
                places.insert(*place);
            }
            Of::Button(_) | Of::Step(_) => {}
        }
    }
    state.keys_of.leave();
    reel::forget(cx);
    let state = &mut app.input.magnetic;
    state.choose(|key| key.is_some_and(|key| keys.contains(&key)));
    state.chosen.extend(places);
    settings_store::save_view(cx, |s| s.keyboard_view = KeyboardView::Depth);
    app.page_scroll.scroll_to_top_of_item(PANEL);
}

fn right_click(place: Place, cx: &mut Context<AflaApp>) -> board::OnRight {
    Rc::new(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
        let chosen = &mut this.input.magnetic.chosen;
        if !chosen.contains(&place) {
            *chosen = [place].into();
        }
        this.input.key_menu = Some(event.position);
        cx.notify();
    }))
}

/// What the menu of the chosen keys says and does.
pub fn menu(
    app: &AflaApp,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> (String, Vec<AnyElement>) {
    let state = &app.input.magnetic;
    let configure = |this: &mut AflaApp, _: &mut Context<AflaApp>| {
        this.page_scroll.scroll_to_top_of_item(PANEL);
    };
    let name = text::SWITCH_CONFIGURE[at];
    let icon = IconName::SlidersHorizontal;
    let mut rows = vec![key_menu_row(
        "switch-configure",
        icon,
        name,
        configure,
        ui,
        cx,
    )];
    let first = state.those().next().map(|(_, acts)| *acts);
    if let (Some(first), Some(whole)) = (first, whole(app))
        && matches!(first.extra, Extra::None | Extra::Other(..))
    {
        let on = first.switch.real(whole).mode == Mode::Rapid;
        let name = text::RAPID_TURN[usize::from(on)][at];
        let turn = move |this: &mut AflaApp, cx: &mut Context<AflaApp>| set_rapid(this, !on, cx);
        rows.push(key_menu_row(
            "switch-rapid",
            IconName::Zap,
            name,
            turn,
            ui,
            cx,
        ));
    }
    let name = text::KEY_RESET[at];
    rows.push(key_menu_row(
        "switch-reset",
        IconName::RotateCcw,
        name,
        reset,
        ui,
        cx,
    ));
    (title(&app.input, at), rows)
}

/// The chosen key by name, or how many they are.
fn title(state: &InputState, at: usize) -> String {
    let of = &state.magnetic;
    match of.chosen.first() {
        Some(place) if of.chosen.len() == 1 => {
            let key = of.seats.get(place).copied();
            let name = wired::place_name(&state.letters, key, *place, at);
            text::THE_KEY[at].replace("{key}", &name)
        }
        _ => text::KEYS_CHOSEN[at].replace("{n}", &of.chosen.len().to_string()),
    }
}

/// All that a key is set to, with the mouse over it.
fn told(acts: Acts, whole: Switch, name: &str, at: usize) -> String {
    let real = acts.switch.real(whole);
    let mm = |value: u8| millimeters(value.into(), at);
    let mut told = match acts.extra {
        Extra::Steps(_) => format!("{name}: {}", text::EXTRAS[1][at].to_lowercase()),
        Extra::Pad(_) => format!("{name}: {}", text::EXTRAS[3][at].to_lowercase()),
        _ => text::SWITCH_AT[at]
            .replace("{key}", name)
            .replace("{n}", &mm(real.depth)),
    };
    match acts.extra {
        Extra::Toggle => told += &format!(", {}", text::EXTRAS[2][at].to_lowercase()),
        Extra::None | Extra::Other(..) if real.mode == Mode::Rapid => {
            told += &text::SWITCH_RAPID[at]
                .replace("{press}", &mm(real.press))
                .replace("{release}", &mm(real.release));
        }
        _ => {}
    }
    if acts == BASE {
        told += text::SWITCH_BASE[at];
    }
    told
}

/// What a key does besides, under its sign.
fn note(acts: Acts, whole: Switch, at: usize, p: &Palette) -> (String, Hsla) {
    let special = |note: &str| (note.to_string(), p.accent_text);
    match acts.extra {
        Extra::Steps(steps) => {
            let keys = steps.keys.iter().filter(|key| **key != 0).count();
            special(&format!("{keys}×"))
        }
        Extra::Pad(_) => special("pad"),
        Extra::Toggle => special("on/off"),
        Extra::None | Extra::Other(..) => {
            let real = acts.switch.real(whole);
            let depth = tenths(real.depth.into(), at);
            match (real.mode, acts == BASE) {
                (Mode::Rapid, _) => (format!("{depth} ↕"), p.green_text),
                (_, true) => (depth, p.dim),
                (_, false) => (depth, p.text),
            }
        }
    }
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let p = ui.p;
    let state = &app.input.magnetic;
    let Some(keyboard) = &state.now else {
        return Vec::new();
    };
    let letters = &app.input.letters;
    let board = Board {
        size: keyboard.model.size,
        ..settings_store::settings(cx).board
    };
    let rows = letters.rows(board);
    let whole = keyboard.whole;
    // One click one key, as on the other drawings; Ctrl adds.
    let toggle = |place: Place, cx: &mut Context<AflaApp>| -> board::OnClick {
        Rc::new(cx.listener(move |this, event: &ClickEvent, _, cx| {
            let chosen = &mut this.input.magnetic.chosen;
            let adds = board::adds(event.modifiers());
            let was = chosen.contains(&place) && (adds || chosen.len() == 1);
            if !adds {
                chosen.clear();
            }
            if was {
                chosen.remove(&place);
            } else {
                chosen.insert(place);
            }
            cx.notify();
        }))
    };
    let find = |wanted: Key| {
        let seat = |(place, _): &&(Place, Acts)| state.seats.get(place) == Some(&wanted);
        keyboard.keys.iter().find(seat)
    };
    let drawing = board::draw(letters, &rows, window, at, &p, cx, |key, cx| {
        let Some((place, acts)) = find(key) else {
            // This keyboard doesn't have it.
            return Skin::away(&p);
        };
        let (words, color) = note(*acts, whole, at, &p);
        let skin = Skin {
            level: (!matches!(acts.extra, Extra::Steps(_) | Extra::Pad(_))).then(|| {
                let depth = acts.switch.real(whole).depth;
                (f32::from(depth) / f32::from(TRAVEL), color)
            }),
            note: Some((words, color)),
            // The menu opens where it would be.
            tip: (app.input.key_menu.is_none())
                .then(|| told(*acts, whole, &letters.name(key, at), at).into()),
            on_click: Some(toggle(*place, cx)),
            on_right: Some(right_click(*place, cx)),
            ..Skin::plain(key, &p)
        };
        if state.chosen.contains(place) {
            skin.chosen(&p)
        } else {
            skin
        }
    });
    let places = (keyboard.keys.iter()).map(|(place, _)| (*place, state.seats.get(place).copied()));
    let others = wired::others(
        letters,
        &rows,
        places,
        |place| state.chosen.contains(&place),
        |place, cx| toggle(place, cx),
        ui,
        at,
        cx,
    );
    let picks = picks(
        |this, which, cx| {
            this.input.magnetic.choose(which);
            cx.notify();
        },
        ui,
        at,
        cx,
    );
    let this = cx.entity();
    let profiles = (0..keyboard.profiles)
        .map(|one| (one, (one + 1).to_string().into()))
        .collect::<Vec<_>>();
    let profiles = segmented(
        "switches-profile",
        profiles,
        keyboard.profile,
        ui,
        cx,
        move |profile, cx| this.update(cx, |this, cx| use_profile(this, profile, cx)),
    );
    let (unsaved, busy) = (state.unsaved(), state.busy);
    let title = title(&app.input, at);
    let own = state.those().any(|(_, acts)| *acts != BASE);
    let first = state.those().next().map(|(_, acts)| Acts {
        switch: acts.switch.real(whole),
        ..*acts
    });
    let head = headline(
        IconName::Keyboard,
        keyboard.name.clone(),
        text::MAGNETIC_TEXT[at],
        &p,
    );
    let save = h_flex()
        .flex_wrap()
        .gap_4()
        .items_center()
        .justify_between()
        .child(
            body_text(text::SWITCHES_KEEP[at], &p)
                .flex_1()
                .min_w(size_px(220.)),
        )
        .children(unsaved.then(|| {
            button(
                "switches-save",
                text::SWITCHES_SAVE[at],
                Some(IconName::Check),
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| save(this, cx)),
                ui,
                cx,
            )
        }));
    let main = card(&p)
        .gap_5()
        .child(head)
        .child(
            h_flex()
                .flex_wrap()
                .gap_x_6()
                .gap_y_3()
                .justify_between()
                .child(line(text::PROFILE[at], CHOICES, profiles, &p).flex_1())
                .child(picks.h(size_px(CHOICES))),
        )
        .child(board::sweeps(drawing, rows, sweep, cx))
        .children(others)
        .child(save)
        .when(busy, |card| card.opacity(0.85));
    let mut blocks = vec![main.into_any_element()];
    blocks.push(match first {
        None => card(&p)
            .child(body_text(text::SWITCHES_PICK[at], &p))
            .into_any_element(),
        Some(first) => card(&p)
            .gap_5()
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_3()
                    .min_h(size_px(CHIPS))
                    .items_center()
                    .justify_between()
                    .child(section_title(title))
                    .children(own.then(|| {
                        small_button(
                            "switches-reset",
                            text::KEY_RESET[at],
                            Some(IconName::RotateCcw),
                            ButtonKind::Secondary,
                            cx.listener(|this, _: &ClickEvent, _, cx| reset(this, cx)),
                            ui,
                            cx,
                        )
                    })),
            )
            .children(controls(app, first, ui, at, window, cx))
            .child(special(app, first, ui, at, window, cx))
            .into_any_element(),
    });
    blocks.push(opposite(app, ui, at, cx).into_any_element());
    blocks
}

/// The keys of a rectangle on the drawing.
fn sweep(app: &mut AflaApp, keys: Vec<Key>, adds: bool, cx: &mut Context<AflaApp>) {
    let state = &mut app.input.magnetic;
    let before = std::mem::take(&mut state.chosen);
    state.choose(|key| key.is_some_and(|key| keys.contains(&key)));
    if adds {
        state.chosen.extend(before);
    }
    cx.notify();
}

/// Whether a place with this key is one of those.
type Wanted = fn(Option<Key>) -> bool;

/// Buttons that choose many keys at once: all, the ones that move in games and
/// none. `choose` gets which keys are wanted.
pub fn picks(
    choose: fn(&mut AflaApp, Wanted, &mut Context<AflaApp>),
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let moves = |key: Option<Key>| key.is_some_and(|key| MOVES.contains(&key));
    let ways: [Wanted; 3] = [|_| true, moves, |_| false];
    let all = ways.into_iter().zip(text::PICKS).enumerate();
    let all = all.map(|(which, (wanted, name))| {
        small_button(
            format!("keys-pick-{which}"),
            name[at],
            None,
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| choose(this, wanted, cx)),
            ui,
            cx,
        )
    });
    let all: Vec<_> = all.collect();
    h_flex().flex_wrap().gap_2().children(all)
}

/// A number of the chosen keys.
#[expect(clippy::too_many_arguments, reason = "one row of two panels")]
fn turn(
    part: Part,
    icon: IconName,
    words: &'static str,
    now: Acts,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let name = text::switch_part(part)[at];
    let look = Look {
        name,
        values: (LEAST..=MOST).map(u32::from).collect(),
        now: part.of(now).into(),
        exact: false,
        show: &|value| millimeters(value, at),
    };
    let side = reel::render(Target::Switch(part), look, ui, at, window, cx);
    let side = Control::Below(side.into_any_element());
    tuner(icon, name, words, side, None, &ui.p)
}

/// The values of the chosen keys, beside a drawing of how far they go down.
/// None for a key whose other function has its own.
fn controls(
    app: &AflaApp,
    first: Acts,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    // One that stays down has no quick release.
    let (deep, quick) = match first.extra {
        Extra::Steps(_) | Extra::Pad(_) => return None,
        Extra::Toggle => (true, false),
        Extra::None | Extra::Other(..) => (true, true),
    };
    let rapid = first.switch.mode == Mode::Rapid;
    let mut rows = Vec::new();
    if deep {
        let words = text::DEPTH_TEXT[at];
        let icon = IconName::ArrowDown;
        rows.push(turn(Part::Depth, icon, words, first, ui, at, window, cx));
    }
    if quick {
        let switch = switch(
            "switches-rapid",
            rapid,
            move |this, _, cx| set_rapid(this, !rapid, cx),
            ui,
            cx,
        );
        rows.push(tuner(
            IconName::Zap,
            text::RAPID[at],
            text::RAPID_TEXT[at],
            Control::Beside(switch),
            None,
            &p,
        ));
    }
    if quick && rapid {
        for (part, icon, words) in [
            (Part::Press, IconName::ChevronDown, text::PRESS_TEXT),
            (Part::Release, IconName::ChevronUp, text::RELEASE_TEXT),
        ] {
            rows.push(turn(part, icon, words[at], first, ui, at, window, cx));
        }
    }
    // It follows the numbers while they turn.
    let shown =
        |part: Part| reel::shown(&Target::Switch(part), cx).unwrap_or(part.of(first).into());
    let marks = vec![(Part::Depth, shown(Part::Depth))];
    let rapid = (quick && rapid).then(|| (shown(Part::Press), shown(Part::Release)));
    let grid = tuners("switches", cx).children(rows);
    Some(beside(app, marks, rapid, grid, at, &p, cx))
}

/// The drawing of the switch and, beside it, its settings.
fn beside(
    app: &AflaApp,
    marks: Vec<(Part, u32)>,
    rapid: Option<(u32, u32)>,
    settings: Div,
    at: usize,
    p: &Palette,
    cx: &mut Context<AflaApp>,
) -> Div {
    let state = &app.input.magnetic;
    let signs = state.chosen.iter().map(|place| {
        let key = state.seats.get(place).copied();
        key.map_or_else(String::new, |key| app.input.letters.label(key).to_string())
    });
    let sign = match state.chosen.len() {
        many @ 5.. => format!("× {many}"),
        _ => signs.collect::<Vec<_>>().join(" "),
    };
    let drawing = switch_drawing::render(marks, rapid, sign, state, at, *p, cx);
    h_flex()
        .flex_wrap()
        .gap_6()
        .items_start()
        .child(drawing)
        .child(div().flex_1().min_w(size_px(300.)).child(settings))
}

/// What the chosen keys do besides pressing: none, four points, a switch or a
/// controller.
fn special(
    app: &AflaApp,
    first: Acts,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let now = match first.extra {
        Extra::None => Some(0),
        Extra::Steps(_) => Some(1),
        Extra::Toggle => Some(2),
        Extra::Pad(_) => Some(3),
        Extra::Other(..) => None,
    };
    let ways = (text::EXTRAS.iter().enumerate())
        .map(|(way, name)| (Some(way), name[at].into()))
        .collect::<Vec<_>>();
    let this = cx.entity();
    let ways = segmented("switches-extra", ways, now, ui, cx, move |way, cx| {
        let Some(way) = way.filter(|_| way != now) else {
            return;
        };
        this.update(cx, |this, cx| {
            let types: BTreeMap<Place, u16> = {
                let state = &this.input.magnetic;
                let chosen = state.chosen.iter();
                chosen.map(|place| (*place, state.types(*place))).collect()
            };
            let turn = |acts: &mut Acts, place| {
                acts.extra = match way {
                    0 => Extra::None,
                    1 => Extra::Steps(Steps::new(types.get(&place).copied().unwrap_or(0))),
                    2 => Extra::Toggle,
                    _ => Extra::Pad(PAD_BUTTONS),
                };
            };
            change(this, text::EXTRAS[way][at], None, turn, cx);
        });
    });
    let words = now.map_or(text::EXTRA_UNKNOWN, |now| text::EXTRA_TEXT[now]);
    v_flex()
        .gap_4()
        .child(line(text::EXTRA[at], CHOICES, ways, &p))
        .child(body_text(words[at], &p))
        .children(match first.extra {
            Extra::Steps(steps) => Some(steps_of(app, steps, first, ui, at, window, cx)),
            Extra::Pad(place) => Some(pad(app, place, ui, at, cx)),
            _ => None,
        })
}

/// The keys pressed on the way: one for each row, and what becomes of it at
/// each point.
fn steps_of(
    app: &AflaApp,
    steps: Steps,
    now: Acts,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let state = &app.input;
    let icons = [
        IconName::ArrowDown,
        IconName::ArrowDownToLine,
        IconName::ArrowUp,
        IconName::ArrowUpToLine,
    ];
    let side = || div().w(size_px(170.)).flex_shrink_0();
    let cell = || h_flex().flex_1().min_w(size_px(84.)).justify_center();
    let heads = (0..POINTS).map(|point| {
        cell().child(
            v_flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(p.muted)
                .child(
                    Icon::new(icons[point])
                        .size(size_px(15.))
                        .text_color(p.accent),
                )
                .child(text::switch_part(Part::Point(point))[at]),
        )
    });
    let mut table = v_flex()
        .gap_2()
        .child(h_flex().gap_2().child(side()).children(heads));
    for slot in 0..PRESSED {
        let code = steps.keys[slot];
        let listens =
            state.hearing == Some(Hearing::Remap) && state.keys_of.chosen.contains(&Of::Step(slot));
        let name = match state.magnetic.now.as_ref().map(|now| now.keymap.codes) {
            _ if listens => text::STEP_LISTENING[at].into(),
            Some(codes) if code != 0 => match codes.means(code) {
                Means::Does(does) => keys::name(&state.letters, does, at),
                _ => text::KEYBOARD_OWN[at].into(),
            },
            _ => text::STEP_NONE[at].into(),
        };
        let key = small_button(
            format!("step-key-{slot}"),
            name,
            None,
            if listens {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                if listens {
                    stop(this, cx);
                } else {
                    this.input.keys_of.chosen = [Of::Step(slot)].into();
                    start(this, Hearing::Remap, window, cx);
                }
            }),
            ui,
            cx,
        );
        let clear = (code != 0 && !listens).then(|| -> ClickHandler {
            Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                set_pressed(this, slot, None, cx);
            }))
        });
        let clear = icon_button(
            format!("step-clear-{slot}"),
            IconName::X,
            text::STEP_CLEAR[at],
            26.,
            p.surface,
            clear,
            ui,
            cx,
        );
        let mut acts = Vec::new();
        for point in 0..POINTS {
            let act = steps.acts[slot][point];
            let place = Act::ALL.iter().position(|one| *one == act).unwrap_or(0);
            let next = Act::ALL[(place + 1) % Act::ALL.len()];
            acts.push(cell().child(small_button(
                format!("step-{slot}-{point}"),
                text::ACTS[place][at],
                None,
                ButtonKind::Choice(act != Act::None),
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    set_steps(this, |steps| steps.acts[slot][point] = next, cx);
                }),
                ui,
                cx,
            )));
        }
        table = table.child(
            h_flex()
                .gap_2()
                .items_center()
                .when(code == 0, |row| row.opacity(0.6))
                .child(side().child(h_flex().gap_1().items_center().child(key).child(clear)))
                .children(acts),
        );
    }
    let mut grid = tuners("switches-steps", cx);
    for (point, icon) in icons.into_iter().enumerate() {
        let words = text::POINT_TEXT[point][at];
        grid = grid.child(turn(
            Part::Point(point),
            icon,
            words,
            now,
            ui,
            at,
            window,
            cx,
        ));
    }
    let marks = (0..POINTS).map(|point| {
        let part = Part::Point(point);
        let shown = reel::shown(&Target::Switch(part), cx);
        (part, shown.unwrap_or(steps.depths[point].into()))
    });
    let marks = marks.collect();
    v_flex()
        .gap_5()
        .child(div().id("steps-table").overflow_x_scroll().child(table))
        .child(beside(app, marks, None, grid, at, &p, cx))
}

/// The sticks, the triggers and the buttons of a game controller.
fn pad(app: &AflaApp, now: u8, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let mut whole = v_flex().gap_3();
    let mode = app.input.magnetic.now.as_ref().and_then(|now| now.pad);
    let xbox = mode.is_none_or(|mode| mode.xbox);
    for (name, places) in text::PAD_PLACES {
        let chips = places.iter().map(|(place, sign)| {
            let place = *place;
            // An older controller has only numbers on its buttons.
            let sign: SharedString = if xbox || place < PAD_BUTTONS {
                sign[at].into()
            } else {
                (place - PAD_BUTTONS + 1).to_string().into()
            };
            small_button(
                format!("pad-{place}"),
                sign,
                None,
                ButtonKind::Choice(place == now),
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let turn = |acts: &mut Acts, _| acts.extra = Extra::Pad(place);
                    change(this, text::EXTRAS[3][at], None, turn, cx);
                }),
                ui,
                cx,
            )
        });
        let chips: Vec<_> = chips.collect();
        let chips = h_flex().flex_wrap().gap_2().children(chips);
        whole = whole.child(line(name[at], CHIPS, chips, &p));
    }
    let Some(mode) = mode else {
        return whole;
    };
    let ways = [
        (
            mode.xbox,
            PadMode {
                xbox: !mode.xbox,
                ..mode
            },
        ),
        (
            mode.types,
            PadMode {
                types: !mode.types,
                ..mode
            },
        ),
    ];
    let mut grid = tuners("switches-pad", cx).pt_2();
    for (way, (on, to)) in ways.into_iter().enumerate() {
        let toggle = switch(
            format!("pad-mode-{way}"),
            on,
            move |this, _, cx| set_pad(this, mode, to, cx),
            ui,
            cx,
        );
        let icon = [IconName::Gamepad2, IconName::Keyboard][way];
        let (name, words) = text::PAD_MODES[way];
        grid = grid.child(tuner(
            icon,
            name[at],
            words[at],
            Control::Beside(toggle),
            None,
            &p,
        ));
    }
    whole.child(grid)
}

/// Two keys that can't be down together, as the ones that go left and right.
fn opposite(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let state = &app.input.magnetic;
    let letters = &app.input.letters;
    let all = state.now.iter().flat_map(|now| &now.pairs);
    opposites::card_of(
        opposites::Pairs {
            all: all.copied().collect(),
            chosen: state.chosen.iter().copied().collect(),
            ways: &Wins::ALL,
            name: &|place| wired::place_name(letters, state.seats.get(place).copied(), *place, at),
            sees: None,
            put: |this, pairs, cx| {
                let what = text::OPPOSITES[crate::i18n::at(cx)];
                put(this, what, Vec::new(), Some(pairs), None, cx);
            },
            pick: |this, keys, cx| {
                let wanted = |key: Option<Key>| key.is_some_and(|key| keys.contains(&key));
                this.input.magnetic.choose(wanted);
                cx.notify();
            },
        },
        ui,
        at,
        cx,
    )
}

/// Development builds only: a keyboard that isn't there; `steps` chooses the
/// key that presses others, and otherwise two opposite ones.
pub fn made_up(state: &mut InputState, what: &str) {
    let model = afla_core::magnetic::model(0x3434, 0x0e20).expect("a known model");
    let fast = Switch {
        mode: Mode::Rapid,
        depth: 8,
        press: 3,
        release: 4,
    };
    let keymap = wired::made_up_map(model.size);
    let seats = wired::seats_of("", &keymap);
    let mut keys: Vec<(Place, Acts)> = (keymap.places())
        .filter(|place| place.0 < afla_core::keymap::KNOB)
        .map(|place| (place, BASE))
        .collect();
    let seat = |key: Key| *seats.iter().find(|(_, one)| **one == key).expect("a key").0;
    let mut steps = Steps::new(0x1a);
    steps.keys[1] = 0xe1;
    let specials = [
        (seat(0x10), Extra::Steps(steps)),
        (seat(0x3a), Extra::Toggle),
        (seat(0x148), Extra::Pad(3)),
    ];
    for (place, acts) in &mut keys {
        if seats.get(place).is_some_and(|key| MOVES.contains(key)) {
            acts.switch = fast;
        }
        if let Some((_, extra)) = specials.iter().find(|(one, _)| one == place) {
            acts.extra = *extra;
        }
    }
    let sideways = [seat(0x1e), seat(0x20)];
    let chosen = match what {
        "steps" => vec![seat(0x10)],
        "pad" => vec![seat(0x148)],
        "pair" => sideways.to_vec(),
        _ => MOVES.map(seat).to_vec(),
    };
    let mut one = Magnetic {
        asked: true,
        ..Default::default()
    };
    let keyboard = Keyboard {
        name: "Keychron K2 HE".into(),
        id: "3434-0e20".into(),
        model,
        keymap,
        profile: 0,
        profiles: 3,
        whole: Switch {
            mode: Mode::Fixed,
            depth: 20,
            press: 4,
            release: 4,
        },
        keys,
        pairs: vec![Pair {
            keys: sideways,
            wins: Wins::Last,
        }],
        most: (20, 20),
        pad: Some(PadMode {
            xbox: true,
            types: false,
        }),
    };
    one.took(Some(keyboard), seats);
    one.chosen = chosen.into_iter().collect();
    // Something to save.
    one.saved.clear();
    state.magnetic = one;
}

#[cfg(test)]
mod tests {
    use super::*;
    // GPUI has a `test` of its own among what the page uses.
    use core::prelude::v1::test;

    fn there() -> Magnetic {
        let mut state = InputState::default();
        made_up(&mut state, "switches");
        state.magnetic
    }

    #[test]
    fn a_change_starts_from_what_a_key_acts_with() {
        let one = there();
        assert_eq!(one.those().count(), 4);
        assert!(one.unsaved());
        let whole = one.now.as_ref().map(|now| now.whole).expect("a keyboard");
        let mut now = Acts {
            switch: Switch {
                mode: Mode::Whole,
                depth: 0,
                press: 0,
                release: 0,
            }
            .real(whole),
            extra: Extra::None,
        };
        Part::Depth.put(&mut now, 12);
        let switch = now.switch;
        assert_eq!(
            (switch.mode, switch.depth, switch.press),
            (Mode::Fixed, 12, 4)
        );
    }

    #[test]
    fn what_is_read_first_is_what_is_saved() {
        let mut one = there();
        let (mut now, seats) = (one.now.take(), one.seats.clone());
        one.took(now.clone(), seats.clone());
        assert!(!one.unsaved());
        if let Some(now) = &mut now {
            now.pairs.clear();
        }
        one.took(now.clone(), seats.clone());
        assert!(one.unsaved());
        // Another set of values has its own.
        if let Some(now) = &mut now {
            now.profile = 1;
        }
        one.took(now, seats);
        assert!(!one.unsaved());
    }

    #[test]
    fn a_key_knows_what_it_types() {
        let one = there();
        // Caps types itself, and what only the keyboard knows is no key.
        let caps = one.seats.iter().find(|(_, key)| **key == 0x3a);
        assert_eq!(caps.map(|(place, _)| one.types(*place)), Some(0x39));
    }
}
