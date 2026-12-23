//! Measures a drive for the Disk space page (PRD §6.5) and does what the
//! user asks of its files. Folders are read by many threads at once with
//! what Windows already says while listing them: no file is ever opened.
//! Links are not followed, so nothing is counted twice and nothing outside
//! the drive is read.

use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use afla_core::storage::{Item, Tree};

/// A drive being measured, and its folders' sizes. Dropping it ends the work.
pub struct Scan(Arc<Shared>);

struct Shared {
    root: PathBuf,
    state: Mutex<State>,
    wake: Condvar,
    stop: AtomicBool,
    /// Folders Windows does not let this account read.
    denied: AtomicU32,
}

struct State {
    tree: Tree,
    /// Folders still to read, the last found first: a short list.
    queue: Vec<(u32, PathBuf)>,
    /// Threads reading a folder now, and threads alive.
    reading: usize,
    threads: usize,
    since: Instant,
    took: Option<Duration>,
}

impl Shared {
    /// The number of `folder`, if it is one of this drive's.
    fn find(&self, state: &State, folder: &Path) -> Option<u32> {
        state.tree.at(folder.strip_prefix(&self.root).ok()?)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Scan {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
        self.0.wake.notify_all();
    }
}

/// How far a measure is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub bytes: u64,
    pub files: u32,
    pub denied: u32,
    /// How long it took, once it ended.
    pub took: Option<Duration>,
}

impl Scan {
    pub fn start(root: &Path) -> Self {
        let scan = Self(Arc::new(Shared {
            root: root.to_path_buf(),
            state: Mutex::new(State {
                tree: Tree::default(),
                queue: vec![(Tree::ROOT, root.to_path_buf())],
                reading: 0,
                threads: 0,
                since: Instant::now(),
                took: None,
            }),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
            denied: AtomicU32::new(0),
        }));
        scan.work();
        scan
    }

    /// Enough threads for what is in the queue.
    fn work(&self) {
        let wanted = std::thread::available_parallelism()
            .map_or(4, usize::from)
            .clamp(2, 16);
        let mut state = self.0.lock();
        state.since = Instant::now();
        state.took = None;
        while state.threads < wanted {
            state.threads += 1;
            let shared = self.0.clone();
            std::thread::spawn(move || {
                crate::give_way();
                read_folders(&shared);
            });
        }
        self.0.wake.notify_all();
    }

    pub fn root(&self) -> &Path {
        &self.0.root
    }

    pub fn progress(&self) -> Progress {
        let state = self.0.lock();
        let (bytes, files) = state.tree.size(Tree::ROOT);
        Progress {
            bytes,
            files,
            denied: self.0.denied.load(Ordering::Relaxed),
            took: state.took,
        }
    }

    /// Fills in the sizes of the folders among the items of `folder`.
    pub fn fill(&self, folder: &Path, items: &mut [Item]) {
        let state = self.0.lock();
        let Some(id) = self.0.find(&state, folder) else {
            return;
        };
        let sizes: std::collections::HashMap<&OsStr, u64> = state
            .tree
            .children(id)
            .map(|child| (state.tree.name(child), state.tree.size(child).0))
            .collect();
        for item in items.iter_mut().filter(|item| item.folder && !item.link) {
            item.bytes = sizes.get(item.name.as_os_str()).copied().unwrap_or(0);
        }
    }

    /// `folder` changed on disk and `items` is what it holds now: folders
    /// that went away leave the tree, new ones and those in `again` are
    /// measured.
    pub fn sync(&self, folder: &Path, items: &[Item], again: &[OsString]) {
        let mut state = self.0.lock();
        let Some(id) = self.0.find(&state, folder) else {
            return;
        };
        let folders = || items.iter().filter(|item| item.folder && !item.link);
        for child in state.tree.children(id).collect::<Vec<_>>() {
            let name = state.tree.name(child);
            if again.iter().any(|other| other == name) || !folders().any(|item| item.name == name) {
                state.tree.remove(child);
            }
        }
        for item in folders() {
            if state.tree.child(id, &item.name).is_none() {
                let child = state.tree.add(id, &item.name);
                state.queue.push((child, folder.join(&item.name)));
            }
        }
        let files = || items.iter().filter(|item| !item.folder);
        let bytes = files().map(|item| item.bytes).sum();
        state.tree.set_own_files(id, bytes, files().count() as u32);
        if !state.queue.is_empty() {
            drop(state);
            self.work();
        }
    }
}

