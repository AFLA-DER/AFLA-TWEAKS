//! Installs, finds and removes AFLA TWEAKS for the current user, without
//! administrator (TRD §10, PRD §6.13). The app is its own installer: the same
//! `.exe`, started from outside its install folder.
//!
//! Safety rules:
//! - the app always goes in a folder of its own, named "AFLA TWEAKS"; a folder
//!   the user picks gets one inside it, so their own files are never mixed in;
//! - removing deletes only the files the installer wrote, then the folder if
//!   it is empty;
//! - folders that belong to Windows or to the user (drive roots, the profile,
//!   Desktop, Documents, Downloads, Program Files, Windows) are refused.

use std::path::{Path, PathBuf};

/// The installed program's file name, whatever the downloaded file was called.
pub const EXE_NAME: &str = "afla-tweaks.exe";
/// The previous program while it is being replaced (a running `.exe` can be
/// renamed but not deleted).
const OLD_EXE_NAME: &str = "afla-tweaks.old.exe";
/// A downloaded version, checked, until it takes the program's place.
pub const NEW_EXE_NAME: &str = "afla-tweaks.new.exe";
/// The same while it arrives.
pub const NEW_PART_NAME: &str = "afla-tweaks.new.part";
/// The folder the app always lives in.
pub const FOLDER_NAME: &str = "AFLA TWEAKS";
/// The "Installed apps" entry, for the current user.
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\AFLA TWEAKS";
/// Passed to the program by "Installed apps" to remove it.
pub const UNINSTALL_ARG: &str = "--uninstall";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_RUN_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const APP_ID_KEY: &str = r"Software\Classes\AppUserModelId\AFLA.Tweaks";
const LINK_NAME: &str = "AFLA TWEAKS.lnk";

/// `%LOCALAPPDATA%\Programs\AFLA TWEAKS`, the folder proposed.
pub fn default_folder() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(local).join("Programs").join(FOLDER_NAME))
}

/// The folder the app goes in for the folder the user picked: the picked one
/// if it is already called "AFLA TWEAKS", otherwise a new one inside it.
pub fn target_folder(chosen: &Path) -> PathBuf {
    let named = chosen
        .file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(FOLDER_NAME));
    if named {
        chosen.to_path_buf()
    } else {
        chosen.join(FOLDER_NAME)
    }
}

/// A folder that must never hold the app nor be emptied by it: a drive root,
/// Windows, Program Files, the user profile and its usual folders.
pub fn is_forbidden(folder: &Path) -> bool {
    let normal = |path: &Path| path.to_string_lossy().trim_end_matches('\\').to_lowercase();
    let folder_text = normal(folder);
    if folder.parent().is_none() || folder_text.len() <= 3 {
        return true;
    }
    let mut forbidden: Vec<PathBuf> = Vec::new();
    for name in [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
    ] {
        if let Some(dir) = std::env::var_os(name) {
            forbidden.push(PathBuf::from(dir));
        }
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let profile = PathBuf::from(profile);
        for name in [
            "Desktop",
            "Documents",
            "Downloads",
            "Music",
            "Pictures",
            "Videos",
            "OneDrive",
        ] {
            forbidden.push(profile.join(name));
        }
        if let Some(users) = profile.parent() {
            forbidden.push(users.to_path_buf());
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        forbidden.push(PathBuf::from(local).join("Programs"));
    }
    forbidden.iter().any(|dir| normal(dir) == folder_text)
}

/// The folder of the installed copy, from the "Installed apps" entry.
pub fn installed_folder() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let text = crate::tweaks::read_text(UNINSTALL_KEY, "InstallLocation").ok()??;
        (!text.is_empty()).then(|| PathBuf::from(text))
    }
    #[cfg(not(windows))]
    None
}

/// The installed program, from the "Installed apps" entry.
pub fn installed_exe() -> Option<PathBuf> {
    installed_folder().map(|folder| folder.join(EXE_NAME))
}

/// Whether `exe` is the installed program itself.
pub fn is_installed_copy(exe: &Path) -> bool {
    let Some(folder) = installed_folder() else {
        return false;
    };
    same_path(&folder.join(EXE_NAME), exe)
}

