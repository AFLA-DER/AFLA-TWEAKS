//! What a key or a button does in place of its own work. `afla_system::remap`
//! does it, on every keyboard and mouse.

use std::collections::BTreeSet;

use afla_core::keymap::{Means, Place};
use afla_core::magnetic::Pair;
use afla_core::remap::{Does, HOLD_MS, Keys as Pressed, MEDIA, Remaps, SPECIAL, WINS, When};

use super::reel::{self, Back, Look, Target};
use super::*;

/// What is being changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    Key(Key),
    Button(Button),
    /// A key inside the keyboard: its layer and its place.
    Wired(u8, Place),
    /// One of the keys that a magnetic key presses on its way.
    Step(usize),
}

#[derive(Default)]
pub struct Keys {
    pub all: Remaps,
    pub chosen: BTreeSet<Of>,
    /// The moment of the press being changed, for the keys.
    when: When,
    /// Something else is wanted for the chosen one, still to say what.
    picking: bool,
    /// They work in programs run as administrator too.
    there: bool,
}

impl Keys {
    pub fn look_there(&mut self) {
        self.there = afla_system::remap::is_approved(&self.all);
    }

    pub fn leave(&mut self) {
        self.chosen.clear();
        self.picking = false;
    }

    /// What it does at `when`: a button only has the moment it is pressed.
    pub fn does(&self, of: Of, when: When) -> Option<Does> {
        match of {
            Of::Key(key) => self.all.at(when).get(&key).copied(),
            Of::Button(button) => self.all.buttons.get(&button).copied(),
            Of::Wired(..) | Of::Step(_) => None,
        }
    }
}

/// It works inside the keyboard: it can be chosen, but Windows never hears it,
/// so nothing is written for it.
const FN_KEY: Of = Of::Key(afla_core::board::FN);

/// Chooses a key or a button, or leaves the one chosen; `adds` keeps the
/// others.
pub fn choose(app: &mut AflaApp, of: Of, adds: bool, cx: &mut Context<AflaApp>) {
    let chosen = &app.input.keys_of.chosen;
    let was = chosen.contains(&of) && (adds || chosen.len() == 1);
    if was {
        hush(app);
        app.input.keys_of.chosen.remove(&of);
        cx.notify();
    } else {
        choose_many(app, [of], adds, cx);
    }
}

pub fn choose_many(
    app: &mut AflaApp,
    all: impl IntoIterator<Item = Of>,
    adds: bool,
    cx: &mut Context<AflaApp>,
) {
    hush(app);
    let chosen = &mut app.input.keys_of.chosen;
    if !adds {
        chosen.clear();
    }
    chosen.extend(all);
    cx.notify();
}

pub fn choose_none(app: &mut AflaApp) {
    hush(app);
    app.input.keys_of.chosen.clear();
}

fn hush(app: &mut AflaApp) {
    app.input.keys_of.picking = false;
    if app.input.hearing == Some(Hearing::Remap) {
        app.input.hush();
    }
}

fn edit(app: &mut AflaApp, change: impl FnOnce(&mut Remaps), cx: &mut Context<AflaApp>) {
    let before = app.input.keys_of.all.clone();
    let mut all = before.clone();
    change(&mut all);
    let all = all.chosen_after(&before);
    if all != before {
        let mouse = usize::from(app.page == Page::Mouse);
        let what = text::REMAPS[mouse][crate::i18n::at(cx)];
        reel::remember(what, None, Back::Remaps(before), cx);
        put(app, all, cx);
    }
}

/// These are the keys and the buttons changed now.
pub fn put(app: &mut AflaApp, all: Remaps, cx: &mut Context<AflaApp>) {
    if let Err(error) = settings_store::save_remaps(&all) {
        settings_store::set_failure_in(cx, LogTag::App, error);
        return;
    }
    app.input.keys_of.all = all;
    app.input.keys_of.look_there();
    // Changed by hand here: in Pro they work everywhere at once.
    if settings_store::settings(cx).mode == UiMode::Pro && !app.input.keys_of.there {
        use_there(app, false, cx);
    }
    cx.notify();
}

