//! What an uninstalled program left on the PC, and removing what the user
//! picks (the user's requests, 28-29/11/2026). The rules that tell a
//! program's name are in `afla_core::leftovers`.
//!
//! Looked for: its folders and files (AppData, ProgramData, Program Files,
//! Temp), its broken shortcuts, its registry keys (`Software` of the user and
//! of the PC), its start-up entries, its scheduled tasks and its services
//! whose program is gone.
//!
//! Never proposed: Windows' folders, the base folders themselves (AppData,
//! Program Files, the desktop...), a folder holding another installed
//! program, a link to elsewhere (junction or symbolic link), AFLA TWEAKS'
//! own folders and tasks, Microsoft's keys and tasks, a shortcut, start-up
//! entry, task or service whose program is still there.
//!
//! Removing: files and folders go to the Recycle Bin (or, if the user asks,
//! are deleted for good); registry keys and values, tasks and services can't
//! go there, so they are saved first (`.reg`, `.xml`) in a folder the caller
//! gives, then deleted. What needs administrator rights is done together, with
//! one request of Windows.

use std::path::{Path, PathBuf};
use std::process::Command;

use afla_core::leftovers::{Keys, is_leftover, is_publisher, keys};

use crate::installed::InstalledApp;

/// What kind of thing a leftover is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Folder,
    File,
    Shortcut,
    /// A registry key ("HKCU\Software\Notion").
    RegistryKey,
    /// A start-up entry: a value of a Run key.
    StartupEntry,
    /// A Task Scheduler task.
    Task,
    /// A Windows service.
    Service,
}

impl Kind {
    /// Files, folders and shortcuts go to the Recycle Bin; the rest is
    /// deleted for good (after a copy is saved).
    pub fn recyclable(self) -> bool {
        matches!(self, Kind::Folder | Kind::File | Kind::Shortcut)
    }
}

/// Something left behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leftover {
    pub kind: Kind,
    /// A file's path; a registry key; the Run key of a start-up entry; a
    /// task's full name; a service's name.
    pub target: String,
    /// A start-up entry's value name.
    pub value: Option<String>,
    /// What it points to, when that helps to judge it (a start-up entry's or
    /// task's program, a service's display name).
    pub detail: Option<String>,
    /// Bytes (files and folders).
    pub size: u64,
    /// Removing it needs administrator rights.
    pub admin: bool,
}

impl Leftover {
    pub(crate) fn file(kind: Kind, path: PathBuf) -> Self {
        let admin = !user_owned(&path);
        Self {
            kind,
            size: size_of(&path),
            target: path.display().to_string(),
            value: None,
            detail: None,
            admin,
        }
    }

    /// The path of a file, folder or shortcut.
    pub fn path(&self) -> Option<PathBuf> {
        self.kind.recyclable().then(|| PathBuf::from(&self.target))
    }

    /// What the user reads first: a file's name, a key's last part, a value
    /// or task name, a service's display name.
    pub fn title(&self) -> String {
        match self.kind {
            Kind::StartupEntry => self.value.clone().unwrap_or_default(),
            Kind::Service => self.detail.clone().unwrap_or_else(|| self.target.clone()),
            _ => {
                let last = self
                    .target
                    .rsplit(['\\', '/'])
                    .find(|part| !part.is_empty())
                    .unwrap_or(&self.target);
                if self.kind == Kind::Shortcut {
                    last.trim_end_matches(".lnk").to_string()
                } else {
                    last.to_string()
                }
            }
        }
    }

    /// Where it is: a file's folder, a key's parent, the Run key, a task's
    /// folder, "Servizi".
    pub fn place(&self) -> String {
        match self.kind {
            Kind::StartupEntry => self.target.clone(),
            // A task: the program it started (gone), clearer than its folder.
            Kind::Task => self.detail.clone().unwrap_or_else(|| self.target.clone()),
            Kind::Service => format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{}", self.target),
            _ => match self.target.rsplit_once(['\\', '/']) {
                Some((parent, _)) if !parent.is_empty() => parent.to_string(),
                _ => "\\".to_string(),
            },
        }
    }
}

/// Whether a path is in the user's own profile (no administrator rights
/// needed to remove it).
fn user_owned(path: &Path) -> bool {
    env_path("USERPROFILE").is_some_and(|profile| within(path, &profile))
}

/// What to look for after a program is gone. Taken before uninstalling:
/// the program's entry in Windows goes with it.
#[derive(Clone, Debug)]
pub struct Search {
    keys: Keys,
    /// Where it was installed, when known.
    folder: Option<PathBuf>,
    /// Its own uninstall entry ("ARP\Machine\X64\<key>"), stale if it stays.
    arp_id: String,
    /// The other installed programs: their names and folders are left alone.
    others: Vec<Keys>,
    other_folders: Vec<PathBuf>,
}

impl Search {
    /// The search for `program`, among `installed` (all of Windows' entries).
    pub fn new(program: &InstalledApp, installed: &[InstalledApp]) -> Self {
        let others: Vec<&InstalledApp> = installed
            .iter()
            .filter(|app| !app.name.eq_ignore_ascii_case(&program.name))
            .collect();
        Self {
            keys: keys(&program.name, program.publisher.as_deref()),
            folder: program.location.clone().or_else(|| {
                program
                    .uninstaller
                    .as_ref()?
                    .parent()
                    .map(Path::to_path_buf)
            }),
            arp_id: program.arp_id.clone(),
            others: others
                .iter()
                .map(|app| keys(&app.name, app.publisher.as_deref()))
                .collect(),
            // A game of Epic's stays whole even next to a copy with the same
            // name from elsewhere, the one uninstalled.
            other_folders: installed
                .iter()
                .filter(|app| {
                    app.arp_id.starts_with(crate::epic::ID)
                        || !app.name.eq_ignore_ascii_case(&program.name)
                })
                .filter_map(|app| app.location.clone())
                .collect(),
        }
    }

