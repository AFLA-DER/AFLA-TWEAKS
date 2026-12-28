//! What the keys do inside the keyboard, for the ones VIA can set up, and what
//! one maker's let change of themselves. It stays in the keyboard, on every PC.

use std::collections::BTreeMap;
use std::rc::Rc;

use afla_core::board::Row;
use afla_core::key_inside::{Inside, values};
use afla_core::keymap::{KNOB, Keymap, Means, Place};
use afla_core::remap::Does;
use afla_system::hid::Trouble;
use afla_system::via;

use super::board::{Letters, OnClick, Skin};
use super::keys::Of;
use super::reel::{self, Back, Look, Target, Told};
use super::*;

/// The keys and the values of the keyboards among the originals.
pub const PREFIX: &str = "keymap/";
pub const INSIDE: &str = "keyboard/";

/// What the keys did before they changed, by layer and place.
type Was = BTreeMap<(u8, Place), u16>;

struct One {
    board: via::Board,
    was: Was,
    /// Which key of the drawing each place is.
    seats: BTreeMap<Place, Key>,
}

#[derive(Default)]
pub struct Boards {
    pub asked: bool,
    /// The answer came, whatever it was.
    pub heard: bool,
    all: Vec<One>,
    /// The one that shows, by its place.
    open: usize,
    /// The layer that shows; none for the keys alone.
    layer: Option<u8>,
    /// A change is on its way.
    busy: bool,
}

impl Boards {
    pub fn is_there(&self) -> bool {
        self.one().is_some()
    }

    fn one(&self) -> Option<&One> {
        self.all.get(self.open).or(self.all.first())
    }

    fn layer(&self) -> u8 {
        let base = || self.one().map_or(0, |one| one.board.keymap.base);
        self.layer.unwrap_or_else(base)
    }

    fn took(&mut self, all: Vec<via::Board>) {
        self.busy = false;
        self.heard = true;
        self.all = (all.into_iter())
            .map(|board| {
                let was = was(&board.id);
                One {
                    seats: seats(&board.keymap, &was),
                    board,
                    was,
                }
            })
            .collect();
    }

    /// What a key means now, and whether it always did.
    pub fn means(&self, layer: u8, place: Place) -> Option<(Means, bool)> {
        let one = self.one()?;
        let map = &one.board.keymap;
        let means = map.codes.means(map.at(layer, place)?);
        Some((means, !one.was.contains_key(&(layer, place))))
    }

    /// The layer Fn opens.
    fn over(&self) -> Option<u8> {
        self.one()?.board.keymap.over()
    }

    fn seat(&self, place: Place) -> Option<Key> {
        self.one()?.seats.get(&place).copied()
    }

    /// The name of a key, with its layer when it is not the one of the keys
    /// alone.
    pub fn title(&self, letters: &Letters, layer: u8, place: Place, at: usize) -> String {
        let name = place_name(letters, self.seat(place), place, at);
        match self.one() {
            Some(one) if self.over() == Some(layer) && one.board.keymap.base != layer => {
                format!("Fn + {name}")
            }
            Some(one) if one.board.keymap.base != layer => {
                let layer = layer_name(&one.board.keymap, layer, at);
                format!("{name} ({})", layer.to_lowercase())
            }
            _ => name,
        }
    }
}

fn was(id: &str) -> Was {
    let prefix = format!("{PREFIX}{id}/");
    settings_store::originals()
        .under(&prefix)
        .filter_map(|(rest, was)| match was {
            Some(Original::Number(was)) => Some((place_of(rest)?, *was as u16)),
            _ => None,
        })
        .collect()
}

/// Which key of the drawing each place is: the one it was before any change.
fn seats(map: &Keymap, was: &Was) -> BTreeMap<Place, Key> {
    let base = map.places().filter_map(|place| {
        let now = || map.at(map.base, place);
        Some((place, was.get(&(map.base, place)).copied().or_else(now)?))
    });
    map.codes.seats(base)
}

pub fn seats_of(id: &str, map: &Keymap) -> BTreeMap<Place, Key> {
    seats(map, &was(id))
}

/// A layer and a place, as the originals write them.
fn place_of(text: &str) -> Option<(u8, Place)> {
    let mut numbers = text.split('.').map(str::parse);
    let mut next = || numbers.next()?.ok();
    Some((next()?, (next()?, next()?)))
}

