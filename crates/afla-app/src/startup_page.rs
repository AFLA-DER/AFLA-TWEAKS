//! Programs › Startup (PRD §6.4): the programs that start with Windows, each
//! with an on/off switch like Task Manager's. Nothing is deleted or added.

use afla_core::format::{bytes, duration, seconds};
use afla_core::log::LogTag;
use afla_core::settings::{Settings, UiMode};
use afla_core::startup::{
    Boot, BootWork, StartupEntry, StartupFacts, StartupFilter, StartupSort, StartupSource, visible,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::collections::HashMap;
use std::sync::Arc;

use crate::app::{AflaApp, dev_env};
use crate::details::Detail;
use crate::i18n::{Tr, startup as text};
use crate::pages::Page;
use crate::resident_link::{self, TweakError};
use crate::settings_store;
use crate::widgets::*;

/// The width of a row's icon, weight and switch, which their titles follow.
const ICON: f32 = 32.;
const WEIGHT_COLUMN: f32 = 90.;
const BOOT_COLUMN: f32 = 72.;
const SWITCH_COLUMN: f32 = 68.;

/// Reads the entries again (after a change or the first showing), off the
/// window's thread: checking who signed each program takes a moment. Their
/// icons come from the PC too.
pub(crate) fn reload(app: &AflaApp, cx: &mut Context<AflaApp>) {
    let own = own_entry(app, &settings_store::settings(cx));
    let task = cx.background_executor().spawn(async move {
        let list = afla_system::startup::list();
        let icons: Vec<(String, Vec<u8>)> = list
            .iter()
            .filter_map(|entry| Some((entry.command.clone(), afla_system::startup::icon(entry)?)))
            .collect();
        let facts: HashMap<String, StartupFacts> = list
            .iter()
            .map(|entry| entry.command.clone())
            .zip(afla_system::startup::facts(&list))
            .collect();
        let boot = match dev_env("AFLA_DEV_STARTUP") {
            Some(_) => Some(made_up(&list)),
            None => settings_store::boot(),
        };
        // Ours too: it starts with the others.
        let all: Vec<_> = list.iter().cloned().chain([own]).collect();
        let work = boot
            .as_ref()
            .map(|boot| afla_system::startup::at_boot(&all, boot));
        let commands = all.into_iter().map(|entry| entry.command);
        let work: HashMap<_, _> = commands
            .zip(work.unwrap_or_default())
            .filter_map(|(command, work)| Some((command, work?)))
            .collect();
        let boot = boot.map(|boot| (boot.when, work));
        let own_approved = afla_system::startup::own_approved();
        (list, icons, facts, boot, own_approved)
    });
    cx.spawn(async move |this, cx| {
        let (list, icons, facts, boot, own_approved) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.programs.startup = Some(list);
            this.programs.own_approved = own_approved;
            this.programs.startup_facts = facts;
            this.programs.startup_boot = boot;
            this.programs.startup_icons = icons
                .into_iter()
                .map(|(command, png)| (command, Arc::new(Image::from_bytes(ImageFormat::Png, png))))
                .collect();
            cx.notify();
        });
    })
    .detach();
}

/// Development builds only: AFLA_DEV_STARTUP=boot.
fn made_up(list: &[StartupEntry]) -> Boot {
    let programs = list.iter().enumerate().skip(1).map(|(at, entry)| {
        let work = BootWork {
            cpu_ms: 180 + at as u64 * 1370,
            disk: at as u64 * 41_000_000,
        };
        let file = afla_core::startup::program_path(&entry.command);
        (file.to_string(), work)
    });
    Boot {
        when: 1_798_355_520,
        programs: programs.collect(),
    }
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
        title: STARTUP_VALUE.to_string(),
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
    reload(app, cx);
    cx.notify();
}

/// Turns one entry on or off in Windows. Those of all the users need the
/// administrator: the resident has it.
pub(crate) fn write(
    entry: &StartupEntry,
    on: bool,
    cx: &App,
) -> impl Future<Output = Result<(), TweakError>> + use<> {
    let job = (!entry.source.is_user()).then(|| resident_link::startup_set(cx, entry, on));
    let entry = entry.clone();
    async move {
        if let Some(job) = job {
            let answer = job.answer.await.unwrap_or(Err(TweakError::NoResident));
            // Without a resident the app itself may have the rights.
            if answer != Err(TweakError::NoResident) || !afla_system::processes::is_elevated() {
                return answer.map(|_| ());
            }
        }
        afla_system::startup::set_enabled(entry.source, &entry.name, on).map_err(TweakError::Failed)
    }
}

