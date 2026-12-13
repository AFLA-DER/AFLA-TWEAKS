//! Reads, applies and undoes the tweaks listed in `afla_core::tweaks`.
//!
//! The window changes the current user's settings (HKEY_CURRENT_USER and
//! SystemParametersInfo). The `*_for` functions take a user SID and also write
//! HKLM: only the resident, with the administrator, calls them.

use afla_core::tweaks::{CatalogTweak, SavedValue, TweakId, catalog};

/// Registry key and value, or system setting, behind a tweak (shown in Pro mode).
pub fn technical(id: TweakId) -> String {
    let text = match id {
        TweakId::GameMode => r"HKCU\Software\Microsoft\GameBar · AutoGameModeEnabled = 1",
        TweakId::GameDvr => {
            r"HKCU\System\GameConfigStore · GameDVR_Enabled = 0 · GameDVR\AppCaptureEnabled = 0"
        }
        TweakId::MenuDelay => "SystemParametersInfo · SPI_SETMENUSHOWDELAY = 100 ms",
        TweakId::WindowAnimations => "SystemParametersInfo · SPI_SETANIMATION · iMinAnimate = 0",
        TweakId::StartupDelay => r"HKCU\…\Explorer\Serialize · StartupDelayInMSec = 0",
        TweakId::PointerPrecision => "SystemParametersInfo · SPI_SETMOUSE = 0, 0, 0",
        _ => return catalog(id).map(CatalogTweak::technical).unwrap_or_default(),
    };
    text.to_string()
}

/// Registry helpers shared with the installer (HKCU only).
#[cfg(windows)]
pub(crate) use imp::{delete_key, read_text, write_dword, write_text};

/// Opens Regedit on `root\path`: Regedit starts on the key saved as its last
/// one, and `-m` opens a new copy even when one is already open. Windows asks
/// for the administrator; `Ok(false)` when the user says no.
#[cfg(windows)]
pub fn open_in_regedit(root: afla_core::tweaks::Root, path: &str) -> Result<bool, String> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    imp::write_text(
        r"Software\Microsoft\Windows\CurrentVersion\Applets\Regedit",
        "LastKey",
        Some(&format!(r"Computer\{}\{path}", root.full())),
    )?;
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("regedit.exe"),
            w!("-m"),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Above 32: started. SE_ERR_ACCESSDENIED (5): the user said no.
    match result.0 as isize {
        code if code > 32 => Ok(true),
        5 => Ok(false),
        code => Err(format!("ShellExecute regedit ({code})")),
    }
}

#[cfg(not(windows))]
pub fn open_in_regedit(_: afla_core::tweaks::Root, _: &str) -> Result<bool, String> {
    Err("Windows only".into())
}

#[cfg(windows)]
pub use imp::{
    apply, apply_for, is_applied, is_applied_for, on_this_pc, restore, restore_exact, restore_for,
    snapshot, snapshot_for,
};

#[cfg(not(windows))]
pub use fallback::{
    apply, apply_for, is_applied, is_applied_for, on_this_pc, restore, restore_exact, restore_for,
    snapshot, snapshot_for,
};

#[cfg(not(windows))]
mod fallback {
    use super::*;

    const UNSUPPORTED: &str = "Windows only";