fn read_folders(shared: &Shared) {
    let mut state = shared.lock();
    loop {
        if shared.stop.load(Ordering::Relaxed) {
            break;
        }
        if let Some((id, path)) = state.queue.pop() {
            state.reading += 1;
            drop(state);
            let (mut bytes, mut files, mut folders) = (0, 0, Vec::new());
            let read = each_entry(&path, |name, entry| {
                if entry.folder {
                    if !entry.link {
                        folders.push(name.to_os_string());
                    }
                } else {
                    bytes += entry.bytes;
                    files += 1;
                }
            });
            if read.is_err() {
                shared.denied.fetch_add(1, Ordering::Relaxed);
            }
            state = shared.lock();
            state.reading -= 1;
            state.tree.grow(id, bytes, files);
            for name in &folders {
                let child = state.tree.add(id, name);
                state.queue.push((child, path.join(name)));
            }
            if folders.len() > 1 || (state.reading == 0 && state.queue.is_empty()) {
                shared.wake.notify_all();
            }
        } else if state.reading == 0 {
            break;
        } else {
            state = shared
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
    state.threads -= 1;
    if state.threads == 0 && state.queue.is_empty() {
        state.took = Some(state.since.elapsed());
    }
}

/// What Windows says of an entry while it lists the folder.
struct Entry {
    folder: bool,
    link: bool,
    cloud: bool,
    bytes: u64,
    modified: u64,
    hidden: bool,
    system: bool,
}

fn each_entry(folder: &Path, mut found: impl FnMut(&OsStr, Entry)) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)?.flatten() {
        // On Windows this comes with the listing and follows no link.
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let cloud = in_the_cloud(&meta);
        let (hidden, system) = marks(&meta);
        found(
            &entry.file_name(),
            Entry {
                folder: meta.is_dir() || is_folder_link(&meta),
                link: meta.file_type().is_symlink(),
                cloud,
                bytes: if cloud { 0 } else { meta.len() },
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |since| since.as_secs()),
                hidden,
                system,
            },
        );
    }
    Ok(())
}

/// Whether Windows marks it as hidden, and as its own.
fn marks(meta: &std::fs::Metadata) -> (bool, bool) {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const HIDDEN: u32 = 0x2;
        const SYSTEM: u32 = 0x4;
        let marks = meta.file_attributes();
        (marks & HIDDEN != 0, marks & SYSTEM != 0)
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        (false, false)
    }
}

/// A OneDrive file that is only in the cloud: its size is not on this disk.
fn in_the_cloud(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const OFFLINE: u32 = 0x1000;
        const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
        meta.is_file() && meta.file_attributes() & (OFFLINE | RECALL_ON_DATA_ACCESS) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        false
    }
}

fn is_folder_link(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTypeExt;
        meta.file_type().is_symlink_dir()
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        false
    }
}

/// What a folder holds, the folders with no size yet (`Scan::fill`).
pub fn list(folder: &Path) -> std::io::Result<Vec<Item>> {
    let mut items = Vec::new();
    each_entry(folder, |name, entry| {
        items.push(Item {
            name: name.to_os_string(),
            folder: entry.folder,
            link: entry.link,
            cloud: entry.cloud,
            bytes: entry.bytes,
            modified: entry.modified,
            hidden: entry.hidden,
            system: entry.system,
        });
    })?;
    Ok(items)
}

/// A drive of this PC with a letter: its root, all its space and the free one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    pub root: PathBuf,
    pub total: u64,
    pub free: u64,
}

impl Drive {
    pub fn letter(&self) -> char {
        self.root.to_string_lossy().chars().next().unwrap_or('C')
    }
}

pub fn drives() -> Vec<Drive> {
    let mut drives: Vec<Drive> = sysinfo::Disks::new_with_refreshed_list()
        .iter()
        .flat_map(|disks| disks.iter())
        .filter(|disk| disk.total_space() > 0)
        .map(|disk| Drive {
            root: disk.mount_point().to_path_buf(),
            total: disk.total_space(),
            free: disk.available_space(),
        })
        // "C:\\": not one mounted inside a folder.
        .filter(|drive| drive.root.parent().is_none())
        .collect();
    drives.sort_by_key(Drive::letter);
    drives
}

