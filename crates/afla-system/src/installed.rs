//! The programs installed on this PC as Windows lists them in "Installed apps"
//! (the uninstall entries in the registry): name and the file its icon comes
//! from. Read-only.

use std::path::{Path, PathBuf};

/// An installed program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstalledApp {
    /// WinGet's id for this entry: "ARP\Machine\X64\<key>" (also
    /// "Machine\X86", "User\X64").
    pub arp_id: String,
    pub name: String,
    /// The file its icon is in (an .exe, .dll or .ico) and which icon there.
    pub icon: Option<(PathBuf, i32)>,
    /// Where it is installed, when Windows says.
    pub location: Option<PathBuf>,
    /// The space it takes, as the installer told Windows ("EstimatedSize"),
    /// in bytes; many programs say, some don't.
    pub size: Option<u64>,
    /// Who makes it ("Publisher"), when Windows says.
    pub publisher: Option<String>,
    /// The program that uninstalls it, from "UninstallString" (`None` for
    /// Windows Installer packages, uninstalled by msiexec).
    pub uninstaller: Option<PathBuf>,
}

impl InstalledApp {
    /// The file to take the icon from: the one Windows names, else the program
    /// in its folder whose name matches (see `find_program_exe`).
    pub fn icon_file(&self) -> Option<(PathBuf, i32)> {
        self.icon.clone().or_else(|| {
            self.location
                .as_deref()
                .and_then(|dir| find_program_exe(dir, &self.name))
                .map(|exe| (exe, 0))
        })
    }
}

/// Letters and digits only, lowercase: "Epic Games Launcher" and
/// "EpicGamesLauncher.exe" both become "epicgameslauncher".
fn squeeze(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// In a program's folder (a few levels down), the .exe named like the program.
pub fn find_program_exe(dir: &std::path::Path, name: &str) -> Option<PathBuf> {
    let wanted = squeeze(name);
    if wanted.is_empty() {
        return None;
    }
    let mut folders = vec![(dir.to_path_buf(), 0)];
    let mut seen = 0;
    while let Some((folder, depth)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > 3000 {
                return None;
            }
            let path = entry.path();
            if path.is_dir() {
                if depth < 4 {
                    folders.push((path, depth + 1));
                }
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                && path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .is_some_and(|stem| squeeze(stem) == wanted)
            {
                return Some(path);
            }
        }
    }
    None
}

/// Reads "C:\App\app.exe,0" or "\"C:\App\app.ico\"" (the DisplayIcon value)
/// into the file and the icon's number in it.
pub fn parse_icon(value: &str) -> Option<(PathBuf, i32)> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let (file, index) = match value.rsplit_once(',') {
        Some((file, index)) if index.trim().parse::<i32>().is_ok() => {
            (file, index.trim().parse().unwrap_or(0))
        }
        _ => (value, 0),
    };
    let file = file.trim().trim_matches('"').trim();
    (!file.is_empty()).then(|| (PathBuf::from(file), index))
}

/// The program a command line starts: `"C:\App\Uninstall App.exe" /S` or
/// `C:\App\unins000.exe /SILENT` give the .exe; commands of Windows' own
/// programs (`MsiExec.exe /X{...}`) give `None`.
pub fn program_of(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let path = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => {
            let end = command.to_ascii_lowercase().find(".exe")? + 4;
            &command[..end]
        }
    };
    let path = PathBuf::from(path.trim());
    (path.is_absolute()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")))
    .then_some(path)
}

/// Every program in the uninstall entries (for all users and for this one),
/// each name once.
pub fn installed_apps() -> Vec<InstalledApp> {
    let mut apps = every_entry();
    apps.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    apps
}

/// Every uninstall entry and the games of the Epic Games launcher, which have
/// none ("EPIC\…" ids); the same name twice included (32 and 64 bit, all
/// users and this one): each has its own WinGet id.
/// The programs in Windows' list that say the day they were installed, in
/// days since 1970.
pub fn install_days() -> Vec<(String, i64)> {
    imp::install_days()
}

