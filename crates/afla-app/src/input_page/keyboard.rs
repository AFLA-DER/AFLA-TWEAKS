//! The Keyboard page: its drawing, what each key does, its lights and its
//! test.

use std::rc::Rc;

use afla_core::remap::When;

use afla_core::board::Switches;

use super::board::Skin;
use super::keys::Of;
use super::*;

pub fn render(
    app: &mut AflaApp,
    s: &Settings,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    match shown(app, s) {
        _ if app.input.testing => test(&app.input, s.board, ui, at, window, cx),
        KeyboardView::Keys => {
            let inside = (s.keys_inside)
                .then(|| wired::render(app, s, ui, at, window, cx))
                .flatten();
            let what = if inside.is_some() {
                keys::Changed::Inside
            } else {
                keys::Changed::Keys
            };
            lights::follow(app, cx);
            let own = own_keys::render(app, false, ui, at, window, cx);
            let mut blocks: Vec<_> = unknown(app, ui, at, cx).into_iter().collect();
            blocks.push(inside.unwrap_or_else(|| keys(app, s, ui, at, window, cx)));
            blocks.extend(keys::changed(&app.input, what, card(&ui.p), ui, at, cx));
            if what == keys::Changed::Keys && !keys::needs_a_yes(app, cx) {
                blocks.push(keys::opposite(app, ui, at, cx));
            }
            blocks.push(windows(app, true, ui, at, window, cx));
            blocks.extend(own);
            blocks.extend(wired::inside(app, ui, at, window, cx));

            blocks
        }
        KeyboardView::Depth => magnetic::render(app, ui, at, window, cx),
        KeyboardView::Lights => {
            let own = own_keys::render(app, true, ui, at, window, cx);
            let mut blocks = Vec::new();
            // Nothing to say about the others when this one has its lights.
            lights::follow(app, cx);
            if own.is_none() || app.input.lights.is_there() {
                blocks.push(lights::render(app, s, ui, at, window, cx).into_any_element());
            }
            blocks.extend(own);
            blocks.extend(key_colors::render(app, s, ui, at, window, cx));

            blocks
        }
    }
}

/// Says that nothing inside this keyboard can be set. Not of a laptop's: it
/// has nothing to set but its lights, which have their own tab.
fn unknown(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    is_unknown(&app.input).then(|| {
        let ask = keys::needs_a_yes(app, cx).then(|| keys::ask(app, ui, at, cx));
        card(&ui.p)
            .gap_5()
            .child(attention(text::BOARD_NOT_YET[at], &ui.p))
            .children(ask)
            .child(tell_us("board-tell-us", text::TELL_US, ui, at, cx))
            .into_any_element()
    })
}

pub fn is_unknown(state: &InputState) -> bool {
    let (lights, wired, magnetic) = (&state.lights, &state.wired, &state.magnetic);
    let heard = state.own.heard && lights.heard && wired.heard && magnetic.heard;
    let there =
        state.own.is_there() || lights.is_there() || wired.is_there() || magnetic.is_there();
    let own = |name: &String| !afla_core::board::of_laptop(name);
    heard && !there && state.names.keyboards.iter().any(own)
}

/// The part to show: the depth of the keys is only for a keyboard that has it.
pub fn shown(app: &AflaApp, s: &Settings) -> KeyboardView {
    match s.keyboard_view {
        KeyboardView::Depth if !app.input.magnetic.is_there() => KeyboardView::Keys,
        view => view,
    }
}

/// The keyboard to click on, and what the chosen key does.
fn keys(
    app: &mut AflaApp,
    s: &Settings,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let state = &app.input;
    let rows = state.letters.rows(s.board);
    let on = state.keys_of.all.on;
    let drawing = board::draw(&state.letters, &rows, window, at, &p, cx, |key, cx| {
        // It works inside the keyboard: Windows never hears it.
        if key == afla_core::board::FN {
            return Skin::away(&p);
        }
        let of = Of::Key(key);
        // What it does pressed or, after some dots, held or let go of.
        let notes = When::ALL.into_iter().filter(|_| on).find_map(|when| {
            let does = state.keys_of.does(of, when)?;
            let dots = if when == When::Pressed { "" } else { "…" };
            Some(format!("{dots}{}", keys::note(&state.letters, does, at)))
        });
        let skin = Skin {
            note: notes.map(|note| (note, p.accent_text)),
            on_click: Some(Rc::new(cx.listener(
                move |this, event: &ClickEvent, _, cx| {
                    keys::choose(this, of, board::adds(event.modifiers()), cx);
                },
            ))),
            on_right: Some(keys::right_click(of, cx)),
            ..Skin::plain(key, &p)
        };
        if state.keys_of.chosen.contains(&of) {
            skin.chosen(&p)
        } else {
            skin
        }
    });
    let panel = keys::panel(app, ui, at, window, cx);
    let places = wired::places(app, s, ui, at, cx);
    card(&p)
        .gap_5()
        .child(headline(
            IconName::Keyboard,
            name(&state.names.keyboards, at),
            text::KEYS_HINT[at],
            &p,
        ))
        .children(places)
        .child(board::sweeps(drawing, rows, sweep, cx))
        .children(panel)
        .into_any_element()
}