/// Fn, a knob and the like have no key on the drawing.
pub fn place_name(letters: &Letters, key: Option<Key>, (row, column): Place, at: usize) -> String {
    match (key, row.checked_sub(KNOB)) {
        (Some(key), _) => letters.name(key, at),
        (None, None) => text::KEY_AT[at]
            .replace("{row}", &(row + 1).to_string())
            .replace("{column}", &(column + 1).to_string()),
        (None, Some(knob)) => {
            let way = text::KNOB_WAYS[usize::from(column.min(1))][at];
            let number = if knob == 0 {
                String::new()
            } else {
                format!(" {}", knob + 1)
            };
            way.replace("{n}", &number)
        }
    }
}

fn layer_name(map: &Keymap, layer: u8, at: usize) -> String {
    if layer == map.base {
        text::LAYER_ALONE[at].into()
    } else if Some(layer) == map.over() {
        text::LAYER_FN[at].into()
    } else {
        text::LAYER_NUMBER[at].replace("{n}", &(layer + 1).to_string())
    }
}

/// Reads the keyboards the first time the page needs them.
pub fn follow(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if !app.input.wired.asked {
        read(app, cx);
    }
}

fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.wired.asked = true;
    let task = (cx.background_executor()).spawn(async { via::boards() });
    cx.spawn(async move |this, cx| {
        let all = task.await;
        let _ = this.update(cx, |this, cx| {
            this.input.wired.took(all);
            reel::settled(cx);
            cx.notify();
        });
    })
    .detach();
}

pub fn trouble(trouble: Trouble, at: usize) -> String {
    match trouble {
        Trouble::Failed(error) => error,
        Trouble::Asleep => text::MAGNETIC_GONE[at].into(),
        _ => text::LIGHT_REFUSED[at].into(),
    }
}

/// A key of a layer, and the code of what it does.
pub type Coded = (u8, Place, u16);

/// Gives some keys of the keyboard that shows something to do; none for what
/// they always did.
pub fn set(
    app: &mut AflaApp,
    keys: &[(u8, Place)],
    means: Option<Means>,
    cx: &mut Context<AflaApp>,
) {
    let Some(one) = app.input.wired.one() else {
        return;
    };
    let codes = one.board.keymap.codes;
    let code = means.map(|means| codes.code_of(means));
    if code == Some(None) {
        let words = text::KEY_UNKNOWN[crate::i18n::at(cx)];
        settings_store::show_notice(cx, words.into(), false);
        return;
    }
    let coded = keys.iter().filter_map(|(layer, place)| {
        let was = || one.was.get(&(*layer, *place)).copied();
        Some((*layer, *place, code.flatten().or_else(was)?))
    });
    let coded = coded.collect();
    put(app, coded, cx);
}

pub fn put(app: &mut AflaApp, mut keys: Vec<Coded>, cx: &mut Context<AflaApp>) -> Told {
    let at = crate::i18n::at(cx);
    let state = &app.input.wired;
    let Some(one) = state.one() else {
        return Told::Done;
    };
    if state.busy {
        return Told::Busy;
    }
    let map = &one.board.keymap;
    keys.retain(|(layer, place, code)| map.at(*layer, *place).is_some_and(|now| now != *code));
    let before: Vec<Coded> = (keys.iter())
        .filter_map(|(layer, place, _)| Some((*layer, *place, map.at(*layer, *place)?)))
        .collect();
    let title = match keys[..] {
        [] => return Told::Done,
        [(layer, place, _)] => {
            let name = state.title(&app.input.letters, layer, place, at);
            text::THE_KEY[at].replace("{key}", &name)
        }
        _ => text::KEYS_CHOSEN[at].replace("{n}", &keys.len().to_string()),
    };
    let id = one.board.id.clone();
    reel::remember(title.clone(), None, Back::Wired(before.clone()), cx);
    app.input.wired.busy = true;
    let number = |code: u16| Some(Original::Number(code.into()));
    let job = move || {
        for ((layer, place, code), (_, _, before)) in keys.into_iter().zip(before) {
            let (row, column) = place;
            let key = format!("{PREFIX}{id}/{layer}.{row}.{column}");
            change_with_original(&key, number(before), number(code), || {
                via::change(&id, layer, place, code).map_err(|error| trouble(error, at))
            })?;
        }
        Ok(())
    };
    in_background(job, None, title, read, cx);
    Told::Sent
}