pub fn every_entry() -> Vec<InstalledApp> {
    let mut apps = imp::read();
    apps.retain(|app| !steam_gone(app));
    for app in &mut apps {
        if let Some((folder, size)) = steam_game(app) {
            app.location = Some(folder);
            app.size = Some(size);
        }
    }
    apps.extend(crate::epic::games().into_iter().map(|(game, _)| game));
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

/// The number of a Steam game, from its entry in Windows' list.
pub(crate) fn steam_id(arp_id: &str) -> Option<&str> {
    let id = arp_id.rsplit('\\').next()?.strip_prefix("Steam App ")?;
    (!id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())).then_some(id)
}

/// How to have Steam remove a game or a tool of its own. Its entry in Windows
/// starts Steam itself, which then stays open: waiting for that program to end
/// is waiting forever.
#[derive(Debug, PartialEq)]
pub struct SteamRemoval {
    /// Asks Steam, which asks the user.
    pub address: String,
    /// The file Steam keeps for the game, when it was found.
    file: Option<PathBuf>,
}

impl SteamRemoval {
    pub fn of(app: &InstalledApp) -> Option<Self> {
        let id = steam_id(&app.arp_id)?;
        Some(Self {
            address: format!("steam://uninstall/{id}"),
            file: steam_folders(app)
                .unwrap_or_default()
                .into_iter()
                .map(|apps| steam_file(&apps, id))
                .find(|file| file.is_file()),
        })
    }

    /// Whether Steam removed the game: its file goes at once, Windows' entry
    /// often only when Steam closes. Waits a moment.
    pub fn done(&self) -> bool {
        // Not when the whole drive went.
        let gone = |file: &PathBuf| !file.exists() && file.parent().is_some_and(Path::is_dir);
        self.file.as_ref().is_some_and(|file| {
            // Steam also rewrites it: gone twice is gone.
            gone(file) && {
                std::thread::sleep(std::time::Duration::from_millis(300));
                gone(file)
            }
        })
    }
}

/// Where Steam keeps its games: the "steamapps" of each folder ("library") the
/// user chose. `None` when Steam doesn't say.
fn steam_folders(app: &InstalledApp) -> Option<Vec<PathBuf>> {
    let own = app.uninstaller.as_ref()?.parent()?.join("steamapps");
    let list = std::fs::read_to_string(own.join("libraryfolders.vdf")).ok()?;
    let others = vdf_values(&list, "path").map(|path| Path::new(&path).join("steamapps"));
    Some(std::iter::once(own).chain(others).collect())
}

fn steam_file(apps: &Path, id: &str) -> PathBuf {
    apps.join(format!("appmanifest_{id}.acf"))
}

/// A game Steam no longer has: Windows can go on listing it until Steam
/// closes. Not when a drive with games is missing: it may be there.
fn steam_gone(app: &InstalledApp) -> bool {
    steam_id(&app.arp_id).is_some_and(|id| {
        steam_folders(app).is_some_and(|folders| {
            (folders.iter()).all(|apps| apps.is_dir() && !steam_file(apps, id).exists())
        })
    })
}

/// The folder of a Steam game and the space it takes. Windows' entry has
/// neither for most games: Steam writes them in its own files, one per game,
/// in each folder ("library") the user keeps games in.
fn steam_game(app: &InstalledApp) -> Option<(PathBuf, u64)> {
    let id = steam_id(&app.arp_id)?;
    steam_folders(app)?.into_iter().find_map(|apps| {
        let game = std::fs::read_to_string(steam_file(&apps, id)).ok()?;
        let name = vdf_values(&game, "installdir").next()?;
        let size = vdf_values(&game, "SizeOnDisk").next()?.parse().ok()?;
        // A name, never a way out of the library.
        let inside = !name.is_empty() && !name.contains(['\\', '/', ':']) && name != "..";
        inside.then(|| (apps.join("common").join(name), size))
    })
}

/// The values of `key` in one of Steam's text files: `"key"   "value"`, one
/// per line, with the backslashes doubled.
fn vdf_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |line| {
        let mut parts = line.trim().split('"');
        (parts.nth(1)? == key).then_some(())?;
        Some(parts.nth(1)?.replace(r"\\", r"\"))
    })
}