/// Makes the keys and buttons changed now work in programs run as
/// administrator too. `asked`: with the button, which says what went wrong.
fn use_there(app: &mut AflaApp, asked: bool, cx: &mut Context<AflaApp>) {
    let job = crate::resident_link::approve_keys(cx, &app.input.keys_of.all);
    cx.spawn(async move |this, cx| {
        let answer = job.answer.await;
        let _ = this.update(cx, |this, cx| {
            let answer = answer.unwrap_or(Err(crate::resident_link::TweakError::NoResident));
            if let Err(error) = answer
                && asked
            {
                let error = crate::resident_link::error_text(cx, error);
                settings_store::set_failure_in(cx, LogTag::App, error);
            }
            this.input.keys_of.look_there();
            cx.notify();
        });
    })
    .detach();
}

fn set(
    app: &mut AflaApp,
    these: &BTreeSet<Of>,
    when: When,
    does: Option<Does>,
    cx: &mut Context<AflaApp>,
) {
    hush(app);
    let wired = these.iter().filter_map(|of| match of {
        Of::Wired(layer, place) => Some((*layer, *place)),
        _ => None,
    });
    let wired: Vec<_> = wired.collect();
    if !wired.is_empty() {
        wired::set(app, &wired, does.map(Means::Does), cx);
    } else if let Some(Of::Step(slot)) = these.first() {
        magnetic::set_pressed(app, *slot, does, cx);
    } else {
        let turn = |all: &mut Remaps| {
            for of in these {
                match of {
                    Of::Key(key) => all.set_key(when, *key, does),
                    Of::Button(button) => all.set_button(*button, does),
                    Of::Wired(..) | Of::Step(_) => {}
                }
            }
        };
        edit(app, turn, cx);
    }
    cx.notify();
}

/// The same for all the chosen ones, at the moment that shows.
fn set_chosen(app: &mut AflaApp, does: Option<Does>, cx: &mut Context<AflaApp>) {
    let keys = &app.input.keys_of;
    let (mut these, when) = (keys.chosen.clone(), keys.when);
    these.remove(&FN_KEY);
    if these.is_empty() {
        return;
    }
    set(app, &these, when, does, cx);
}

/// A right click on a key: it is chosen, if it wasn't already with others, and
/// the menu opens.
pub fn right_click(of: Of, cx: &mut Context<AflaApp>) -> board::OnRight {
    std::rc::Rc::new(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
        if !this.input.keys_of.chosen.contains(&of) {
            choose_many(this, [of], false, cx);
        }
        if needs_a_yes(this, cx) {
            return;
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
    let mut rows = Vec::new();
    if app.input.magnetic.is_there() {
        let configure = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
            magnetic::configure(this, cx);
        };
        let icon = IconName::ArrowDownToLine;
        let name = text::SWITCH_CONFIGURE[at];
        rows.push(key_menu_row("key-switch", icon, name, configure, ui, cx));
    }
    let off = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
        set_chosen(this, Some(Does::Nothing), cx);
    };
    let name = text::DOES[2][at];
    rows.push(key_menu_row("key-off", IconName::Ban, name, off, ui, cx));
    let name = text::KEY_RESET[at];
    rows.push(key_menu_row(
        "key-reset",
        IconName::RotateCcw,
        name,
        reset,
        ui,
        cx,
    ));
    (title(&app.input, at), rows)
}

/// The chosen keys do again what they always did, at every moment.
fn reset(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let these = app.input.keys_of.chosen.clone();
    if these.iter().any(|of| matches!(of, Of::Wired(..))) {
        return set(app, &these, When::Pressed, None, cx);
    }
    hush(app);
    let turn = |all: &mut Remaps| {
        for of in &these {
            if let Of::Key(key) = of {
                for when in When::ALL {
                    all.set_key(when, *key, None);
                }
            }
        }
    };
    edit(app, turn, cx);
}

/// The chosen key by name, or how many they are.
fn title(state: &InputState, at: usize) -> String {
    let chosen = &state.keys_of.chosen;
    let letters = &state.letters;
    match chosen.first() {
        _ if chosen.len() > 1 => text::KEYS_CHOSEN[at].replace("{n}", &chosen.len().to_string()),
        Some(Of::Key(key)) => text::THE_KEY[at].replace("{key}", &letters.name(*key, at)),
        Some(Of::Button(button)) => text::click_of(*button)[at].into(),
        Some(Of::Wired(layer, place)) => {
            let name = state.wired.title(letters, *layer, *place, at);
            text::THE_KEY[at].replace("{key}", &name)
        }
        Some(Of::Step(_)) | None => String::new(),
    }
}

