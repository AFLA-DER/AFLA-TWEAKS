//! The icon by the clock (the notification area), shown by the resident: a
//! hidden window that owns the icon and turns the shell's clicks into
//! [`TrayInput`]s; plus the monitor and foreground helpers that the menu and
//! the window use.
//!
//! What a click means, where the menu goes and the tooltip's text are pure
//! logic, in [`afla_core::tray`].

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use afla_core::tray::{Monitor, TIP_MAX_UNITS, TrayInput};

/// Changes the icon from any thread while [`run`] shows it.
#[derive(Clone)]
pub struct TrayControl(Arc<Shared>);

/// What a [`TrayControl`] shares with the icon's thread.
#[cfg_attr(not(windows), allow(dead_code))]
struct Shared {
    /// The hidden window's handle as a plain number: a handle type would not
    /// cross threads.
    window: isize,
    /// The tooltip in UTF-16, read by the window when it is told. The message
    /// itself carries nothing, so one posted by another program cannot point
    /// anywhere.
    tip: Mutex<Vec<u16>>,
    /// Set once the window is gone, so nothing is posted to a handle Windows
    /// may give to another window.
    gone: AtomicBool,
}

impl TrayControl {
    /// Replaces the icon's tooltip.
    pub fn set_tooltip(&self, text: &str) {
        imp::set_tooltip(&self.0, text)
    }

    /// Removes the icon and ends [`run`], which returns [`TrayEnd::Closed`].
    pub fn close(&self) {
        imp::close(&self.0)
    }
}

/// How [`run`] ended.
#[derive(Debug, PartialEq, Eq)]
pub enum TrayEnd {
    /// [`TrayControl::close`] removed the icon.
    Closed,
    /// Windows is signing out or shutting down: `on_session_end` ran and the
    /// icon is gone.
    SessionEnded,
    /// The hidden window that owns the icon could not be made, and why.
    Failed(String),
}

/// Shows the icon with `tooltip` and runs its message loop on the calling
/// thread until [`TrayControl::close`] or the end of the Windows session.
///
/// - `ready` gets the control, to hand to other threads, as soon as the hidden
///   window exists and before the icon is added: the icon may still be waiting
///   for Explorer then.
/// - While Explorer cannot take the icon (at sign-in), adding it is tried
///   again every 2 s for a minute, and then whenever Explorer announces a new
///   taskbar; the loop keeps running meanwhile.
/// - `on_input` gets each click, with its time in µs since the Unix epoch.
/// - `on_session_end` runs inside the session's end, before the icon goes; it
///   must bound its own wait.
pub fn run(
    tooltip: &str,
    ready: impl FnOnce(TrayControl),
    on_input: impl FnMut(TrayInput, u64) + 'static,
    on_session_end: impl FnOnce() + 'static,
) -> TrayEnd {
    imp::run(tooltip, ready, on_input, on_session_end)
}

/// The small icon's size at the primary monitor's DPI.
#[cfg(windows)]
pub(crate) fn icon_px() -> i32 {
    imp::icon_px()
}

/// The monitor nearest to a point: its id, its area and its work area (without
/// the taskbar), all in physical pixels.
pub fn monitor_at(x: i32, y: i32) -> Option<Monitor> {
    imp::monitor_at(x, y)
}

/// Passes on to process `pid` the right to take the foreground, which the
/// shell gave this process with the click. True if Windows allowed it.
pub fn allow_foreground(pid: u32) -> bool {
    imp::allow_foreground(pid)
}

/// Brings the main window of process `pid` to the front, restored if it was
/// minimized, with plain window calls: never synthesized input. It stays a
/// window like the others: the next one the user clicks covers it. True if it
/// came forward with the keyboard.
pub fn bring_forward(pid: u32) -> bool {
    imp::bring_forward(pid)
}

/// The window in front of the user belongs to the calling thread. A window
/// that is its thread's active one (what GPUI calls active) is in front only
/// when this holds too: Windows can keep a new window from the front while
/// still making it its thread's active window.
pub fn foreground_is_this_thread() -> bool {
    imp::foreground_is_this_thread()
}

/// Gives a window in its place, without a title bar, the frame of Windows' own
/// menus: rounded corners, a shadow and a border of this color (0xBBGGRR). None
/// of it makes the window bigger, and the invisible border Windows gives to its
/// other windows goes away: the window is only what it shows, also for what
/// takes a picture of it. `window` is the
/// window's handle (HWND) as a number.
pub fn like_a_menu(window: isize, border: u32) {
    imp::like_a_menu(window, border)
}