/// The best picture among a package's files for a logo whose manifest names
/// `stem` ("CalculatorAppList" of "Assets\CalculatorAppList.png"): no
/// high-contrast versions; the "unplated" ones (no colored square behind)
/// first, then the size nearest 48 pixels (or the biggest scale up to 200).
pub fn best_asset<'a>(stem: &str, names: &[&'a str]) -> Option<&'a str> {
    let prefix = format!("{}.", stem.to_lowercase());
    names
        .iter()
        .copied()
        .filter(|name| {
            let lower = name.to_lowercase();
            lower.ends_with(".png")
                && (lower == format!("{}png", prefix) || lower.starts_with(&prefix))
                && !lower.contains("contrast-")
                && !lower.contains("lightunplated")
        })
        .min_by_key(|name| {
            let lower = name.to_lowercase();
            let number = |tag: &str| -> Option<i32> {
                let at = lower.find(tag)? + tag.len();
                lower[at..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .ok()
            };
            let unplated = lower.contains("altform-unplated");
            let size = number("targetsize-")
                .map(|size| (size - 48).abs())
                .or_else(|| number("scale-").map(|scale| 1000 - scale.min(200)))
                .unwrap_or(2000);
            (!unplated, size)
        })
}

/// The folder that holds a program's files, to measure: the one Windows
/// names (InstallLocation), else the folder of its uninstaller or of its
/// icon's file when that folder carries the program's name ("…\Programs\
/// Notion"), or the one above when it is called just like it ("…\oncord\
/// app"). Never a base folder (Program Files, AppData, Windows…).
pub fn program_folder(app: &InstalledApp) -> Option<PathBuf> {
    let keys = afla_core::leftovers::keys(&app.name, app.publisher.as_deref());
    let named = |dir: &std::path::Path| {
        dir.file_name().is_some_and(|name| {
            afla_core::leftovers::is_leftover(&name.to_string_lossy(), &keys, &[])
        })
    };
    let above = |dir: &std::path::Path| {
        let above = dir.parent()?;
        let name = above.file_name()?.to_string_lossy();
        (keys.full.len() >= 3 && afla_core::leftovers::squeeze(&name) == keys.full)
            .then(|| above.to_path_buf())
    };
    let named = |dir: &std::path::Path| match named(dir) {
        true => Some(dir.to_path_buf()),
        false => above(dir),
    };
    let candidates = [
        app.location.clone(),
        app.uninstaller
            .as_ref()
            .and_then(|exe| exe.parent())
            .and_then(named),
        app.icon
            .as_ref()
            .and_then(|(file, _)| file.parent())
            .and_then(named),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|dir| dir.is_dir() && crate::leftovers::safe_to_measure(dir))
}

/// A text of this PC's registry (HKLM), read.
#[cfg(windows)]
pub(crate) fn machine_text(key: &str, name: &str) -> Option<String> {
    imp::machine_text(key, name)
}

/// A Store package's folder.
pub fn package_folder(full_name: &str) -> Option<PathBuf> {
    imp::package_root(full_name).map(PathBuf::from)
}

/// Whether this user has a Store app; `family`: its package without the version.
pub fn has_family(family: &str) -> bool {
    let (name, maker) = family.split_once('_').unwrap_or((family, ""));
    let (start, end) = (format!("{name}_"), format!("_{maker}"));
    // "Name_version_processor_resources_maker".
    imp::packages()
        .iter()
        .any(|package| package.starts_with(&start) && package.ends_with(&end))
}

