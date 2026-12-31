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

/// True when one window in front of this one hides all of it. Anything that may
/// let it through (layered, as the overlays of the graphics drivers) doesn't
/// count, nor do several windows that only together hide it: when in doubt it
/// is seen.
pub fn is_covered(window: isize) -> bool {
    imp::is_covered(window)
}

/// How long ago the user last used the mouse or the keyboard, in any program.
pub fn idle_for() -> std::time::Duration {
    imp::idle_for()
}

/// Takes a window off the screen and the taskbar while its program goes on, or
/// puts it back.
pub fn show(window: isize, shown: bool) {
    imp::show(window, shown)
}

#[cfg(windows)]
mod imp {
    use std::time::Duration;

    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute,
    };
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetWindowLongW, IsIconic, IsWindowVisible,
        SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_SHOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        ShowWindow, SystemParametersInfoW, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };
    use windows::core::BOOL;

    fn attribute<T: Default>(window: HWND, which: DWMWINDOWATTRIBUTE) -> Option<T> {
        let mut value = T::default();
        // SAFETY: Windows writes at most the size given, in a value of ours.
        unsafe {
            DwmGetWindowAttribute(
                window,
                which,
                (&raw mut value).cast(),
                size_of::<T>() as u32,
            )
        }
        .ok()
        .map(|_| value)
    }

    struct Search {
        window: HWND,
        frame: RECT,
        covered: bool,
    }

    /// From the front to the back, until the window looked for or one over it.
    unsafe extern "system" fn over(one: HWND, search: LPARAM) -> BOOL {
        // SAFETY: the search passed to EnumWindows below, alive for the call.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        if one == search.window {
            return BOOL(0);
        }
        // SAFETY: only questions about a window.
        let solid = unsafe {
            IsWindowVisible(one).as_bool()
                && !IsIconic(one).as_bool()
                && GetWindowLongW(one, GWL_EXSTYLE) as u32 & (WS_EX_LAYERED | WS_EX_TRANSPARENT).0
                    == 0
        };
        let (mine, frame) = (search.frame, |one| {
            attribute::<RECT>(one, DWMWA_EXTENDED_FRAME_BOUNDS)
        });
        search.covered = solid
            && attribute::<u32>(one, DWMWA_CLOAKED) == Some(0)
            && frame(one).is_some_and(|its| {
                its.left <= mine.left
                    && its.top <= mine.top
                    && its.right >= mine.right
                    && its.bottom >= mine.bottom
            });
        BOOL(i32::from(!search.covered))
    }

    pub fn is_covered(window: isize) -> bool {
        let window = HWND(window as *mut _);
        let Some(frame) = attribute::<RECT>(window, DWMWA_EXTENDED_FRAME_BOUNDS) else {
            return false;
        };
        let mut search = Search {
            window,
            frame,
            covered: false,
        };
        // SAFETY: the search outlives the call; stopping early is an "error".
        let _ = unsafe { EnumWindows(Some(over), LPARAM(&raw mut search as isize)) };
        search.covered
    }

    pub fn idle_for() -> Duration {
        let mut last = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: Windows fills a value of ours; the count starts again every
        // 49 days, on both sides.
        let ms = unsafe {
            match GetLastInputInfo(&raw mut last).as_bool() {
                true => GetTickCount().wrapping_sub(last.dwTime),
                false => 0,
            }
        };
        Duration::from_millis(ms.into())
    }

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
    pub fn is_covered(_: isize) -> bool {
        false
    }
    pub fn idle_for() -> std::time::Duration {
        std::time::Duration::ZERO
    }
    pub fn show(_: isize, _: bool) {}
    pub fn animations_enabled() -> bool {
        true
    }
}
