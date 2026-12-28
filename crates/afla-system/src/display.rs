//! The monitors, their refresh rate (10/12/2026) and resolution (11/12/2026),
//! the user's requests: the rates and resolutions each one offers, which ones
//! it uses, and a way to switch. No administrator rights: Windows keeps the
//! choice for this user, as the Settings app does.

pub mod curve;
pub mod filter;
pub mod hdr;
pub mod layout;
pub mod night;
pub mod profiles;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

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
        let biggest = self.max_resolution();
        let mut choices: Vec<(u32, u32)> = self
            .resolutions
            .iter()
            .copied()
            .filter(|resolution| same_shape(*resolution, biggest))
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

/// The same shape, give or take a pixel.
pub fn same_shape((w, h): (u32, u32), (max_w, max_h): (u32, u32)) -> bool {
    (i64::from(w) * i64::from(max_h) - i64::from(h) * i64::from(max_w)).abs()
        <= i64::from(max_w.max(max_h))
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

/// What Windows did with a mode it did not refuse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switched {
    /// Done at once.
    Now,
    /// Windows needs the PC restarted for it (DISP_CHANGE_RESTART). A mode
    /// tried or a way back then changed nothing; "Keep" saved the mode for
    /// the next start (it is already in use).
    AtRestart,
}

/// What an answer of `ChangeDisplaySettingsExW` means: DISP_CHANGE_SUCCESSFUL
/// (0), DISP_CHANGE_RESTART (1), DISP_CHANGE_BADMODE (-2) or another refusal
/// (below 0).
#[cfg_attr(not(windows), allow(dead_code))]
fn outcome(code: i32) -> Result<Switched, RateError> {
    match code {
        0 => Ok(Switched::Now),
        1 => Ok(Switched::AtRestart),
        -2 => Err(RateError::NotSupported),
        code => Err(RateError::Failed(code)),
    }
}

/// What was asked of Windows for a monitor, for the record of the modes
/// tried and not kept.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
enum Step {
    /// A mode tried: in use at once, saved nowhere.
    Try,
    /// "Keep": the mode in use saved as the one Windows starts with.
    Keep,
    /// Back to the mode Windows has saved.
    PutBack,
}

/// The monitors a trial switched and nothing kept or put back yet, by their
/// Windows name: what `revert_untried` puts back.
static TRIED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Held by a trial from its first question to Windows until it is noted in
/// `TRIED`, so `revert_untried` waits for a trial under way and then puts it
/// back: the switch never lands after the app has put the modes back.
static SWITCHING: Mutex<()> = Mutex::new(());

/// Set by `revert_untried`: the app is ending, so no trial switches any more,
/// not even one asked for just before and not started yet.
static CLOSING: AtomicBool = AtomicBool::new(false);

/// How long `revert_untried` waits for a trial under way. Windows takes a
/// second or two to switch; the bound only keeps a switch that never ends
/// from holding the window as it closes.
const SWITCH_WAIT: Duration = Duration::from_secs(4);

/// `lock` once it is free, waiting at most `bound` and calling `idle` between
/// tries; a lock poisoned by a panic counts as free.
fn wait_for(
    lock: &Mutex<()>,
    bound: Duration,
    mut idle: impl FnMut(),
) -> Option<MutexGuard<'_, ()>> {
    let deadline = Instant::now() + bound;
    loop {
        match lock.try_lock() {
            Ok(guard) => return Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => idle(),
            Err(TryLockError::WouldBlock) => return None,
        }
    }
}

#[cfg(not(windows))]
fn wait_a_moment() {
    std::thread::sleep(Duration::from_millis(10));
}

/// Updates `tried` after `step` on `device` ended with `result`.
fn record(
    tried: &mut BTreeSet<String>,
    device: &str,
    step: Step,
    result: Result<Switched, RateError>,
) {
    match (step, result) {
        // In use now, while Windows still has the mode before it saved.
        (Step::Try, Ok(Switched::Now)) => {
            tried.insert(device.to_string());
        }
        // Saved, so Windows starts with the mode in use; or the monitor is
        // back to the mode saved.
        (Step::Keep, Ok(_)) | (Step::PutBack, Ok(Switched::Now)) => {
            tried.remove(device);
        }
        // Nothing changed on the screen or in what Windows saved: a mode
        // tried before still waits to be kept or put back.
        _ => {}
    }
}

/// `record` on the process-wide record. Never called with Windows at work, so
/// the record is never locked while Windows answers.
#[cfg_attr(not(windows), allow(dead_code))]
fn note(device: &str, step: Step, result: Result<Switched, RateError>) {
    if let Ok(mut tried) = TRIED.lock() {
        record(&mut tried, device, step, result);
    }
}