/// Changes one of the values the keyboard keeps of itself.
pub fn set_inside(app: &mut AflaApp, which: Inside, value: u32, cx: &mut Context<AflaApp>) -> Told {
    let at = crate::i18n::at(cx);
    let state = &mut app.input.wired;
    let Some((id, before)) = (state.one())
        .and_then(|one| Some((one.board.id.clone(), one.board.inside.get(&which)?.value)))
    else {
        return Told::Done;
    };
    if state.busy {
        return Told::Busy;
    }
    if before == value {
        return Told::Done;
    }
    state.busy = true;
    let name = text::inside(which)[at];
    // A switch has no button of its own to go back.
    let target = (which != Inside::Together).then_some(Target::Inside(which));
    reel::remember(name, target, Back::Inside(which, before), cx);
    let key = format!("{INSIDE}{id}/{}", which.key());
    let number = |value| Some(Original::Number(value));
    let job = move || {
        change_with_original(&key, number(before), number(value), || {
            via::change_inside(&id, which, value).map_err(|error| trouble(error, at))
        })
    };
    in_background(job, None, format!("{name}: {before} → {value}"), read, cx);
    Told::Sent
}

/// Puts back a key or a value of a keyboard, by its key in the originals.
pub fn undo(key: &str, at: usize) -> Result<(), String> {
    let originals = settings_store::originals();
    let Some(Some(Original::Number(value))) = originals.get(key) else {
        return Err("no original".into());
    };
    let parts = |prefix| key.strip_prefix(prefix)?.split_once('/');
    if let Some((id, rest)) = parts(PREFIX) {
        let (layer, place) = place_of(rest).ok_or("no such key")?;
        via::change(id, layer, place, *value as u16)
    } else {
        let (id, rest) = parts(INSIDE).ok_or("no such keyboard")?;
        let which = Inside::from_key(rest).ok_or("no such value")?;
        via::change_inside(id, which, *value)
    }
    .map_err(|error| trouble(error, at))?;
    settings_store::edit_originals(|all| all.forget(key))
}

/// What a changed key or value is called, from its key without the `prefix`.
pub fn change_title(prefix: &str, rest: &str, at: usize) -> String {
    let last = rest.rsplit('/').next().unwrap_or(rest);
    if prefix == INSIDE {
        let which = Inside::from_key(last);
        return which.map_or(rest, |which| text::inside(which)[at]).into();
    }
    let Some((layer, place)) = place_of(last) else {
        return rest.into();
    };
    // Its name on the drawing takes the whole keyboard: this is enough to find
    // it.
    let name = place_name(&Letters::default(), None, place, at);
    let layer = text::LAYER_NUMBER[at].replace("{n}", &(layer + 1).to_string());
    format!("{}: {name}, {}", text::WIRED_KEY[at], layer.to_lowercase())
}

/// What a key means, in full.
pub fn name(state: &InputState, means: Means, at: usize) -> String {
    match means {
        Means::Does(does) => keys::name(&state.letters, does, at),
        Means::Layer(layer) if Some(layer) == state.wired.over() => "Fn".into(),
        Means::Layer(layer) => text::LAYER_NUMBER[at].replace("{n}", &(layer + 1).to_string()),
        Means::Below => text::AS_ALONE[at].into(),
        Means::Other(_) => text::KEYBOARD_OWN[at].into(),
    }
}

/// The same on a drawn key; none when its sign says it already.
fn note(state: &InputState, key: Option<Key>, means: Means, at: usize) -> Option<String> {
    match means {
        Means::Below => None,
        Means::Layer(_) if key == Some(afla_core::board::FN) => None,
        Means::Does(Does::Keys(keys)) if Some(keys.key) == key && !keys.is_held() => None,
        Means::Does(does) => Some(keys::note(&state.letters, does, at)),
        Means::Layer(_) => Some(name(state, means, at)),
        Means::Other(_) => Some(text::KEYBOARD_OWN_SHORT[at].into()),
    }
}

/// Where the changes go: Windows, for every keyboard, or inside one of them.
/// None when no keyboard can keep them.
pub fn places(
    app: &AflaApp,
    s: &Settings,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let state = &app.input.wired;
    if !state.is_there() {
        return None;
    }
    let mut all: Vec<(Option<usize>, SharedString)> = vec![(None, "Windows".into())];
    for (place, one) in state.all.iter().enumerate() {
        let name = if one.board.name.is_empty() {
            text::BOARD[at].into()
        } else {
            one.board.name.clone().into()
        };
        all.push((Some(place), name));
    }
    let open = s.keys_inside.then(|| state.open.min(state.all.len() - 1));
    let this = cx.entity();
    let chooser = segmented("keys-where", all, open, ui, cx, move |open, cx| {
        this.update(cx, |this, _| {
            this.input.keys_of.leave();
            this.input.wired.layer = None;
            if let Some(open) = open {
                this.input.wired.open = open;
            }
        });
        reel::forget_if(cx, |target| matches!(target, Target::Inside(_)));
        settings_store::save_view(cx, |s| s.keys_inside = open.is_some());
    });
    Some(line(text::KEYS_WHERE[at], CHOICES, chooser, &ui.p))
}

