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
pub const TASK_ARG: &str = afla_core::tray::RESIDENT_TASK_ARG;
/// The arguments of the elevated copy that sets the protected copy up or
/// removes it.
pub const INSTALL_ARG: &str = "--protected-install";
pub const REMOVE_ARG: &str = "--protected-remove";
/// With [`REMOVE_ARG`]: the emergency kit goes too.
pub const WITH_KIT_ARG: &str = "--with-kit";
/// With [`REMOVE_ARG`]: what runs the copy ends too. The app is leaving, and
/// its administrator part must not outlive it.
pub const END_ARG: &str = "--end-copy";
/// The exit code of [`remove`] when the kit could not be deleted.
const KIT_LEFT_EXIT: i32 = 2;

/// Where the copy goes: <Program Files>\AFLA TWEAKS\afla-tweaks.exe (the author's
/// choice, 10/12/2026). The old C# AFLA Tweaks used the same folder: the copy
/// only ever adds and removes its own file, and the folder goes only if empty.
/// Program Files comes from HKLM (64-bit view), never from the environment:
/// a variable the user set could point the elevated setup, and the checks of
/// the resident, at a folder the user writes.
pub fn copy_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        program_files_from(&imp::program_files_dir()?).map(|base| copy_in(&base))
    }
    #[cfg(not(windows))]
    None
}

/// Program Files as HKLM stores it, only when it is a plain absolute path
/// on a drive (`C:\Program Files`): nothing to expand, no network share.
#[cfg_attr(not(windows), allow(dead_code))]
fn program_files_from(value: &str) -> Option<PathBuf> {
    let value = value.trim_end_matches('\0');
    let bytes = value.as_bytes();
    let on_a_drive = bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'\\'
        && bytes[3] != b'\\';
    (on_a_drive && !value.contains('%')).then(|| PathBuf::from(value))
}

/// The copy's file inside Program Files.
#[cfg_attr(not(windows), allow(dead_code))]
fn copy_in(base: &Path) -> PathBuf {
    base.join("AFLA TWEAKS").join("afla-tweaks.exe")
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, RRF_NOEXPAND, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW,
    };
    use windows::core::{HSTRING, PCWSTR};

    /// `ProgramFilesDir` of HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion,
    /// 64-bit view, a REG_SZ only (a REG_EXPAND_SZ would be expanded from
    /// the environment).
    pub fn program_files_dir() -> Option<String> {
        let key = HSTRING::from(r"SOFTWARE\Microsoft\Windows\CurrentVersion");
        let name = HSTRING::from("ProgramFilesDir");
        let mut buffer = vec![0u16; 1024];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: the buffer and its size in bytes are given; Windows writes at most that.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                RRF_RT_REG_SZ | RRF_NOEXPAND | RRF_SUBKEY_WOW6464KEY,
                None,
                Some(buffer.as_mut_ptr() as *mut _),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let units = (size as usize / 2).min(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..units]))
    }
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

/// Whether something of the protected copy is on this PC for the account
/// `sid`: its task, or files of a copy that no task starts any more. Another
/// account's is not: it stays as it is.
pub fn is_left(sid: &str) -> bool {
    if task_exists() {
        return !registered_task().is_some_and(|xml| of_another_account(&xml, sid));
    }
    copy_path().is_some_and(|copy| copy.exists() || replaced(&copy).exists())
}

/// The name a copy takes while something still runs it.
fn replaced(copy: &Path) -> PathBuf {
    copy.with_file_name("afla-tweaks.old.exe")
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

/// The exit code of `install` when the task belongs to another account: not
/// 0 (done), not 1 (every other error), not the resident's `WRONG_USER`.
const OTHER_ACCOUNT_EXIT: i32 = 4;

/// The elevated part of turning it on: copies this program into Program Files
/// and registers the task for `sid`. Exit code 0 when done,
/// `OTHER_ACCOUNT_EXIT` when the task is another account's, 1 otherwise.
pub fn install(sid: &str) -> i32 {
    match try_install(sid) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Protected copy: {error}");
            if error == OTHER_ACCOUNT {
                OTHER_ACCOUNT_EXIT
            } else {
                1
            }
        }
    }
}

