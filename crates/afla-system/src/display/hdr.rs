//! HDR, as Windows' own settings turn it on: on each screen, whoever made the
//! graphics card, and in the videos of the web. No administrator.

/// HDR on one screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hdr {
    /// Windows' own path of the monitor.
    pub id: String,
    /// Windows' short name, e.g. `\\.\DISPLAY1`.
    pub device: String,
    pub can: bool,
    pub on: bool,
}

#[cfg(windows)]
pub use imp::{read, set, set_video, video};

#[cfg(not(windows))]
pub fn read() -> Vec<Hdr> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn set(_id: &str, _on: bool) -> Result<(), String> {
    Err("Windows only".into())
}

#[cfg(not(windows))]
pub fn video() -> Option<u32> {
    None
}

#[cfg(not(windows))]
pub fn set_video(_value: Option<u32>) -> Result<(), String> {
    Err("Windows only".into())
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_DEVICE_INFO_TYPE,
        DisplayConfigGetDeviceInfo, DisplayConfigSetDeviceInfo,
    };

    use super::Hdr;
    use crate::display::layout::{Target, targets};
    use crate::tweaks::{read_dword, write_dword};

    /// "Stream HDR video", for all the screens of the user.
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\VideoSettings";
    const NAME: &str = "EnableHDRForPlayback";

    // Of wingdi.h: the first two tell HDR from a wider range of colors, and
    // are there since Windows 11 24H2; the others before it.
    const GET_NEW: i32 = 15;
    const SET_NEW: i32 = 16;
    const GET_OLD: i32 = 9;
    const SET_OLD: i32 = 10;

    /// `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2`.
    #[repr(C)]
    struct State {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        flags: u32,
        encoding: i32,
        bits: u32,
        mode: i32,
    }

    /// The same without `mode`: its size is what Windows checks.
    #[repr(C)]
    struct OldState {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        flags: u32,
        encoding: i32,
        bits: u32,
    }

    /// `DISPLAYCONFIG_SET_HDR_STATE`, and the older one: the same shape.
    #[repr(C)]
    struct Switch {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        on: u32,
    }

    const _: () = assert!(
        size_of::<State>() == 36 && size_of::<OldState>() == 32 && size_of::<Switch>() == 24
    );

    fn header<T>(target: &Target, kind: i32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
        DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(kind),
            size: size_of::<T>() as u32,
            adapterId: target.adapter,
            id: target.number,
        }
    }

    /// (can, on).
    fn state(target: &Target) -> (bool, bool) {
        let bit = |flags: u32, at: u32| flags >> at & 1 == 1;
        let mut new = State {
            header: header::<State>(target, GET_NEW),
            flags: 0,
            encoding: 0,
            bits: 0,
            mode: 0,
        };
        // SAFETY: the header says what the struct is and how big.
        if unsafe { DisplayConfigGetDeviceInfo(&mut new.header) } == 0 {
            // A company can forbid it.
            return (bit(new.flags, 4) && !bit(new.flags, 3), bit(new.flags, 5));
        }
        let mut old = OldState {
            header: header::<OldState>(target, GET_OLD),
            flags: 0,
            encoding: 0,
            bits: 0,
        };
        // SAFETY: as above.
        if unsafe { DisplayConfigGetDeviceInfo(&mut old.header) } == 0 {
            return (bit(old.flags, 0) && !bit(old.flags, 3), bit(old.flags, 1));
        }
        (false, false)
    }

    pub fn read() -> Vec<Hdr> {
        targets()
            .into_iter()
            .map(|target| {
                let (can, on) = state(&target);
                Hdr {
                    id: target.id,
                    device: target.device,
                    can,
                    on,
                }
            })
            .collect()
    }

    /// Turns it on or off, and reads it again.
    pub fn set(id: &str, on: bool) -> Result<(), String> {
        let target = targets().into_iter().find(|target| target.id == id);
        let target = target.ok_or("this screen is not connected")?;
        let ask = |kind| {
            let asked = Switch {
                header: header::<Switch>(&target, kind),
                on: on.into(),
            };
            // SAFETY: as in `state`.
            unsafe { DisplayConfigSetDeviceInfo(&asked.header) }
        };
        let code = match ask(SET_NEW) {
            0 => 0,
            _ => ask(SET_OLD),
        };
        if code != 0 {
            return Err(format!("Windows ({code})"));
        }
        // The screen takes a moment to change.
        for _ in 0..20 {
            if state(&target).1 == on {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err("Windows did not change it".into())
    }

    /// Whether Windows shows the videos of the web in HDR (1); `None`: never
    /// chosen.
    pub fn video() -> Option<u32> {
        read_dword(KEY, NAME).ok().flatten()
    }

    pub fn set_video(value: Option<u32>) -> Result<(), String> {
        write_dword(KEY, NAME, value)
    }

    #[cfg(test)]
    mod tests {
        /// By hand: only reads.
        #[test]
        #[ignore = "asks the screens of this PC"]
        fn what_the_screens_can() {
            println!("{:#?} video {:?}", super::read(), super::video());
            for target in crate::display::layout::targets() {
                let curve = crate::display::curve::read(&target.device).unwrap_or_default();
                let straight = afla_core::light::taken(&curve, &afla_core::light::straight());
                println!(
                    "{}: {} values, straight {straight}",
                    target.device,
                    curve.len()
                );
            }
        }
    }
}
