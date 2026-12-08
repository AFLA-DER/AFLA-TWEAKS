//! Cleanup without administrator (PRD §6.3): counts and deletes the files of
//! each item. Only two folders are ever touched: the user's temporary folder
//! (every file in it, the author's choice of 2/12/2026) and Explorer's folder
//! of thumbnail caches (there, only `thumbcache_*.db`). Links and junctions
//! are never followed nor deleted, and the two folders themselves always stay.
//!
//! The scan counts a file as "can go" only if it could be opened for deletion
//! right now. The run happens after the app has closed (`wait_for_exit`), and
//! every file it cannot delete is reported with the reason; for a file in use,
//! Windows' Restart Manager names the programs holding it.

use std::path::{Path, PathBuf};

use afla_core::cleanup::{CleanupItem, CleanupReport, SkipReason, Skipped, Sweep};

/// At most this many files in use get the names of the programs holding
/// them: each lookup asks Windows once.
const HOLDER_LOOKUPS: usize = 200;

/// What deleting the item would free now (nothing is deleted).
pub fn scan(item: CleanupItem) -> Sweep {
    let mut sweep = Sweep::default();
    if let Some(root) = root(item) {
        walk(item, &root, &mut |path, meta| {
            if can_delete(path) {
                sweep.free.add(meta.len());
            } else {
                sweep.held.add(meta.len());
            }
        });
    }
    sweep
}

/// Deletes the item's files and adds what went, and what stayed and why, to
/// `report`. Folders left empty go too.
pub fn run(item: CleanupItem, report: &mut CleanupReport) {
    if let Some(root) = root(item) {
        run_in(item, &root, report);
    }
}

fn run_in(item: CleanupItem, root: &Path, report: &mut CleanupReport) {
    let mut lookups = 0;
    walk(item, root, &mut |path, meta| match remove(path, meta) {
        Ok(()) => report.freed.add(meta.len()),
        Err(error) => {
            let reason = reason_of(&error, path, &mut lookups);
            report.skipped.push(Skipped {
                path: path.display().to_string(),
                bytes: meta.len(),
                reason,
            });
        }
    });
    if item == CleanupItem::UserTemp {
        remove_empty_folders(root);
    }
}

/// Waits until the process `pid` has ended (at most a minute), so its files
/// are closed before the cleanup starts.
pub fn wait_for_exit(pid: u32) {
    #[cfg(windows)]
    imp::wait_for_exit(pid);
    #[cfg(not(windows))]
    let _ = pid;
}

/// The item's folder, or none when it is missing or not where it should be.
fn root(item: CleanupItem) -> Option<PathBuf> {
    let root = match item {
        CleanupItem::UserTemp => std::env::temp_dir(),
        CleanupItem::Thumbnails => {
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Explorer")
        }
    };
    let safe = match item {
        CleanupItem::UserTemp => is_temp_folder(&root),
        CleanupItem::Thumbnails => true,
    };
    (safe && root.is_dir()).then_some(root)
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

/// Calls `each` for every file of the item under `root`, links left out.
fn walk(item: CleanupItem, root: &Path, each: &mut dyn FnMut(&Path, &std::fs::Metadata)) {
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
            match item {
                CleanupItem::Thumbnails => {
                    if meta.is_dir() || !is_thumbnail_cache(&entry.file_name().to_string_lossy()) {
                        continue;
                    }
                }
                CleanupItem::UserTemp => {
                    if meta.is_dir() {
                        folders.push(path);
                        continue;
                    }
                }
            }
            each(&path, &meta);
        }
    }
}

/// Removes every folder under `root` that is empty, deepest first; the root
/// itself stays. Links are never entered.
fn remove_empty_folders(root: &Path) {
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
            {
                stack.push(entry.path());
                all.push(entry.path());
            }
        }
    }
    all.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for folder in all {
        let _ = std::fs::remove_dir(&folder);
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
        std::fs::OpenOptions::new()
            .access_mode(DELETE)
            .share_mode(SHARE_ALL)
            .open(path)
            .is_ok()
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

/// Deletes one file; a read-only one loses the flag first, and gets it back
/// if it could not go.
fn remove(path: &Path, meta: &std::fs::Metadata) -> std::io::Result<()> {
    let read_only = meta.permissions().readonly();
    if read_only {
        let mut permissions = meta.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions)?;
    }
    let result = std::fs::remove_file(path);
    if result.is_err() && read_only {
        let mut permissions = meta.permissions();
        permissions.set_readonly(true);
        let _ = std::fs::set_permissions(path, permissions);
    }
    result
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
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use afla_core::cleanup::Tally;
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;

    fn write(path: &Path, bytes: usize) {
        std::fs::write(path, vec![b'x'; bytes]).unwrap();
    }

    fn scan_in(item: CleanupItem, root: &Path) -> Sweep {
        let mut sweep = Sweep::default();
        walk(item, root, &mut |path, meta| {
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
        run_in(CleanupItem::UserTemp, &root, &mut report);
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
        run_in(CleanupItem::Thumbnails, &root, &mut report);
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
}