/// The registered task's XML, as `schtasks` prints it. None when it can't
/// be read (whether there is a task at all is `task_exists`).
fn registered_task() -> Option<String> {
    let mut command = std::process::Command::new("schtasks.exe");
    command.args(["/Query", "/TN", TASK_NAME, "/XML"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window.
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The account a task runs as: the `<UserId>` of its `<Principals>` (a
/// trigger may carry a `<UserId>` of its own, before or after them). None
/// when there is none.
fn task_user(xml: &str) -> Option<&str> {
    let principals = principals(xml)?;
    let start = principals.find("<UserId>")? + "<UserId>".len();
    let end = principals[start..].find("</UserId>")? + start;
    Some(principals[start..end].trim()).filter(|user| !user.is_empty())
}

/// The `<Principals>` part of a task's XML, when it is all there.
fn principals(xml: &str) -> Option<&str> {
    let from = xml.find("<Principals>")?;
    Some(&xml[from..xml[from..].find("</Principals>")? + from])
}

/// Whether the task in `xml` runs as an account other than `sid` (SIDs
/// compare without case). A task without a `<UserId>` is replaced as before.
fn of_another_account(xml: &str, sid: &str) -> bool {
    task_user(xml).is_some_and(|user| !user.eq_ignore_ascii_case(sid))
}

/// Whether the setup may register the task for `sid`: Ok when there is no
/// task (`exists` false), or it is `sid`'s, or it has no `<UserId>`;
/// `OTHER_ACCOUNT` when it is another account's. A task whose XML (`xml`
/// None) or `<Principals>` can't be read is refused too, with an error of
/// its own: whose it is can't be told, so it is not taken over.
fn may_take_over(exists: bool, xml: Option<&str>, sid: &str) -> Result<(), String> {
    if !exists {
        return Ok(());
    }
    let xml = xml
        .filter(|xml| principals(xml).is_some())
        .ok_or("the registered task can't be read")?;
    if of_another_account(xml, sid) {
        return Err(OTHER_ACCOUNT.into());
    }
    Ok(())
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
    // One copy and one task per PC: another account's task is not taken
    // over, nor one whose account can't be read. Checked before anything is
    // written, the folder included. schtasks fails the same way for "not
    // found" and for its other errors: only the plain query says whether
    // there is a task, and once it found one, a failed XML query refuses.
    let exists = task_exists();
    let xml = exists.then(registered_task).flatten();
    may_take_over(exists, xml.as_deref(), sid)?;
    let own = std::env::current_exe().map_err(|error| error.to_string())?;
    let copy = copy_path().ok_or("no Program Files")?;
    let folder = copy.parent().ok_or("no folder")?;
    // Before anything is written: a plain folder of Administrators or SYSTEM,
    // with only their permissions, or nothing is installed. A folder left by
    // an older setup could let users write, and swap the file the task starts.
    crate::recovery::secure_folder(folder)?;
    // A file from before keeps its own permissions, which may let users write
    // it: task.xml and the copy are always made new, with the folder's.
    let present = |path: &Path| std::fs::symlink_metadata(path).is_ok();
    let xml_path = folder.join("task.xml");
    if present(&xml_path) {
        std::fs::remove_file(&xml_path).map_err(|error| error.to_string())?;
    }
    // Left by an earlier update or removal: gone when nothing runs it.
    let old = replaced(&copy);
    end_copy_processes(&copy, &old);
    let _ = std::fs::remove_file(&old);
    // A resident of the old copy may still run: the file can't be deleted
    // while it does, so it is renamed away.
    if present(&copy) && std::fs::remove_file(&copy).is_err() {
        let _ = std::fs::rename(&copy, &old);
        // Gone at once when no resident of it runs.
        let _ = std::fs::remove_file(&old);
    }
    if present(&copy) {
        return Err("the old copy can't be replaced".into());
    }
    std::fs::copy(&own, &copy).map_err(|error| error.to_string())?;
    if !same_file(&own, &copy) {
        return Err("the copy differs".into());
    }
    // The task's text is written where only administrators write, so nothing
    // can change it between here and the Task Scheduler reading it.
    let xml: Vec<u8> = std::iter::once(0xFEFFu16)
        .chain(task_xml(sid, &copy).encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&xml_path)
        .and_then(|mut file| std::io::Write::write_all(&mut file, &xml))
        .map_err(|error| error.to_string())?;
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

/// Uses the emergency kit while Windows runs: with it, the account's SID.
pub const USE_KIT_ARG: &str = "--use-emergency-kit";
/// The exit code of [`use_kit`] when something could not go back.
const KIT_PARTLY_EXIT: i32 = 3;

/// The elevated part of the installer's "use the emergency kit": puts the
/// system changes back as they were before the app, for the account `sid`.
/// Exit code 0 when all of them did, 3 when some stay in the kit.
pub fn use_kit(sid: &str) -> i32 {
    if !crate::resident::is_elevated() || !valid_sid(sid) {
        return 1;
    }
    let dir = crate::recovery::kit_dir();
    let errors = crate::admin_tweaks::AdminTweaks::new(sid, dir.clone()).restore_everything();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64);
    let line = serde_json::json!({
        "unix_ms": now,
        "kind": "kit_used",
        "what": sid,
        "ok": errors.is_empty(),
        "err": errors.join("; "),
    });
    let _ = crate::recovery::append_admin_log(&dir, &line.to_string());
    if errors.is_empty() {
        0
    } else {
        KIT_PARTLY_EXIT
    }
}

/// Asks Windows for the administrator and runs [`use_kit`]. Ok(Some(true)):
/// everything went back; Ok(Some(false)): something stays in the kit;
/// Ok(None): the user said no. Blocks like [`run_elevated`].
pub fn run_elevated_kit(sid: &str) -> Result<Option<bool>, String> {
    match run_elevated_with(&format!("{USE_KIT_ARG} {sid}"), false) {
        Ok(true) => Ok(Some(true)),
        Ok(false) => Ok(None),
        Err(error) if error == exit_text(KIT_PARTLY_EXIT as u32) => Ok(Some(false)),
        Err(error) => Err(error),
    }
}

fn exit_text(code: u32) -> String {
    format!("exit code {code}")
}

/// The elevated part of turning it off: removes the task and the copy, and
/// with `with_kit` (the uninstaller's choice) the emergency kit. `end`: what
/// runs the copy ends too. Exit code 0 when all of it is gone, 2 when only
/// the kit is left.
pub fn remove(with_kit: bool, end: bool) -> i32 {
    if !crate::resident::is_elevated() {
        return 1;
    }
    if with_kit && crate::recovery::remove_kit().is_err() {
        return KIT_LEFT_EXIT;
    }
    if end && let Some(copy) = copy_path() {
        end_copy_processes(&copy, &replaced(&copy));
    }
    crate::schedule::delete_task(TASK_NAME);
    if let Some(copy) = copy_path()
        && let Some(folder) = copy.parent()
    {
        let old = replaced(&copy);
        let _ = std::fs::remove_file(&old);
        // A resident of the copy still running (it serves the open window
        // and the icon until it ends) holds the file: renamed away, and
        // Windows deletes it, then the folder, at the next restart.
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

/// Ends what runs the protected copy, so its file can be replaced or deleted
/// at once: the task's instance, then any process of the copy or of an
/// earlier one renamed to `old`, this process never.
fn end_copy_processes(copy: &Path, old: &Path) {
    // Fails when no instance runs.
    let _ = crate::schedule::run(&["/End", "/TN", TASK_NAME]);
    let names: Vec<&str> = [copy, old]
        .iter()
        .filter_map(|path| path.file_name()?.to_str())
        .collect();
    for pid in pids_named(&names) {
        if pid == std::process::id() {
            continue;
        }
        // Ended only when its file is known to be one of the two (`end_pid`
        // alone ends a process whose file can't be read).
        let Some(image) = crate::resident::image_of(pid) else {
            continue;
        };
        if let Some(path) = [copy, old]
            .into_iter()
            .find(|path| image.eq_ignore_ascii_case(&path.to_string_lossy()))
            && crate::processes::end_pid(pid, path).is_ok()
        {
            crate::resident::wait_gone(pid, std::time::Duration::from_secs(2));
        }
    }
}

/// The processes whose program file, in any folder, has one of `names`.
fn pids_named(names: &[&str]) -> Vec<u32> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };
        let mut pids = Vec::new();
        // SAFETY: the snapshot is closed before returning; the entry lives
        // for the calls.
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return pids;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
            while more {
                let file = &entry.szExeFile;
                let name = String::from_utf16_lossy(
                    &file[..file.iter().position(|&c| c == 0).unwrap_or(file.len())],
                );
                if names
                    .iter()
                    .any(|wanted| wanted.eq_ignore_ascii_case(&name))
                {
                    pids.push(entry.th32ProcessID);
                }
                more = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
        }
        pids
    }
    #[cfg(not(windows))]
    {
        let _ = names;
        Vec::new()
    }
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

/// The error `run_elevated(true, ..)` gives when the task is already
/// registered for another account of this PC. The copy and its task are one
/// per PC, so the setup refuses instead of taking them over (SYS-5), and the
/// window shows `perm_protected_other_account`. It is not the "another
/// account" of a Windows prompt answered with someone else's password
/// (`StartError::WrongUser`).
///
/// `try_install` reads the registered task's `<UserId>` before writing
/// anything; for another SID, `install` exits with `OTHER_ACCOUNT_EXIT` and
/// `run_elevated` turns that code back into this error.
pub const OTHER_ACCOUNT: &str = "protected task of another account";

/// Runs the elevated setup or removal (Windows asks the user) and waits for
/// it. Ok(true): done; Ok(false): the user said no. Blocks: never call it on
/// the window's thread.
pub fn run_elevated(install: bool, sid: &str) -> Result<bool, String> {
    let parameters = if install {
        format!("{INSTALL_ARG} {sid}")
    } else {
        // The resident of the copy serves the open window until it ends.
        REMOVE_ARG.to_string()
    };
    run_elevated_with(&parameters, install)
}

/// The elevated step of an uninstall or a clean install: the removal with
/// what still runs, and with `with_kit` the emergency kit too, under one
/// Windows prompt. Same answers as [`run_elevated`].
pub fn run_elevated_removal(with_kit: bool) -> Result<bool, String> {
    run_elevated_with(&removal_parameters(with_kit), false)
}

fn removal_parameters(with_kit: bool) -> String {
    let kit = if with_kit { WITH_KIT_ARG } else { "" };
    format!("{REMOVE_ARG} {END_ARG} {kit}").trim_end().into()
}

fn run_elevated_with(parameters: &str, install: bool) -> Result<bool, String> {
    let process = match crate::resident::launch(parameters, true) {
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
            } else if install && code == OTHER_ACCOUNT_EXIT as u32 {
                Err(OTHER_ACCOUNT.into())
            } else if !install && code == KIT_LEFT_EXIT as u32 {
                Err("the emergency kit could not be deleted".into())
            } else {
                Err(exit_text(code))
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
    fn program_files_is_a_plain_folder_on_a_drive() {
        assert_eq!(
            program_files_from("C:\\Program Files\0"),
            Some(PathBuf::from(r"C:\Program Files"))
        );
        assert_eq!(
            program_files_from(r"D:\Programmi"),
            Some(PathBuf::from(r"D:\Programmi"))
        );
        assert_eq!(program_files_from(r"%SystemDrive%\Program Files"), None);
        assert_eq!(program_files_from(r"C:\%USERPROFILE%"), None);
        assert_eq!(program_files_from(r"\\server\share\Program Files"), None);
        assert_eq!(program_files_from(r"\\?\C:\Program Files"), None);
        assert_eq!(program_files_from(r"C:\\server\share"), None);
        assert_eq!(program_files_from(r"C:Program Files"), None);
        assert_eq!(program_files_from("Program Files"), None);
        assert_eq!(program_files_from(r"C:\"), None);
        assert_eq!(program_files_from(""), None);
    }

    #[test]
    fn the_copy_has_its_own_folder_in_program_files() {
        assert_eq!(
            copy_in(Path::new(r"C:\Program Files")),
            PathBuf::from(r"C:\Program Files\AFLA TWEAKS\afla-tweaks.exe")
        );
    }

    #[test]
    fn only_a_sid_goes_into_the_task() {
        assert!(valid_sid("S-1-5-21-1-2-3-1001"));
        assert!(!valid_sid("S-1-5-21\" & calc"));
        assert!(!valid_sid("S-1-5-21<x>"));
        assert!(!valid_sid("S-1-"));
        assert!(!valid_sid(""));
    }

    /// The principal as `schtasks /Query /XML` printed it on this PC.
    fn queried(principal: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\r\n\
             <Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\r\n\
             \x20 <Principals>\r\r\n\
             \x20   <Principal id=\"Author\">\r\r\n\
             {principal}\
             \x20     <LogonType>InteractiveToken</LogonType>\r\r\n\
             \x20   </Principal>\r\r\n\
             \x20 </Principals>\r\r\n\
             </Task>\r\r\n"
        )
    }

    #[test]
    fn the_task_user_is_the_sid_the_task_was_made_for() {
        let xml = task_xml(
            "S-1-5-21-1-2-3-1001",
            Path::new(r"C:\Program Files\AFLA TWEAKS\afla-tweaks.exe"),
        );
        assert_eq!(task_user(&xml), Some("S-1-5-21-1-2-3-1001"));
        let xml = queried("      <UserId>S-1-5-21-1-2-3-1001</UserId>\r\r\n");
        assert_eq!(task_user(&xml), Some("S-1-5-21-1-2-3-1001"));
    }

    #[test]
    fn only_a_task_of_another_sid_is_refused() {
        let mine = "S-1-5-21-1-2-3-1001";
        let xml = queried("      <UserId>S-1-5-21-1-2-3-1001</UserId>\r\r\n");
        assert!(!of_another_account(&xml, mine));
        // SIDs compare without case.
        assert!(!of_another_account(&xml, "s-1-5-21-1-2-3-1001"));
        let lower = queried("      <UserId>s-1-5-21-1-2-3-1001</UserId>\r\r\n");
        assert!(!of_another_account(&lower, mine));
        let other = queried("      <UserId>S-1-5-21-1-2-3-1002</UserId>\r\r\n");
        assert!(of_another_account(&other, mine));
        // No UserId (a group, or an empty one): replaced as before.
        let group = queried("      <GroupId>S-1-5-32-544</GroupId>\r\r\n");
        assert_eq!(task_user(&group), None);
        assert!(!of_another_account(&group, mine));
        let empty = queried("      <UserId> </UserId>\r\r\n");
        assert_eq!(task_user(&empty), None);
        assert!(!of_another_account(&empty, mine));
        assert!(!of_another_account("", mine));
    }

    #[test]
    fn a_trigger_user_is_not_the_task_user() {
        let xml = format!(
            "<Task><Triggers><LogonTrigger><UserId>S-1-5-21-1-2-3-1001</UserId>\
             </LogonTrigger></Triggers>{}",
            queried("      <UserId>S-1-5-21-1-2-3-1002</UserId>\r\r\n")
        );
        assert_eq!(task_user(&xml), Some("S-1-5-21-1-2-3-1002"));
        assert!(of_another_account(&xml, "S-1-5-21-1-2-3-1001"));
        // A group principal, then a trigger's UserId: no task user.
        let xml = format!(
            "{}<Triggers><LogonTrigger><UserId>S-1-5-21-1-2-3-1002</UserId>\
             </LogonTrigger></Triggers>",
            queried("      <GroupId>S-1-5-32-544</GroupId>\r\r\n")
        );
        assert_eq!(task_user(&xml), None);
        assert!(!of_another_account(&xml, "S-1-5-21-1-2-3-1001"));
    }

    #[test]
    fn a_task_whose_account_cant_be_read_is_not_taken_over() {
        let mine = "S-1-5-21-1-2-3-1001";
        // No task: set up.
        assert_eq!(may_take_over(false, None, mine), Ok(()));
        // A task whose XML failed, or came without its Principals: refused,
        // but not as another account's.
        let cut = "<Task><Principals><Principal id=\"Author\"><UserId>S-1-5-21-1-2-3-1002";
        for xml in [None, Some(""), Some(cut)] {
            let refused = may_take_over(true, xml, mine);
            assert!(refused.is_err());
            assert_ne!(refused, Err(OTHER_ACCOUNT.to_string()));
        }
        // Read: mine, or without a UserId, goes on; another SID's is refused.
        let own = queried("      <UserId>S-1-5-21-1-2-3-1001</UserId>\r\r\n");
        assert_eq!(may_take_over(true, Some(&own), mine), Ok(()));
        let group = queried("      <GroupId>S-1-5-32-544</GroupId>\r\r\n");
        assert_eq!(may_take_over(true, Some(&group), mine), Ok(()));
        let other = queried("      <UserId>S-1-5-21-1-2-3-1002</UserId>\r\r\n");
        assert_eq!(
            may_take_over(true, Some(&other), mine),
            Err(OTHER_ACCOUNT.to_string())
        );
    }

    #[test]
    fn another_account_has_an_exit_code_of_its_own() {
        assert_ne!(OTHER_ACCOUNT_EXIT, 0);
        assert_ne!(OTHER_ACCOUNT_EXIT, 1);
        assert_ne!(OTHER_ACCOUNT_EXIT, crate::resident::WRONG_USER);
    }

    #[test]
    fn the_kit_goes_only_when_asked_and_has_an_exit_code_of_its_own() {
        assert_eq!(removal_parameters(false), "--protected-remove --end-copy");
        assert_eq!(
            removal_parameters(true),
            "--protected-remove --end-copy --with-kit"
        );
        for other in [0, 1, OTHER_ACCOUNT_EXIT, crate::resident::WRONG_USER] {
            assert_ne!(KIT_LEFT_EXIT, other);
        }
        // Only when not elevated: as administrator it would really remove
        // the copy, its task and the kit of this PC.
        if !crate::resident::is_elevated() {
            assert_eq!(remove(true, true), 1);
        }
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
}
