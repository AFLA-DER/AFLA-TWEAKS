//! The monitors, their refresh rate (10/12/2026) and resolution (11/12/2026),
//! the user's requests: the rates and resolutions each one offers, which ones
//! it uses, and a way to switch. No administrator rights: Windows keeps the
//! choice for this user, as the Settings app does.

/// One monitor in use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// Windows' name for it, e.g. `\\.\DISPLAY1`: what `set_mode` takes.
    pub device: String,
    /// Its own name, e.g. "LG ULTRAGEAR" (Windows' generic name when unknown).
    pub name: String,
    /// The graphics card it is plugged into, e.g. "NVIDIA GeForce RTX 4070".
    pub adapter: String,
    pub primary: bool,
    pub width: u32,
    pub height: u32,
    /// The rate in use, in Hz.
    pub current_hz: u32,
    /// Every rate it offers at its current resolution, lowest first.
    pub rates: Vec<u32>,
    /// Every resolution it offers (width, height), the largest first
    /// (11/12/2026, the user's request).
    pub resolutions: Vec<(u32, u32)>,
}

impl Monitor {
    /// The highest rate it offers.
    pub fn max_hz(&self) -> u32 {
        self.rates.iter().copied().max().unwrap_or(self.current_hz)
    }

    /// Whether it already runs at its highest rate.
    pub fn at_max(&self) -> bool {
        self.current_hz >= self.max_hz()
    }

    /// The largest resolution it offers: usually the panel's own (native),
    /// the sharpest.
    pub fn max_resolution(&self) -> (u32, u32) {
        self.resolutions
            .first()
            .copied()
            .unwrap_or((self.width, self.height))
    }

    /// Whether it already uses its largest resolution.
    pub fn at_max_resolution(&self) -> bool {
        let (width, height) = self.max_resolution();
        u64::from(self.width) * u64::from(self.height) >= u64::from(width) * u64::from(height)
    }

    /// The resolutions worth offering: the largest ones with the same shape
    /// as the largest (another shape stretches the picture), at most `count`,
    /// and always the one in use.
    pub fn resolution_choices(&self, count: usize) -> Vec<(u32, u32)> {
        let (max_w, max_h) = self.max_resolution();
        let same_shape = |(w, h): (u32, u32)| {
            (i64::from(w) * i64::from(max_h) - i64::from(h) * i64::from(max_w)).abs()
                <= i64::from(max_w.max(max_h))
        };
        let mut choices: Vec<(u32, u32)> = self
            .resolutions
            .iter()
            .copied()
            .filter(|resolution| same_shape(*resolution))
            .take(count)
            .collect();
        let current = (self.width, self.height);
        if !choices.contains(&current) {
            choices.push(current);
        }
        choices.sort_by_key(|(w, h)| std::cmp::Reverse(u64::from(*w) * u64::from(*h)));
        choices
    }
}

/// Whether a monitor may be plugged into the motherboard rather than the
/// graphics card: it runs on an integrated chip (Intel) while the PC also has
/// another card. On a laptop that is normal for the built-in screen, so the
/// app only suggests a check.
pub fn maybe_on_motherboard(monitor: &Monitor, adapters: &[String]) -> bool {
    let integrated = |name: &str| name.to_lowercase().contains("intel");
    integrated(&monitor.adapter) && adapters.iter().any(|adapter| !integrated(adapter))
}

/// Why a rate could not be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RateError {
    /// The monitor or the card does not accept it.
    NotSupported,
    /// Windows refused for another reason (its code).
    Failed(i32),
}

