//! The window of a program chosen for a macro: finding it, clicking and
//! writing in it by messages, which leave the pointer where the user has it,
//! and a picture of it to choose places on. Pictures stay in memory.

use std::path::{Path, PathBuf};

use afla_core::input::{EXTENDED, Key};
use afla_core::macros::{Button, Point};
use afla_core::mouse_profiles::is_program;
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PW_CLIENTONLY, PrintWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VSC_TO_VK_EX, MapVirtualKeyW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// Why a macro can't reach its program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    NotOpen,
    /// Reduced to an icon: there is nothing to click.
    Minimized,
    /// The program runs as administrator and the app doesn't.
    Refused,
    /// The PC is locked, or Windows says no.
    Failed(String),
}

/// The main window of an open program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    handle: isize,
    pid: u32,
}

fn pid_of(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: writes one number; a window that is gone leaves it at 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

/// The program a window belongs to. The frame around some programs of the
/// Microsoft Store is Windows': the program is the one inside it.
fn owner_of(window: HWND) -> u32 {
    let own = pid_of(window);
    if class_of(window) != "ApplicationFrameWindow" {
        return own;
    }
    let mut inside = own;
    // SAFETY: the number outlives the call.
    unsafe {
        let _ = EnumChildWindows(
            Some(window),
            Some(find_inside),
            LPARAM(&raw mut inside as isize),
        );
    }
    inside
}

unsafe extern "system" fn find_inside(window: HWND, inside: LPARAM) -> BOOL {
    let found = class_of(window) == "Windows.UI.Core.CoreWindow";
    if found {
        // SAFETY: `inside` is the number passed to EnumChildWindows above,
        // alive for the call.
        unsafe { *(inside.0 as *mut u32) = pid_of(window) };
    }
    BOOL::from(!found)
}

fn class_of(window: HWND) -> String {
    let mut name = [0u16; 64];
    // SAFETY: writes no more than the buffer holds.
    let len = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..len.max(0) as usize])
}

/// The file of a program; only its name for the games that let nobody look at
/// them.
fn program_of(pid: u32) -> Option<PathBuf> {
    crate::mouse_watch::file_of(pid).or_else(|| crate::mouse_watch::name_of(pid))
}

/// The file of the program in front.
pub fn in_front() -> Option<PathBuf> {
    // SAFETY: only asks which window it is.
    program_with(unsafe { GetForegroundWindow() })
}

/// The file of the program that has this window.
pub(crate) fn program_with(window: HWND) -> Option<PathBuf> {
    program_of(owner_of(window))
}

unsafe extern "system" fn collect(window: HWND, found: LPARAM) -> BOOL {
    let mut cloaked = 0u32;
    // SAFETY: `found` is the list passed to EnumWindows below, alive for the
    // call; the rest only asks about the window.
    unsafe {
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        let tool = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        if IsWindowVisible(window).as_bool()
            && GetWindow(window, GW_OWNER).is_err()
            && cloaked == 0
            && !tool
        {
            (*(found.0 as *mut Vec<HWND>)).push(window);
        }
    }
    BOOL(1)
}

