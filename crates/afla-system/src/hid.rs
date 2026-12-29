//! Speaking to the parts of a keyboard or a mouse that hold its settings.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use afla_core::input::Names;
use afla_core::mouse::Answer;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, HANDLE,
    WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::{GUID, PCWSTR};

/// One part of a device: a mouse has several.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub vendor: u16,
    pub product: u16,
    pub usage: (u16, u16),
    pub lengths: Lengths,
    path: Vec<u16>,
}

/// How long its packets are, the number of the report included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lengths {
    pub input: u16,
    pub output: u16,
    pub feature: u16,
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
        let (name, maker) = open.names();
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
            lengths: Lengths {
                input: can.InputReportByteLength,
                output: can.OutputReportByteLength,
                feature: can.FeatureReportByteLength,
            },
            path,
        })
    }
}

pub(crate) fn open_path(path: &[u16], access: u32) -> windows::core::Result<Open> {
    open_with(path, access, FILE_FLAGS_AND_ATTRIBUTES(0)).map(Open)
}

fn open_with(
    path: &[u16],
    access: u32,
    flags: FILE_FLAGS_AND_ATTRIBUTES,
) -> windows::core::Result<HANDLE> {
    // SAFETY: the path ends with a zero.
    unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            flags,
            None,
        )
    }
}

impl Part {
    pub fn open(&self) -> Result<Open, Trouble> {
        self.open_as(FILE_FLAGS_AND_ATTRIBUTES(0)).map(Open)
    }

    fn open_as(&self, flags: FILE_FLAGS_AND_ATTRIBUTES) -> Result<HANDLE, Trouble> {
        const SHARING: windows::core::HRESULT = windows::core::HRESULT(0x8007_0020_u32 as i32);
        let access = (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0;
        open_with(&self.path, access, flags).map_err(|error| {
            if error.code() == ERROR_ACCESS_DENIED.to_hresult() || error.code() == SHARING {
                Trouble::Busy
            } else {
                error.into()
            }
        })
    }

    /// With no access asked: Windows lets settings through even for what it
    /// keeps for itself, as the mouse's movements.
    pub fn open_shared(&self) -> Result<Open, Trouble> {
        Ok(open_path(&self.path, 0)?)
    }

    /// The name the device gives itself, empty without one.
    pub fn says(&self) -> String {
        open_path(&self.path, 0).map_or_else(|_| String::new(), |open| open.names().0)
    }

    /// Whether it has a packet of settings with this number, made of plain
    /// bytes, from what it says of itself.
    pub fn has_feature(&self, id: u8) -> bool {
        let Ok(open) = open_path(&self.path, 0) else {
            return false;
        };
        let mut prepared = PHIDP_PREPARSED_DATA::default();
        let mut buttons = vec![HIDP_BUTTON_CAPS::default(); 64];
        let mut count = buttons.len() as u16;
        // SAFETY: the list is as long as said; what Windows prepares is freed.
        unsafe {
            if !HidD_GetPreparsedData(open.0, &mut prepared) {
                return false;
            }
            let read = HidP_GetButtonCaps(HidP_Feature, buttons.as_mut_ptr(), &mut count, prepared);
            let _ = HidD_FreePreparsedData(prepared);
            read == HIDP_STATUS_SUCCESS
                && (buttons.iter().take(count.into())).any(|one| one.ReportID == id)
        }
    }

    pub fn talk(&self) -> Result<Talk, Trouble> {
        self.talk_on(self.open_as(FILE_FLAG_OVERLAPPED)?)
    }

    /// For a part that only answers, to packets sent elsewhere.
    pub fn hear_only(&self) -> Result<Talk, Trouble> {
        let access = FILE_GENERIC_READ.0;
        self.talk_on(open_with(&self.path, access, FILE_FLAG_OVERLAPPED)?)
    }

    fn talk_on(&self, handle: HANDLE) -> Result<Talk, Trouble> {
        let open = Open(handle);
        // SAFETY: a new event of ours, closed with the rest.
        let event = Open(unsafe { CreateEventW(None, true, false, None) }?);
        let hears = self.lengths.input.into();
        Ok(Talk { open, event, hears })
    }
}

impl Open {
    /// Sends a packet that has no answer.
    pub fn tell(&self, report: &[u8]) -> Result<(), Trouble> {
        // SAFETY: a whole buffer, with its size.
        if unsafe { HidD_SetFeature(self.0, report.as_ptr().cast(), report.len() as u32) } {
            Ok(())
        } else {
            Err(windows::core::Error::from_thread().into())
        }
    }

    /// Asks for a report the device gives only when asked, the report's number
    /// in its first byte.
    pub fn input(&self, report: &mut [u8]) -> Result<(), Trouble> {
        let length = report.len() as u32;
        // SAFETY: a whole buffer, with its size.
        if unsafe { HidD_GetInputReport(self.0, report.as_mut_ptr().cast(), length) } {
            Ok(())
        } else {
            Err(windows::core::Error::from_thread().into())
        }
    }

    /// Sends a packet and waits for its own answer, which `answer` knows.
    pub fn ask<const N: usize>(
        &self,
        report: &[u8; N],
        answer: impl Fn(&[u8; N]) -> Answer,
    ) -> Result<[u8; N], Trouble> {
        self.ask_every(report, Duration::from_millis(10), answer)
    }

