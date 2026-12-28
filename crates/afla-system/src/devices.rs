//! Phantom devices (PRD §6.3): devices Windows remembers but that are not
//! connected now, such as a USB stick or a monitor used once. Listing needs no
//! administrator; removing them does, so it runs in the resident, and only
//! for devices that are still phantoms when it runs. A removed device comes
//! back by itself the next time it is connected, with its driver installed
//! again; what Windows remembered about it (a COM port number, for example)
//! does not. It cannot be undone.

/// A device Windows remembers but that is not connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phantom {
    /// Windows' device instance ID, such as `USB\VID_0781&PID_5567\...`.
    pub id: String,
    /// The name Device Manager shows.
    pub name: String,
    /// The type Device Manager groups it under, in Windows' language.
    pub class: String,
}

/// Never listed, so never removed: devices made by software, not plugged
/// in (`ROOT`, `SWD`, `SW`, `UMB`, `HTREE` and buses named by a GUID); volumes,
/// including those of past shadow copies, which would read like restore
/// points; and Bluetooth ones, which show as phantoms while Bluetooth is off
/// and would lose their pairing.
const KEPT: [&str; 14] = [
    r"ROOT\",
    r"SWD\",
    r"SW\",
    "{",
    r"UMB\",
    r"STORAGE\VOLUMESNAPSHOT\",
    // A volume keeps the drive letter Windows gave an external disk.
    r"STORAGE\VOLUME\",
    r"HTREE\",
    r"BTH\",
    // Keyboards and mice on Bluetooth.
    r"HID\{",
    r"BTHENUM\",
    r"BTHLE\",
    r"BTHLEDEVICE\",
    r"BTHHFENUM\",
];

fn kept(id: &str) -> bool {
    let id = id.to_uppercase();
    KEPT.iter().any(|prefix| id.starts_with(prefix))
}

/// The phantom devices, sorted by type and name.
pub fn phantoms() -> Vec<Phantom> {
    let mut found = imp::phantoms();
    found.retain(|device| !kept(&device.id));
    found.sort_by(|a, b| (&a.class, &a.name).cmp(&(&b.class, &b.name)));
    found
}

/// The most devices one removal takes (the author's rule of 9/12/2026):
/// it bounds the time and what one wrong pick can cost.
pub const AT_ONCE: usize = 30;

/// Removes the devices among `ids` that are phantoms right now; any other ID
/// is ignored. Returns how many went and one line for each that failed.
pub fn remove(ids: &[String]) -> (usize, Vec<String>) {
    let now = phantoms();
    let mut removed = 0;
    let mut failed = Vec::new();
    for device in now.iter().filter(|device| ids.contains(&device.id)) {
        match imp::uninstall(&device.id) {
            Ok(()) => removed += 1,
            Err(error) => failed.push(format!("{}: {error}", device.name)),
        }
    }
    (removed, failed)
}

/// The connected devices with the driver each one uses.
pub fn with_drivers() -> Vec<afla_core::drivers::Device> {
    imp::with_drivers()
}

/// Where Windows keeps the connected devices with this first hardware ID
/// that someone turned off (`PCI\VEN_1002&DEV_1681\4&31F4EC98&0&0041`).
pub(crate) fn instances(id: &str) -> Vec<String> {
    imp::instances(id)
}

/// A connected device that Windows can't use. Without a driver Windows often
/// knows neither its name nor its type: Device Manager calls it unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub name: Option<String>,
    pub class: Option<String>,
    /// Its first hardware ID, which says what to look for: `ACPI\VEN_AMDI&DEV_0030`.
    pub id: String,
    /// Device Manager's number for it: 28 when the driver is missing.
    pub code: u32,
}

/// The connected devices marked in Device Manager, but for those someone
/// turned off there.
pub fn troubles() -> Vec<Trouble> {
    let mut found = imp::troubles();
    found.sort_by(|a, b| (&a.class, &a.name).cmp(&(&b.class, &b.name)));
    found
}

#[cfg(windows)]
pub(crate) use imp::{raw, texts};

