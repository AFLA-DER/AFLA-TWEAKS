//! What the native NVMe driver (`TweakId::NativeSsd`) needs besides its
//! registry values: Safe Mode must know the driver's class of disks, or a PC
//! that starts from an NVMe drive can't start it.

/// The keys below `SafeBoot`: the class of the disks the new driver shows, and
/// the driver itself.
#[cfg(any(windows, test))]
const SAFE_KEYS: [(&str, &str); 4] = [
    (
        r"SYSTEM\CurrentControlSet\Control\SafeBoot\Minimal\{75416E63-5912-4DFA-AE8F-3EFACCAFFB14}",
        "Storage Disks",
    ),
    (
        r"SYSTEM\CurrentControlSet\Control\SafeBoot\Network\{75416E63-5912-4DFA-AE8F-3EFACCAFFB14}",
        "Storage Disks",
    ),
    (
        r"SYSTEM\CurrentControlSet\Control\SafeBoot\Minimal\nvmedisk",
        "Driver",
    ),
    (
        r"SYSTEM\CurrentControlSet\Control\SafeBoot\Network\nvmedisk",
        "Driver",
    ),
];

/// Marks the keys the app made, so undo deletes those and no other.
#[cfg(windows)]
const OURS: &str = "AFLA TWEAKS";

#[cfg(windows)]
mod imp {
    use super::{OURS, SAFE_KEYS};
    use crate::tweaks::{
        delete_key_in, machine_key_exists, read_dword_in, write_dword_in, write_text_in,
    };
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

    /// How many devices a driver runs now.
    fn devices(driver: &str) -> u32 {
        let key = format!(r"SYSTEM\CurrentControlSet\Services\{driver}\Enum");
        read_dword_in(HKEY_LOCAL_MACHINE, &key, "Count")
            .ok()
            .flatten()
            .unwrap_or(0)
    }

    pub fn has_nvme() -> bool {
        devices("stornvme") > 0
    }

    pub fn in_use() -> bool {
        devices("nvmedisk") > 0
    }

    /// Fine where Windows already has the key: recent versions do, and don't
    /// let anyone write it.
    pub fn prepare_safe_mode() -> Result<(), String> {
        for (key, what) in SAFE_KEYS {
            if machine_key_exists(key)? {
                continue;
            }
            // The mark first: without it undo could not tell the key is ours.
            write_dword_in(HKEY_LOCAL_MACHINE, key, OURS, Some(1))?;
            write_text_in(HKEY_LOCAL_MACHINE, key, "", Some(what))?;
        }
        Ok(())
    }

    pub fn forget_safe_mode() -> Result<(), String> {
        for (key, _) in SAFE_KEYS {
            if read_dword_in(HKEY_LOCAL_MACHINE, key, OURS)? == Some(1) {
                delete_key_in(HKEY_LOCAL_MACHINE, key)?;
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn has_nvme() -> bool {
        false
    }
    pub fn in_use() -> bool {
        false
    }
}

/// An NVMe drive that Windows' own driver runs: behind Intel VMD or RST the
/// native driver changes nothing.
pub fn has_nvme() -> bool {
    imp::has_nvme()
}

/// The native driver runs a drive right now.
pub fn in_use() -> bool {
    imp::in_use()
}

#[cfg(windows)]
pub(crate) use imp::{forget_safe_mode, prepare_safe_mode};

#[cfg(test)]
mod tests {
    use super::SAFE_KEYS;

    #[test]
    fn both_safe_modes_get_the_class_and_the_driver() {
        for mode in ["Minimal", "Network"] {
            let of = SAFE_KEYS
                .iter()
                .filter(|(key, _)| key.contains(&format!(r"SafeBoot\{mode}\")))
                .count();
            assert_eq!(of, 2);
        }
    }

    /// Reads only.
    #[test]
    #[ignore]
    fn prints_this_pc() {
        println!("nvme {}, native {}", super::has_nvme(), super::in_use());
    }
}