/// How long a key stays down to be held.
pub fn set_hold(app: &mut AflaApp, ms: u32, cx: &mut Context<AflaApp>) {
    edit(app, |all| all.hold_ms = ms as u16, cx);
}

/// Two keys that are never down together, and who wins.
pub fn opposite(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let state = &app.input;
    let chosen = state.keys_of.chosen.iter().filter_map(|of| match of {
        Of::Key(key) if *key != afla_core::board::FN => Some(*key),
        _ => None,
    });
    opposites::card_of(
        opposites::Pairs {
            all: state.keys_of.all.opposites.clone(),
            chosen: chosen.collect(),
            ways: &WINS,
            name: &|key| state.letters.name(*key, at),
            sees: Some(text::OPPOSITES_SEES[at]),
            put: |this, pairs: Vec<Pair<Key>>, cx| {
                let turn = |all: &mut Remaps| {
                    all.opposites.clear();
                    pairs.into_iter().for_each(|pair| all.add_opposites(pair));
                };
                edit(this, turn, cx);
                cx.notify();
            },
            pick: |this, keys, cx| choose_many(this, keys.map(Of::Key), false, cx),
        },
        ui,
        at,
        cx,
    )
    .into_any_element()
}

/// A key heard while one is wanted; true when it is enough.
pub fn hear(
    app: &mut AflaApp,
    key: Key,
    down: bool,
    held: &BTreeSet<Key>,
    cx: &mut Context<AflaApp>,
) -> bool {
    if app.input.keys_of.chosen.is_empty() {
        return true;
    }
    if key == afla_core::input::ESC {
        app.input.keys_of.picking = false;
        return true;
    }
    match Pressed::heard(key, down, held) {
        Some(keys) => {
            set_chosen(app, Some(Does::Keys(keys)), cx);
            true
        }
        None => false,
    }
}

/// The name of any key, also of one no drawing has.
fn key_name(letters: &board::Letters, key: Key, at: usize) -> String {
    match MEDIA.iter().position(|one| *one == key) {
        Some(place) => text::MEDIA[place][at].into(),
        None => letters.name(key, at),
    }
}

/// What it does now, in full.
pub fn name(letters: &board::Letters, does: Does, at: usize) -> String {
    match does {
        Does::Nothing => text::OFF[at].into(),
        Does::Keys(keys) => keys.title(|key| key_name(letters, key, at)),
        Does::Click(button) => text::click_of(button)[at].into(),
    }
}

/// The same on a drawn key.
pub fn note(letters: &board::Letters, does: Does, at: usize) -> String {
    match does {
        Does::Nothing => text::OFF_SHORT[at].into(),
        does => name(letters, does, at).replace(" + ", "+"),
    }
}

/// The keyboard or the mouse of this page can't be set inside, and the user has
/// not said yet that the app may do it from Windows. What was already changed
/// is a yes.
pub fn needs_a_yes(app: &AflaApp, cx: &App) -> bool {
    let mouse = app.page == Page::Mouse;
    let unknown = if mouse {
        device::unknown(&app.input)
    } else {
        keyboard::is_unknown(&app.input)
    };
    unknown && !said_yes(&settings_store::settings(cx), &app.input.keys_of.all, mouse)
}

fn said_yes(s: &Settings, all: &Remaps, mouse: bool) -> bool {
    if mouse {
        s.buttons_by_app || !all.buttons.is_empty()
    } else {
        s.keys_by_app || all.changes_keys()
    }
}

/// Asks for that yes, in place of all that can be changed.
pub fn ask(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let mouse = app.page == Page::Mouse;
    let yes = cx.listener(move |_, _: &ClickEvent, _, cx| {
        settings_store::save_view(cx, |s| {
            if mouse {
                s.buttons_by_app = true;
            } else {
                s.keys_by_app = true;
            }
        });
        cx.notify();
    });
    let which = usize::from(mouse);
    v_flex()
        .gap_4()
        .child(section_title(text::BY_APP[which][at]))
        .child(body_text(text::BY_APP_TEXT[which][at], &ui.p))
        .child(h_flex().child(button(
            "keys-by-app",
            text::BY_APP_YES[at],
            Some(IconName::Check),
            ButtonKind::Primary,
            yes,
            ui,
            cx,
        )))
}

