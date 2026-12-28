//! The list of games and programs to choose one from, with their icons: for
//! the mouse's profiles and for the macros.

use std::path::{Path, PathBuf};

use gpui_kit::component::input::InputState as Field;

use super::*;

/// Something a profile or a macro can be made for.
#[derive(Clone)]
pub struct Found {
    pub name: String,
    pub file: PathBuf,
    pub folder: bool,
    /// Open now, a game, or any other program: an index of `text::KINDS`.
    kind: usize,
}

/// Who asked for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    Profile,
    Macro,
    /// A measurement of Live monitor.
    Measure,
    /// The size of a screen.
    Screen,
}

#[derive(Default)]
pub struct Picker {
    open: Option<(For, Entity<Field>)>,
    found: Vec<Found>,
    scroll: UniformListScrollHandle,
}

impl Picker {
    /// Closes the list; false when it wasn't open.
    pub fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    pub fn is_for(&self, who: For) -> bool {
        matches!(self.open, Some((open, _)) if open == who)
    }
}

fn look_for() -> Vec<Found> {
    let windows = afla_system::processes::window_pids();
    let mut found: Vec<Found> = (afla_system::installed::running_now().into_iter())
        .filter(|(pid, _)| windows.contains(pid))
        .map(|(_, file)| of_file(file, 0))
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

fn of_file(file: PathBuf, kind: usize) -> Found {
    Found {
        name: afla_system::exe_info::description(&file)
            .filter(|name| !name.trim().is_empty())
            .or_else(|| Some(file.file_stem()?.to_string_lossy().into_owned()))
            .unwrap_or_default(),
        file,
        folder: false,
        kind,
    }
}

/// Opens the list, or closes it.
pub fn toggle(app: &mut AflaApp, who: For, window: &mut Window, cx: &mut Context<AflaApp>) {
    let was = app.input.picker.is_for(who);
    app.input.picker.close();
    cx.notify();
    if was {
        return;
    }
    let search = text::GAME_SEARCH[crate::i18n::at(cx)];
    let query = cx.new(|cx| Field::new(window, cx).placeholder(search));
    app.input.picker.open = Some((who, query));
    let task = (cx.background_executor()).spawn(async { look_for() });
    cx.spawn(async move |this, cx| {
        let found = task.await;
        let _ = this.update(cx, |this, cx| {
            let icons = found.iter().map(|one| (one.file.clone(), one.name.clone()));
            crate::app_icons::want(icons, cx);
            this.input.picker.found = found;
            cx.notify();
        });
    })
    .detach();
}

fn picked(app: &mut AflaApp, one: Found, cx: &mut Context<AflaApp>) {
    let Some((who, _)) = app.input.picker.open.take() else {
        return;
    };
    match who {
        For::Profile => games::add(app, one, cx),
        For::Macro => macros::aim(app, one, cx),
        For::Measure => crate::app_measure::aim(app, one, cx),
        For::Screen => crate::hardware_page::custom::aim(app, one, cx),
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
                if exe {
                    picked(this, of_file(file, 2), cx);
                } else {
                    let text = text::NOT_A_PROGRAM[crate::i18n::at(cx)];
                    settings_store::show_notice(cx, text.into(), false);
                }
            });
        }
    })
    .detach();
}

/// A program's own icon, or the one of its kind while there is none.
pub fn icon(file: &Path, other: IconName, size: f32, p: &Palette, cx: &App) -> AnyElement {
    match crate::app_icons::of(file, cx) {
        Some(image) => app_icon(Some(image), size, p),
        None => icon_badge(other, p.accent, size, p).into_any_element(),
    }
}

/// The open list, its search and the button for a program that isn't there.
pub fn render(
    app: &AflaApp,
    who: For,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let picker = &app.input.picker;
    let (_, query) = picker.open.as_ref().filter(|(open, _)| *open == who)?;
    let wanted = query.read(cx).value().trim().to_lowercase();
    let shown: Vec<Found> = (picker.found.iter())
        .filter(|one| one.name.to_lowercase().contains(&wanted))
        .cloned()
        .collect();
    let nothing = shown.is_empty();
    let row_ui = ui.clone();
    let rows = uniform_list(
        "games-found",
        shown.len(),
        cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
            range
                .filter_map(|row| Some((row, shown.get(row)?.clone())))
                .map(|(row, one)| {
                    let other = if one.kind == 1 {
                        IconName::Gamepad2
                    } else {
                        IconName::AppWindow
                    };
                    menu_row_pictured(
                        format!("games-found-{row}"),
                        icon(&one.file, other, 22., &row_ui.p, cx),
                        one.name.clone(),
                        Some(text::KINDS[one.kind][at].into()),
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            picked(this, one.clone(), cx);
                        }),
                        &row_ui,
                        cx,
                    )
                })
                .collect::<Vec<_>>()
        }),
    );
    let search = search_box(
        "games-search",
        query,
        false,
        crate::i18n::tr(cx).programs_clear_search,
        window,
        ui,
        cx,
    );
    let list = if picker.found.is_empty() {
        status_line(IconName::Search, text::READING_PROGRAMS[at], &ui.p)
    } else if nothing {
        let said = crate::i18n::tr(cx).programs_no_results;
        status_line(IconName::SearchX, said.replace("{query}", &wanted), &ui.p)
    } else {
        v_flex()
            .h(size_px(280.))
            .child(fast_list("games-found", rows, &picker.scroll))
    };
    let other = small_button(
        "games-browse",
        text::GAME_BROWSE[at],
        Some(IconName::FolderOpen),
        ButtonKind::Secondary,
        cx.listener(|_, _: &ClickEvent, _, cx| browse(cx)),
        ui,
        cx,
    );
    Some(
        v_flex()
            .gap_2()
            .child(search)
            .child(list)
            .child(h_flex().child(other)),
    )
}
