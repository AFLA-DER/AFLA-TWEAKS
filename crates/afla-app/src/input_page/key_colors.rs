//! A color for each key, for the keyboards that have one.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use afla_core::key_colors::{Color, Kind, from_text, to_text};
use afla_core::keymap::{KNOB, Place};
use afla_system::key_colors::{self, Colors};

use super::board::Skin;
use super::reel::{self, Back, Target, Told};
use super::wired::trouble;
use super::*;

/// The colors of the keys among the originals.
pub const PREFIX: &str = "key-colors/";

#[derive(Default)]
pub struct Each {
    pub asked: bool,
    now: Option<Colors>,
    /// Which key of the drawing each place is.
    seats: BTreeMap<Place, Key>,
    chosen: BTreeSet<Place>,
    /// A change is on its way.
    busy: bool,
}

/// Hue and saturation, as the lights of the whole keyboard are said.
fn shade([hue, saturation, _]: Color) -> u16 {
    u16::from_be_bytes([hue, saturation])
}

fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.each.asked = true;
    let task = (cx.background_executor()).spawn(async {
        let now = key_colors::colors();
        let seats = now
            .as_ref()
            .map(|now| wired::seats_of(&now.id, &now.keymap));
        (now, seats.unwrap_or_default())
    });
    cx.spawn(async move |this, cx| {
        let (now, seats) = task.await;
        let _ = this.update(cx, |this, cx| {
            let each = &mut this.input.each;
            (each.now, each.seats, each.busy) = (now, seats, false);
            reel::settled(cx);
            cx.notify();
        });
    })
    .detach();
}

/// Changes the colors and what they do.
pub fn put(
    app: &mut AflaApp,
    kind: Kind,
    colors: Vec<Color>,
    target: Option<Target>,
    cx: &mut Context<AflaApp>,
) -> Told {
    let each = &mut app.input.each;
    let Some(now) = &each.now else {
        return Told::Done;
    };
    if each.busy {
        return Told::Busy;
    }
    if (now.kind, &now.colors) == (kind, &colors) {
        return Told::Done;
    }
    each.busy = true;
    let at = crate::i18n::at(cx);
    let what = text::EACH_COLOR[at];
    reel::remember(what, target, Back::Colors(now.kind, now.colors.clone()), cx);
    let key = format!("{PREFIX}{}", now.id);
    let words = |kind, colors: &[Color]| Some(Original::Text(to_text(kind, colors)));
    let (before, after) = (words(now.kind, &now.colors), words(kind, &colors));
    let id = now.id.clone();
    let job = move || {
        change_with_original(&key, before, after, || {
            key_colors::change(&id, kind, &colors).map_err(|error| trouble(error, at))
        })
    };
    in_background(job, None, what.into(), read, cx);
    Told::Sent
}

/// Gives this hue and saturation to the chosen keys.
pub fn color(app: &mut AflaApp, to: u16, cx: &mut Context<AflaApp>) -> Told {
    let each = &app.input.each;
    let Some(now) = &each.now else {
        return Told::Done;
    };
    let mut colors = now.colors.clone();
    let [hue, saturation] = to.to_be_bytes();
    for light in each.chosen.iter().filter_map(|place| now.lights.get(place)) {
        if let Some(color) = colors.get_mut(usize::from(*light)) {
            (color[0], color[1]) = (hue, saturation);
        }
    }
    put(app, now.kind, colors, Some(Target::KeyColor), cx)
}

/// Puts back the colors of a keyboard, by its key in the originals.
pub fn undo(key: &str, at: usize) -> Result<(), String> {
    let originals = settings_store::originals();
    let (Some(id), Some(Some(Original::Text(was)))) =
        (key.strip_prefix(PREFIX), originals.get(key))
    else {
        return Err("no original".into());
    };
    let (kind, colors) = from_text(was).ok_or("no such colors")?;
    key_colors::change(id, kind, &colors).map_err(|error| trouble(error, at))?;
    settings_store::edit_originals(|all| all.forget(key))
}

