//! The settings the mouse takes while a game or a program is open.
//! `afla_system::mouse_watch` applies them.

use std::path::PathBuf;

use afla_core::mouse::{Dial, rates};
use afla_core::mouse_profiles::{MOST_PROFILES, Profile, Profiles};
use gpui_kit::component::input::InputState as Field;

use super::*;

/// What a profile can change besides the DPI.
const DIALS: [Dial; 5] = [
    Dial::Rate,
    Dial::LiftOff,
    Dial::MotionSync,
    Dial::AngleSnap,
    Dial::Debounce,
];
const PRESETS: [u16; 6] = [400, 800, 1200, 1600, 3200, 6400];

/// Something a profile can be made for.
#[derive(Clone)]
struct Found {
    name: String,
    file: PathBuf,
    folder: bool,
    /// Open now, a game, or any other program: an index of `text::KINDS`.
    kind: usize,
}

#[derive(Default)]
pub struct Games {
    all: Option<Profiles>,
    /// The profile shown whole.
    open: Option<usize>,
    found: Vec<Found>,
    query: Option<Entity<Field>>,
    scroll: UniformListScrollHandle,
}

impl Games {
    /// Closes the list of programs; false when it wasn't open.
    pub fn close(&mut self) -> bool {
        self.query.take().is_some()
    }
}

fn look_for() -> Vec<Found> {
    let windows = afla_system::processes::window_pids();
    let mut found: Vec<Found> = (afla_system::installed::running_now().into_iter())
        .filter(|(pid, _)| windows.contains(pid))
        .map(|(_, file)| Found {
            name: afla_system::exe_info::description(&file)
                .filter(|name| !name.trim().is_empty())
                .or_else(|| Some(file.file_stem()?.to_string_lossy().into_owned()))
                .unwrap_or_default(),
            file,
            folder: false,
            kind: 0,
        })
        .collect();
    let games = afla_system::epic::games()
        .into_iter()
        .map(|(app, _)| (app, 1));
    let programs = afla_system::installed::installed_apps()
        .into_iter()
        .map(|app| {
            let kind = if app.arp_id.contains(r"\Steam App ") {
                1
            } else {
                2
            };
            (app, kind)
        });
    found.extend(games.chain(programs).filter_map(|(app, kind)| {
        Some(Found {
            file: afla_system::installed::program_folder(&app)?,
            name: app.name,
            folder: true,
            kind,
        })
    }));
    found.sort_by_cached_key(|one| (one.kind, one.name.to_lowercase()));
    found.dedup_by(|one, before| one.file == before.file);
    found
}

/// Opens the list of programs to choose from.
pub fn choose(app: &mut AflaApp, window: &mut Window, cx: &mut Context<AflaApp>) {
    let at = crate::i18n::at(cx);
    app.input.games.query =
        Some(cx.new(|cx| Field::new(window, cx).placeholder(text::GAME_SEARCH[at])));
    let task = (cx.background_executor()).spawn(async { look_for() });
    cx.spawn(async move |this, cx| {
        let found = task.await;
        let _ = this.update(cx, |this, cx| {
            this.input.games.found = found;
            cx.notify();
        });
    })
    .detach();
}

fn edit(app: &mut AflaApp, change: impl FnOnce(&mut Profiles), cx: &mut Context<AflaApp>) {
    let all = app.input.games.all.get_or_insert_default();
    change(all);
    if let Err(error) = settings_store::save_mouse_profiles(all) {
        settings_store::set_failure_in(cx, LogTag::App, error);
    }
    cx.notify();
}

fn add(app: &mut AflaApp, one: Found, cx: &mut Context<AflaApp>) {
    app.input.games.close();
    let all = app.input.games.all.get_or_insert_default();
    let place = all.list.iter().position(|has| has.file == one.file);
    app.input.games.open = Some(place.unwrap_or(all.list.len()));
    if place.is_none() {
        let profile = Profile {
            name: one.name,
            file: one.file,
            folder: one.folder,
            ..Default::default()
        };
        edit(app, |all| all.list.push(profile), cx);
    }
    cx.notify();
}

fn browse(cx: &mut Context<AflaApp>) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |this, cx| {
        if let Ok(Ok(Some(paths))) = paths.await
            && let Some(file) = paths.into_iter().next()
        {
            let _ = this.update(cx, |this, cx| {
                let exe = file
                    .extension()
                    .is_some_and(|kind| kind.eq_ignore_ascii_case("exe"));
                if !exe {
                    let text = text::NOT_A_PROGRAM[crate::i18n::at(cx)];
                    settings_store::show_notice(cx, text.into(), false);
                    return;
                }
                let name = afla_system::exe_info::description(&file)
                    .or_else(|| Some(file.file_stem()?.to_string_lossy().into_owned()))
                    .unwrap_or_default();
                let one = Found {
                    name,
                    file,
                    folder: false,
                    kind: 2,
                };
                add(this, one, cx);
            });
        }
    })
    .detach();
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    at: usize,
    window: &Window,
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
    let games = &app.input.games;
    let picking = games.query.is_some();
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
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                if !this.input.games.close() {
                    choose(this, window, cx);
                }
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    let browse = picking.then(|| {
        button(
            "games-browse",
            text::GAME_BROWSE[at],
            Some(IconName::FolderOpen),
            ButtonKind::Secondary,
            cx.listener(|_, _: &ClickEvent, _, cx| browse(cx)),
            ui,
            cx,
        )
    });
    let picker = (games.query.as_ref()).map(|query| picker(games, query, ui, at, window, cx));
    let no_mouse = !app.input.device.is_reading() && app.input.device.heard.is_none();
    let head = card(&p)
        .child(headline(
            IconName::Gamepad2,
            text::GAMES[at],
            text::GAMES_TEXT[at],
            &p,
        ))
        .when(no_mouse, |card| {
            card.child(attention(text::GAMES_NO_MOUSE[at], &p))
        })
        .child(h_flex().flex_wrap().gap_3().children(pick).children(browse))
        .children(picker);
    let none = list.is_empty();
    let rows: Vec<Div> = (list.into_iter().enumerate())
        .map(|(place, one)| profile(app, place, one, ui, at, cx))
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

