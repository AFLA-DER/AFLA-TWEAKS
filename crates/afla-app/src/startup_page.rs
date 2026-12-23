//! Programs › Startup (PRD §6.4): the programs that start with Windows, each
//! with an on/off switch like Task Manager's. Nothing is deleted or added.

use afla_core::format::{bytes, duration};
use afla_core::log::LogTag;
use afla_core::settings::{Settings, UiMode};
use afla_core::startup::{
    StartupEntry, StartupFacts, StartupFilter, StartupSort, StartupSource, visible,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;
use std::sync::Arc;

use crate::app::AflaApp;
use crate::i18n::{Tr, startup as text};
use crate::pages::Page;
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::*;

/// Reads the entries again (after a change or the first showing), off the
/// window's thread: checking who signed each program takes a moment. Their
/// icons come from the PC, only while "Show icons" is on.
fn reload(cx: &mut Context<AflaApp>) {
    let icons = settings_store::settings(cx).programs.icons;
    let task = cx.background_executor().spawn(async move {
        let list = afla_system::startup::list();
        let icons: Vec<(String, Vec<u8>)> = list
            .iter()
            .filter(|_| icons)
            .filter_map(|entry| Some((entry.command.clone(), afla_system::startup::icon(entry)?)))
            .collect();
        let facts: HashMap<String, StartupFacts> = list
            .iter()
            .map(|entry| entry.command.clone())
            .zip(afla_system::startup::facts(&list))
            .collect();
        (list, icons, facts, afla_system::startup::own_approved())
    });
    cx.spawn(async move |this, cx| {
        let (list, icons, facts, own_approved) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.programs.startup = Some(list);
            this.programs.own_approved = own_approved;
            this.programs.startup_facts = facts;
            this.programs.startup_icons = icons
                .into_iter()
                .map(|(command, png)| (command, Arc::new(Image::from_bytes(ImageFormat::Png, png))))
                .collect();
            cx.notify();
        });
    })
    .detach();
}

/// Our own entry, which `list` leaves out: its switch is "Start with Windows"
/// (off too when Task Manager turned it off), its command the one
/// `schedule::sync_startup` writes.
fn own_entry(app: &AflaApp, s: &Settings) -> StartupEntry {
    use afla_system::schedule::STARTUP_VALUE;
    let exe = std::env::current_exe()
        .map(|exe| exe.display().to_string())
        .unwrap_or_default();
    StartupEntry {
        source: StartupSource::UserRun,
        name: STARTUP_VALUE.to_string(),
        command: afla_core::tray::autostart_command(&exe),
        enabled: s.start_with_windows && app.programs.own_approved,
        windows: false,
    }
}

/// Whether `entry` is our own "Start with Windows" value: its name, with the
/// launcher's command (`--resident`, or the `--startup [--background]` of
/// older versions).
fn is_own(entry: &StartupEntry) -> bool {
    use afla_core::tray::Role;
    use afla_system::schedule::STARTUP_VALUE;
    let command = entry.command.trim();
    // What follows the program, whose path may hold spaces.
    let arguments = match command.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"').map_or("", |(_, rest)| rest),
        None => command
            .get(afla_core::startup::program_path(command).len()..)
            .unwrap_or(""),
    };
    let arguments: Vec<String> = arguments.split_whitespace().map(str::to_string).collect();
    entry.name == STARTUP_VALUE && afla_core::tray::role(&arguments) == Some(Role::Resident)
}

/// Our own switch changes "Start with Windows" (the Run key follows it). On
/// also clears an "off" Task Manager may have left, or Windows would skip it.
fn set_own(app: &mut AflaApp, on: bool, cx: &mut Context<AflaApp>) {
    use afla_system::schedule::STARTUP_VALUE;
    let tr = crate::i18n::tr(cx);
    if on
        && !app.programs.own_approved
        && crate::schedule::touches_windows()
        && let Err(error) =
            afla_system::startup::set_enabled(StartupSource::UserRun, STARTUP_VALUE, true)
    {
        settings_store::set_failure_in(cx, LogTag::Windows, error);
    }
    settings_store::update(cx, |s| s.start_with_windows = on);
    let done = if on {
        tr.startup_turned_on
    } else {
        tr.startup_turned_off
    };
    settings_store::set_notice_in(
        cx,
        LogTag::Windows,
        format!("{done}: {STARTUP_VALUE}"),
        true,
    );
    app.programs.own_approved |= on;
    reload(cx);
    cx.notify();
}