/// The layers worth showing: the empty ones only when they are in use.
fn layers(map: &Keymap) -> Vec<u8> {
    let mut all = vec![map.base];
    all.extend(map.over());
    let used = |layer: &u8| {
        let layer = &map.layers[usize::from(*layer)];
        layer.iter().any(|code| *code > 1)
    };
    let others = (0..map.layers.len() as u8).filter(|layer| !all.contains(layer) && used(layer));
    let others: Vec<u8> = others.collect();
    all.extend(others);
    all
}

/// The keyboard to click on, and what the chosen key does inside it.
pub fn render(
    app: &AflaApp,
    s: &Settings,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let state = &app.input;
    let one = state.wired.one()?;
    let map = &one.board.keymap;
    let layer = state.wired.layer();
    let rows = state.letters.rows(Board {
        size: one.board.size.unwrap_or(s.board.size),
        ..s.board
    });
    let all = layers(map)
        .into_iter()
        .map(|layer| (layer, layer_name(map, layer, at).into()))
        .collect::<Vec<_>>();
    let this = cx.entity();
    let chooser = (all.len() > 1).then(|| {
        let chooser = segmented("keys-layer", all, layer, ui, cx, move |layer, cx| {
            this.update(cx, |this, cx| {
                this.input.keys_of.leave();
                this.input.wired.layer = Some(layer);
                cx.notify();
            });
        });
        line(text::KEYS_LAYER[at], CHOICES, chooser, &p)
    });
    let chosen = &state.keys_of.chosen;
    let find =
        |wanted: Key| (one.seats.iter()).find_map(|(at, key)| (*key == wanted).then_some(*at));
    let click = |place: Place, cx: &mut Context<AflaApp>| -> OnClick {
        Rc::new(cx.listener(move |this, event: &ClickEvent, _, cx| {
            let adds = board::adds(event.modifiers());
            keys::choose(this, Of::Wired(layer, place), adds, cx);
        }))
    };
    let drawing = board::draw(&state.letters, &rows, window, at, &p, cx, |key, cx| {
        let Some((place, (means, own))) =
            find(key).and_then(|place| Some((place, state.wired.means(layer, place)?)))
        else {
            // This keyboard doesn't have it.
            return Skin::away(&p);
        };
        let color = if own { p.muted } else { p.accent_text };
        let skin = Skin {
            note: note(state, Some(key), means, at).map(|note| (note, color)),
            on_click: Some(click(place, cx)),
            on_right: Some(keys::right_click(Of::Wired(layer, place), cx)),
            ..Skin::plain(key, &p)
        };
        if chosen.contains(&Of::Wired(layer, place)) {
            skin.chosen(&p)
        } else {
            skin
        }
    });
    let places = map
        .places()
        .map(|place| (place, one.seats.get(&place).copied()));
    let others = others(
        &state.letters,
        &rows,
        places,
        |place| chosen.contains(&Of::Wired(layer, place)),
        |place, cx| click(place, cx),
        ui,
        at,
        cx,
    );
    let panel = keys::panel(app, ui, at, window, cx);
    let where_ = self::places(app, s, ui, at, cx);
    Some(
        card(&p)
            .gap_5()
            .child(headline(
                IconName::Keyboard,
                text::KEYS_INSIDE[at],
                text::WIRED_TEXT[at],
                &p,
            ))
            .child(v_flex().gap_3().children(where_).children(chooser))
            .child(board::sweeps(drawing, rows, sweep, cx))
            .children(others)
            .children(panel)
            .when(state.wired.busy, |card| card.opacity(0.85))
            .into_any_element(),
    )
}

/// The keys of a rectangle on the drawing, in the layer that shows.
fn sweep(app: &mut AflaApp, keys: Vec<Key>, adds: bool, cx: &mut Context<AflaApp>) {
    let state = &app.input.wired;
    let layer = state.layer();
    let seats = state.one().into_iter().flat_map(|one| &one.seats);
    let these = seats.filter(|(_, key)| keys.contains(key));
    let these: Vec<Of> = these.map(|(place, _)| Of::Wired(layer, *place)).collect();
    keys::choose_many(app, these, adds, cx);
}

