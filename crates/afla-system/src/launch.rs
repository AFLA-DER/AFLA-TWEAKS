//! How an installed program starts and where its files are: as the Start menu
//! starts it, never through what removes, repairs or installs it.

use std::path::{Path, PathBuf};

use afla_core::leftovers::{keys, squeeze};
use afla_core::winget::same_program;

use crate::installed::InstalledApp;

/// What starts a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// Its shortcut, or its own file.
    File(PathBuf),
    /// An app installed as a package, by the name Windows starts it with.
    App(String),
    /// A game its launcher starts.
    Address(String),
}

/// What the menu of an installed program can do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Launch {
    pub start: Option<Start>,
    /// Its file, or its folder.
    pub place: Option<PathBuf>,
}

/// What this PC can start.
#[derive(Default)]
pub struct StartMenu {
    /// The shortcuts, with what each opens (`None`: Windows Installer's own).
    links: Vec<(PathBuf, Option<PathBuf>)>,
    /// The packaged apps: their name in Start and the one that starts them.
    apps: Vec<(String, String)>,
}

impl StartMenu {
    /// Off the window's thread.
    pub fn read() -> Self {
        Self {
            links: crate::shortcuts::every_link(),
            apps: imp::apps(),
        }
    }

    /// An app installed as a package; `full_name`: its package's.
    pub fn package(&self, full_name: &str, name: &str) -> Launch {
        let family = afla_core::startup::package_family(full_name).unwrap_or_default();
        let of = |id: &str| (id.split_once('!')).is_some_and(|(one, _)| one == family);
        let mut own = self
            .apps
            .iter()
            .filter(|(_, id)| of(id))
            .collect::<Vec<_>>();
        // A package can have many: the one with its name first.
        own.sort_by_key(|(one, _)| !same_program(name, one));
        Launch {
            start: own.first().map(|(_, id)| Start::App(id.clone())),
            place: crate::installed::package_folder(full_name),
        }
    }

    /// A program without an entry of Windows': only an app called just like it.
    pub fn named(&self, name: &str) -> Launch {
        let Some((_, id)) = (self.apps.iter()).find(|(one, _)| same_program(name, one)) else {
            return Launch::default();
        };
        let family = id.split('!').next();
        let own = (crate::installed::packages().into_iter())
            .find(|package| Some(package.family.as_str()) == family);
        Launch {
            start: Some(Start::App(id.clone())),
            place: own.map(|package| package.folder),
        }
    }

    /// A program of Windows' list, with the folder of its files.
    pub fn program(&self, app: &InstalledApp, folder: Option<&Path>) -> Launch {
        if let Some(game) = crate::installed::steam_id(&app.arp_id) {
            return Launch {
                start: Some(Start::Address(format!("steam://rungameid/{game}"))),
                place: folder.map(Path::to_path_buf),
            };
        }
        let own = self.own_file(app, folder);
        let link = self.link(app, folder, own.as_deref());
        let target = link.and_then(|(_, target)| target.clone());
        let start = link.map(|(link, _)| link.clone()).or(own.clone());
        Launch {
            start: start.map(Start::File),
            // Not the icon Windows Installer keeps for its own shortcuts.
            place: (target.filter(|file| file.is_file()))
                .filter(|file| !within(file, &crate::processes::windows_dir()))
                .or(own)
                .or(folder.map(Path::to_path_buf)),
        }
    }

    /// Its shortcut: the one with its name, else the only program of its folder
    /// that has one.
    fn link(
        &self,
        app: &InstalledApp,
        folder: Option<&Path>,
        own: Option<&Path>,
    ) -> Option<&(PathBuf, Option<PathBuf>)> {
        let wanted = keys(&app.name, None).full;
        let inside = |target: &Option<PathBuf>| {
            (target.as_deref().zip(folder)).is_some_and(|(file, folder)| within(file, folder))
        };
        let good = self.links.iter().filter(|(link, target)| {
            let opens = target.as_deref().is_none_or(|file| {
                app.uninstaller.as_deref() != Some(file)
                    && starts(file)
                    && !removes(file, &app.name)
            });
            opens && !removes(link, &app.name)
        });
        let (mut named, mut others) = (Vec::new(), Vec::new());
        for one in good {
            let name = stem(&one.0);
            if same_program(&app.name, &name)
                || !wanted.is_empty() && keys(&name, None).full == wanted
            {
                named.push(one);
            } else if inside(&one.1) {
                others.push(one);
            }
        }
        named.sort_by_key(|(_, target)| !inside(target));
        if let Some(one) = named.first() {
            return Some(one);
        }
        let of_own = (others.iter()).find(|(_, target)| own.is_some() && target.as_deref() == own);
        let first = others.first()?;
        of_own
            .or((others.iter().all(|one| one.1 == first.1)).then_some(first))
            .copied()
    }

