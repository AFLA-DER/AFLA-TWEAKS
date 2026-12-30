//! Before uninstalling: which of the chosen programs are open now, and the
//! buttons that close them, alone or before uninstalling. An open program
//! keeps its files busy, and its uninstaller leaves them behind or gives up.
//! AFLA TWEAKS itself goes last, with its own uninstaller.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use afla_core::log::LogTag;
use afla_core::winget::InstallKind;
use afla_system::home::Home;
use afla_system::installed::running_now;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::uninstall as text;
use crate::programs_bar::ProgramsPopup;

/// How long a program has to close by itself, asked as its X does.
const CLOSE_WITHIN: Duration = Duration::from_secs(8);
const LOOK_EVERY: Duration = Duration::from_millis(1500);

/// A chosen program: its name and where it lives.
#[derive(Clone)]
struct Place {
    name: String,
    home: Home,
}

/// What of one program is open: its processes, number and file.
#[derive(Clone)]
struct Open {
    name: String,
    processes: Vec<(u32, PathBuf)>,
}

/// What the uninstall question knows of the programs still open.
#[derive(Default)]
pub struct StillOpen {
    places: Vec<Place>,
    open: Vec<Open>,
    /// Looked at least once.
    known: bool,
    /// "Uninstall" was clicked before the first look.
    wanted: bool,
    /// Being closed now.
    pub closing: bool,
    /// Something didn't let itself be closed.
    pub stuck: bool,
    /// Looks again while the question is open.
    look: Option<Task<()>>,
}

impl StillOpen {
    /// The open programs' names, ", " between them; none: `None`.
    pub fn names(&self) -> Option<String> {
        let names: Vec<&str> = self.open.iter().map(|open| open.name.as_str()).collect();
        (!names.is_empty()).then(|| names.join(", "))
    }

    /// Those that can't be told open or closed: Windows doesn't say where
    /// they are.
    pub fn unknown(&self) -> Option<String> {
        let unknown = self.places.iter().filter(|place| !place.home.is_known());
        let names: Vec<&str> = unknown.map(|place| place.name.as_str()).collect();
        (!names.is_empty()).then(|| names.join(", "))
    }
}

/// AFLA TWEAKS itself, by its name in Windows' list.
pub fn is_own(name: &str) -> bool {
    name.eq_ignore_ascii_case(afla_system::install::FOLDER_NAME)
}

/// Opens the app's own uninstaller, if it was chosen and nothing else is left
/// to do: the other programs are gone and the window of their traces is
/// closed. It asks before removing anything and before closing this window.
pub fn own_last(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let programs = &mut app.programs;
    if !programs.own_last || programs.installing || programs.leftovers.open {
        return;
    }
    programs.own_last = false;
    let started = afla_system::install::installed_exe()
        .ok_or_else(|| text::OWN_MISSING[crate::i18n::at(cx)].to_string())
        .and_then(|exe| {
            std::process::Command::new(exe)
                .arg(afla_system::install::UNINSTALL_ARG)
                .spawn()
                .map_err(|error| error.to_string())
        });
    if let Err(error) = started {
        crate::settings_store::set_failure_in(cx, LogTag::Install, error);
    }
    cx.notify();
}

fn places(chosen: Vec<(String, String)>) -> Vec<Place> {
    let apps = afla_system::installed::every_entry();
    chosen
        .into_iter()
        .map(|(id, name)| {
            let app = crate::leftovers::windows_entry(&id, &name, &apps);
            Place {
                home: Home::of(&id, app, &apps),
                name,
            }
        })
        .collect()
}

fn look(places: &[Place]) -> Vec<Open> {
    let running = running_now();
    places
        .iter()
        .map(|place| Open {
            name: place.name.clone(),
            processes: place.home.running(&running),
        })
        .filter(|open| !open.processes.is_empty())
        .collect()
}