    pub fn is_applied(_: TweakId) -> Result<bool, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn snapshot(_: TweakId) -> Result<Vec<SavedValue>, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn apply(_: TweakId) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }
    pub fn restore(_: TweakId, _: Option<&[SavedValue]>) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }
    pub fn restore_exact(_: TweakId, _: &[SavedValue]) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }
    pub fn is_applied_for(_: TweakId, _: &str) -> Result<bool, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn snapshot_for(_: TweakId, _: &str) -> Result<Vec<SavedValue>, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn apply_for(_: TweakId, _: &str) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }
    pub fn restore_for(_: TweakId, _: &str, _: Option<&[SavedValue]>) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }
    pub fn on_this_pc(_: TweakId) -> bool {
        true
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use afla_core::tweaks::{RegKind, RegOp, Root};
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, HKEY_USERS, KEY_READ, KEY_WRITE, REG_DWORD,
        REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegDeleteKeyValueW, RegDeleteKeyW,
        RegDeleteTreeW, RegGetValueW, RegOpenKeyExW, RegQueryInfoKeyW, RegSetKeyValueW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        ANIMATIONINFO, SPI_GETANIMATION, SPI_GETMENUSHOWDELAY, SPI_GETMOUSE, SPI_SETANIMATION,
        SPI_SETMENUSHOWDELAY, SPI_SETMOUSE, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    use windows::core::{HSTRING, PCWSTR};

    const GAME_BAR: &str = r"Software\Microsoft\GameBar";
    const GAME_CONFIG: &str = r"System\GameConfigStore";
    const GAME_DVR: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
    const SERIALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize";

    /// Windows' own values, used when there is no saved original.
    const MENU_DELAY_DEFAULT: i64 = 400;
    const MENU_DELAY_FAST: u32 = 100;
    const MOUSE_DEFAULT: [i32; 3] = [6, 10, 1];

    // ------------------------------------------------------------ Registry

    fn check(status: WIN32_ERROR, what: &str) -> Result<(), String> {
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!(
                "{what}: {}",
                windows::core::Error::from(status.to_hresult()).message()
            ))
        }
    }

    fn read_dword_in(base: HKEY, key: &str, name: &str) -> Result<Option<u32>, String> {
        let (key_w, name_w) = (HSTRING::from(key), HSTRING::from(name));
        let mut data = 0u32;
        let mut size = size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                base,
                PCWSTR(key_w.as_ptr()),
                PCWSTR(name_w.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut data as *mut u32 as *mut _),
                Some(&mut size),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(status, name)?;
        Ok(Some(data))
    }

    /// Writes a number, or deletes the value when `value` is `None`.
    pub(crate) fn write_dword_in(
        base: HKEY,
        key: &str,
        name: &str,
        value: Option<u32>,
    ) -> Result<(), String> {
        let (key_w, name_w) = (HSTRING::from(key), HSTRING::from(name));
        let status = unsafe {
            match value {
                Some(value) => RegSetKeyValueW(
                    base,
                    PCWSTR(key_w.as_ptr()),
                    PCWSTR(name_w.as_ptr()),
                    REG_DWORD.0,
                    Some(&value as *const u32 as *const _),
                    size_of::<u32>() as u32,
                ),
                None => RegDeleteKeyValueW(base, PCWSTR(key_w.as_ptr()), PCWSTR(name_w.as_ptr())),
            }
        };
        if value.is_none() && status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status, name)
    }

    pub(crate) fn read_text_in(
        base: HKEY,
        key: &str,
        name: &str,
    ) -> Result<Option<String>, String> {
        let (key_w, name_w) = (HSTRING::from(key), HSTRING::from(name));
        let read = |data: Option<*mut core::ffi::c_void>, size: &mut u32| unsafe {
            RegGetValueW(
                base,
                PCWSTR(key_w.as_ptr()),
                PCWSTR(name_w.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                data,
                Some(size),
            )
        };
        // First the size in bytes, then the text (with its closing zero).
        let mut size = 0u32;
        let status = read(None, &mut size);
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(status, name)?;
        let mut buffer = vec![0u16; size as usize / 2 + 1];
        let mut size = (buffer.len() * 2) as u32;
        check(read(Some(buffer.as_mut_ptr() as *mut _), &mut size), name)?;
        let length = (size as usize / 2).saturating_sub(1).min(buffer.len());
        Ok(Some(String::from_utf16_lossy(&buffer[..length])))
    }

    /// Writes a text, or deletes the value when `value` is `None`.
    pub(crate) fn write_text_in(
        base: HKEY,
        key: &str,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let Some(value) = value else {
            return write_dword_in(base, key, name, None);
        };
        let (key_w, name_w) = (HSTRING::from(key), HSTRING::from(name));
        let wide: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
        let status = unsafe {
            RegSetKeyValueW(
                base,
                PCWSTR(key_w.as_ptr()),
                PCWSTR(name_w.as_ptr()),
                REG_SZ.0,
                Some(wide.as_ptr() as *const _),
                (wide.len() * 2) as u32,
            )
        };
        check(status, name)
    }

    fn key_exists_in(base: HKEY, key: &str) -> Result<bool, String> {
        let key_w = HSTRING::from(key);
        let mut handle = HKEY::default();
        let status =
            unsafe { RegOpenKeyExW(base, PCWSTR(key_w.as_ptr()), None, KEY_READ, &mut handle) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        check(status, key)?;
        let _ = unsafe { RegCloseKey(handle) };
        Ok(true)
    }

    /// Deletes a key with everything below it; fine if it is not there.
    pub(crate) fn delete_key_in(base: HKEY, key: &str) -> Result<(), String> {
        let key_w = HSTRING::from(key);
        let status = unsafe { RegDeleteTreeW(base, PCWSTR(key_w.as_ptr())) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status, key)
    }

    /// Deletes a key only if it holds no values and no subkeys; fine if it is
    /// not there.
    fn delete_key_if_empty_in(base: HKEY, key: &str) -> Result<(), String> {
        let key_w = HSTRING::from(key);
        let mut handle = HKEY::default();
        let status =
            unsafe { RegOpenKeyExW(base, PCWSTR(key_w.as_ptr()), None, KEY_READ, &mut handle) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status, key)?;
        let (mut subkeys, mut values) = (0u32, 0u32);
        let status = unsafe {
            RegQueryInfoKeyW(
                handle,
                None,
                None,
                None,
                Some(&mut subkeys),
                None,
                None,
                Some(&mut values),
                None,
                None,
                None,
                None,
            )
        };
        let _ = unsafe { RegCloseKey(handle) };
        check(status, key)?;
        if subkeys > 0 || values > 0 {
            return Ok(());
        }
        let status = unsafe { RegDeleteKeyW(base, PCWSTR(key_w.as_ptr())) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status, key)
    }

    // The same helpers on HKEY_CURRENT_USER, used by the window and the installer.

    fn read_dword(key: &str, name: &str) -> Result<Option<u32>, String> {
        read_dword_in(HKEY_CURRENT_USER, key, name)
    }

    pub(crate) fn write_dword(key: &str, name: &str, value: Option<u32>) -> Result<(), String> {
        write_dword_in(HKEY_CURRENT_USER, key, name, value)
    }

    pub(crate) fn read_text(key: &str, name: &str) -> Result<Option<String>, String> {
        read_text_in(HKEY_CURRENT_USER, key, name)
    }

    pub(crate) fn write_text(key: &str, name: &str, value: Option<&str>) -> Result<(), String> {
        write_text_in(HKEY_CURRENT_USER, key, name, value)
    }

    pub(crate) fn delete_key(key: &str) -> Result<(), String> {
        delete_key_in(HKEY_CURRENT_USER, key)
    }

    // ------------------------------------------------------------ Catalog engine
    //
    // One engine for every tweak in `afla_core::tweaks::CATALOG`: a list of
    // registry values, saved before, written, compared and put back. `user` is
    // the hive behind `Root::User`; `Root::Machine` is always HKLM.

    fn at(op: &RegOp, user: HKEY) -> HKEY {
        match op.root {
            Root::User => user,
            Root::Machine => HKEY_LOCAL_MACHINE,
        }
    }

    const MISMATCH: &str = "saved values do not match";

    fn read_op(op: &RegOp, user: HKEY) -> Result<SavedValue, String> {
        Ok(match op.on {
            RegKind::Dword(_) => SavedValue::Dword {
                value: read_dword_in(at(op, user), op.path, op.name)?,
            },
            RegKind::Str(_) => SavedValue::Str {
                value: read_text_in(at(op, user), op.path, op.name)?,
            },
        })
    }

    fn write_kind(op: &RegOp, user: HKEY, kind: Option<RegKind>) -> Result<(), String> {
        match kind {
            Some(RegKind::Dword(value)) => {
                write_dword_in(at(op, user), op.path, op.name, Some(value))
            }
            Some(RegKind::Str(value)) => write_text_in(at(op, user), op.path, op.name, Some(value)),
            None => write_dword_in(at(op, user), op.path, op.name, None),
        }
    }

    fn write_saved(op: &RegOp, user: HKEY, saved: &SavedValue) -> Result<(), String> {
        match (op.on, saved) {
            (RegKind::Dword(_), SavedValue::Dword { value }) => {
                write_dword_in(at(op, user), op.path, op.name, *value)
            }
            (RegKind::Str(_), SavedValue::Str { value }) => {
                write_text_in(at(op, user), op.path, op.name, value.as_deref())
            }
            _ => Err(MISMATCH.to_string()),
        }
    }

    fn catalog_applied(tweak: &CatalogTweak, user: HKEY) -> Result<bool, String> {
        for op in tweak.ops {
            let matches = match (op.on, read_op(op, user)?) {
                (RegKind::Dword(want), SavedValue::Dword { value }) => value == Some(want),
                (RegKind::Str(want), SavedValue::Str { value }) => value.as_deref() == Some(want),
                _ => false,
            };
            if !matches {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Saved values: first whether the tweak's key existed (when it has one that
    /// undo may delete), then one value per operation.
    fn catalog_snapshot(tweak: &CatalogTweak, user: HKEY) -> Result<Vec<SavedValue>, String> {
        let mut saved = Vec::new();
        if let Some(key) = tweak.undo_deletes_key {
            saved.push(SavedValue::KeyExisted {
                existed: key_exists_in(user, key)?,
            });
        }
        for op in tweak.ops {
            saved.push(read_op(op, user)?);
        }
        Ok(saved)
    }

    fn catalog_apply(tweak: &CatalogTweak, user: HKEY) -> Result<(), String> {
        for op in tweak.ops {
            write_kind(op, user, Some(op.on))?;
        }
        Ok(())
    }

    /// A policy key that undo left empty is deleted: the tweak created it, or it
    /// held nothing that worked. Only below `Software\Policies`, where an empty
    /// key has no effect; other keys stay.
    fn drop_empty_policy_keys(tweak: &CatalogTweak, user: HKEY) -> Result<(), String> {
        for op in tweak.ops.iter().filter(|op| op.is_policy()) {
            delete_key_if_empty_in(at(op, user), op.path)?;
        }
        Ok(())
    }

    /// The saved state, exactly: absent values deleted, a key that was not there
    /// deleted again.
    fn catalog_put_back(
        tweak: &CatalogTweak,
        user: HKEY,
        saved: &[SavedValue],
    ) -> Result<(), String> {
        let (existed, values) = match (tweak.undo_deletes_key, saved.split_first()) {
            (None, _) => (true, saved),
            (Some(_), Some((SavedValue::KeyExisted { existed }, rest))) => (*existed, rest),
            _ => return Err(MISMATCH.to_string()),
        };
        if values.len() != tweak.ops.len() {
            return Err(MISMATCH.to_string());
        }
        for (op, value) in tweak.ops.iter().zip(values) {
            write_saved(op, user, value)?;
        }
        drop_empty_policy_keys(tweak, user)?;
        match tweak.undo_deletes_key {
            Some(key) if !existed => delete_key_in(user, key),
            _ => Ok(()),
        }
    }

    /// The "switched off" state, when there is no usable original.
    fn catalog_unapply(tweak: &CatalogTweak, user: HKEY) -> Result<(), String> {
        for op in tweak.ops {
            write_kind(op, user, op.off)?;
        }
        drop_empty_policy_keys(tweak, user)?;
        match tweak.undo_deletes_key {
            Some(key) => delete_key_in(user, key),
            None => Ok(()),
        }
    }

    /// Puts the saved values of a catalog tweak back exactly, even when they were
    /// already the optimized ones (`restore` would switch those off). Used by
    /// `--selftest-tweaks`.
    pub fn restore_exact(id: TweakId, saved: &[SavedValue]) -> Result<(), String> {
        let tweak = catalog(id).ok_or("not a catalog tweak")?;
        catalog_put_back(tweak, HKEY_CURRENT_USER, saved)
    }

    // ------------------------------------------------------------ Another user's hive
    //
    // The resident runs with the administrator and must never write its own
    // HKCU (TRD §4.3): the user's values go to `HKU\<SID>`.

    /// `HKU\<sid>`, open for reading and writing; closed when dropped.
    struct UserHive(HKEY);

    impl UserHive {
        fn open(sid: &str) -> Result<Self, String> {
            if sid.is_empty() || !sid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Err("invalid SID".into());
            }
            let sid_w = HSTRING::from(sid);
            let mut handle = HKEY::default();
            let status = unsafe {
                RegOpenKeyExW(
                    HKEY_USERS,
                    PCWSTR(sid_w.as_ptr()),
                    None,
                    KEY_READ | KEY_WRITE,
                    &mut handle,
                )
            };
            check(status, sid)?;
            Ok(Self(handle))
        }
    }

    impl Drop for UserHive {
        fn drop(&mut self) {
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    fn catalog_for(id: TweakId) -> Result<&'static CatalogTweak, String> {
        catalog(id).ok_or_else(|| "not a catalog tweak".to_string())
    }

    /// Like `is_applied`, for the user with this SID.
    pub fn is_applied_for(id: TweakId, sid: &str) -> Result<bool, String> {
        catalog_applied(catalog_for(id)?, UserHive::open(sid)?.0)
    }

    /// Like `snapshot`, for the user with this SID.
    pub fn snapshot_for(id: TweakId, sid: &str) -> Result<Vec<SavedValue>, String> {
        catalog_snapshot(catalog_for(id)?, UserHive::open(sid)?.0)
    }

    /// Like `apply`, for the user with this SID.
    pub fn apply_for(id: TweakId, sid: &str) -> Result<(), String> {
        catalog_apply(catalog_for(id)?, UserHive::open(sid)?.0)
    }

    /// Whether the tweak means something on this PC: the Office one only with
    /// Office installed (Click-to-Run, or MSI in 64 or 32 bit), or already on
    /// so it can still be undone.
    pub fn on_this_pc(id: TweakId) -> bool {
        match id {
            TweakId::OfficeTelemetry => {
                [
                    r"SOFTWARE\Microsoft\Office\ClickToRun",
                    r"SOFTWARE\Microsoft\Office\16.0\Common\InstallRoot",
                    r"SOFTWARE\WOW6432Node\Microsoft\Office\16.0\Common\InstallRoot",
                ]
                .iter()
                .any(|key| key_exists_in(HKEY_LOCAL_MACHINE, key) == Ok(true))
                    || is_applied(id) == Ok(true)
            }
            _ => true,
        }
    }

    /// Like `restore`, for the user with this SID.
    pub fn restore_for(id: TweakId, sid: &str, saved: Option<&[SavedValue]>) -> Result<(), String> {
        let tweak = catalog_for(id)?;
        let hive = UserHive::open(sid)?;
        if let Some(saved) = saved {
            catalog_put_back(tweak, hive.0, saved)?;
        }
        if catalog_applied(tweak, hive.0)? {
            catalog_unapply(tweak, hive.0)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ System parameters

    fn save_flags() -> SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS {
        SPIF_UPDATEINIFILE | SPIF_SENDCHANGE
    }

    fn menu_delay() -> Result<u32, String> {
        let mut value = 0u32;
        unsafe {
            SystemParametersInfoW(
                SPI_GETMENUSHOWDELAY,
                0,
                Some(&mut value as *mut u32 as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(|error| error.message())?;
        Ok(value)
    }

    fn set_menu_delay(ms: u32) -> Result<(), String> {
        unsafe { SystemParametersInfoW(SPI_SETMENUSHOWDELAY, ms, None, save_flags()) }
            .map_err(|error| error.message())
    }

    fn window_animation() -> Result<i32, String> {
        let mut info = ANIMATIONINFO {
            cbSize: size_of::<ANIMATIONINFO>() as u32,
            iMinAnimate: 0,
        };
        unsafe {
            SystemParametersInfoW(
                SPI_GETANIMATION,
                info.cbSize,
                Some(&mut info as *mut ANIMATIONINFO as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(|error| error.message())?;
        Ok(info.iMinAnimate)
    }

    fn set_window_animation(on: i32) -> Result<(), String> {
        let mut info = ANIMATIONINFO {
            cbSize: size_of::<ANIMATIONINFO>() as u32,
            iMinAnimate: on,
        };
        unsafe {
            SystemParametersInfoW(
                SPI_SETANIMATION,
                info.cbSize,
                Some(&mut info as *mut ANIMATIONINFO as *mut _),
                save_flags(),
            )
        }
        .map_err(|error| error.message())
    }

    fn mouse() -> Result<[i32; 3], String> {
        let mut values = [0i32; 3];
        unsafe {
            SystemParametersInfoW(
                SPI_GETMOUSE,
                0,
                Some(values.as_mut_ptr() as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(|error| error.message())?;
        Ok(values)
    }

    fn set_mouse(mut values: [i32; 3]) -> Result<(), String> {
        unsafe {
            SystemParametersInfoW(
                SPI_SETMOUSE,
                0,
                Some(values.as_mut_ptr() as *mut _),
                save_flags(),
            )
        }
        .map_err(|error| error.message())
    }

    // ------------------------------------------------------------ Tweaks

    /// True when the tweak is in its optimized state, whoever applied it.
    pub fn is_applied(id: TweakId) -> Result<bool, String> {
        Ok(match id {
            // Windows 11 turns Game Mode on unless the value says 0.
            TweakId::GameMode => read_dword(GAME_BAR, "AutoGameModeEnabled")? != Some(0),
            TweakId::GameDvr => {
                read_dword(GAME_CONFIG, "GameDVR_Enabled")? == Some(0)
                    && read_dword(GAME_DVR, "AppCaptureEnabled")? == Some(0)
            }
            TweakId::MenuDelay => menu_delay()? <= MENU_DELAY_FAST,
            TweakId::WindowAnimations => window_animation()? == 0,
            TweakId::StartupDelay => read_dword(SERIALIZE, "StartupDelayInMSec")? == Some(0),
            TweakId::PointerPrecision => mouse()?[2] == 0,
            _ => catalog_applied(catalog(id).ok_or("unknown tweak")?, HKEY_CURRENT_USER)?,
        })
    }

    /// The current values, saved before applying so they can be put back.
    pub fn snapshot(id: TweakId) -> Result<Vec<SavedValue>, String> {
        let dword = |key, name| -> Result<SavedValue, String> {
            Ok(SavedValue::Dword {
                value: read_dword(key, name)?,
            })
        };
        Ok(match id {
            TweakId::GameMode => vec![dword(GAME_BAR, "AutoGameModeEnabled")?],
            TweakId::GameDvr => vec![
                dword(GAME_CONFIG, "GameDVR_Enabled")?,
                dword(GAME_DVR, "AppCaptureEnabled")?,
            ],
            TweakId::MenuDelay => vec![SavedValue::Number {
                value: menu_delay()? as i64,
            }],
            TweakId::WindowAnimations => vec![SavedValue::Number {
                value: window_animation()? as i64,
            }],
            TweakId::StartupDelay => vec![dword(SERIALIZE, "StartupDelayInMSec")?],
            TweakId::PointerPrecision => vec![SavedValue::Mouse { values: mouse()? }],
            _ => catalog_snapshot(catalog(id).ok_or("unknown tweak")?, HKEY_CURRENT_USER)?,
        })
    }

    pub fn apply(id: TweakId) -> Result<(), String> {
        match id {
            TweakId::GameMode => write_dword(GAME_BAR, "AutoGameModeEnabled", Some(1)),
            TweakId::GameDvr => {
                write_dword(GAME_CONFIG, "GameDVR_Enabled", Some(0))?;
                write_dword(GAME_DVR, "AppCaptureEnabled", Some(0))
            }
            TweakId::MenuDelay => set_menu_delay(MENU_DELAY_FAST),
            TweakId::WindowAnimations => set_window_animation(0),
            TweakId::StartupDelay => write_dword(SERIALIZE, "StartupDelayInMSec", Some(0)),
            TweakId::PointerPrecision => set_mouse([0, 0, 0]),
            _ => catalog_apply(catalog(id).ok_or("unknown tweak")?, HKEY_CURRENT_USER),
        }
    }

    /// The "switched off" state, used when there is no saved original or the
    /// original was already optimized.
    fn unapply(id: TweakId) -> Result<(), String> {
        match id {
            TweakId::GameMode => write_dword(GAME_BAR, "AutoGameModeEnabled", Some(0)),
            TweakId::GameDvr => {
                write_dword(GAME_CONFIG, "GameDVR_Enabled", Some(1))?;
                write_dword(GAME_DVR, "AppCaptureEnabled", Some(1))
            }
            TweakId::MenuDelay => set_menu_delay(MENU_DELAY_DEFAULT as u32),
            TweakId::WindowAnimations => set_window_animation(1),
            TweakId::StartupDelay => write_dword(SERIALIZE, "StartupDelayInMSec", None),
            TweakId::PointerPrecision => set_mouse(MOUSE_DEFAULT),
            _ => catalog_unapply(catalog(id).ok_or("unknown tweak")?, HKEY_CURRENT_USER),
        }
    }

    fn put_back(id: TweakId, saved: &[SavedValue]) -> Result<(), String> {
        if let Some(tweak) = catalog(id) {
            return catalog_put_back(tweak, HKEY_CURRENT_USER, saved);
        }
        let dword = |index: usize| match saved.get(index) {
            Some(SavedValue::Dword { value }) => Ok(*value),
            _ => Err("saved values do not match".to_string()),
        };
        let number = || match saved.first() {
            Some(SavedValue::Number { value }) => Ok(*value),
            _ => Err("saved values do not match".to_string()),
        };
        match id {
            TweakId::GameMode => write_dword(GAME_BAR, "AutoGameModeEnabled", dword(0)?),
            TweakId::GameDvr => {
                write_dword(GAME_CONFIG, "GameDVR_Enabled", dword(0)?)?;
                write_dword(GAME_DVR, "AppCaptureEnabled", dword(1)?)
            }
            TweakId::MenuDelay => set_menu_delay(number()?.clamp(0, 4000) as u32),
            TweakId::WindowAnimations => set_window_animation(number()?.clamp(0, 1) as i32),
            TweakId::StartupDelay => write_dword(SERIALIZE, "StartupDelayInMSec", dword(0)?),
            TweakId::PointerPrecision => match saved.first() {
                Some(SavedValue::Mouse { values }) => set_mouse(*values),
                _ => Err("saved values do not match".to_string()),
            },
            // Catalog tweaks returned above.
            _ => Err("saved values do not match".to_string()),
        }
    }

    /// Undoes a tweak: puts back the saved original values, or switches it off
    /// when there are none (or when the original was already optimized).
    pub fn restore(id: TweakId, saved: Option<&[SavedValue]>) -> Result<(), String> {
        if let Some(saved) = saved {
            put_back(id, saved)?;
        }
        if is_applied(id)? {
            unapply(id)?;
        }
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Read-only: checks that every tweak's state and values can be read.
    #[test]
    fn reads_every_tweak() {
        for id in TweakId::ALL {
            is_applied(id).unwrap();
            assert!(!snapshot(id).unwrap().is_empty());
        }
    }
}
