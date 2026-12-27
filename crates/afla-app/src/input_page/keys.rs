//! What a key or a button does in place of its own work. `afla_system::remap`
//! does it, on every keyboard and mouse.

use std::collections::BTreeSet;

use afla_core::remap::{Does, Keys as Pressed, MEDIA, Remaps, SPECIAL};

use super::reel::{self, Back};
use super::*;

/// What is being changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Key(Key),
    Button(Button),
}

#[derive(Default)]
pub struct Keys {
    pub all: Remaps,
    pub chosen: Option<Of>,
    /// Something else is wanted for the chosen one, still to say what.
    picking: bool,
}

impl Keys {
    pub fn leave(&mut self) {
        self.chosen = None;
        self.picking = false;
    }

    pub fn does(&self, of: Of) -> Option<Does> {
        match of {
            Of::Key(key) => self.all.keys.get(&key).copied(),
            Of::Button(button) => self.all.buttons.get(&button).copied(),
        }
    }
}

/// Chooses a key or a button, or leaves the one chosen.
pub fn choose(app: &mut AflaApp, of: Of, cx: &mut Context<AflaApp>) {
    hush(app);
    let keys = &mut app.input.keys_of;
    keys.chosen = (keys.chosen != Some(of)).then_some(of);
    cx.notify();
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
    cx.notify();
}

fn set(app: &mut AflaApp, of: Of, does: Option<Does>, cx: &mut Context<AflaApp>) {
    hush(app);
    edit(
        app,
        |all| match of {
            Of::Key(key) => all.set_key(key, does),
            Of::Button(button) => all.set_button(button, does),
        },
        cx,
    );
    cx.notify();
}

/// A key heard while one is wanted; true when it is enough.
pub fn hear(
    app: &mut AflaApp,
    key: Key,
    down: bool,
    held: &BTreeSet<Key>,
    cx: &mut Context<AflaApp>,
) -> bool {
    let Some(of) = app.input.keys_of.chosen else {
        return true;
    };
    if key == afla_core::input::ESC {
        app.input.keys_of.picking = false;
        return true;
    }
    match Pressed::heard(key, down, held) {
        Some(keys) => {
            set(app, of, Some(Does::Keys(keys)), cx);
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

/// What the chosen key or button does, and all that it can do instead.
pub fn panel(app: &AflaApp, of: Of, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let state = &app.input;
    let letters = &state.letters;
    let does = state.keys_of.does(of);
    let listens = state.hearing == Some(Hearing::Remap);
    let picking = state.keys_of.picking || listens;
    let title = match of {
        Of::Key(key) => text::THE_KEY[at].replace("{key}", &letters.name(key, at)),
        Of::Button(button) => text::click_of(button)[at].into(),
    };
    let words = match does {
        None => text::DOES_OWN[at].into(),
        Some(Does::Nothing) => text::DOES_NOTHING[at].into(),
        Some(does) => text::DOES_THIS[at].replace("{what}", &name(letters, does, at)),
    };
    let now = match does {
        _ if picking => 1,
        None => 0,
        Some(Does::Nothing) => 2,
        Some(_) => 1,
    };
    let this = cx.entity();
    let ways = text::DOES
        .into_iter()
        .enumerate()
        .map(|(way, name)| (way, name[at].into()))
        .collect();
    let ways = segmented("keys-does", ways, now, ui, cx, move |way, cx| {
        this.update(cx, |this, cx| match way {
            0 => set(this, of, None, cx),
            2 => set(this, of, Some(Does::Nothing), cx),
            _ => {
                this.input.keys_of.picking = true;
                cx.notify();
            }
        });
    });
    let head = h_flex()
        .flex_wrap()
        .gap_4()
        .items_center()
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(180.))
                .gap_1()
                .child(section_title(title))
                .child(body_text(words, &p)),
        )
        .child(ways);
    let whole = v_flex().gap_4().child(head);
    if now != 1 {
        return whole;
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
            cx.listener(move |this, _: &ClickEvent, _, cx| set(this, of, Some(to), cx)),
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
                cx.listener(move |this, _: &ClickEvent, _, cx| set(this, of, Some(to), cx)),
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
                cx.listener(move |this, _: &ClickEvent, _, cx| set(this, of, Some(to), cx)),
                ui,
                cx,
            )
        })
        .collect();
    whole
        .child(line(text::NEW_KEY[at], BUTTON, press, &p))
        .children(held)
        .child(line(text::SPECIAL_KEYS[at], CHIPS, chips(special), &p))
        .child(line(text::A_CLICK[at], CHIPS, chips(clicks), &p))
}

fn chips(all: Vec<AnyElement>) -> Div {
    h_flex().flex_wrap().gap_2().children(all)
}

/// All the keys, or the buttons, that do something else: each can go back, and
/// a switch rests them all.
pub fn changed(
    state: &InputState,
    of_mouse: bool,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let (letters, all) = (&state.letters, &state.keys_of.all);
    let rows: Vec<(Of, String, Does)> = if of_mouse {
        (all.buttons.iter())
            .map(|(one, does)| (Of::Button(*one), text::click_of(*one)[at].into(), *does))
            .collect()
    } else {
        (all.keys.iter())
            .map(|(one, does)| (Of::Key(*one), key_name(letters, *one, at), *does))
            .collect()
    };
    if rows.is_empty() {
        return None;
    }
    let on = all.on;
    let toggle = switch(
        "keys-on",
        on,
        move |this, _, cx| edit(this, |all| all.on = !on, cx),
        ui,
        cx,
    );
    let rows = rows.into_iter().map(|(of, from, does)| {
        let remove: ClickHandler =
            Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| set(this, of, None, cx)));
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
            .child(
                div()
                    .text_color(p.accent_text)
                    .child(name(letters, does, at)),
            )
            .child(icon_button(
                format!("keys-back-{of:?}"),
                IconName::X,
                text::BACK[at],
                26.,
                p.raised,
                Some(remove),
                ui,
                cx,
            ))
    });
    let rows = h_flex()
        .flex_wrap()
        .gap_2()
        .when(!on, |rows| rows.opacity(0.5))
        .children(rows);
    let which = usize::from(of_mouse);
    let card = card(&p)
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .child(
                    headline(
                        IconName::ArrowLeftRight,
                        text::REMAPS[which][at],
                        text::REMAPS_TEXT[which][at],
                        &p,
                    )
                    .flex_1()
                    .min_w_0(),
                )
                .child(toggle),
        )
        .child(rows)
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(text::REMAPS_NOTE[at]),
        );
    Some(card.into_any_element())
}

/// Development builds only: keys that do something else, never saved.
pub fn made_up(state: &mut InputState, of: Of) {
    let all = &mut state.keys_of.all;
    all.set_key(0x3a, Some(Does::Keys(Pressed::alone(0x1d))));
    all.set_key(0x15b, Some(Does::Nothing));
    all.set_key(0x46, Some(Does::Keys(Pressed::alone(MEDIA[3]))));
    let copy = Pressed {
        ctrl: true,
        ..Pressed::alone(0x2e)
    };
    all.set_button(Button::Back, Some(Does::Keys(copy)));
    state.keys_of.chosen = Some(of);
}