impl Window {
    /// The program's window; the one nearest to the front when it has many.
    pub fn find(file: &Path, folder: bool) -> Result<Self, Trouble> {
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: the list outlives the call.
        let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut all as isize)) };
        (all.into_iter())
            .map(|window| Self {
                handle: window.0 as isize,
                pid: owner_of(window),
            })
            .find(|window| {
                program_of(window.pid).is_some_and(|program| is_program(&program, file, folder))
            })
            .ok_or(Trouble::NotOpen)
    }

    /// A window of the app itself.
    pub fn own(handle: isize) -> Self {
        Self {
            handle,
            pid: std::process::id(),
        }
    }

    pub(crate) fn hwnd(self) -> HWND {
        HWND(self.handle as *mut _)
    }

    /// Still there, and still of the same program.
    pub fn is_open(self) -> bool {
        owner_of(self.hwnd()) == self.pid && self.pid != 0
    }

    /// Any window of the program is in front.
    pub fn is_front(self) -> bool {
        // SAFETY: only asks which window it is.
        owner_of(unsafe { GetForegroundWindow() }) == self.pid
    }

    pub fn bring_to_front(self) {
        // SAFETY: a window that is gone only makes the calls fail.
        unsafe {
            if IsIconic(self.hwnd()).as_bool() {
                let _ = ShowWindow(self.hwnd(), SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.hwnd());
        }
    }

    /// The size of the inside of the window.
    fn size(self) -> Result<(i32, i32), Trouble> {
        let mut inside = RECT::default();
        // SAFETY: writes one rectangle.
        unsafe {
            if IsIconic(self.hwnd()).as_bool() {
                return Err(Trouble::Minimized);
            }
            GetClientRect(self.hwnd(), &mut inside).map_err(|_| Trouble::NotOpen)?;
        }
        if inside.right < 1 || inside.bottom < 1 {
            return Err(Trouble::Minimized);
        }
        Ok((inside.right, inside.bottom))
    }

    /// A place of the window, on the screen; and back.
    pub fn on_screen(self, place: Point) -> Point {
        let mut point = pointed(place);
        // SAFETY: changes one point.
        let _ = unsafe { ClientToScreen(self.hwnd(), &mut point) };
        placed(point)
    }

    pub fn inside(self, on_screen: Point) -> Point {
        let mut point = pointed(on_screen);
        // SAFETY: changes one point.
        let _ = unsafe { ScreenToClient(self.hwnd(), &mut point) };
        placed(point)
    }

    /// The part of the window that hears the mouse at a place, and the same
    /// place counted from its own corner. Windows turns it into the pixels of a
    /// program that ignores the screen's scale.
    fn part_at(self, place: Point) -> (HWND, Point) {
        let screen = self.on_screen(place);
        let mut part = self.hwnd();
        loop {
            let mut point = pointed(screen);
            // SAFETY: changes one point and asks which child is there.
            let child = unsafe {
                let _ = ScreenToClient(part, &mut point);
                ChildWindowFromPointEx(part, point, CWP_SKIPINVISIBLE | CWP_SKIPDISABLED)
            };
            if child.is_invalid() || child == part {
                break;
            }
            part = child;
        }
        let mut own = pointed(screen);
        // SAFETY: changes one point.
        let _ = unsafe { ScreenToClient(part, &mut own) };
        (part, placed(own))
    }

    fn post(part: HWND, message: u32, with: usize, about: isize) -> Result<(), Trouble> {
        // SAFETY: numbers only; the message is put in the window's queue.
        unsafe { PostMessageW(Some(part), message, WPARAM(with), LPARAM(about)) }.map_err(|error| {
            if error.code() == ERROR_ACCESS_DENIED.to_hresult() {
                Trouble::Refused
            } else {
                Trouble::NotOpen
            }
        })
    }

    /// The pointer passes over a place, with `held` down.
    pub fn go(self, place: Point, held: Option<Button>) -> Result<(), Trouble> {
        self.size()?;
        let (part, own) = self.part_at(place);
        Self::post(part, WM_MOUSEMOVE, held.map_or(0, mask), both(own))
    }

    /// A button goes down or up; `again`: as the second of a double click.
    pub fn button(
        self,
        button: Button,
        down: bool,
        again: bool,
        place: Point,
    ) -> Result<(), Trouble> {
        self.size()?;
        let (part, own) = self.part_at(place);
        let (first, side) = match button {
            Button::Left => (WM_LBUTTONDOWN, 0),
            Button::Right => (WM_RBUTTONDOWN, 0),
            Button::Middle => (WM_MBUTTONDOWN, 0),
            Button::Back => (WM_XBUTTONDOWN, 1),
            Button::Forward => (WM_XBUTTONDOWN, 2),
        };
        // For each button Windows counts down, up and double click in a row.
        let message = match (down, again) {
            (true, false) => first,
            (false, _) => first + 1,
            (true, true) => first + 2,
        };
        let with = if down { mask(button) } else { 0 } | side << 16;
        Self::post(part, message, with, both(own))
    }

    /// One notch of the wheel.
    pub fn wheel(self, away: bool, place: Point) -> Result<(), Trouble> {
        self.size()?;
        let (part, _) = self.part_at(place);
        let turn: i16 = if away { 120 } else { -120 };
        // Alone among the mouse's messages, it counts from the screen's corner.
        let with = usize::from(turn as u16) << 16;
        Self::post(part, WM_MOUSEWHEEL, with, both(self.on_screen(place)))
    }

    /// A key, to the part of the window that is being written in.
    pub fn key(self, key: Key, down: bool) -> Result<(), Trouble> {
        let mut about = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let extended = key & EXTENDED != 0;
        let code = u32::from(key & 0x7f);
        // SAFETY: fills one structure of the size said; the rest are numbers.
        let (part, own) = unsafe {
            let thread = GetWindowThreadProcessId(self.hwnd(), None);
            let _ = GetGUIThreadInfo(thread, &mut about);
            let part = if about.hwndFocus.is_invalid() {
                self.hwnd()
            } else {
                about.hwndFocus
            };
            let place = code | if extended { 0xe000 } else { 0 };
            (part, MapVirtualKeyW(place, MAPVK_VSC_TO_VK_EX))
        };
        // Repeated once, its place on the keyboard, and what it was before.
        let mut how = 1 | code << 16 | u32::from(extended) << 24;
        if !down {
            how |= 0b11 << 30;
        }
        let message = if down { WM_KEYDOWN } else { WM_KEYUP };
        Self::post(part, message, own as usize, how as i32 as isize)
    }

    /// What is inside the window now, also behind the others.
    pub fn picture(self) -> Result<Picture, Trouble> {
        /// `PW_RENDERFULLCONTENT`: also what the graphics card draws.
        const WHOLE: u32 = 2;
        let (width, height) = self.size()?;
        Picture::take(Point::default(), (width, height), |canvas| {
            // SAFETY: draws on a canvas as big as the window's inside.
            unsafe {
                PrintWindow(
                    self.hwnd(),
                    canvas,
                    PRINT_WINDOW_FLAGS(PW_CLIENTONLY.0 | WHOLE),
                )
            }
            .ok()
        })
    }
}