/// What the chosen keys or the chosen button do, and all that they can do
/// instead. More than one says what the first does.
pub fn panel(
    app: &AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    if needs_a_yes(app, cx) {
        // The Keyboard page asks above the drawing, which is too tall to ask
        // below it.
        return match app.page {
            Page::Mouse => Some(ask(app, ui, at, cx)),
            _ if app.input.keys_of.chosen.is_empty() => None,
            _ => Some(body_text(text::BY_APP_FIRST[at], &ui.p)),
        };
    }
    let p = ui.p;
    let state = &app.input;
    let letters = &state.letters;
    let chosen = &state.keys_of.chosen;
    let of = *(chosen.iter().find(|of| **of != FN_KEY)).or(chosen.first())?;
    let fn_note = chosen
        .contains(&FN_KEY)
        .then(|| body_text(text::FN_CHOSEN[at], &p));
    if of == FN_KEY {
        let head = v_flex().gap_1().child(section_title(title(state, at)));
        return Some(head.children(fn_note));
    }
    // Only Windows tells a tap from a key held down.
    let is_key = matches!(of, Of::Key(_));
    let when = if is_key {
        state.keys_of.when
    } else {
        When::Pressed
    };
    // Inside a keyboard a key can also do what Windows knows nothing of.
    let inside_of = |of: &Of| match of {
        Of::Wired(layer, place) => state.wired.means(*layer, *place),
        _ => None,
    };
    let inside = inside_of(&of);
    let each = |one: &Of| (inside_of(one), state.keys_of.does(*one, when));
    let mixed = (chosen.iter().filter(|one| **one != FN_KEY)).any(|one| each(one) != each(&of));
    let does = match inside {
        Some((Means::Does(does), false)) => Some(does),
        Some(_) => None,
        None => state.keys_of.does(of, when),
    };
    let own = inside.map_or(does.is_none(), |(_, own)| own);
    let listens = state.hearing == Some(Hearing::Remap);
    let picking = state.keys_of.picking || listens;
    let title = title(state, at);
    let words = match (does, inside) {
        _ if mixed => text::DOES_MANY[at].into(),
        (Some(Does::Nothing), _) => text::DOES_NOTHING[at].into(),
        (Some(does), _) => text::DOES_THIS[at].replace("{what}", &name(letters, does, at)),
        (None, Some((means, false))) => {
            text::DOES_THIS[at].replace("{what}", &wired::name(state, means, at))
        }
        (None, _) => text::DOES_OWN[when as usize][at].into(),
    };
    let now = match does {
        _ if picking => 1,
        // None of the ways is the one of all of them.
        _ if mixed => usize::MAX,
        _ if own => 0,
        Some(Does::Nothing) => 2,
        _ => 1,
    };
    let this = cx.entity();
    let ways = text::DOES
        .into_iter()
        .enumerate()
        // Going up it does nothing, if it isn't told what.
        .filter(|(way, _)| when != When::Released || *way != 2)
        .map(|(way, name)| match (when, way) {
            (When::Released, 0) => (way, text::NOTHING[at].into()),
            _ => (way, name[at].into()),
        })
        .collect();
    let ways = segmented("keys-does", ways, now, ui, cx, move |way, cx| {
        this.update(cx, |this, cx| match way {
            0 => set_chosen(this, None, cx),
            2 => set_chosen(this, Some(Does::Nothing), cx),
            _ => {
                this.input.keys_of.picking = true;
                cx.notify();
            }
        });
    });
    // Before the first change: from then on the list below says it.
    let all = &state.keys_of.all;
    let sees = match of {
        Of::Key(_) => (!all.changes_keys()).then_some(text::REMAPS_SEES[0][at]),
        Of::Button(_) => (all.buttons.is_empty()).then_some(text::REMAPS_SEES[1][at]),
        Of::Wired(..) | Of::Step(_) => None,
    };
    let head = h_flex().flex_wrap().gap_4().items_center().child(
        v_flex()
            .flex_1()
            .min_w(size_px(180.))
            .gap_1()
            .child(section_title(title))
            .child(body_text(words, &p))
            .children(sees.map(|sees| body_text(sees, &p)))
            .children(fn_note),
    );
    // The moment comes before what is done then.
    let whole = v_flex().gap_4();
    let whole = if is_key {
        whole
            .child(head)
            .child(moment(app, when, ui, at, window, cx))
            .child(line(text::WHAT_IT_DOES[at], CHOICES, ways, &p))
    } else {
        whole.child(head.child(ways))
    };
    if now != 1 {
        return Some(whole);
    }
    let keys = match does {
        Some(Does::Keys(keys)) => Some(keys),
        _ => None,
    };
    let label = if listens {
        text::PRESS_LISTENING[at].to_string()
    } else {
        keys.map_or(text::PRESS_NEW[at].into(), |_| {
            does.map_or_else(String::new, |does| name(letters, does, at))
        })
    };
    let press = button(
        "keys-press",
        label,
        Some(IconName::Keyboard),
        if keys.is_none() || listens {
            ButtonKind::Primary
        } else {
            ButtonKind::Secondary
        },
        cx.listener(move |this, _: &ClickEvent, window, cx| {
            if listens {
                stop(this, cx);
            } else {
                start(this, Hearing::Remap, window, cx);
            }
        }),
        ui,
        cx,
    );
    let mut chip = |id: String, name: &'static str, on: bool, to: Does| {
        small_button(
            id,
            name,
            None,
            ButtonKind::Choice(on),
            cx.listener(move |this, _: &ClickEvent, _, cx| set_chosen(this, Some(to), cx)),
            ui,
            cx,
        )
    };
    let held = keys.map(|keys| {
        let toggles = [
            (
                keys.ctrl,
                Pressed {
                    ctrl: !keys.ctrl,
                    ..keys
                },
            ),
            (
                keys.shift,
                Pressed {
                    shift: !keys.shift,
                    ..keys
                },
            ),
            (
                keys.alt,
                Pressed {
                    alt: !keys.alt,
                    ..keys
                },
            ),
            (
                keys.win,
                Pressed {
                    win: !keys.win,
                    ..keys
                },
            ),
        ];
        let toggles = (toggles.into_iter().zip(text::HELD).enumerate())
            .map(|(place, ((on, to), name))| {
                chip(format!("keys-held-{place}"), name[at], on, Does::Keys(to))
            })
            .collect::<Vec<_>>();
        line(text::HELD_WITH[at], CHIPS, chips(toggles), &p)
    });
    let special: Vec<_> = SPECIAL
        .into_iter()
        .map(|key| (key, letters.name(key, at)))
        .chain((MEDIA.into_iter()).map(|key| (key, key_name(letters, key, at))))
        .map(|(key, name)| {
            let to = Does::Keys(Pressed::alone(key));
            small_button(
                format!("keys-special-{key:x}"),
                name,
                None,
                ButtonKind::Choice(does == Some(to)),
                cx.listener(move |this, _: &ClickEvent, _, cx| set_chosen(this, Some(to), cx)),
                ui,
                cx,
            )
        })
        .collect();
    let clicks: Vec<_> = Button::ALL
        .into_iter()
        .filter(|button| of != Of::Button(*button))
        .map(|button| {
            let to = Does::Click(button);
            small_button(
                format!("keys-click-{button:?}"),
                text::button(button)[at],
                None,
                ButtonKind::Choice(does == Some(to)),
                cx.listener(move |this, _: &ClickEvent, _, cx| set_chosen(this, Some(to), cx)),
                ui,
                cx,
            )
        })
        .collect();
    let only_here: Vec<_> = match of {
        Of::Wired(layer, _) => wired::only_here(state, layer),
        _ => Vec::new(),
    };
    let only_here: Vec<_> = (only_here.into_iter().enumerate())
        .map(|(way, means)| {
            let wired = chosen.iter().filter_map(|of| match of {
                Of::Wired(layer, place) => Some((*layer, *place)),
                _ => None,
            });
            let wired: Vec<_> = wired.collect();
            small_button(
                format!("keys-only-here-{way}"),
                wired::name(state, means, at),
                None,
                ButtonKind::Choice(!own && inside.is_some_and(|(now, _)| now == means)),
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    hush(this);
                    wired::set(this, &wired, Some(means), cx);
                    cx.notify();
                }),
                ui,
                cx,
            )
        })
        .collect();
    let whole = whole
        .child(line(text::NEW_KEY[at], BUTTON, press, &p))
        .children(held)
        .child(line(text::SPECIAL_KEYS[at], CHIPS, chips(special), &p))
        .child(line(text::A_CLICK[at], CHIPS, chips(clicks), &p))
        .when(!only_here.is_empty(), |whole| {
            whole.child(line(text::ONLY_HERE[at], CHIPS, chips(only_here), &p))
        });
    Some(whole)
}

