//! The Keyboard page: its drawing, what each key does, its lights and its
//! test.

use std::rc::Rc;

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
        KeyboardView::Keys => {
            let inside = (s.keys_inside)
                .then(|| wired::render(app, s, ui, at, window, cx))
                .flatten();
            let what = if inside.is_some() {
                keys::Changed::Inside
            } else {
                keys::Changed::Keys
            };
            let mut blocks = vec![inside.unwrap_or_else(|| keys(app, s, ui, at, window, cx))];
            blocks.extend(keys::changed(&app.input, what, ui, at, cx));
            blocks.push(windows(app, true, ui, at, window, cx));
            blocks.extend(wired::inside(app, ui, at, window, cx));
            let letters = &app.input.letters;
            blocks.push(board::choices(letters, s.board, ui, at, window, cx).into_any_element());
            blocks.push(makers(&app.input, ui, at, cx));
            blocks
        }
        KeyboardView::Depth => magnetic::render(app, ui, at, window, cx),
        KeyboardView::Lights => {
            let mut blocks = vec![lights::render(app, s, ui, at, window, cx).into_any_element()];
            blocks.extend(key_colors::render(app, s, ui, at, window, cx));
            blocks.push(makers(&app.input, ui, at, cx));
            blocks
        }
        KeyboardView::Test => test(&app.input, s.board, ui, at, window, cx),
    }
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
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let state = &app.input;
    let rows = state.letters.rows(s.board);
    let on = state.keys_of.all.on;
    let drawing = board::draw(&state.letters, &rows, window, at, &p, |key| {
        // It works inside the keyboard: Windows never hears it.
        if key == afla_core::board::FN {
            return Skin::away(&p);
        }
        let of = Of::Key(key);
        let does = state.keys_of.does(of).filter(|_| on);
        let color = p.accent_text;
        let skin = Skin {
            note: does.map(|does| (keys::note(&state.letters, does, at), color)),
            on_click: Some(Rc::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                keys::choose(this, of, cx);
            }))),
            ..Skin::plain(key, &p)
        };
        if state.keys_of.chosen == Some(of) {
            skin.chosen(&p)
        } else {
            skin
        }
    });
    let chosen = (state.keys_of.chosen).filter(|of| matches!(of, Of::Key(_)));
    let places = wired::places(app, s, ui, at, cx);
    card(&p)
        .gap_5()
        .child(headline(
            IconName::Keyboard,
            name(&state.names.keyboards, text::BOARD[at]),
            text::KEYS_HINT[at],
            &p,
        ))
        .children(places)
        .child(drawing)
        .children(chosen.map(|of| keys::panel(app, of, ui, at, cx)))
        .into_any_element()
}

/// The names the devices give themselves; `other` when they don't.
pub fn name(names: &[String], other: &str) -> String {
    match names {
        [] => other.into(),
        names => names.join(" · "),
    }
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
    let board = board::draw(&state.letters, &rows, window, at, &p, tried);
    let others: Vec<Div> = test
        .keys
        .keys()
        .filter(|key| !afla_core::board::has(&rows, **key))
        .map(|key| badge(state.letters.name(*key, at), Tone::Neutral, &p))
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
        });
    vec![hero.into_any_element(), grid.into_any_element()]
}
