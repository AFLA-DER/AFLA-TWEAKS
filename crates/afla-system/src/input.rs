//! Keyboard and mouse: hearing them during a test, their settings in Windows
//! and playing macros.
//!
//! A test hears only what is typed while the app's window is in front (raw
//! input, no hooks). Macros don't listen: Windows
//! tells the app when one of their shortcuts is pressed.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use afla_core::input::{EXTENDED, Event, Key, PAUSE, Setting, What, vendor};
use afla_core::macros::{Macro, Repeat, Trigger};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// `KEYBOARD_OVERRUN_MAKE_CODE`: more keys at once than the keyboard can say.
const OVERRUN: u16 = 0xff;

/// What a test listens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listen {
    Keyboard,
    Mouse,
}

struct Listening {
    window: HWND,
    to: Listen,
    /// The window's own procedure, called for everything.
    own: isize,
    since: Instant,
    heard: Vec<Event>,
    ear: Option<Ear>,
}

thread_local! {
    /// Windows calls the procedure on the window's own thread: only that one
    /// uses this.
    static NOW: RefCell<Option<Listening>> = const { RefCell::new(None) };
}

/// Starts to listen on the app's window. Call on the window's thread; while
/// the keyboard is heard, the app's own shortcuts rest.
pub fn listen(window: isize, to: Listen) -> Result<(), String> {
    hush();
    let window = HWND(window as *mut _);
    let since = Instant::now();
    let ear = match to {
        Listen::Keyboard => {
            register(KEYBOARD, Some(window)).map_err(|error| error.message())?;
            None
        }
        Listen::Mouse => Some(Ear::open(window.0 as isize, since)?),
    };
    // SAFETY: a window of this thread, and `procedure` lives as long as the
    // program; `hush` puts the old one back.
    let own = unsafe { SetWindowLongPtrW(window, GWLP_WNDPROC, procedure as *const () as isize) };
    if own == 0 {
        let error = windows::core::Error::from_thread();
        if to == Listen::Keyboard {
            let _ = register(KEYBOARD, None);
        }
        return Err(error.message());
    }
    NOW.set(Some(Listening {
        window,
        to,
        own,
        since,
        heard: Vec::new(),
        ear,
    }));
    Ok(())
}

/// Stops listening, if a test was.
pub fn hush() {
    if let Some(now) = NOW.take() {
        if now.to == Listen::Keyboard {
            let _ = register(KEYBOARD, None);
        }
        // SAFETY: the same window and the procedure it had; a window that is
        // gone only makes the call fail.
        unsafe { SetWindowLongPtrW(now.window, GWLP_WNDPROC, now.own) };
    }
}

/// What was heard since the last call, and the time now on the same clock.
pub fn heard() -> Option<(Vec<Event>, Duration)> {
    NOW.with_borrow_mut(|now| {
        let now = now.as_mut()?;
        let mut heard = (now.ear.as_ref()).map_or_else(Vec::new, Ear::heard);
        heard.append(&mut now.heard);
        Some((heard, now.since.elapsed()))
    })
}

/// Hears the mouse on a thread that does nothing else: the time of a signal
/// is when it comes, not when the page has finished drawing.
struct Ear {
    thread: u32,
    heard: Arc<Mutex<Vec<Event>>>,
    running: Option<std::thread::JoinHandle<()>>,
}

impl Ear {
    /// Only what comes while `front` is the window in front is kept.
    fn open(front: isize, since: Instant) -> Result<Self, String> {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (say, said) = mpsc::channel();
        let running = std::thread::Builder::new()
            .name("mouse test".into())
            .spawn({
                let heard = heard.clone();
                move || listen_to_mouse(HWND(front as *mut _), since, &heard, &say)
            })
            .map_err(|error| error.to_string())?;
        let thread = said.recv().map_err(|error| error.to_string())??;
        Ok(Self {
            thread,
            heard,
            running: Some(running),
        })
    }