    /// The search for a program Windows has no entry for: by `name` only.
    pub fn by_name(name: &str, installed: &[InstalledApp]) -> Self {
        let program = InstalledApp {
            name: name.to_string(),
            ..InstalledApp::default()
        };
        Self::new(&program, installed)
    }

    /// Where it was installed, when known.
    pub fn install_folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Whether `name` (a folder, key, value, task) is the program's.
    fn names(&self, name: &str) -> bool {
        is_leftover(name, &self.keys, &self.others)
    }

    /// Whether a program file that is gone was the program's: in its folder,
    /// or named after it.
    fn was_its_program(&self, exe: &Path) -> bool {
        self.folder
            .as_deref()
            .is_some_and(|folder| within(exe, folder))
            || exe
                .file_stem()
                .is_some_and(|stem| self.names(&stem.to_string_lossy()))
    }
}

/// Lowercase, with "\" at the end: "c:\program files\".
fn key_of(path: &Path) -> String {
    let mut text = path.to_string_lossy().to_lowercase().replace('/', "\\");
    if !text.ends_with('\\') {
        text.push('\\');
    }
    text
}

/// Whether `inner` is `outer` or inside it.
fn within(inner: &Path, outer: &Path) -> bool {
    key_of(inner).starts_with(&key_of(outer))
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// The folders never proposed nor emptied whole.
struct Guard {
    /// Neither these nor what holds them.
    bases: Vec<PathBuf>,
    /// Nothing inside these either.
    closed: Vec<PathBuf>,
    /// Nothing that holds one of these (other programs' folders).
    others: Vec<PathBuf>,
}

impl Guard {
    fn new(search: &Search) -> Self {
        let profile = env_path("USERPROFILE");
        let local = env_path("LOCALAPPDATA");
        let mut bases: Vec<PathBuf> = [
            "SystemDrive",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramW6432",
            "CommonProgramFiles",
            "CommonProgramFiles(x86)",
            "ProgramData",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "PUBLIC",
            "TEMP",
            "TMP",
            "OneDrive",
        ]
        .into_iter()
        .filter_map(env_path)
        .collect();
        if let Some(drive) = env_path("SystemDrive") {
            let drive = drive.display();
            bases.push(PathBuf::from(format!(r"{drive}\")));
            bases.push(PathBuf::from(format!(r"{drive}\Users")));
        }
        if let Some(profile) = &profile {
            for name in [
                "AppData",
                r"AppData\LocalLow",
                "Desktop",
                "Documents",
                "Downloads",
                "Music",
                "Pictures",
                "Videos",
            ] {
                bases.push(profile.join(name));
            }
        }
        if let Some(local) = &local {
            bases.push(local.join("Programs"));
            bases.push(local.join("Packages"));
        }
        bases.extend(crate::shortcuts::start_menus());
        let mut closed: Vec<PathBuf> = ["windir", "SystemRoot"]
            .into_iter()
            .filter_map(env_path)
            .collect();
        // AFLA TWEAKS' own data and program.
        if let Some(roaming) = env_path("APPDATA") {
            closed.push(roaming.join("AFLA TWEAKS"));
        }
        if let Some(local) = &local {
            closed.push(local.join("AFLA-Tweaks"));
        }
        if let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
        {
            closed.push(dir);
        }
        Self {
            bases,
            closed,
            others: search.other_folders.clone(),
        }
    }

    fn allows(&self, path: &Path) -> bool {
        path.is_absolute()
            && path.components().count() > 2
            && !self.bases.iter().any(|base| within(base, path))
            && !self
                .closed
                .iter()
                .any(|closed| within(path, closed) || within(closed, path))
            && !self.others.iter().any(|other| within(other, path))
            && !is_link(path)
    }
}

/// Whether `path` is a junction or symbolic link (for other modules).
pub(crate) fn is_link_path(path: &Path) -> bool {
    is_link(path)
}

/// Whether a folder may be measured as one program's: not a base folder
/// (Program Files, AppData, the desktop...) nor Windows' or a link.
pub(crate) fn safe_to_measure(path: &Path) -> bool {
    let search = Search::by_name("", &[]);
    Guard::new(&search).allows(path)
}

/// A junction or symbolic link: never followed nor proposed.
fn is_link(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return true;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

/// The size of a file, or of all a folder holds (links not followed; at
/// most 200 000 entries read).
pub fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    let mut total = 0;
    let mut seen = 0;
    let mut folders = vec![path.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > 200_000 {
                return total;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                if !is_link(&entry.path()) {
                    folders.push(entry.path());
                }
            } else {
                total += meta.len();
            }
        }
    }
    total
}

/// What is under `root`, one level down (links left out): folders, files.
fn entries_in(root: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    let Ok(entries) = std::fs::read_dir(root) else {
        return (folders, files);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_link(&path) {
            continue;
        }
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => folders.push(path),
            Ok(kind) if kind.is_file() => files.push(path),
            _ => {}
        }
    }
    (folders, files)
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn stem_of(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Where programs keep their folders and files.
fn roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = [
        "APPDATA",
        "LOCALAPPDATA",
        "ProgramData",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "TEMP",
    ]
    .into_iter()
    .filter_map(env_path)
    .collect();
    if let Some(local) = env_path("LOCALAPPDATA") {
        roots.push(local.join("Programs"));
    }
    if let Some(profile) = env_path("USERPROFILE") {
        roots.push(profile.join(r"AppData\LocalLow"));
    }
    let mut seen = Vec::new();
    roots.retain(|root| {
        let key = key_of(root);
        let new = !seen.contains(&key);
        seen.push(key);
        new
    });
    roots
}

/// The program a command line starts, when it is a path; `None` for what
/// can't be read as one.
fn program_in(command: &str) -> Option<PathBuf> {
    let expanded = expand_env(command);
    crate::installed::program_of(&expanded)
}

/// "%ProgramFiles%\x" → "C:\Program Files\x" (the variables Windows sets).
fn expand_env(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        let Some(len) = rest[start + 1..].find('%') else {
            break;
        };
        let name = &rest[start + 1..start + 1 + len];
        out.push_str(&rest[..start]);
        match std::env::var(name) {
            Ok(value) if !name.is_empty() => out.push_str(&value),
            _ => out.push_str(&rest[start..start + len + 2]),
        }
        rest = &rest[start + len + 2..];
    }
    out.push_str(rest);
    out
}

/// What the program left: folders, files, broken shortcuts, registry keys,
/// start-up entries, tasks and services. Folders first, biggest first.
/// Read-only.
pub fn find(search: &Search) -> Vec<Leftover> {
    let mut found = find_files(search);
    found.extend(scan::registry(search));
    found.extend(scan::startup(search));
    found.extend(scan::tasks(search));
    found.extend(scan::services(search));
    found.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then(b.size.cmp(&a.size))
            .then_with(|| a.target.to_lowercase().cmp(&b.target.to_lowercase()))
    });
    found
}