    /// `ask` for a device that is slower, looked at once every `wait`.
    pub fn ask_every<const N: usize>(
        &self,
        report: &[u8; N],
        wait: Duration,
        answer: impl Fn(&[u8; N]) -> Answer,
    ) -> Result<[u8; N], Trouble> {
        const TRIES: u32 = 12;
        let failed = || Trouble::from(windows::core::Error::from_thread());
        // SAFETY: whole buffers, with their size.
        if !unsafe { HidD_SetFeature(self.0, report.as_ptr().cast(), N as u32) } {
            return Err(failed());
        }
        let mut last = Trouble::Failed("no answer".into());
        for _ in 0..TRIES {
            std::thread::sleep(wait);
            let mut reply = [0u8; N];
            // Which report is asked back: the same as was sent.
            reply[..1].copy_from_slice(&report[..1]);
            // SAFETY: as above.
            if !unsafe { HidD_GetFeature(self.0, reply.as_mut_ptr().cast(), N as u32) } {
                last = failed();
                continue;
            }
            match answer(&reply) {
                Answer::Yes => return Ok(reply),
                Answer::No => return Err(Trouble::Refused),
                Answer::Asleep => last = Trouble::Asleep,
                Answer::Other => {}
            }
        }
        Err(last)
    }

    /// Reads the settings report whose number is in `reply[0]`.
    pub fn get(&self, reply: &mut [u8]) -> Result<(), Trouble> {
        let len = reply.len() as u32;
        // SAFETY: a whole buffer, with its size.
        if unsafe { HidD_GetFeature(self.0, reply.as_mut_ptr().cast(), len) } {
            Ok(())
        } else {
            Err(windows::core::Error::from_thread().into())
        }
    }

    /// `get` for the report with this number, as long as its answer.
    pub fn page<const N: usize>(&self, report: u8) -> Result<[u8; N], Trouble> {
        let mut reply = [0; N];
        reply[..1].copy_from_slice(&[report]);
        self.get(&mut reply)?;
        Ok(reply)
    }

    /// The device's name and its maker's, as it says them.
    pub fn names(&self) -> (String, String) {
        let mut text = [[0u16; 127]; 2];
        let size = size_of_val(&text[0]) as u32;
        // SAFETY: the buffers are as long as said.
        let read = unsafe {
            [
                HidD_GetProductString(self.0, text[0].as_mut_ptr().cast(), size),
                HidD_GetManufacturerString(self.0, text[1].as_mut_ptr().cast(), size),
            ]
        };
        let [name, maker] = [0, 1].map(|at| {
            let end = (text[at].iter().position(|unit| *unit == 0)).filter(|_| read[at]);
            let text = String::from_utf16_lossy(&text[at][..end.unwrap_or(0)]);
            text.trim().to_string()
        });
        (name, maker)
    }
}

/// A part that answers with a report like those of its movements, among
/// others that aren't for us.
pub struct Talk {
    open: Open,
    event: Open,
    /// How long its reports are.
    hears: usize,
}

impl Talk {
    /// Sends a message that has no answer.
    pub fn tell(&self, message: &[u8], within: Duration) -> Result<(), Trouble> {
        let handle = self.open.0;
        // SAFETY: `wait` comes back only when Windows is done with the buffer.
        self.wait(within, |state| unsafe {
            WriteFile(handle, Some(message), None, Some(state))
        })?;
        Ok(())
    }

    /// Sends a message and gives every report to `heard` until it knows one.
    pub fn ask<T>(
        &self,
        message: &[u8],
        within: Duration,
        heard: impl Fn(&[u8]) -> Option<T>,
    ) -> Result<T, Trouble> {
        self.tell(message, within)?;
        self.hear(within, heard)
    }

    /// Gives every report to `heard` until it knows one.
    pub fn hear<T>(
        &self,
        within: Duration,
        heard: impl Fn(&[u8]) -> Option<T>,
    ) -> Result<T, Trouble> {
        let handle = self.open.0;
        let until = Instant::now() + within;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Trouble::Asleep);
            }
            let mut reply = vec![0u8; self.hears];
            let buffer = &mut reply[..];
            // SAFETY: as in `tell`.
            let len = self.wait(left, |state| unsafe {
                ReadFile(handle, Some(buffer), None, Some(state))
            })?;
            if let Some(known) = heard(&reply[..len]) {
                return Ok(known);
            }
        }
    }

    fn wait(
        &self,
        within: Duration,
        start: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
    ) -> Result<usize, Trouble> {
        let mut state = OVERLAPPED {
            hEvent: self.event.0,
            ..Default::default()
        };
        if let Err(error) = start(&mut state)
            && error.code() != ERROR_IO_PENDING.to_hresult()
        {
            return Err(error.into());
        }
        let mut len = 0;
        // SAFETY: what is late is stopped, and in both cases Windows says when
        // it no longer uses `state`.
        let done = unsafe {
            let late =
                WaitForSingleObject(self.event.0, within.as_millis() as u32) != WAIT_OBJECT_0;
            if late {
                let _ = CancelIoEx(self.open.0, Some(&state));
            }
            GetOverlappedResult(self.open.0, &state, &mut len, true)
        };
        match done {
            Ok(()) => Ok(len as usize),
            Err(error) if error.code() == ERROR_OPERATION_ABORTED.to_hresult() => {
                Err(Trouble::Asleep)
            }
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads this PC's devices"]
    fn what_is_connected() {
        println!("{:?}", names());
        for part in parts() {
            let (vendor, product) = (part.vendor, part.product);
            let (usage, lengths) = (part.usage, part.lengths);
            println!("{vendor:04x}:{product:04x} {usage:04x?} {lengths:?}");
        }
    }
}