    /// Its own program: the one with its name in its folder, else the one its
    /// icon comes from. Not one that works in a terminal.
    fn own_file(&self, app: &InstalledApp, folder: Option<&Path>) -> Option<PathBuf> {
        let named = folder.and_then(|dir| crate::installed::find_program_exe(dir, &app.name));
        let icon = app.icon.as_ref().map(|(file, _)| file.clone());
        named.into_iter().chain(icon).find(|file| {
            is_kind(file, &["exe"])
                && app.uninstaller.as_ref() != Some(file)
                && !within(file, &crate::processes::windows_dir())
                && !removes(file, &app.name)
                && has_windows(file)
        })
    }
}

fn stem(file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

fn is_kind(file: &Path, kinds: &[&str]) -> bool {
    let kind = file.extension().unwrap_or_default();
    kinds.iter().any(|one| kind.eq_ignore_ascii_case(one))
}

fn starts(file: &Path) -> bool {
    is_kind(file, &["exe", "bat", "cmd"])
}

fn within(file: &Path, folder: &Path) -> bool {
    let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    lower(file).starts_with(lower(folder))
}

/// Whether a program or a shortcut, by its name, removes, repairs or installs
/// `name` instead of starting it. A program called just so is that program.
fn removes(file: &Path, name: &str) -> bool {
    const WORDS: [&str; 11] = [
        "unins", "disinst", "setup", "install", "remove", "rimuov", "repair", "ripara", "modify",
        "msiexec", "crash",
    ];
    let called = squeeze(&stem(file));
    called != squeeze(name) && WORDS.iter().any(|word| called.contains(word))
}

/// Whether a program has windows of its own, as its file says.
fn has_windows(file: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    const WINDOWS: u16 = 2;
    let read = || -> std::io::Result<u16> {
        let mut file = std::fs::File::open(file)?;
        let mut at = [0; 4];
        file.seek(SeekFrom::Start(0x3c))?;
        file.read_exact(&mut at)?;
        // The subsystem, after the signature and the two headers before it.
        file.seek(SeekFrom::Start(u64::from(u32::from_le_bytes(at)) + 24 + 68))?;
        let mut kind = [0; 2];
        file.read_exact(&mut kind)?;
        Ok(u16::from_le_bytes(kind))
    };
    read().is_ok_and(|kind| kind == WINDOWS)
}

/// Starts it as the Start menu does, without this app's administrator rights.
/// Off the window's thread. An address is opened by who asks.
pub fn start(what: &Start) -> Result<(), String> {
    match what {
        Start::File(file) if crate::processes::is_elevated() => {
            crate::resident::start_through_shell(file)
        }
        Start::File(file) => crate::processes::open_file(file).map_err(|error| error.to_string()),
        Start::App(name) => crate::maker_apps::open(&crate::maker_apps::Opens::Store(name.clone())),
        Start::Address(_) => Ok(()),
    }
}

/// Opens File Explorer on a file, selected, or in a folder.
pub fn show(place: &Path) -> Result<(), String> {
    match place.is_dir() {
        true => crate::processes::open_file(place),
        false => crate::processes::show_in_folder(place),
    }
    .map_err(|error| error.to_string())
}

#[cfg(windows)]
mod imp {
    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
        SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };

    pub fn apps() -> Vec<(String, String)> {
        // SAFETY: COM is started and stopped on this thread, around all that
        // uses it.
        unsafe {
            let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let found = read().unwrap_or_default();
            if started {
                CoUninitialize();
            }
            found
        }
    }

    unsafe fn read() -> windows::core::Result<Vec<(String, String)>> {
        let mut found = Vec::new();
        // SAFETY: COM calls on a thread the caller set up.
        unsafe {
            let folder: IShellItem =
                SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            loop {
                let mut next = [None];
                if items.Next(&mut next, None).is_err() {
                    break;
                }
                let [Some(item)] = next else {
                    break;
                };
                // "Family!App": the programs that are not packages have none.
                if let Some(id) = text(&item, SIGDN_PARENTRELATIVEPARSING)
                    && id.contains('!')
                    && let Some(name) = text(&item, SIGDN_NORMALDISPLAY)
                {
                    found.push((name, id));
                }
            }
        }
        Ok(found)
    }

    unsafe fn text(item: &IShellItem, which: SIGDN) -> Option<String> {
        // SAFETY: the text Windows gives is read, then freed as it asks.
        unsafe {
            let text = item.GetDisplayName(which).ok()?;
            let read = text.to_string().ok();
            CoTaskMemFree(Some(text.0.cast()));
            read
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn apps() -> Vec<(String, String)> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r"C:\Program Files\Notes";

    fn app(name: &str) -> InstalledApp {
        InstalledApp {
            arp_id: r"ARP\Machine\X64\Notes".into(),
            name: name.into(),
            uninstaller: Some(format!(r"{FOLDER}\goodbye.exe").into()),
            ..InstalledApp::default()
        }
    }

    fn menu(links: &[(&str, &str)]) -> StartMenu {
        let links = links.iter().map(|(link, target)| {
            let target = (!target.is_empty()).then(|| PathBuf::from(target));
            (PathBuf::from(format!(r"C:\Start\{link}.lnk")), target)
        });
        StartMenu {
            links: links.collect(),
            apps: vec![
                ("Clock".into(), "Maker.Tools_8wek!Clock".into()),
                ("Tools".into(), "Maker.Tools_8wek!Main".into()),
            ],
        }
    }

    fn started(menu: &StartMenu, name: &str) -> Option<String> {
        match menu.program(&app(name), Some(Path::new(FOLDER))).start? {
            Start::File(link) => Some(stem(&link)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn what_removes_a_program_never_starts_it() {
        let file = |name: &str| format!(r"{FOLDER}\{name}.exe");
        let bad = menu(&[
            ("Uninstall Notes", &file("unins000")),
            ("Disinstalla Notes", ""),
            ("Notes", &file("goodbye")),
            ("Repair", &file("notes")),
            ("Notes setup", &file("setup")),
            ("Notes manual", r"C:\Program Files\Notes\manual.pdf"),
        ]);
        assert_eq!(started(&bad, "Notes 2.1"), None);
        // One that is called so is a program like the others.
        let installer = menu(&[("Studio Installer", &file("studio"))]);
        assert_eq!(
            started(&installer, "Studio Installer").as_deref(),
            Some("Studio Installer")
        );
    }

    #[test]
    fn its_name_wins_then_the_only_one_of_its_folder() {
        let file = |name: &str| format!(r"{FOLDER}\{name}.exe");
        let all = menu(&[
            ("Notes viewer", &file("viewer")),
            ("Notes", r"D:\Another\notes.exe"),
            ("notes", &file("notes")),
        ]);
        assert_eq!(started(&all, "Notes 2.1 (x64)").as_deref(), Some("notes"));
        let one = menu(&[
            ("Pad file manager", &file("fm")),
            ("Something else", r"D:\Another\else.exe"),
        ]);
        assert_eq!(started(&one, "Notes").as_deref(), Some("Pad file manager"));
        // Between two, no guess.
        let two = menu(&[("Bash", &file("bash")), ("Gui", &file("gui"))]);
        assert_eq!(started(&two, "Notes"), None);
    }

    #[test]
    fn games_and_packages_start_their_own_way() {
        let menu = menu(&[]);
        let game = InstalledApp {
            arp_id: r"ARP\Machine\X64\Steam App 620".into(),
            ..app("Portal 2")
        };
        assert_eq!(
            menu.program(&game, None).start,
            Some(Start::Address("steam://rungameid/620".into()))
        );
        let of = |name| menu.package("Maker.Tools_1.0.0.0_x64__8wek", name).start;
        assert_eq!(
            of("Tools"),
            Some(Start::App("Maker.Tools_8wek!Main".into()))
        );
        assert_eq!(
            of("Another"),
            Some(Start::App("Maker.Tools_8wek!Clock".into()))
        );
        assert_eq!(menu.package("Other_1.0.0.0_x64__8wek", "Tools").start, None);
        assert_eq!(menu.named("Nothing"), Launch::default());
    }

    #[test]
    fn a_program_of_a_terminal_is_told_by_its_file() {
        let windows = crate::processes::windows_dir();
        assert!(has_windows(&windows.join("explorer.exe")));
        assert!(!has_windows(&windows.join(r"System32\cmd.exe")));
        assert!(!has_windows(Path::new(r"C:\nothing.exe")));
    }

    #[test]
    #[ignore = "reads this PC"]
    fn what_starts_here() {
        let menu = StartMenu::read();
        println!("{} shortcuts, {} apps", menu.links.len(), menu.apps.len());
        for app in crate::installed::every_entry() {
            let folder = crate::installed::program_folder(&app);
            println!("{}: {:?}", app.name, menu.program(&app, folder.as_deref()));
        }
        for package in crate::installed::packages() {
            let launch = menu.package(&package.full_name, "");
            if launch.start.is_some() {
                println!("{}: {launch:?}", package.full_name);
            }
        }
    }
}
