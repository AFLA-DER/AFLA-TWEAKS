//! The protected copy (10/12/2026, the user's request): Pro mode without
//! Windows' "Yes" at every launch.
//!
//! The app lives in %LOCALAPPDATA%\Programs, where any program of the user can
//! write: an elevated task that started that file would let any program swap
//! it and get the administrator. So, with one "Yes", the app copies itself
//! into Program Files (only administrators write there) and registers a task
//! "with the highest privileges" that starts that copy as the resident, with
//! fixed arguments. The window starts the task instead of asking Windows.
//! After an update the copy no longer matches the window: the app asks once
//! more and copies the new version.
//!
//! What remains: any program running as this user can start the task and talk
//! to the resident. The resident only takes ids of the app's own catalog and
//! never a path, key or command from the message (TRD §5.2), and it hangs up
//! on any client that is not this same program, byte for byte.

use std::path::{Path, PathBuf};

/// The task's name in the Task Scheduler.
pub const TASK_NAME: &str = "AFLA TWEAKS Admin";
/// The argument the task starts the copy with: the resident, for the user
/// the task runs as.
pub const TASK_ARG: &str = "--resident-task";
/// The arguments of the elevated copy that sets the protected copy up or
/// removes it.
pub const INSTALL_ARG: &str = "--protected-install";
pub const REMOVE_ARG: &str = "--protected-remove";

/// The fixed part of the task resident's pipe name (a resident started by
/// the window gets a random one).
pub const TASK_TOKEN: &str = "7a5c0000000000000000000000000001";

/// Where the copy goes: %ProgramFiles%\AFLA TWEAKS\afla-tweaks.exe (the author's
/// choice, 10/12/2026). The old C# AFLA Tweaks used the same folder: the copy
/// only ever adds and removes its own file, and the folder goes only if empty.
pub fn copy_path() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles"))?;
    Some(
        PathBuf::from(base)
            .join("AFLA TWEAKS")
            .join("afla-tweaks.exe"),
    )
}

/// Whether this PC and this copy of the app can use it: an account that can
/// be administrator, the installed app (not a development build, unless `dev`
/// asks), and the Task Scheduler there.
pub fn possible(dev: bool) -> bool {
    let installed =
        std::env::current_exe().is_ok_and(|exe| crate::install::is_installed_copy(&exe));
    let scheduler = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .is_some_and(|root| root.join("System32").join("schtasks.exe").is_file());
    crate::resident::is_admin_account() && scheduler && copy_path().is_some() && (installed || dev)
}

/// Whether the copy in Program Files is this same program, byte for byte.
pub fn copy_matches() -> bool {
    let (Ok(own), Some(copy)) = (std::env::current_exe(), copy_path()) else {
        return false;
    };
    same_file(&own, &copy)
}

/// Whether two files have the same bytes.
pub fn same_file(a: &Path, b: &Path) -> bool {
    let size = |path: &Path| std::fs::metadata(path).map(|meta| meta.len()).ok();
    match (size(a), size(b)) {
        (Some(x), Some(y)) if x == y => {}
        _ => return false,
    }
    match (std::fs::read(a), std::fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Whether the task is registered.
pub fn task_exists() -> bool {
    crate::schedule::run(&["/Query", "/TN", TASK_NAME]).is_ok()
}

/// A development build is a console program, so the task would show its
/// console window for as long as the resident lives: the resident lets go of
/// it at once. A release build has no console.
pub fn detach_console() {
    #[cfg(all(windows, debug_assertions))]
    unsafe {
        let _ = windows::Win32::System::Console::FreeConsole();
    }
}

/// DLLs loaded later by name come only from System32, never from the app's
/// folder: an identical copy of the program put next to a planted DLL would
/// pass the byte-for-byte checks and run someone else's code. The imports
/// of the program itself are held to System32 by the linker
/// (`/DEPENDENTLOADFLAG:0x800`, build.rs). Called first thing in `main`.
pub fn harden_dll_search() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
        };
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

/// Starts the task (the resident, as administrator, without asking).
pub fn run_task() -> Result<(), String> {
    crate::schedule::run(&["/Run", "/TN", TASK_NAME])
}

/// The task: on demand only, as `sid`, with the highest privileges, never
/// stopped after 72 hours or on battery, one at a time.
fn task_xml(sid: &str, copy: &Path) -> String {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>AFLA TWEAKS: starts the app's administrator part without asking, for the Pro mode.</Description>
  </RegistrationInfo>
  <Principals>
    <Principal id="Author">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{command}</Command>
      <Arguments>{TASK_ARG}</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
        sid = escape(sid),
        command = escape(&copy.to_string_lossy()),
    )
}

/// The elevated part of turning it on: copies this program into Program Files
/// and registers the task for `sid`. Exit code 0 when done.
pub fn install(sid: &str) -> i32 {
    match try_install(sid) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Protected copy: {error}");
            1
        }
    }
}

/// A SID only: S-1-, then digits and dashes (it goes into the task's XML).
fn valid_sid(sid: &str) -> bool {
    sid.strip_prefix("S-1-").is_some_and(|rest| {
        !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit() || b == b'-')
    })
}