#[cfg(windows)]
mod imp {
    use super::{Phantom, Trouble};
    use afla_core::drivers::{Device, device_ids, pci_place};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_DEVNODE_STATUS_FLAGS, CM_Get_DevNode_PropertyW, CM_Get_DevNode_Status, CM_PROB,
        CM_PROB_DISABLED, CR_NO_SUCH_DEVINST, CR_SUCCESS, DIGCF_ALLCLASSES, DIGCF_PRESENT,
        DN_HAS_PROBLEM, DiUninstallDevice, GUID_DEVCLASS_DISPLAY, HDEVINFO,
        SETUP_DI_REGISTRY_PROPERTY, SP_DEVINFO_DATA, SPDRP_CLASS, SPDRP_DEVICEDESC,
        SPDRP_FRIENDLYNAME, SetupDiCreateDeviceInfoList, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInfo, SetupDiGetClassDescriptionW, SetupDiGetClassDevsW,
        SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceRegistryPropertyW, SetupDiOpenDeviceInfoW,
    };
    use windows::Win32::Devices::Properties::{
        DEVPKEY_Device_BusReportedDeviceDesc, DEVPKEY_Device_CompatibleIds, DEVPKEY_Device_Driver,
        DEVPKEY_Device_DriverDate, DEVPKEY_Device_DriverInfPath, DEVPKEY_Device_DriverProvider,
        DEVPKEY_Device_DriverVersion, DEVPKEY_Device_HardwareIds, DEVPROPTYPE,
    };
    use windows::Win32::Foundation::{DEVPROPKEY, HWND};
    use windows::core::{GUID, HSTRING, PCWSTR};

    /// A device list, destroyed when it goes away.
    struct List(HDEVINFO);

    impl Drop for List {
        fn drop(&mut self) {
            // SAFETY: the list was made by SetupDi and is destroyed once.
            let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
        }
    }

    fn text(wide: &[u16]) -> String {
        let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
        String::from_utf16_lossy(&wide[..end])
    }

    fn property(
        list: &List,
        data: &SP_DEVINFO_DATA,
        which: SETUP_DI_REGISTRY_PROPERTY,
    ) -> Option<String> {
        let mut buffer = [0u8; 1024];
        // SAFETY: the buffer and data live until the call returns.
        unsafe {
            SetupDiGetDeviceRegistryPropertyW(list.0, data, which, None, Some(&mut buffer), None)
        }
        .ok()?;
        let wide: Vec<u16> = buffer
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        Some(text(&wide)).filter(|name| !name.trim().is_empty())
    }

    fn class_name(guid: &GUID, list: &List, data: &SP_DEVINFO_DATA) -> Option<String> {
        let mut wide = [0u16; 256];
        // SAFETY: the buffer lives until the call returns.
        if unsafe { SetupDiGetClassDescriptionW(guid, &mut wide, None) }.is_ok() {
            let name = text(&wide);
            if !name.trim().is_empty() {
                return Some(name);
            }
        }
        property(list, data, SPDRP_CLASS)
    }

    pub fn phantoms() -> Vec<Phantom> {
        // Without DIGCF_PRESENT: every device Windows remembers.
        // SAFETY: no pointers are passed.
        let Ok(handle) =
            (unsafe { SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES) })
        else {
            return Vec::new();
        };
        let list = List(handle);
        let mut found = Vec::new();
        for index in 0.. {
            let mut data = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: the data lives until the call returns.
            if unsafe { SetupDiEnumDeviceInfo(list.0, index, &mut data) }.is_err() {
                break;
            }
            let mut status = CM_DEVNODE_STATUS_FLAGS::default();
            let mut problem = CM_PROB::default();
            // SAFETY: both outputs live until the call returns.
            let answer =
                unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, data.DevInst, 0) };
            // Only a device with no node now: one that is connected, even
            // stopped or with a problem, is not a phantom.
            if answer != CR_NO_SUCH_DEVINST {
                continue;
            }
            let mut wide = [0u16; 512];
            // SAFETY: the buffer and data live until the call returns.
            if unsafe { SetupDiGetDeviceInstanceIdW(list.0, &data, Some(&mut wide), None) }.is_err()
            {
                continue;
            }
            let id = text(&wide);
            let name = property(&list, &data, SPDRP_FRIENDLYNAME)
                .or_else(|| property(&list, &data, SPDRP_DEVICEDESC))
                .unwrap_or_else(|| id.clone());
            let class = class_name(&data.ClassGuid, &list, &data).unwrap_or_default();
            found.push(Phantom { id, name, class });
        }
        found
    }

    /// What Device Manager marks a device with.
    fn problem(device: u32) -> Option<CM_PROB> {
        let mut status = CM_DEVNODE_STATUS_FLAGS::default();
        let mut problem = CM_PROB::default();
        // SAFETY: both outputs live until the call returns.
        let answer = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, device, 0) };
        (answer == CR_SUCCESS && status.0 & DN_HAS_PROBLEM.0 != 0).then_some(problem)
    }

    /// The raw bytes of a device's property.
    pub fn raw(device: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
        let mut kind = DEVPROPTYPE::default();
        let mut buffer = vec![0u8; 8192];
        let mut size = buffer.len() as u32;
        // SAFETY: the buffer and its size live until the call returns.
        let answer = unsafe {
            CM_Get_DevNode_PropertyW(
                device,
                key,
                &mut kind,
                Some(buffer.as_mut_ptr()),
                &mut size,
                0,
            )
        };
        buffer.truncate(size as usize);
        (answer == CR_SUCCESS).then_some(buffer)
    }

    /// A property made of texts, one or many.
    pub fn texts(device: u32, key: &DEVPROPKEY) -> Vec<String> {
        let bytes = raw(device, key).unwrap_or_default();
        let wide: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        wide.split(|&c| c == 0)
            .filter(|text| !text.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }

    /// The connected devices with the driver each one uses.
    pub fn with_drivers() -> Vec<Device> {
        // SAFETY: no pointers are passed.
        let Ok(handle) = (unsafe {
            SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
        }) else {
            return Vec::new();
        };
        let list = List(handle);
        let mut found = Vec::new();
        // Where the parts of an AMD processor are: a graphics card in the same
        // place is inside it.
        let mut processor = Vec::new();
        for index in 0.. {
            let mut data = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: the data lives until the call returns.
            if unsafe { SetupDiEnumDeviceInfo(list.0, index, &mut data) }.is_err() {
                break;
            }
            let mut wide = [0u16; 512];
            // SAFETY: the buffer and data live until the call returns.
            let read = unsafe { SetupDiGetDeviceInstanceIdW(list.0, &data, Some(&mut wide), None) };
            let instance = if read.is_ok() {
                text(&wide)
            } else {
                String::new()
            };
            let place = pci_place(&instance);
            if instance.to_uppercase().starts_with(r"PCI\VEN_1022") {
                processor.extend(place.clone());
            }
            let first = |key| texts(data.DevInst, key).into_iter().next();
            let Some(version) = first(&DEVPKEY_Device_DriverVersion) else {
                continue;
            };
            let Some(name) = property(&list, &data, SPDRP_FRIENDLYNAME)
                .or_else(|| property(&list, &data, SPDRP_DEVICEDESC))
            else {
                continue;
            };
            let date = raw(data.DevInst, &DEVPKEY_Device_DriverDate)
                .and_then(|bytes| bytes.try_into().ok())
                .map_or(0, u64::from_le_bytes);
            let device = Device {
                name,
                class: class_name(&data.ClassGuid, &list, &data).unwrap_or_default(),
                display: data.ClassGuid == GUID_DEVCLASS_DISPLAY,
                provider: first(&DEVPKEY_Device_DriverProvider).unwrap_or_default(),
                version,
                // From 100 ns since 1601 to days since 1970.
                date: (date / 864_000_000_000) as i64 - 134_774,
                ids: device_ids(
                    &texts(data.DevInst, &DEVPKEY_Device_HardwareIds),
                    &texts(data.DevInst, &DEVPKEY_Device_CompatibleIds),
                ),
                inf: first(&DEVPKEY_Device_DriverInfPath).unwrap_or_default(),
                key: first(&DEVPKEY_Device_Driver).unwrap_or_default(),
                integrated: false,
                off: problem(data.DevInst) == Some(CM_PROB_DISABLED),
            };
            found.push((device, place));
        }
        found
            .into_iter()
            .map(|(device, place)| Device {
                integrated: device.display && place.is_some_and(|at| processor.contains(&at)),
                ..device
            })
            .collect()
    }

    pub fn instances(id: &str) -> Vec<String> {
        // SAFETY: no pointers are passed.
        let Ok(handle) = (unsafe {
            SetupDiGetClassDevsW(
                Some(&GUID_DEVCLASS_DISPLAY),
                PCWSTR::null(),
                None,
                DIGCF_PRESENT,
            )
        }) else {
            return Vec::new();
        };
        let list = List(handle);
        let mut found = Vec::new();
        for index in 0.. {
            let mut data = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: the data lives until the call returns.
            if unsafe { SetupDiEnumDeviceInfo(list.0, index, &mut data) }.is_err() {
                break;
            }
            let ids = texts(data.DevInst, &DEVPKEY_Device_HardwareIds);
            let same = ids.first().is_some_and(|own| own.to_lowercase() == id);
            let mut wide = [0u16; 512];
            // SAFETY: the buffer and data live until the call returns.
            let read = unsafe { SetupDiGetDeviceInstanceIdW(list.0, &data, Some(&mut wide), None) };
            if same && read.is_ok() && problem(data.DevInst) == Some(CM_PROB_DISABLED) {
                found.push(text(&wide));
            }
        }
        found
    }

    pub fn troubles() -> Vec<Trouble> {
        // SAFETY: no pointers are passed.
        let Ok(handle) = (unsafe {
            SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
        }) else {
            return Vec::new();
        };
        let list = List(handle);
        let mut found = Vec::new();
        for index in 0.. {
            let mut data = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: the data lives until the call returns.
            if unsafe { SetupDiEnumDeviceInfo(list.0, index, &mut data) }.is_err() {
                break;
            }
            let Some(problem) = problem(data.DevInst).filter(|one| *one != CM_PROB_DISABLED) else {
                continue;
            };
            let first = |key| texts(data.DevInst, key).into_iter().next();
            let id = first(&DEVPKEY_Device_HardwareIds).or_else(|| {
                let mut wide = [0u16; 512];
                // SAFETY: the buffer and data live until the call returns.
                unsafe { SetupDiGetDeviceInstanceIdW(list.0, &data, Some(&mut wide), None) }
                    .ok()
                    .map(|()| text(&wide))
            });
            found.push(Trouble {
                name: property(&list, &data, SPDRP_FRIENDLYNAME)
                    .or_else(|| property(&list, &data, SPDRP_DEVICEDESC))
                    // What the device says of itself.
                    .or_else(|| first(&DEVPKEY_Device_BusReportedDeviceDesc)),
                class: class_name(&data.ClassGuid, &list, &data),
                id: id.unwrap_or_default(),
                code: problem.0,
            });
        }
        found
    }

    pub fn uninstall(id: &str) -> Result<(), String> {
        // SAFETY: no pointers are passed.
        let list = List(
            unsafe { SetupDiCreateDeviceInfoList(None, None) }.map_err(|error| error.message())?,
        );
        let mut data = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        let id = HSTRING::from(id);
        // SAFETY: the ID and data live until the calls return.
        unsafe {
            SetupDiOpenDeviceInfoW(list.0, &id, None, 0, Some(&mut data))
                .map_err(|error| error.message())?;
            // Checked again right before: one connected since the list was
            // made is never removed.
            let mut status = CM_DEVNODE_STATUS_FLAGS::default();
            let mut problem = CM_PROB::default();
            if CM_Get_DevNode_Status(&mut status, &mut problem, data.DevInst, 0)
                != CR_NO_SUCH_DEVINST
            {
                return Err("connected again".into());
            }
            DiUninstallDevice(HWND::default(), list.0, &data, 0, None)
                .map_err(|error| error.message())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn with_drivers() -> Vec<afla_core::drivers::Device> {
        Vec::new()
    }

    pub fn phantoms() -> Vec<super::Phantom> {
        Vec::new()
    }

    pub fn instances(_: &str) -> Vec<String> {
        Vec::new()
    }

    pub fn troubles() -> Vec<super::Trouble> {
        Vec::new()
    }

    pub fn uninstall(_: &str) -> Result<(), String> {
        Err("only on Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_and_bluetooth_devices_are_never_listed() {
        assert!(kept(r"ROOT\LEGACY_BEEP\0000"));
        assert!(kept(r"swd\printenum\{1234}"));
        assert!(kept(r"SW\{EEC12DB6-AD9C}\{ABD61E00}"));
        assert!(kept(r"{8E7BD593-6E6C}\MSVHDHBA\1&3030E83"));
        assert!(kept(r"STORAGE\VolumeSnapshot\HarddiskVolumeSnapshot2"));
        assert!(kept(r"HID\{00001124-0000}_VID&0002046D\9&1"));
        assert!(kept(r"STORAGE\Volume\_??_USBSTOR#Disk"));
        assert!(kept(
            r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}_VID&0001"
        ));
        assert!(kept(r"BTHLEDevice\{00001800}_Dev_VID&02"));
        assert!(!kept(r"USB\VID_0781&PID_5567\4C530001"));
        assert!(!kept(r"DISPLAY\DELA0F4\5&1A2B3C"));
    }

    #[test]
    fn a_card_that_is_off_is_found_to_turn_it_on() {
        // Read only. Most computers have none.
        for card in crate::drivers::devices() {
            if card.display && card.off {
                let found = instances(card.id());
                println!("{}: {found:?}", card.id());
                assert!(!found.is_empty(), "{}", card.id());
            }
        }
    }

    #[test]
    fn listing_the_phantoms_works_without_the_administrator() {
        // Read only: it never removes anything.
        for device in phantoms() {
            assert!(!device.id.is_empty());
            assert!(!kept(&device.id));
        }
    }
}