fn pointed(place: Point) -> POINT {
    POINT {
        x: place.x,
        y: place.y,
    }
}

fn placed(point: POINT) -> Point {
    Point {
        x: point.x,
        y: point.y,
    }
}

/// Two numbers in one, as the mouse's messages carry a place.
fn both(place: Point) -> isize {
    let [x, y] = [place.x, place.y].map(|one| u32::from(one as i16 as u16));
    (x | y << 16) as i32 as isize
}

/// The button among the ones held, in the mouse's messages.
fn mask(button: Button) -> usize {
    match button {
        Button::Left => 0x01,
        Button::Right => 0x02,
        Button::Middle => 0x10,
        Button::Back => 0x20,
        Button::Forward => 0x40,
    }
}

/// A picture to choose places on.
pub struct Picture {
    pub png: Vec<u8>,
    /// What its upper left corner is, and how much of the real thing it shows:
    /// the picture itself can be smaller.
    pub corner: Point,
    pub size: (i32, i32),
}

/// The most pixels a picture is wide: enough to choose, light to keep.
const WIDEST: i32 = 1600;

impl Picture {
    /// All the screens, without the app's own window `own`.
    pub fn of_screens(own: isize) -> Result<Self, Trouble> {
        let own = HWND(own as *mut _);
        // SAFETY: numbers, and a window of the app: hidden from pictures only
        // while this one is taken.
        let (corner, size) = unsafe {
            let _ = SetWindowDisplayAffinity(own, WDA_EXCLUDEFROMCAPTURE);
            let corner = Point {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            };
            let size = (
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            );
            (corner, size)
        };
        // The next frame of the screen is the first without the window.
        std::thread::sleep(std::time::Duration::from_millis(80));
        let picture = Self::take(corner, size, |canvas| {
            // SAFETY: copies as many pixels as the canvas has.
            unsafe {
                let screen = GetDC(None);
                let (x, y) = (corner.x, corner.y);
                let copied = BitBlt(canvas, 0, 0, size.0, size.1, Some(screen), x, y, SRCCOPY);
                ReleaseDC(None, screen);
                copied
            }
        });
        // SAFETY: the same window, as it was.
        let _ = unsafe { SetWindowDisplayAffinity(own, WDA_NONE) };
        picture
    }