/// Turns one entry on or off: a backup first when the user asked for one
/// before every change, then a notification and a log line.
fn set(entry: &StartupEntry, on: bool, cx: &mut Context<AflaApp>) {
    if settings_store::settings(cx).backups.before_changes {
        settings_store::auto_backup(cx);
    }
    let job = write(entry, on, cx);
    let entry = entry.clone();
    cx.spawn(async move |this, cx| {
        let result = job.await;
        let _ = this.update(cx, |app, cx| {
            let tr = crate::i18n::tr(cx);
            match result {
                Ok(()) => {
                    let done = if on {
                        tr.startup_turned_on
                    } else {
                        tr.startup_turned_off
                    };
                    let said = format!("{done}: {}", entry.title);
                    settings_store::set_notice_in(cx, LogTag::Windows, said, true);
                    // The switch moves at once; the list is read again after.
                    for shown in app.programs.startup.iter_mut().flatten() {
                        if shown.source == entry.source && shown.name == entry.name {
                            shown.enabled = on;
                        }
                    }
                }
                Err(error) => {
                    let error = resident_link::error_text(cx, error);
                    settings_store::set_failure_in(cx, LogTag::Windows, error)
                }
            }
            reload(app, cx);
            cx.notify();
        });
    })
    .detach();
}

/// What the program is for.
fn purpose(facts: &StartupFacts, at: usize) -> String {
    match (text::known(facts), &facts.description) {
        _ if facts.is_script() => text::SCRIPT[at].replace("{program}", &facts.program),
        (Some((purpose, _)), _) => purpose[at].to_string(),
        (None, Some(description)) => text::FILE_SAYS[at].replace("{text}", description),
        (None, None) => text::UNKNOWN[at].to_string(),
    }
}

/// Everything about an entry: opened with a click on its row.
fn detail(
    entry: &StartupEntry,
    facts: Option<&StartupFacts>,
    boot: String,
    source: &'static str,
    pro: bool,
    at: usize,
) -> Detail {
    let mut about = Vec::new();
    let (mut short, mut more) = (String::new(), String::new());
    if let Some(facts) = facts {
        short = purpose(facts, at);
        if let Some((_, advice)) = text::known(facts) {
            more = match facts.signer {
                Some(_) => text::ADVICE[advice as usize][at],
                None if facts.packaged => text::ADVICE[advice as usize][at],
                None => text::NAME_ONLY[at],
            }
            .to_string();
        }
        let weight = if facts.is_script() {
            text::SCRIPT_WEIGHT[at].to_string()
        } else if facts.memory == 0 {
            text::NOT_RUNNING[at].to_string()
        } else {
            let time = if facts.cpu_seconds < 60 {
                text::SHORT[at].to_string()
            } else {
                duration(facts.cpu_seconds)
            };
            format!(
                "{} · {}",
                text::MEMORY[at].replace("{size}", &bytes(facts.memory)),
                text::CPU[at].replace("{time}", &time)
            )
        };
        about.push((IconName::Gauge, text::WEIGHT_NOW[at], weight.into()));
        about.push((IconName::Rocket, text::BOOT_FACT[at], boot.into()));
        about.push(match &facts.signer {
            Some(name) => (
                IconName::ShieldCheck,
                text::FILE[at],
                text::SIGNED[at].replace("{name}", name).into(),
            ),
            None if facts.packaged => (
                IconName::ShieldCheck,
                text::FILE[at],
                text::PACKAGED[at].into(),
            ),
            None => (
                IconName::ShieldAlert,
                text::FILE[at],
                text::NOT_SIGNED[at].into(),
            ),
        });
    }
    about.push((IconName::User, text::WHOSE[at], source.into()));
    if pro {
        about.push((
            IconName::Terminal,
            text::COMMAND[at],
            entry.command.clone().into(),
        ));
    }
    Detail {
        title: entry.title.clone().into(),
        short: short.into(),
        more: more.into(),
        facts: about,
        writes: None,
    }
}