/// The keys of a rectangle on the drawing.
fn sweep(app: &mut AflaApp, keys: Vec<Key>, adds: bool, cx: &mut Context<AflaApp>) {
    let keys = keys.into_iter().filter(|key| *key != afla_core::board::FN);
    keys::choose_many(app, keys.map(Of::Key), adds, cx);
}

/// The names the keyboards give themselves, except the one of a laptop.
fn name(names: &[String], at: usize) -> String {
    let names = names
        .iter()
        .map(|name| match afla_core::board::of_laptop(name) {
            true => text::BOARD_LAPTOP[at],
            false => name,
        });
    joined(&names.collect::<Vec<_>>(), text::BOARD[at])
}

/// What the page's options hold: how the keyboard is made.
pub fn options(
    app: &AflaApp,
    s: &Settings,
    ui: &Ui,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let told = if app.input.magnetic.is_there() {
        Some(Switches::Magnetic)
    } else {
        Switches::told(
            &app.input.names.keyboards,
            afla_system::power::has_battery(),
        )
    };
    let at = s.language as usize;
    board::choices(&app.input.letters, s.board, told, ui, at, window, cx)
}

fn test(
    state: &InputState,
    chosen: Board,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let p = ui.p;
    let test = &state.keys;
    let on = state.hearing == Some(Hearing::Keys);
    let words = if on { text::KEYS_ON } else { text::KEYS_TEXT };
    let rows = state.letters.rows(chosen);
    let tried = board::tried(test, p);
    let board = board::draw(&state.letters, &rows, window, at, &p, cx, tried);
    // Not every drawing has Fn: it shows here before it is pressed too.
    let mut others: Vec<Key> = test.keys.keys().copied().collect();
    if !others.contains(&afla_core::board::FN) {
        others.push(afla_core::board::FN);
    }
    let others: Vec<Div> = (others.into_iter())
        .filter(|key| !afla_core::board::has(&rows, *key))
        .map(|key| {
            let tone = match test.keys.contains_key(&key) {
                _ if test.held.contains(&key) => Tone::Accent,
                true => Tone::Success,
                false => Tone::Neutral,
            };
            badge(state.letters.name(key, at), tone, &p)
        })
        .collect();
    let bounced: Vec<String> = test
        .bounces()
        .map(|(key, times)| {
            let name = state.letters.name(key, at);
            format!("{name} × {times}")
        })
        .collect();
    let last = state
        .last_key
        .map_or("–".to_string(), |key| state.letters.name(key, at));
    let bad = !bounced.is_empty();
    let grid = fitting_grid("input-keys", 3, 220., cx)
        .gap_4()
        .child(tile(
            text::LAST_KEY[at],
            last,
            Some(format!("{}: {}", text::TRIED[at], test.keys.len()).into()),
            false,
            &p,
        ))
        .child(tile(
            text::TOGETHER_MOST[at],
            test.together.to_string(),
            Some(
                format!(
                    "{}: {}. {}",
                    text::TOGETHER_NOW[at],
                    test.held.len(),
                    text::TOGETHER_TEXT[at]
                )
                .into(),
            ),
            false,
            &p,
        ))
        .child(tile(
            text::BOUNCES[at],
            if bad {
                bounced.join(", ")
            } else {
                text::BOUNCES_NONE[at].to_string()
            },
            Some(text::BOUNCES_TEXT[at].into()),
            bad,
            &p,
        ));
    let used = !test.keys.is_empty();
    let hero = card(&p)
        .gap_5()
        .child(test_head(state, Hearing::Keys, words[at], used, ui, at, cx))
        .child(board)
        .when(!others.is_empty(), |card| {
            card.child(line(
                text::OTHER_KEYS[at],
                CHIPS,
                h_flex().flex_wrap().gap_2().children(others),
                &p,
            ))
        })
        .child(body_text(text::FN_TEXT[at], &p));
    vec![hero.into_any_element(), grid.into_any_element()]
}

#[cfg(test)]
mod tests {
    use super::{InputState, is_unknown, wired};

    #[test]
    fn a_keyboard_is_unknown_only_after_looking_and_never_a_laptop_s() {
        let mut state = InputState::default();
        state.names.keyboards = vec!["Keychron K8 Pro".into()];
        assert!(!is_unknown(&state));
        state.lights.heard = true;
        state.own.heard = true;
        state.wired.heard = true;
        state.magnetic.heard = true;
        assert!(is_unknown(&state));
        state.names.keyboards = vec!["N-KEY Device".into()];
        assert!(!is_unknown(&state));
        wired::made_up(&mut state);
        state.names.keyboards = vec!["Keychron K8 Pro".into()];
        assert!(!is_unknown(&state));
    }
}
