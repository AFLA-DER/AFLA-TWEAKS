//! Reads, applies and undoes the tweaks listed in `afla_core::tweaks`.
//!
//! The window changes the current user's settings (HKEY_CURRENT_USER and
//! SystemParametersInfo). The `*_for` functions take a user SID and also write
//! HKLM: only the resident, with the administrator, calls them.

use afla_core::tweaks::{CARD, CatalogTweak, RegOp, SavedValue, TweakId, catalog};
use std::sync::Mutex;

/// Registry key and value, or system setting, behind a tweak (shown in Pro mode).
pub fn technical(id: TweakId) -> String {
    catalog(id).map(CatalogTweak::technical).unwrap_or_default()
}

/// The catalog's tweak with this PC's network cards in the paths that need
/// one. While it is on they are the cards it was turned on for (the emergency
/// kit's), so a card added later doesn't make it look off and undo finds
/// every original. Without a card the paths stay as they are.
/// It reads a file: not for something drawn all the time.
pub fn here(id: TweakId) -> Option<&'static CatalogTweak> {
    let tweak = catalog(id)?;
    if !tweak.ops.iter().any(|op| op.path.contains(CARD)) {
        return Some(tweak);
    }
    let kit = crate::admin_tweaks::read_kit(&crate::recovery::kit_dir());
    let mut cards: Vec<String> = Vec::new();
    for entry in kit.entries.iter().filter(|entry| entry.tweak == id.key()) {
        let card = entry.path.rsplit('\\').next().unwrap_or_default();
        if !cards.iter().any(|known| known == card) {
            cards.push(card.to_string());
        }
    }
    // A failed read keeps the card: its original must not be lost.
    let exists = |card: &str| {
        let key = tweak.ops[0].path.replace(CARD, card);
        imp::machine_key_exists(&key).unwrap_or(true)
    };
    let cards = cards_to_use(cards, exists, crate::network::cards());
    Some(with_cards(tweak, cards))
}

/// The kit's cards that Windows still knows; with none of them in the PC now
/// also those that are, or the tweak would act on cards no longer there.
fn cards_to_use(
    mut kit: Vec<String>,
    exists: impl Fn(&str) -> bool,
    present: Vec<String>,
) -> Vec<String> {
    kit.retain(|card| exists(card));
    if !kit.iter().any(|card| present.contains(card)) {
        kit.extend(present);
    }
    kit
}

/// The tweak's values once per card. The catalog is made of texts that last
/// as long as the program, so each different list of cards is kept: there is
/// one, and a new one only when a card comes or goes.
fn with_cards(tweak: &'static CatalogTweak, cards: Vec<String>) -> &'static CatalogTweak {
    type Known = (TweakId, Vec<String>, &'static CatalogTweak);
    static KNOWN: Mutex<Vec<Known>> = Mutex::new(Vec::new());
    if cards.is_empty() {
        return tweak;
    }
    let mut known = KNOWN.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((.., placed)) = known
        .iter()
        .find(|(id, of, _)| *id == tweak.id && *of == cards)
    {
        return placed;
    }
    let mut ops = Vec::new();
    for card in &cards {
        ops.extend(tweak.ops.iter().map(|op| RegOp {
            path: op.path.replace(CARD, card).leak(),
            ..*op
        }));
    }
    let placed: &'static CatalogTweak = Box::leak(Box::new(CatalogTweak {
        ops: ops.leak(),
        ..*tweak
    }));
    known.push((tweak.id, cards, placed));
    placed
}

/// Turns hibernation on or off, with its file, as Windows documents it.
#[cfg(windows)]
fn set_hibernation(on: bool) -> Result<(), String> {
    let exe = crate::drivers::system32("powercfg.exe");
    let args = ["/hibernate", if on { "on" } else { "off" }];
    let within = std::time::Duration::from_secs(120);
    crate::cleanup::run_to_end(&exe, None, &args, within).map(|_| ())
}