/// The moment of the press to change and, for a key held down, after how long
/// it is one.
fn moment(
    app: &AflaApp,
    when: When,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let this = cx.entity();
    let moments = (When::ALL.into_iter())
        .zip(text::MOMENTS.map(|name| name[at].into()))
        .collect();
    let moments = segmented("keys-when", moments, when, ui, cx, move |when, cx| {
        this.update(cx, |this, cx| {
            hush(this);
            this.input.keys_of.when = when;
            cx.notify();
        });
    });
    let hold = (when == When::Held).then(|| {
        let look = Look {
            name: text::HOLD_MS[at],
            values: HOLD_MS.step_by(50).map(u32::from).collect(),
            now: app.input.keys_of.all.hold_ms.into(),
            exact: false,
            show: &|ms| format!("{ms} ms"),
        };
        let reel = reel::render(Target::Hold, look, ui, at, window, cx);
        line(text::HOLD_MS[at], BUTTON, reel, &p)
    });
    // Windows only hears a key when it counts and when it doesn't any more.
    let deeper = if app.input.magnetic.is_there() {
        text::DEEPER_THERE
    } else {
        text::DEEPER
    };
    v_flex()
        .gap_3()
        .child(line(text::MOMENT[at], CHOICES, moments, &p))
        .children(hold)
        .child(div().text_xs().text_color(p.muted).child(deeper[at]))
}

