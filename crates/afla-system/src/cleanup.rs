//! Cleanup (PRD §6.3): counts and deletes the files of each item, and runs
//! the items that are not files (Recycle Bin, DNS, Delivery Optimization).
//! The items that need the administrator run in the resident; the others in
//! the copy of the app that waits for the window to close.
//!
//! Every folder comes from Windows (known folders), never from a message nor
//! an environment variable, except the user's TEMP, which must look like a
//! temporary folder. Links and junctions are never followed nor deleted, and
//! the item's folders themselves always stay. A file is deleted through a
//! handle opened without following links, and only if Windows says that
//! handle is still inside the item's folder: so a folder swapped for a
//! junction while the cleanup runs leads nowhere (this matters in folders
//! every account can write to, like `C:\Windows\Temp`).
//!
//! The scan counts a file as "can go" only if it could be opened for deletion
//! right now. Every file the run cannot delete is reported with the reason;
//! for a file in use, Windows' Restart Manager names the programs holding it.

use std::path::{Path, PathBuf};

use afla_core::cleanup::{
    CleanupItem, CleanupReport, CleanupRules, SkipReason, Skipped, Sweep, Tally, is_inside,
};

/// At most this many files in use get the names of the programs holding
/// them: each lookup asks Windows once.
const HOLDER_LOOKUPS: usize = 200;

/// Services stopped while Windows Update's downloads go (Microsoft's reset
/// of Windows Update stops these before touching `SoftwareDistribution`).
const UPDATE_SERVICES: [&str; 2] = ["wuauserv", "bits"];

/// The per-user service that holds the activity history.
const ACTIVITY_SERVICE: &str = "CDPUserSvc_";