/// The icons, as PNG, of programs told by their file or by a game's folder,
/// with their names; not those without one. Call it from a background thread.
pub fn program_icons(wanted: Vec<(PathBuf, String)>) -> Vec<(PathBuf, Vec<u8>)> {
    use crate::exe_info::{icon_png_at, shell_icon_png};
    let folders = wanted.iter().any(|(path, _)| path.is_dir());
    let apps: Vec<(PathBuf, InstalledApp)> = if folders {
        (crate::epic::games().into_iter().map(|(app, _)| app))
            .chain(installed_apps())
            .filter_map(|app| Some((program_folder(&app)?, app)))
            .collect()
    } else {
        Vec::new()
    };
    let of_folder = |folder: &PathBuf, name: &str| {
        let own = apps
            .iter()
            .find(|(at, app)| at == folder && app.name == name)
            .and_then(|(_, app)| app.icon_file())
            .and_then(|(file, index)| icon_png_at(&file, index));
        own.or_else(|| shell_icon_png(&find_program_exe(folder, name)?))
    };
    wanted
        .into_iter()
        .filter_map(|(path, name)| {
            let png = if path.is_dir() {
                of_folder(&path, &name)
            } else {
                shell_icon_png(&path)
            }?;
            Some((path, png))
        })
        .collect()
}

/// The programs open now, services and this app left out: number and file.
pub fn running_now() -> Vec<(u32, PathBuf)> {
    let Ok(mut system) = sysinfo::System::new() else {
        return Vec::new();
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let session = crate::resident::current_session();
    let own = std::env::current_exe().unwrap_or_default();
    system
        .processes()
        .iter()
        .filter_map(|(pid, process)| Some((pid.as_u32(), process.exe()?.to_path_buf())))
        .filter(|(pid, exe)| *exe != own && crate::resident::session_of(*pid) == Some(session))
        .collect()
}

/// The bytes of all a folder holds, links (junctions) not followed; Steam's
/// games are left out of Steam's own folder, they have their own rows. On
/// Windows the size of each file comes with the folder's listing (no file is
/// opened), so this is quick on SSDs.
pub fn folder_size(path: &std::path::Path) -> u64 {
    let mut total = 0;
    let mut folders = vec![path.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                if entry.file_name() != "steamapps"
                    && !crate::leftovers::is_link_path(&entry.path())
                {
                    folders.push(entry.path());
                }
            } else if !meta.file_type().is_symlink() {
                total += meta.len();
            }
        }
    }
    total
}

/// Measures many folders at once, one thread per processor, each taking the
/// next folder: the disk is kept busy and small folders don't wait for big
/// ones.
pub fn measure_folders(folders: &[PathBuf]) -> Vec<u64> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let sizes: Vec<std::sync::atomic::AtomicU64> = folders
        .iter()
        .map(|_| std::sync::atomic::AtomicU64::new(0))
        .collect();
    let threads = std::thread::available_parallelism()
        .map_or(4, usize::from)
        .clamp(2, 16)
        .min(folders.len().max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                crate::give_way();
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(folder) = folders.get(index) else {
                        break;
                    };
                    sizes[index].store(folder_size(folder), Ordering::Relaxed);
                }
            });
        }
    });
    sizes.into_iter().map(|size| size.into_inner()).collect()
}

/// An app installed as a package, for this user.
pub struct Package {
    pub full_name: String,
    /// The same in every version.
    pub family: String,
    pub folder: PathBuf,
}

impl Package {
    /// A text of its manifest: written there, or in the app's own resources
    /// in the language of Windows.
    pub fn text(&self, text: &str) -> Option<String> {
        let Some(place) = text.strip_prefix("ms-resource:") else {
            return Some(text.trim().to_string()).filter(|text| !text.is_empty());
        };
        let name = self.family.split('_').next()?;
        let place = match place.strip_prefix("//") {
            Some(whole) => whole.to_string(),
            None if place.contains('/') => format!("{name}/{}", place.trim_start_matches('/')),
            None => format!("{name}/resources/{place}"),
        };
        imp::indirect(&format!("@{{{}?ms-resource://{place}}}", self.full_name))
    }
}

/// The packages of this user.
pub fn packages() -> Vec<Package> {
    imp::packages()
        .into_iter()
        .filter_map(|full_name| {
            Some(Package {
                family: afla_core::startup::package_family(&full_name)?,
                folder: imp::package_root(&full_name)?.into(),
                full_name,
            })
        })
        .collect()
}

/// Whether a Store package is still installed for this user.
pub fn package_installed(full_name: &str) -> bool {
    imp::package_root(full_name).is_some()
}