fn try_install(sid: &str) -> Result<(), String> {
    if !crate::resident::is_elevated() {
        return Err("not elevated".into());
    }
    if !valid_sid(sid) {
        return Err("bad SID".into());
    }
    let own = std::env::current_exe().map_err(|error| error.to_string())?;
    let copy = copy_path().ok_or("no Program Files")?;
    let folder = copy.parent().ok_or("no folder")?;
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    // Left by an earlier update or removal: gone when nothing runs it.
    let old = folder.join("afla-tweaks.old.exe");
    let _ = std::fs::remove_file(&old);
    // A resident of the old copy may still run: the file can't be replaced
    // while it does, so it is renamed away first.
    if copy.exists() && !same_file(&own, &copy) {
        let _ = std::fs::rename(&copy, &old);
        // Gone at once when no resident of it runs.
        let _ = std::fs::remove_file(&old);
    }
    if !copy.exists() {
        std::fs::copy(&own, &copy).map_err(|error| error.to_string())?;
    }
    if !same_file(&own, &copy) {
        return Err("the copy differs".into());
    }
    // The task's text is written where only administrators write, so nothing
    // can change it between here and the Task Scheduler reading it.
    let xml_path = folder.join("task.xml");
    let xml: Vec<u8> = std::iter::once(0xFEFFu16)
        .chain(task_xml(sid, &copy).encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    std::fs::write(&xml_path, xml).map_err(|error| error.to_string())?;
    let result = crate::schedule::run(&[
        "/Create",
        "/TN",
        TASK_NAME,
        "/XML",
        &xml_path.to_string_lossy(),
        "/F",
    ]);
    let _ = std::fs::remove_file(&xml_path);
    result
}

/// The elevated part of turning it off: removes the task and the copy.
/// Exit code 0 when both are gone.
pub fn remove() -> i32 {
    if !crate::resident::is_elevated() {
        return 1;
    }
    crate::schedule::delete_task(TASK_NAME);
    if let Some(copy) = copy_path()
        && let Some(folder) = copy.parent()
    {
        let old = folder.join("afla-tweaks.old.exe");
        let _ = std::fs::remove_file(&old);
        // A resident of the copy still running (it serves the open window
        // until it closes) holds the file: renamed away, and Windows deletes
        // it, then the folder, at the next restart.
        if std::fs::remove_file(&copy).is_err() {
            let _ = std::fs::rename(&copy, &old);
        }
        if old.exists() {
            delete_at_restart(&old);
            delete_at_restart(folder);
        }
        let _ = std::fs::remove_dir(folder);
    }
    let copy_gone = copy_path().is_none_or(|copy| !copy.exists());
    i32::from(task_exists() || !copy_gone)
}

/// Asks Windows to delete a file, or an empty folder, at the next restart
/// (only an administrator may).
fn delete_at_restart(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let _ = MoveFileExW(
                windows::core::PCWSTR(wide.as_ptr()),
                windows::core::PCWSTR::null(),
                MOVEFILE_DELAY_UNTIL_REBOOT,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = path;
}

/// Runs the elevated setup or removal (Windows asks the user) and waits for
/// it. Ok(true): done; Ok(false): the user said no. Blocks: never call it on
/// the window's thread.
pub fn run_elevated(install: bool, sid: &str) -> Result<bool, String> {
    let parameters = if install {
        format!("{INSTALL_ARG} {sid}")
    } else {
        REMOVE_ARG.to_string()
    };
    let process = match crate::resident::launch(&parameters, true) {
        Ok(process) => process,
        Err(crate::resident::StartError::Cancelled) => return Ok(false),
        Err(crate::resident::StartError::WrongUser) => return Err("another account".into()),
        Err(crate::resident::StartError::Failed(error)) => return Err(error),
    };
    let since = std::time::Instant::now();
    loop {
        if let Some(code) = process.exit_code() {
            return if code == 0 {
                Ok(true)
            } else {
                Err(format!("exit code {code}"))
            };
        }
        if since.elapsed() > std::time::Duration::from_secs(60) {
            return Err("no answer in 60 s".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_runs_the_copy_with_fixed_arguments() {
        let xml = task_xml(
            "S-1-5-21-1-2-3-1001",
            Path::new(r"C:\Program Files\AFLA TWEAKS\afla-tweaks.exe"),
        );
        assert!(xml.contains("<UserId>S-1-5-21-1-2-3-1001</UserId>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert!(xml.contains(r"<Command>C:\Program Files\AFLA TWEAKS\afla-tweaks.exe</Command>"));
        assert!(xml.contains("<Arguments>--resident-task</Arguments>"));
    }

    #[test]
    fn only_a_sid_goes_into_the_task() {
        assert!(valid_sid("S-1-5-21-1-2-3-1001"));
        assert!(!valid_sid("S-1-5-21\" & calc"));
        assert!(!valid_sid("S-1-5-21<x>"));
        assert!(!valid_sid("S-1-"));
        assert!(!valid_sid(""));
    }

    #[test]
    fn nothing_is_installed_without_the_administrator() {
        // Not elevated in tests: refused before the SID is even read.
        assert_eq!(install("S-1-5-21\" & calc"), 1);
    }

    #[test]
    fn files_are_compared_byte_for_byte() {
        let dir = std::env::temp_dir().join(format!("afla-same-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b, c) = (dir.join("a"), dir.join("b"), dir.join("c"));
        std::fs::write(&a, b"one").unwrap();
        std::fs::write(&b, b"one").unwrap();
        std::fs::write(&c, b"two").unwrap();
        assert!(same_file(&a, &b));
        assert!(!same_file(&a, &c));
        assert!(!same_file(&a, &dir.join("missing")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_task_token_is_a_valid_pipe_token() {
        assert_eq!(TASK_TOKEN.len(), 32);
        assert!(TASK_TOKEN.bytes().all(|b| b.is_ascii_hexdigit()));
    }
}