/// Turns one entry on or off: a backup first when the user asked for one
/// before every change, then a notification and a log line.
fn set(app: &mut AflaApp, entry: &StartupEntry, on: bool, cx: &mut Context<AflaApp>) {
    if settings_store::settings(cx).backups.before_changes {
        settings_store::auto_backup(cx);
    }
    let tr = crate::i18n::tr(cx);
    match afla_system::startup::set_enabled(entry.source, &entry.name, on) {
        Ok(()) => {
            let done = if on {
                tr.startup_turned_on
            } else {
                tr.startup_turned_off
            };
            settings_store::set_notice_in(
                cx,
                LogTag::Windows,
                format!("{done}: {}", entry.name),
                true,
            );
            // The switch moves at once; the list is read again after.
            for shown in app.programs.startup.iter_mut().flatten() {
                if shown.source == entry.source && shown.name == entry.name {
                    shown.enabled = on;
                }
            }
        }
        Err(error) => settings_store::set_failure_in(cx, LogTag::Windows, error),
    }
    reload(cx);
    cx.notify();
}

/// What the program is for, whether it is worth leaving on, and what it weighs.
fn explained(facts: &StartupFacts, at: usize, p: &Palette) -> Div {
    let known = text::known(facts);
    let purpose = match (known, &facts.description) {
        _ if facts.is_script() => text::SCRIPT[at].replace("{program}", &facts.program),
        (Some((purpose, _)), _) => purpose[at].to_string(),
        (None, Some(description)) => text::FILE_SAYS[at].replace("{text}", description),
        (None, None) => text::UNKNOWN[at].to_string(),
    };
    let signed = match &facts.signer {
        Some(name) => text::SIGNED[at].replace("{name}", name),
        None => text::NOT_SIGNED[at].to_string(),
    };
    let time = if facts.cpu_seconds < 60 {
        text::SHORT[at].to_string()
    } else {
        duration(facts.cpu_seconds)
    };
    let weight = if facts.is_script() {
        text::SCRIPT_WEIGHT[at].to_string()
    } else if facts.memory == 0 {
        text::NOT_RUNNING[at].to_string()
    } else {
        format!(
            "{} · {}",
            text::MEMORY[at].replace("{size}", &bytes(facts.memory)),
            text::CPU[at].replace("{time}", &time)
        )
    };
    let line = |said: String, color: Hsla| div().text_xs().text_color(color).child(said);
    v_flex()
        .child(line(purpose, p.muted))
        // Advice only on a file somebody answers for.
        .children(known.map(|(_, advice)| {
            if facts.signer.is_some() {
                line(text::ADVICE[advice as usize][at].to_string(), p.text)
            } else {
                line(text::NAME_ONLY[at].to_string(), p.danger_text)
            }
        }))
        .child(line(format!("{weight} · {signed}"), p.dim))
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let icons = s.programs.icons;
    // Read at the first showing, and when "Show icons" changes.
    if app.programs.startup_asked.replace(icons) != Some(icons) {
        reload(cx);
    }
    let p = ui.p;
    let pro = s.mode == UiMode::Pro;
    let query = app.startup_query.read(cx).value().to_string();
    let mut entries = app.programs.startup.clone().unwrap_or_default();
    let reading = app.programs.startup.is_none();
    if !reading {
        entries.push(own_entry(app, &s));
    }
    let mut list = visible(
        &entries,
        pro,
        s.programs.startup_filter,
        &query,
        s.programs.startup_sort,
    );
    if s.programs.startup_sort == StartupSort::Weight {
        let facts = &app.programs.startup_facts;
        // A stable sort: the same weight stays in order of name.
        list.sort_by_key(|entry| {
            std::cmp::Reverse(facts.get(&entry.command).map_or(0, |facts| facts.memory))
        });
    }
    let info = Page::Programs.info(s.language, s.mode);
    let field = h_flex()
        .flex_1()
        .min_w(size_px(160.))
        .h(size_px(38.))
        .px_3()
        .gap_2()
        .items_center()
        .rounded(px(R_CONTROL))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .child(
            Icon::new(IconName::Search)
                .size(size_px(15.))
                .text_color(p.dim),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(&app.startup_query).appearance(false)),
        );
    let mut bar = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(crate::programs_page::tabs_bar(app, ui, tr, s, cx))
        .child(field);
    // Base shows only the user's own programs, so the filter is Pro only.
    if pro {
        bar = bar.child(segmented(
            "startup-filter",
            vec![
                (StartupFilter::All, tr.startup_all.into()),
                (StartupFilter::Programs, tr.startup_programs.into()),
                (StartupFilter::Windows, tr.startup_windows.into()),
            ],
            s.programs.startup_filter,
            ui,
            cx,
            |filter, cx| settings_store::save_view(cx, |s| s.programs.startup_filter = filter),
        ));
    }
    bar = bar.child(segmented(
        "startup-sort",
        vec![
            (StartupSort::Name, tr.startup_by_name.into()),
            (StartupSort::State, tr.startup_by_state.into()),
            (StartupSort::Weight, text::BY_WEIGHT[tr.at()].into()),
        ],
        s.programs.startup_sort,
        ui,
        cx,
        |sort, cx| settings_store::save_view(cx, |s| s.programs.startup_sort = sort),
    ));
    let mut rows = v_flex().gap_3();
    if list.is_empty() {
        let text = if reading {
            tr.programs_reading_installed
        } else {
            tr.startup_empty
        };
        rows = rows.child(body_text(text, &p));
    }
    for (index, entry) in list.into_iter().enumerate() {
        let source = match entry.source {
            StartupSource::UserRun | StartupSource::UserFolder => tr.startup_mine,
            _ => tr.startup_all_users,
        };
        let detail = if pro {
            format!("{source} · {}", entry.command)
        } else {
            source.to_string()
        };
        let on = entry.enabled;
        // `list` never holds our own name, so only our entry has it.
        let own = is_own(&entry);
        let key = format!("startup-{index}-{}", entry.name);
        rows = rows.child(
            h_flex()
                .gap_4()
                .items_center()
                .when(index > 0, |row| {
                    row.pt_3().border_t_1().border_color(p.border)
                })
                .when(icons, |row| {
                    row.child(if own {
                        img(crate::app::home_logo())
                            .size(size_px(32.))
                            .flex_shrink_0()
                            .into_any_element()
                    } else {
                        crate::programs_page::icon_or_initial(
                            app.programs.startup_icons.get(&entry.command),
                            &entry.name,
                            32.,
                            &p,
                        )
                    })
                })
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().text_color(p.text).child(entry.name.clone()))
                        .children(
                            app.programs
                                .startup_facts
                                .get(&entry.command)
                                .map(|facts| explained(facts, tr.at(), &p)),
                        )
                        .child(div().text_xs().text_color(p.dim).truncate().child(detail)),
                )
                .when(entry.windows, |row| {
                    row.child(badge(tr.startup_windows, Tone::Neutral, &p))
                })
                .child(crate::switch::switch(
                    key,
                    on,
                    move |this, _, cx| {
                        if own {
                            set_own(this, !on, cx)
                        } else {
                            set(this, &entry, !on, cx)
                        }
                    },
                    ui,
                    cx,
                )),
        );
    }
    crate::widgets::page_with_sticky(
        "programs",
        Some(PAGE_MAX_WIDTH),
        page_header(info.title, tr.startup_subtitle, &p).into_any_element(),
        bar.into_any_element(),
        vec![card(&p).child(rows).into_any_element()],
        &ui.scroll,
        &p,
        cx,
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::is_own;
    use afla_core::startup::{StartupEntry, StartupSource};
    use afla_core::tray::autostart_command;
    use afla_system::schedule::STARTUP_VALUE;

    fn entry(name: &str, command: &str) -> StartupEntry {
        StartupEntry {
            source: StartupSource::UserRun,
            name: name.to_string(),
            command: command.to_string(),
            enabled: true,
            windows: false,
        }
    }

    #[test]
    fn the_launcher_and_the_older_values_are_our_own() {
        let exe = r"D:\App\AFLA TWEAKS\afla-tweaks.exe";
        for command in [
            autostart_command(exe),
            autostart_command(""),
            format!("\"{exe}\" --startup --background"),
            format!("\"{exe}\" --startup"),
            r"D:\App\afla-tweaks.exe --resident".to_string(),
        ] {
            assert!(is_own(&entry(STARTUP_VALUE, &command)), "{command}");
        }
    }

    #[test]
    fn other_values_are_not_our_own() {
        let exe = r"D:\App\AFLA TWEAKS\afla-tweaks.exe";
        for (name, command) in [
            // The "at sign-in" check's value starts a window, not the launcher.
            (STARTUP_VALUE, format!("\"{exe}\" --scheduled")),
            (STARTUP_VALUE, format!("\"{exe}\" --resident-serve")),
            (STARTUP_VALUE, format!("\"{exe}\"")),
            // Only the arguments count, not a folder named like one.
            (
                STARTUP_VALUE,
                r#""D:\a --resident b\other.exe" /tray"#.to_string(),
            ),
            ("Other", autostart_command(exe)),
            ("AFLA TWEAKS (aggiornamenti)", autostart_command(exe)),
        ] {
            assert!(!is_own(&entry(name, &command)), "{name}: {command}");
        }
    }
}