fn find_files(search: &Search) -> Vec<Leftover> {
    let guard = Guard::new(search);
    let leftover = |path: &Path| search.names(&name_of(path));
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();

    // Where it was installed: the outermost folder named after it ("Notion"
    // of "...\Programs\Notion", "BraveSoftware" of "...\BraveSoftware\
    // Brave-Browser\Application").
    if let Some(folder) = search.folder.as_deref().filter(|folder| folder.is_dir()) {
        let mut best = None;
        let mut current = Some(folder);
        while let Some(path) = current {
            if !guard.allows(path) {
                break;
            }
            if leftover(path) {
                best = Some(path.to_path_buf());
            }
            current = path.parent();
        }
        folders.extend(best);
    }
    for root in roots() {
        let (inside, loose) = entries_in(&root);
        for path in inside {
            if leftover(&path) {
                folders.push(path);
            } else if is_publisher(&name_of(&path), &search.keys) {
                folders.extend(
                    entries_in(&path)
                        .0
                        .into_iter()
                        .filter(|inner| leftover(inner)),
                );
            }
        }
        // Loose files named after it (logs, settings), never programs or
        // shortcuts of others.
        files.extend(loose.into_iter().filter(|path| {
            let extension = path
                .extension()
                .map(|ext| ext.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            !matches!(extension.as_str(), "lnk" | "exe" | "dll" | "sys")
                && search.names(&stem_of(path))
        }));
    }

    // Shortcuts whose program is gone: named after it, or into its folder.
    // A Start menu folder named after it goes whole when all its shortcuts
    // are broken.
    let links = crate::shortcuts::every_link();
    let broken = |target: &Option<PathBuf>| target.as_ref().is_some_and(|to| !to.exists());
    let mut shortcuts: Vec<PathBuf> = Vec::new();
    for menu in crate::shortcuts::start_menus() {
        for path in entries_in(&menu).0 {
            let inside: Vec<_> = links
                .iter()
                .filter(|(link, _)| within(link, &path))
                .collect();
            if leftover(&path) && inside.iter().all(|(_, target)| broken(target)) {
                folders.push(path);
            }
        }
    }
    for (link, target) in &links {
        if !broken(target) || folders.iter().any(|folder| within(link, folder)) {
            continue;
        }
        let into_folder = match (target, &search.folder) {
            (Some(target), Some(folder)) => within(target, folder),
            _ => false,
        };
        if into_folder || search.names(&stem_of(link)) {
            shortcuts.push(link.clone());
        }
    }

    // Each once, none inside another.
    folders.retain(|path| guard.allows(path));
    folders.sort_by_key(|path| key_of(path));
    folders.dedup_by(|a, b| key_of(a) == key_of(b));
    let outer = folders.clone();
    folders.retain(|path| {
        !outer
            .iter()
            .any(|other| key_of(other) != key_of(path) && within(path, other))
    });
    files.retain(|path| guard.allows(path) && !outer.iter().any(|folder| within(path, folder)));
    folders
        .into_iter()
        .map(|path| Leftover::file(Kind::Folder, path))
        .chain(
            files
                .into_iter()
                .map(|path| Leftover::file(Kind::File, path)),
        )
        .chain(
            shortcuts
                .into_iter()
                .map(|path| Leftover::file(Kind::Shortcut, path)),
        )
        .collect()
}

/// Registry keys never looked into nor proposed, whatever their name.
const KEYS_LEFT_ALONE: &[&str] = &[
    "microsoft",
    "classes",
    "policies",
    "wow6432node",
    "clients",
    "registeredapplications",
    "odbc",
    "intel",
    "khronos",
    "windows",
    "google",
    "mozilla",
    "nvidia corporation",
    "afla tweaks",
];

/// Links and kinds of file that are nobody's: a program can put itself there,
/// and without the key the others would open nothing either.
const SHARED_LINKS: &[&str] = &[
    "http",
    "https",
    "ftp",
    "file",
    "mailto",
    "tel",
    "callto",
    "sip",
    "sips",
    "sms",
    "geo",
    "webcal",
    "magnet",
    "news",
    "nntp",
    "snews",
    "irc",
    "ircs",
    "feed",
    "telnet",
    "ldap",
    "folder",
    "directory",
    "drive",
    "unknown",
    "network",
    "printers",
    "compressedfolder",
    "cabfolder",
];

/// Whether what `Software\Classes\<name>` opens was only the program that is
/// gone, by all its `commands`.
fn opened_only_it(name: &str, commands: &[String], search: &Search) -> bool {
    let name = name.to_lowercase();
    // ".txt" and "txtfile", "Paint.Picture" and the others of Windows.
    let shared = name.starts_with(['.', '*'])
        || name.ends_with("file")
        || ["windows", "microsoft", "appx", "paint.", "wordpad."]
            .iter()
            .any(|start| name.starts_with(start))
        || SHARED_LINKS.contains(&name.as_str());
    !shared
        && !commands.is_empty()
        && commands.iter().all(|command| {
            program_in(command).is_some_and(|exe| !exe.exists() && search.was_its_program(&exe))
        })
}

#[cfg(windows)]
mod scan {
    use std::path::PathBuf;

    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    use super::{KEYS_LEFT_ALONE, Kind, Leftover, Search, opened_only_it, program_in};
    use crate::installed::registry::{dword, string, subkeys, value_names};

    fn left_alone(name: &str) -> bool {
        KEYS_LEFT_ALONE.contains(&name.to_lowercase().as_str())
    }

    fn key(kind: Kind, target: String, admin: bool) -> Leftover {
        Leftover {
            kind,
            target,
            value: None,
            detail: None,
            size: 0,
            admin,
        }
    }

    /// Keys under `Software` (the user's, the PC's 64- and 32-bit) named
    /// after the program, or inside its publisher's key; and its own
    /// uninstall entry, if it stayed.
    pub fn registry(search: &Search) -> Vec<Leftover> {
        let mut found = Vec::new();
        let places: [(HKEY, &str, &str, bool); 3] = [
            (HKEY_CURRENT_USER, "HKCU", "Software", false),
            (HKEY_LOCAL_MACHINE, "HKLM", "Software", true),
            (HKEY_LOCAL_MACHINE, "HKLM", r"Software\WOW6432Node", true),
        ];
        for (root, hive, base, admin) in places {
            for name in subkeys(root, base) {
                if left_alone(&name) {
                    continue;
                }
                if search.names(&name) {
                    found.push(key(
                        Kind::RegistryKey,
                        format!(r"{hive}\{base}\{name}"),
                        admin,
                    ));
                } else if afla_core::leftovers::is_publisher(&name, &search.keys) {
                    let publisher = format!(r"{base}\{name}");
                    for inner in subkeys(root, &publisher) {
                        if search.names(&inner) {
                            found.push(key(
                                Kind::RegistryKey,
                                format!(r"{hive}\{publisher}\{inner}"),
                                admin,
                            ));
                        }
                    }
                }
            }
        }
        // What the program opened, links of the web ("sgnl:") and kinds of file:
        // with it gone, they open nothing.
        for (root, hive, admin) in [
            (HKEY_CURRENT_USER, "HKCU", false),
            (HKEY_LOCAL_MACHINE, "HKLM", true),
        ] {
            for name in subkeys(root, r"Software\Classes") {
                let opened = format!(r"Software\Classes\{name}");
                let shell = format!(r"{opened}\shell");
                let commands: Vec<String> = subkeys(root, &shell)
                    .iter()
                    .filter_map(|verb| string(root, &format!(r"{shell}\{verb}\command"), ""))
                    .collect();
                if opened_only_it(&name, &commands, search) {
                    found.push(key(Kind::RegistryKey, format!(r"{hive}\{opened}"), admin));
                }
            }
        }
        // "ARP\Machine\X64\<key>": the entry stays when an uninstaller forgets it.
        let parts: Vec<&str> = search.arp_id.split('\\').collect();
        if let ["ARP", scope, arch, name @ ..] = parts.as_slice()
            && !name.is_empty()
        {
            let name = name.join("\\");
            let (root, hive, uninstall, admin) = match (*scope, *arch) {
                ("User", _) => (
                    HKEY_CURRENT_USER,
                    "HKCU",
                    r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
                    false,
                ),
                (_, "X86") => (
                    HKEY_LOCAL_MACHINE,
                    "HKLM",
                    r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
                    true,
                ),
                _ => (
                    HKEY_LOCAL_MACHINE,
                    "HKLM",
                    r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
                    true,
                ),
            };
            if subkeys(root, uninstall).contains(&name) {
                found.push(key(
                    Kind::RegistryKey,
                    format!(r"{hive}\{uninstall}\{name}"),
                    admin,
                ));
            }
        }
        found
    }

    /// Start-up entries (Run keys) whose program is gone and was the
    /// program's (by the entry's name, its folder or its file's name).
    pub fn startup(search: &Search) -> Vec<Leftover> {
        let mut found = Vec::new();
        let places: [(HKEY, &str, &str, bool); 3] = [
            (
                HKEY_CURRENT_USER,
                "HKCU",
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                false,
            ),
            (
                HKEY_LOCAL_MACHINE,
                "HKLM",
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                true,
            ),
            (
                HKEY_LOCAL_MACHINE,
                "HKLM",
                r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
                true,
            ),
        ];
        for (root, hive, run, admin) in places {
            for name in value_names(root, run) {
                if name.to_lowercase().starts_with("afla tweaks") {
                    continue;
                }
                let Some(command) = string(root, run, &name) else {
                    continue;
                };
                let program = program_in(&command);
                let gone = program.as_ref().is_some_and(|exe| !exe.exists());
                let its = search.names(&name)
                    || program
                        .as_deref()
                        .is_some_and(|exe| search.was_its_program(exe));
                if gone && its {
                    found.push(Leftover {
                        kind: Kind::StartupEntry,
                        target: format!(r"{hive}\{run}"),
                        value: Some(name),
                        detail: Some(command),
                        size: 0,
                        admin,
                    });
                }
            }
        }
        found
    }

    /// Scheduled tasks whose program is gone and was the program's. Windows'
    /// own (`\Microsoft\…`) and AFLA TWEAKS' are left alone.
    pub fn tasks(search: &Search) -> Vec<Leftover> {
        let Ok(output) = super::quiet("schtasks.exe")
            .args(["/Query", "/FO", "CSV", "/NH", "/V"])
            .output()
        else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&output.stdout);
        let mut found: Vec<Leftover> = Vec::new();
        for line in text.lines() {
            let cells = csv_cells(line);
            let (Some(name), Some(run)) = (cells.get(1), cells.get(8)) else {
                continue;
            };
            let lower = name.to_lowercase();
            if !name.starts_with('\\')
                || lower.starts_with("\\microsoft\\")
                || lower.starts_with("\\afla tweaks\\")
                || found.iter().any(|task| task.target == *name)
            {
                continue;
            }
            let Some(program) = program_in(run) else {
                continue;
            };
            let last = name.rsplit('\\').next().unwrap_or(name);
            if !program.exists() && (search.names(last) || search.was_its_program(&program)) {
                found.push(Leftover {
                    kind: Kind::Task,
                    target: name.clone(),
                    value: None,
                    detail: Some(run.clone()),
                    size: 0,
                    // Tasks made by an installer as administrator need it to go.
                    admin: true,
                });
            }
        }
        found
    }

    /// The cells of a line of CSV, as schtasks writes it ("a","b,c","d").
    pub fn csv_cells(line: &str) -> Vec<String> {
        let mut cells = Vec::new();
        let mut cell = String::new();
        let mut quoted = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' if quoted && chars.peek() == Some(&'"') => {
                    cell.push('"');
                    chars.next();
                }
                '"' => quoted = !quoted,
                ',' if !quoted => cells.push(std::mem::take(&mut cell)),
                c => cell.push(c),
            }
        }
        cells.push(cell);
        cells
    }

    /// Services (not drivers) whose program is gone and was the program's.
    pub fn services(search: &Search) -> Vec<Leftover> {
        const SERVICES: &str = r"SYSTEM\CurrentControlSet\Services";
        let mut found = Vec::new();
        for name in subkeys(HKEY_LOCAL_MACHINE, SERVICES) {
            let key = format!(r"{SERVICES}\{name}");
            // 0x10 and 0x20: a program of its own or shared; drivers are left alone.
            let kind = dword(HKEY_LOCAL_MACHINE, &key, "Type").unwrap_or(0);
            if kind & 0x30 == 0 {
                continue;
            }
            let Some(image) = string(HKEY_LOCAL_MACHINE, &key, "ImagePath") else {
                continue;
            };
            let Some(program): Option<PathBuf> = program_in(&image) else {
                continue;
            };
            let display = string(HKEY_LOCAL_MACHINE, &key, "DisplayName")
                .filter(|display| !display.starts_with('@'));
            let its = search.names(&name)
                || display
                    .as_deref()
                    .is_some_and(|display| search.names(display))
                || search.was_its_program(&program);
            if its && !program.exists() {
                found.push(Leftover {
                    kind: Kind::Service,
                    target: name,
                    value: None,
                    detail: display,
                    size: 0,
                    admin: true,
                });
            }
        }
        found
    }
}