fn chips(all: Vec<AnyElement>) -> Div {
    h_flex().flex_wrap().gap_2().children(all)
}

/// A key and what it became, with the button that takes it back.
pub fn changed_row(
    id: String,
    from: String,
    to: String,
    back: &'static str,
    remove: ClickHandler,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    h_flex()
        .h(size_px(34.))
        .pl_3()
        .pr_1()
        .gap_2()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .border_color(p.border)
        .bg(p.raised)
        .text_sm()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(from))
        .child(
            Icon::new(IconName::ArrowRight)
                .size(size_px(13.))
                .text_color(p.dim),
        )
        .child(div().text_color(p.accent_text).child(to))
        .child(icon_button(
            id,
            IconName::X,
            back,
            26.,
            p.raised,
            Some(remove),
            ui,
            cx,
        ))
}

/// Which list of changes shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    /// By Windows, on every keyboard.
    Keys,
    /// By Windows, on every mouse.
    Buttons,
    /// Inside the keyboard that shows.
    Inside,
}

/// All the keys, or the buttons, that do something else: each can go back, and
/// a switch rests the ones of Windows. `inside_of`: what holds the list.
pub fn changed(
    state: &InputState,
    what: Changed,
    inside_of: Div,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let (letters, all) = (&state.letters, &state.keys_of.all);
    let to = |does: &Does| name(letters, *does, at);
    let down = When::Pressed;
    let rows: Vec<(Of, When, String, String)> = match what {
        Changed::Buttons => (all.buttons.iter())
            .map(|(one, does)| {
                let name = text::click_of(*one)[at].into();
                (Of::Button(*one), down, name, to(does))
            })
            .collect(),
        Changed::Keys => (When::ALL.into_iter())
            .flat_map(|when| all.at(when).iter().map(move |one| (when, one)))
            .map(|(when, (key, does))| {
                let mut name = key_name(letters, *key, at);
                if when != down {
                    let moment = text::MOMENTS[when as usize][at].to_lowercase();
                    name = format!("{name} ({moment})");
                }
                (Of::Key(*key), when, name, to(does))
            })
            .collect(),
        Changed::Inside => (wired::changed(state, at).into_iter())
            .map(|(of, from, to)| (of, down, from, to))
            .collect(),
    };
    // The switch also rests the opposite keys, which have a list of their own.
    if rows.is_empty() && (what != Changed::Keys || all.opposites.is_empty()) {
        return None;
    }
    let inside = what == Changed::Inside;
    let on = all.on || inside;
    let toggle = (!inside).then(|| {
        switch(
            "keys-on",
            on,
            move |this, _, cx| edit(this, |all| all.on = !on, cx),
            ui,
            cx,
        )
    });
    let rows = rows.into_iter().map(|(of, when, from, to)| {
        let remove: ClickHandler = Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
            set(this, &[of].into(), when, None, cx);
        }));
        let id = format!("keys-back-{of:?}-{when:?}");
        changed_row(id, from, to, text::BACK[at], remove, ui, cx)
    });
    let rows = h_flex()
        .flex_wrap()
        .gap_2()
        .when(!on, |rows| rows.opacity(0.5))
        .children(rows);
    let which = what as usize;
    let mut words = text::REMAPS_TEXT[which][at].to_string();
    if let Some(sees) = text::REMAPS_SEES.get(which) {
        words = format!("{words} {}", sees[at]);
    }
    let card = inside_of
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .child(
                    headline(IconName::ArrowLeftRight, text::REMAPS[which][at], words, &p)
                        .flex_1()
                        .min_w_0(),
                )
                .children(toggle),
        )
        .child(rows)
        .when(!inside, |card| {
            let pro = settings_store::settings(cx).mode == UiMode::Pro;
            let there = match (pro, state.keys_of.there) {
                (false, _) => 0,
                (true, true) => 1,
                (true, false) => 2,
            };
            let note = format!(
                "{} {}",
                text::REMAPS_ADMIN[there][at],
                text::REMAPS_NOTE[at]
            );
            card.child(
                h_flex()
                    .gap_4()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(p.muted)
                            .child(note),
                    )
                    .children((there == 2).then(|| {
                        button(
                            "keys-there",
                            text::REMAPS_THERE[at],
                            Some(IconName::ShieldCheck),
                            ButtonKind::Secondary,
                            cx.listener(|this, _: &ClickEvent, _, cx| use_there(this, true, cx)),
                            ui,
                            cx,
                        )
                    })),
            )
        });
    Some(card.into_any_element())
}

