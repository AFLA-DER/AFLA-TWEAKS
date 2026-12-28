//! Recovery if Windows does not start (TRD §7): the Windows restore point and
//! the emergency kit folder. Everything here needs administrator rights and
//! runs only in Pro, before a system change.

use afla_core::emergency_kit::{EmergencyKit, readme};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Folder name of the kit, at the root of the Windows drive.
pub const KIT_FOLDER: &str = "AFLA TWEAKS Ripristino";

/// `C:\AFLA TWEAKS Ripristino` (the drive Windows runs from). The drive comes
/// from Windows' own folder as the system reports it, never from the
/// environment, which the user can change.
pub fn kit_dir() -> PathBuf {
    let drive = imp::windows_dir()
        .as_deref()
        .and_then(drive_of)
        .unwrap_or_else(|| "C:".into());
    PathBuf::from(format!(r"{drive}\{KIT_FOLDER}"))
}

/// `C:\Windows` → `C:`; nothing for a path that is not on a drive.
fn drive_of(windows_dir: &str) -> Option<String> {
    let bytes = windows_dir.as_bytes();
    (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        .then(|| windows_dir[..2].to_string())
}

/// A folder only administrators can change (see `imp::secure_folder`); the
/// protected copy's folder in Program Files uses it too.
pub(crate) fn secure_folder(dir: &Path) -> Result<(), String> {
    imp::secure_folder(dir)
}

/// The newest restore point on the PC, whoever made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestorePoint {
    pub sequence: u32,
    pub description: String,
    /// `YYYY-MM-DD HH:MM`, UTC as Windows stores it.
    pub created: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestorePointOutcome {
    Created(RestorePoint),
    /// Windows accepted the call but made no point: one already exists from
    /// the last 24 hours (`SystemRestorePointCreationFrequency`).
    NotNeeded,
    /// System Protection is off on the Windows drive.
    ProtectionOff,
}

/// `20261206123000.000000+000` → `2026-12-06 12:30`.
fn wmi_date(text: &str) -> String {
    let d: Vec<char> = text.chars().take(12).collect();
    if d.len() < 12 || !d.iter().all(char::is_ascii_digit) {
        return text.to_string();
    }
    let s = |a: usize, b: usize| d[a..b].iter().collect::<String>();
    format!(
        "{}-{}-{} {}:{}",
        s(0, 4),
        s(4, 6),
        s(6, 8),
        s(8, 10),
        s(10, 12)
    )
}

/// One line `sequence|description|creation time`, as the PowerShell below prints it.
fn parse_point(line: &str) -> Option<RestorePoint> {
    let mut parts = line.trim().splitn(3, '|');
    let sequence = parts.next()?.trim().parse().ok()?;
    let description = parts.next()?.to_string();
    let created = wmi_date(parts.next()?.trim());
    Some(RestorePoint {
        sequence,
        description,
        created,
    })
}

/// "AFLA TWEAKS - …" ("prima di Percorsi lunghi"), cut to what Windows keeps.
fn point_name(before: &str) -> String {
    format!("AFLA TWEAKS - {before}")
        .chars()
        .take(255)
        .collect()
}

/// Windows PowerShell in System32 and its own modules folder, inside
/// `windows_dir` (`C:\Windows`).
fn powershell_paths(windows_dir: &str) -> (PathBuf, PathBuf) {
    let folder = Path::new(windows_dir).join(r"System32\WindowsPowerShell\v1.0");
    (folder.join("powershell.exe"), folder.join("Modules"))
}

/// Windows' folder (`C:\Windows`) as the system reports it, never from the
/// environment, which the user can change.
pub(crate) fn windows_folder() -> Option<PathBuf> {
    imp::windows_dir().map(PathBuf::from)
}

/// Windows PowerShell in System32 and its own modules folder, for code that
/// runs it with the administrator (see `powershell`).
pub(crate) fn system_powershell() -> Option<(PathBuf, PathBuf)> {
    imp::windows_dir().map(|windows_dir| powershell_paths(&windows_dir))
}

/// The first line of a script for a Windows PowerShell that Windows' prompt
/// starts as administrator, where the environment can't be set: from there
/// on, only the modules in `modules` load.
pub(crate) fn only_windows_modules(modules: &Path) -> String {
    format!(
        "$env:PSModulePath = '{}'",
        modules.to_string_lossy().replace('\'', "''")
    )
}

/// Runs `script` in Windows PowerShell, the copy in System32. The resident
/// runs it with the administrator, so the program comes from Windows' folder
/// as the system reports it, never from the environment or the search path,
/// and only Windows' own modules load: one the user's account could plant
/// (in Documents, or through a PSModulePath of its own) would run its
/// commands with the administrator. For the same reason the variables that
/// make .NET load a profiler or other code are left out.
fn powershell(script: &str) -> Result<String, String> {
    let (exe, modules) = system_powershell().ok_or("no Windows folder")?;
    let mut command = crate::leftovers::quiet(&exe.to_string_lossy());
    let output = crate::leftovers::without_dotnet_hooks(&mut command)
        .env("PSModulePath", &modules)
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(crate::leftovers::encode_command(script))
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Reads the restore points with WMI (`root\default:SystemRestore`).
pub fn last_restore_point() -> Result<Option<RestorePoint>, String> {
    let out = powershell(
        "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
         Get-CimInstance -Namespace root/default -ClassName SystemRestore -ErrorAction Stop | \
         Sort-Object SequenceNumber | Select-Object -Last 1 | \
         ForEach-Object { \"$($_.SequenceNumber)|$($_.Description)|$($_.CreationTime)\" }",
    )?;
    Ok(out.lines().find_map(parse_point))
}

/// Turns System Protection on for the Windows drive (only after the user chose it).
pub fn enable_system_protection() -> Result<(), String> {
    let drive = imp::windows_dir()
        .as_deref()
        .and_then(drive_of)
        .ok_or("no Windows drive")?;
    powershell(&protection_script(&drive)).map(|_| ())
}

/// The line that turns System Protection on for `drive` (`C:`), written out:
/// not `$env:SystemDrive`, which the user can change.
fn protection_script(drive: &str) -> String {
    format!(r"Enable-ComputerRestore -Drive '{drive}\' -ErrorAction Stop")
}

/// Creates the restore point "AFLA TWEAKS - `before`", then checks
/// that it is really there: Windows may skip it without an error.
/// Slow (tens of seconds): never on the UI thread.
pub fn ensure_restore_point(before: &str) -> Result<RestorePointOutcome, String> {
    let old = last_restore_point()
        .ok()
        .flatten()
        .map_or(0, |point| point.sequence);
    if !imp::set_restore_point(&point_name(before))? {
        return Ok(RestorePointOutcome::ProtectionOff);
    }
    match last_restore_point()? {
        Some(point) if point.sequence > old => Ok(RestorePointOutcome::Created(point)),
        _ => Ok(RestorePointOutcome::NotNeeded),
    }
}

/// Writes `valori.json`, `ripristina.cmd` and `LEGGIMI.txt` to [`kit_dir`].
pub fn write_emergency_kit(kit: &EmergencyKit) -> Result<(), String> {
    write_kit_to(&kit_dir(), kit)
}

/// Same as [`write_emergency_kit`], in any folder (used by the proofs).
pub fn write_kit_to(dir: &Path, kit: &EmergencyKit) -> Result<(), String> {
    let script = kit.script().map_err(|error| error.to_string())?;
    imp::secure_folder(dir)?;
    let write = |name: &str, bytes: &[u8]| {
        crate::atomic_file::write(&dir.join(name), bytes).map_err(|e| format!("{name}: {e}"))
    };
    write("valori.json", kit.to_json().as_bytes())?;
    write("ripristina.cmd", script.as_bytes())?;
    write("LEGGIMI.txt", readme().as_bytes())
}

/// What the things in `file`, in the kit's folder, were like before the app.
pub(crate) fn originals<T: serde::de::DeserializeOwned>(
    dir: &Path,
    file: &str,
) -> BTreeMap<String, T> {
    std::fs::read_to_string(dir.join(file))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Changes one thing of Windows to `to` (`None`: as it was before the app).
/// The original is on disk before the change, and leaves it when the thing is
/// as before. `state` and `set` are Windows, or a test's stand-in.
pub(crate) fn change<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + Clone>(
    dir: &Path,
    file: &str,
    key: &str,
    to: Option<T>,
    state: impl Fn() -> Result<T, String>,
    set: impl Fn(&T) -> Result<(), String>,
) -> Result<(), String> {
    let mut kept = originals(dir, file);
    let write = |kept: &BTreeMap<String, T>| {
        secure_folder(dir)?;
        let text = serde_json::to_string_pretty(kept).map_err(|error| error.to_string())?;
        crate::atomic_file::write(&dir.join(file), text.as_bytes())
            .map_err(|error| format!("{file}: {error}"))
    };
    let before = state()?;
    let to = match to {
        Some(to) => to,
        None => (kept.get(key).cloned()).ok_or_else(|| format!("{key}: no original"))?,
    };
    if !kept.contains_key(key) {
        kept.insert(key.to_string(), before.clone());
        write(&kept)?;
    }
    let changed = set(&to);
    let now = if changed.is_ok() { to } else { before };
    if kept.get(key) == Some(&now) {
        kept.remove(key);
        write(&kept)?;
    }
    changed
}

/// The kit's own files: the ones [`write_kit_to`] writes, the tasks',
/// the event logs' and the keys for programs run as administrator.
const KIT_FILES: [&str; 6] = [
    "valori.json",
    "ripristina.cmd",
    "LEGGIMI.txt",
    crate::tasks::ORIGINALS,
    crate::events::ORIGINALS,
    crate::remap::APPROVED,
];

/// The kit as the uninstaller sees it (PRD §6.13): readable without the
/// administrator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitState {
    /// The system changes the kit still has the original values of.
    pub changes: usize,
    /// The size of the kit's own files.
    pub bytes: u64,
}

/// The kit in [`kit_dir`], the drivers' copy included, or `None` when it is
/// missing or has nothing left to put back.
pub fn kit_state() -> Option<KitState> {
    let dir = kit_dir();
    let text = std::fs::read_to_string(dir.join(KIT_FILES[0])).unwrap_or_default();
    let changes = EmergencyKit::from_json(&text).entries.len()
        + crate::tasks::originals(&dir).len()
        + crate::events::originals(&dir).len();
    let bytes: u64 = KIT_FILES
        .iter()
        .filter_map(|name| std::fs::metadata(dir.join(name)).ok())
        .map(|meta| meta.len())
        .sum();
    let copy = crate::driver_copy::read();
    let bytes = bytes + copy.as_ref().map_or(0, |copy| copy.bytes);
    (changes > 0 || copy.is_some()).then_some(KitState { changes, bytes })
}

/// Deletes the kit's own files from [`kit_dir`], then the folder if nothing
/// else is in it. The log of the administrator's changes and the copies of
/// the event logs stay, and with them the folder. Needs the administrator (the folder is theirs).
pub fn remove_kit() -> Result<(), String> {
    let dir = kit_dir();
    for name in KIT_FILES {
        let path = dir.join(name);
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
    }
    crate::clean_driver::remove_folder();
    crate::driver_copy::remove()?;
    crate::core_temps::remove();
    crate::shortcut_arrow::remove_unused_icon(&dir);
    let _ = std::fs::remove_dir(&dir);
    Ok(())
}

/// The log of every change the resident made with the administrator, one
/// JSON line each. Only the elevated resident writes it, in the kit folder
/// (administrators write, users only read): a program running as the user
/// can't add, change or erase a line.
pub const ADMIN_LOG: &str = "registro-amministratore.jsonl";

/// [`ADMIN_LOG`] in the kit folder.
pub fn admin_log_path() -> PathBuf {
    kit_dir().join(ADMIN_LOG)
}

/// Adds one line to [`ADMIN_LOG`] in `dir`, securing the folder first.
pub fn append_admin_log(dir: &Path, line: &str) -> Result<(), String> {
    use std::io::Write;
    imp::secure_folder(dir)?;
    let path = dir.join(ADMIN_LOG);
    // Never through a link a user could have left (the folder is the
    // administrators' anyway).
    if std::fs::symlink_metadata(&path).is_ok_and(|meta| !meta.is_file()) {
        return Err(format!("{}: not a plain file", path.display()));
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    writeln!(file, "{line}").map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;
    pub fn set_restore_point(_: &str) -> Result<bool, String> {
        Err("Windows only".into())
    }
    pub fn secure_folder(_: &Path) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn windows_dir() -> Option<String> {
        None
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::fs::MetadataExt as _;
    use std::path::Path;
    use windows::Win32::Foundation::{ERROR_SERVICE_DISABLED, ERROR_SUCCESS, HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW,
        SDDL_REVISION_1, SE_FILE_OBJECT, SetNamedSecurityInfoW,
    };
    use windows::Win32::Security::{
        ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, IsWellKnownSid,
        OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
        PSID, SECURITY_ATTRIBUTES, WinBuiltinAdministratorsSid, WinLocalSystemSid,
    };
    use windows::Win32::Storage::FileSystem::CreateDirectoryW;
    use windows::Win32::System::Restore::{
        BEGIN_SYSTEM_CHANGE, END_SYSTEM_CHANGE, MODIFY_SETTINGS, RESTOREPOINTINFOW,
        SRSetRestorePointW, STATEMGRSTATUS,
    };
    use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
    use windows::core::{BOOL, HSTRING, PCWSTR};

    /// Owner Administrators; SYSTEM and Administrators full control, users
    /// read and run; nothing inherited from `C:\` (which lets users write).
    pub(super) const KIT_SDDL: &str =
        "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
    const REPARSE_POINT: u32 = 0x400;

    /// Windows' folder (`C:\Windows`) as the system knows it, not as
    /// `%SystemRoot%` says.
    pub fn windows_dir() -> Option<String> {
        let mut buffer = [0u16; 260];
        // SAFETY: Windows writes at most the buffer's length.
        let length = unsafe { GetSystemWindowsDirectoryW(Some(&mut buffer)) } as usize;
        (length > 0 && length < buffer.len()).then(|| String::from_utf16_lossy(&buffer[..length]))
    }

    /// An owner the folder can be trusted with: Administrators or SYSTEM.
    pub(super) fn trusted_owner(owner: PSID) -> bool {
        unsafe {
            IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool()
                || IsWellKnownSid(owner, WinLocalSystemSid).as_bool()
        }
    }

    /// `false` when System Protection is off.
    pub fn set_restore_point(name: &str) -> Result<bool, String> {
        let mut description = [0u16; 256];
        for (slot, unit) in description.iter_mut().zip(name.encode_utf16().take(255)) {
            *slot = unit;
        }
        let mut info = RESTOREPOINTINFOW {
            dwEventType: BEGIN_SYSTEM_CHANGE,
            dwRestorePtType: MODIFY_SETTINGS,
            llSequenceNumber: 0,
            szDescription: description,
        };
        let mut status = STATEMGRSTATUS {
            nStatus: ERROR_SUCCESS,
            llSequenceNumber: 0,
        };
        let ok = unsafe { SRSetRestorePointW(&info, &mut status) }.as_bool();
        let code = status.nStatus;
        if code == ERROR_SERVICE_DISABLED {
            return Ok(false);
        }
        if !ok {
            return Err(format!(
                "SRSetRestorePointW: {}",
                windows::core::Error::from(code.to_hresult()).message()
            ));
        }
        // Close the change, or Windows keeps the point "in progress".
        info.dwEventType = END_SYSTEM_CHANGE;
        info.llSequenceNumber = status.llSequenceNumber;
        let _ = unsafe { SRSetRestorePointW(&info, &mut status) };
        Ok(true)
    }

    struct Descriptor(PSECURITY_DESCRIPTOR);
    impl Drop for Descriptor {
        fn drop(&mut self) {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0.0)));
            }
        }
    }

    fn kit_descriptor() -> Result<Descriptor, String> {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(KIT_SDDL),
                SDDL_REVISION_1,
                &mut sd,
                None,
            )
        }
        .map_err(|error| error.message())?;
        Ok(Descriptor(sd))
    }

    /// A folder only administrators can change. An existing one must not be a
    /// link and must belong to Administrators or SYSTEM: a user could have
    /// made it first to swap the script that WinRE runs with full rights.
    pub fn secure_folder(dir: &Path) -> Result<(), String> {
        let path = HSTRING::from(dir.as_os_str());
        let sd = kit_descriptor()?;
        match std::fs::symlink_metadata(dir) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let attributes = SECURITY_ATTRIBUTES {
                    nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: sd.0.0,
                    bInheritHandle: BOOL(0),
                };
                return unsafe { CreateDirectoryW(&path, Some(&attributes)) }
                    .map_err(|error| format!("{}: {}", dir.display(), error.message()));
            }
            Err(error) => return Err(format!("{}: {error}", dir.display())),
            Ok(meta) => {
                if !meta.is_dir() || meta.file_attributes() & REPARSE_POINT != 0 {
                    return Err(format!("{}: not a plain folder", dir.display()));
                }
            }
        }
        // Who owns it.
        let mut owner = PSID::default();
        let mut found = PSECURITY_DESCRIPTOR::default();
        let status = unsafe {
            GetNamedSecurityInfoW(
                PCWSTR(path.as_ptr()),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION,
                Some(&mut owner),
                None,
                None,
                None,
                &mut found,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!(
                "{}: {}",
                dir.display(),
                windows::core::Error::from(status.to_hresult()).message()
            ));
        }
        let found = Descriptor(found);
        let trusted = trusted_owner(owner);
        drop(found);
        if !trusted {
            return Err(format!(
                "{}: owned by another account, not used",
                dir.display()
            ));
        }
        // Put the kit's permissions back, in case they were changed.
        let mut present = BOOL(0);
        let mut defaulted = BOOL(0);
        let mut dacl: *mut ACL = std::ptr::null_mut();
        unsafe { GetSecurityDescriptorDacl(sd.0, &mut present, &mut dacl, &mut defaulted) }
            .map_err(|error| error.message())?;
        let status = unsafe {
            SetNamedSecurityInfoW(
                PCWSTR(path.as_ptr()),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(dacl),
                None,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!(
                "{}: {}",
                dir.display(),
                windows::core::Error::from(status.to_hresult()).message()
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_powershell_line() {
        let point =
            parse_point("42|AFLA TWEAKS - prima di Percorsi lunghi|20261206123000.000000+000\r\n")
                .unwrap();
        assert_eq!(point.sequence, 42);
        assert_eq!(point.description, "AFLA TWEAKS - prima di Percorsi lunghi");
        assert_eq!(point.created, "2026-12-06 12:30");
        assert!(parse_point("").is_none());
        assert!(parse_point("x|y|z").is_none());
    }

    #[test]
    fn point_names_fit_what_windows_keeps() {
        assert_eq!(
            point_name("prima di Telemetria"),
            "AFLA TWEAKS - prima di Telemetria"
        );
        assert_eq!(point_name(&"x".repeat(400)).chars().count(), 255);
    }

    #[test]
    fn kit_sits_at_the_root_of_the_windows_drive() {
        let dir = kit_dir();
        assert!(dir.ends_with(KIT_FOLDER));
        assert_eq!(dir.components().count(), 3); // C:, \, folder
    }

    #[test]
    fn the_drive_is_the_one_of_the_windows_folder() {
        assert_eq!(drive_of(r"C:\Windows").as_deref(), Some("C:"));
        assert_eq!(drive_of(r"D:\WINDOWS").as_deref(), Some("D:"));
        assert_eq!(drive_of(r"\\server\share\Windows"), None);
        assert_eq!(drive_of(r"\Windows"), None);
        assert_eq!(drive_of(""), None);
    }

    #[test]
    fn powershell_and_its_modules_come_from_the_windows_folder() {
        let (exe, modules) = powershell_paths(r"C:\Windows");
        assert_eq!(
            exe,
            PathBuf::from(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
        );
        assert_eq!(
            modules,
            PathBuf::from(r"C:\Windows\System32\WindowsPowerShell\v1.0\Modules")
        );
        let (exe, _) = powershell_paths(r"D:\WINDOWS");
        assert!(exe.starts_with(r"D:\WINDOWS"));
    }

    #[test]
    fn an_elevated_script_starts_with_only_windows_modules() {
        assert_eq!(
            only_windows_modules(Path::new(
                r"C:\Windows\System32\WindowsPowerShell\v1.0\Modules"
            )),
            r"$env:PSModulePath = 'C:\Windows\System32\WindowsPowerShell\v1.0\Modules'"
        );
        // A quote in the path can't end the string early.
        assert_eq!(
            only_windows_modules(Path::new(r"C:\a'b")),
            r"$env:PSModulePath = 'C:\a''b'"
        );
    }

    #[test]
    fn system_protection_names_the_drive_itself() {
        assert_eq!(
            protection_script("C:"),
            r"Enable-ComputerRestore -Drive 'C:\' -ErrorAction Stop"
        );
        assert!(!protection_script("D:").contains('$'));
    }

    #[cfg(windows)]
    #[test]
    fn users_only_read_and_run_in_the_folder() {
        let sddl = imp::KIT_SDDL;
        // Owner Administrators, and nothing inherited from the folder above.
        let aces = sddl.strip_prefix("O:BAD:P").unwrap();
        let aces: Vec<&str> = aces.trim_matches(['(', ')']).split(")(").collect();
        assert_eq!(
            aces,
            ["A;OICI;FA;;;SY", "A;OICI;FA;;;BA", "A;OICI;0x1200a9;;;BU"]
        );
        // Users: no right to write, delete, or change permissions or owner.
        let users = aces[2].strip_prefix("A;OICI;0x").unwrap();
        let users = u32::from_str_radix(users.strip_suffix(";;;BU").unwrap(), 16).unwrap();
        let writes = 0x2 | 0x4 | 0x10 | 0x40 | 0x100 | 0x1_0000 | 0x4_0000 | 0x8_0000;
        assert_eq!(users & writes, 0);
    }

    #[cfg(windows)]
    #[test]
    fn only_administrators_or_system_may_own_the_folder() {
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        use windows::Win32::Security::Authorization::ConvertStringSidToSidW;
        use windows::Win32::Security::PSID;
        let trusted = |text: &str| {
            let mut sid = PSID::default();
            unsafe { ConvertStringSidToSidW(&windows::core::HSTRING::from(text), &mut sid) }
                .unwrap();
            let trusted = imp::trusted_owner(sid);
            unsafe {
                let _ = LocalFree(Some(HLOCAL(sid.0)));
            }
            trusted
        };
        assert!(trusted("S-1-5-32-544")); // Administrators
        assert!(trusted("S-1-5-18")); // SYSTEM
        assert!(!trusted("S-1-5-32-545")); // Users
        assert!(!trusted("S-1-5-21-1-2-3-1001")); // an account
        // TrustedInstaller
        assert!(!trusted(
            "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"
        ));
    }
}
