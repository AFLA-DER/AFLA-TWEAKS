//! Windows display preferences that the app follows. Read-only.

/// True when Windows shows animations: Settings > Accessibility > Visual effects >
/// Animation effects (`SPI_GETCLIENTAREAANIMATION`). If it can't be read, animations are on.
pub fn animations_enabled() -> bool {
    imp::animations_enabled()
}

#[cfg(windows)]
mod imp {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };

    pub fn animations_enabled() -> bool {
        // A Win32 BOOL: 0 is false, anything else is true.
        let mut value: i32 = 1;
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some(&mut value as *mut i32 as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        read.is_err() || value != 0
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn animations_enabled() -> bool {
        true
    }
}
