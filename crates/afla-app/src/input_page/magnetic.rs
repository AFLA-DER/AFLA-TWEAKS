//! The keyboard with magnetic switches: how deep each key acts, one by one or
//! many together.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use afla_core::magnetic::{LEAST, MOST, Mode, Place, Switch, TRAVEL, from_text, to_text};
use afla_system::hid::Trouble;
use afla_system::magnetic::{self as keys_of, Keyboard, Wired};

use super::device::{millimeters, tenths};
use super::reel::{self, Back, Look, Target, Told};
use super::*;

/// The saved values among the originals.
pub const PREFIX: &str = "magnetic/";
/// The keys that move in games: W, A, S and D by their places.
const MOVES: [Key; 4] = [0x11, 0x1e, 0x1f, 0x20];

/// A number of a switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Depth,
    Press,
    Release,
}

impl Part {
    fn of(self, switch: Switch) -> u8 {
        match self {
            Part::Depth => switch.depth,
            Part::Press => switch.press,
            Part::Release => switch.release,
        }
    }

    fn put(self, switch: &mut Switch, value: u8) {
        match self {
            Part::Depth => switch.depth = value,
            Part::Press => switch.press = value,
            Part::Release => switch.release = value,
        }
    }
}

#[derive(Default)]
pub struct Magnetic {
    pub asked: bool,
    now: Option<Keyboard>,
    /// What each set of values was when it was first read or last saved.
    saved: BTreeMap<u8, Vec<(Place, Switch)>>,
    chosen: BTreeSet<Place>,
    /// A change is on its way.
    busy: bool,
}

fn values(keyboard: &Keyboard) -> Vec<(Place, Switch)> {
    (keyboard.keys.iter())
        .map(|key| (key.place, key.switch))
        .collect()
}

impl Magnetic {
    /// The keys being changed.
    fn those(&self) -> impl Iterator<Item = &Wired> {
        (self.now.iter())
            .flat_map(|keyboard| &keyboard.keys)
            .filter(|key| self.chosen.contains(&key.place))
    }

    fn took(&mut self, now: Option<Keyboard>) {
        self.busy = false;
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

    fn choose(&mut self, which: impl Fn(&Wired) -> bool) {
        let keys = self.now.iter().flat_map(|keyboard| &keyboard.keys);
        self.chosen = (keys.filter(|key| which(key)).map(|key| key.place)).collect();
    }
}

fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.magnetic.asked = true;
    let task = (cx.background_executor()).spawn(async { keys_of::keyboard() });
    cx.spawn(async move |this, cx| {
        let now = task.await;
        let _ = this.update(cx, |this, cx| {
            this.input.magnetic.took(now);
            reel::settled(cx);
            cx.notify();
        });
    })
    .detach();
}

fn trouble(trouble: Trouble, at: usize) -> String {
    match trouble {
        Trouble::Failed(error) => error,
        Trouble::Asleep => text::MAGNETIC_GONE[at].into(),
        _ => text::LIGHT_REFUSED[at].into(),
    }
}

/// Gives their values to some keys; `target` is the control it was made with.
pub fn put(
    app: &mut AflaApp,
    what: &str,
    keys: Vec<(Place, Switch)>,
    target: Option<Target>,
    cx: &mut Context<AflaApp>,
) -> Told {
    let state = &mut app.input.magnetic;
    let Some(keyboard) = &state.now else {
        return Told::Done;
    };
    if state.busy {
        return Told::Busy;
    }
    let before: Vec<_> = (values(keyboard).into_iter())
        .filter(|(place, _)| keys.iter().any(|(other, _)| other == place))
        .collect();
    if keys.iter().all(|key| before.contains(key)) {
        return Told::Done;
    }
    state.busy = true;
    let (id, profile) = (keyboard.id.clone(), keyboard.profile);
    let at = crate::i18n::at(cx);
    reel::remember(what, target, Back::Switches(what.into(), before), cx);
    let log = format!("{what}: {}", keys.len());
    let job =
        move || keys_of::change(&id, profile, &keys, false).map_err(|error| trouble(error, at));
    in_background(job, None, log, read, cx);
    Told::Sent
}

