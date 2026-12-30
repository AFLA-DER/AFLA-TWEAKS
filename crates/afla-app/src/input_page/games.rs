//! The settings the mouse takes while a game or a program is open.
//! `afla_system::mouse_watch` applies them.

use super::picker::{self, For, Found};
use super::reel::{self, Back, Look, Target};
use super::*;
use afla_core::mouse::{DPI, Dial, State, dpi_steps};
use afla_core::mouse_profiles::{MOST_PROFILES, Profile, Profiles};

/// What a profile can change besides the DPI: all the mouse has, and what the
/// profile already changes, for a mouse that isn't there now.
fn dials(mouse: Option<&State>, one: &Profile) -> Vec<Dial> {
    let has = |dial: &Dial| mouse.is_none_or(|mouse| mouse.dials.contains_key(dial));
    (Dial::ALL.into_iter())
        .filter(|dial| *dial != Dial::Stage)
        .filter(|dial| has(dial) || one.dials.contains_key(dial))
        .collect()
}

#[derive(Default)]
pub struct Games {
    all: Option<Profiles>,
    /// The profile shown whole.
    open: Option<usize>,
}

fn edit(app: &mut AflaApp, change: impl FnOnce(&mut Profiles), cx: &mut Context<AflaApp>) {
    let mut all = app.input.games.all.clone().unwrap_or_default();
    let before = all.clone();
    change(&mut all);
    if all != before {
        let what = text::MOUSE_VIEWS[MouseView::Games as usize][crate::i18n::at(cx)];
        // The places may be of other profiles now.
        reel::forget_if(cx, |target| matches!(target, Target::Profile(..)));
        reel::remember(what, None, Back::Profiles(before), cx);
        put(app, all, cx);
    }
}

impl Games {
    /// The profiles are read from the disk again.
    pub fn reread(&mut self) {
        self.all = None;
    }
}

/// These are the profiles now.
pub fn put(app: &mut AflaApp, all: Profiles, cx: &mut Context<AflaApp>) {
    let all = app.input.games.all.insert(all);
    if let Err(error) = settings_store::save_mouse_profiles(all) {
        settings_store::set_failure_in(cx, LogTag::App, error);
    }
    cx.notify();
}

/// Another value for a profile; `None`: it doesn't change this one.
pub fn set(
    app: &mut AflaApp,
    place: usize,
    dial: Option<Dial>,
    value: Option<u16>,
    cx: &mut Context<AflaApp>,
) {
    let mut all = app.input.games.all.clone().unwrap_or_default();
    let Some(one) = all.list.get_mut(place) else {
        return;
    };
    let before = match (dial, value) {
        (None, dpi) => std::mem::replace(&mut one.dpi, dpi),
        (Some(dial), Some(value)) => one.dials.insert(dial, value),
        (Some(dial), None) => one.dials.remove(&dial),
    };
    if before != value {
        let what = dial.map_or(text::DPI_TITLE, text::dial)[crate::i18n::at(cx)];
        let undo = Back::Profile(place, dial, before);
        reel::remember(what, Some(Target::Profile(place, dial)), undo, cx);
        put(app, all, cx);
    }
}

pub fn add(app: &mut AflaApp, one: Found, cx: &mut Context<AflaApp>) {
    let all = app.input.games.all.get_or_insert_default();
    let place = all.list.iter().position(|has| has.file == one.file);
    app.input.games.open = Some(place.unwrap_or(all.list.len()));
    if place.is_none() {
        let mut profile = Profile {
            name: one.name,
            file: one.file,
            folder: one.folder,
            ..Default::default()
        };
        if let Some(Ok(state)) = &app.input.device.heard {
            profile = profile.starting_from(state, app.input.device.playing.as_ref());
        }
        edit(app, |all| all.list.push(profile), cx);
    }
    cx.notify();
}

/// The DPI and the polling rate of a profile, then the rest.
fn values(one: &Profile, at: usize) -> Vec<String> {
    let mut told: Vec<String> = one.dpi.iter().map(|dpi| format!("{dpi} DPI")).collect();
    told.extend(one.dials.iter().map(|(dial, value)| match dial {
        Dial::Rate => device::dial_value(*dial, *value, at),
        _ => format!(
            "{}: {}",
            text::dial(*dial)[at],
            device::dial_value(*dial, *value, at)
        ),
    }));
    told
}

