//! What the home page's advice needs and no other page reads. Read only, no
//! administrator.

#[cfg(windows)]
pub use imp::{card_degrees, drive_health, power_saving, restart_waiting, slow_cable};

use afla_core::ProcessInfo;

/// The program that uses half of an almost full memory. The programs are
/// looked at only when it is.
pub fn memory_app() -> Option<Option<(String, u64)>> {
    let mut system = sysinfo::System::new().ok()?;
    system.refresh_memory();
    let memory = afla_core::MemoryReading {
        used_bytes: system.used_memory(),
        total_bytes: system.total_memory(),
    };
    if memory.total_bytes == 0 {
        return None;
    }
    if memory.used_percent() < afla_core::health::MEMORY_FULL_PERCENT {
        return Some(None);
    }
    let processes: Vec<ProcessInfo> = crate::Sampler::for_processes().ok()?.sample().processes;
    Some(afla_core::advice::memory_app(memory, &processes))
}

/// Whether this is an ASUS laptop, which G-Helper is made for.
pub fn asus_laptop() -> bool {
    static FOUND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FOUND.get_or_init(|| crate::drivers::laptop() && asus())
}

fn asus() -> bool {
    #[cfg(windows)]
    let maker =
        crate::installed::machine_text(r"HARDWARE\DESCRIPTION\System\BIOS", "SystemManufacturer");
    #[cfg(not(windows))]
    let maker: Option<String> = None;
    maker.is_some_and(|maker| maker.to_uppercase().starts_with("ASUS"))
}

/// Whether G-Helper is on this ASUS laptop, none on the other PCs. It has no
/// installer: it is there when WinGet put it, or when it is open.
pub fn g_helper() -> Option<bool> {
    if !asus_laptop() {
        return None;
    }
    let by_winget = [
        ("LOCALAPPDATA", r"Microsoft\WinGet\Packages"),
        ("ProgramFiles", r"WinGet\Packages"),
    ]
    .into_iter()
    .filter_map(|(root, folder)| {
        std::fs::read_dir(std::path::Path::new(&std::env::var_os(root)?).join(folder)).ok()
    })
    .flatten()
    .flatten()
    .any(|entry| {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        name.starts_with(afla_core::winget::G_HELPER)
    });
    Some(by_winget || open_now("GHelper.exe"))
}

fn open_now(exe: &str) -> bool {
    let Ok(mut system) = sysinfo::System::new() else {
        return false;
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    system
        .processes()
        .values()
        .any(|process| process.name().eq_ignore_ascii_case(exe))
}

#[cfg(windows)]
mod imp {
    use afla_core::advice::DriveHealth;
    use afla_core::network::Medium;
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    /// What each drive says of itself.
    pub fn drive_health() -> Option<Vec<DriveHealth>> {
        crate::events::physical_disks()
            .ok()
            .filter(|drives| !drives.is_empty())
    }

    /// Whether Windows saves power with the PC plugged in; on battery it is
    /// meant to, so it counts as no.
    pub fn power_saving() -> Option<bool> {
        /// Windows' "Power saver" plan.
        const SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
        /// "Best power efficiency", over the plan in use.
        const EFFICIENT: &str = "961cc777-2547-4f9d-8174-7d86181b8a7a";
        const ON_BATTERY: u8 = 0;
        let mut status = SYSTEM_POWER_STATUS::default();
        // SAFETY: the status lives until the call returns.
        unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
        if status.ACLineStatus == ON_BATTERY {
            return Some(false);
        }
        let plans = crate::power::plans().ok()?;
        let plan = plans.iter().find(|plan| plan.active)?;
        let over = crate::installed::machine_text(
            r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes",
            "ActiveOverlayAcPowerScheme",
        );
        // The last one: Windows' energy saver.
        Some(
            plan.id.eq_ignore_ascii_case(SAVER)
                || over.is_some_and(|over| over.eq_ignore_ascii_case(EFFICIENT))
                || status.SystemStatusFlag == 1,
        )
    }

    /// Whether an update of Windows waits for a restart.
    pub fn restart_waiting() -> Option<bool> {
        for key in [
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending",
        ] {
            if crate::tweaks::machine_key_exists(key).ok()? {
                return Some(true);
            }
        }
        Some(false)
    }

    /// The connection in use when it goes through a cable at 100 Mbps. A real
    /// card only: some virtual ones always say 100.
    pub fn slow_cable() -> Option<String> {
        const FAST_ETHERNET: u64 = 100_000_000;
        let link = crate::network::link();
        let slow = link.medium == Medium::Cable && link.speed == FAST_ETHERNET;
        (slow && crate::network::cards().contains(&link.adapter.to_lowercase()))
            .then_some(link.name)
    }

    /// The hottest graphics card now, 0 when it is asleep or has no sensor;
    /// none when no card answers.
    pub fn card_degrees() -> Option<f64> {
        crate::sensors::card_degrees()
            .into_iter()
            .max_by(f64::total_cmp)
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    #[ignore = "reads this PC"]
    fn what_this_pc_says() {
        let since = std::time::Instant::now();
        let lap = |what: &str, found: String| println!("{:?} {what}: {found}", since.elapsed());
        lap("drives", format!("{:?}", super::drive_health()));
        lap("saving", format!("{:?}", super::power_saving()));
        lap("restart", format!("{:?}", super::restart_waiting()));
        lap("cable", format!("{:?}", super::slow_cable()));
        lap("card", format!("{:?}", super::card_degrees()));
        lap("memory", format!("{:?}", super::memory_app()));
        lap("G-Helper", format!("{:?}", super::g_helper()));
        let count = crate::startup::list()
            .iter()
            .filter(|one| one.enabled)
            .count();
        lap("startup", count.to_string());
        let found = crate::events::reliability().unwrap();
        lap("reliability", found.records.len().to_string());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let failures = afla_core::advice::failures(&found.records, now);
        lap("failures", format!("{failures:?}"));
    }
}