/// Hides a window from the screen, or shows it, without Windows treating it as
/// hidden: it still gets its place, the foreground and its frames. The tray
/// menu stays covered until its first frame is ready.
pub fn cover(window: isize, covered: bool) {
    imp::cover(window, covered)
}

/// While this is held, every window the calling thread shows is covered
/// ([`cover`]) just before it is on the screen: whoever opens it uncovers it
/// once it is drawn.
pub struct Covering(#[allow(dead_code, reason = "it ends when dropped")] imp::Hook);

pub fn cover_what_opens() -> Covering {
    Covering(imp::Hook::new())
}

/// Gives this process's memory back to Windows as far as it can (its working
/// set), for the spare, which waits long without drawing: the pages come back
/// one by one as it touches them. What it has reserved stays reserved.
pub fn trim_memory() {
    imp::trim_memory()
}

/// How long adding the icon is tried again after it first failed.
const RETRY_FOR: Duration = Duration::from_secs(60);
/// WS_EX_TOOLWINDOW: GPUI's popups, the tray menu among them, and the icon's
/// own hidden window.
const TOOL_WINDOW: u32 = 0x0000_0080;

/// The shell's tooltip field: at most TIP_MAX_UNITS units, then NULs.
#[cfg_attr(not(windows), allow(dead_code))]
fn tip_field(units: &[u16]) -> [u16; TIP_MAX_UNITS + 1] {
    let mut field = [0; TIP_MAX_UNITS + 1];
    for (slot, unit) in field.iter_mut().zip(units.iter().take(TIP_MAX_UNITS)) {
        *slot = *unit;
    }
    field
}

/// Whether adding the icon, failing since `since`, has been tried long enough
/// at `now`: from then on only Explorer's new taskbar brings it.
#[cfg_attr(not(windows), allow(dead_code))]
fn retry_over(since: Instant, now: Instant) -> bool {
    now.saturating_duration_since(since) >= RETRY_FOR
}

/// A window [`bring_forward`] may raise: shown, with no owner and not a tool
/// window.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_forward_candidate(visible: bool, owned: bool, ex_style: u32) -> bool {
    visible && !owned && ex_style & TOOL_WINDOW == 0
}

#[cfg(windows)]
mod imp {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Instant;