/// Opens the uninstall question, and keeps looking at what is open while it
/// is on screen: a program the user closes leaves it by itself.
pub fn ask(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.programs.popup = Some(ProgramsPopup::Uninstall);
    let chosen: Vec<(String, String)> = app
        .programs
        .chosen_installed
        .iter()
        // This window: its uninstaller closes it when its turn comes.
        .filter(|(_, name)| !is_own(name))
        .map(|(id, name)| (id.to_string(), name.to_string()))
        .collect();
    if chosen.is_empty() {
        // Alone, its own window asks.
        return crate::programs_page::start_install(app, InstallKind::Uninstall, cx);
    }
    let task = cx.spawn(async move |this, cx| {
        let places = cx
            .background_executor()
            .spawn(async move { places(chosen) })
            .await;
        loop {
            let looked = places.clone();
            let open = cx
                .background_executor()
                .spawn(async move { look(&looked) })
                .await;
            let goes_on = this.update(cx, |this, cx| {
                if this.programs.popup != Some(ProgramsPopup::Uninstall) {
                    return false;
                }
                let state = &mut this.programs.still_open;
                if !state.known {
                    state.places = places.clone();
                }
                state.known = true;
                state.stuck &= !open.is_empty();
                state.open = open;
                if std::mem::take(&mut state.wanted) && state.open.is_empty() {
                    crate::programs_page::start_install(this, InstallKind::Uninstall, cx);
                    return false;
                }
                cx.notify();
                true
            });
            if !goes_on.unwrap_or(false) {
                return;
            }
            cx.background_executor().timer(LOOK_EVERY).await;
        }
    });
    app.programs.still_open = StillOpen {
        look: Some(task),
        ..Default::default()
    };
    cx.notify();
}

/// The question's red button: closes what is open, then uninstalls. What
/// can't be closed is told, and the next click goes on anyway.
pub fn go(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let state = &mut app.programs.still_open;
    if state.closing {
        return;
    }
    if !state.known {
        state.wanted = true;
        return;
    }
    if state.open.is_empty() || state.stuck {
        state.look = None;
        crate::programs_page::start_install(app, InstallKind::Uninstall, cx);
        return;
    }
    close_open(app, true, cx);
}

/// Closes the chosen programs that are open; `uninstall`: then removes them,
/// if all of them closed. Without it the question stays, for the user to
/// go on or not.
pub fn close_open(app: &mut AflaApp, uninstall: bool, cx: &mut Context<AflaApp>) {
    let state = &mut app.programs.still_open;
    if state.closing {
        return;
    }
    state.closing = true;
    let places = state.places.clone();
    let task = cx
        .background_executor()
        .spawn(async move { close(&places, CLOSE_WITHIN) });
    cx.spawn(async move |this, cx| {
        let left = task.await;
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.programs.still_open;
            state.closing = false;
            state.stuck = !left.is_empty();
            state.open = left;
            // Cancelled in the meantime: closed, not uninstalled.
            if uninstall && !state.stuck && this.programs.popup == Some(ProgramsPopup::Uninstall) {
                this.programs.still_open.look = None;
                crate::programs_page::start_install(this, InstallKind::Uninstall, cx);
            }
            cx.notify();
        });
    })
    .detach();
    cx.notify();
}

/// Closes the programs as their X does, ends what is still there after a
/// while, and gives what stays open.
fn close(places: &[Place], within: Duration) -> Vec<Open> {
    let numbers = |open: &[Open]| -> Vec<u32> {
        let all = open.iter().flat_map(|open| &open.processes);
        all.map(|(pid, _)| *pid).collect()
    };
    let mut open = look(places);
    afla_system::install::ask_to_close(&numbers(&open));
    let since = Instant::now();
    while !open.is_empty() && since.elapsed() < within {
        std::thread::sleep(Duration::from_millis(400));
        open = look(places);
    }
    for (pid, exe) in open.iter().flat_map(|open| &open.processes) {
        // What it can't end is still there at the next look.
        let _ = afla_system::processes::end_pid(*pid, exe);
    }
    if !open.is_empty() {
        std::thread::sleep(Duration::from_millis(700));
        open = look(places);
    }
    open
}

#[cfg(all(test, windows))]
mod tests {
    use std::process::{Command, Stdio};
    use std::time::Duration;

    use super::{Place, close, look};

    /// Ends only the copy of ping it starts itself.
    #[test]
    fn an_open_program_is_found_and_closed() {
        let folder = std::env::temp_dir().join(format!("afla-open-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let exe = folder.join("prova.exe");
        let ping = afla_system::processes::windows_dir().join(r"System32\PING.EXE");
        std::fs::copy(ping, &exe).unwrap();
        let mut child = Command::new(&exe)
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let program = afla_system::installed::InstalledApp {
            name: "Prova".into(),
            location: Some(folder.clone()),
            ..Default::default()
        };
        let places = [Place {
            name: "Prova".into(),
            home: afla_system::home::Home::of("", Some(&program), std::slice::from_ref(&program)),
        }];
        let open = look(&places);
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].processes, [(child.id(), exe)]);
        let left = close(&places, Duration::from_millis(500));
        assert!(left.is_empty());
        assert!(child.wait().is_ok());
        assert!(look(&places).is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