/// Changes the chosen keys, each from the values it acts with.
fn change(
    app: &mut AflaApp,
    what: &str,
    target: Option<Target>,
    change: impl Fn(&mut Switch),
    cx: &mut Context<AflaApp>,
) -> Told {
    let state = &app.input.magnetic;
    let Some(whole) = state.now.as_ref().map(|keyboard| keyboard.whole) else {
        return Told::Done;
    };
    let keys = (state.those())
        .map(|key| {
            let mut switch = key.switch.real(whole);
            change(&mut switch);
            (key.place, switch)
        })
        .collect();
    put(app, what, keys, target, cx)
}

pub fn set(app: &mut AflaApp, part: Part, value: u32, cx: &mut Context<AflaApp>) -> Told {
    let name = text::switch_part(part)[crate::i18n::at(cx)];
    let target = Some(Target::Switch(part));
    change(app, name, target, |one| part.put(one, value as u8), cx)
}

/// Writes the set of values in the keyboard's own memory.
fn save(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let state = &mut app.input.magnetic;
    let Some(keyboard) = state.now.as_ref().filter(|_| !state.busy) else {
        return;
    };
    let (id, profile, now) = (keyboard.id.clone(), keyboard.profile, values(keyboard));
    let was = state.saved.get(&profile).map(|keys| to_text(keys));
    state.busy = true;
    let at = crate::i18n::at(cx);
    let key = format!("{PREFIX}{id}/{profile}");
    let after = Original::Text(to_text(&now));
    let done = Arc::new(AtomicBool::new(false));
    let kept = done.clone();
    let job = move || {
        change_with_original(&key, was.map(Original::Text), Some(after), || {
            keys_of::change(&id, profile, &[], true).map_err(|error| trouble(error, at))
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

fn parts(rest: &str) -> Option<(&str, u8)> {
    let (id, profile) = rest.split_once('/')?;
    Some((id, profile.parse().ok()?))
}

/// Puts back the keys of a keyboard, by its key in the originals.
pub fn undo(key: &str, at: usize) -> Result<(), String> {
    let originals = settings_store::originals();
    let (Some((id, profile)), Some(Some(Original::Text(keys)))) =
        (key.strip_prefix(PREFIX).and_then(parts), originals.get(key))
    else {
        return Err("no original".into());
    };
    let keys = from_text(keys).ok_or("no such keys")?;
    keys_of::change(id, profile, &keys, true).map_err(|error| trouble(error, at))?;
    settings_store::edit_originals(|all| all.forget(key))
}

/// What saved keys are called, from their key without `PREFIX`.
pub fn change_title(rest: &str, at: usize) -> String {
    let profile = parts(rest).map_or(0, |(_, profile)| profile + 1);
    text::SWITCHES_CHANGED[at].replace("{n}", &profile.to_string())
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    if !app.input.magnetic.asked {
        read(app, cx);
    }
    let state = &app.input.magnetic;
    let keyboard = state.now.as_ref()?;
    let board = Board {
        size: keyboard.model.size,
        ..settings_store::settings(cx).board
    };
    let rows = app.input.letters.rows(board);
    let whole = keyboard.whole;
    let find = |wanted: Key| keyboard.keys.iter().find(|key| key.key == Some(wanted));
    let toggle = |place: Place| {
        move |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
            let chosen = &mut this.input.magnetic.chosen;
            if !chosen.remove(&place) {
                chosen.insert(place);
            }
            cx.notify();
        }
    };
    let drawing = board::draw(&app.input.letters, &rows, window, |key, cap, sign| {
        let Some(wired) = find(key) else {
            // This keyboard doesn't have it.
            return (cap.text_color(p.muted.opacity(0.4)))
                .border_color(p.border.opacity(0.4))
                .into_any_element();
        };
        let real = wired.switch.real(whole);
        let chosen = state.chosen.contains(&wired.place);
        let (back, edge, front, number) = if chosen {
            (p.accent_fill, p.accent, p.on_accent, p.on_accent)
        } else if real.mode == Mode::Rapid {
            (p.track, p.border, p.text, p.green_text)
        } else {
            (p.track, p.border, p.text, p.muted)
        };
        cap.id(("switch", usize::from(key)))
            .role(Role::Button)
            .aria_label(app.input.letters.name(key, at))
            .flex_col()
            .bg(back)
            .border_color(edge)
            .text_color(front)
            .cursor_pointer()
            .hover(|cap| cap.border_color(p.accent))
            .on_click(cx.listener(toggle(wired.place)))
            .child(
                div()
                    .text_size(px(sign * 0.85))
                    .line_height(px(sign))
                    .text_color(number)
                    .child(tenths(real.depth.into(), at)),
            )
            .into_any_element()
    });
    // Fn, the knob and the like: only their place is known.
    let others: Vec<AnyElement> = (keyboard.keys.iter())
        .filter(|one| one.key.is_none_or(|key| !afla_core::board::has(&rows, key)))
        .map(|one| {
            let (row, column) = one.place;
            let name = match one.key {
                Some(key) => app.input.letters.name(key, at),
                None => text::KEY_AT[at]
                    .replace("{row}", &(row + 1).to_string())
                    .replace("{column}", &(column + 1).to_string()),
            };
            small_button(
                format!("switch-at-{row}-{column}"),
                name,
                None,
                if state.chosen.contains(&one.place) {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                cx.listener(toggle(one.place)),
                ui,
                cx,
            )
        })
        .collect();
    let picks: Vec<AnyElement> = text::PICKS
        .into_iter()
        .enumerate()
        .map(|(which, name)| {
            small_button(
                format!("switches-pick-{which}"),
                name[at],
                None,
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.input.magnetic.choose(|key| match which {
                        0 => true,
                        1 => key.key.is_some_and(|key| MOVES.contains(&key)),
                        _ => false,
                    });
                    cx.notify();
                }),
                ui,
                cx,
            )
        })
        .collect();
    let first = state.those().next().map(|key| key.switch.real(whole));
    let (unsaved, busy) = (state.unsaved(), state.busy);
    let title = format!(
        "{} · {}",
        keyboard.name,
        text::PROFILE_NUMBER[at].replace("{n}", &(keyboard.profile + 1).to_string())
    );
    let controls = match first {
        None => body_text(text::SWITCHES_PICK[at], &p),
        Some(first) => controls(first, ui, at, window, cx),
    };
    Some(
        card(&p)
            .gap_5()
            .child(headline(
                IconName::Keyboard,
                title,
                text::MAGNETIC_TEXT[at],
                &p,
            ))
            .child(h_flex().flex_wrap().gap_3().children(picks))
            .child(drawing)
            .when(!others.is_empty(), |card| {
                card.child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .child(body_text(text::OTHER_KEYS[at], &p))
                        .children(others),
                )
            })
            .child(controls)
            .child(
                h_flex()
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
                    })),
            )
            .when(busy, |card| card.opacity(0.85)),
    )
}