#[cfg(windows)]
mod imp {
    use super::{CLOSING, Monitor, RateError, SWITCHING, Step, Switched};
    use std::sync::PoisonError;
    use std::sync::atomic::Ordering;
    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
        QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    };
    use windows::Win32::Graphics::Gdi::{
        CDS_NORESET, CDS_TEST, CDS_TYPE, CDS_UPDATEREGISTRY, ChangeDisplaySettingsExW, DEVMODEW,
        DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_PRIMARY_DEVICE, DISPLAY_DEVICEW,
        DM_DISPLAYFIXEDOUTPUT, DM_DISPLAYFREQUENCY, DM_INTERLACED, DM_PELSHEIGHT, DM_PELSWIDTH,
        DMDFO_STRETCH, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplayDevicesW,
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

    /// The mode in use on the monitor `name`, with another size and rate. A
    /// size of another shape than the screen's fills it, without black bars.
    fn mode_with(name: &[u16], width: u32, height: u32, hz: u32) -> Option<DEVMODEW> {
        let mut found = mode(name, ENUM_CURRENT_SETTINGS)?;
        let all = modes_of(name, found.dmBitsPerPel);
        let biggest = all
            .iter()
            .max_by_key(|(w, h, _)| u64::from(*w) * u64::from(*h));
        let fills = biggest.is_some_and(|(w, h, _)| !super::same_shape((width, height), (*w, *h)));
        found.dmPelsWidth = width;
        found.dmPelsHeight = height;
        found.dmDisplayFrequency = hz;
        found.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
        if fills {
            found.Anonymous1.Anonymous2.dmDisplayFixedOutput = DMDFO_STRETCH;
            found.dmFields |= DM_DISPLAYFIXEDOUTPUT;
        }
        Some(found)
    }

    /// The size in use now.
    pub fn size(device: &str) -> Option<(u32, u32)> {
        let now = mode(&wide(device), ENUM_CURRENT_SETTINGS)?;
        Some((now.dmPelsWidth, now.dmPelsHeight))
    }

    /// A size for as long as a game is open: saved nowhere, and not among the
    /// trials the window takes back when it closes. `put_back` ends it.
    pub fn lend(device: &str, width: u32, height: u32) -> Result<Switched, RateError> {
        let name = wide(device);
        let now = mode(&name, ENUM_CURRENT_SETTINGS).ok_or(RateError::NotSupported)?;
        let hz = rate_at(device, width, height, now.dmDisplayFrequency);
        let mode = hz.and_then(|hz| mode_with(&name, width, height, hz));
        match try_mode(&name, mode.ok_or(RateError::NotSupported)?)? {
            Switched::Now => Ok(Switched::Now),
            Switched::AtRestart => Err(RateError::NotSupported),
        }
    }

    /// Asked first without changing anything, so a refused mode never touches
    /// the screen. A driver that can't fill the screen still gives the size
    /// (`layout::filling` then says so; asking with SetDisplayConfig is of no
    /// use, NVIDIA's driver ignores the scaling there).
    fn try_mode(name: &[u16], mut mode: DEVMODEW) -> Result<Switched, RateError> {
        let mut asked = change(name, Some(&mode), CDS_TEST);
        if asked.is_err() && mode.dmFields.contains(DM_DISPLAYFIXEDOUTPUT) {
            mode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
            asked = change(name, Some(&mode), CDS_TEST);
        }
        match asked {
            Ok(Switched::Now) => change(name, Some(&mode), CDS_TYPE(0)),
            other => other,
        }
    }

    /// Asks Windows for `mode` on the monitor `name`; with no mode, for the
    /// one it has saved.
    fn change(
        name: &[u16],
        mode: Option<&DEVMODEW>,
        flags: CDS_TYPE,
    ) -> Result<Switched, RateError> {
        let result = unsafe {
            ChangeDisplaySettingsExW(
                PCWSTR(name.as_ptr()),
                mode.map(|mode| mode as *const DEVMODEW),
                None,
                flags,
                None,
            )
        };
        super::outcome(result.0)
    }

    /// Tries a mode: in use at once and saved nowhere (flags 0), so a
    /// restart, a sign-out or `put_back` brings back the one Windows has
    /// saved. Only `keep_mode` saves it (SYS-3).
    pub fn set_mode(device: &str, width: u32, height: u32, hz: u32) -> Result<Switched, RateError> {
        // Held until the trial is noted, so `revert_untried` waits for it.
        let _switching = SWITCHING.lock().unwrap_or_else(PoisonError::into_inner);
        if CLOSING.load(Ordering::SeqCst) {
            // The app is ending and has put back the modes tried: nothing
            // switches now. Never shown, as the window is gone
            // (DISP_CHANGE_FAILED).
            return Err(RateError::Failed(-1));
        }
        let name = wide(device);
        let result = match mode_with(&name, width, height, hz) {
            Some(mode) => try_mode(&name, mode),
            None => Err(RateError::NotSupported),
        };
        super::note(device, Step::Try, result);
        result
    }

    /// "Keep": saves the mode tried as the one Windows starts with. It is
    /// already in use, so it is not set again (CDS_NORESET).
    pub fn keep_mode(
        device: &str,
        width: u32,
        height: u32,
        hz: u32,
    ) -> Result<Switched, RateError> {
        let name = wide(device);
        let result = match mode_with(&name, width, height, hz) {
            Some(mode) => change(&name, Some(&mode), CDS_UPDATEREGISTRY | CDS_NORESET),
            None => Err(RateError::NotSupported),
        };
        super::note(device, Step::Keep, result);
        result
    }

    /// Back to the mode Windows has saved for the monitor: the one kept last.
    pub fn put_back(device: &str) -> Result<Switched, RateError> {
        let result = change(&wide(device), None, CDS_TYPE(0));
        super::note(device, Step::PutBack, result);
        result
    }

    /// While the window's thread waits for a switch under way: first it takes
    /// the messages other threads send it (Windows tells every window of the
    /// new mode), so a switch that waits for its answer is not held up, then
    /// it rests a moment. Messages posted to it stay in the queue.
    pub(super) fn wait_a_moment() {
        use windows::Win32::UI::WindowsAndMessaging::{
            MSG, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW,
        };
        let mut message = MSG::default();
        unsafe {
            let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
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
            EnumWindows, GWL_EXSTYLE, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId,
            IsIconic, IsWindowVisible, IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
        };
        use windows::core::BOOL;

        unsafe extern "system" fn each(window: HWND, _: LPARAM) -> BOOL {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(window, Some(&mut pid));
                if pid != GetCurrentProcessId()
                    || !super::is_fit_candidate(
                        GetWindowLongW(window, GWL_EXSTYLE) as u32,
                        IsWindowVisible(window).as_bool(),
                        IsIconic(window).as_bool(),
                        IsZoomed(window).as_bool(),
                    )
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
                let now = (
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                );
                let work = info.rcWork;
                let area = (
                    work.left,
                    work.top,
                    work.right - work.left,
                    work.bottom - work.top,
                );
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

    #[cfg(test)]
    mod probe {
        use super::*;

        /// Asks only: no screen changes.
        #[test]
        #[ignore = "reads this PC"]
        fn prints_what_each_screen_takes() {
            for monitor in monitors() {
                let name = wide(&monitor.device);
                let now = mode(&name, ENUM_CURRENT_SETTINGS).unwrap();
                println!("{} {:?}", monitor.name, monitor.resolutions);
                let sizes = [(1280, 1024), (1440, 1080), (1024, 768), (1080, 1080)];
                for (w, h) in sizes {
                    let hz = rate_at(&monitor.device, w, h, now.dmDisplayFrequency);
                    let Some(with) = mode_with(&name, w, h, hz.unwrap_or(60)) else {
                        continue;
                    };
                    let mut bare = with;
                    bare.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
                    println!(
                        "{w}x{h} {hz:?} stretched {:?} bare {:?}",
                        change(&name, Some(&with), CDS_TEST),
                        change(&name, Some(&bare), CDS_TEST),
                    );
                }
            }
        }

        /// AFLA_TEST_SCREEN: a piece of the screen's Windows name. A size its
        /// driver doesn't list is added, used for some seconds and removed.
        #[test]
        #[ignore = "changes a real screen and its driver's list"]
        fn a_size_of_ones_own_is_added_used_and_removed() {
            let piece = std::env::var("AFLA_TEST_SCREEN").unwrap();
            let all = monitors();
            let screen = all.iter().find(|one| one.name.contains(&piece)).unwrap();
            let (device, size) = (screen.device.as_str(), (1440, 1080));
            assert!(!screen.resolutions.contains(&size));
            let before = self::size(device);
            let native = screen.max_resolution();
            println!("had {:?}", crate::graphics::own_sizes(device));
            println!(
                "add {:?}",
                crate::graphics::own_add(device, size, native, 60)
            );
            println!("has {:?}", crate::graphics::own_sizes(device));
            println!("rate {:?}", rate_at(device, size.0, size.1, 60));
            println!("lend {:?}", lend(device, size.0, size.1));
            std::thread::sleep(std::time::Duration::from_secs(3));
            let during = self::size(device);
            let fills = crate::display::layout::filling(device);
            println!("{before:?} -> {during:?}, {fills:?}");
            println!("back {:?}", put_back(device));
            println!("remove {:?}", crate::graphics::own_remove(device, size));
            println!("left {:?}", crate::graphics::own_sizes(device));
            std::thread::sleep(std::time::Duration::from_secs(2));
            assert_eq!(self::size(device), before);
            assert_eq!(during, Some(size));
        }
    }
}

#[cfg(windows)]
use imp::wait_a_moment;
#[cfg(windows)]
pub use imp::{
    adapters, fit_own_windows, keep_mode, lend, monitors, put_back, rate_at, set_mode, size,
};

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

/// WS_EX_TOOLWINDOW: every GPUI popup has it, the tray menu among them.
const TOOL_WINDOW: u32 = 0x0000_0080;

/// A window of this program that `fit_own_windows` may move: shown, neither
/// minimized nor maximized (a maximized window already fills its screen,
/// Windows sees to it), and not a tool window, so a display change never
/// moves or resizes an open menu.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_fit_candidate(ex_style: u32, visible: bool, iconic: bool, zoomed: bool) -> bool {
    ex_style & TOOL_WINDOW == 0 && visible && !iconic && !zoomed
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
pub fn set_mode(_device: &str, _width: u32, _height: u32, _hz: u32) -> Result<Switched, RateError> {
    Err(RateError::NotSupported)
}

#[cfg(not(windows))]
pub fn keep_mode(
    _device: &str,
    _width: u32,
    _height: u32,
    _hz: u32,
) -> Result<Switched, RateError> {
    Err(RateError::NotSupported)
}

#[cfg(not(windows))]
pub fn put_back(_device: &str) -> Result<Switched, RateError> {
    Err(RateError::NotSupported)
}

#[cfg(not(windows))]
pub fn size(_device: &str) -> Option<(u32, u32)> {
    None
}

#[cfg(not(windows))]
pub fn lend(_device: &str, _width: u32, _height: u32) -> Result<Switched, RateError> {
    Err(RateError::NotSupported)
}

/// Puts back every monitor whose mode was tried and not kept yet: each goes
/// to the mode Windows has saved for it (`ChangeDisplaySettingsExW` with no
/// mode and flags 0). With nothing tried it does nothing, and no screen
/// flickers. Synchronous: it returns once Windows has answered, so the window
/// can call it while it closes (app.rs, `on_window_should_close`) and the PC
/// never keeps a mode the user did not confirm. Called there on the window's
/// thread, Windows may resize the app's windows while GPUI is busy (as in
/// UI-1); at close that is accepted, and a thread joined there would gain
/// nothing. A trial still switching when it is called is waited for, at most
/// `SWITCH_WAIT`, and put back too; with none it returns at once. After it, no
/// trial switches any more in this process: both callers end the app.
pub fn revert_untried() {
    // First, so a trial asked for and not started yet never switches.
    CLOSING.store(true, Ordering::SeqCst);
    // A trial under way ends and is noted first. Past the bound, what the
    // record holds is put back all the same.
    let _switching = wait_for(&SWITCHING, SWITCH_WAIT, wait_a_moment);
    // Taken out first: `put_back` notes its answer in the record, and the
    // record is never locked while Windows answers. A poisoned lock still
    // holds the monitors to put back.
    let mut tried = TRIED.lock().unwrap_or_else(PoisonError::into_inner);
    let devices = std::mem::take(&mut *tried);
    drop(tried);
    // The whole arrangement on trial, if there is one.
    let _ = layout::put_back();
    for device in devices {
        // Best effort: a monitor Windows does not put back keeps its mode
        // until the next restart or sign-out, which brings back the saved one.
        let _ = put_back(&device);
    }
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
            resolutions: vec![
                (2560, 1440),
                (1920, 1200),
                (1920, 1080),
                (1280, 720),
                (1024, 768),
            ],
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
        assert_eq!(
            fit_rect((1950, 40, 1600, 900), screen),
            (1920, 0, 1280, 680)
        );
        // Fits but hangs off the right and bottom: moved back in.
        assert_eq!(
            fit_rect((2900, 500, 600, 400), screen),
            (2600, 280, 600, 400)
        );
        // Already inside: unchanged.
        assert_eq!(fit_rect((2000, 50, 800, 500), screen), (2000, 50, 800, 500));
    }

    #[test]
    fn a_tool_window_such_as_the_tray_menu_is_never_moved() {
        assert!(is_fit_candidate(0, true, false, false));
        // WS_EX_APPWINDOW and the like do not matter.
        assert!(is_fit_candidate(0x0004_0000, true, false, false));
        assert!(!is_fit_candidate(TOOL_WINDOW, true, false, false));
        assert!(!is_fit_candidate(0, false, false, false));
        assert!(!is_fit_candidate(0, true, true, false));
        assert!(!is_fit_candidate(0, true, false, true));
        #[cfg(windows)]
        assert_eq!(
            TOOL_WINDOW,
            windows::Win32::UI::WindowsAndMessaging::WS_EX_TOOLWINDOW.0
        );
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

    #[test]
    fn windows_answers_mean_done_at_restart_or_refused() {
        assert_eq!(outcome(0), Ok(Switched::Now));
        // DISP_CHANGE_RESTART is not a refusal.
        assert_eq!(outcome(1), Ok(Switched::AtRestart));
        assert_eq!(outcome(-2), Err(RateError::NotSupported));
        assert_eq!(outcome(-1), Err(RateError::Failed(-1)));
        assert_eq!(outcome(-5), Err(RateError::Failed(-5)));
    }

    #[test]
    fn only_a_mode_tried_and_not_kept_or_put_back_waits_to_be_put_back() {
        // A local record: the process-wide one is left alone.
        let mut tried = BTreeSet::new();
        let (one, two) = (r"\\.\DISPLAY1", r"\\.\DISPLAY2");
        // Refused or waiting for a restart: nothing changed on the screen.
        record(&mut tried, one, Step::Try, Ok(Switched::AtRestart));
        record(&mut tried, one, Step::Try, Err(RateError::NotSupported));
        record(&mut tried, one, Step::Try, Err(RateError::Failed(-1)));
        assert!(tried.is_empty());
        record(&mut tried, one, Step::Try, Ok(Switched::Now));
        record(&mut tried, two, Step::Try, Ok(Switched::Now));
        assert_eq!(tried.len(), 2);
        // A Keep that failed or a way back that changed nothing leaves it.
        record(&mut tried, one, Step::Keep, Err(RateError::Failed(-1)));
        record(&mut tried, one, Step::PutBack, Ok(Switched::AtRestart));
        record(&mut tried, one, Step::PutBack, Err(RateError::Failed(-1)));
        assert!(tried.contains(one));
        // Back to the mode saved: forgotten, and the other monitor stays.
        record(&mut tried, one, Step::PutBack, Ok(Switched::Now));
        assert!(!tried.contains(one));
        assert!(tried.contains(two));
        // Kept, at once or for the next start: forgotten.
        record(&mut tried, two, Step::Keep, Ok(Switched::AtRestart));
        assert!(tried.is_empty());
        record(&mut tried, one, Step::Try, Ok(Switched::Now));
        record(&mut tried, one, Step::Keep, Ok(Switched::Now));
        assert!(tried.is_empty());
    }

    /// A thread that holds `lock` for `hold`, started once it holds it.
    fn hold_for(lock: &std::sync::Arc<Mutex<()>>, hold: Duration) -> std::thread::JoinHandle<()> {
        let lock = std::sync::Arc::clone(lock);
        let (held, is_held) = std::sync::mpsc::channel();
        let holder = std::thread::spawn(move || {
            let _guard = lock.lock().unwrap();
            held.send(()).unwrap();
            std::thread::sleep(hold);
        });
        is_held.recv().unwrap();
        holder
    }

    #[test]
    fn a_switch_under_way_is_waited_for_up_to_the_bound() {
        // A local lock: the process-wide one is left alone, and no test asks
        // Windows to switch anything.
        let lock = std::sync::Arc::new(Mutex::new(()));
        let idle = || std::thread::sleep(Duration::from_millis(1));
        // Free: taken at once.
        assert!(wait_for(&lock, Duration::ZERO, idle).is_some());
        // A switch that ends in time is waited for.
        let holder = hold_for(&lock, Duration::from_millis(50));
        assert!(wait_for(&lock, Duration::from_secs(5), idle).is_some());
        holder.join().unwrap();
        // One that does not end in time: given up at the bound.
        let holder = hold_for(&lock, Duration::from_secs(1));
        assert!(wait_for(&lock, Duration::from_millis(100), idle).is_none());
        holder.join().unwrap();
        // A switch that panicked leaves the lock free.
        let poisoner = std::sync::Arc::clone(&lock);
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.lock().unwrap();
            panic!("a switch that panicked");
        })
        .join();
        assert!(lock.is_poisoned());
        assert!(wait_for(&lock, Duration::ZERO, idle).is_some());
    }
}