/// The keys the drawing doesn't have: the knob, one with a sign of its own and
/// the like.
#[expect(clippy::too_many_arguments, reason = "one part of two drawings")]
pub fn others(
    letters: &Letters,
    rows: &[Row],
    places: impl Iterator<Item = (Place, Option<Key>)>,
    chosen: impl Fn(Place) -> bool,
    click: impl Fn(Place, &mut Context<AflaApp>) -> OnClick,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let mut all = Vec::new();
    for (place, key) in places {
        if key.is_some_and(|key| afla_core::board::has(rows, key)) {
            continue;
        }
        let (row, column) = place;
        let click = click(place, cx);
        all.push(small_button(
            format!("key-at-{row}-{column}"),
            place_name(letters, key, place, at),
            None,
            ButtonKind::Choice(chosen(place)),
            move |event: &ClickEvent, window: &mut Window, cx: &mut App| click(event, window, cx),
            ui,
            cx,
        ));
    }
    let chips = h_flex().flex_wrap().gap_2();
    (!all.is_empty()).then(|| line(text::OTHER_KEYS[at], CHIPS, chips.children(all), &ui.p))
}

/// What only a keyboard can do: the keys of another layer, or the same as the
/// key alone.
pub fn only_here(state: &InputState, layer: u8) -> Vec<Means> {
    let map = state.wired.one().map(|one| &one.board.keymap);
    let over = map.and_then(Keymap::over).map(Means::Layer);
    let below = map.is_some_and(|map| map.base != layer);
    below
        .then_some(Means::Below)
        .into_iter()
        .chain(over)
        .collect()
}

/// The keys changed inside the keyboard that shows.
pub fn changed(state: &InputState, at: usize) -> Vec<(Of, String, String)> {
    let Some(one) = state.wired.one() else {
        return Vec::new();
    };
    (one.was.keys())
        .filter_map(|(layer, place)| {
            let (means, _) = state.wired.means(*layer, *place)?;
            Some((
                Of::Wired(*layer, *place),
                state.wired.title(&state.letters, *layer, *place, at),
                name(state, means, at),
            ))
        })
        .collect()
}

/// What the keyboard lets change of itself.
pub fn inside(
    app: &mut AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let board = &app.input.wired.one()?.board;
    if board.inside.is_empty() {
        return None;
    }
    let (title, all) = (board.name.clone(), board.inside.clone());
    let mut grid = tuners("keyboard-inside", cx);
    for (which, now) in all {
        let name = text::inside(which)[at];
        let icon = match which {
            Inside::Rate => IconName::Gauge,
            Inside::Wait => IconName::Timer,
            Inside::Together => IconName::Layers,
            Inside::Lights => IconName::Sun,
            Inside::Sleep => IconName::Moon,
        };
        let control = if which == Inside::Together {
            let on = now.value != 0;
            let turn = move |this: &mut AflaApp, _: &mut Window, cx: &mut Context<AflaApp>| {
                set_inside(this, which, u32::from(!on), cx);
            };
            Control::Beside(switch("keyboard-together", on, turn, ui, cx))
        } else {
            let look = Look {
                name,
                values: values(which, now),
                now: now.value,
                exact: false,
                show: &|value| match which {
                    Inside::Rate => format!("{value} Hz"),
                    Inside::Wait if value == 0 => text::OFF[at].into(),
                    Inside::Wait => format!("{value} ms"),
                    _ => device::lasts(value),
                },
            };
            let turned = reel::render(Target::Inside(which), look, ui, at, window, cx);
            Control::Below(turned.into_any_element())
        };
        grid = grid.child(tuner(
            icon,
            name,
            text::inside_text(which)[at],
            control,
            None,
            &p,
        ));
    }
    Some(
        card(&p)
            .gap_5()
            .child(headline(
                IconName::SlidersHorizontal,
                text::INSIDE_TITLE[at].replace("{name}", &title),
                text::INSIDE_TEXT[at],
                &p,
            ))
            .child(grid)
            .into_any_element(),
    )
}