/// The title and the text of Windows' notification for the profile the mouse
/// has taken.
pub fn profile_notice(one: &Profile, at: usize) -> [String; 2] {
    let mut short = one.clone();
    short.dials.retain(|dial, _| *dial == Dial::Rate);
    let mut what = values(&short, at).join(" · ");
    if !what.is_empty() {
        what.push_str(". ");
    }
    [
        text::GAME_TAKEN[at].replace("{name}", &one.name),
        text::GAME_TAKEN_TEXT[at].replace("{what}", &what),
    ]
}

/// Whether Windows says when the mouse takes a profile.
fn telling(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let notify = settings_store::settings(cx).notify;
    let control = switch(
        "games-tell",
        notify.mouse_profiles,
        |_, _, cx| {
            settings_store::update(cx, |s| s.notify.mouse_profiles = !s.notify.mouse_profiles)
        },
        ui,
        cx,
    );
    let off = notify.mouse_profiles && !notify.windows;
    v_flex()
        .gap_1()
        .pt_4()
        .border_t_1()
        .border_color(p.border)
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .child(text::GAMES_TELL[at]),
                )
                .child(control),
        )
        .children(off.then(|| body_text(text::GAMES_TELL_OFF[at], &p)))
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    if !app.input.device.asked {
        device::read(app, cx);
    }
    let games = &mut app.input.games;
    let list = games.all.get_or_insert_with(settings_store::mouse_profiles);
    let full = list.list.len() >= MOST_PROFILES;
    let list = list.list.clone();
    let icons = list.iter().map(|one| (one.file.clone(), one.name.clone()));
    crate::app_icons::want(icons, cx);
    let picking = app.input.picker.is_for(For::Profile);
    let pick = (!full).then(|| {
        button(
            "games-add",
            text::GAME_ADD[at],
            Some(if picking {
                IconName::ChevronUp
            } else {
                IconName::Plus
            }),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, window, cx| {
                picker::toggle(this, For::Profile, window, cx);
            }),
            ui,
            cx,
        )
    });
    let picker = picker::render(app, For::Profile, ui, at, window, cx);
    let no_mouse = !app.input.device.is_reading() && app.input.device.heard.is_none();
    let head = card(&p)
        .child(
            headline(
                IconName::Gamepad2,
                text::GAMES[at],
                text::GAMES_TEXT[at],
                &p,
            )
            .children(pick),
        )
        .when(no_mouse, |card| {
            card.child(attention(text::GAMES_NO_MOUSE[at], &p))
        })
        .children(picker)
        .child(telling(ui, at, cx));
    let none = list.is_empty();
    let rows: Vec<Div> = (list.into_iter().enumerate())
        .map(|(place, one)| profile(app, place, one, ui, at, window, cx))
        .collect();
    v_flex()
        .gap_4()
        .child(head)
        .children(rows)
        .when(none, |page| {
            page.child(card(&p).child(body_text(text::GAMES_NONE[at], &p)))
        })
        .into_any_element()
}

