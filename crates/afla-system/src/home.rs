//! Where a program lives: what must be closed before it is uninstalled, and
//! which shortcuts are its own and go with it. Taken before uninstalling:
//! what Windows knows of the program goes away with it.
//!
//! Many programs of Windows Installer (Everything, OneCommander) don't tell
//! Windows their folder: for those the files come from its list.

use std::path::{Path, PathBuf};

use afla_core::processes::is_inside;

use crate::installed::{InstalledApp, package_folder, program_folder};
use crate::leftovers::{Kind, Leftover, Outcome};

#[derive(Clone, Debug, Default)]
pub struct Home {
    folder: Option<PathBuf>,
    /// Its programs, as Windows Installer lists them.
    files: Vec<PathBuf>,
    /// Where Windows Installer keeps the icons its shortcuts point to.
    icons: Vec<PathBuf>,
    /// The folders of all the programs, this one's too.
    others: Vec<PathBuf>,
    /// A Store app's package, without the version.
    family: Option<String>,
    /// Windows Installer knows its files, even if none is a program.
    listed: bool,
}

impl Home {
    /// `id` is WinGet's, `app` is Windows' entry for it among `apps`.
    pub fn of(id: &str, app: Option<&InstalledApp>, apps: &[InstalledApp]) -> Self {
        let mut home = Self {
            others: apps.iter().filter_map(program_folder).collect(),
            ..Self::default()
        };
        if let Some(full_name) = id.strip_prefix("MSIX\\") {
            home.folder = package_folder(full_name);
            home.family = afla_core::startup::package_family(full_name);
            return home;
        }
        let Some(app) = app else { return home };
        home.folder = program_folder(app);
        // A setup that carries the real package leaves two entries, one name.
        for entry in apps.iter().filter(|other| other.name == app.name) {
            let Some(code) = crate::msi::code_of(&entry.arp_id) else {
                continue;
            };
            home.listed = true;
            home.files.extend(crate::msi::programs(code));
            home.icons.extend(crate::msi::icons(code));
        }
        home
    }

    /// Whether it can be told if the program is open.
    pub fn is_known(&self) -> bool {
        self.folder.is_some() || self.listed
    }

    /// Whether a file is the program's: not one of another program with a
    /// folder of its own in there (Steam's games).
    fn holds(&self, file: &Path) -> bool {
        self.files.iter().any(|own| same(own, file))
            || self.folder.as_deref().is_some_and(|folder| {
                is_inside(file, folder)
                    && !self
                        .others
                        .iter()
                        .any(|other| is_inside(other, folder) && is_inside(file, other))
            })
    }

    /// Those of `running` (number and file) that are the program's.
    pub fn running(&self, running: &[(u32, PathBuf)]) -> Vec<(u32, PathBuf)> {
        running
            .iter()
            .filter(|(_, exe)| self.holds(exe))
            .cloned()
            .collect()
    }

    /// Its shortcuts on the desktops, in the Start menus and on the taskbar:
    /// those that open something of its own, never by their name alone.
    pub fn shortcuts(&self) -> Vec<OwnShortcut> {
        self.own_among(crate::shortcuts::every_link())
            .into_iter()
            .chain(self.family.iter().flat_map(|family| {
                let links = crate::shortcuts::links_to_package(family).into_iter();
                links.map(|link| OwnShortcut { link, opens: None })
            }))
            .collect()
    }

    fn own_among(&self, links: Vec<(PathBuf, Option<PathBuf>)>) -> Vec<OwnShortcut> {
        links
            .into_iter()
            .filter_map(|(link, target)| {
                let target = target?;
                let own =
                    self.holds(&target) || self.icons.iter().any(|dir| is_inside(&target, dir));
                own.then_some(OwnShortcut {
                    link,
                    opens: Some(target),
                })
            })
            .collect()
    }
}

/// A shortcut of the program about to go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnShortcut {
    link: PathBuf,
    /// `None`: a Store app, gone with its package.
    opens: Option<PathBuf>,
}