/// Development builds only: a keyboard that isn't there, wired as its drawing.
/// The knob is at the end of the first row.
pub fn made_up_map(size: afla_core::board::Size) -> Keymap {
    use afla_core::keymap::{Codes, plain};
    let codes = Codes::of(12).expect("a known version");
    let (rows, columns) = (6, 21);
    let count = usize::from(rows) * usize::from(columns);
    let (mut base, mut over) = (vec![0; count], vec![0; count]);
    let drawing = afla_core::board::rows(size, afla_core::board::Shape::Iso);
    for (row, line) in drawing.iter().enumerate() {
        let real = line.iter().filter(|(key, _)| *key != 0);
        for (column, (key, _)) in real.enumerate() {
            let at = row * usize::from(columns) + column;
            base[at] = match *key {
                afla_core::board::FN => codes.code_of(Means::Layer(3)),
                key => plain(key),
            }
            .unwrap_or(0);
            over[at] = 1;
        }
    }
    // The lights on the letters under Fn, as on many keyboards.
    for at in 0..4 {
        over[2 * usize::from(columns) + at] = 0x7820 + at as u16;
    }
    let knobs = (0..4)
        .flat_map(|layer| [(0, 0xaa), (1, 0xa9)].map(|(way, code)| ((layer, (KNOB, way)), code)));
    Keymap {
        rows,
        columns,
        codes,
        base: 2,
        layers: vec![base.clone(), over.clone(), base, over],
        knobs: knobs.collect(),
    }
}

/// Development builds only.
pub fn made_up(state: &mut InputState) {
    use afla_core::remap::{Keys, MEDIA};
    let size = afla_core::board::Size::SeventyFive;
    let mut map = made_up_map(size);
    let mut was = Was::new();
    let own = seats(&map, &was);
    let mut change = |layer, key, means| {
        let place = own.iter().find(|(_, one)| **one == key).map(|(at, _)| *at);
        let place = place.expect("a key of the drawing");
        was.extend(map.at(layer, place).map(|code| ((layer, place), code)));
        map.put(layer, place, map.codes.code_of(means).unwrap_or(0));
        place
    };
    change(2, 0x3a, Means::Does(Does::Keys(Keys::alone(0x1d))));
    change(3, 0x3f, Means::Does(Does::Keys(Keys::alone(MEDIA[3]))));
    let chosen = change(2, 0x152, Means::Does(Does::Nothing));
    let inside = [
        (Inside::Rate, 8000, 0b1011),
        (Inside::Wait, 5, 4),
        (Inside::Together, 1, 0),
        (Inside::Lights, 600, 1800),
        (Inside::Sleep, 1800, 600),
    ];
    let inside =
        inside.map(|(one, value, other)| (one, afla_core::key_inside::Now::new(value, other)));
    state.wired = Boards {
        asked: true,
        all: vec![One {
            seats: own,
            board: via::Board {
                name: "Keychron K2 HE".into(),
                id: "3434-0e20".into(),
                keymap: map,
                size: Some(size),
                inside: inside.into(),
            },
            was,
        }],
        ..Default::default()
    };
    state.keys_of.chosen = [Of::Wired(2, chosen)].into();
}

#[cfg(test)]
mod tests {
    use super::*;
    // GPUI has a `test` of its own among what the page uses.
    use afla_core::board::FN;
    use core::prelude::v1::test;

    #[test]
    fn a_key_keeps_its_seat_when_it_changes() {
        let mut state = InputState::default();
        made_up(&mut state);
        let one = &state.wired;
        let caps = one.one().expect("a keyboard").seats.iter();
        let (place, _) = caps
            .into_iter()
            .find(|(_, key)| **key == 0x3a)
            .expect("caps");
        let (means, own) = one.means(2, *place).expect("a meaning");
        assert!(!own);
        assert_eq!(name(&state, means, 1), "Ctrl");
        // Its place on the drawing comes from what it did before.
        let map = &one.one().expect("a keyboard").board.keymap;
        assert_eq!(seats(map, &one.one().expect("a keyboard").was)[place], 0x3a);
        // Without it, it's the key it is now, and the real one has no place.
        let alone = seats(map, &Was::new());
        assert_eq!(alone[place], 0x1d);
        assert_eq!(alone.values().filter(|key| **key == 0x1d).count(), 1);
        assert_eq!(layers(map), [2, 3, 0, 1]);
        assert!(
            one.one()
                .is_some_and(|one| one.seats.values().any(|key| *key == FN))
        );
        assert_eq!(changed(&state, 1).len(), 3);
    }

    #[test]
    fn a_place_comes_back_from_the_originals() {
        assert_eq!(place_of("2.5.13"), Some((2, (5, 13))));
        assert_eq!(place_of("2.5"), None);
        assert_eq!(place_of("2.5.999"), None);
        let knob = place_name(&Letters::default(), None, (KNOB + 1, 0), 1);
        assert_eq!(knob, "Knob 2, counterclockwise");
    }
}
