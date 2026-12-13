//! Recovery if Windows does not start (TRD §7): the Windows restore point and
//! the emergency kit folder. Everything here needs administrator rights and
//! runs only in Pro, before a system change.

use afla_core::emergency_kit::{EmergencyKit, readme};
use std::path::{Path, PathBuf};

/// Folder name of the kit, at the root of the Windows drive.
pub const KIT_FOLDER: &str = "AFLA TWEAKS Ripristino";

/// `C:\AFLA TWEAKS Ripristino` (the drive Windows runs from).
pub fn kit_dir() -> PathBuf {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    PathBuf::from(format!(r"{drive}\{KIT_FOLDER}"))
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

fn powershell(script: &str) -> Result<String, String> {
    let output = crate::leftovers::quiet("powershell.exe")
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
    powershell("Enable-ComputerRestore -Drive \"$env:SystemDrive\\\" -ErrorAction Stop").map(|_| ())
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
    use windows::core::{BOOL, HSTRING, PCWSTR};

    /// Owner Administrators; SYSTEM and Administrators full control, users
    /// read and run; nothing inherited from `C:\` (which lets users write).
    const KIT_SDDL: &str = "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
    const REPARSE_POINT: u32 = 0x400;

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
        let trusted = unsafe {
            IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool()
                || IsWellKnownSid(owner, WinLocalSystemSid).as_bool()
        };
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
}
