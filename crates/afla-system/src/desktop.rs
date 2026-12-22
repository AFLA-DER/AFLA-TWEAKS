//! Windows display preferences that the app follows. Read-only.

/// True when Windows shows animations: Settings > Accessibility > Visual effects >
/// Animation effects (`SPI_GETCLIENTAREAANIMATION`). If it can't be read, animations are on.
pub fn animations_enabled() -> bool {
    imp::animations_enabled()
}

/// True when the window is minimized: nothing of it is seen.
pub fn is_minimized(window: isize) -> bool {
    imp::is_minimized(window)
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        SystemParametersInfoW,
    };

    pub fn is_minimized(window: isize) -> bool {
        // SAFETY: only a question; a window that is gone answers no.
        unsafe { IsIconic(HWND(window as *mut _)).as_bool() }
    }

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
    pub fn is_minimized(_: isize) -> bool {
        false
    }
    pub fn animations_enabled() -> bool {
        true
    }
}