/// What became of a program's shortcuts once it was gone.
#[derive(Debug, Default)]
pub struct Cleared {
    pub removed: usize,
    /// Only an administrator may remove them (every account's).
    pub denied: Vec<Leftover>,
    /// They still open something, or Windows kept them: for the user to judge.
    pub kept: Vec<Leftover>,
}

/// Removes the shortcuts that open nothing any more, to the Recycle Bin. Call
/// it only once Windows no longer lists the program.
pub fn clear(shortcuts: &[OwnShortcut]) -> Cleared {
    let mut cleared = Cleared::default();
    for OwnShortcut { link, opens } in shortcuts {
        if std::fs::symlink_metadata(link).is_err() {
            continue;
        }
        let item = Leftover::file(Kind::Shortcut, link.clone());
        if opens.as_ref().is_some_and(|target| target.exists()) {
            cleared.kept.push(item);
            continue;
        }
        match crate::shortcuts::remove(link, false) {
            Outcome::Removed | Outcome::Gone => {
                cleared.removed += 1;
                crate::shortcuts::remove_empty_folder(link);
            }
            Outcome::Denied => cleared.denied.push(item),
            Outcome::Failed(_) => cleared.kept.push(item),
        }
    }
    cleared
}

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(targets: &[&str]) -> Vec<(PathBuf, Option<PathBuf>)> {
        let link = |at: usize| PathBuf::from(format!(r"D:\Desktop\{at}.lnk"));
        targets
            .iter()
            .enumerate()
            .map(|(at, target)| (link(at), (!target.is_empty()).then(|| target.into())))
            .collect()
    }

    fn opened(home: &Home, targets: &[&str]) -> Vec<String> {
        home.own_among(links(targets))
            .into_iter()
            .map(|own| own.opens.unwrap().display().to_string())
            .collect()
    }

    #[test]
    fn a_program_s_processes_are_those_of_its_folder() {
        let running: Vec<(u32, PathBuf)> = [
            (10, r"C:\Program Files (x86)\Steam\steam.exe"),
            (
                11,
                r"c:\program files (x86)\steam\bin\cef\steamwebhelper.exe",
            ),
            (
                12,
                r"C:\Program Files (x86)\Steam\steamapps\common\Gioco\gioco.exe",
            ),
            (13, r"C:\Program Files (x86)\SteamTools\tools.exe"),
        ]
        .map(|(pid, exe)| (pid, PathBuf::from(exe)))
        .into();
        let steam = PathBuf::from(r"C:\Program Files (x86)\Steam");
        let game = steam.join(r"steamapps\common\Gioco");
        let found = |folder: &PathBuf| -> Vec<u32> {
            let home = Home {
                folder: Some(folder.clone()),
                others: vec![steam.clone(), game.clone()],
                ..Home::default()
            };
            home.running(&running)
                .into_iter()
                .map(|(pid, _)| pid)
                .collect()
        };
        assert_eq!(found(&steam), [10, 11]);
        assert_eq!(found(&game), [12]);
    }

    /// Everything and OneCommander on the user's PC: no folder in Windows'
    /// entry, so they stayed open and their shortcuts stayed too.
    #[test]
    fn a_program_that_tells_no_folder_is_known_by_its_files() {
        let home = Home {
            files: vec![r"C:\Program Files\Everything\Everything.exe".into()],
            icons: vec![r"C:\WINDOWS\Installer\{EB4460E4}".into()],
            listed: true,
            ..Home::default()
        };
        assert!(home.is_known());
        let running = [
            (7, r"C:\Program Files\EVERYTHING\Everything.exe".into()),
            (8, r"C:\Program Files\Other\Everything.exe".into()),
        ];
        assert_eq!(home.running(&running), running[..1]);
        assert_eq!(
            opened(
                &home,
                &[
                    r"C:\Program Files\Everything\Everything.exe",
                    r"C:\Windows\Installer\{EB4460E4}\_6E16.exe",
                    r"C:\Windows\Installer\{AAAA}\_6E16.exe",
                    "",
                ],
            ),
            [
                r"C:\Program Files\Everything\Everything.exe",
                r"C:\Windows\Installer\{EB4460E4}\_6E16.exe",
            ]
        );
    }

    /// Inno Setup writes the folder with "\" at the end (Zed, Windscribe): the
    /// program was taken for another one inside its own folder, so 0.5.0 never
    /// saw it open.
    #[test]
    fn a_folder_that_ends_with_a_bar_is_still_the_program_s() {
        let program = InstalledApp {
            name: "Zed".into(),
            location: Some(std::env::temp_dir().join(r"Zed\")),
            ..InstalledApp::default()
        };
        let folder = program.location.clone().unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        let home = Home::of("", Some(&program), std::slice::from_ref(&program));
        let running = [(7, folder.join("zed.exe"))];
        assert_eq!(home.running(&running), running);
        let _ = std::fs::remove_dir(&folder);
    }

    #[test]
    fn the_shortcuts_of_a_program_inside_another_are_not_its_own() {
        let home = Home {
            folder: Some(r"C:\Steam".into()),
            others: vec![r"C:\Steam".into(), r"C:\Steam\common\Game".into()],
            ..Home::default()
        };
        assert_eq!(
            opened(
                &home,
                &[
                    r"C:\Steam\steam.exe",
                    r"C:\Steam\common\Game\game.exe",
                    r"C:\SteamOther\x.exe",
                ],
            ),
            [r"C:\Steam\steam.exe"]
        );
        assert!(!Home::default().is_known());
    }

    /// Real shortcuts, in a temporary folder: the program goes, its shortcut
    /// goes; one that still opens something stays.
    #[cfg(windows)]
    #[test]
    fn only_shortcuts_that_open_nothing_go() {
        let dir = std::env::temp_dir().join(format!("afla-home-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("program")).unwrap();
        let mut own = Vec::new();
        for name in ["gone", "stays"] {
            let exe = dir.join("program").join(format!("{name}.exe"));
            std::fs::write(&exe, b"x").unwrap();
            let link = crate::shortcuts::create_in(&exe, name, &dir).unwrap();
            own.push(OwnShortcut {
                link,
                opens: Some(exe),
            });
        }
        std::fs::remove_file(dir.join(r"program\gone.exe")).unwrap();
        let cleared = clear(&own);
        assert_eq!((cleared.removed, cleared.denied.len()), (1, 0));
        assert_eq!(cleared.kept.len(), 1);
        assert_eq!(cleared.kept[0].path(), Some(dir.join("stays.lnk")));
        assert!(!dir.join("gone.lnk").exists() && dir.join("stays.lnk").exists());
        // Nothing left to do the second time.
        assert_eq!(clear(&own[..1]).removed, 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `cargo test -p afla-system home:: -- --ignored --nocapture`: for each
    /// program of this PC, how it would be recognized. Reads only.
    #[test]
    #[ignore = "reads this PC"]
    fn every_program_of_this_pc_is_looked_at() {
        let apps = crate::installed::every_entry();
        let started = std::time::Instant::now();
        // Microsoft has a hundred parts of its developer tools in there.
        let others = |app: &&InstalledApp| {
            !app.publisher
                .as_deref()
                .is_some_and(|by| by.contains("Microsoft"))
        };
        for app in apps.iter().filter(others) {
            let home = Home::of(&app.arp_id, Some(app), &apps);
            let shortcuts = home.shortcuts();
            if !home.is_known() || home.folder.is_none() && !home.files.is_empty() {
                println!(
                    "{}\tknown {}\t{:?}",
                    app.name,
                    home.is_known(),
                    home.files.first()
                );
            }
            for own in shortcuts {
                println!("    {}\t{}", app.name, own.link.display());
            }
        }
        println!("{} programs in {:?}", apps.len(), started.elapsed());
    }
}