    fn take(
        corner: Point,
        size: (i32, i32),
        draw: impl FnOnce(HDC) -> windows::core::Result<()>,
    ) -> Result<Self, Trouble> {
        let (width, height) = size;
        let small = (
            width.min(WIDEST),
            (i64::from(height) * i64::from(width.min(WIDEST)) / i64::from(width.max(1))).max(1)
                as i32,
        );
        // SAFETY: two canvases with a bitmap each, given back below.
        let pixels = unsafe {
            let screen = GetDC(None);
            let new = |(width, height)| {
                let canvas = CreateCompatibleDC(Some(screen));
                let bitmap = CreateCompatibleBitmap(screen, width, height);
                let old = SelectObject(canvas, bitmap.into());
                (canvas, bitmap, old)
            };
            let whole = new(size);
            let less = new(small);
            let drawn = draw(whole.0).map(|()| {
                SetStretchBltMode(less.0, HALFTONE);
                let _ = StretchBlt(
                    less.0,
                    0,
                    0,
                    small.0,
                    small.1,
                    Some(whole.0),
                    0,
                    0,
                    width,
                    height,
                    SRCCOPY,
                );
            });
            SelectObject(less.0, less.2);
            let pixels = drawn.map(|()| crate::exe_info::read_bitmap(less.1));
            SelectObject(whole.0, whole.2);
            for (canvas, bitmap, _) in [whole, less] {
                let _ = DeleteDC(canvas);
                let _ = DeleteObject(bitmap.into());
            }
            ReleaseDC(None, screen);
            pixels
        };
        let failed = || Trouble::Failed(windows::core::Error::from_thread().message());
        let (width, height, mut pixels) = pixels
            .map_err(|error| Trouble::Failed(error.message()))?
            .ok_or_else(failed)?;
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            pixel[3] = 0xff;
        }
        let png = crate::exe_info::encode_png(width, height, &pixels).ok_or_else(failed)?;
        Ok(Self { png, corner, size })
    }
}