/// The folder a path written by hand leads to, and the file in it when it
/// names one; `None` when there is none on a drive with a letter. Quotes,
/// `%NAME%`, slashes and any upper or lower case are fine; links lead to
/// where they point, since the measure doesn't follow them.
pub fn resolve(text: &str) -> Option<(PathBuf, Option<OsString>)> {
    let text = crate::startup::expand(text.trim().trim_matches('"').trim()).replace('/', "\\");
    let mut start = text.chars();
    if !(start.next()?.is_ascii_alphabetic() && start.next()? == ':') {
        return None;
    }
    let path = match start.next() {
        // "C:" alone would be the folder the program runs in.
        None => PathBuf::from(format!("{text}\\")),
        Some('\\') => PathBuf::from(text),
        Some(_) => return None,
    };
    let real = path.canonicalize().ok()?;
    let mut parts = real.components();
    let path = match parts.next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            // Windows answers \\?\C:\…
            Prefix::VerbatimDisk(letter) => {
                let mut path = PathBuf::from(format!("{}:\\", char::from(letter)));
                path.extend(parts.filter(|part| matches!(part, Component::Normal(_))));
                path
            }
            // A network folder with a letter stays with its letter.
            _ => path,
        },
        _ => path,
    };
    if path.is_dir() {
        return Some((path, None));
    }
    let name = path.file_name()?.to_os_string();
    Some((path.parent()?.to_path_buf(), Some(name)))
}

/// Windows' own Properties window. On the window's thread, which keeps it.
pub fn properties(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::{SHOP_FILEPATH, SHObjectProperties};
        use windows::core::HSTRING;
        // SAFETY: the text outlives the call, which only reads it.
        let shown = unsafe {
            SHObjectProperties(None, SHOP_FILEPATH, &HSTRING::from(path.as_os_str()), None)
        };
        if shown.as_bool() {
            return Ok(());
        }
        Err(std::io::Error::last_os_error().to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Windows only".into())
    }
}

/// The folders the page never renames, moves or deletes, and whether what is
/// inside is left alone too (`afla_core::storage::can_change`).
pub fn kept_folders() -> Vec<(OsString, bool)> {
    let mut kept = vec![
        (crate::processes::windows_dir().into_os_string(), true),
        (crate::recovery::kit_dir().into_os_string(), true),
    ];
    let mut add =
        |name: &str, inside: bool| kept.extend(std::env::var_os(name).map(|path| (path, inside)));
    for name in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        add(name, true);
    }
    for name in [
        "ProgramData",
        "PUBLIC",
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
        "TEMP",
        "OneDrive",
    ] {
        add(name, false);
    }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for name in [
            "Desktop",
            "Documents",
            "Downloads",
            "Pictures",
            "Music",
            "Videos",
        ] {
            kept.push((home.join(name).into_os_string(), false));
        }
    }
    kept
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Copy,
    Move,
    /// To the Recycle Bin.
    Recycle,
}

/// Has Windows do the job, with its own progress window and its own
/// questions (a file already there, one too big for the Recycle Bin).
/// `Ok(false)`: the user stopped it. Off the window's thread.
pub fn run(job: Job, paths: &[PathBuf], to: Option<&Path>) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::{
            FO_COPY, FO_DELETE, FO_MOVE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOCONFIRMMKDIR,
            FOF_RENAMEONCOLLISION, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW,
        };
        use windows::core::PCWSTR;
        // Lists of paths end with two zeros.
        let wide = |paths: &[&Path]| -> Vec<u16> {
            use std::os::windows::ffi::OsStrExt;
            let mut text: Vec<u16> = Vec::new();
            for path in paths {
                text.extend(path.as_os_str().encode_wide());
                text.push(0);
            }
            text.push(0);
            text
        };
        if paths.is_empty() || (job != Job::Recycle && to.is_none()) {
            return Ok(false);
        }
        let from = wide(&paths.iter().map(PathBuf::as_path).collect::<Vec<_>>());
        let target = to.map(|to| wide(&[to]));
        let mut flags = FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR;
        if job == Job::Recycle {
            flags |= FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING;
        } else if paths.iter().any(|path| path.parent() == to) {
            // A copy next to its original gets a name of its own.
            flags |= FOF_RENAMEONCOLLISION;
        }
        let mut operation = SHFILEOPSTRUCTW {
            wFunc: match job {
                Job::Copy => FO_COPY,
                Job::Move => FO_MOVE,
                Job::Recycle => FO_DELETE,
            },
            pFrom: PCWSTR(from.as_ptr()),
            pTo: target
                .as_ref()
                .map_or(PCWSTR::null(), |to| PCWSTR(to.as_ptr())),
            fFlags: flags.0 as u16,
            ..Default::default()
        };
        // SAFETY: both lists outlive the call and end with the two zeros.
        let code = unsafe { SHFileOperationW(&mut operation) };
        match code {
            0 => Ok(!operation.fAnyOperationsAborted.as_bool()),
            // DE_OPCANCELLED, ERROR_CANCELLED.
            0x75 | 1223 => Ok(false),
            // Its own codes (below 0xB7) are not Windows' errors.
            0x71..=0xB7 => Err(format!("SHFileOperation 0x{code:X}")),
            code => Err(std::io::Error::from_raw_os_error(code).to_string()),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (job, paths, to);
        Err("Windows only".into())
    }
}