/// Whether a cleanup can stop this service: a resident starts again only
/// these, when an earlier one left them stopped (`services::recover`).
pub fn stops_service(name: &str) -> bool {
    UPDATE_SERVICES.contains(&name)
        || name.strip_prefix(ACTIVITY_SERVICE).is_some_and(|rest| {
            !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

/// How recent a temporary file is when a cleanup by itself leaves it.
const RECENT: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// Files held for a moment (an antivirus reading them, Explorer drawing a
/// thumbnail) are free again after this.
const AGAIN_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

/// A Windows program the cleanup runs (PowerShell, ipconfig) is stopped
/// after this long.
const RUN_WITHIN: std::time::Duration = std::time::Duration::from_secs(120);

/// What deleting the item would free now (nothing is deleted).
pub fn scan(item: CleanupItem, rules: &CleanupRules) -> Sweep {
    match item {
        CleanupItem::RecycleBin => Sweep {
            free: imp::recycle_bin(),
            held: Tally::default(),
        },
        CleanupItem::DeliveryCache => Sweep {
            free: delivery_cache_size().unwrap_or_default(),
            held: Tally::default(),
        },
        CleanupItem::DnsCache => Sweep::default(),
        _ => {
            let mut sweep = Sweep::default();
            for root in roots(item) {
                let guard = Guard::new(item, &root, rules);
                walk(item, &root, &guard, &mut |path, meta| {
                    if can_delete(path) {
                        sweep.free.add(meta.len());
                    } else {
                        sweep.held.add(meta.len());
                    }
                });
            }
            sweep
        }
    }
}

/// Cleans the item and adds what went, and what stayed and why, to `report`.
/// Folders left empty go too.
pub fn run(item: CleanupItem, rules: &CleanupRules, report: &mut CleanupReport) {
    match item {
        CleanupItem::RecycleBin => {
            let before = imp::recycle_bin();
            if before.files > 0 {
                match imp::empty_recycle_bin() {
                    Ok(()) => add(&mut report.freed, before),
                    Err(error) => failed(report, "Recycle Bin", error),
                }
            }
        }
        CleanupItem::RecentFiles => {
            run_files(item, rules, report);
            if let Err(error) = imp::clear_run_lists() {
                failed(report, "Run", error);
            }
        }
        CleanupItem::ActivityHistory => {
            let mut stopped = crate::services::Stopped::default();
            for name in crate::services::running_user_instances(ACTIVITY_SERVICE) {
                if let Err(error) = stopped.stop(&name) {
                    failed(report, &name, error);
                }
            }
            run_files(item, rules, report);
            for error in stopped.start_again() {
                failed(report, "CDPUserSvc", error);
            }
        }
        CleanupItem::UpdateCache => {
            if imp::update_installing() {
                failed(
                    report,
                    "Windows Update",
                    "an update is being installed".into(),
                );
                return;
            }
            let mut stopped = crate::services::Stopped::default();
            let mut ready = true;
            for name in UPDATE_SERVICES {
                if let Err(error) = stopped.stop(name) {
                    failed(report, name, error);
                    ready = false;
                    break;
                }
            }
            if ready {
                run_files(item, rules, report);
            }
            // Started again in the opposite order, and only those that ran.
            for error in stopped.start_again() {
                failed(report, "Windows Update", error);
            }
        }
        CleanupItem::DeliveryCache => {
            let before = delivery_cache_size().unwrap_or_default();
            match powershell("Delete-DeliveryOptimizationCache -Force") {
                Ok(_) => {
                    let after = delivery_cache_size().unwrap_or_default();
                    add(
                        &mut report.freed,
                        Tally {
                            files: before.files.saturating_sub(after.files),
                            bytes: before.bytes.saturating_sub(after.bytes),
                        },
                    );
                }
                Err(error) => failed(report, "Delivery Optimization", error),
            }
        }
        CleanupItem::DnsCache => {
            let ipconfig = crate::processes::windows_dir().join(r"System32\ipconfig.exe");
            if let Err(error) = quiet_run(&ipconfig, None, &["/flushdns"]) {
                failed(report, "ipconfig /flushdns", error);
            }
        }
        _ => run_files(item, rules, report),
    }
}

fn run_files(item: CleanupItem, rules: &CleanupRules, report: &mut CleanupReport) {
    for root in roots(item) {
        run_in(item, &root, rules, report);
    }
}

fn run_in(item: CleanupItem, root: &Path, rules: &CleanupRules, report: &mut CleanupReport) {
    let Some(inside) = imp::final_path(root) else {
        return;
    };
    // With the administrator the folder must be where Windows says it is:
    // a junction higher up would lead the cleanup elsewhere.
    if item.needs_admin() && !same_folder(&inside, root) {
        failed(
            report,
            &root.display().to_string(),
            "the folder is a link".into(),
        );
        return;
    }
    let guard = Guard::new(item, root, rules);
    let mut stayed: Vec<(PathBuf, u64)> = Vec::new();
    walk(
        item,
        root,
        &guard,
        &mut |path, meta| match imp::remove_inside(path, &inside) {
            Ok(()) => report.freed.add(meta.len()),
            Err(error) if is_gone(&error) => {}
            Err(_) => stayed.push((path.to_path_buf(), meta.len())),
        },
    );
    if !stayed.is_empty() {
        std::thread::sleep(AGAIN_AFTER);
    }
    let mut lookups = 0;
    for (path, bytes) in stayed {
        match imp::remove_inside(&path, &inside) {
            Ok(()) => report.freed.add(bytes),
            Err(error) if is_gone(&error) => {}
            Err(error) => report.skipped.push(Skipped {
                item: item.key().to_string(),
                path: path.display().to_string(),
                bytes,
                reason: reason_of(&error, &path, &mut lookups),
            }),
        }
    }
    if matches!(shape(item), Shape::Tree) && rules.only.is_empty() {
        remove_empty_folders(root, &inside, &guard);
    }
}

/// Its program deleted the file before the cleanup got to it: nothing stayed.
fn is_gone(error: &std::io::Error) -> bool {
    const FILE_NOT_FOUND: i32 = 2;
    const PATH_NOT_FOUND: i32 = 3;
    const DELETE_PENDING: i32 = 303;
    matches!(
        error.raw_os_error(),
        Some(FILE_NOT_FOUND | PATH_NOT_FOUND | DELETE_PENDING)
    )
}

/// Whether a `final_path` names `root` itself.
fn same_folder(inside: &str, root: &Path) -> bool {
    let real = inside.strip_prefix(r"\\?\").unwrap_or(inside);
    let mut wanted = root.display().to_string().to_lowercase();
    if !wanted.ends_with('\\') {
        wanted.push('\\');
    }
    real == wanted
}

fn add(tally: &mut Tally, more: Tally) {
    tally.files += more.files;
    tally.bytes += more.bytes;
}

/// A step that is not a file went wrong: it is listed with what failed.
fn failed(report: &mut CleanupReport, what: &str, message: String) {
    report.skipped.push(Skipped {
        item: String::new(),
        path: what.to_string(),
        bytes: 0,
        reason: SkipReason::Other { message },
    });
}

/// Waits until the process `pid` has ended (at most a minute), so its files
/// are closed before the cleanup starts.
pub fn wait_for_exit(pid: u32) {
    #[cfg(windows)]
    imp::wait_for_exit(pid);
    #[cfg(not(windows))]
    let _ = pid;
}

/// Which files of a folder belong to the item.
#[derive(Clone, Copy)]
enum Shape {
    /// Every file, in every folder below.
    Tree,
    /// Only the files right in the folder whose name passes the test.
    Files(fn(&str) -> bool),
}

fn shape(item: CleanupItem) -> Shape {
    match item {
        CleanupItem::Thumbnails => Shape::Files(is_thumbnail_cache),
        CleanupItem::RecentFiles => Shape::Files(is_shortcut),
        CleanupItem::ActivityHistory => Shape::Files(is_activity_file),
        _ => Shape::Tree,
    }
}

/// The item's folders that exist now.
fn roots(item: CleanupItem) -> Vec<PathBuf> {
    let local = || known(Folder::LocalAppData);
    let windows = || known(Folder::Windows);
    let wer = |base: Option<PathBuf>| -> Vec<PathBuf> {
        base.map(|base| {
            ["ReportArchive", "ReportQueue", "Temp"]
                .iter()
                .map(|name| base.join(r"Microsoft\Windows\WER").join(name))
                .collect()
        })
        .unwrap_or_default()
    };
    let found: Vec<PathBuf> = match item {
        CleanupItem::UserTemp => {
            let temp = std::env::temp_dir();
            if is_temp_folder(&temp) {
                vec![temp]
            } else {
                Vec::new()
            }
        }
        CleanupItem::Thumbnails => local()
            .map(|dir| dir.join(r"Microsoft\Windows\Explorer"))
            .into_iter()
            .collect(),
        CleanupItem::RecentFiles => known(Folder::Recent).into_iter().collect(),
        // One folder per account signed in to Windows on this PC.
        CleanupItem::ActivityHistory => local()
            .and_then(|dir| std::fs::read_dir(dir.join("ConnectedDevicesPlatform")).ok())
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|entry| entry.metadata().is_ok_and(|m| m.is_dir() && !is_link(&m)))
                    .map(|entry| entry.path())
                    .collect()
            })
            .unwrap_or_default(),
        CleanupItem::UserErrorReports => wer(local()),
        CleanupItem::ShaderCache => local()
            .map(|dir| {
                [
                    "D3DSCache",
                    r"NVIDIA\DXCache",
                    r"NVIDIA\GLCache",
                    r"AMD\DxCache",
                    r"AMD\GLCache",
                ]
                .iter()
                .map(|name| dir.join(name))
                .collect()
            })
            .unwrap_or_default(),
        CleanupItem::WindowsTemp => windows().map(|dir| dir.join("Temp")).into_iter().collect(),
        CleanupItem::UpdateCache => windows()
            .map(|dir| dir.join(r"SoftwareDistribution\Download"))
            .into_iter()
            .collect(),
        CleanupItem::ErrorReports => wer(known(Folder::ProgramData)),
        CleanupItem::RecycleBin | CleanupItem::DeliveryCache | CleanupItem::DnsCache => Vec::new(),
    };
    found
        .into_iter()
        .filter(|root| std::fs::symlink_metadata(root).is_ok_and(|m| m.is_dir() && !is_link(&m)))
        .collect()
}

/// A TEMP variable pointed at the wrong place (the drive, the profile...)
/// must never be emptied: the folder has to be, or be inside, a "Temp" or
/// "Tmp" folder, at least two levels below the drive.
fn is_temp_folder(path: &Path) -> bool {
    let names: Vec<String> = path
        .components()
        .filter_map(|part| match part {
            std::path::Component::Normal(name) => Some(name.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .collect();
    names.len() >= 2 && names.iter().any(|name| name == "temp" || name == "tmp")
}

fn is_thumbnail_cache(name: &str) -> bool {
    let name = name.to_lowercase();
    name.starts_with("thumbcache_") && name.ends_with(".db")
}

/// The Recent folder's shortcuts; its subfolders (jump lists, with the
/// pinned items) are never entered.
fn is_shortcut(name: &str) -> bool {
    name.to_lowercase().ends_with(".lnk")
}

fn is_activity_file(name: &str) -> bool {
    name.to_lowercase().starts_with("activitiescache.db")
}

/// The rules of a cleanup, ready for one of the item's folders.
struct Guard {
    root: PathBuf,
    /// The root as Windows names it: %TEMP% can hold short names (USERNA~1),
    /// which the folders picked by the user don't.
    real: String,
    keep: Vec<String>,
    /// Files made or changed after this stay.
    since: Option<std::time::SystemTime>,
    /// When not empty, the only files that go, in lower case.
    only: std::collections::HashSet<String>,
}

impl Guard {
    fn new(item: CleanupItem, root: &Path, rules: &CleanupRules) -> Self {
        let real = |path: &Path| {
            imp::final_path(path).unwrap_or_else(|| path.to_string_lossy().into_owned())
        };
        let temporary = matches!(item, CleanupItem::UserTemp | CleanupItem::WindowsTemp);
        Self {
            root: root.to_path_buf(),
            real: real(root),
            keep: rules
                .keep
                .iter()
                .map(|path| real(Path::new(path)))
                .collect(),
            since: (rules.spare_recent && temporary)
                .then(|| std::time::SystemTime::now().checked_sub(RECENT))
                .flatten(),
            only: rules.only.iter().map(|path| path.to_lowercase()).collect(),
        }
    }

    /// Whether `file` is among those to delete.
    fn wants(&self, file: &Path) -> bool {
        self.only.is_empty()
            || self
                .only
                .contains(&file.display().to_string().to_lowercase())
    }

    /// Whether `folder` (the root or one below it) is on the user's list.
    fn keeps(&self, folder: &Path) -> bool {
        if self.keep.is_empty() {
            return false;
        }
        let below = folder.strip_prefix(&self.root).unwrap_or(folder);
        let folder = Path::new(&self.real).join(below);
        let folder = folder.to_string_lossy();
        self.keep.iter().any(|kept| is_inside(&folder, kept))
    }

    /// Whether it is too recent. An unpacked file keeps the date it had in the
    /// package: when it was made here counts too.
    fn spares(&self, meta: &std::fs::Metadata) -> bool {
        self.since.is_some_and(|since| {
            [meta.created(), meta.modified()]
                .into_iter()
                .flatten()
                .any(|time| time > since)
        })
    }
}

/// Calls `each` for every file of the item under `root`, links and what the
/// rules keep left out.
fn walk(
    item: CleanupItem,
    root: &Path,
    guard: &Guard,
    each: &mut dyn FnMut(&Path, &std::fs::Metadata),
) {
    if guard.keeps(root) {
        return;
    }
    let shape = shape(item);
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            // On Windows a directory entry's metadata does not follow links.
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if is_link(&meta) {
                continue;
            }
            let path = entry.path();
            match shape {
                Shape::Files(wanted) => {
                    if meta.is_dir() || !wanted(&entry.file_name().to_string_lossy()) {
                        continue;
                    }
                }
                Shape::Tree => {
                    if meta.is_dir() {
                        if !guard.keeps(&path) {
                            folders.push(path);
                        }
                        continue;
                    }
                }
            }
            if guard.wants(&path) && !guard.spares(&meta) {
                each(&path, &meta);
            }
        }
    }
}

/// The folders the items live in, as Windows names them.
#[derive(Clone, Copy)]
enum Folder {
    Windows,
    ProgramData,
    LocalAppData,
    Recent,
}

fn known(folder: Folder) -> Option<PathBuf> {
    imp::known(folder)
}

/// Delivery Optimization's cache as its own counter reports it.
fn delivery_cache_size() -> Result<Tally, String> {
    let text =
        powershell("$s = Get-DeliveryOptimizationPerfSnap; \"$($s.Files) $($s.CacheSizeBytes)\"")?;
    let mut numbers = text.split_whitespace().map(|n| n.parse::<u64>());
    match (numbers.next(), numbers.next()) {
        (Some(Ok(files)), Some(Ok(bytes))) => Ok(Tally { files, bytes }),
        _ => Err(format!("unexpected answer: {}", text.trim())),
    }
}

/// Runs one line of Windows PowerShell (the copy in System32) and returns
/// what it wrote.
pub(crate) fn powershell(line: &str) -> Result<String, String> {
    let folder = crate::processes::windows_dir().join(r"System32\WindowsPowerShell\v1.0");
    // Only Windows' own modules: one the user's account could plant must
    // never load with the administrator.
    let modules = folder.join("Modules");
    quiet_run(
        &folder.join("powershell.exe"),
        Some(&modules),
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            line,
        ],
    )
}

/// Runs a program of Windows for at most `RUN_WITHIN`; see `run_to_end`.
fn quiet_run(exe: &Path, modules: Option<&Path>, args: &[&str]) -> Result<String, String> {
    run_to_end(exe, modules, args, RUN_WITHIN)
}

/// Runs a program of Windows without a console window; an exit code other
/// than 0 is an error with what it wrote.
pub(crate) fn run_to_end(
    exe: &Path,
    modules: Option<&Path>,
    args: &[&str],
    within: std::time::Duration,
) -> Result<String, String> {
    let (code, text, error) = run_quietly(exe, modules, args, within)?;
    if code == 0 {
        return Ok(text);
    }
    let detail = if error.trim().is_empty() {
        text.trim()
    } else {
        error.trim()
    };
    Err(detail.lines().next().unwrap_or("failed").to_string())
}

/// Runs a program of Windows without a console window: its exit code, what it
/// wrote and what it wrote as an error.
pub(crate) fn run_quietly(
    exe: &Path,
    modules: Option<&Path>,
    args: &[&str],
    within: std::time::Duration,
) -> Result<(i32, String, String), String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut command = std::process::Command::new(exe);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(modules) = modules {
        // Windows PowerShell with the administrator: nothing the user's
        // account set may make .NET load code into it.
        crate::leftovers::without_dotnet_hooks(&mut command).env("PSModulePath", modules);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    // Read on threads, so a full pipe never blocks the program.
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut text);
            }
            text
        })
    };
    let out = read(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let err = read(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let since = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if since.elapsed() < within => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("no answer within {} s", within.as_secs()));
            }
            Err(error) => return Err(error.to_string()),
        }
    };
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
    Ok((
        status.code().unwrap_or(-1),
        text(out.join().unwrap_or_default()),
        text(err.join().unwrap_or_default()),
    ))
}

