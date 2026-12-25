//! A screen's curve of brightness, contrast and gamma (`afla_core::light`),
//! as Windows has it. No administrator.

#[cfg(windows)]
mod imp {
    use windows::Win32::Graphics::Gdi::{CreateDCW, DeleteDC, HDC};
    use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
    use windows::core::{HSTRING, PCWSTR};

    use afla_core::light::{SIZE, taken};

    struct Screen(HDC);

    impl Screen {
        fn open(device: &str) -> Option<Self> {
            let name = HSTRING::from(device);
            // SAFETY: the name lives through the call.
            let screen =
                unsafe { CreateDCW(PCWSTR(name.as_ptr()), PCWSTR(name.as_ptr()), None, None) };
            (!screen.is_invalid()).then_some(Self(screen))
        }

        fn read(&self) -> Option<Vec<u16>> {
            let mut curve = vec![0u16; SIZE];
            // SAFETY: Windows writes 3 * 256 values.
            unsafe { GetDeviceGammaRamp(self.0, curve.as_mut_ptr().cast()) }
                .as_bool()
                .then_some(curve)
        }
    }

    impl Drop for Screen {
        fn drop(&mut self) {
            // SAFETY: opened here.
            let _ = unsafe { DeleteDC(self.0) };
        }
    }

    pub fn read(device: &str) -> Option<Vec<u16>> {
        Screen::open(device)?.read()
    }

    /// Sets it and reads it again: Windows may say yes and do nothing.
    pub fn write(device: &str, curve: &[u16]) -> Result<(), String> {
        let screen = Screen::open(device).ok_or("no screen")?;
        if curve.len() != SIZE {
            return Err("not a curve".into());
        }
        // SAFETY: as many values as Windows reads.
        let set = unsafe { SetDeviceGammaRamp(screen.0, curve.as_ptr().cast()) }.as_bool();
        if set && screen.read().is_some_and(|now| taken(&now, curve)) {
            Ok(())
        } else {
            Err("SetDeviceGammaRamp".into())
        }
    }
}

#[cfg(windows)]
pub use imp::{read, write};

#[cfg(not(windows))]
pub fn read(_: &str) -> Option<Vec<u16>> {
    None
}

#[cfg(not(windows))]
pub fn write(_: &str, _: &[u16]) -> Result<(), String> {
    Err("Windows only".into())
}