#[cfg(windows)]
mod imp {
    use super::{Monitor, RateError};
    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
        QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    };
    use windows::Win32::Graphics::Gdi::{
        CDS_TEST, CDS_UPDATEREGISTRY, ChangeDisplaySettingsExW, DEVMODEW, DISP_CHANGE_BADMODE,
        DISP_CHANGE_SUCCESSFUL, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_PRIMARY_DEVICE,
        DISPLAY_DEVICEW, DM_DISPLAYFREQUENCY, DM_INTERLACED, DM_PELSHEIGHT, DM_PELSWIDTH,
        ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplayDevicesW,
        EnumDisplaySettingsW,
    };
    use windows::core::PCWSTR;

    fn text(wide: &[u16]) -> String {
        let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
        String::from_utf16_lossy(&wide[..end]).trim().to_string()
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Each active monitor's own name, by its Windows name (`\\.\DISPLAY1`).
    fn friendly_names() -> Vec<(String, String)> {
        let mut names = Vec::new();
        unsafe {
            let (mut path_count, mut mode_count) = (0u32, 0u32);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
                .is_err()
            {
                return names;
            }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
            if QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
            .is_err()
            {
                return names;
            }
            for path in paths.iter().take(path_count as usize) {
                let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
                source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
                source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
                source.header.adapterId = path.sourceInfo.adapterId;
                source.header.id = path.sourceInfo.id;
                let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
                target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
                target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
                target.header.adapterId = path.targetInfo.adapterId;
                target.header.id = path.targetInfo.id;
                if DisplayConfigGetDeviceInfo(&mut source.header) == 0
                    && DisplayConfigGetDeviceInfo(&mut target.header) == 0
                {
                    let name = text(&target.monitorFriendlyDeviceName);
                    if !name.is_empty() {
                        names.push((text(&source.viewGdiDeviceName), name));
                    }
                }
            }
        }
        names
    }

    fn mode(device: &[u16], index: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        unsafe { EnumDisplaySettingsW(PCWSTR(device.as_ptr()), index, &mut mode) }
            .as_bool()
            .then_some(mode)
    }

    /// The graphics adapters' names, once each.
    pub fn adapters() -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for index in 0.. {
            let mut device = DISPLAY_DEVICEW {
                cb: size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut device, 0) }.as_bool() {
                break;
            }
            let name = text(&device.DeviceString);
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    pub fn monitors() -> Vec<Monitor> {
        let friendly = friendly_names();
        let mut monitors = Vec::new();
        for index in 0.. {
            let mut adapter = DISPLAY_DEVICEW {
                cb: size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut adapter, 0) }.as_bool() {
                break;
            }
            if (adapter.StateFlags & DISPLAY_DEVICE_ACTIVE).0 == 0 {
                continue;
            }
            let device_name = text(&adapter.DeviceName);
            let device = wide(&device_name);
            let Some(current) = mode(&device, ENUM_CURRENT_SETTINGS) else {
                continue;
            };
            let (width, height, bits) = (
                current.dmPelsWidth,
                current.dmPelsHeight,
                current.dmBitsPerPel,
            );
            let modes = modes_of(&device, bits);
            let mut rates: Vec<u32> = modes
                .iter()
                .filter(|(w, h, _)| *w == width && *h == height)
                .map(|(_, _, hz)| *hz)
                .collect();
            rates.sort_unstable();
            rates.dedup();
            let mut resolutions: Vec<(u32, u32)> = modes.iter().map(|(w, h, _)| (*w, *h)).collect();
            resolutions.sort_by_key(|(w, h)| std::cmp::Reverse(u64::from(*w) * u64::from(*h)));
            resolutions.dedup();
            // Windows' generic name ("Generic PnP Monitor") when it has no other.
            let name = friendly
                .iter()
                .find(|(gdi, _)| *gdi == device_name)
                .map(|(_, name)| name.clone())
                .unwrap_or_else(|| {
                    let mut screen = DISPLAY_DEVICEW {
                        cb: size_of::<DISPLAY_DEVICEW>() as u32,
                        ..Default::default()
                    };
                    if unsafe { EnumDisplayDevicesW(PCWSTR(device.as_ptr()), 0, &mut screen, 0) }
                        .as_bool()
                    {
                        text(&screen.DeviceString)
                    } else {
                        device_name.clone()
                    }
                });
            monitors.push(Monitor {
                device: device_name,
                name,
                adapter: text(&adapter.DeviceString),
                primary: (adapter.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE).0 != 0,
                width,
                height,
                current_hz: current.dmDisplayFrequency,
                rates,
                resolutions,
            });
        }
        // The main screen first.
        monitors.sort_by_key(|monitor| !monitor.primary);
        monitors
    }

    /// Every (width, height, rate) the monitor offers at its color depth,
    /// interlaced ones left out.
    fn modes_of(device: &[u16], bits: u32) -> Vec<(u32, u32, u32)> {
        let mut modes = Vec::new();
        for i in 0.. {
            let Some(m) = mode(device, ENUM_DISPLAY_SETTINGS_MODE(i)) else {
                break;
            };
            let interlaced = unsafe { m.Anonymous2.dmDisplayFlags } & DM_INTERLACED.0 != 0;
            if m.dmBitsPerPel == bits && !interlaced && m.dmDisplayFrequency > 1 {
                modes.push((m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency));
            }
        }
        modes
    }

    /// The rate to use at a new resolution: the same as now if the monitor
    /// offers it there, otherwise the highest it offers there.
    pub fn rate_at(device: &str, width: u32, height: u32, now_hz: u32) -> Option<u32> {
        let name = wide(device);
        let current = mode(&name, ENUM_CURRENT_SETTINGS)?;
        let rates: Vec<u32> = modes_of(&name, current.dmBitsPerPel)
            .into_iter()
            .filter(|(w, h, _)| *w == width && *h == height)
            .map(|(_, _, hz)| hz)
            .collect();
        if rates.contains(&now_hz) {
            Some(now_hz)
        } else {
            rates.into_iter().max()
        }
    }

    pub fn set_mode(device: &str, width: u32, height: u32, hz: u32) -> Result<(), RateError> {
        let name = wide(device);
        let Some(mut mode) = mode(&name, ENUM_CURRENT_SETTINGS) else {
            return Err(RateError::NotSupported);
        };
        mode.dmPelsWidth = width;
        mode.dmPelsHeight = height;
        mode.dmDisplayFrequency = hz;
        mode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
        // Asked first without changing anything, so a refused rate never
        // touches the screen.
        for flags in [CDS_TEST, CDS_UPDATEREGISTRY] {
            let result = unsafe {
                ChangeDisplaySettingsExW(PCWSTR(name.as_ptr()), Some(&mode), None, flags, None)
            };
            if result == DISP_CHANGE_BADMODE {
                return Err(RateError::NotSupported);
            }
            if result != DISP_CHANGE_SUCCESSFUL {
                return Err(RateError::Failed(result.0));
            }
        }
        Ok(())
    }

    /// Moves and, if needed, shrinks this program's windows so each one lies
    /// whole in the usable area of its screen (without the taskbar).
    pub fn fit_own_windows() {
        use windows::Win32::Foundation::{HWND, LPARAM, RECT};
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        };
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
            IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
        };
        use windows::core::BOOL;

        unsafe extern "system" fn each(window: HWND, _: LPARAM) -> BOOL {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(window, Some(&mut pid));
                // A maximized window already fills its screen, Windows sees to it.
                if pid != GetCurrentProcessId()
                    || !IsWindowVisible(window).as_bool()
                    || IsIconic(window).as_bool()
                    || IsZoomed(window).as_bool()
                {
                    return BOOL(1);
                }
                let mut rect = RECT::default();
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let screen = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
                if GetWindowRect(window, &mut rect).is_err()
                    || !GetMonitorInfoW(screen, &mut info).as_bool()
                {
                    return BOOL(1);
                }
                let now = (rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top);
                let work = info.rcWork;
                let area = (work.left, work.top, work.right - work.left, work.bottom - work.top);
                let (x, y, width, height) = super::fit_rect(now, area);
                if (x, y, width, height) != now {
                    let _ = SetWindowPos(
                        window,
                        None,
                        x,
                        y,
                        width,
                        height,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            BOOL(1)
        }

        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(0));
        }
    }
}