#[cfg(not(windows))]
mod scan {
    use super::{Leftover, Search};

    pub fn registry(_: &Search) -> Vec<Leftover> {
        Vec::new()
    }
    pub fn startup(_: &Search) -> Vec<Leftover> {
        Vec::new()
    }
    pub fn tasks(_: &Search) -> Vec<Leftover> {
        Vec::new()
    }
    pub fn services(_: &Search) -> Vec<Leftover> {
        Vec::new()
    }
}

/// A command with no window of its own.
pub(crate) fn quiet(program: &str) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

/// Takes out of `command`'s environment the variables that make a .NET
/// program such as Windows PowerShell load code they name: a profiler
/// (`COR_*`), runtime settings (`COMPlus_*`, `DOTNET_*`, `CORECLR_*`), an
/// AppDomain manager. The user's account can set them for itself, and the
/// resident runs Windows PowerShell with the administrator.
pub(crate) fn without_dotnet_hooks(command: &mut Command) -> &mut Command {
    for (name, _) in std::env::vars_os() {
        if is_dotnet_hook(&name.to_string_lossy()) {
            command.env_remove(&name);
        }
    }
    command
}

/// Whether an environment variable is one `without_dotnet_hooks` leaves out.
fn is_dotnet_hook(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    [
        "COR_",
        "COMPLUS_",
        "DOTNET_",
        "CORECLR_",
        "APPDOMAIN_MANAGER_",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
}

fn succeeds(command: &mut Command) -> bool {
    command.output().is_ok_and(|output| output.status.success())
}

/// Whether a leftover is still there.
pub fn exists(item: &Leftover) -> bool {
    match item.kind {
        Kind::Folder | Kind::File | Kind::Shortcut => {
            std::fs::symlink_metadata(&item.target).is_ok()
        }
        Kind::RegistryKey => succeeds(quiet("reg.exe").args(["query", &item.target])),
        Kind::StartupEntry => succeeds(quiet("reg.exe").args([
            "query",
            &item.target,
            "/v",
            item.value.as_deref().unwrap_or_default(),
        ])),
        Kind::Task => succeeds(quiet("schtasks.exe").args(["/Query", "/TN", &item.target])),
        Kind::Service => succeeds(quiet("sc.exe").args(["query", &item.target])),
    }
}

/// What happened to one leftover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Gone: in the Recycle Bin, or deleted (with its copy saved, for the
    /// registry, tasks and services).
    Removed,
    /// Already gone (its uninstaller finished the job meanwhile).
    Gone,
    /// Windows refused: it needs administrator rights.
    Denied,
    /// Another error (in use...).
    Failed(String),
}

