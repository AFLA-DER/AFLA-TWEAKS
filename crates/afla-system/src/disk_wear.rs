//! How worn the drives are. NVMe drives say it to anyone who asks; the others
//! only to the administrator, so the resident reads them. Read only.

pub use imp::read;

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    use afla_core::disk_wear::DiskWear;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::IOCTL_STORAGE_QUERY_PROPERTY;
    use windows::core::HSTRING;

    /// Every drive of the PC; as the administrator also what only it may read.
    pub fn read() -> Result<Vec<DiskWear>, String> {
        let mut disks = crate::events::disks()?;
        for disk in &mut disks {
            if let Some(page) = nvme_health(disk.number) {
                disk.read_nvme(&page);
            }
        }
        if disks.iter().any(|disk| disk.used.is_none())
            && crate::processes::is_elevated()
            && let Ok(counters) = crate::events::disk_counters()
        {
            for disk in &mut disks {
                let same = |other: &&DiskWear| other.number == disk.number;
                if let Some(other) = counters.iter().find(same) {
                    disk.fill(other);
                }
            }
        }
        Ok(disks)
    }

    /// An NVMe drive's health page; `None` for the other drives.
    fn nvme_health(number: u32) -> Option<Vec<u8>> {
        const PAGE: usize = 512;
        // STORAGE_PROPERTY_QUERY without its data, and the
        // STORAGE_PROTOCOL_SPECIFIC_DATA after it.
        const HEAD: usize = 8;
        const PROTOCOL: usize = 40;
        const DEVICE_PROTOCOL_SPECIFIC: u32 = 50;
        const NVME: u32 = 3;
        const LOG_PAGE: u32 = 2;
        const HEALTH: u32 = 2;
        let mut buffer = vec![0u8; HEAD + PROTOCOL + PAGE];
        let question = [
            DEVICE_PROTOCOL_SPECIFIC,
            0,
            NVME,
            LOG_PAGE,
            HEALTH,
            0,
            PROTOCOL as u32,
            PAGE as u32,
        ];
        for (place, value) in buffer.as_chunks_mut::<4>().0.iter_mut().zip(question) {
            *place = value.to_le_bytes();
        }
        let path = HSTRING::from(format!(r"\\.\PhysicalDrive{number}"));
        // SAFETY: opened to ask only, neither to read nor to write; the buffer
        // is as long as Windows is told, and the handle is closed here.
        let answered = unsafe {
            let drive: HANDLE = CreateFileW(
                &path,
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
            .ok()?;
            let mut came = 0u32;
            let length = buffer.len() as u32;
            let answered = DeviceIoControl(
                drive,
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some(buffer.as_ptr().cast::<c_void>()),
                length,
                Some(buffer.as_mut_ptr().cast::<c_void>()),
                length,
                Some(&mut came),
                None,
            );
            let _ = CloseHandle(drive);
            answered.is_ok() && came as usize >= buffer.len()
        };
        answered.then(|| buffer.split_off(HEAD + PROTOCOL))
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn read() -> Result<Vec<afla_core::disk_wear::DiskWear>, String> {
        Err("Windows only".into())
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    #[ignore = "reads this PC"]
    fn what_the_drives_say() {
        println!("{:#?}", super::read());
    }
}
