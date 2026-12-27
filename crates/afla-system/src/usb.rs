//! Which port each USB device is in. Read-only: the hubs are only asked what
//! they already know, and no device is woken.

use afla_core::input::Names;
use afla_core::usb::{Controller, Device, Kind, Speed, place, port};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Devices::Usb::*;
use windows::Win32::Foundation::{DEVPROPKEY, GENERIC_WRITE};
use windows::Win32::System::IO::DeviceIoControl;
use windows::core::PCWSTR;

use crate::devices::{raw, texts};
use crate::hid::{Open, interfaces, open_path};

/// Every controller with what is plugged in it, those with a keyboard or a
/// mouse first.
pub fn controllers() -> Vec<Controller> {
    let mut found: Vec<Controller> = Vec::new();
    for path in interfaces(&GUID_DEVINTERFACE_USB_HUB) {
        let Some(hub) = node(&path) else { continue };
        // The other hubs are met from the one they hang from.
        let Some(above) = up(hub).filter(|above| instance(*above).starts_with(r"PCI\")) else {
            continue;
        };
        let chain: Vec<String> = std::iter::successors(Some(above), |device| up(*device))
            .map(instance)
            .collect();
        let mut controller = Controller {
            place: place(&chain),
            free: 0,
            devices: Vec::new(),
        };
        walk(&path, hub, 0, false, &mut controller);
        // Those of the fast video ports have nothing to show.
        if controller.free > 0 || !controller.devices.is_empty() {
            found.push(controller);
        }
    }
    let own = |controller: &Controller| {
        (controller.devices.iter()).any(|device| device.keyboard || device.mouse)
    };
    found.sort_by_key(|controller| (!own(controller), controller.devices.is_empty()));
    found
}

fn walk(path: &[u16], hub: u32, hubs: usize, built_in: bool, into: &mut Controller) {
    let Ok(open) = open_path(path, GENERIC_WRITE.0) else {
        return;
    };
    let children = children(hub);
    let ports = ask(&open, IOCTL_USB_GET_HUB_INFORMATION_EX, 0, 128)
        .and_then(|answer| Some(u16::from_le_bytes(answer.get(4..6)?.try_into().ok()?)))
        .unwrap_or(0);
    let ports: Vec<_> = (1..=u32::from(ports))
        .filter_map(|index| {
            let answer = ask(
                &open,
                IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX,
                index,
                1024,
            )?;
            // Whether it is on the outside, and the number its other half has:
            // a fast port counts as two.
            let more = ask(&open, IOCTL_USB_GET_PORT_CONNECTOR_PROPERTIES, index, 1024)
                .filter(|more| more.len() >= 16);
            let (outside, twin) = more.map_or((true, 0), |more| {
                (
                    more[8] & 1 != 0,
                    u32::from(u16::from_le_bytes([more[14], more[15]])),
                )
            });
            Some((index, port(&answer)?, outside, twin))
        })
        .collect();
    for (index, port, outside, twin) in &ports {
        let taken = |index: u32| {
            ports
                .iter()
                .any(|(one, port, ..)| *one == index && port.used)
        };
        if !port.used {
            into.free += usize::from(*outside && (*twin == 0 || twin > index) && !taken(*twin));
            continue;
        }
        let Some(device) = (children.iter().copied())
            .find(|child| number(*child, &DEVPKEY_Device_Address) == Some(*index))
        else {
            continue;
        };
        let built_in = built_in || !outside;
        if port.hub {
            let inner = (interfaces(&GUID_DEVINTERFACE_USB_HUB).into_iter())
                .find(|path| node(path) == Some(device));
            if let Some(path) = inner {
                walk(&path, device, hubs + usize::from(!built_in), built_in, into);
            }
            continue;
        }
        let kinds = kinds(device);
        let kind = Kind::from_classes(&kinds);
        // The PC's own radio calls itself only "wireless device".
        let radio = (kind == Kind::Bluetooth).then(|| radio(device)).flatten();
        let title = (radio.or_else(|| name(device))).unwrap_or_else(|| instance(device));
        let has = |kind: &str| kinds.iter().any(|one| one == kind);
        let (keyboard, mouse) = Names::kind(&title, has("Keyboard"), has("Mouse"));
        let (fast, able) = superspeed(&open, *index);
        into.devices.push(Device {
            name: title,
            kind,
            keyboard,
            mouse,
            speed: if fast { Speed::Super } else { port.speed },
            slowed: able && !fast,
            every_us: port.every_us,
            hubs,
            built_in,
        });
    }
}

/// Asks a hub about one of its ports; the answer is as long as Windows says.
fn ask(hub: &Open, what: u32, index: u32, room: usize) -> Option<Vec<u8>> {
    let mut answer = vec![0u8; room];
    answer[..4].copy_from_slice(&index.to_le_bytes());
    let mut len = 0;
    // SAFETY: the same buffer, as long as said, goes in and comes out.
    unsafe {
        DeviceIoControl(
            hub.handle(),
            what,
            Some(answer.as_ptr().cast()),
            room as u32,
            Some(answer.as_mut_ptr().cast()),
            room as u32,
            Some(&mut len),
            None,
        )
    }
    .ok()?;
    answer.truncate(len as usize);
    Some(answer)
}

/// Whether the device runs at 5 Gbit/s or more, and whether it could.
fn superspeed(hub: &Open, index: u32) -> (bool, bool) {
    const LEN: u32 = 16;
    /// USB 1.1, 2.0 and 3.0.
    const ALL: u32 = 7;
    let mut answer = [0u8; LEN as usize];
    for (place, value) in [index, LEN, ALL].into_iter().enumerate() {
        answer[place * 4..][..4].copy_from_slice(&value.to_le_bytes());
    }
    let mut len = 0;
    // SAFETY: the same buffer, as long as said, goes in and comes out.
    let done = unsafe {
        DeviceIoControl(
            hub.handle(),
            IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX_V2,
            Some(answer.as_ptr().cast()),
            LEN,
            Some(answer.as_mut_ptr().cast()),
            LEN,
            Some(&mut len),
            None,
        )
    };
    let flags = if done.is_ok() { answer[12] } else { 0 };
    // At that speed, able to; the same two for 10 Gbit/s.
    (flags & 0b0101 != 0, flags & 0b1010 != 0)
}

/// The device an interface belongs to.
fn node(path: &[u16]) -> Option<u32> {
    let mut kind = DEVPROPTYPE::default();
    let mut id = [0u16; 512];
    let mut size = size_of_val(&id) as u32;
    let mut device = 0;
    // SAFETY: the path and the ID end with a zero, and the sizes are true.
    unsafe {
        let read = CM_Get_Device_Interface_PropertyW(
            PCWSTR(path.as_ptr()),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            Some(id.as_mut_ptr().cast()),
            &mut size,
            0,
        );
        (read == CR_SUCCESS
            && CM_Locate_DevNodeW(&mut device, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL)
                == CR_SUCCESS)
            .then_some(device)
    }
}

fn up(device: u32) -> Option<u32> {
    let mut above = 0;
    // SAFETY: the output lives until the call returns.
    (unsafe { CM_Get_Parent(&mut above, device, 0) } == CR_SUCCESS).then_some(above)
}

fn children(device: u32) -> Vec<u32> {
    let mut first = 0;
    // SAFETY: the outputs live until the calls return.
    let first = (unsafe { CM_Get_Child(&mut first, device, 0) } == CR_SUCCESS).then_some(first);
    std::iter::successors(first, |device| {
        let mut next = 0;
        (unsafe { CM_Get_Sibling(&mut next, *device, 0) } == CR_SUCCESS).then_some(next)
    })
    .collect()
}

/// The kinds of a device and of all its parts, as Windows names them.
fn kinds(device: u32) -> Vec<String> {
    let mut kinds = texts(device, &DEVPKEY_Device_Class);
    for child in children(device) {
        kinds.extend(self::kinds(child));
    }
    kinds
}

fn instance(device: u32) -> String {
    (texts(device, &DEVPKEY_Device_InstanceId).into_iter().next()).unwrap_or_default()
}

/// The name the device gives itself, or the one Windows gave it.
fn name(device: u32) -> Option<String> {
    [
        DEVPKEY_Device_BusReportedDeviceDesc,
        DEVPKEY_Device_FriendlyName,
        DEVPKEY_Device_DeviceDesc,
    ]
    .iter()
    .find_map(|key| texts(device, key).into_iter().next())
    .map(|name| name.trim().to_string())
    .filter(|name| !name.is_empty())
}

/// The name Windows gives to the Bluetooth part of a device.
fn radio(device: u32) -> Option<String> {
    let own = texts(device, &DEVPKEY_Device_Class);
    if own.iter().any(|class| class == "Bluetooth") {
        let names = [DEVPKEY_Device_FriendlyName, DEVPKEY_Device_DeviceDesc];
        return (names.iter()).find_map(|key| texts(device, key).into_iter().next());
    }
    children(device).into_iter().find_map(radio)
}

fn number(device: u32, key: &DEVPROPKEY) -> Option<u32> {
    Some(u32::from_le_bytes(raw(device, key)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    /// `cargo test -p afla-system usb:: -- --ignored --nocapture`
    #[test]
    #[ignore = "prints what this PC says"]
    fn what_this_pc_has() {
        for controller in super::controllers() {
            println!("{controller:#?}");
        }
    }
}