/// Saves what can't go to the Recycle Bin into `backup` (a `.reg` of the
/// key, the task's `.xml`), so it can be put back. `index` names the file.
fn save_copy(item: &Leftover, backup: &Path, index: usize) -> Result<(), String> {
    std::fs::create_dir_all(backup).map_err(|error| error.to_string())?;
    let name = |extension: &str| backup.join(format!("{index:02}-{:?}.{extension}", item.kind));
    let export = |key: &str| -> Result<(), String> {
        let file = name("reg");
        let ok = succeeds(quiet("reg.exe").args(["export", key, &file.to_string_lossy(), "/y"]));
        if ok {
            Ok(())
        } else {
            Err(format!("reg export {key}"))
        }
    };
    match item.kind {
        Kind::RegistryKey | Kind::StartupEntry => export(&item.target),
        Kind::Service => export(&format!(
            r"HKLM\SYSTEM\CurrentControlSet\Services\{}",
            item.target
        )),
        Kind::Task => {
            let output = quiet("schtasks.exe")
                .args(["/Query", "/TN", &item.target, "/XML"])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Err(format!("schtasks /Query {}", item.target));
            }
            std::fs::write(name("xml"), &output.stdout).map_err(|error| error.to_string())
        }
        Kind::Folder | Kind::File | Kind::Shortcut => Ok(()),
    }
}