    use afla_core::tray::{Monitor, RectPx, TrayInput, decode_tray_msg, now_us, tooltip_units};
    use windows::Win32::Foundation::{
        ERROR_CLASS_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT,
        WPARAM,
    };
    use windows::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CLOAK, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
    };
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
        MONITORINFO, MonitorFromPoint,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NIM_SETVERSION, NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
        Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, CWPSTRUCT, CallNextHookEx, ChangeWindowMessageFilterEx,
        CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, EnumWindows,
        GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GWLP_USERDATA, GetClientRect, GetForegroundWindow,
        GetMessageW, GetWindow, GetWindowLongPtrW, GetWindowLongW, GetWindowThreadProcessId, HHOOK,
        HICON, HWND_NOTOPMOST, HWND_TOPMOST, IMAGE_ICON, IsHungAppWindow, IsIconic,
        IsWindowVisible, KillTimer, LR_DEFAULTCOLOR, LoadImageW, MSG, MSGFLT_ALLOW, PostMessageW,
        PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SM_CXSMICON, SW_RESTORE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
        SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW,
        ShowWindow, TranslateMessage, UnhookWindowsHookEx, WH_CALLWNDPROC, WINDOWPOS, WM_APP,
        WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_QUERYENDSESSION,
        WM_SETTINGCHANGE, WM_SHOWWINDOW, WM_TIMER, WM_WINDOWPOSCHANGING, WNDCLASSEXW, WS_CAPTION,
        WS_EX_TOOLWINDOW, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
    };
    use windows::core::{BOOL, PCWSTR, w};

    use super::{Shared, TrayControl, TrayEnd};

    /// The shell's message for a click or a pointer on the icon.
    const WM_TRAY: u32 = WM_APP + 1;
    /// From a [`TrayControl`]: the tooltip changed.
    const WM_TRAY_TIP: u32 = WM_APP + 2;
    /// From a [`TrayControl`]: remove the icon and end `run`.
    const WM_TRAY_CLOSE: u32 = WM_APP + 3;
    /// The icon's id given to the shell: `decode_tray_msg` answers only this one.
    const ICON_ID: u32 = 1;
    /// The app's icon among the exe's resources (afla-app build.rs), the one
    /// GPUI gives the window too.
    const ICON_RESOURCE: usize = 1;
    const RETRY_TIMER: usize = 1;
    const RETRY_EVERY_MS: u32 = 2_000;
    const DEFAULT_DPI: u32 = 96;
    const DEFAULT_ICON_PX: i32 = 16;

    pub fn set_tooltip(shared: &Shared, text: &str) {
        *shared.tip.lock().unwrap_or_else(PoisonError::into_inner) = tooltip_units(text);
        post(shared, WM_TRAY_TIP);
    }

    pub fn close(shared: &Shared) {
        post(shared, WM_TRAY_CLOSE);
    }

    fn post(shared: &Shared, message: u32) {
        if shared.gone.load(Ordering::SeqCst) {
            return;
        }
        let window = HWND(shared.window as *mut std::ffi::c_void);
        unsafe {
            let _ = PostMessageW(Some(window), message, WPARAM(0), LPARAM(0));
        }
    }

    type OnInput = Box<dyn FnMut(TrayInput, u64)>;

    /// What the window procedure works on. It lives on `run`'s stack, and the
    /// window holds its address until the window is destroyed. Only cells: a
    /// call to the shell or to DestroyWindow can re-enter the window
    /// procedure, so nothing stays borrowed across one.
    struct State {
        shared: Arc<Shared>,
        instance: HINSTANCE,
        /// Explorer's "TaskbarCreated": it has built the taskbar again, and
        /// every icon is gone.
        taskbar_created: u32,
        icon: Cell<HICON>,
        icon_px: Cell<i32>,
        /// The icon is on the taskbar.
        shown: Cell<bool>,
        /// When adding the icon first failed, while it is tried again.
        failing_since: Cell<Option<Instant>>,
        /// Taken out while it runs: a click that comes in meanwhile is dropped.
        on_input: Cell<Option<OnInput>>,
        on_session_end: Cell<Option<Box<dyn FnOnce()>>>,
        end: Cell<Option<TrayEnd>>,
    }

    impl State {
        /// The icon's data for the shell, with the tooltip as it is now.
        fn data(&self, window: HWND) -> NOTIFYICONDATAW {
            let tip = self
                .shared
                .tip
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: window,
                uID: ICON_ID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
                uCallbackMessage: WM_TRAY,
                hIcon: self.icon.get(),
                szTip: super::tip_field(&tip),
                ..Default::default()
            }
        }

        fn notify(&self, window: HWND, message: NOTIFY_ICON_MESSAGE) -> bool {
            let data = self.data(window);
            unsafe { Shell_NotifyIconW(message, &data) }.as_bool()
        }

        /// Adds the icon and asks for the version 4 messages. True once it is
        /// on the taskbar.
        fn add(&self, window: HWND) -> bool {
            // An add that timed out may still have reached Explorer: the icon
            // is there then, and only a modify succeeds.
            if !self.notify(window, NIM_ADD) && !self.notify(window, NIM_MODIFY) {
                return false;
            }
            let mut data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: window,
                uID: ICON_ID,
                ..Default::default()
            };
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            unsafe {
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            }
            self.shown.set(true);
            true
        }

        /// Shows the icon. While Explorer cannot take it, it is tried again
        /// every 2 s for a minute.
        fn show(&self, window: HWND) {
            if self.add(window) {
                self.stop_retrying(window);
            } else if self.failing_since.get().is_none() {
                self.failing_since.set(Some(Instant::now()));
                unsafe { SetTimer(Some(window), RETRY_TIMER, RETRY_EVERY_MS, None) };
            }
        }

        fn retry(&self, window: HWND) {
            let over = self
                .failing_since
                .get()
                .is_none_or(|since| super::retry_over(since, Instant::now()));
            if self.add(window) || over {
                self.stop_retrying(window);
            }
        }

        fn stop_retrying(&self, window: HWND) {
            if self.failing_since.take().is_some() {
                unsafe {
                    let _ = KillTimer(Some(window), RETRY_TIMER);
                }
            }
        }

        /// Loads the icon at `px` and, if the icon is shown, swaps it there.
        /// The old one stays if loading fails.
        fn load_icon(&self, window: HWND, px: i32) {
            let name = PCWSTR(ICON_RESOURCE as *const u16);
            let loaded = unsafe {
                LoadImageW(
                    Some(self.instance),
                    name,
                    IMAGE_ICON,
                    px,
                    px,
                    LR_DEFAULTCOLOR,
                )
            };
            let Ok(icon) = loaded else {
                return;
            };
            let old = self.icon.replace(HICON(icon.0));
            self.icon_px.set(px);
            if self.shown.get() {
                self.notify(window, NIM_MODIFY);
            }
            destroy_icon(old);
        }

        /// After a change of DPI, display or setting: a new icon only when the
        /// size it needs changed.
        fn fit_icon(&self, window: HWND) {
            let px = icon_px();
            if px != self.icon_px.get() {
                self.load_icon(window, px);
            }
        }

        fn remove(&self, window: HWND) {
            self.shared.gone.store(true, Ordering::SeqCst);
            self.stop_retrying(window);
            if self.shown.replace(false) {
                let data = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: window,
                    uID: ICON_ID,
                    ..Default::default()
                };
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &data);
                }
            }
        }

        /// Ends `run` with `end`: the window goes, and with it the icon.
        fn finish(&self, window: HWND, end: TrayEnd) {
            self.end.set(Some(end));
            unsafe {
                let _ = DestroyWindow(window);
            }
        }
    }

    /// The small icon's size at the primary monitor's DPI. The process is
    /// per-monitor aware, so GetSystemMetrics would keep the DPI the session
    /// started with.
    pub(super) fn icon_px() -> i32 {
        let primary = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let (mut dpi, mut dpi_y) = (0, 0);
        let read = unsafe { GetDpiForMonitor(primary, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) };
        if read.is_err() || dpi == 0 {
            dpi = DEFAULT_DPI;
        }
        match unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) } {
            px if px > 0 => px,
            _ => DEFAULT_ICON_PX,
        }
    }

    fn destroy_icon(icon: HICON) {
        if !icon.is_invalid() {
            unsafe {
                let _ = DestroyIcon(icon);
            }
        }
    }

    fn failed(call: &str, error: &windows::core::Error) -> TrayEnd {
        TrayEnd::Failed(format!("{call}: {}", error.message()))
    }

    unsafe extern "system" fn window_proc(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: `run` stores its State's address here once the window exists
        // and destroys the window before the State goes; until then it is 0.
        let state = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const State).as_ref() };
        let Some(state) = state else {
            return unsafe { DefWindowProcW(window, message, wparam, lparam) };
        };
        if state.taskbar_created != 0 && message == state.taskbar_created {
            // Explorer started again or rebuilt the taskbar: the icon is gone,
            // and the size it needs may have changed.
            state.shown.set(false);
            state.load_icon(window, icon_px());
            state.show(window);
            return LRESULT(0);
        }
        match message {
            WM_TRAY => {
                if let Some(input) = decode_tray_msg(wparam.0, lparam.0)
                    && let Some(mut on_input) = state.on_input.take()
                {
                    on_input(input, now_us());
                    state.on_input.set(Some(on_input));
                }
                LRESULT(0)
            }
            WM_TRAY_TIP => {
                if state.shown.get() {
                    state.notify(window, NIM_MODIFY);
                }
                LRESULT(0)
            }
            WM_TRAY_CLOSE => {
                state.finish(window, TrayEnd::Closed);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == RETRY_TIMER => {
                state.retry(window);
                LRESULT(0)
            }
            // A hidden window may never get WM_DPICHANGED; the other two come
            // to every top-level window.
            WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                state.fit_icon(window);
                LRESULT(0)
            }
            // The icon never holds up the end of the session.
            WM_QUERYENDSESSION => LRESULT(1),
            WM_ENDSESSION if wparam.0 != 0 => {
                // Windows may end the process once this returns, so the
                // resident's own shutdown runs here, and bounds its wait.
                if let Some(on_session_end) = state.on_session_end.take() {
                    on_session_end();
                }
                state.finish(window, TrayEnd::SessionEnded);
                LRESULT(0)
            }
            WM_DESTROY => {
                state.remove(window);
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
        }
    }

    pub fn run(
        tooltip: &str,
        ready: impl FnOnce(TrayControl),
        on_input: impl FnMut(TrayInput, u64) + 'static,
        on_session_end: impl FnOnce() + 'static,
    ) -> TrayEnd {
        let instance: HINSTANCE = match unsafe { GetModuleHandleW(None) } {
            Ok(module) => module.into(),
            Err(error) => return failed("GetModuleHandleW", &error),
        };
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("AFLA TWEAKS Tray"),
            ..Default::default()
        };
        // A second run in the same process finds the class already there.
        if unsafe { RegisterClassExW(&class) } == 0
            && unsafe { GetLastError() } != ERROR_CLASS_ALREADY_EXISTS
        {
            return failed("RegisterClassExW", &windows::core::Error::from_thread());
        }
        // Top-level and never shown, not message-only: Explorer's
        // TaskbarCreated reaches only top-level windows.
        let created = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.lpszClassName,
                w!("AFLA TWEAKS Tray"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            )
        };
        let window = match created {
            Ok(window) => window,
            Err(error) => return failed("CreateWindowExW", &error),
        };
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        if crate::processes::is_elevated() {
            // Explorer runs without elevation, and Windows drops its messages
            // to an elevated window unless they are let in (UIPI). Only these
            // two: the window turns them into opening the window or the menu,
            // which never start anything elevated, so one forged by another
            // program does no harm. WM_TRAY_TIP and WM_TRAY_CLOSE stay closed.
            for message in [taskbar_created, WM_TRAY] {
                if message != 0 {
                    unsafe {
                        let _ = ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, None);
                    }
                }
            }
        }
        let shared = Arc::new(Shared {
            window: window.0 as isize,
            tip: Mutex::new(tooltip_units(tooltip)),
            gone: AtomicBool::new(false),
        });
        let state = State {
            shared: Arc::clone(&shared),
            instance,
            taskbar_created,
            icon: Cell::new(HICON::default()),
            icon_px: Cell::new(0),
            shown: Cell::new(false),
            failing_since: Cell::new(None),
            on_input: Cell::new(Some(Box::new(on_input))),
            on_session_end: Cell::new(Some(Box::new(on_session_end))),
            end: Cell::new(None),
        };
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, &state as *const State as isize) };
        ready(TrayControl(shared));
        state.load_icon(window, icon_px());
        state.show(window);

        let mut message = MSG::default();
        let broken = loop {
            match unsafe { GetMessageW(&mut message, None, 0, 0) }.0 {
                0 => break None,
                -1 => break Some(failed("GetMessageW", &windows::core::Error::from_thread())),
                _ => unsafe {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                },
            }
        };
        // Gone already, unless the loop ended some other way: the window must
        // not outlive the State it points to. A handle given meanwhile to
        // another thread's window is refused, as DestroyWindow acts only on
        // this thread's windows.
        unsafe {
            let _ = DestroyWindow(window);
        }
        destroy_icon(state.icon.get());
        broken
            .or_else(|| state.end.take())
            .unwrap_or(TrayEnd::Closed)
    }

    pub fn monitor_at(x: i32, y: i32) -> Option<Monitor> {
        let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
        if monitor.is_invalid() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return None;
        }
        Some(Monitor {
            id: monitor.0 as isize,
            rect: rect_px(info.rcMonitor),
            work: rect_px(info.rcWork),
        })
    }

    fn rect_px(rect: RECT) -> RectPx {
        RectPx {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }

    pub fn allow_foreground(pid: u32) -> bool {
        unsafe { AllowSetForegroundWindow(pid) }.is_ok()
    }

    pub fn foreground_is_this_thread() -> bool {
        unsafe {
            let front = GetForegroundWindow();
            // No window in front (a locked or switched desktop) belongs to no one.
            !front.is_invalid() && GetWindowThreadProcessId(front, None) == GetCurrentThreadId()
        }
    }

    /// A Windows that does not know the attribute refuses it: nothing happens.
    fn set_attribute(window: isize, attribute: DWMWINDOWATTRIBUTE, value: u32) {
        let _ = unsafe {
            DwmSetWindowAttribute(
                HWND(window as *mut _),
                attribute,
                &value as *const u32 as *const _,
                size_of::<u32>() as u32,
            )
        };
    }

    pub fn cover(window: isize, covered: bool) {
        set_attribute(window, DWMWA_CLOAK, u32::from(covered));
    }

    /// Hears the thread's own messages before its windows do.
    pub struct Hook(Option<HHOOK>);

    impl Hook {
        pub fn new() -> Self {
            // SAFETY: `before_shown` has the shape Windows asks for; the hook
            // is of this thread only.
            let hook = unsafe {
                SetWindowsHookExW(
                    WH_CALLWNDPROC,
                    Some(before_shown),
                    None,
                    GetCurrentThreadId(),
                )
            };
            Self(hook.ok())
        }
    }

    impl Drop for Hook {
        fn drop(&mut self) {
            if let Some(hook) = self.0.take() {
                // SAFETY: the hook made in `new`, taken away once.
                let _ = unsafe { UnhookWindowsHookEx(hook) };
            }
        }
    }

    unsafe extern "system" fn before_shown(code: i32, from: WPARAM, about: LPARAM) -> LRESULT {
        if code >= 0 {
            // SAFETY: for these codes Windows passes a CWPSTRUCT, and with
            // WM_WINDOWPOSCHANGING the address of a WINDOWPOS in it.
            unsafe {
                let sent = &*(about.0 as *const CWPSTRUCT);
                let shown = match sent.message {
                    WM_SHOWWINDOW => sent.wParam.0 != 0,
                    WM_WINDOWPOSCHANGING => (*(sent.lParam.0 as *const WINDOWPOS))
                        .flags
                        .contains(SWP_SHOWWINDOW),
                    _ => false,
                };
                if shown {
                    cover(sent.hwnd.0 as isize, true);
                }
            }
        }
        // SAFETY: passes on what it was given.
        unsafe { CallNextHookEx(None, code, from, about) }
    }

    pub fn like_a_menu(window: isize, border: u32) {
        let set = |attribute, value| set_attribute(window, attribute, value);
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
        set(DWMWA_BORDER_COLOR, border);
        let window = HWND(window as *mut _);
        let mut inside = RECT::default();
        let mut corner = POINT::default();
        // SAFETY: a window of this thread, asked and changed with values that
        // live for the calls.
        unsafe {
            if GetClientRect(window, &mut inside).is_err()
                || !ClientToScreen(window, &mut corner).as_bool()
            {
                return;
            }
            let style = GetWindowLongPtrW(window, GWL_STYLE);
            let frame = (WS_CAPTION | WS_THICKFRAME | WS_SYSMENU).0 as isize;
            SetWindowLongPtrW(window, GWL_STYLE, (style & !frame) | WS_POPUP.0 as isize);
            let _ = SetWindowPos(
                window,
                None,
                corner.x,
                corner.y,
                inside.right,
                inside.bottom,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    pub fn trim_memory() {
        use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        // SAFETY: the pseudo handle of this process needs no closing; both
        // sizes at usize::MAX ask Windows to trim the working set.
        let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
    }

    pub fn bring_forward(pid: u32) -> bool {
        struct Search {
            pid: u32,
            found: Option<HWND>,
        }

        unsafe extern "system" fn each(window: HWND, search: LPARAM) -> BOOL {
            // SAFETY: `search` is the address of the Search below, alive during
            // EnumWindows.
            let search = unsafe { &mut *(search.0 as *mut Search) };
            let mut pid = 0;
            let found = unsafe {
                GetWindowThreadProcessId(window, Some(&mut pid));
                pid == search.pid
                    && super::is_forward_candidate(
                        IsWindowVisible(window).as_bool(),
                        GetWindow(window, GW_OWNER).is_ok(),
                        GetWindowLongW(window, GWL_EXSTYLE) as u32,
                    )
            };
            if found {
                search.found = Some(window);
                return BOOL(0);
            }
            BOOL(1)
        }

        // A window whose owner Windows cannot tell reads as process 0.
        if pid == 0 {
            return false;
        }
        let mut search = Search { pid, found: None };
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut search as *mut Search as isize));
        }
        let Some(window) = search.found else {
            return false;
        };
        unsafe {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            raise(window)
        }
    }

    /// Windows refuses the front when the click is too old or was in another
    /// program, and at times it gives the keyboard to a window that stays
    /// under all the others. Above every other window for an instant, then a
    /// plain window again, now the first of them; and the front asked as part
    /// of the window that has it.
    ///
    /// # Safety
    /// `window` is a window's handle.
    unsafe fn raise(window: HWND) -> bool {
        let only_order = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            for place in [HWND_TOPMOST, HWND_NOTOPMOST] {
                let _ = SetWindowPos(window, Some(place), 0, 0, 0, 0, only_order);
            }
            let front = GetForegroundWindow();
            let (here, there) = (GetCurrentThreadId(), GetWindowThreadProcessId(front, None));
            // Never joined to a program that doesn't answer: this one would
            // stop too.
            let joined = there != 0
                && there != here
                && !IsHungAppWindow(front).as_bool()
                && AttachThreadInput(here, there, true).as_bool();
            let _ = SetForegroundWindow(window);
            if joined {
                let _ = AttachThreadInput(here, there, false);
            }
            GetForegroundWindow() == window
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use afla_core::tray::{Monitor, TrayInput};

    use super::{Shared, TrayControl, TrayEnd};

    pub fn set_tooltip(_: &Shared, _: &str) {}

    pub fn close(_: &Shared) {}

    pub fn run(
        _: &str,
        _: impl FnOnce(TrayControl),
        _: impl FnMut(TrayInput, u64) + 'static,
        _: impl FnOnce() + 'static,
    ) -> TrayEnd {
        TrayEnd::Failed("Windows only".to_string())
    }

    pub fn monitor_at(_: i32, _: i32) -> Option<Monitor> {
        None
    }

    pub fn allow_foreground(_: u32) -> bool {
        false
    }

    pub fn foreground_is_this_thread() -> bool {
        false
    }

    pub fn like_a_menu(_: isize, _: u32) {}

    pub fn cover(_: isize, _: bool) {}

    pub struct Hook;

    impl Hook {
        pub fn new() -> Self {
            Self
        }
    }

    pub fn trim_memory() {}

    pub fn bring_forward(_: u32) -> bool {
        false
    }
}

// Only the ignored test shows an icon; the others read Windows' monitors and
// windows without showing, moving or activating anything.
#[cfg(test)]
mod tests {
    use super::*;

    /// The resident hands the control to its other threads, so it must stay
    /// Send + Sync + Clone whatever the handle inside becomes.
    #[test]
    fn the_control_crosses_threads() {
        fn crosses_threads<T: Send + Sync + Clone + 'static>() {}
        crosses_threads::<TrayControl>();
    }

    #[test]
    fn the_tooltip_field_always_ends_with_a_nul() {
        let units = afla_core::tray::tooltip_units("AFLA TWEAKS · Base");
        let field = tip_field(&units);
        assert_eq!(&field[..units.len()], units.as_slice());
        assert!(field[units.len()..].iter().all(|unit| *unit == 0));
        // Longer than the shell's room: cut, and the last unit stays NUL.
        let field = tip_field(&[u16::from(b'x'); 200]);
        assert!(
            field[..TIP_MAX_UNITS]
                .iter()
                .all(|unit| *unit == u16::from(b'x'))
        );
        assert_eq!(field[TIP_MAX_UNITS], 0);
    }

    #[test]
    fn adding_the_icon_is_tried_again_for_a_minute() {
        let since = Instant::now();
        assert!(!retry_over(since, since));
        assert!(!retry_over(since, since + Duration::from_secs(59)));
        assert!(retry_over(since, since + RETRY_FOR));
        // A clock read before the first failure never ends the retries.
        assert!(!retry_over(since + Duration::from_secs(5), since));
    }

    #[test]
    fn only_a_shown_unowned_window_that_is_no_tool_comes_forward() {
        assert!(is_forward_candidate(true, false, 0));
        // WS_EX_APPWINDOW and the like do not matter.
        assert!(is_forward_candidate(true, false, 0x0004_0000));
        assert!(!is_forward_candidate(false, false, 0));
        assert!(!is_forward_candidate(true, true, 0));
        assert!(!is_forward_candidate(true, false, TOOL_WINDOW));
        #[cfg(windows)]
        assert_eq!(
            TOOL_WINDOW,
            windows::Win32::UI::WindowsAndMessaging::WS_EX_TOOLWINDOW.0
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_point_on_the_primary_monitor_finds_it() {
        // The primary monitor's top-left corner is the desktop's origin.
        let primary = monitor_at(0, 0).expect("the primary monitor");
        let (x, y) = (
            (primary.rect.left + primary.rect.right) / 2,
            (primary.rect.top + primary.rect.bottom) / 2,
        );
        let monitor = monitor_at(x, y).expect("the monitor at the primary's centre");
        assert_eq!(monitor, primary);
        let (rect, work) = (monitor.rect, monitor.work);
        assert!(rect.left <= x && x < rect.right && rect.top <= y && y < rect.bottom);
        assert!(rect.left <= work.left && work.right <= rect.right);
        assert!(rect.top <= work.top && work.bottom <= rect.bottom);
    }

    #[cfg(windows)]
    #[test]
    fn a_point_far_off_every_screen_finds_the_nearest_monitor() {
        assert!(monitor_at(-1_000_000, -1_000_000).is_some());
    }

    #[test]
    fn no_window_comes_forward_for_a_process_that_does_not_exist() {
        // Windows' process ids are multiples of 4.
        assert!(!bring_forward(u32::MAX));
        assert!(!bring_forward(0));
    }

    #[test]
    fn passing_the_foreground_to_no_process_does_not_panic() {
        let _ = allow_foreground(0);
    }

    #[test]
    fn a_thread_without_windows_is_never_in_front() {
        assert!(
            !std::thread::spawn(foreground_is_this_thread)
                .join()
                .unwrap()
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_icon_is_at_least_as_big_as_the_smallest_icon() {
        assert!(imp::icon_px() >= 16);
    }

    /// Another program has the front, and this one no right to take it: the
    /// window comes above all the same, and the other covers it when clicked.
    #[cfg(windows)]
    #[test]
    #[ignore = "takes the keyboard for a moment"]
    fn a_window_behind_comes_forward_and_does_not_stay_above() {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::w;

        let x: i32 = std::env::var("AFLA_TEST_X").map_or(200, |x| x.parse().unwrap());
        let plain = |parent: i32, at: i32| unsafe {
            CreateWindowExW(
                WS_EX_APPWINDOW,
                w!("STATIC"),
                w!("AFLA TWEAKS test"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                x + at,
                200 + parent,
                360,
                220,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        };
        // The first of `one` and `other` from the top of the screen.
        let above = |one: HWND, other: HWND| unsafe {
            let mut next = GetTopWindow(None).ok();
            while let Some(window) = next {
                if window == one || window == other {
                    return window == one;
                }
                next = GetWindow(window, GW_HWNDNEXT).ok();
            }
            false
        };
        let before = unsafe { GetForegroundWindow() };
        let ours = plain(0, 0);
        // The window that was in front goes back there, over ours.
        let only_order = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            let _ = SetWindowPos(ours, Some(HWND_BOTTOM), 0, 0, 0, 0, only_order);
        }
        assert!(above(before, ours), "the other program covers it");
        let forward = bring_forward(std::process::id());
        let style = unsafe { GetWindowLongW(ours, GWL_EXSTYLE) } as u32;
        // One that stays above all the others keeps its place.
        let other = unsafe { GetWindowLongW(before, GWL_EXSTYLE) } as u32;
        println!(
            "with the keyboard: {forward}, in front was {:?}, style {other:#x}",
            crate::program_window::program_with(before)
        );
        assert!(above(ours, before), "it is above");
        assert_eq!(style & WS_EX_TOPMOST.0, 0, "a window like the others");
        // As a click on the other one does.
        unsafe {
            let _ = SetForegroundWindow(before);
        }
        std::thread::sleep(Duration::from_millis(300));
        let covered = above(before, ours);
        unsafe {
            let _ = DestroyWindow(ours);
        }
        assert!(covered, "the window clicked covers it");
    }

    #[test]
    #[ignore = "puts an icon on the taskbar"]
    fn the_icon_shows_and_closes() {
        let mut kept = None;
        let end = run(
            "AFLA TWEAKS test",
            |control| {
                kept = Some(control.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(2));
                    control.set_tooltip("AFLA TWEAKS test, new tooltip");
                    std::thread::sleep(Duration::from_secs(2));
                    control.close();
                });
            },
            |_, _| {},
            || {},
        );
        assert_eq!(end, TrayEnd::Closed);
        // Once the window is gone, the control posts nothing.
        let control = kept.expect("ready ran");
        control.set_tooltip("after the end");
        control.close();
    }
}