#[cfg(windows)]
pub use imp::{adapters, fit_own_windows, monitors, rate_at, set_mode};

/// A window (x, y, width, height) moved and, if it is bigger, shrunk to lie
/// whole in `area`: after a smaller resolution no part of the app is left
/// off the screen (the author's request of 11/12/2026).
pub fn fit_rect(window: (i32, i32, i32, i32), area: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (x, y, width, height) = window;
    let (left, top, area_width, area_height) = area;
    let width = width.min(area_width);
    let height = height.min(area_height);
    (
        x.clamp(left, left + area_width - width),
        y.clamp(top, top + area_height - height),
        width,
        height,
    )
}

#[cfg(not(windows))]
pub fn fit_own_windows() {}

#[cfg(not(windows))]
pub fn monitors() -> Vec<Monitor> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn adapters() -> Vec<String> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn rate_at(_device: &str, _width: u32, _height: u32, _now_hz: u32) -> Option<u32> {
    None
}

#[cfg(not(windows))]
pub fn set_mode(_device: &str, _width: u32, _height: u32, _hz: u32) -> Result<(), RateError> {
    Err(RateError::NotSupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(adapter: &str, current: u32, rates: &[u32]) -> Monitor {
        Monitor {
            device: r"\\.\DISPLAY1".into(),
            name: "Test".into(),
            adapter: adapter.into(),
            primary: true,
            width: 2560,
            height: 1440,
            current_hz: current,
            rates: rates.to_vec(),
            resolutions: vec![(2560, 1440), (1920, 1200), (1920, 1080), (1280, 720), (1024, 768)],
        }
    }

    #[test]
    fn the_highest_rate_is_the_max() {
        let monitor = screen("NVIDIA", 60, &[60, 120, 165]);
        assert_eq!(monitor.max_hz(), 165);
        assert!(!monitor.at_max());
        assert!(screen("NVIDIA", 165, &[60, 165]).at_max());
        // No list from Windows: what it uses counts as the max.
        assert!(screen("NVIDIA", 60, &[]).at_max());
    }

    #[test]
    fn a_window_too_big_or_off_the_screen_is_brought_inside_it() {
        let screen = (1920, 0, 1280, 680);
        // Bigger than the screen: shrunk and moved to its corner.
        assert_eq!(fit_rect((1950, 40, 1600, 900), screen), (1920, 0, 1280, 680));
        // Fits but hangs off the right and bottom: moved back in.
        assert_eq!(fit_rect((2900, 500, 600, 400), screen), (2600, 280, 600, 400));
        // Already inside: unchanged.
        assert_eq!(fit_rect((2000, 50, 800, 500), screen), (2000, 50, 800, 500));
    }

    #[test]
    fn the_resolutions_offered_keep_the_shape_and_the_one_in_use() {
        let mut monitor = screen("NVIDIA", 60, &[60]);
        assert_eq!(monitor.max_resolution(), (2560, 1440));
        assert!(monitor.at_max_resolution());
        // 16:9 only, the largest first; 1920 x 1200 and 1024 x 768 have another shape.
        assert_eq!(
            monitor.resolution_choices(5),
            vec![(2560, 1440), (1920, 1080), (1280, 720)]
        );
        // A resolution of another shape in use is still offered.
        monitor.width = 1024;
        monitor.height = 768;
        assert!(!monitor.at_max_resolution());
        assert!(monitor.resolution_choices(2).contains(&(1024, 768)));
        assert_eq!(monitor.resolution_choices(2).len(), 3);
    }

    #[test]
    fn an_intel_screen_beside_another_card_may_be_on_the_motherboard() {
        let adapters = [
            "Intel(R) UHD Graphics 770".to_string(),
            "NVIDIA GeForce RTX 4070".into(),
        ];
        assert!(maybe_on_motherboard(
            &screen("Intel(R) UHD Graphics 770", 60, &[60]),
            &adapters
        ));
        assert!(!maybe_on_motherboard(
            &screen("NVIDIA GeForce RTX 4070", 60, &[60]),
            &adapters
        ));
        let only_intel = ["Intel(R) UHD Graphics 770".to_string()];
        assert!(!maybe_on_motherboard(
            &screen("Intel(R) UHD Graphics 770", 60, &[60]),
            &only_intel
        ));
    }
}