/// Removes each leftover as the user: files to the Recycle Bin (or for good
/// with `permanent`), the rest after its copy is saved in `backup`. What
/// needs administrator rights comes back as `Denied`, for `remove_as_admin`.
pub fn remove(items: &[Leftover], permanent: bool, backup: &Path) -> Vec<Outcome> {
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            if !exists(item) {
                return Outcome::Gone;
            }
            if !item.kind.recyclable()
                && let Err(error) = save_copy(item, backup, index)
            {
                // No copy, no deletion.
                return Outcome::Failed(error);
            }
            match item.kind {
                Kind::Shortcut => crate::shortcuts::remove(Path::new(&item.target), permanent),
                Kind::Folder | Kind::File => recycle(Path::new(&item.target), permanent),
                // A task the user made goes as the user: tried first.
                _ if item.admin && item.kind != Kind::Task => Outcome::Denied,
                Kind::RegistryKey => {
                    run_removal(quiet("reg.exe").args(["delete", &item.target, "/f"]), item)
                }
                Kind::StartupEntry => run_removal(
                    quiet("reg.exe").args([
                        "delete",
                        &item.target,
                        "/v",
                        item.value.as_deref().unwrap_or_default(),
                        "/f",
                    ]),
                    item,
                ),
                Kind::Task => run_removal(
                    quiet("schtasks.exe").args(["/Delete", "/TN", &item.target, "/F"]),
                    item,
                ),
                Kind::Service => Outcome::Denied,
            }
        })
        .collect()
}

/// To the Recycle Bin, or for good with `permanent`.
pub(crate) fn recycle(path: &Path, permanent: bool) -> Outcome {
    imp::recycle(path, permanent)
}

fn run_removal(command: &mut Command, item: &Leftover) -> Outcome {
    match command.output() {
        Ok(_) if !exists(item) => Outcome::Removed,
        // Refused: as administrator, it may go.
        Ok(_) => Outcome::Denied,
        Err(error) => Outcome::Failed(error.to_string()),
    }
}

/// A PowerShell string: 'text', with ' doubled.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The PowerShell lines that remove `items` as administrator.
pub fn admin_script(items: &[Leftover], permanent: bool) -> String {
    let mut lines = vec![
        "$ErrorActionPreference = 'SilentlyContinue'".to_string(),
        "Add-Type -AssemblyName Microsoft.VisualBasic".to_string(),
    ];
    let recycle = if permanent {
        "DeletePermanently"
    } else {
        "SendToRecycleBin"
    };
    for item in items {
        let target = quoted(&item.target);
        lines.push(match item.kind {
            Kind::Folder => format!(
                "try {{ [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory({target}, 'OnlyErrorDialogs', '{recycle}') }} catch {{ }}"
            ),
            Kind::File | Kind::Shortcut => format!(
                "try {{ [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile({target}, 'OnlyErrorDialogs', '{recycle}') }} catch {{ }}"
            ),
            Kind::RegistryKey => format!("& reg.exe delete {target} /f | Out-Null"),
            Kind::StartupEntry => format!(
                "& reg.exe delete {target} /v {} /f | Out-Null",
                quoted(item.value.as_deref().unwrap_or_default())
            ),
            Kind::Task => format!("& schtasks.exe /Delete /TN {target} /F | Out-Null"),
            Kind::Service => format!("& sc.exe delete {target} | Out-Null"),
        });
    }
    lines.join("\r\n")
}

/// The same as `remove`, with administrator rights (Windows asks the user
/// once), for what `remove` was refused. Copies were saved by `remove`. Says
/// which are still there. Windows PowerShell comes from System32 and loads
/// only Windows' own modules, as everything run with the administrator.
pub fn remove_as_admin(items: &[Leftover], permanent: bool) -> Result<Vec<Leftover>, String> {
    let (exe, modules) = crate::recovery::system_powershell().ok_or("no Windows folder")?;
    let script = format!(
        "{}\r\n{}",
        crate::recovery::only_windows_modules(&modules),
        admin_script(items, permanent)
    );
    let encoded = encode_command(&script);
    crate::schedule::run_elevated(
        &exe.to_string_lossy(),
        &format!("-NoProfile -NonInteractive -WindowStyle Hidden -EncodedCommand {encoded}"),
    )?;
    Ok(items.iter().filter(|item| exists(item)).cloned().collect())
}