/// The titles of the columns: a click sorts, a second one turns the order round.
fn columns(s: Settings, boot: bool, ui: &Ui, tr: &'static Tr) -> Div {
    let p = ui.p;
    let mut row = h_flex()
        .gap_4()
        .items_center()
        .text_xs()
        .child(div().w(size_px(ICON)).flex_shrink_0());
    let all = [
        (
            "startup-by-name",
            tr.programs_col_program,
            StartupSort::Name,
            None,
        ),
        (
            "startup-by-weight",
            text::WEIGHT[s.language as usize],
            StartupSort::Weight,
            Some(WEIGHT_COLUMN),
        ),
        (
            "startup-by-boot",
            text::BOOT[s.language as usize],
            StartupSort::Boot,
            Some(BOOT_COLUMN),
        ),
        (
            "startup-by-state",
            tr.programs_col_state,
            StartupSort::State,
            Some(SWITCH_COLUMN),
        ),
    ];
    let shown = |by: StartupSort| boot || by != StartupSort::Boot;
    for (key, name, by, width) in all.into_iter().filter(|(.., by, _)| shown(*by)) {
        // The heaviest and the ones that are on come first, names from A.
        let descending = (by != StartupSort::Name) != s.programs.startup_reversed;
        let title = sort_button(
            key,
            name,
            (s.programs.startup_sort == by).then_some(descending),
            width.is_some(),
            move |_, _, cx| {
                settings_store::save_view(cx, |s| {
                    let same = s.programs.startup_sort == by;
                    s.programs.startup_reversed = same && !s.programs.startup_reversed;
                    s.programs.startup_sort = by;
                });
            },
            &p,
        );
        row = row.child(match width {
            None => h_flex().flex_1().min_w_0().child(title),
            Some(width) => h_flex()
                .w(size_px(width))
                .flex_shrink_0()
                .justify_end()
                .child(title),
        });
    }
    row
}