/// Registry helpers shared with the installer (HKCU only).
#[cfg(windows)]
pub(crate) use imp::{
    delete_key, delete_key_in, machine_key_exists, read_dword, read_dword_in, read_text,
    read_text_in, write_dword, write_dword_in, write_text, write_text_in,
};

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
    use afla_core::tweaks::{RegKind, Root, SystemParam};
    use windows::Win32::Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HLOCAL, LocalFree, WIN32_ERROR,
    };
    use windows::Win32::System::Power::{
        GetPwrCapabilities, PowerGetActiveScheme, PowerReadACValueIndex, PowerSetActiveScheme,
        PowerWriteACValueIndex, SYSTEM_POWER_CAPABILITIES,
    };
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
    use windows::core::{GUID, HSTRING, PCWSTR};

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

    pub(crate) fn read_dword_in(base: HKEY, key: &str, name: &str) -> Result<Option<u32>, String> {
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

    /// Whether a key of `HKEY_LOCAL_MACHINE` is there.
    pub(crate) fn machine_key_exists(key: &str) -> Result<bool, String> {
        key_exists_in(HKEY_LOCAL_MACHINE, key)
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

    pub(crate) fn read_dword(key: &str, name: &str) -> Result<Option<u32>, String> {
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
    // registry values and system settings, saved before, written, compared and
    // put back. `user` is the hive behind `Root::User`; `Root::Machine` is
    // always HKLM. System settings are always the current user's: the
    // `*_for` functions refuse tweaks that have them.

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
        let ops = (tweak.ops.iter())
            .map(|op| Ok(op.is_on(&read_op(op, user)?)))
            .collect::<Result<Vec<_>, String>>()?;
        if !tweak.is_on(&ops) {
            return Ok(false);
        }
        for param in tweak.params {
            if !param.is_on(&read_param(param)?) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Saved values: first whether the tweak's key existed (when it has one that
    /// undo may delete), then one value per operation, then one per system
    /// setting (see `CatalogTweak::saved_parts`).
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
        for param in tweak.params {
            saved.push(read_param(param)?);
        }
        Ok(saved)
    }

    fn catalog_apply(tweak: &CatalogTweak, user: HKEY) -> Result<(), String> {
        for op in tweak.ops {
            write_kind(op, user, Some(op.on))?;
        }
        for param in tweak.params {
            write_param(param, true)?;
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
        let parts = tweak.saved_parts(saved).ok_or(MISMATCH)?;
        for (op, value) in tweak.ops.iter().zip(parts.values) {
            write_saved(op, user, value)?;
        }
        for (param, value) in tweak.params.iter().zip(parts.params) {
            write_param_saved(param, value)?;
        }
        drop_empty_policy_keys(tweak, user)?;
        match tweak.undo_deletes_key {
            Some(key) if !parts.key_existed => delete_key_in(user, key),
            _ => Ok(()),
        }
    }

    /// The "switched off" state, when there is no usable original.
    fn catalog_unapply(tweak: &CatalogTweak, user: HKEY) -> Result<(), String> {
        for op in tweak.ops {
            write_kind(op, user, op.off)?;
        }
        for param in tweak.params {
            write_param(param, false)?;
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
        catalog_put_back(tweak(id)?, HKEY_CURRENT_USER, saved)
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

    /// A tweak for another user's hive: never one with system settings,
    /// which SystemParametersInfo would change for the resident's own user.
    fn catalog_for(id: TweakId) -> Result<&'static CatalogTweak, String> {
        match here(id) {
            Some(tweak) if tweak.ops.iter().any(|op| op.path.contains(CARD)) => {
                Err("no network card".to_string())
            }
            Some(tweak) if tweak.params.is_empty() => Ok(tweak),
            Some(_) => Err("system settings change only in the window".to_string()),
            None => Err("not a catalog tweak".to_string()),
        }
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
        let (tweak, hive) = (catalog_for(id)?, UserHive::open(sid)?);
        // First, while Windows still finds something to change.
        if id == TweakId::Hibernation {
            set_hibernation(false)?;
        }
        if id == TweakId::ShortcutArrow {
            crate::shortcut_arrow::write_icon(&crate::recovery::kit_dir())?;
        }
        if id == TweakId::NativeSsd {
            crate::native_ssd::prepare_safe_mode()?;
        }
        catalog_apply(tweak, hive.0)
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
            // `is_applied` first: without hibernation Windows may say it can't.
            TweakId::Hibernation => is_applied(id) == Ok(true) || can_hibernate(),
            TweakId::NativeSsd => crate::native_ssd::has_nvme() || is_applied(id) == Ok(true),
            TweakId::TcpDelays => {
                here(id).is_some_and(|tweak| !tweak.ops.iter().any(|op| op.path.contains(CARD)))
            }
            // A setting this PC's power plans don't have (no Wi-Fi, some
            // laptops) can't be changed.
            TweakId::UsbSuspend | TweakId::PciePower | TweakId::DiskSleep | TweakId::WifiPower => {
                is_applied(id).is_ok()
            }
            _ => true,
        }
    }

    /// Whether the hardware has the hibernation state (S4).
    fn can_hibernate() -> bool {
        let mut found = SYSTEM_POWER_CAPABILITIES::default();
        // SAFETY: a plain structure Windows fills before returning.
        let read = unsafe { GetPwrCapabilities(&mut found) };
        read && found.SystemS4
    }

    /// Like `restore`, for the user with this SID.
    pub fn restore_for(id: TweakId, sid: &str, saved: Option<&[SavedValue]>) -> Result<(), String> {
        let tweak = catalog_for(id)?;
        let hive = UserHive::open(sid)?;
        if id == TweakId::Hibernation {
            set_hibernation(true)?;
        }
        if let Some(saved) = saved {
            catalog_put_back(tweak, hive.0, saved)?;
        }
        if catalog_applied(tweak, hive.0)? {
            catalog_unapply(tweak, hive.0)?;
        }
        if id == TweakId::ShortcutArrow {
            crate::shortcut_arrow::remove_unused_icon(&crate::recovery::kit_dir());
        }
        if id == TweakId::NativeSsd {
            crate::native_ssd::forget_safe_mode()?;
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

    /// The power plan in use.
    fn active_plan() -> Result<GUID, String> {
        let mut plan: *mut GUID = std::ptr::null_mut();
        // SAFETY: Windows allocates the GUID, read once and freed below.
        unsafe {
            check(PowerGetActiveScheme(None, &mut plan), "power plan")?;
            let found = *plan;
            LocalFree(Some(HLOCAL(plan.cast())));
            Ok(found)
        }
    }

    /// A plan's value for when the PC is plugged in.
    fn plugged_in(plan: GUID, group: u128, setting: u128) -> Result<u32, String> {
        let (group, setting) = (GUID::from_u128(group), GUID::from_u128(setting));
        let mut value = 0u32;
        // SAFETY: the GUIDs and the number live until the call returns.
        let status = unsafe {
            PowerReadACValueIndex(None, Some(&plan), Some(&group), Some(&setting), &mut value)
        };
        check(status, "power setting")?;
        Ok(value)
    }

    fn set_plugged_in(plan: GUID, group: u128, setting: u128, value: u32) -> Result<(), String> {
        let (group, setting) = (GUID::from_u128(group), GUID::from_u128(setting));
        // SAFETY: the GUIDs live until the call returns.
        let status =
            unsafe { PowerWriteACValueIndex(None, &plan, Some(&group), Some(&setting), value) };
        check(WIN32_ERROR(status.0), "power setting")?;
        // A changed plan works once it is made active again.
        if active_plan()? == plan {
            // SAFETY: as above.
            check(
                unsafe { PowerSetActiveScheme(None, Some(&plan)) },
                "power plan",
            )?;
        }
        Ok(())
    }

    fn read_param(param: &SystemParam) -> Result<SavedValue, String> {
        Ok(match param {
            SystemParam::MenuShowDelay { .. } => SavedValue::Number {
                value: i64::from(menu_delay()?),
            },
            SystemParam::MinAnimate { .. } => SavedValue::Number {
                value: i64::from(window_animation()?),
            },
            SystemParam::Mouse { .. } => SavedValue::Mouse { values: mouse()? },
            SystemParam::PluggedIn { group, setting, .. } => {
                let plan = active_plan()?;
                SavedValue::Power {
                    value: plugged_in(plan, *group, *setting)?,
                    plan: format!("{:032x}", plan.to_u128()),
                }
            }
        })
    }

    /// The tweak's value (`on`), or the one for switching off.
    fn write_param(param: &SystemParam, on: bool) -> Result<(), String> {
        match *param {
            SystemParam::MenuShowDelay { on: fast, off } => {
                set_menu_delay(if on { fast } else { off })
            }
            SystemParam::MinAnimate { on: none, off } => {
                set_window_animation(if on { none } else { off })
            }
            SystemParam::Mouse { on: flat, off } => set_mouse(if on { flat } else { off }),
            SystemParam::PluggedIn {
                group,
                setting,
                on: awake,
                off,
                ..
            } => set_plugged_in(active_plan()?, group, setting, if on { awake } else { off }),
        }
    }

    fn write_param_saved(param: &SystemParam, saved: &SavedValue) -> Result<(), String> {
        match (param, saved) {
            (SystemParam::MenuShowDelay { .. }, SavedValue::Number { value }) => {
                set_menu_delay((*value).clamp(0, 4000) as u32)
            }
            (SystemParam::MinAnimate { .. }, SavedValue::Number { value }) => {
                set_window_animation((*value).clamp(0, 1) as i32)
            }
            (SystemParam::Mouse { .. }, SavedValue::Mouse { values }) => set_mouse(*values),
            (SystemParam::PluggedIn { group, setting, .. }, SavedValue::Power { plan, value }) => {
                let plan = u128::from_str_radix(plan, 16).map_err(|_| MISMATCH.to_string())?;
                set_plugged_in(GUID::from_u128(plan), *group, *setting, *value)
            }
            _ => Err(MISMATCH.to_string()),
        }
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

    fn tweak(id: TweakId) -> Result<&'static CatalogTweak, String> {
        here(id).ok_or_else(|| "unknown tweak".to_string())
    }

    /// True when the tweak is in its optimized state, whoever applied it.
    pub fn is_applied(id: TweakId) -> Result<bool, String> {
        catalog_applied(tweak(id)?, HKEY_CURRENT_USER)
    }

    /// The current values, saved before applying so they can be put back.
    pub fn snapshot(id: TweakId) -> Result<Vec<SavedValue>, String> {
        catalog_snapshot(tweak(id)?, HKEY_CURRENT_USER)
    }

    pub fn apply(id: TweakId) -> Result<(), String> {
        catalog_apply(tweak(id)?, HKEY_CURRENT_USER)
    }

    /// Undoes a tweak: puts back the saved original values, or switches it off
    /// when there are none (or when the original was already optimized).
    pub fn restore(id: TweakId, saved: Option<&[SavedValue]>) -> Result<(), String> {
        let tweak = tweak(id)?;
        if let Some(saved) = saved {
            catalog_put_back(tweak, HKEY_CURRENT_USER, saved)?;
        }
        if catalog_applied(tweak, HKEY_CURRENT_USER)? {
            catalog_unapply(tweak, HKEY_CURRENT_USER)?;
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

#[cfg(all(test, windows))]
mod power_tests {
    use super::*;

    #[test]
    fn a_tweak_of_the_network_cards_has_its_values_once_per_card() {
        let tweak = catalog(TweakId::TcpDelays).unwrap();
        let cards = || vec!["{A}".to_string(), "{B}".to_string()];
        let placed = with_cards(tweak, cards());
        let places: Vec<_> = placed
            .ops
            .iter()
            .map(|op| (op.path.rsplit('\\').next().unwrap(), op.name))
            .collect();
        assert_eq!(
            places,
            [
                ("{A}", "TcpAckFrequency"),
                ("{A}", "TcpNoDelay"),
                ("{B}", "TcpAckFrequency"),
                ("{B}", "TcpNoDelay"),
            ]
        );
        assert!(placed.needs_admin());
        // The same cards give the same tweak: nothing is made twice.
        assert!(std::ptr::eq(placed, with_cards(tweak, cards())));
        assert!(std::ptr::eq(tweak, with_cards(tweak, Vec::new())));
    }

    #[test]
    fn cards_that_left_the_pc_give_way_to_the_new_ones() {
        let list =
            |cards: &[&str]| -> Vec<String> { cards.iter().map(|card| card.to_string()).collect() };
        let known = |card: &str| card != "{gone}";
        // On: the kit's cards, even with a new one in the PC.
        let on = cards_to_use(list(&["{a}"]), known, list(&["{a}", "{b}"]));
        assert_eq!(on, ["{a}"]);
        // Its card no longer exists, or is unplugged and may come back.
        let gone = cards_to_use(list(&["{gone}"]), known, list(&["{b}"]));
        assert_eq!(gone, ["{b}"]);
        let unplugged = cards_to_use(list(&["{a}"]), known, list(&["{b}"]));
        assert_eq!(unplugged, ["{a}", "{b}"]);
        // Never on.
        assert_eq!(cards_to_use(Vec::new(), known, list(&["{b}"])), ["{b}"]);
    }

    /// Reads only: the four tweaks of 22/12/2026 on this PC.
    #[test]
    #[ignore]
    fn prints_the_newest_tweaks() {
        for id in [
            TweakId::NetworkThrottling,
            TweakId::TcpDelays,
            TweakId::OverlayPlanes,
            TweakId::Hibernation,
        ] {
            let (here, on) = (on_this_pc(id), is_applied(id));
            println!("{id:?}: here {here}, on {on:?}\n  {}", technical(id));
            println!("  {:?}", snapshot(id));
        }
    }

    /// Reads only: the settings of this PC's power plan.
    #[test]
    #[ignore]
    fn prints_the_plan_settings() {
        for tweak in afla_core::tweaks::CATALOG
            .iter()
            .filter(|tweak| !tweak.params.is_empty())
        {
            println!("{:?}: {:?}", tweak.id, snapshot(tweak.id));
        }
    }
}