fn profile(
    app: &AflaApp,
    place: usize,
    one: Profile,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let open = app.input.games.open == Some(place);
    let told = values(&one, at);
    let told = if told.is_empty() {
        text::GAME_EMPTY[at].to_string()
    } else {
        told.join(" · ")
    };
    let on = !one.off;
    let playing = app.input.device.playing() == Some(&one.name);
    let toggle = switch(
        format!("games-on-{place}"),
        on,
        move |this, _, cx| edit(this, |all| all.list[place].off = on, cx),
        ui,
        cx,
    );
    let head = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(picker::icon(&one.file, IconName::Gamepad2, 40., &p, cx))
        .child(
            row_text(one.name.clone(), told, &p)
                .flex_1()
                .min_w(size_px(200.)),
        )
        .children(playing.then(|| badge(text::GAME_NOW[at], Tone::Success, &p)))
        .child(small_button(
            format!("games-open-{place}"),
            text::EDIT[at],
            Some(if open {
                IconName::ChevronUp
            } else {
                IconName::ChevronDown
            }),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.input.games.open = (!open).then_some(place);
                cx.notify();
            }),
            ui,
            cx,
        ))
        .child(toggle);
    let card = card(&p).child(head);
    if !open {
        return card;
    }
    let mouse = (app.input.device.heard.as_ref()).and_then(|heard| heard.as_ref().ok());
    let mut card = card.gap_5();
    let choices = |dial: Dial| mouse.map_or(dial.choices(), |mouse| mouse.choices(dial));
    let (dpi, dpi_step) = mouse.map_or((DPI, 1), |mouse| (mouse.dpi, mouse.dpi_step));
    let dials = dials(mouse, &one).into_iter().map(Some);
    for dial in std::iter::once(None).chain(dials) {
        let set_to = match dial {
            None => one.dpi,
            Some(dial) => one.dials.get(&dial).copied(),
        };
        // Turned on, it starts from what the mouse has now.
        let start = match dial {
            None => mouse
                .and_then(|state| Some(state.stages[state.stage()?][0]))
                .unwrap_or(800),
            Some(dial) => mouse
                .and_then(|state| state.dials.get(&dial).copied())
                .or(dial.advised())
                .unwrap_or_else(|| choices(dial).first().map_or(1, |one| *one)),
        };
        let name = dial.map_or(text::DPI_TITLE, text::dial)[at];
        let key = dial.map_or("dpi", Dial::key);
        let changes = switch(
            format!("games-{key}-{place}"),
            set_to.is_some(),
            move |this, _, cx| {
                set(this, place, dial, set_to.is_none().then_some(start), cx);
            },
            ui,
            cx,
        );
        let value = set_to.map(|value| {
            let target = Target::Profile(place, dial);
            match dial {
                None => {
                    let look = Look {
                        name,
                        values: dpi_steps(dpi, dpi_step),
                        now: value.into(),
                        exact: true,
                        show: &|dpi| dpi.to_string(),
                    };
                    reel::render(target, look, ui, at, window, cx)
                }
                Some(dial) => match choices(dial) {
                    [] => {
                        // The words of the app's switches; not a switch, because the one
                        // beside it says whether this game changes the value at all.
                        let states = vec![(1, "ON".into()), (0, "OFF".into())];
                        let this = cx.entity();
                        let states = segmented(dial.key(), states, value, ui, cx, move |on, cx| {
                            this.update(cx, |this, cx| {
                                set(this, place, Some(dial), Some(on), cx);
                            });
                        });
                        h_flex().child(states)
                    }
                    values => device::dial_reel(target, dial, values, value, ui, at, window, cx),
                },
            }
        });
        let words = if set_to.is_some() {
            ""
        } else {
            text::GAME_KEEP[at]
        };
        let icon = dial.map_or(IconName::Crosshair, device::icon);
        let side = h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .children(value)
            .child(changes)
            .into_any_element();
        card = card.child(setting_row(icon, name, words, side, &p));
    }
    card.child(body_text(one.file.to_string_lossy().into_owned(), &p))
        .child(h_flex().child(small_button(
            "games-delete",
            text::GAME_DELETE[at],
            Some(IconName::Trash),
            ButtonKind::Ghost,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.input.games.open = None;
                edit(this, |all| drop(all.list.remove(place)), cx);
            }),
            ui,
            cx,
        )))
}

/// Development builds only: two profiles, never saved.
pub fn made_up(state: &mut InputState) {
    let one = |name: &str, dpi, rate, off| Profile {
        name: name.into(),
        file: format!(r"C:\Games\{name}").into(),
        folder: true,
        off,
        dpi,
        dials: [(Dial::Rate, rate)].into(),
    };
    state.games.all = Some(Profiles {
        list: vec![
            one("Apex Legends", Some(800), 8000, false),
            one("Path of Exile 2", None, 1000, true),
        ],
    });
    state.games.open = Some(0);
}

#[cfg(test)]
mod tests {
    use super::{Dial, Profile, profile_notice};

    #[test]
    fn the_notification_says_the_game_and_its_first_values() {
        let mut one = Profile {
            name: "Apex".into(),
            dpi: Some(1600),
            dials: [(Dial::Rate, 4000), (Dial::Debounce, 2)].into(),
            ..Default::default()
        };
        assert_eq!(
            profile_notice(&one, 0),
            [
                "Profilo del mouse: Apex",
                "1600 DPI · 4000 Hz. Quando lo chiudi tornano i valori di prima.",
            ]
        );
        (one.dpi, one.dials) = (None, Default::default());
        assert_eq!(
            profile_notice(&one, 1)[1],
            "The values from before come back when you close it."
        );
    }
}
