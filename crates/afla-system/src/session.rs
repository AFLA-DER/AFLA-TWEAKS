//! When Windows last started and when the user signed in, so the app can tell
//! which tweaks still wait for a restart or a new sign-in; and the PC restart.

/// Seconds between 1601-01-01 (FILETIME) and 1970-01-01 (Unix).
const FILETIME_TO_UNIX: i64 = 11_644_473_600;

/// A FILETIME count (100 ns steps since 1601) as Unix seconds.
fn filetime_to_unix(filetime: i64) -> i64 {
    filetime / 10_000_000 - FILETIME_TO_UNIX
}

/// When Windows started, in Unix seconds (a full restart, not a wake from
/// sleep or hibernation).
pub fn boot_unix() -> Option<u64> {
    imp::boot_unix()
}

/// When the user signed in to this Windows session, in Unix seconds.
pub fn signin_unix() -> Option<u64> {
    imp::signin_unix()
}

/// Restarts the PC at once, the way Start › Power › Restart does: Windows asks
/// the open apps to close.
pub fn restart_pc() -> std::io::Result<()> {
    imp::restart_pc()
}

/// Restarts the PC into the settings of its firmware (BIOS, UEFI), this once:
/// the start after that is Windows again. Windows asks for the administrator;
/// an old BIOS without UEFI can't do it.
pub fn restart_to_firmware() -> Result<(), FirmwareError> {
    imp::restart_to_firmware()
}

#[derive(Debug, PartialEq, Eq)]
pub enum FirmwareError {
    /// The PC starts with an old BIOS.
    NoUefi,
    Failed(String),
}

#[cfg(windows)]
mod imp {
    use std::time::{SystemTime, UNIX_EPOCH};
    use windows::Win32::System::RemoteDesktop::{
        WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOW,
        WTSQuerySessionInformationW, WTSSessionInfo,
    };
    use windows::Win32::System::SystemInformation::{
        FIRMWARE_TYPE, FirmwareTypeBios, GetFirmwareType, GetTickCount64,
    };
    use windows::core::PWSTR;

    pub fn boot_unix() -> Option<u64> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        let up = unsafe { GetTickCount64() } / 1000;
        now.checked_sub(up)
    }

    pub fn signin_unix() -> Option<u64> {
        let mut buffer = PWSTR::null();
        let mut bytes = 0u32;
        unsafe {
            WTSQuerySessionInformationW(
                Some(WTS_CURRENT_SERVER_HANDLE),
                WTS_CURRENT_SESSION,
                WTSSessionInfo,
                &mut buffer,
                &mut bytes,
            )
        }
        .ok()?;
        if buffer.is_null() {
            return None;
        }
        let logon = if bytes as usize >= std::mem::size_of::<WTSINFOW>() {
            Some(unsafe { (*(buffer.0 as *const WTSINFOW)).LogonTime })
        } else {
            None
        };
        unsafe { WTSFreeMemory(buffer.0.cast()) };
        let unix = super::filetime_to_unix(logon?);
        u64::try_from(unix).ok().filter(|&unix| unix > 0)
    }

    fn shutdown_exe() -> std::path::PathBuf {
        let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        std::path::PathBuf::from(windows).join(r"System32\shutdown.exe")
    }

    pub fn restart_to_firmware() -> Result<(), super::FirmwareError> {
        use super::FirmwareError;
        let mut kind = FIRMWARE_TYPE::default();
        // SAFETY: a plain value Windows fills before returning.
        let read = unsafe { GetFirmwareType(&mut kind) };
        if read.is_ok() && kind == FirmwareTypeBios {
            return Err(FirmwareError::NoUefi);
        }
        crate::schedule::run_elevated(&shutdown_exe().to_string_lossy(), "/r /fw /t 0")
            .map_err(FirmwareError::Failed)
    }

    pub fn restart_pc() -> std::io::Result<()> {
        use std::os::windows::process::CommandExt as _;
        let status = std::process::Command::new(shutdown_exe())
            .args(["/r", "/t", "0"])
            // No console window flashing on screen.
            .creation_flags(0x0800_0000)
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(format!("shutdown.exe: {status}")))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn boot_unix() -> Option<u64> {
        None
    }
    pub fn signin_unix() -> Option<u64> {
        None
    }
    pub fn restart_pc() -> std::io::Result<()> {
        Err(std::io::Error::other("Windows only"))
    }
    pub fn restart_to_firmware() -> Result<(), super::FirmwareError> {
        Err(super::FirmwareError::NoUefi)
    }
}

// Tests only read the times; they never restart the PC.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_converts_to_unix() {
        // 2026-01-01T00:00:00Z.
        assert_eq!(filetime_to_unix(134_116_992_000_000_000), 1_767_225_600);
    }

    #[cfg(windows)]
    #[test]
    fn boot_comes_before_signin_and_now() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let boot = boot_unix().expect("boot time");
        assert!(boot <= now);
        if let Some(signin) = signin_unix() {
            assert!(signin + 5 >= boot, "signin {signin} boot {boot}");
            assert!(signin <= now);
        }
    }
}