fn picker(
    games: &Games,
    query: &Entity<Field>,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let wanted = query.read(cx).value().trim().to_lowercase();
    let shown: Vec<Found> = (games.found.iter())
        .filter(|one| one.name.to_lowercase().contains(&wanted))
        .cloned()
        .collect();
    let row_ui = ui.clone();
    let rows = uniform_list(
        "games-found",
        shown.len(),
        cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
            range
                .filter_map(|row| Some((row, shown.get(row)?.clone())))
                .map(|(row, one)| {
                    menu_row_with(
                        format!("games-found-{row}"),
                        if one.kind == 1 {
                            IconName::Gamepad2
                        } else {
                            IconName::AppWindow
                        },
                        one.name.clone(),
                        Some(text::KINDS[one.kind][at].into()),
                        cx.listener(move |this, _: &ClickEvent, _, cx| add(this, one.clone(), cx)),
                        &row_ui,
                        cx,
                    )
                })
                .collect::<Vec<_>>()
        }),
    );
    v_flex()
        .gap_2()
        .child(search_box(
            "games-search",
            query,
            false,
            crate::i18n::tr(cx).programs_clear_search,
            window,
            ui,
            cx,
        ))
        .child(if games.found.is_empty() {
            body_text(text::READING_PROGRAMS[at], &ui.p)
        } else {
            v_flex()
                .h(size_px(280.))
                .child(fast_list("games-found", rows, &games.scroll))
        })
}

fn profile(
    app: &AflaApp,
    place: usize,
    one: Profile,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let open = app.input.games.open == Some(place);
    let mut told: Vec<String> = one.dpi.iter().map(|dpi| format!("{dpi} DPI")).collect();
    told.extend(one.dials.iter().map(|(dial, value)| match dial {
        Dial::Rate => device::dial_value(*dial, *value, at),
        _ => format!(
            "{}: {}",
            text::dial(*dial)[at],
            device::dial_value(*dial, *value, at)
        ),
    }));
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
        .child(icon_badge(IconName::Gamepad2, p.accent, 40., &p))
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
    let line = |name: &'static str, icon: IconName, side: Div| {
        setting_row(icon, name, "", side.into_any_element(), &p)
    };
    let mut dpis: Vec<u16> = PRESETS.to_vec();
    let now = (app.input.device.heard.as_ref())
        .and_then(|heard| heard.as_ref().ok())
        .and_then(|state| Some(state.stages[state.stage()?][0]));
    for dpi in one.dpi.into_iter().chain(now) {
        if !dpis.contains(&dpi) {
            dpis.push(dpi);
        }
    }
    dpis.sort_unstable();
    let keep = |rest: Vec<(Option<u16>, SharedString)>| {
        let mut all = vec![(None, text::GAME_KEEP[at].into())];
        all.extend(rest);
        all
    };
    let dpis = keep(
        dpis.into_iter()
            .map(|dpi| (Some(dpi), dpi.to_string().into()))
            .collect(),
    );
    let this = cx.entity();
    let dpis = segmented("games-dpi", dpis, one.dpi, ui, cx, move |dpi, cx| {
        this.update(cx, |this, cx| {
            edit(this, |all| all.list[place].dpi = dpi, cx)
        });
    });
    let mut card = card
        .gap_5()
        .child(line(text::DPI_TITLE[at], IconName::Crosshair, dpis));
    for dial in DIALS {
        let values = match device::choices(dial, rates(false)) {
            [] => &[1, 0],
            values => values,
        };
        let values = keep(
            (values.iter())
                .map(|value| (Some(*value), device::dial_value(dial, *value, at).into()))
                .collect(),
        );
        let this = cx.entity();
        let chosen = one.dials.get(&dial).copied();
        let side = segmented(dial.key(), values, chosen, ui, cx, move |value, cx| {
            this.update(cx, |this, cx| {
                let change = |all: &mut Profiles| {
                    let dials = &mut all.list[place].dials;
                    match value {
                        Some(value) => dials.insert(dial, value),
                        None => dials.remove(&dial),
                    };
                };
                edit(this, change, cx);
            });
        });
        card = card.child(line(text::dial(dial)[at], device::icon(dial), side));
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