fn same_path(a: &Path, b: &Path) -> bool {
    let canonical = |path: &Path| {
        std::fs::canonicalize(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_lowercase()
    };
    canonical(a) == canonical(b)
}

/// Creates the folder if needed and checks that the user can write there
/// without administrator.
pub fn check_writable(folder: &Path) -> Result<(), String> {
    if is_forbidden(folder) {
        return Err(format!("{}: not allowed", folder.display()));
    }
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let probe = folder.join(".afla-write-test");
    std::fs::write(&probe, b"ok").map_err(|error| error.to_string())?;
    std::fs::remove_file(&probe).map_err(|error| error.to_string())
}

/// Puts `source` in `folder` as `afla-tweaks.exe`. An older program there is
/// renamed first (it may still be running) and deleted when possible; the
/// next start or the uninstall removes what is left.
pub fn copy_program(source: &Path, folder: &Path) -> Result<PathBuf, String> {
    check_writable(folder)?;
    let target = folder.join(EXE_NAME);
    let old = folder.join(OLD_EXE_NAME);
    if same_path(source, &target) {
        return Ok(target);
    }
    let _ = std::fs::remove_file(&old);
    if target.exists() {
        std::fs::rename(&target, &old).map_err(|error| error.to_string())?;
    }
    if let Err(error) = std::fs::copy(source, &target) {
        // Put the previous program back, so nothing is left half done.
        let _ = std::fs::rename(&old, &target);
        return Err(error.to_string());
    }
    let _ = std::fs::remove_file(&old);
    Ok(target)
}

/// Deletes the previous program left by an update, once it no longer runs.
pub fn remove_old_program(folder: &Path) {
    let _ = std::fs::remove_file(folder.join(OLD_EXE_NAME));
}

/// Puts the downloaded version in the program's place; the previous one, maybe
/// still running, stays next to it until [`remove_old_program`].
pub(crate) fn put_new_in_place(folder: &Path) -> Result<(), String> {
    let (program, old) = (folder.join(EXE_NAME), folder.join(OLD_EXE_NAME));
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&program, &old).map_err(|error| error.to_string())?;
    std::fs::rename(folder.join(NEW_EXE_NAME), &program).map_err(|error| {
        let _ = std::fs::rename(&old, &program);
        error.to_string()
    })
}

/// Undoes [`put_new_in_place`]: the new version goes, the previous one is back.
pub(crate) fn put_old_back(folder: &Path) -> Result<(), String> {
    let (program, old) = (folder.join(EXE_NAME), folder.join(OLD_EXE_NAME));
    if !old.exists() {
        return Err("no previous version".into());
    }
    let new = folder.join(NEW_EXE_NAME);
    std::fs::rename(&program, &new).map_err(|error| error.to_string())?;
    std::fs::rename(&old, &program).map_err(|error| {
        // Better a new version that ended than none.
        let _ = std::fs::rename(&new, &program);
        error.to_string()
    })?;
    let _ = std::fs::remove_file(&new);
    Ok(())
}

/// After an update made by the app: the version and the size in "Installed
/// apps" are those of the program now in `folder`.
pub fn refresh_entry(folder: &Path, version: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let shown = crate::tweaks::read_text(UNINSTALL_KEY, "DisplayVersion")?;
        if shown.as_deref() != Some(version) {
            let exe = folder.join(EXE_NAME);
            let size_kb = std::fs::metadata(&exe).map_or(0, |meta| (meta.len() / 1024) as u32);
            write_entry(UNINSTALL_KEY, &exe, folder, version, size_kb)?;
        }
    }
    #[cfg(not(windows))]
    let _ = (folder, version);
    Ok(())
}

/// The values of the "Installed apps" entry that remember the downloaded
/// file the app was installed from, and its SHA-256 (PRD §6.13).
const DOWNLOADED_VALUE: &str = "AflaDownloadedFile";
const DOWNLOADED_HASH_VALUE: &str = "AflaDownloadedSha256";

/// The downloaded file the app was installed from, as recorded then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Downloaded {
    pub path: PathBuf,
    /// SHA-256 in lowercase hex.
    pub sha256: String,
}

