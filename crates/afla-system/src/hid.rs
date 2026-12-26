//! Speaking to the parts of a keyboard or a mouse that hold its settings.

use std::collections::BTreeMap;
use std::time::Duration;

use afla_core::input::Names;
use afla_core::mouse::{Answer, Packet, REPLY};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::Storage::FileSystem::*;
use windows::core::{GUID, PCWSTR};

/// One part of a device: a mouse has several.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub vendor: u16,
    pub product: u16,
    pub usage: (u16, u16),
    path: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The mouse sleeps or is off: only its receiver answers.
    Asleep,
    /// This device doesn't have what was asked.
    Refused,
    /// Another program keeps it for itself.
    Busy,
    Failed(String),
}

impl From<windows::core::Error> for Trouble {
    fn from(error: windows::core::Error) -> Self {
        Trouble::Failed(error.message())
    }
}

pub struct Open(HANDLE);

// SAFETY: a handle can be used from any thread, one at a time.
unsafe impl Send for Open {}

impl Open {
    pub(crate) fn handle(&self) -> HANDLE {
        self.0
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Every part of every keyboard, mouse and similar device on this PC.
pub fn parts() -> Vec<Part> {
    // SAFETY: it only gives back a number.
    let class = unsafe { HidD_GetHidGuid() };
    interfaces(&class).into_iter().filter_map(part).collect()
}

/// The paths of the connected devices of one kind, each with a zero at the end.
pub(crate) fn interfaces(class: &GUID) -> Vec<Vec<u16>> {
    // SAFETY: first the length, then as many characters as asked.
    let list = unsafe {
        let mut len = 0;
        let present = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
        let none = PCWSTR::null();
        if CM_Get_Device_Interface_List_SizeW(&mut len, class, none, present) != CR_SUCCESS {
            return Vec::new();
        }
        let mut list = vec![0u16; len as usize];
        if CM_Get_Device_Interface_ListW(class, none, &mut list, present) != CR_SUCCESS {
            return Vec::new();
        }
        list
    };
    list.split(|unit| *unit == 0)
        .filter(|path| !path.is_empty())
        .map(|path| path.iter().copied().chain([0]).collect())
        .collect()
}

/// The names of the keyboards and the mice, touchpads left out.
pub fn names() -> Names {
    const MOUSE: (u16, u16) = (1, 2);
    const KEYBOARD: (u16, u16) = (1, 6);
    const TOUCHPAD: (u16, u16) = (0x0d, 5);
    let mut devices: BTreeMap<(u16, u16), Vec<Part>> = BTreeMap::new();
    for part in parts() {
        let device = (part.vendor, part.product);
        devices.entry(device).or_default().push(part);
    }
    let mut names = Names::default();
    for parts in devices.values() {
        let has = |usage| parts.iter().find(|part| part.usage == usage);
        let (keyboard, mouse) = (has(KEYBOARD), has(MOUSE));
        let Some(open) = (keyboard.or(mouse))
            .filter(|_| has(TOUCHPAD).is_none())
            .and_then(|part| open_path(&part.path, 0).ok())
        else {
            continue;
        };
        let mut text = [[0u16; 127]; 2];
        let size = size_of_val(&text[0]) as u32;
        // SAFETY: the buffers are as long as said.
        let read = unsafe {
            [
                HidD_GetProductString(open.0, text[0].as_mut_ptr().cast(), size),
                HidD_GetManufacturerString(open.0, text[1].as_mut_ptr().cast(), size),
            ]
        };
        let [name, maker] = [0, 1].map(|at| {
            let end = (text[at].iter().position(|unit| *unit == 0)).filter(|_| read[at]);
            String::from_utf16_lossy(&text[at][..end.unwrap_or(0)])
        });
        names.add(&name, &maker, keyboard.is_some(), mouse.is_some());
    }
    names
}

fn part(path: Vec<u16>) -> Option<Part> {
    // With no access asked: enough to know what it is, whoever uses it.
    let open = open_path(&path, 0).ok()?;
    let mut numbers = HIDD_ATTRIBUTES {
        Size: size_of::<HIDD_ATTRIBUTES>() as u32,
        ..Default::default()
    };
    // SAFETY: Windows fills structures of ours; what it prepares is freed.
    unsafe {
        if !HidD_GetAttributes(open.0, &mut numbers) {
            return None;
        }
        let mut prepared = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(open.0, &mut prepared) {
            return None;
        }
        let mut can = HIDP_CAPS::default();
        let read = HidP_GetCaps(prepared, &mut can);
        let _ = HidD_FreePreparsedData(prepared);
        (read == HIDP_STATUS_SUCCESS).then_some(Part {
            vendor: numbers.VendorID,
            product: numbers.ProductID,
            usage: (can.UsagePage, can.Usage),
            path,
        })
    }
}

pub(crate) fn open_path(path: &[u16], access: u32) -> windows::core::Result<Open> {
    // SAFETY: the path ends with a zero.
    unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .map(Open)
}

impl Part {
    pub fn open(&self) -> Result<Open, Trouble> {
        const SHARING: windows::core::HRESULT = windows::core::HRESULT(0x8007_0020_u32 as i32);
        open_path(&self.path, (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0).map_err(|error| {
            if error.code() == ERROR_ACCESS_DENIED.to_hresult() || error.code() == SHARING {
                Trouble::Busy
            } else {
                error.into()
            }
        })
    }
}

impl Open {
    /// Sends a packet and waits for its own answer.
    pub fn say(&self, packet: &Packet) -> Result<[u8; REPLY], Trouble> {
        const TRIES: u32 = 12;
        const WAIT: Duration = Duration::from_millis(10);
        let report = packet.report();
        let failed = || Trouble::from(windows::core::Error::from_thread());
        // SAFETY: whole buffers, with their size.
        if !unsafe { HidD_SetFeature(self.0, report.as_ptr().cast(), REPLY as u32) } {
            return Err(failed());
        }
        let mut last = Trouble::Failed("no answer".into());
        for _ in 0..TRIES {
            std::thread::sleep(WAIT);
            let mut reply = [0u8; REPLY];
            // SAFETY: as above.
            if !unsafe { HidD_GetFeature(self.0, reply.as_mut_ptr().cast(), REPLY as u32) } {
                last = failed();
                continue;
            }
            match packet.answer(&reply) {
                Answer::Yes => return Ok(reply),
                Answer::No => return Err(Trouble::Refused),
                Answer::Asleep => last = Trouble::Asleep,
                Answer::Other => {}
            }
        }
        Err(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use afla_core::mouse::*;

    /// Only packets that read: nothing changes in the mouse.
    #[test]
    #[ignore = "reads this PC's mouse"]
    fn what_this_mouse_says() {
        println!("{:?}", names());
        for part in parts() {
            let (vendor, product) = (part.vendor, part.product);
            println!("{vendor:04x}:{product:04x} {:04x?}", part.usage);
            let Some((model, cable)) = Model::find(vendor, product) else {
                continue;
            };
            if part.usage != USAGE {
                continue;
            }
            println!("{} cable {cable}", model.name);
            let open = part.open().unwrap();
            let say = |what: &str, packet: Packet| {
                assert!(packet.is_read());
                let mut heard = open.say(&packet);
                for _ in 0..3 {
                    if heard != Err(Trouble::Asleep) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                    heard = open.say(&packet);
                }
                match &heard {
                    Ok(bytes) => println!("  {what}: {:02x?}", &bytes[..34]),
                    Err(trouble) => println!("  {what}: {trouble:?}"),
                }
                heard.ok()
            };
            let battery = say("battery", ask_battery()).and_then(|r| told_battery(&r));
            println!("  {battery:?}");
            let profile = say("profile", ask_profile()).and_then(|r| told_profile(&r));
            println!("  {profile:?}");
            let profile = profile.unwrap_or(1);
            let stages = say("stages", ask_stages(profile)).and_then(|r| told_stages(&r));
            println!("  {stages:?}");
            say("colors", ask_colors(profile));
            for dial in Dial::ALL {
                let value = say(dial.key(), ask(dial, profile)).and_then(|r| told(dial, &r));
                println!("  {dial:?} = {value:?}");
            }
        }
    }
}