/// Removes every folder under `root` that is empty, deepest first; the root
/// itself stays. Links are never entered.
fn remove_empty_folders(root: &Path, inside: &str, guard: &Guard) {
    let mut all = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(folder) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata()
                && meta.is_dir()
                && !is_link(&meta)
                && !guard.keeps(&entry.path())
            {
                stack.push(entry.path());
                if !guard.spares(&meta) {
                    all.push(entry.path());
                }
            }
        }
    }
    all.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for folder in all {
        // Like the files: through a handle, only inside the item's folder.
        let _ = imp::remove_inside(&folder, inside);
    }
}

fn is_link(meta: &std::fs::Metadata) -> bool {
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

/// Whether the file could be deleted now: it opens for deletion, so no
/// program holds it without sharing deletion.
fn can_delete(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const DELETE: u32 = 0x0001_0000;
        const SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        std::fs::OpenOptions::new()
            .access_mode(DELETE)
            .share_mode(SHARE_ALL)
            .custom_flags(OPEN_REPARSE_POINT)
            .open(path)
            .is_ok()
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

/// Why a file could not go. Sharing and lock violations mean another program
/// has it open: Windows is asked which one, for the first files.
fn reason_of(error: &std::io::Error, path: &Path, lookups: &mut usize) -> SkipReason {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    const LOCK_VIOLATION: i32 = 33;
    let mut ask = || {
        if *lookups < HOLDER_LOOKUPS {
            *lookups += 1;
            holders(path)
        } else {
            Vec::new()
        }
    };
    match error.raw_os_error() {
        Some(SHARING_VIOLATION | LOCK_VIOLATION) => SkipReason::InUse { by: ask() },
        // A file another program is deleting or holds may also say "denied".
        Some(ACCESS_DENIED) => {
            let by = ask();
            if by.is_empty() {
                SkipReason::Denied
            } else {
                SkipReason::InUse { by }
            }
        }
        _ => SkipReason::Other {
            message: error.to_string(),
        },
    }
}

/// The names of the programs that hold `path` open, as Restart Manager gives
/// them (empty when Windows cannot tell).
pub fn holders(path: &Path) -> Vec<String> {
    #[cfg(windows)]
    {
        imp::holders(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Vec::new()
    }
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use crate::com::Com;
    use windows::Win32::Foundation::{CloseHandle, ERROR_MORE_DATA, WAIT_EVENT};
    use windows::Win32::System::RestartManager::{
        CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
        RmStartSession,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    pub fn wait_for_exit(pid: u32) {
        // SAFETY: the handle is checked, waited on and closed here.
        unsafe {
            if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                let _: WAIT_EVENT = WaitForSingleObject(process, 60_000);
                let _ = CloseHandle(process);
            }
        }
    }

    pub fn holders(path: &Path) -> Vec<String> {
        let mut session = 0u32;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        // Restart Manager names the programs through the shell: without COM
        // held here, another thread ending its own unloads the shell's DLLs
        // while they are at work, and the program crashes.
        let _com = Com::start();
        // SAFETY: the buffers live until the calls return; the session ends here.
        unsafe {
            if RmStartSession(&mut session, None, PWSTR(key.as_mut_ptr())).is_err() {
                return Vec::new();
            }
            let file = HSTRING::from(path.as_os_str());
            let files = [PCWSTR(file.as_ptr())];
            let mut names = Vec::new();
            if RmRegisterResources(session, Some(&files), None, None).is_ok() {
                let mut needed = 0u32;
                let mut count = 0u32;
                let mut reasons = 0u32;
                let first = RmGetList(session, &mut needed, &mut count, None, &mut reasons);
                if (first.is_ok() || first == ERROR_MORE_DATA) && needed > 0 {
                    let mut list = vec![RM_PROCESS_INFO::default(); needed as usize];
                    count = needed;
                    if RmGetList(
                        session,
                        &mut needed,
                        &mut count,
                        Some(list.as_mut_ptr()),
                        &mut reasons,
                    )
                    .is_ok()
                    {
                        for info in list.iter().take(count as usize) {
                            let end = info.strAppName.iter().position(|c| *c == 0).unwrap_or(0);
                            let name = String::from_utf16_lossy(&info.strAppName[..end]);
                            if !name.is_empty() && !names.contains(&name) {
                                names.push(name);
                            }
                        }
                    }
                }
            }
            let _ = RmEndSession(session);
            names
        }
    }

    // ---------------------------------------------------------- the 0.2 items

    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::PathBuf;

    use afla_core::cleanup::Tally;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        FILE_DISPOSITION_FLAG_DELETE, FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
        FILE_DISPOSITION_FLAG_POSIX_SEMANTICS, FILE_DISPOSITION_INFO_EX,
        FILE_DISPOSITION_INFO_EX_FLAGS, FILE_NAME_NORMALIZED, FileDispositionInfoEx,
        GETFINALPATHNAMEBYHANDLE_FLAGS, GetDriveTypeW, GetFinalPathNameByHandleW,
        GetLogicalDriveStringsW, SetFileInformationByHandle, VOLUME_NAME_DOS,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_ALL_ACCESS, RegCloseKey, RegDeleteTreeW, RegOpenKeyExW,
    };
    use windows::Win32::System::UpdateAgent::{IUpdateInstaller, UpdateInstaller};
    use windows::Win32::UI::Shell::{
        FOLDERID_LocalAppData, FOLDERID_ProgramData, FOLDERID_Recent, FOLDERID_Windows,
        KNOWN_FOLDER_FLAG, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
        SHEmptyRecycleBinW, SHGetKnownFolderPath, SHQUERYRBINFO, SHQueryRecycleBinW,
    };

    use super::Folder;

    const DELETE: u32 = 0x0001_0000;
    const READ_ATTRIBUTES: u32 = 0x80;
    const SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;

    pub fn known(folder: Folder) -> Option<PathBuf> {
        let id = match folder {
            Folder::Windows => &FOLDERID_Windows,
            Folder::ProgramData => &FOLDERID_ProgramData,
            Folder::LocalAppData => &FOLDERID_LocalAppData,
            Folder::Recent => &FOLDERID_Recent,
        };
        // SAFETY: the returned string is read, then freed with CoTaskMemFree as
        // the documentation asks.
        unsafe {
            let path = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
            let text = path.to_string().ok();
            CoTaskMemFree(Some(path.0 as *const _));
            text.map(PathBuf::from)
        }
    }

    /// Opens the file or folder itself, never what a link points to.
    fn open_no_follow(path: &Path, access: u32) -> std::io::Result<std::fs::File> {
        std::fs::OpenOptions::new()
            .access_mode(access)
            .share_mode(SHARE_ALL)
            .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS)
            .open(path)
    }

    /// Where the handle really is, as Windows resolves it, in lower case.
    fn final_of(file: &std::fs::File) -> std::io::Result<String> {
        let handle = HANDLE(file.as_raw_handle());
        let mut buffer = vec![0u16; 512];
        loop {
            // SAFETY: the buffer lives until the call returns.
            let len = unsafe {
                GetFinalPathNameByHandleW(
                    handle,
                    &mut buffer,
                    GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0),
                )
            } as usize;
            if len == 0 {
                return Err(std::io::Error::last_os_error());
            }
            if len < buffer.len() {
                return Ok(String::from_utf16_lossy(&buffer[..len]).to_lowercase());
            }
            buffer.resize(len + 1, 0);
        }
    }

    /// The item folder's real path, ending with a backslash.
    pub fn final_path(root: &Path) -> Option<String> {
        let folder = open_no_follow(root, READ_ATTRIBUTES).ok()?;
        let mut path = final_of(&folder).ok()?;
        if !path.ends_with('\\') {
            path.push('\\');
        }
        Some(path)
    }

    /// Deletes the file through a handle that did not follow links, and only
    /// if that handle is inside `inside` (a `final_path`). A read-only file
    /// goes too.
    pub fn remove_inside(path: &Path, inside: &str) -> std::io::Result<()> {
        let file = open_no_follow(path, DELETE | READ_ATTRIBUTES)?;
        if !final_of(&file)?.starts_with(inside) {
            return Err(std::io::Error::from_raw_os_error(5));
        }
        let handle = HANDLE(file.as_raw_handle());
        let set = |flags| {
            let info = FILE_DISPOSITION_INFO_EX { Flags: flags };
            // SAFETY: the structure lives until the call returns, with its size.
            unsafe {
                SetFileInformationByHandle(
                    handle,
                    FileDispositionInfoEx,
                    std::ptr::from_ref(&info).cast(),
                    size_of::<FILE_DISPOSITION_INFO_EX>() as u32,
                )
            }
        };
        let gone =
            FILE_DISPOSITION_FLAG_DELETE.0 | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0;
        // Removed from the folder at once on NTFS; elsewhere when the handle closes.
        set(FILE_DISPOSITION_INFO_EX_FLAGS(
            gone | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0,
        ))
        .or_else(|_| set(FILE_DISPOSITION_INFO_EX_FLAGS(gone)))
        .map_err(|error| std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF))
    }

    /// The Recycle Bins of the fixed and removable drives.
    pub fn recycle_bin() -> Tally {
        let mut tally = Tally::default();
        let mut drives = [0u16; 512];
        // SAFETY: the buffer lives until the call returns.
        let len = unsafe { GetLogicalDriveStringsW(Some(&mut drives)) } as usize;
        for drive in drives[..len.min(drives.len())]
            .split(|c| *c == 0)
            .filter(|drive| !drive.is_empty())
        {
            let root: Vec<u16> = drive.iter().copied().chain([0]).collect();
            let root = windows::core::PCWSTR(root.as_ptr());
            // SAFETY: `root` is a terminated string that lives until the calls return.
            let kind = unsafe { GetDriveTypeW(root) };
            if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
                continue;
            }
            let mut info = SHQUERYRBINFO {
                cbSize: size_of::<SHQUERYRBINFO>() as u32,
                i64Size: 0,
                i64NumItems: 0,
            };
            // SAFETY: as above; `info` has its size set.
            if unsafe { SHQueryRecycleBinW(root, &mut info) }.is_ok() {
                tally.files += info.i64NumItems.max(0) as u64;
                tally.bytes += info.i64Size.max(0) as u64;
            }
        }
        tally
    }

    pub fn empty_recycle_bin() -> Result<(), String> {
        // SAFETY: no window, every drive.
        unsafe {
            SHEmptyRecycleBinW(
                None,
                windows::core::PCWSTR::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        }
        .map_err(|error| error.message().to_string())
    }

    /// Empties the lists of Run (Win+R) and of Explorer's address bar; the
    /// keys themselves stay.
    pub fn clear_run_lists() -> Result<(), String> {
        for path in [
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths",
        ] {
            let mut key = HKEY::default();
            // SAFETY: the key is closed below.
            let opened = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    &windows::core::HSTRING::from(path),
                    None,
                    KEY_ALL_ACCESS,
                    &mut key,
                )
            };
            if opened.is_err() {
                continue;
            }
            // SAFETY: the key is open; no subkey name, so the key itself stays.
            let cleared = unsafe { RegDeleteTreeW(key, windows::core::PCWSTR::null()) };
            // SAFETY: opened above.
            unsafe {
                let _ = RegCloseKey(key);
            }
            if cleared.is_err() {
                return Err(format!("{path}: {}", cleared.to_hresult().message()));
            }
        }
        Ok(())
    }

    /// Windows Update says it is installing or removing an update now.
    pub fn update_installing() -> bool {
        let _com = Com::start();
        // SAFETY: COM is on, and the object is released when it goes out of scope.
        unsafe {
            CoCreateInstance::<_, IUpdateInstaller>(&UpdateInstaller, None, CLSCTX_ALL)
                .and_then(|installer| installer.IsBusy())
                .is_ok_and(|busy| busy.as_bool())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::{Path, PathBuf};

    use afla_core::cleanup::Tally;

    use super::Folder;

    pub fn known(_: Folder) -> Option<PathBuf> {
        None
    }
    pub fn final_path(_: &Path) -> Option<String> {
        None
    }
    pub fn remove_inside(_: &Path, _: &str) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
    pub fn recycle_bin() -> Tally {
        Tally::default()
    }
    pub fn empty_recycle_bin() -> Result<(), String> {
        Ok(())
    }
    pub fn clear_run_lists() -> Result<(), String> {
        Ok(())
    }
    pub fn update_installing() -> bool {
        false
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use afla_core::cleanup::Tally;
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn only_the_services_a_cleanup_stops_are_started_again() {
        assert!(stops_service("wuauserv"));
        assert!(stops_service("bits"));
        assert!(stops_service("CDPUserSvc_1a2b3"));
        assert!(!stops_service("CDPUserSvc_"));
        assert!(!stops_service("CDPUserSvc_x y"));
        assert!(!stops_service("Spooler"));
    }

    fn write(path: &Path, bytes: usize) {
        std::fs::write(path, vec![b'x'; bytes]).unwrap();
    }

    fn scan_in(item: CleanupItem, root: &Path) -> Sweep {
        let mut sweep = Sweep::default();
        let guard = Guard::new(item, root, &CleanupRules::default());
        walk(item, root, &guard, &mut |path, meta| {
            if can_delete(path) {
                sweep.free.add(meta.len());
            } else {
                sweep.held.add(meta.len());
            }
        });
        sweep
    }

    #[test]
    fn temp_goes_entirely_and_what_stays_has_its_reason() {
        let base = std::env::temp_dir().join(format!("afla-cleanup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("root");
        let outside = base.join("outside");
        std::fs::create_dir_all(root.join(r"sub\deeper")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        for (name, bytes) in [
            ("a.txt", 100),
            (r"sub\b.txt", 50),
            (r"sub\deeper\new.txt", 7),
            ("ro.txt", 20),
            ("locked.txt", 30),
        ] {
            write(&root.join(name), bytes);
        }
        let mut permissions = std::fs::metadata(root.join("ro.txt"))
            .unwrap()
            .permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(root.join("ro.txt"), permissions).unwrap();
        write(&outside.join("keep.txt"), 9);
        let junction = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(root.join("link"))
            .arg(&outside)
            .output()
            .unwrap();
        assert!(junction.status.success(), "mklink /J failed");
        let held = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(root.join("locked.txt"))
            .unwrap();

        let estimate = scan_in(CleanupItem::UserTemp, &root);
        assert_eq!(
            estimate.free,
            Tally {
                files: 4,
                bytes: 177
            }
        );
        assert_eq!(
            estimate.held,
            Tally {
                files: 1,
                bytes: 30
            }
        );
        let mut report = CleanupReport::default();
        run_in(
            CleanupItem::UserTemp,
            &root,
            &CleanupRules::default(),
            &mut report,
        );
        assert_eq!(report.freed, estimate.free);
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0].path.ends_with("locked.txt"));
        assert!(
            matches!(report.skipped[0].reason, SkipReason::InUse { .. }),
            "{:?}",
            report.skipped[0].reason
        );

        assert!(
            !root.join("sub").exists(),
            "emptied folders go, even new ones"
        );
        assert!(root.join("locked.txt").exists(), "files in use stay");
        assert!(
            outside.join("keep.txt").exists(),
            "a junction is never followed"
        );
        assert!(root.is_dir(), "the root itself stays");

        drop(held);
        let _ = std::process::Command::new("cmd")
            .args(["/c", "rmdir"])
            .arg(root.join("link"))
            .output();
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn kept_folders_and_recent_files_stay() {
        let root = std::env::temp_dir().join(format!("afla-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for folder in ["Keep\\inside", "Keep2", "empty"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        for name in ["Keep\\inside\\a.txt", "Keep2\\b.txt", "c.txt"] {
            write(&root.join(name), 10);
        }
        // The user's list has the long name in another case; %TEMP% may not.
        let long = imp::final_path(&root).unwrap();
        let mut rules = CleanupRules {
            keep: vec![format!(r"{}KEEP", long.trim_start_matches(r"\\?\"))],
            spare_recent: true,
            ..Default::default()
        };
        // Everything was made just now: a cleanup by itself takes nothing.
        let mut report = CleanupReport::default();
        run_in(CleanupItem::UserTemp, &root, &rules, &mut report);
        assert_eq!(report, CleanupReport::default());
        assert!(root.join("empty").exists());
        // By hand the age doesn't count, the list does.
        rules.spare_recent = false;
        run_in(CleanupItem::UserTemp, &root, &rules, &mut report);
        assert_eq!(report.freed.files, 2);
        assert!(root.join(r"Keep\inside\a.txt").exists());
        assert!(!root.join("Keep2").exists() && !root.join("empty").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_file_held_for_a_moment_goes_and_one_already_gone_is_not_listed() {
        let root = std::env::temp_dir().join(format!("afla-moment-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        write(&root.join("brief.txt"), 10);
        write(&root.join("vanishes.txt"), 10);
        let brief = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(root.join("brief.txt"))
            .unwrap();
        // Deleted when its program closes it, as browsers' temporary files.
        let vanishes = OpenOptions::new()
            .read(true)
            .access_mode(0x8000_0000 | 0x0001_0000)
            .share_mode(0)
            .custom_flags(0x0400_0000)
            .open(root.join("vanishes.txt"))
            .unwrap();
        let releases = std::thread::spawn(move || {
            std::thread::sleep(AGAIN_AFTER / 2);
            drop((brief, vanishes));
        });
        let mut report = CleanupReport::default();
        run_in(
            CleanupItem::UserTemp,
            &root,
            &CleanupRules::default(),
            &mut report,
        );
        releases.join().unwrap();
        assert_eq!(report.freed.files, 1);
        assert_eq!(report.skipped, Vec::new());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn at_the_next_start_only_the_files_left_go() {
        let root = std::env::temp_dir().join(format!("afla-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("installer")).unwrap();
        write(&root.join("left.log"), 10);
        write(&root.join(r"installer\resume.exe"), 10);
        let outside = root.with_extension("outside");
        write(&outside, 10);
        let rules = CleanupRules {
            only: vec![
                root.join("LEFT.log").display().to_string(),
                outside.display().to_string(),
            ],
            ..Default::default()
        };
        let mut report = CleanupReport::default();
        run_in(CleanupItem::UserTemp, &root, &rules, &mut report);
        assert_eq!(report.freed.files, 1);
        assert!(!root.join("left.log").exists());
        assert!(root.join(r"installer\resume.exe").exists());
        assert!(outside.exists(), "the list never leads elsewhere");
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_file(&outside).unwrap();
    }

    #[test]
    fn a_file_held_by_this_process_names_it() {
        let path = std::env::temp_dir().join(format!("afla-holder-{}.txt", std::process::id()));
        write(&path, 3);
        let held = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        let names = holders(&path);
        assert!(!names.is_empty(), "Restart Manager named no program");
        drop(held);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn thumbnails_touch_only_thumbcache_files() {
        let root = std::env::temp_dir().join(format!("afla-thumbs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        write(&root.join("thumbcache_256.db"), 40);
        write(&root.join("iconcache_16.db"), 11);
        let mut report = CleanupReport::default();
        run_in(
            CleanupItem::Thumbnails,
            &root,
            &CleanupRules::default(),
            &mut report,
        );
        assert_eq!(
            report.freed,
            Tally {
                files: 1,
                bytes: 40
            }
        );
        assert!(root.join("iconcache_16.db").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn only_temp_folders_are_accepted() {
        assert!(is_temp_folder(Path::new(r"C:\Users\x\AppData\Local\Temp")));
        assert!(is_temp_folder(Path::new(
            r"C:\Users\x\AppData\Local\Temp\2"
        )));
        assert!(!is_temp_folder(Path::new(r"C:\")));
        assert!(!is_temp_folder(Path::new(r"C:\Temp")));
        assert!(!is_temp_folder(Path::new(r"C:\Users\x")));
        assert!(!is_temp_folder(Path::new(r"C:\Windows")));
    }

    #[test]
    fn a_file_outside_the_item_folder_is_never_deleted() {
        let base = std::env::temp_dir().join(format!("afla-inside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("root");
        let outside = base.join("outside");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        write(&outside.join("keep.txt"), 5);
        let inside = imp::final_path(&root).unwrap();
        // What a folder swapped for a junction would lead to.
        let error = imp::remove_inside(&outside.join("keep.txt"), &inside).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(5));
        assert!(outside.join("keep.txt").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn recent_touches_only_its_own_shortcuts() {
        let root = std::env::temp_dir().join(format!("afla-recent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("AutomaticDestinations")).unwrap();
        write(&root.join("report.docx.lnk"), 8);
        write(&root.join("desktop.ini"), 3);
        write(
            &root.join(r"AutomaticDestinations\pins.automaticDestinations-ms"),
            4,
        );
        let mut report = CleanupReport::default();
        run_in(
            CleanupItem::RecentFiles,
            &root,
            &CleanupRules::default(),
            &mut report,
        );
        assert_eq!(report.freed, Tally { files: 1, bytes: 8 });
        assert!(root.join("desktop.ini").exists());
        assert!(
            root.join(r"AutomaticDestinations\pins.automaticDestinations-ms")
                .exists(),
            "jump lists and pinned items stay"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_folder_reached_through_a_link_is_not_the_item_folder() {
        assert!(same_folder(
            r"\\?\c:\windows\temp\",
            Path::new(r"C:\Windows\Temp")
        ));
        assert!(!same_folder(
            r"\\?\c:\windows\system32\",
            Path::new(r"C:\Windows\Temp")
        ));
        assert!(!same_folder(
            r"\\?\c:\windows\temp2\",
            Path::new(r"C:\Windows\Temp")
        ));
    }
}