/// A PowerShell script for -EncodedCommand: UTF-16 in Base64.
pub(crate) fn encode_command(script: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW,
    };
    use windows::core::PCWSTR;

    use super::Outcome;

    /// To the Recycle Bin (asking only before deleting for good what it can't
    /// take), or for good with `permanent`.
    pub fn recycle(path: &Path, permanent: bool) -> Outcome {
        // The list of paths ends with two zeros.
        let from: Vec<u16> = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain([0, 0])
            .collect();
        let quiet = FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT;
        let flags = if permanent {
            quiet
        } else {
            // FOF_WANTNUKEWARNING overrides FOF_NOCONFIRMATION there.
            quiet | FOF_ALLOWUNDO | FOF_WANTNUKEWARNING
        };
        let mut operation = SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: PCWSTR(from.as_ptr()),
            fFlags: flags.0 as u16,
            ..Default::default()
        };
        // SAFETY: `from` outlives the call and ends with the two zeros asked.
        let code = unsafe { SHFileOperationW(&mut operation) };
        match code {
            0 if !operation.fAnyOperationsAborted.as_bool() && !path.exists() => Outcome::Removed,
            // ERROR_ACCESS_DENIED, DE_ACCESSDENIEDSRC.
            5 | 0x78 => Outcome::Denied,
            0 => Outcome::Failed("still there".to_string()),
            code => Outcome::Failed(format!("0x{code:X}")),
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub fn recycle(_: &Path, _: bool) -> super::Outcome {
        super::Outcome::Failed("Windows only".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotnet_hooks_are_told_apart_in_any_case() {
        for name in [
            "COR_ENABLE_PROFILING",
            "cor_profiler",
            "COR_PROFILER_PATH_64",
            "COMPlus_ETWEnabled",
            "DOTNET_STARTUP_HOOKS",
            "CORECLR_PROFILER",
            "APPDOMAIN_MANAGER_ASM",
        ] {
            assert!(is_dotnet_hook(name), "{name}");
        }
        for name in ["PATH", "SystemRoot", "TEMP", "CORPORATE", "PSModulePath"] {
            assert!(!is_dotnet_hook(name), "{name}");
        }
    }

    #[test]
    fn paths_inside_others_are_told() {
        assert!(within(
            Path::new(r"C:\Program Files\App"),
            Path::new(r"c:\program files")
        ));
        assert!(within(
            Path::new(r"C:\Program Files"),
            Path::new(r"C:\Program Files\")
        ));
        assert!(!within(
            Path::new(r"C:\Program Files (x86)"),
            Path::new(r"C:\Program Files")
        ));
    }

    #[test]
    fn an_epic_copy_of_the_same_game_is_protected() {
        let root = std::env::temp_dir().join(format!("afla-copies-{}", std::process::id()));
        let (from_steam, from_epic) = (root.join("steam"), root.join("epic"));
        std::fs::create_dir_all(&from_steam).unwrap();
        std::fs::create_dir_all(&from_epic).unwrap();
        let game = |arp_id: &str, folder: &Path| InstalledApp {
            arp_id: arp_id.to_string(),
            name: "Game".to_string(),
            location: Some(folder.into()),
            ..InstalledApp::default()
        };
        let steam = game(r"ARP\Machine\X64\Steam App 7", &from_steam);
        let installed = [steam.clone(), game(r"EPIC\1", &from_epic)];
        let allowed = |search: Search| {
            let guard = Guard::new(&search);
            (guard.allows(&from_steam), guard.allows(&from_epic))
        };
        let alone = allowed(Search::new(&steam, &installed[..1]));
        let exact = allowed(Search::new(&steam, &installed));
        let named = allowed(Search::by_name("Game", &installed));
        let _ = std::fs::remove_dir_all(&root);
        // Without the Epic copy nothing would stop it: the check is real.
        assert_eq!(alone, (true, true));
        assert_eq!(exact, (true, false));
        assert_eq!(named, (true, false));
    }

    #[test]
    fn base_folders_are_never_proposed() {
        let search = Search::by_name("Prova", &[]);
        let guard = Guard::new(&search);
        for name in [
            "APPDATA",
            "LOCALAPPDATA",
            "ProgramFiles",
            "ProgramData",
            "USERPROFILE",
            "TEMP",
        ] {
            if let Some(path) = env_path(name) {
                assert!(!guard.allows(&path), "{name}");
                assert!(
                    !guard.allows(path.parent().unwrap_or(&path)),
                    "{name}'s parent"
                );
            }
        }
        if let Some(windows) = env_path("windir") {
            assert!(!guard.allows(&windows.join("Temp")));
        }
    }

    #[test]
    fn the_command_is_encoded_as_powershell_wants() {
        // [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes('ls'))
        assert_eq!(encode_command("ls"), "bABzAA==");
        assert_eq!(encode_command("dir"), "ZABpAHIA");
    }

    #[test]
    fn environment_names_are_expanded() {
        let windir = std::env::var("windir").unwrap_or_default();
        if !windir.is_empty() {
            assert_eq!(
                expand_env(r"%windir%\System32\x.exe"),
                format!(r"{windir}\System32\x.exe")
            );
        }
        assert_eq!(expand_env("100% sure"), "100% sure");
        assert_eq!(expand_env("%NOT_THERE_X%"), "%NOT_THERE_X%");
    }

    #[test]
    fn a_link_goes_only_if_nothing_else_opens_with_it() {
        let program = InstalledApp {
            name: "Zzqx Probe".into(),
            location: Some(r"C:\Zzqx Probe Missing".into()),
            ..InstalledApp::default()
        };
        let search = Search::new(&program, &[]);
        let gone = r#""C:\Zzqx Probe Missing\zzqx.exe" "%1""#.to_string();
        let other = r#""C:\Another Missing\other.exe" "%1""#.to_string();
        let here = format!("\"{}\"", std::env::current_exe().unwrap().display());
        let its = |name: &str, commands: &[&String]| {
            let commands: Vec<String> = commands.iter().copied().cloned().collect();
            opened_only_it(name, &commands, &search)
        };
        assert!(its("sgnl", &[&gone]));
        assert!(its("ZzqxHTML", &[&gone, &gone]));
        assert!(!its("sgnl", &[]));
        assert!(!its("sgnl", &[&other]));
        // Another verb still opens a program that is there.
        assert!(!its("sgnl", &[&gone, &here]));
        // It had put itself where everybody's are.
        for shared in [
            "txtfile",
            "htmlfile",
            "HTTP",
            "mailto",
            ".txt",
            "Directory",
            "Paint.Picture",
        ] {
            assert!(!its(shared, &[&gone]), "{shared}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn csv_lines_are_split_like_schtasks_writes_them() {
        assert_eq!(
            scan::csv_cells(r#""PC","\Notion Update","N/A","a ""b"", c""#),
            ["PC", r"\Notion Update", "N/A", r#"a "b", c"#]
        );
    }

    #[test]
    fn each_leftover_tells_what_and_where() {
        let key = Leftover {
            kind: Kind::RegistryKey,
            target: r"HKCU\Software\Notion".to_string(),
            value: None,
            detail: None,
            size: 0,
            admin: false,
        };
        assert_eq!(key.title(), "Notion");
        assert_eq!(key.place(), r"HKCU\Software");
        assert!(!key.kind.recyclable() && key.path().is_none());
        let link = Leftover {
            kind: Kind::Shortcut,
            target: r"C:\Users\me\Desktop\Notion.lnk".to_string(),
            ..key.clone()
        };
        assert_eq!(link.title(), "Notion");
        let entry = Leftover {
            kind: Kind::StartupEntry,
            target: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
            value: Some("Notion Updater".to_string()),
            ..key
        };
        assert_eq!(entry.title(), "Notion Updater");
        let script = admin_script(&[entry], false);
        assert!(script.contains(r"reg.exe delete 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run' /v 'Notion Updater' /f"));
    }

    /// Read-only: what `find` sees for the program named in AFLA_LEFTOVERS_NAME.
    /// `AFLA_LEFTOVERS_NAME=Notion cargo test -p afla-system -- --ignored --nocapture leftovers_of_a_program`
    #[test]
    #[ignore = "prints what a real program would leave; reads only"]
    fn leftovers_of_a_program() {
        let name = std::env::var("AFLA_LEFTOVERS_NAME").expect("AFLA_LEFTOVERS_NAME");
        let installed = crate::installed::every_entry();
        let search = match installed
            .iter()
            .find(|app| app.name.to_lowercase().starts_with(&name.to_lowercase()))
        {
            Some(app) => Search::new(app, &installed),
            None => Search::by_name(&name, &installed),
        };
        for item in find(&search) {
            eprintln!(
                "{:>12}  {:?}{}  {}{}",
                item.size,
                item.kind,
                if item.admin { " (admin)" } else { "" },
                item.target,
                item.value
                    .map(|value| format!(" → {value}"))
                    .unwrap_or_default()
            );
        }
    }
}

/// A made-up program's traces of every kind the user can remove without
/// administrator rights (a folder in AppData, a key in HKCU\Software, a
/// start-up entry, a task) are found, saved and removed. Run it outside the
/// Claude desktop app's package (a WMI-started process), on purpose only:
/// `cargo test -p afla-system -- --ignored --exact leftovers::probe::a_made_up_program_s_traces_are_found_and_removed`
#[cfg(all(test, windows))]
mod probe {
    use super::*;

    fn run(program: &str, args: &[&str]) {
        let status = quiet(program).args(args).status().expect(program);
        assert!(status.success(), "{program} {args:?}");
    }

    #[test]
    #[ignore = "makes and removes a folder, a registry key, a start-up entry and a task"]
    fn a_made_up_program_s_traces_are_found_and_removed() {
        const NAME: &str = "Zzqx Probe";
        let missing = r"C:\Zzqx Probe Missing\Zzqx Probe.exe";
        let folder = env_path("APPDATA").expect("APPDATA").join(NAME);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("settings.json"), b"{}").unwrap();
        run(
            "reg.exe",
            &[
                "add",
                r"HKCU\Software\Zzqx Probe",
                "/v",
                "Kept",
                "/d",
                "1",
                "/f",
            ],
        );
        run(
            "reg.exe",
            &[
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                NAME,
                "/d",
                &format!("\"{missing}\" --background"),
                "/f",
            ],
        );
        run(
            "reg.exe",
            &[
                "add",
                r"HKCU\Software\Classes\zzqxlink\shell\open\command",
                "/ve",
                "/d",
                &format!("\"{missing}\" \"%1\""),
                "/f",
            ],
        );
        run(
            "schtasks.exe",
            &[
                "/Create", "/SC", "ONCE", "/ST", "23:59", "/TN", NAME, "/TR", missing, "/F",
            ],
        );

        let found = find(&Search::by_name(NAME, &crate::installed::every_entry()));
        eprintln!("{found:#?}");
        let kinds: Vec<Kind> = found.iter().map(|item| item.kind).collect();
        for kind in [
            Kind::Folder,
            Kind::RegistryKey,
            Kind::StartupEntry,
            Kind::Task,
        ] {
            assert!(kinds.contains(&kind), "{kind:?} found");
        }
        let link = r"HKCU\Software\Classes\zzqxlink";
        assert!(found.iter().any(|item| item.target == link));
        assert_eq!(found.len(), 5, "nothing else");

        let backup = std::env::temp_dir().join("afla-probe-backup");
        let _ = std::fs::remove_dir_all(&backup);
        let mut outcomes = remove(&found, false, &backup);
        // A task made by the user goes as the user; else as administrator.
        let denied: Vec<Leftover> = found
            .iter()
            .zip(&outcomes)
            .filter(|(_, outcome)| **outcome == Outcome::Denied)
            .map(|(item, _)| item.clone())
            .collect();
        eprintln!("{outcomes:?}");
        if !denied.is_empty() {
            let left = remove_as_admin(&denied, false).expect("administrator prompt accepted");
            assert!(left.is_empty(), "{left:?}");
            outcomes.retain(|outcome| *outcome != Outcome::Denied);
        }
        assert!(
            outcomes.iter().all(|outcome| *outcome == Outcome::Removed),
            "{outcomes:?}"
        );
        assert!(found.iter().all(|item| !exists(item)), "all gone");
        let copies: Vec<String> = std::fs::read_dir(&backup)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        eprintln!("copies: {copies:?}");
        assert_eq!(copies.len(), 4, "keys, start-up entry and task saved");
        let _ = std::fs::remove_dir_all(&backup);
    }
}