    fn heard(&self) -> Vec<Event> {
        self.heard
            .lock()
            .map(|mut heard| std::mem::take(&mut *heard))
            .unwrap_or_default()
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        // SAFETY: a message without addresses, for a thread of the app that
        // has its queue.
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(running) = self.running.take() {
            let _ = running.join();
        }
    }
}

fn listen_to_mouse(
    front: HWND,
    since: Instant,
    heard: &Mutex<Vec<Event>>,
    say: &mpsc::Sender<Result<u32, String>>,
) {
    // SAFETY: a message-only window of this thread, destroyed below.
    let window = unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            windows::core::w!("STATIC"),
            None,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
    };
    let ready = window.and_then(|window| register(MOUSE, Some(window)).map(|()| window));
    let window = match ready {
        Ok(window) => window,
        Err(error) => {
            let _ = say.send(Err(error.message()));
            return;
        }
    };
    // SAFETY: plain numbers and a message of ours, on this thread's queue.
    unsafe {
        let _ = say.send(Ok(GetCurrentThreadId()));
        let mut message = MSG::default();
        // Ends with WM_QUIT.
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let at = since.elapsed();
            if message.message == WM_INPUT
                && GetForegroundWindow() == front
                && let Some(input) = raw(HRAWINPUT(message.lParam.0 as *mut _))
                && let Ok(mut heard) = heard.lock()
            {
                each(&input, |what| heard.push(Event { at, what }));
            }
            DispatchMessageW(&message);
        }
        let _ = register(MOUSE, None);
        let _ = DestroyWindow(window);
    }
}

type Usage = (u16, RAWINPUTDEVICE_FLAGS);
/// Without the usual messages: a key tested must not do anything here.
const KEYBOARD: Usage = (
    6,
    RAWINPUTDEVICE_FLAGS(RIDEV_NOLEGACY.0 | RIDEV_NOHOTKEYS.0),
);
/// To a window that is never in front: `Ear` looks at which one is.
const MOUSE: Usage = (2, RIDEV_INPUTSINK);

/// With no window: Windows stops sending.
fn register((usage, flags): Usage, window: Option<HWND>) -> windows::core::Result<()> {
    let device = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: if window.is_some() {
            flags
        } else {
            RIDEV_REMOVE
        },
        hwndTarget: window.unwrap_or_default(),
    };
    // SAFETY: one whole structure of the size given.
    unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) }
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // The borrow ends before the window's own procedure runs: that one can
    // come back here.
    let (own, keep) = NOW.with_borrow_mut(|now| {
        let Some(now) = now.as_mut() else {
            return (0, true);
        };
        let at = now.since.elapsed();
        match message {
            WM_INPUT => {
                if let Some(input) = raw(HRAWINPUT(lparam.0 as *mut _)) {
                    let heard = &mut now.heard;
                    each(&input, |what| heard.push(Event { at, what }));
                }
            }
            WM_KILLFOCUS => {
                match now.to {
                    Listen::Keyboard => drop(register(KEYBOARD, None)),
                    Listen::Mouse => now.ear = None,
                }
                let what = What::Lost;
                now.heard.push(Event { at, what });
            }
            _ => {}
        }
        // The left button still presses "Stop"; the others would go back a
        // page or scroll it.
        let keep = now.to == Listen::Mouse
            && matches!(
                message,
                WM_RBUTTONDOWN
                    | WM_RBUTTONUP
                    | WM_MBUTTONDOWN
                    | WM_MBUTTONUP
                    | WM_XBUTTONDOWN
                    | WM_XBUTTONUP
                    | WM_MOUSEWHEEL
                    | WM_MOUSEHWHEEL
            );
        (now.own, keep)
    });
    if own == 0 {
        // SAFETY: the message as it came.
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    }
    if keep {
        return LRESULT(0);
    }
    // SAFETY: the procedure this window had before `listen`.
    unsafe {
        let own = std::mem::transmute::<isize, WNDPROC>(own);
        CallWindowProcW(own, window, message, wparam, lparam)
    }
}