pub fn render(
    app: &mut AflaApp,
    s: &Settings,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    if !app.input.each.asked {
        read(app, cx);
    }
    let p = ui.p;
    let each = &app.input.each;
    let now = each.now.as_ref()?;
    let letters = &app.input.letters;
    let rows = letters.rows(Board {
        size: now.size.unwrap_or(s.board.size),
        ..s.board
    });
    let color_of = |place: &Place| {
        let light = now.lights.get(place)?;
        now.colors.get(usize::from(*light)).copied()
    };
    let toggle = |place: Place, cx: &mut Context<AflaApp>| -> board::OnClick {
        Rc::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
            let chosen = &mut this.input.each.chosen;
            if !chosen.remove(&place) {
                chosen.insert(place);
            }
            cx.notify();
        }))
    };
    let find =
        |wanted: Key| (each.seats.iter()).find_map(|(at, key)| (*key == wanted).then_some(*at));
    let drawing = board::draw(letters, &rows, window, at, &p, cx, |key, cx| {
        let Some((place, color)) = find(key).and_then(|place| Some((place, color_of(&place)?)))
        else {
            // A key without a light, or one this keyboard doesn't have.
            return Skin::away(&p);
        };
        let color = lights::shade(shade(color));
        let skin = Skin {
            on_click: Some(toggle(place, cx)),
            ..Skin::plain(key, &p).lit(color, &p)
        };
        if each.chosen.contains(&place) {
            // Its color still shows, around the key.
            Skin {
                side: color,
                ..skin.chosen(&p)
            }
        } else {
            skin
        }
    });
    let places = (now.lights.keys())
        .filter(|place| place.0 < KNOB)
        .map(|place| (*place, each.seats.get(place).copied()));
    let others = wired::others(
        letters,
        &rows,
        places,
        |place| each.chosen.contains(&place),
        |place, cx| toggle(place, cx),
        ui,
        at,
        cx,
    );
    let picks = magnetic::picks(
        |this, which, cx| {
            let each = &mut this.input.each;
            let lit = each.now.iter().flat_map(|now| now.lights.keys());
            let wanted = lit.filter(|place| which(each.seats.get(place).copied()));
            each.chosen = wanted.copied().collect();
            cx.notify();
        },
        ui,
        at,
        cx,
    );
    let this = cx.entity();
    let kinds = (Kind::ALL.into_iter())
        .zip(text::EACH_KINDS.map(|name| name[at].into()))
        .collect();
    let colors = now.colors.clone();
    let kinds = segmented("each-kind", kinds, now.kind, ui, cx, move |kind, cx| {
        this.update(cx, |this, cx| {
            put(this, kind, colors.clone(), None, cx);
        });
    });
    let first = each.chosen.iter().find_map(color_of).map(shade);
    let side = match first {
        None => body_text(text::SWITCHES_PICK[at], &p).into_any_element(),
        first => {
            let pick = |this: &mut AflaApp, to: u16, cx: &mut Context<AflaApp>| {
                color(this, to, cx);
            };
            lights::colors("each", Target::KeyColor, first, pick, ui, at, window, cx)
        }
    };
    let show = button(
        "each-show",
        text::EACH_SHOW[at],
        Some(IconName::Lightbulb),
        ButtonKind::Secondary,
        cx.listener(move |this, _: &ClickEvent, _, cx| show(this, cx)),
        ui,
        cx,
    );
    let each = &app.input.each;
    Some(
        card(&p)
            .gap_5()
            .child(
                headline(
                    IconName::Palette,
                    text::EACH_COLOR[at],
                    text::EACH_TEXT[at],
                    &p,
                )
                .child(show),
            )
            .child(picks)
            .child(board::sweeps(drawing, rows, sweep, cx))
            .children(others)
            .child(line(text::EACH_CHOSEN[at], CHIPS, side, &p))
            .child(line(text::EACH_KIND[at], CHOICES, kinds, &p))
            .when(each.busy, |card| card.opacity(0.85))
            .into_any_element(),
    )
}

/// The keys of a rectangle on the drawing.
fn sweep(app: &mut AflaApp, keys: Vec<Key>, adds: bool, cx: &mut Context<AflaApp>) {
    let each = &mut app.input.each;
    let lit = each.now.iter().flat_map(|now| now.lights.keys());
    let wanted = lit.filter(|place| each.seats.get(place).is_some_and(|key| keys.contains(key)));
    let wanted: BTreeSet<Place> = wanted.copied().collect();
    if !adds {
        each.chosen.clear();
    }
    each.chosen.extend(wanted);
    cx.notify();
}

/// The keyboard shows these colors, in place of the effect it has now.
fn show(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(id) = app.input.each.now.as_ref().map(|now| now.id.clone()) else {
        return;
    };
    let at = crate::i18n::at(cx);
    let (key, before) = lights::effect_of(app, &id);
    let job = move || {
        change_with_original(&key, before, None, || {
            key_colors::show(&id).map_err(|error| trouble(error, at))
        })
    };
    let words = text::EACH_COLOR[at];
    in_background(job, None, words.into(), lights::read, cx);
}

/// Development builds only: a keyboard that isn't there, lit by rows.
pub fn made_up(state: &mut InputState) {
    let size = afla_core::board::Size::SeventyFive;
    let keymap = wired::made_up_map(size);
    let places: Vec<Place> = keymap.places().filter(|place| place.0 < KNOB).collect();
    let lights = (places.iter().copied()).zip(0..).collect();
    let colors = places.iter().map(|(row, column)| match (row, column) {
        (2, 2) | (3, 1..=3) => [0, 255, 255],
        _ => [120 + row * 12, 255, 255],
    });
    let seats = wired::seats_of("", &keymap);
    state.each = Each {
        asked: true,
        chosen: [(3, 1), (3, 2)].into(),
        seats,
        busy: false,
        now: Some(Colors {
            name: "Keychron K2 HE".into(),
            id: "3434-0e20".into(),
            size: Some(size),
            lights,
            kind: Kind::Still,
            colors: colors.collect(),
            keymap,
        }),
    };
}