/// The logo of a Store app (`full_name`: its package full name), as a file:
/// the app-list logo of its manifest, else the Store logo.
pub fn package_logo(full_name: &str) -> Option<PathBuf> {
    let root = PathBuf::from(imp::package_root(full_name)?);
    let manifest = std::fs::read_to_string(root.join("AppxManifest.xml")).ok()?;
    let attribute = |name: &str| -> Option<String> {
        let at = manifest.find(&format!("{name}=\""))? + name.len() + 2;
        Some(manifest[at..].split('"').next()?.to_string())
    };
    let element = |name: &str| -> Option<String> {
        let at = manifest.find(&format!("<{name}>"))? + name.len() + 2;
        Some(manifest[at..].split('<').next()?.trim().to_string())
    };
    for logo in [attribute("Square44x44Logo"), element("Logo")]
        .into_iter()
        .flatten()
    {
        let logo = PathBuf::from(logo.replace('/', "\\"));
        let folder = root.join(logo.parent().unwrap_or(std::path::Path::new("")));
        let stem = logo.file_stem()?.to_string_lossy().into_owned();
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        let names: Vec<String> = entries
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        if let Some(best) = best_asset(&stem, &refs) {
            return Some(folder.join(best));
        }
    }
    None
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_DWORD,
        RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW,
        RegOpenKeyExW,
    };
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    use super::{InstalledApp, parse_icon};

    const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    /// Where a Store package is installed (Windows' own list of packages).
    pub fn package_root(full_name: &str) -> Option<String> {
        let key = format!(
            r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages\{full_name}"
        );
        string(HKEY_CURRENT_USER, &key, "PackageRootFolder")
    }

    /// The full names of this user's Store packages.
    pub fn packages() -> Vec<String> {
        subkeys(
            HKEY_CURRENT_USER,
            r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages",
        )
    }

    /// A text kept in a program's resources (`@{package?ms-resource://…}`).
    pub fn indirect(place: &str) -> Option<String> {
        let mut found = [0u16; 512];
        // SAFETY: the buffer's length goes with it; the reserved argument is none.
        unsafe {
            windows::Win32::UI::Shell::SHLoadIndirectString(&HSTRING::from(place), &mut found, None)
        }
        .ok()?;
        let end = found.iter().position(|c| *c == 0).unwrap_or(found.len());
        let text = String::from_utf16_lossy(&found[..end]).trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    const LISTS: [(HKEY, &str, &str); 3] = [
        (HKEY_LOCAL_MACHINE, UNINSTALL, r"Machine\X64"),
        (HKEY_LOCAL_MACHINE, UNINSTALL_32, r"Machine\X86"),
        (HKEY_CURRENT_USER, UNINSTALL, r"User\X64"),
    ];

    pub fn install_days() -> Vec<(String, i64)> {
        let mut found = Vec::new();
        for (root, path, _) in LISTS {
            for key in subkeys(root, path) {
                let entry = format!(r"{path}\{key}");
                // Windows' own list hides these too.
                if dword(root, &entry, "SystemComponent") == Some(1) {
                    continue;
                }
                let day = string(root, &entry, "InstallDate");
                let day = day.and_then(|day| afla_core::events::install_day(&day));
                if let (Some(day), Some(name)) = (day, string(root, &entry, "DisplayName")) {
                    found.push((name, day));
                }
            }
        }
        found
    }

    pub fn read() -> Vec<InstalledApp> {
        let mut apps = Vec::new();
        for (root, path, scope) in LISTS {
            for key in subkeys(root, path) {
                let entry = format!(r"{path}\{key}");
                let Some(name) = string(root, &entry, "DisplayName") else {
                    continue;
                };
                let icon = string(root, &entry, "DisplayIcon").and_then(|value| parse_icon(&value));
                let location = string(root, &entry, "InstallLocation")
                    .map(|dir| std::path::PathBuf::from(dir.trim_matches('"').replace('/', r"\")));
                let size = dword(root, &entry, "EstimatedSize")
                    .filter(|kilobytes| *kilobytes > 0)
                    .map(|kilobytes| u64::from(kilobytes) * 1024);
                let publisher = string(root, &entry, "Publisher");
                let uninstaller = string(root, &entry, "UninstallString")
                    .and_then(|value| super::program_of(&value));
                apps.push(InstalledApp {
                    arp_id: format!(r"ARP\{scope}\{key}"),
                    name,
                    icon,
                    location,
                    size,
                    publisher,
                    uninstaller,
                });
            }
        }
        apps
    }

    pub fn subkeys(root: HKEY, path: &str) -> Vec<String> {
        let path_w = HSTRING::from(path);
        let mut key = HKEY::default();
        // SAFETY: the key is opened read-only, enumerated, then closed.
        unsafe {
            if RegOpenKeyExW(root, PCWSTR(path_w.as_ptr()), None, KEY_READ, &mut key)
                != ERROR_SUCCESS
            {
                return Vec::new();
            }
            let mut names = Vec::new();
            let mut index = 0;
            loop {
                let mut buffer = [0u16; 256];
                let mut length = buffer.len() as u32;
                let status = RegEnumKeyExW(
                    key,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &mut length,
                    None,
                    None,
                    None,
                    None,
                );
                if status != ERROR_SUCCESS {
                    break;
                }
                names.push(String::from_utf16_lossy(&buffer[..length as usize]));
                index += 1;
            }
            let _ = RegCloseKey(key);
            names
        }
    }

    /// A number value (REG_DWORD).
    pub fn dword(root: HKEY, key: &str, name: &str) -> Option<u32> {
        let (key_w, name_w) = (HSTRING::from(key), HSTRING::from(name));
        let mut value = 0u32;
        let mut size = 4u32;
        // SAFETY: Windows writes at most `size` bytes into `value`.
        let status = unsafe {
            RegGetValueW(
                root,
                PCWSTR(key_w.as_ptr()),
                PCWSTR(name_w.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut value as *mut u32 as *mut _),
                Some(&mut size),
            )
        };
        (status == ERROR_SUCCESS).then_some(value)
    }

    /// A text value (environment variables like %ProgramFiles% expanded).
    pub fn machine_text(key: &str, name: &str) -> Option<String> {
        string(HKEY_LOCAL_MACHINE, key, name)
    }

    pub fn string(root: HKEY, key: &str, name: &str) -> Option<String> {
        let (key_w, name_w) = (HSTRING::from(key), HSTRING::from(name));
        let mut buffer = vec![0u16; 1024];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: the buffer and its size in bytes are given; Windows writes at most that.
        let status = unsafe {
            RegGetValueW(
                root,
                PCWSTR(key_w.as_ptr()),
                PCWSTR(name_w.as_ptr()),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                None,
                Some(buffer.as_mut_ptr() as *mut _),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let length = (size as usize / 2).saturating_sub(1).min(buffer.len());
        let text = String::from_utf16_lossy(&buffer[..length])
            .trim()
            .to_string();
        (!text.is_empty()).then_some(text)
    }

    /// The names of a key's values.
    pub fn value_names(root: HKEY, path: &str) -> Vec<String> {
        use windows::Win32::System::Registry::RegEnumValueW;
        let path_w = HSTRING::from(path);
        let mut key = HKEY::default();
        // SAFETY: the key is opened read-only, enumerated, then closed.
        unsafe {
            if RegOpenKeyExW(root, PCWSTR(path_w.as_ptr()), None, KEY_READ, &mut key)
                != ERROR_SUCCESS
            {
                return Vec::new();
            }
            let mut names = Vec::new();
            for index in 0.. {
                let mut buffer = [0u16; 512];
                let mut length = buffer.len() as u32;
                let status = RegEnumValueW(
                    key,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &mut length,
                    None,
                    None,
                    None,
                    None,
                );
                if status != ERROR_SUCCESS {
                    break;
                }
                names.push(String::from_utf16_lossy(&buffer[..length as usize]));
            }
            let _ = RegCloseKey(key);
            names
        }
    }
}

/// Reading the registry, for the other modules (Windows only).
#[cfg(windows)]
pub(crate) mod registry {
    pub use super::imp::{dword, string, subkeys, value_names};
}

#[cfg(not(windows))]
mod imp {
    pub fn read() -> Vec<super::InstalledApp> {
        Vec::new()
    }

    pub fn package_root(_: &str) -> Option<String> {
        None
    }

    pub fn packages() -> Vec<String> {
        Vec::new()
    }

    pub fn indirect(_: &str) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn what_runs_now_is_this_session_s_and_not_this_app() {
        let running = running_now();
        assert!(!running.is_empty());
        let own = std::process::id();
        assert!(running.iter().all(|(pid, _)| *pid != own));
    }

    #[test]
    fn reads_the_icon_value() {
        assert_eq!(
            parse_icon(r#""C:\Program Files\App\app.exe",0"#),
            Some((PathBuf::from(r"C:\Program Files\App\app.exe"), 0))
        );
        assert_eq!(
            parse_icon(r"C:\App\setup.exe,-101"),
            Some((PathBuf::from(r"C:\App\setup.exe"), -101))
        );
        assert_eq!(
            parse_icon(r"C:\App\app.ico"),
            Some((PathBuf::from(r"C:\App\app.ico"), 0))
        );
        assert_eq!(parse_icon("  "), None);
    }

    #[test]
    fn reads_the_uninstall_program() {
        assert_eq!(
            program_of(
                r#""C:\Users\me\AppData\Local\Programs\Notion\Uninstall Notion.exe" /currentuser"#
            ),
            Some(PathBuf::from(
                r"C:\Users\me\AppData\Local\Programs\Notion\Uninstall Notion.exe"
            ))
        );
        assert_eq!(
            program_of(r"C:\Program Files\App\unins000.exe /SILENT"),
            Some(PathBuf::from(r"C:\Program Files\App\unins000.exe"))
        );
        assert_eq!(program_of("MsiExec.exe /X{0000-1111}"), None);
        assert_eq!(program_of(""), None);
    }

    #[test]
    fn finds_installed_programs() {
        // Read-only: every Windows PC lists at least one program.
        if cfg!(windows) {
            assert!(!installed_apps().is_empty());
        }
    }
}

#[cfg(test)]
mod logo_tests {
    use super::best_asset;

    #[test]
    fn the_clearest_logo_is_picked() {
        let names = [
            "CalculatorAppList.scale-200.png",
            "CalculatorAppList.scale-200_contrast-black.png",
            "CalculatorAppList.targetsize-16.png",
            "CalculatorAppList.targetsize-48.png",
            "CalculatorAppList.targetsize-48_altform-unplated.png",
            "CalculatorAppList.targetsize-48_altform-lightunplated.png",
            "CalculatorAppList.targetsize-256_altform-unplated.png",
            "CalculatorStoreLogo.scale-200.png",
        ];
        assert_eq!(
            best_asset("CalculatorAppList", &names),
            Some("CalculatorAppList.targetsize-48_altform-unplated.png")
        );
        assert_eq!(
            best_asset("CalculatorStoreLogo", &names),
            Some("CalculatorStoreLogo.scale-200.png")
        );
        assert_eq!(best_asset("Other", &names), None);
        assert_eq!(best_asset("Logo", &["Logo.png"]), Some("Logo.png"));
    }

    /// Read-only: the Calculator's logo on this PC.
    #[test]
    #[ignore = "reads a Store package of this PC"]
    fn a_store_app_has_a_logo() {
        let full = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                "(Get-AppxPackage Microsoft.WindowsCalculator).PackageFullName",
            ])
            .output()
            .unwrap();
        let full = String::from_utf8_lossy(&full.stdout).trim().to_string();
        let logo = super::package_logo(&full).expect("a logo");
        eprintln!("{}", logo.display());
        assert!(logo.exists());
    }
}

/// Read-only: how many programs get a folder to measure, how many had only
/// Windows' estimate, and how long measuring them all takes.
#[cfg(test)]
#[test]
fn steam_files_give_folder_and_size() {
    let library = std::env::temp_dir().join(format!("afla-steam-{}", std::process::id()));
    let apps = library.join("steamapps");
    std::fs::create_dir_all(&apps).unwrap();
    let write = |name: &str, dir: &str| {
        let text = format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"7\"\n\t\"installdir\"\t\t\"{dir}\"\n\t\"SizeOnDisk\"\t\t\"154315670232\"\n}}"
        );
        std::fs::write(apps.join(name), text).unwrap();
    };
    write("appmanifest_7.acf", "A Game");
    write("appmanifest_8.acf", r"..\\..\\Windows");
    std::fs::write(apps.join("libraryfolders.vdf"), "").unwrap();
    let app = |id: &str| InstalledApp {
        arp_id: format!(r"ARP\Machine\X64\Steam App {id}"),
        uninstaller: Some(library.join("steam.exe")),
        ..Default::default()
    };
    let removal = SteamRemoval::of(&app("7")).unwrap();
    assert_eq!(removal.address, "steam://uninstall/7");
    assert_eq!(SteamRemoval::of(&app("7&x")), None);
    let steam = InstalledApp {
        arp_id: r"ARP\Machine\X86\Steam".into(),
        ..app("7")
    };
    assert_eq!(SteamRemoval::of(&steam), None);
    let game = steam_game(&app("7"));
    let (outside, unknown) = (steam_game(&app("8")), steam_game(&app("9")));
    // Removed: known from Steam's own file, with Steam still open.
    assert!(!removal.done() && !steam_gone(&app("7")) && !steam_gone(&steam));
    std::fs::remove_file(apps.join("appmanifest_7.acf")).unwrap();
    assert!(removal.done() && steam_gone(&app("7")) && !steam_gone(&app("8")));
    // Another library on a drive that isn't there: the game may be in it.
    let other = "\"path\"\t\t\"Q:\\\\no such folder\"";
    std::fs::write(apps.join("libraryfolders.vdf"), other).unwrap();
    assert!(removal.done() && !steam_gone(&app("7")));
    // The game's own drive went: not removed.
    let _ = std::fs::remove_dir_all(&library);
    assert!(!removal.done() && !steam_gone(&app("7")));
    assert_eq!(
        game,
        Some((apps.join("common").join("A Game"), 154_315_670_232))
    );
    assert_eq!((outside, unknown), (None, None));
    assert_eq!(steam_game(&InstalledApp::default()), None);
    let libraries = "\"0\"\n{\n\t\"path\"\t\t\"D:\\\\Games\\\\Steam\"\n}";
    assert_eq!(
        vdf_values(libraries, "path").collect::<Vec<_>>(),
        [r"D:\Games\Steam"]
    );
}

#[cfg(test)]
#[test]
#[ignore = "measures the programs' folders of this PC; reads only"]
fn programs_are_measured() {
    let apps = every_entry();
    let started = std::time::Instant::now();
    let folders: Vec<(String, PathBuf, Option<u64>)> = apps
        .iter()
        .filter_map(|app| Some((app.name.clone(), program_folder(app)?, app.size)))
        .collect();
    let found = started.elapsed();
    let paths: Vec<PathBuf> = folders
        .iter()
        .map(|(_, folder, _)| folder.clone())
        .collect();
    let started = std::time::Instant::now();
    let sizes = measure_folders(&paths);
    let measured = started.elapsed();
    let estimated = apps.iter().filter(|app| app.size.is_some()).count();
    eprintln!(
        "{} entries: {} with Windows' estimate, {} with a folder ({:?} to find), measured in {:?}",
        apps.len(),
        estimated,
        folders.len(),
        found,
        measured
    );
    for app in apps.iter().filter(|app| app.size.is_none()) {
        if let Some(at) = folders.iter().position(|(name, ..)| *name == app.name) {
            eprintln!("measured {:>14}  {}", sizes[at], app.name);
        } else {
            eprintln!("NO SIZE  {}  {:?}", app.name, app.location);
        }
    }
    for ((name, folder, estimate), size) in folders.iter().zip(&sizes).take(12) {
        eprintln!(
            "{size:>14} (estimate {estimate:?})  {name}  {}",
            folder.display()
        );
    }
}