fn raw(handle: HRAWINPUT) -> Option<RAWINPUT> {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let header = size_of::<RAWINPUTHEADER>() as u32;
    // SAFETY: the structure is as big as the size given.
    let read = unsafe {
        GetRawInputData(
            handle,
            RID_INPUT,
            Some((&raw mut input).cast()),
            &mut size,
            header,
        )
    };
    (read != u32::MAX && read >= header).then_some(input)
}

fn each(input: &RAWINPUT, mut hear: impl FnMut(What)) {
    if input.header.dwType == RIM_TYPEKEYBOARD.0 {
        // SAFETY: the type says which part Windows filled.
        let board = unsafe { input.data.keyboard };
        if let Some((key, down)) = key(&board) {
            hear(What::Key { key, down });
        }
    } else if input.header.dwType == RIM_TYPEMOUSE.0 {
        // SAFETY: as above; both sides of the union are plain numbers.
        let (mouse, buttons) = unsafe {
            let mouse = input.data.mouse;
            (mouse, mouse.Anonymous.Anonymous)
        };
        if mouse.lLastX != 0 || mouse.lLastY != 0 {
            hear(What::Move(input.header.hDevice.0 as isize));
        }
        let flags = u32::from(buttons.usButtonFlags);
        for button in 0..5 {
            // Down and up of every button, two bits each.
            for (bit, down) in [(0, true), (1, false)] {
                if flags & (1 << (button * 2 + bit)) != 0 {
                    hear(What::Button { button, down });
                }
            }
        }
        if flags & RI_MOUSE_WHEEL != 0 {
            hear(What::Wheel(buttons.usButtonData as i16));
        }
    }
}

/// The key of a message, and whether it went down.
fn key(board: &RAWKEYBOARD) -> Option<(Key, bool)> {
    let flags = u32::from(board.Flags);
    // Too many keys at once, or a code that is only half of a key.
    if board.MakeCode == OVERRUN || board.VKey >= 0xff {
        return None;
    }
    let mut key = board.MakeCode & 0x7f;
    if key == 0 {
        // Some media keys come without a place: Windows knows it.
        // SAFETY: plain numbers.
        let code = unsafe { MapVirtualKeyW(board.VKey.into(), MAPVK_VK_TO_VSC_EX) };
        key = (code & 0x7f) as u16;
        if code & 0xff00 == 0xe000 {
            key |= EXTENDED;
        }
    }
    if flags & RI_KEY_E1 != 0 {
        key = PAUSE;
    } else if flags & RI_KEY_E0 != 0 {
        key |= EXTENDED;
    }
    (key & 0x7f != 0).then_some((key, flags & RI_KEY_BREAK == 0))
}