/// Renames without ever replacing what has that name already.
pub fn rename(path: &Path, name: &str) -> Result<(), String> {
    let to = path.with_file_name(name);
    let same = path
        .file_name()
        .is_some_and(|old| old.to_string_lossy().to_lowercase() == name.to_lowercase());
    if !same && std::fs::symlink_metadata(&to).is_ok() {
        return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists).to_string());
    }
    std::fs::rename(path, to).map_err(|error| error.to_string())
}

pub fn new_folder(inside: &Path, name: &str) -> Result<(), String> {
    std::fs::create_dir(inside.join(name)).map_err(|error| error.to_string())
}

/// The folder an entry leads to: itself, or where a link or a shortcut to a
/// folder points. `None`: a file, to open with `open`. An error: a link that
/// leads nowhere any more. Not on the window's thread.
pub fn leads_to(path: &Path) -> Result<Option<PathBuf>, String> {
    let meta = path.symlink_metadata().map_err(|error| error.to_string())?;
    let shortcut = path
        .extension()
        .is_some_and(|ending| ending.eq_ignore_ascii_case("lnk"));
    let target = if meta.is_symlink() {
        // Fails when the target is gone.
        path.canonicalize().map_err(|error| error.to_string())?;
        path.to_path_buf()
    } else if meta.is_dir() {
        return Ok(Some(path.to_path_buf()));
    } else if shortcut && let Some(target) = crate::shortcuts::target(path) {
        target
    } else {
        return Ok(None);
    };
    // A folder without a drive letter is File Explorer's to open.
    Ok(target
        .is_dir()
        .then(|| resolve(&target.to_string_lossy()))
        .flatten()
        .map(|(folder, _)| folder))
}

/// Opens a file with its own program, as a double click in File Explorer
/// does, never with more rights than the user's. Not on the window's thread:
/// Windows may ask something first.
pub fn open(path: &Path) -> Result<(), String> {
    if crate::processes::is_elevated() {
        // Explorer starts it, without the administrator.
        return std::process::Command::new(crate::processes::windows_dir().join("explorer.exe"))
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string());
    }
    crate::processes::open_file(path).map_err(|error| error.to_string())
}