/// The values of the chosen keys, beside a drawing of how far they go down.
fn controls(
    first: Switch,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let rapid = first.mode == Mode::Rapid;
    let mut turn = |part: Part, icon: IconName, words: &'static str, cx: &mut Context<AflaApp>| {
        let name = text::switch_part(part)[at];
        let look = Look {
            name,
            values: (LEAST..=MOST).map(u32::from).collect(),
            now: part.of(first).into(),
            exact: false,
            show: &|value| millimeters(value, at),
        };
        let side = reel::render(Target::Switch(part), look, ui, at, window, cx);
        setting_row(icon, name, words, side.into_any_element(), &p)
    };
    let mut rows = vec![turn(
        Part::Depth,
        IconName::ArrowDown,
        text::DEPTH_TEXT[at],
        cx,
    )];
    let (press, release) = if rapid {
        (
            Some(turn(Part::Press, IconName::ChevronDown, "", cx)),
            Some(turn(Part::Release, IconName::ChevronUp, "", cx)),
        )
    } else {
        (None, None)
    };
    let switch = switch(
        "switches-rapid",
        rapid,
        move |this, _, cx| {
            let mode = if rapid { Mode::Fixed } else { Mode::Rapid };
            let name = text::RAPID[at];
            change(this, name, None, |one| one.mode = mode, cx);
        },
        ui,
        cx,
    );
    rows.push(setting_row(
        IconName::Zap,
        text::RAPID[at],
        text::RAPID_TEXT[at],
        switch,
        &p,
    ));
    rows.extend(press.into_iter().chain(release));
    // It follows the number while it turns.
    let shown = reel::shown(&Target::Switch(Part::Depth), cx).unwrap_or(first.depth.into());
    h_flex()
        .flex_wrap()
        .gap_6()
        .items_start()
        .child(drawn(shown, at, &p))
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(260.))
                .gap_5()
                .children(rows),
        )
}

