//! Windows display preferences that the app follows. Read-only.

/// True when Windows shows animations: Settings > Accessibility > Visual effects >
/// Animation effects (`SPI_GETCLIENTAREAANIMATION`). If it can't be read, animations are on.
pub fn animations_enabled() -> bool {
    imp::animations_enabled()
}

/// True when the window is minimized or hidden: nothing of it is seen.
pub fn is_minimized(window: isize) -> bool {
    imp::is_minimized(window)
}

/// Takes a window off the screen and the taskbar while its program goes on, or
/// puts it back.
pub fn show(window: isize, shown: bool) {
    imp::show(window, shown)
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, IsWindowVisible, SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_SHOW,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, ShowWindow, SystemParametersInfoW,
    };

    pub fn is_minimized(window: isize) -> bool {
        // SAFETY: only questions; a window that is gone isn't seen either.
        let window = HWND(window as *mut _);
        unsafe { IsIconic(window).as_bool() || !IsWindowVisible(window).as_bool() }
    }

    pub fn show(window: isize, shown: bool) {
        let how = if shown { SW_SHOW } else { SW_HIDE };
        // SAFETY: a window that is gone is left alone.
        let _ = unsafe { ShowWindow(HWND(window as *mut _), how) };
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
    pub fn show(_: isize, _: bool) {}
    pub fn animations_enabled() -> bool {
        true
    }
}