/// The beginning of a text file; nothing for the other files.
pub fn text_start(path: &Path) -> Option<String> {
    use std::io::Read as _;
    let mut start = Vec::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(16 * 1024).read_to_end(&mut start).ok()?;
    let good = match std::str::from_utf8(&start) {
        Ok(_) => start.len(),
        // The last letter may be cut in half.
        Err(error) if error.error_len().is_none() => error.valid_up_to(),
        Err(_) => return None,
    };
    start.truncate(good);
    let text = String::from_utf8(start).ok()?;
    let plain = |c: char| !c.is_control() || matches!(c, '\n' | '\r' | '\t');
    let text = text.trim_start_matches('\u{feff}');
    (!text.is_empty() && text.chars().all(plain)).then(|| text.replace('\r', ""))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_text_shows_as_text() {
        let file = std::env::temp_dir().join(format!("afla-text-{}", std::process::id()));
        let read = |bytes: &[u8]| {
            std::fs::write(&file, bytes).unwrap();
            super::text_start(&file)
        };
        assert_eq!(read(b"uno\r\ndue").as_deref(), Some("uno\ndue"));
        assert_eq!(read(b"MZ\x90\0\x03"), None);
        assert_eq!(read(b"a\0b"), None);
        assert_eq!(read(b""), None);
        // Longer than what is read, with a letter cut at the end.
        let long = format!("a{}", "è".repeat(20_000));
        assert_eq!(read(long.as_bytes()).unwrap().len(), 16 * 1024 - 1);
        std::fs::remove_file(&file).unwrap();
    }

    use super::*;

    #[cfg(windows)]
    #[test]
    fn links_and_shortcuts_lead_to_their_folder() {
        let root = std::env::temp_dir().join(format!("afla-links-{}", std::process::id()));
        let real = root.join("Vera");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join("nota.txt"), "x").unwrap();
        let real = resolve(&real.to_string_lossy()).unwrap().0;
        // A junction, which needs no rights.
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(root.join("Ponte"))
            .arg(&real)
            .output()
            .unwrap();
        assert!(made.status.success());
        let folder = crate::shortcuts::create_in(&real, "Cartella", &root).unwrap();
        let file = crate::shortcuts::create_in(&real.join("nota.txt"), "Nota", &root).unwrap();
        for leads in [&real, &root.join("Ponte"), &folder] {
            assert_eq!(leads_to(leads), Ok(Some(real.clone())), "{leads:?}");
        }
        assert_eq!(leads_to(&file), Ok(None));
        assert_eq!(leads_to(&real.join("nota.txt")), Ok(None));
        std::fs::remove_dir_all(&real).unwrap();
        assert!(leads_to(&root.join("Ponte")).is_err());
        // The shortcut says by itself, once opened, what is missing.
        assert_eq!(leads_to(&folder), Ok(None));
        std::fs::remove_dir(root.join("Ponte")).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_path_written_by_hand_finds_its_folder() {
        let root = std::env::temp_dir().join(format!("afla-resolve-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Uno Due")).unwrap();
        std::fs::write(root.join("Uno Due").join("Tre.txt"), "x").unwrap();
        let (real, none) = resolve(&root.to_string_lossy()).unwrap();
        assert_eq!(none, None);
        let typed = root.join("uno due").to_string_lossy().replace('\\', "/");
        // As the disk writes it, whatever was typed.
        assert_eq!(
            resolve(&format!(" \"{typed}\" ")),
            Some((real.join("Uno Due"), None))
        );
        assert_eq!(
            resolve(&format!("{typed}/TRE.txt")),
            Some((real.join("Uno Due"), Some("Tre.txt".into())))
        );
        assert!(resolve("%SystemRoot%").unwrap().0.is_dir());
        let drive: String = root.to_string_lossy().chars().take(2).collect();
        assert_eq!(resolve(&drive).unwrap().0.parent(), None);
        for wrong in [
            "",
            "Windows",
            r"\\server\share",
            "C:Windows",
            r"C:\no such folder?",
        ] {
            assert_eq!(resolve(wrong), None, "{wrong}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    fn wait(scan: &Scan) -> Progress {
        loop {
            let progress = scan.progress();
            if progress.took.is_some() {
                return progress;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_folder_is_measured_and_follows_its_changes() {
        let root = std::env::temp_dir().join(format!("afla-storage-{}", std::process::id()));
        for (path, size) in [
            (r"a\b\one", 100),
            (r"a\two", 20),
            (r"c\three", 3),
            ("four", 4),
        ] {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, vec![0; size]).unwrap();
        }
        // The tree is of a drive: here the folder stands in for it.
        let scan = Scan::start(&root);
        let done = wait(&scan);
        assert_eq!((done.bytes, done.files, done.denied), (127, 4, 0));
        {
            let state = scan.0.lock();
            let a = state.tree.child(Tree::ROOT, OsStr::new("a")).unwrap();
            assert_eq!(state.tree.size(a), (120, 2));
        }
        let items = list(&root).unwrap();
        assert_eq!(items.iter().filter(|item| item.folder).count(), 2);
        // "a" went away, "c" got a file more and "d" is new.
        std::fs::remove_dir_all(root.join("a")).unwrap();
        std::fs::write(root.join(r"c\more"), [0; 7]).unwrap();
        std::fs::create_dir(root.join("d")).unwrap();
        std::fs::write(root.join(r"d\new"), [0; 30]).unwrap();
        let mut items = list(&root).unwrap();
        scan.sync(&root, &items, &["c".into()]);
        let done = wait(&scan);
        assert_eq!((done.bytes, done.files), (44, 4));
        scan.fill(&root, &mut items);
        let size = |name: &str| items.iter().find(|item| item.name == name).unwrap().bytes;
        assert_eq!((size("c"), size("d"), size("four")), (10, 30, 4));
        // The operations of the page, on the same made-up files.
        rename(&root.join("four"), "five").unwrap();
        assert!(rename(&root.join("five"), "c").is_err());
        assert!(new_folder(&root, "d").is_err());
        new_folder(&root, "e").unwrap();
        run(Job::Copy, &[root.join("five")], Some(&root.join("e"))).unwrap();
        run(Job::Move, &[root.join("d")], Some(&root.join("e"))).unwrap();
        assert!(root.join(r"e\five").is_file() && root.join("five").is_file());
        assert!(root.join(r"e\d\new").is_file() && !root.join("d").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Reads only: how long the Windows drive takes on this PC.
    #[test]
    #[ignore]
    fn measures_the_windows_drive() {
        let scan = Scan::start(Path::new(r"C:\"));
        let done = wait(&scan);
        let folders = scan.0.lock().queue.capacity();
        println!("{done:?} queue {folders}");
    }
}