/// A window of the test's own, that nobody sees, and what it was told.
#[cfg(test)]
pub(crate) mod test_window {
    use super::*;
    use std::cell::RefCell;
    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
    };
    use windows::core::w;

    thread_local! {
        static TOLD: RefCell<Vec<(u32, usize, isize)>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn hear(
        window: HWND,
        message: u32,
        with: WPARAM,
        about: LPARAM,
    ) -> LRESULT {
        let mouse = (WM_MOUSEMOVE..=WM_MOUSEHWHEEL).contains(&message);
        if mouse || matches!(message, WM_KEYDOWN | WM_KEYUP) {
            TOLD.with_borrow_mut(|told| told.push((message, with.0, about.0)));
        }
        // SAFETY: the message as it came.
        unsafe { DefWindowProcW(window, message, with, about) }
    }

    /// Made on the thread that calls, which is also the one that hears. The app
    /// knows the scale of each screen, and so does this thread from here on.
    pub fn new() -> Window {
        // SAFETY: only for this thread.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        make()
    }

    pub fn make() -> Window {
        // SAFETY: a class and a window of this thread, never shown.
        let window = unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(hear),
                lpszClassName: w!("AFLA macro test"),
                ..Default::default()
            };
            RegisterClassW(&class);
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("AFLA macro test"),
                None,
                WS_POPUP,
                50,
                60,
                300,
                200,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();
        Window {
            handle: window.0 as isize,
            pid: std::process::id(),
        }
    }

    /// Lets the window hear what is in its queue; what it heard so far.
    pub fn told() -> Vec<(u32, usize, isize)> {
        let mut message = MSG::default();
        // SAFETY: the messages of this thread's own windows.
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
        TOLD.take()
    }

    pub fn close(window: Window) {
        // SAFETY: the window made above.
        unsafe { DestroyWindow(window.hwnd()) }.unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::time::{Duration, Instant};

    const HERE: Point = Point { x: 20, y: 30 };

    #[test]
    fn a_window_hears_clicks_wheel_and_keys_where_they_are_sent() {
        let window = test_window::new();
        window.go(HERE, None).unwrap();
        window.button(Button::Right, true, false, HERE).unwrap();
        window.button(Button::Right, false, false, HERE).unwrap();
        window.button(Button::Back, true, true, HERE).unwrap();
        window.wheel(false, HERE).unwrap();
        window.key(0x14b, true).unwrap();
        window.key(0x14b, false).unwrap();
        let place = 20 | 30 << 16;
        let told = test_window::told();
        assert_eq!(
            told[..4],
            [
                (WM_MOUSEMOVE, 0, place),
                (WM_RBUTTONDOWN, 0x02, place),
                (WM_RBUTTONUP, 0, place),
                (WM_XBUTTONDBLCLK, 0x20 | 1 << 16, place),
            ]
        );
        // The wheel counts from the screen's corner.
        assert_eq!((told[4].0, told[4].1), (WM_MOUSEWHEEL, 0xff88 << 16));
        assert_ne!(told[4].2, place);
        assert_eq!(told[5], (WM_KEYDOWN, 0x25, 0x014b_0001));
        assert_eq!(told[6], (WM_KEYUP, 0x25, 0xc14b_0001_u32 as i32 as isize));
        assert_eq!(window.inside(window.on_screen(HERE)), HERE);
        assert!(window.is_open());
        test_window::close(window);
        assert!(!window.is_open());
        assert_eq!(window.go(HERE, None), Err(Trouble::NotOpen));
    }

    /// The other program of the next test: old, it ignores the screen's scale.
    #[test]
    #[ignore = "started by the next test"]
    fn another_program() {
        let window = test_window::make();
        println!("\nwindow {}", window.handle);
        let limit = Instant::now() + Duration::from_secs(5);
        let mut told = Vec::new();
        while told.len() < 2 && Instant::now() < limit {
            told.extend(test_window::told());
            std::thread::sleep(Duration::from_millis(10));
        }
        for (message, _, place) in told {
            let mut place = Point {
                x: i32::from(place as i16),
                y: i32::from((place >> 16) as i16),
            };
            if message == WM_MOUSEWHEEL {
                place = window.inside(place);
            }
            println!("\nplace {} {}", place.x, place.y);
        }
        test_window::close(window);
    }

    /// Its picture is as big as on the screen; it hears the places in its own
    /// pixels.
    #[test]
    fn a_program_that_ignores_the_scale_hears_the_right_place() {
        test_window::close(test_window::new());
        let name = "program_window::tests::another_program";
        let mut other = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--ignored", "--nocapture"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(other.stdout.take().unwrap()).lines();
        let mut said = |what: &str| -> Vec<i32> {
            let line = lines.find_map(|line| Some(line.ok()?.strip_prefix(what)?.to_string()));
            let line = line.expect(what);
            line.split_whitespace()
                .map(|one| one.parse().unwrap())
                .collect()
        };
        let window = Window {
            handle: said("window")[0] as isize,
            pid: other.id(),
        };
        let picture = window.picture().unwrap();
        let scale = picture.size.0 as f32 / 300.;
        let place = Point { x: 200, y: 100 };
        window.go(place, None).unwrap();
        window.wheel(true, place).unwrap();
        for _ in 0..2 {
            let heard = said("place");
            println!("{scale} {heard:?}");
            assert!((heard[0] as f32 - 200. / scale).abs() <= 1.5);
            assert!((heard[1] as f32 - 100. / scale).abs() <= 1.5);
        }
        other.wait().unwrap();
    }

    #[test]
    fn places_left_of_the_first_screen_fit_in_a_message() {
        let place = both(Point { x: -5, y: 300 });
        assert_eq!(place as u32, 0x012c_fffb);
    }

    #[test]
    fn a_program_that_is_not_open_has_no_window() {
        let none = Window::find(Path::new(r"C:\no\such.exe"), false);
        assert_eq!(none, Err(Trouble::NotOpen));
    }

    #[test]
    fn a_window_has_a_picture_of_its_inside() {
        let window = test_window::new();
        let picture = window.picture().unwrap();
        assert_eq!(picture.size, (300, 200));
        assert!(picture.png.starts_with(b"\x89PNG"));
        test_window::close(window);
    }
}