/// The SHA-256 of a file's content, in lowercase hex.
pub fn sha256_file(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let digest = imp_hash::sha256(&bytes)?;
    Some(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The recorded downloaded file, if it is still there and still the same:
/// a file changed or replaced since is the user's, and stays.
pub fn unchanged_download(recorded: &Downloaded) -> Option<PathBuf> {
    let now = sha256_file(&recorded.path)?;
    now.eq_ignore_ascii_case(&recorded.sha256)
        .then(|| recorded.path.clone())
}

/// The downloaded file recorded by the installer. Read it before
/// [`unregister`], which deletes the entry.
pub fn recorded_download() -> Option<Downloaded> {
    #[cfg(windows)]
    {
        let path = crate::tweaks::read_text(UNINSTALL_KEY, DOWNLOADED_VALUE).ok()??;
        let sha256 = crate::tweaks::read_text(UNINSTALL_KEY, DOWNLOADED_HASH_VALUE).ok()??;
        (!path.is_empty() && sha256.len() == 64).then(|| Downloaded {
            path: PathBuf::from(path),
            sha256,
        })
    }
    #[cfg(not(windows))]
    None
}

/// Writes the "Installed apps" entry and the Start menu shortcut. `source`
/// is the file the installer runs from: when it is not the installed program
/// itself, its path and SHA-256 are kept for the uninstaller.
pub fn register(folder: &Path, version: &str, source: Option<&Path>) -> Result<(), String> {
    let exe = folder.join(EXE_NAME);
    let size_kb = std::fs::metadata(&exe)
        .map(|meta| (meta.len() / 1024) as u32)
        .unwrap_or(0);
    write_entry(UNINSTALL_KEY, &exe, folder, version, size_kb)?;
    #[cfg(windows)]
    if let Some(source) = source
        && !same_path(source, &exe)
        && let Some(sha256) = sha256_file(source)
    {
        use crate::tweaks::write_text;
        write_text(
            UNINSTALL_KEY,
            DOWNLOADED_VALUE,
            Some(&source.display().to_string()),
        )?;
        write_text(UNINSTALL_KEY, DOWNLOADED_HASH_VALUE, Some(&sha256))?;
    }
    #[cfg(not(windows))]
    let _ = source;
    let links = crate::shortcuts::folder_of(crate::shortcuts::Place::StartMenu)?;
    let link = links.join(LINK_NAME);
    let _ = std::fs::remove_file(&link);
    crate::shortcuts::create_in(&exe, FOLDER_NAME, &links).map(|_| ())
}

/// In the "Installed apps" entry: an installation already offered the desktop
/// shortcut.
const DESKTOP_LINK_VALUE: &str = "AflaDesktopShortcut";

/// Whether the installer's box for the desktop shortcut starts ticked: yes,
/// unless it was offered before and the shortcut isn't there. The user didn't
/// want it, or deleted it: an update never brings it back by itself.
pub fn proposes_desktop_link() -> bool {
    #[cfg(windows)]
    {
        let offered = crate::tweaks::read_dword(UNINSTALL_KEY, DESKTOP_LINK_VALUE)
            .is_ok_and(|value| value == Some(1));
        !offered || installed_exe().is_some_and(|exe| !desktop_links(&exe).is_empty())
    }
    #[cfg(not(windows))]
    true
}

fn desktop_links(exe: &Path) -> Vec<PathBuf> {
    crate::shortcuts::folder_of(crate::shortcuts::Place::Desktop)
        .map(|desktop| crate::shortcuts::links_to(&desktop, exe))
        .unwrap_or_default()
}

/// Puts a shortcut to the app on the desktop. False when there is one already.
pub fn add_desktop_link(exe: &Path) -> Result<bool, String> {
    if !desktop_links(exe).is_empty() {
        return Ok(false);
    }
    crate::shortcuts::create(exe, FOLDER_NAME, crate::shortcuts::Place::Desktop).map(|_| true)
}

/// The desktop after an installation: a new shortcut when `wanted`, and none
/// left to the `old` program when the app changed folder.
pub fn settle_desktop_link(exe: &Path, old: Option<&Path>, wanted: bool) -> Result<(), String> {
    #[cfg(windows)]
    crate::tweaks::write_dword(UNINSTALL_KEY, DESKTOP_LINK_VALUE, Some(1))?;
    if let Some(old) = old.filter(|old| !same_path(old, exe)) {
        for link in desktop_links(old) {
            let _ = std::fs::remove_file(link);
        }
    }
    if wanted {
        add_desktop_link(exe)?;
    }
    Ok(())
}

#[cfg(windows)]
fn write_entry(
    key: &str,
    exe: &Path,
    folder: &Path,
    version: &str,
    size_kb: u32,
) -> Result<(), String> {
    use crate::tweaks::{write_dword, write_text};
    let exe_text = exe.display().to_string();
    write_text(key, "DisplayName", Some(FOLDER_NAME))?;
    write_text(key, "DisplayVersion", Some(version))?;
    write_text(key, "Publisher", Some("AFLA DER"))?;
    write_text(key, "DisplayIcon", Some(&exe_text))?;
    write_text(key, "InstallLocation", Some(&folder.display().to_string()))?;
    write_text(
        key,
        "UninstallString",
        Some(&format!("\"{exe_text}\" {UNINSTALL_ARG}")),
    )?;
    write_dword(key, "EstimatedSize", Some(size_kb))?;
    write_dword(key, "NoModify", Some(1))?;
    write_dword(key, "NoRepair", Some(1))
}

#[cfg(not(windows))]
fn write_entry(_: &str, _: &Path, _: &Path, _: &str, _: u32) -> Result<(), String> {
    Err("Windows only".into())
}

/// Removes everything the app put in Windows, except its files: the
/// "Installed apps" entry, the starts at sign-in, the scheduled tasks, the
/// Start menu shortcut and the notification name. Each part is tried even if
/// another fails; the errors come back together.
pub fn unregister() -> Result<(), String> {
    let mut errors = Vec::new();
    // Before the entry that says where the program is goes away.
    for link in installed_exe()
        .map(|exe| desktop_links(&exe))
        .unwrap_or_default()
    {
        if let Err(error) = std::fs::remove_file(link) {
            errors.push(error.to_string());
        }
    }
    crate::shortcuts::forget_actions();
    #[cfg(windows)]
    {
        use crate::tweaks::{delete_key, write_dword};
        for value in [crate::schedule::RUN_VALUE, crate::schedule::STARTUP_VALUE] {
            if let Err(error) = write_dword(RUN_KEY, value, None) {
                errors.push(error);
            }
            if let Err(error) = write_dword(APPROVED_RUN_KEY, value, None) {
                errors.push(error);
            }
        }
        if let Err(error) = crate::schedule::set_once(None) {
            errors.push(error);
        }
        for key in [APP_ID_KEY, UNINSTALL_KEY] {
            if let Err(error) = delete_key(key) {
                errors.push(error);
            }
        }
    }
    if let Err(error) = remove_tasks() {
        errors.push(error);
    }
    if let Ok(links) = crate::shortcuts::folder_of(crate::shortcuts::Place::StartMenu) {
        let link = links.join(LINK_NAME);
        if link.exists()
            && let Err(error) = std::fs::remove_file(&link)
        {
            errors.push(error.to_string());
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

/// Deletes the "AFLA TWEAKS" folder of Task Scheduler with its tasks.
fn remove_tasks() -> Result<(), String> {
    let folder = crate::schedule::TASK_FOLDER;
    let script = format!(
        "$s = New-Object -ComObject Schedule.Service; $s.Connect(); \
         try {{ $f = $s.GetFolder('\\{folder}') }} catch {{ exit 0 }}; \
         foreach ($t in @($f.GetTasks(1))) {{ $f.DeleteTask($t.Name, 0) }}; \
         $s.GetFolder('\\').DeleteFolder('{folder}', 0)"
    );
    let output = crate::leftovers::quiet("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(crate::leftovers::encode_command(&script))
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// The other running copies of the app (any process whose program is called
/// `afla-tweaks.exe`, or is the installed one), not this one.
pub fn other_copies() -> Vec<(u32, PathBuf)> {
    let own = std::process::id();
    let installed = installed_folder().map(|folder| folder.join(EXE_NAME));
    let Ok(mut system) = sysinfo::System::new() else {
        return Vec::new();
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    system
        .processes()
        .iter()
        .filter(|(pid, _)| pid.as_u32() != own)
        .filter_map(|(pid, process)| {
            let exe = process.exe()?;
            let ours = exe
                .file_name()
                .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(EXE_NAME))
                || installed
                    .as_deref()
                    .is_some_and(|path| same_path(path, exe));
            ours.then(|| (pid.as_u32(), exe.to_path_buf()))
        })
        .collect()
}

/// Asks the copies to close as if the user closed their windows, so they
/// save their state.
pub fn ask_to_close(pids: &[u32]) {
    #[cfg(windows)]
    imp::close_windows(pids);
    #[cfg(not(windows))]
    let _ = pids;
}

/// Ends the copies that did not close (after the user said yes).
pub fn force_close(copies: &[(u32, PathBuf)]) {
    for (pid, exe) in copies {
        let _ = crate::processes::end_pid(*pid, exe);
    }
}

/// What to delete once this process has ended (a running program cannot
/// delete itself): files, folders with everything inside, and folders only if
/// they are empty by then.
#[derive(Clone, Debug, Default)]
pub struct Leftover {
    pub files: Vec<PathBuf>,
    pub trees: Vec<PathBuf>,
    pub if_empty: Vec<PathBuf>,
}

/// The program's own files in `folder`: the program, an older one left by an
/// update and a newer one still waiting. The folder goes too, only if nothing else is in it.
pub fn program_files(folder: &Path) -> Leftover {
    Leftover {
        files: [EXE_NAME, OLD_EXE_NAME, NEW_EXE_NAME, NEW_PART_NAME]
            .map(|name| folder.join(name))
            .to_vec(),
        trees: Vec::new(),
        if_empty: vec![folder.to_path_buf()],
    }
}

/// A hidden PowerShell waits for this process to end, then deletes `what`.
/// Forbidden folders are never passed on.
pub fn delete_after_exit(what: &Leftover) -> Result<(), String> {
    let script = cleanup_script(std::process::id(), what);
    crate::leftovers::quiet("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-EncodedCommand",
        ])
        .arg(crate::leftovers::encode_command(&script))
        .current_dir(std::env::temp_dir())
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn quoted(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

fn list(paths: &[PathBuf]) -> String {
    let items: Vec<String> = paths
        .iter()
        .filter(|path| !is_forbidden(path))
        .map(|path| quoted(path))
        .collect();
    format!("@({})", items.join(", "))
}

fn cleanup_script(pid: u32, what: &Leftover) -> String {
    format!(
        "try {{ Wait-Process -Id {pid} -Timeout 60 -ErrorAction SilentlyContinue }} catch {{}}\n\
         Start-Sleep -Milliseconds 300\n\
         foreach ($p in {files}) {{ Remove-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue }}\n\
         foreach ($p in {trees}) {{ Remove-Item -LiteralPath $p -Recurse -Force -ErrorAction SilentlyContinue }}\n\
         foreach ($p in {empty}) {{ if ((Test-Path -LiteralPath $p) -and -not (Get-ChildItem -LiteralPath $p -Force)) {{ Remove-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue }} }}\n",
        files = list(&what.files),
        trees = list(&what.trees),
        empty = list(&what.if_empty),
    )
}

/// Starts a program on its own (the installed app, after installing).
pub fn start(exe: &Path) -> Result<(), String> {
    std::process::Command::new(exe)
        // A development run of the installer must not start it again.
        .env_remove("AFLA_DEV_INSTALLER")
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

mod imp_hash {
    /// SHA-256 with Windows' own provider (CNG).
    #[cfg(windows)]
    pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
        use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
        let mut digest = [0u8; 32];
        // SAFETY: both buffers live until the call returns.
        let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut digest) };
        status.is_ok().then_some(digest)
    }

    #[cfg(not(windows))]
    pub fn sha256(_: &[u8]) -> Option<[u8; 32]> {
        None
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
    };
    use windows::core::BOOL;

    pub fn close_windows(pids: &[u32]) {
        unsafe extern "system" fn each(window: HWND, data: LPARAM) -> BOOL {
            // SAFETY: `data` is the address of the list below, alive during EnumWindows.
            let pids = unsafe { &*(data.0 as *const Vec<u32>) };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
            // Only the windows the user sees: GPUI's hidden message window must
            // live on, or the app loses its event loop and never quits.
            if pids.contains(&pid) && unsafe { IsWindowVisible(window) }.as_bool() {
                let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            BOOL(1)
        }
        let list: Vec<u32> = pids.to_vec();
        // SAFETY: the callback only reads the list, which outlives the call.
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&list as *const Vec<u32> as isize)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_always_gets_a_folder_of_its_own() {
        assert_eq!(
            target_folder(Path::new(r"D:\Giochi")),
            Path::new(r"D:\Giochi\AFLA TWEAKS")
        );
        assert_eq!(
            target_folder(Path::new(r"D:\App\afla tweaks")),
            Path::new(r"D:\App\afla tweaks")
        );
    }

    #[test]
    fn user_and_windows_folders_are_refused() {
        assert!(is_forbidden(Path::new(r"C:\")));
        assert!(is_forbidden(Path::new(r"D:\")));
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let profile = PathBuf::from(profile);
            assert!(is_forbidden(&profile));
            assert!(is_forbidden(&profile.join("Desktop")));
            assert!(is_forbidden(&profile.join("Downloads\\")));
        }
        if let Some(windows) = std::env::var_os("SystemRoot") {
            assert!(is_forbidden(Path::new(&windows)));
        }
        assert!(!is_forbidden(&default_folder().unwrap()));
        assert!(!is_forbidden(Path::new(r"D:\Giochi\AFLA TWEAKS")));
    }

    /// Reads the "Installed apps" entry only; with no installed copy both
    /// are None.
    #[test]
    fn the_installed_program_is_the_exe_in_the_installed_folder() {
        let exe = installed_exe();
        assert_eq!(exe, installed_folder().map(|folder| folder.join(EXE_NAME)));
        if let Some(exe) = exe {
            assert_eq!(exe.file_name().unwrap(), EXE_NAME);
        }
    }

    #[test]
    fn cleanup_script_never_names_a_forbidden_folder() {
        let what = Leftover {
            files: vec![PathBuf::from(r"D:\x\AFLA TWEAKS\afla-tweaks.exe")],
            trees: vec![PathBuf::from(r"C:\"), PathBuf::from(r"D:\it's\AFLA TWEAKS")],
            if_empty: Vec::new(),
        };
        let script = cleanup_script(7, &what);
        assert!(script.contains("Wait-Process -Id 7"));
        assert!(script.contains(r"'D:\it''s\AFLA TWEAKS'"));
        assert!(!script.contains(r"'C:\'"));
    }

    #[test]
    fn sha256_is_the_standard_one() {
        let path = std::env::temp_dir().join(format!("afla-sha-{}.txt", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256_file(&path).as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_download_goes_only_while_it_is_the_same_file() {
        let path = std::env::temp_dir().join(format!("afla-download-{}.exe", std::process::id()));
        std::fs::write(&path, b"program").unwrap();
        let recorded = Downloaded {
            path: path.clone(),
            sha256: sha256_file(&path).unwrap().to_uppercase(),
        };
        assert_eq!(unchanged_download(&recorded), Some(path.clone()));
        // Replaced by another file of the same name: the user's, it stays.
        std::fs::write(&path, b"another").unwrap();
        assert_eq!(unchanged_download(&recorded), None);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(unchanged_download(&recorded), None);
    }

    #[test]
    fn copy_replaces_the_program_and_keeps_other_files() {
        let base = std::env::temp_dir().join(format!("afla-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let folder = base.join(FOLDER_NAME);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(EXE_NAME), b"old").unwrap();
        std::fs::write(folder.join("note.txt"), b"mine").unwrap();
        let source = base.join("downloaded.exe");
        std::fs::write(&source, b"new").unwrap();

        let target = copy_program(&source, &folder).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"new");
        assert!(!folder.join(OLD_EXE_NAME).exists());
        assert!(folder.join("note.txt").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