pub fn render(
    app: &mut AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    // Read at the first showing.
    if !std::mem::replace(&mut app.programs.startup_asked, true) {
        reload(app, cx);
    }
    let p = ui.p;
    let at = tr.at();
    let pro = s.mode == UiMode::Pro;
    let view = s.programs;
    let query = app.startup_query.read(cx).value().to_string();
    let mut entries = app.programs.startup.clone().unwrap_or_default();
    let reading = app.programs.startup.is_none();
    if !reading {
        entries.push(own_entry(app, &s));
    }
    let mut list = visible(
        &entries,
        pro,
        view.startup_filter,
        &query,
        view.startup_sort,
    );
    if view.startup_sort == StartupSort::Weight {
        let facts = &app.programs.startup_facts;
        // A stable sort: the same weight stays in order of name.
        list.sort_by_key(|entry| {
            std::cmp::Reverse(facts.get(&entry.command).map_or(0, |facts| facts.memory))
        });
    }
    if view.startup_sort == StartupSort::Boot {
        let work = |entry: &StartupEntry| {
            let (_, work) = app.programs.startup_boot.as_ref()?;
            Some(work.get(&entry.command)?.cpu_ms)
        };
        list.sort_by_key(|entry| std::cmp::Reverse(work(entry)));
    }
    if view.startup_reversed {
        list.reverse();
    }
    // Base leaves out Windows' entries and those of every account: it says so.
    let left_out = if pro {
        0
    } else {
        visible(
            &entries,
            true,
            StartupFilter::All,
            &query,
            view.startup_sort,
        )
        .len()
            - visible(
                &entries,
                false,
                StartupFilter::All,
                &query,
                view.startup_sort,
            )
            .len()
    };
    let info = Page::Programs.info(s.language, s.mode);
    let field = search_box(
        "startup-search",
        &app.startup_query,
        false,
        tr.programs_clear_search,
        window,
        ui,
        cx,
    )
    .flex_1()
    .min_w(size_px(160.));
    let mut bar = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(crate::programs_page::tabs(ui, tr, s, cx))
        .child(field);
    // Base shows only the user's own programs, so the filter is Pro only.
    if pro {
        let values = [
            StartupFilter::All,
            StartupFilter::Windows,
            StartupFilter::Programs,
        ]
        .map(|filter| {
            (
                filter,
                visible(&entries, pro, filter, "", StartupSort::Name).len(),
            )
        });
        bar = bar.child(crate::services_page::owner_filter(
            "startup-filter",
            crate::i18n::tools::tools(cx).services.owners[0],
            values,
            view.startup_filter,
            ui,
            cx,
            |filter, cx| settings_store::save_view(cx, |s| s.programs.startup_filter = filter),
        ));
    }
    let note = |words: String| div().text_xs().text_color(p.muted).child(words);
    let boot = app.programs.startup_boot.as_ref();
    let mut rows = v_flex().child(columns(s, boot.is_some(), ui, tr).pb_2());
    if list.is_empty() {
        let text = if reading {
            tr.programs_reading_installed
        } else if entries.is_empty() {
            tr.startup_empty
        } else {
            tr.logs_nothing_found
        };
        rows = v_flex().child(status_line(IconName::Rocket, text, &p));
    }
    for (index, entry) in list.into_iter().enumerate() {
        let source = match entry.source {
            source if source.is_user() => tr.startup_mine,
            _ => tr.startup_all_users,
        };
        let on = entry.enabled;
        // `list` never holds our own name, so only our entry has it.
        let own = is_own(&entry);
        let facts = app.programs.startup_facts.get(&entry.command);
        let icon = if own {
            img(crate::app::home_logo())
                .size(size_px(ICON))
                .flex_shrink_0()
                .into_any_element()
        } else {
            crate::programs_page::icon_or_initial(
                app.programs.startup_icons.get(&entry.command),
                &entry.title,
                ICON,
                &p,
            )
        };
        // Advice only on a file somebody answers for.
        let advice = facts.and_then(|facts| {
            let (_, advice) = text::known(facts)?;
            Some(match (&facts.signer, advice) {
                (None, _) if !facts.packaged => badge(text::CHECK_IT[at], Tone::Accent, &p),
                // Already done.
                (_, text::Advice::Free) if !on => return None,
                (_, text::Advice::Free) => {
                    badge(text::ADVICE[advice as usize][at], Tone::Success, &p)
                }
                _ => badge(text::ADVICE[advice as usize][at], Tone::Neutral, &p),
            })
        });
        let weight = facts
            .filter(|facts| facts.memory > 0 && !facts.is_script())
            .map_or("–".to_string(), |facts| bytes(facts.memory));
        let about = facts.map_or(source.to_string(), |facts| purpose(facts, at));
        let work = boot.and_then(|(_, work)| work.get(&entry.command));
        let words = match (boot, work) {
            _ if facts.is_some_and(StartupFacts::is_script) => text::SCRIPT_WEIGHT[at].into(),
            (Some((when, _)), work) => {
                let words = work.map_or(text::BOOT_NOTHING[at].to_string(), |work| {
                    (text::BOOT_WORK[at])
                        .replace("{time}", &seconds(work.cpu_ms))
                        .replace("{size}", &bytes(work.disk))
                });
                words.replace("{when}", &crate::storage_page::when(*when))
            }
            (None, _) if s.start_with_windows => text::BOOT_NEXT[at].into(),
            (None, _) => text::BOOT_OFF[at].into(),
        };
        let opened = detail(&entry, facts, words, source, pro, at);
        let number = |words: String, width: f32| {
            div()
                .w(size_px(width))
                .flex_shrink_0()
                .text_right()
                .font_family(MONO)
                .text_xs()
                .text_color(p.muted)
                .child(words)
        };
        let work = work.map_or("–".to_string(), |work| seconds(work.cpu_ms));
        let work = boot.map(|_| number(work, BOOT_COLUMN));
        let key = format!("startup-{index}-{}", entry.name);
        rows = rows.child(
            list_row(&p)
                .id(("startup-row", index))
                .role(Role::Button)
                .aria_label(entry.title.clone())
                .gap_4()
                .cursor_pointer()
                .hover(|row| row.bg(p.raised))
                .on_click(move |_, _, cx| crate::details::open(opened.clone(), cx))
                .child(icon)
                .child(row_text(entry.title.clone(), about, &p))
                .children(entry.windows.then(|| badge("Windows", Tone::Neutral, &p)))
                .children(advice)
                .child(number(weight, WEIGHT_COLUMN))
                .children(work)
                .child(
                    h_flex()
                        .w(size_px(SWITCH_COLUMN))
                        .flex_shrink_0()
                        .justify_end()
                        .child(crate::switch::switch(
                            key,
                            on,
                            move |this, _, cx| {
                                cx.stop_propagation();
                                if own {
                                    set_own(this, !on, cx)
                                } else {
                                    set(&entry, !on, cx)
                                }
                            },
                            ui,
                            cx,
                        )),
                ),
        );
    }
    crate::widgets::page_with_sticky(
        "programs",
        Some(PAGE_MAX_WIDTH),
        page_header(info.title, tr.startup_subtitle, &p).into_any_element(),
        bar.into_any_element(),
        vec![
            card(&p)
                .child(rows)
                .children(boot.map(|_| note(text::BOOT_NOTE[at].into())))
                .children(
                    (left_out > 0).then(|| {
                        note(text::LEFT_OUT[at].replace("{count}", &left_out.to_string()))
                    }),
                )
                .into_any_element(),
        ],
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
            title: name.to_string(),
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