/// Development builds only: keys that do something else, never saved.
pub fn made_up(state: &mut InputState, of: Of) {
    let all = &mut state.keys_of.all;
    let down = When::Pressed;
    all.set_key(
        down,
        0x3a,
        Some(Does::Keys(Pressed::alone(afla_core::input::ESC))),
    );
    all.set_key(When::Held, 0x3a, Some(Does::Keys(Pressed::alone(0x1d))));
    all.set_key(down, 0x15b, Some(Does::Nothing));
    all.set_key(down, 0x46, Some(Does::Keys(Pressed::alone(MEDIA[3]))));
    all.add_opposites(Pair {
        keys: [0x1e, 0x20],
        wins: afla_core::magnetic::Wins::Last,
    });
    let copy = Pressed {
        ctrl: true,
        ..Pressed::alone(0x2e)
    };
    all.set_button(Button::Back, Some(Does::Keys(copy)));
    state.keys_of.chosen = [of].into();
    state.keys_of.when = When::Held;
}

#[cfg(test)]
mod tests {
    use super::{Button, Does, Pair, Remaps, Settings, said_yes};

    #[test]
    fn a_device_not_supported_waits_for_its_own_yes() {
        let (mut s, none) = (Settings::default(), Remaps::default());
        assert!(!said_yes(&s, &none, false) && !said_yes(&s, &none, true));
        s.keys_by_app = true;
        assert!(said_yes(&s, &none, false) && !said_yes(&s, &none, true));
        s.buttons_by_app = true;
        assert!(said_yes(&s, &none, true));
    }

    #[test]
    fn what_was_already_changed_is_a_yes() {
        let s = Settings::default();
        let mut all = Remaps::default();
        all.set_button(Button::Back, Some(Does::Nothing));
        assert!(said_yes(&s, &all, true) && !said_yes(&s, &all, false));
        all.add_opposites(Pair {
            keys: [0x1e, 0x20],
            wins: afla_core::magnetic::Wins::Last,
        });
        assert!(said_yes(&s, &all, false));
    }
}
