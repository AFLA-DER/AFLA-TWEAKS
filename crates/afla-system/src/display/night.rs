//! Windows' night light, for all the screens at once: its settings are in the
//! user's registry (`afla_core::night_light`), and Windows follows them.

use afla_core::night_light::NightLight;

/// Windows writes it in a way not known here.
pub const UNKNOWN: &str = "unknown layout";

#[cfg(not(windows))]
pub fn read() -> Result<NightLight, String> {
    Err("Windows only".into())
}

#[cfg(not(windows))]
pub fn set(_to: NightLight) -> Result<(), String> {
    Err("Windows only".into())
}

#[cfg(windows)]
pub use imp::{read, set};

#[cfg(windows)]
mod imp {
    use std::time::{SystemTime, UNIX_EPOCH};

    use afla_core::night_light;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_BINARY, RRF_RT_REG_BINARY, RegGetValueW, RegSetKeyValueW,
    };
    use windows::core::{HSTRING, w};

    use super::{NightLight, UNKNOWN};

    const STATE: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";
    const SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.settings\windows.data.bluelightreduction.settings";

    fn bytes(key: &str) -> Result<Vec<u8>, String> {
        let mut data = vec![0u8; 512];
        let mut size = data.len() as u32;
        // SAFETY: the buffer is as long as said.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key),
                w!("Data"),
                RRF_RT_REG_BINARY,
                None,
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        match status {
            ERROR_SUCCESS => {
                data.truncate(size as usize);
                Ok(data)
            }
            // Nobody opened Windows' own page yet.
            ERROR_FILE_NOT_FOUND => Err(UNKNOWN.into()),
            status => Err(windows::core::Error::from(status.to_hresult()).message()),
        }
    }

    fn write(key: &str, bytes: &[u8]) -> Result<(), String> {
        // SAFETY: the bytes live through the call.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key),
                w!("Data"),
                REG_BINARY.0,
                Some(bytes.as_ptr().cast()),
                bytes.len() as u32,
            )
        };
        match status {
            ERROR_SUCCESS => Ok(()),
            status => Err(windows::core::Error::from(status.to_hresult()).message()),
        }
    }

    pub fn read() -> Result<NightLight, String> {
        night_light::read(&bytes(STATE)?, &bytes(SETTINGS)?).ok_or(UNKNOWN.into())
    }

    /// The settings first: a light that turns on has its strength already.
    pub fn set(to: NightLight) -> Result<(), String> {
        let (state, settings) = (bytes(STATE)?, bytes(SETTINGS)?);
        let before = night_light::read(&state, &settings).ok_or(UNKNOWN)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_err(|error| error.to_string())?.as_secs();
        if (NightLight {
            on: to.on,
            ..before
        }) != to
        {
            let new = night_light::with_settings(&settings, &to, now).ok_or(UNKNOWN)?;
            write(SETTINGS, &new)?;
        }
        if before.on != to.on {
            write(
                STATE,
                &night_light::with_state(&state, to.on, now).ok_or(UNKNOWN)?,
            )?;
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        #[ignore = "reads this PC"]
        fn prints_the_night_light() {
            println!("{:?}", read());
        }

        /// Colors all the screens for some seconds.
        #[test]
        #[ignore = "changes the real screens"]
        fn goes_on_and_comes_back() {
            let before = read().unwrap();
            assert!(!before.on, "it is on: leave it");
            let on = NightLight {
                on: true,
                strength: 80,
                ..before
            };
            set(on).unwrap();
            assert_eq!(read().unwrap(), on);
            std::thread::sleep(std::time::Duration::from_secs(4));
            set(before).unwrap();
            assert_eq!(read().unwrap(), before);
        }
    }
}