/// A switch seen from the side: its whole way down and where it acts.
fn drawn(depth: u32, at: usize, p: &Palette) -> Div {
    const TALL: f32 = 132.;
    let part = depth as f32 / f32::from(TRAVEL);
    v_flex()
        .w(size_px(104.))
        .gap_2()
        .child(
            div()
                .mx_auto()
                .w(size_px(64.))
                .h(size_px(18.))
                .rounded(px(5.))
                .border_1()
                .border_color(p.border_strong)
                .bg(p.track),
        )
        .child(
            div()
                .relative()
                .mx_auto()
                .w(size_px(26.))
                .h(size_px(TALL))
                .overflow_hidden()
                .rounded(px(6.))
                .border_1()
                .border_color(p.border)
                .bg(p.background)
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(relative(part))
                        .bg(p.accent.opacity(0.22))
                        .border_b_2()
                        .border_color(p.accent),
                ),
        )
        .child(
            div()
                .text_center()
                .text_xs()
                .text_color(p.muted)
                .child(format!(
                    "{} / {}",
                    millimeters(depth, at),
                    millimeters(TRAVEL.into(), at)
                )),
        )
}

/// Development builds only: a keyboard that isn't there.
pub fn made_up(state: &mut InputState) {
    let model = afla_core::magnetic::model(0x3434, 0x0e20).expect("a known model");
    let follows = Switch {
        mode: Mode::Whole,
        depth: 0,
        press: 0,
        release: 0,
    };
    let fast = Switch {
        mode: Mode::Rapid,
        depth: 8,
        press: 3,
        release: 4,
    };
    let rows = afla_core::board::rows(model.size, afla_core::board::Shape::Iso);
    let mut keys: Vec<Wired> = Vec::new();
    for (row, line) in rows.iter().enumerate() {
        let real = line.iter().filter(|(key, _)| *key != 0);
        for (column, (key, _)) in real.enumerate() {
            keys.push(Wired {
                place: (row as u8, column as u8),
                key: Some(*key),
                switch: if MOVES.contains(key) { fast } else { follows },
            });
        }
    }
    keys.push(Wired {
        place: (5, 11),
        key: None,
        switch: follows,
    });
    let mut one = Magnetic {
        asked: true,
        ..Default::default()
    };
    one.took(Some(Keyboard {
        name: "Keychron K2 HE".into(),
        id: "3434-0e20".into(),
        model,
        profile: 0,
        whole: Switch {
            mode: Mode::Fixed,
            depth: 20,
            press: 4,
            release: 4,
        },
        keys,
    }));
    one.choose(|key| key.key.is_some_and(|key| MOVES.contains(&key)));
    // Something to save.
    one.saved.clear();
    state.magnetic = one;
}

#[cfg(test)]
mod tests {
    use super::{InputState, Mode, Part, Switch, made_up};

    #[test]
    fn a_change_starts_from_what_a_key_acts_with() {
        let mut state = InputState::default();
        made_up(&mut state);
        let one = &state.magnetic;
        assert_eq!(one.those().count(), 4);
        assert!(one.unsaved());
        let whole = one.now.as_ref().map(|now| now.whole);
        let whole = whole.expect("a keyboard");
        let space = Switch {
            mode: Mode::Whole,
            depth: 0,
            press: 0,
            release: 0,
        };
        let mut now = space.real(whole);
        Part::Depth.put(&mut now, 12);
        assert_eq!((now.mode, now.depth, now.press), (Mode::Fixed, 12, 4));
    }

    #[test]
    fn what_is_read_first_is_what_is_saved() {
        let mut state = InputState::default();
        made_up(&mut state);
        let one = &mut state.magnetic;
        let mut now = one.now.take();
        one.took(now.clone());
        assert!(!one.unsaved());
        if let Some(now) = &mut now {
            now.keys[0].switch.depth = 5;
        }
        one.took(now);
        assert!(one.unsaved());
    }
}