/// The makers' numbers of the keyboards and the mice on this PC, each once.
pub fn vendors() -> Vec<u16> {
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0;
    // SAFETY: first only the count, then as many as the list has room for.
    let list = unsafe {
        GetRawInputDeviceList(None, &mut count, size);
        let mut list = vec![RAWINPUTDEVICELIST::default(); count as usize];
        let read = GetRawInputDeviceList(Some(list.as_mut_ptr()), &mut count, size);
        list.truncate(if read == u32::MAX { 0 } else { read as usize });
        list
    };
    let mut found: Vec<u16> = list
        .iter()
        .filter(|one| one.dwType == RIM_TYPEKEYBOARD || one.dwType == RIM_TYPEMOUSE)
        .filter_map(|one| vendor(&name(one.hDevice)?))
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

fn name(device: HANDLE) -> Option<String> {
    let mut len = 0;
    // SAFETY: first only the length, in characters, then that many.
    unsafe {
        GetRawInputDeviceInfoW(Some(device), RIDI_DEVICENAME, None, &mut len);
        let mut text = vec![0u16; len as usize];
        let into = Some(text.as_mut_ptr().cast());
        let read = GetRawInputDeviceInfoW(Some(device), RIDI_DEVICENAME, into, &mut len);
        (read != u32::MAX).then(|| String::from_utf16_lossy(&text))
    }
}

pub fn read(setting: Setting) -> Result<u32, String> {
    let action = match setting {
        Setting::PointerSpeed => SPI_GETMOUSESPEED,
        Setting::RepeatDelay => SPI_GETKEYBOARDDELAY,
        Setting::RepeatSpeed => SPI_GETKEYBOARDSPEED,
    };
    let mut value = 0u32;
    // SAFETY: every one of these writes a 32-bit number.
    unsafe {
        SystemParametersInfoW(
            action,
            0,
            Some((&raw mut value).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .map_err(|error| error.message())?;
    Ok(value)
}

/// Changes a setting now and for the next times.
pub fn write(setting: Setting, value: u32) -> Result<(), String> {
    let (least, most) = setting.range();
    if !(least..=most).contains(&value) {
        return Err(format!("{value}"));
    }
    // The speed of the pointer goes where the others have an address.
    let (action, number, place) = match setting {
        Setting::PointerSpeed => (SPI_SETMOUSESPEED, 0, Some(value as usize as *mut _)),
        Setting::RepeatDelay => (SPI_SETKEYBOARDDELAY, value, None),
        Setting::RepeatSpeed => (SPI_SETKEYBOARDSPEED, value, None),
    };
    // SAFETY: none of these reads memory of the app.
    unsafe { SystemParametersInfoW(action, number, place, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }
        .map_err(|error| error.message())
}

/// The macros ready to play: their shortcuts are free again when it is
/// dropped, and no key stays down.
pub struct Player {
    thread: u32,
    stop: Arc<AtomicBool>,
    running: Option<std::thread::JoinHandle<()>>,
    /// The macros, by their place, whose key another program already uses.
    pub taken: Vec<usize>,
}

impl Player {
    pub fn start(macros: Vec<Macro>) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let (say, said) = mpsc::channel();
        let running = std::thread::Builder::new()
            .name("macros".into())
            .spawn({
                let stop = stop.clone();
                move || wait_for_shortcuts(&macros, &stop, &say)
            })
            .ok()?;
        let (thread, taken) = said.recv().ok()?;
        Some(Self {
            thread,
            stop,
            running: Some(running),
            taken,
        })
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // SAFETY: a message without addresses, for a thread of the app that
        // has its queue.
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(running) = self.running.take() {
            let _ = running.join();
        }
    }
}

fn wait_for_shortcuts(macros: &[Macro], stop: &AtomicBool, say: &mpsc::Sender<(u32, Vec<usize>)>) {
    let mut taken = Vec::new();
    let mut message = MSG::default();
    // SAFETY: the shortcuts belong to this thread, which has its own queue
    // from the first look at it, and go away with it.
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        for (at, one) in macros.iter().enumerate() {
            let mut with = MOD_NOREPEAT;
            for (held, key) in [
                (one.trigger.ctrl, MOD_CONTROL),
                (one.trigger.alt, MOD_ALT),
                (one.trigger.shift, MOD_SHIFT),
            ] {
                if held {
                    with |= key;
                }
            }
            let key = virtual_key(one.trigger);
            if RegisterHotKey(None, at as i32, with, key.0.into()).is_err() {
                taken.push(at);
            }
        }
        let _ = say.send((GetCurrentThreadId(), taken));
        // Ends with WM_QUIT.
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message != WM_HOTKEY || stop.load(Ordering::Relaxed) {
                continue;
            }
            if let Some(one) = macros.get(message.wParam.0) {
                play(one, stop);
            }
        }
    }
}

/// A shortcut pressed again: true once. Stops the macro that is playing.
fn pressed_again() -> bool {
    let mut message = MSG::default();
    // SAFETY: only takes the shortcuts out of this thread's queue.
    unsafe { PeekMessageW(&mut message, None, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) }.as_bool()
}

/// The key of Windows for the one that starts a macro.
fn virtual_key(trigger: Trigger) -> VIRTUAL_KEY {
    // The numbers at the side: by place they would be Home, End, the arrows.
    const NUMBERS: [(Key, VIRTUAL_KEY); 11] = [
        (0x52, VK_NUMPAD0),
        (0x4f, VK_NUMPAD1),
        (0x50, VK_NUMPAD2),
        (0x51, VK_NUMPAD3),
        (0x4b, VK_NUMPAD4),
        (0x4c, VK_NUMPAD5),
        (0x4d, VK_NUMPAD6),
        (0x47, VK_NUMPAD7),
        (0x48, VK_NUMPAD8),
        (0x49, VK_NUMPAD9),
        (0x53, VK_DECIMAL),
    ];
    let key = trigger.key;
    if key == PAUSE {
        return VK_PAUSE;
    }
    if let Some((_, number)) = NUMBERS.iter().find(|(place, _)| *place == key) {
        return *number;
    }
    let extended = if key & EXTENDED != 0 { 0xe000 } else { 0 };
    // SAFETY: plain numbers.
    let code = unsafe { MapVirtualKeyW(u32::from(key & 0x7f) | extended, MAPVK_VSC_TO_VK_EX) };
    VIRTUAL_KEY(code as u16)
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: only asks whether this key is down now.
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}

fn play(one: &Macro, stop: &AtomicBool) {
    const SLICE: Duration = Duration::from_millis(20);
    let own = virtual_key(one.trigger);
    let holding = one.repeat == Repeat::Held;
    if !holding {
        // The keys that started it are still down: they would mix in.
        let limit = Instant::now() + Duration::from_secs(2);
        let shortcut = [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, own];
        while shortcut.into_iter().any(is_down) {
            if Instant::now() > limit || stop.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(SLICE);
        }
    }
    // Waits; false when the macro has to end.
    let wait = |time: Duration| {
        let until = Instant::now() + time;
        loop {
            if stop.load(Ordering::Relaxed) || pressed_again() || holding && !is_down(own) {
                return false;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            std::thread::sleep(left.min(SLICE));
        }
    };
    let times = match one.repeat {
        Repeat::Once => 1,
        Repeat::Times(times) => times,
        Repeat::Held | Repeat::Loop => u32::MAX,
    };
    let mut held: Vec<Key> = Vec::new();
    'all: for time in 0..times {
        if time > 0 && !wait(one.gap()) {
            break;
        }
        for stroke in &one.strokes {
            // Windows refuses the keys when the PC is locked.
            if !wait(Duration::from_millis(stroke.wait_ms.into())) || !send(stroke.key, stroke.down)
            {
                break 'all;
            }
            held.retain(|key| *key != stroke.key);
            if stroke.down {
                held.push(stroke.key);
            }
        }
    }
    for key in held {
        send(key, false);
    }
}

fn input(key: Key, down: bool) -> INPUT {
    let mut flags = KEYEVENTF_SCANCODE;
    if key & EXTENDED != 0 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: key & 0x7f,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn send(key: Key, down: bool) -> bool {
    // SAFETY: one whole structure of the size given.
    unsafe { SendInput(&[input(key, down)], size_of::<INPUT>() as i32) == 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(code: u16, flags: u32, virtual_key: u16) -> RAWKEYBOARD {
        RAWKEYBOARD {
            MakeCode: code,
            Flags: flags as u16,
            VKey: virtual_key,
            ..Default::default()
        }
    }

    #[test]
    fn keys_are_known_by_their_place() {
        assert_eq!(key(&board(0x1e, 0, 0x41)), Some((0x1e, true)));
        assert_eq!(key(&board(0x1e, RI_KEY_BREAK, 0x41)), Some((0x1e, false)));
        // The Enter of the numbers, and Pause.
        assert_eq!(key(&board(0x1c, RI_KEY_E0, 0x0d)), Some((0x11c, true)));
        assert_eq!(key(&board(0x1d, RI_KEY_E1, 0x13)), Some((PAUSE, true)));
        // Half a key, and too many at once.
        assert_eq!(key(&board(0x2a, RI_KEY_E0, 0xff)), None);
        assert_eq!(key(&board(0xff, 0, 0x41)), None);
    }

    #[test]
    fn a_mouse_message_can_hold_more_than_one_thing() {
        let mut input = RAWINPUT::default();
        input.header.dwType = RIM_TYPEMOUSE.0;
        input.data.mouse.lLastX = 3;
        input.data.mouse.Anonymous.Anonymous = RAWMOUSE_0_0 {
            // Left down, fourth button up, one step of the wheel towards the user.
            usButtonFlags: (0x001 | 0x080 | RI_MOUSE_WHEEL) as u16,
            usButtonData: -120i16 as u16,
        };
        let mut heard = Vec::new();
        each(&input, |what| heard.push(what));
        assert_eq!(
            heard,
            [
                What::Move(0),
                What::Button {
                    button: 0,
                    down: true
                },
                What::Button {
                    button: 3,
                    down: false
                },
                What::Wheel(-120)
            ]
        );
    }

    #[test]
    fn a_stroke_goes_back_as_it_came() {
        let sent = |key, down| {
            // SAFETY: `input` fills this side of the union.
            let ki = unsafe { input(key, down).Anonymous.ki };
            (ki.wScan, ki.dwFlags)
        };
        assert_eq!(sent(0x1e, true), (0x1e, KEYEVENTF_SCANCODE));
        assert_eq!(
            sent(0x14b, false),
            (
                0x4b,
                KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP
            )
        );
    }

    #[test]
    fn a_value_windows_does_not_take_is_never_written() {
        for (setting, wrong) in [
            (Setting::PointerSpeed, 0),
            (Setting::PointerSpeed, 21),
            (Setting::RepeatDelay, 4),
            (Setting::RepeatSpeed, 32),
        ] {
            assert!(write(setting, wrong).is_err());
        }
    }

    /// On a window nobody sees: it hears its messages, says when it loses the
    /// front and gives the window its own procedure back.
    #[test]
    fn a_window_is_heard_and_then_left_as_it_was() {
        use windows::core::w;
        // SAFETY: a message-only window of this thread, destroyed below.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .unwrap();
        // SAFETY: reads a number of a live window.
        let own = || unsafe { GetWindowLongPtrW(window, GWLP_WNDPROC) };
        let before = own();
        for to in [Listen::Keyboard, Listen::Mouse] {
            listen(window.0 as isize, to).unwrap();
            assert_ne!(own(), before);
            // SAFETY: messages to the window made above.
            unsafe {
                SendMessageW(window, WM_MOUSEWHEEL, None, None);
                SendMessageW(window, WM_KILLFOCUS, None, None);
            }
            let (heard, _) = heard().unwrap();
            let heard: Vec<What> = heard.into_iter().map(|event| event.what).collect();
            assert_eq!(heard, [What::Lost]);
            hush();
            assert_eq!(own(), before);
            assert!(super::heard().is_none());
        }
        // SAFETY: the same window, no longer used.
        unsafe { DestroyWindow(window) }.unwrap();
    }

    #[test]
    fn the_key_that_starts_a_macro_is_the_one_of_windows() {
        for (key, is) in [
            (0x3b, VK_F1),
            (0x57, VK_F11),
            (0x47, VK_NUMPAD7),
            (0x147, VK_HOME),
            (0x152, VK_INSERT),
            (PAUSE, VK_PAUSE),
            (0x11c, VK_RETURN),
            (0x135, VK_DIVIDE),
        ] {
            let trigger = Trigger {
                key,
                ..Default::default()
            };
            assert_eq!(virtual_key(trigger), is, "{key:x}");
        }
    }

    /// With no macro, so that no shortcut is taken and nothing is played.
    #[test]
    fn the_player_ends_when_it_is_dropped() {
        let player = Player::start(Vec::new()).unwrap();
        assert!(player.taken.is_empty());
        drop(player);
    }

    #[test]
    #[ignore = "reads this PC"]
    fn what_this_pc_says() {
        for setting in Setting::ALL {
            let value = read(setting).unwrap();
            let (least, most) = setting.range();
            println!("{setting:?}: {value}");
            assert!((least..=most).contains(&value));
        }
        println!("{:x?}", vendors());
    }
}
