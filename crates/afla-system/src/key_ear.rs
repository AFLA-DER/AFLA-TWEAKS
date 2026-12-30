//! Hears every key while the app's window is in front, and keeps it from
//! everything else: neither Windows nor another program sees it. For the test
//! of the keyboard, the recording of a macro and the choice of a key.
//!
//! A key stopped by a hook never becomes raw input, so what is heard comes from
//! the hook itself. It works on a thread of its own: every key of the PC waits
//! for it. Ctrl + Alt + Del belongs to Windows alone.

use std::cell::RefCell;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use afla_core::input::{Event, Gate, What};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The test is over: the keys still down are followed until they come up.
const CLOSE: u32 = WM_APP + 1;
/// Not longer than this, whatever becomes of them.
const LONGEST_CLOSE: Duration = Duration::from_secs(2);

/// Its place on the keyboard; by name the ones that come without a place.
type Id = (u32, bool);

struct Hearing {
    front: isize,
    since: Instant,
    heard: Arc<Mutex<Vec<Event>>>,
    gate: Gate<Id>,
    closing: bool,
}

thread_local! {
    /// Windows calls the procedure on the thread that asked for it.
    static NOW: RefCell<Option<Hearing>> = const { RefCell::new(None) };
}

/// Hears the keys until it is dropped.
pub struct KeyEar {
    thread: u32,
    heard: Arc<Mutex<Vec<Event>>>,
}

impl KeyEar {
    /// Only what comes while `front` is the window in front is heard and kept.
    pub fn open(front: isize, since: Instant) -> Result<Self, String> {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (say, said) = mpsc::channel();
        std::thread::Builder::new()
            .name("keys".into())
            .spawn({
                let heard = heard.clone();
                move || listen(front, since, heard, &say)
            })
            .map_err(|error| error.to_string())?;
        let thread = said.recv().map_err(|error| error.to_string())??;
        Ok(Self { thread, heard })
    }

    pub fn heard(&self) -> Vec<Event> {
        self.heard
            .lock()
            .map(|mut heard| std::mem::take(&mut *heard))
            .unwrap_or_default()
    }
}

impl Drop for KeyEar {
    fn drop(&mut self) {
        // SAFETY: a message without addresses, for a thread of the app that
        // has its queue.
        let _ = unsafe { PostThreadMessageW(self.thread, CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

fn listen(
    front: isize,
    since: Instant,
    heard: Arc<Mutex<Vec<Event>>>,
    say: &mpsc::Sender<Result<u32, String>>,
) {
    NOW.set(Some(Hearing {
        front,
        since,
        heard,
        gate: Gate::new(),
        closing: false,
    }));
    // SAFETY: the procedure lives as long as the program, and the hook is taken
    // away below; the rest are messages of this thread.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let mut message = MSG::default();
        // The queue has to be there before anyone writes to it.
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let own = GetModuleHandleW(None).ok().map(Into::into);
        let hook = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), own, 0) {
            Ok(hook) => hook,
            Err(error) => {
                let _ = say.send(Err(error.message()));
                return;
            }
        };
        let _ = say.send(Ok(GetCurrentThreadId()));
        // Ends with WM_QUIT, or when the time to close is over.
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            match message.message {
                CLOSE if close() => {
                    SetTimer(None, 0, LONGEST_CLOSE.as_millis() as u32, None);
                }
                CLOSE | WM_TIMER => break,
                _ => {}
            }
        }
        let _ = UnhookWindowsHookEx(hook);
    }
}

/// False when nothing is left to follow.
fn close() -> bool {
    NOW.with_borrow_mut(|now| {
        now.as_mut().is_some_and(|now| {
            now.closing = true;
            now.gate.close()
        })
    })
}

unsafe extern "system" fn on_key(code: i32, kind: WPARAM, about: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: Windows gives this structure with this code.
        let one = unsafe { &*(about.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(kind.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if key(one, down) {
            return LRESULT(1);
        }
    }
    // SAFETY: passes on what came.
    unsafe { CallNextHookEx(None, code, kind, about) }
}

/// True when the key stops here.
fn key(one: &KBDLLHOOKSTRUCT, down: bool) -> bool {
    NOW.with_borrow_mut(|now| {
        let Some(now) = now.as_mut() else {
            return false;
        };
        // SAFETY: only asks which window it is.
        let in_front = unsafe { GetForegroundWindow() }.0 as isize == now.front;
        now.hear(one, down, in_front)
    })
}

impl Hearing {
    fn hear(&mut self, one: &KBDLLHOOKSTRUCT, down: bool, in_front: bool) -> bool {
        let extended = one.flags.contains(LLKHF_EXTENDED);
        let id = match one.scanCode {
            0 => (one.vkCode << 16, extended),
            code => (code, extended),
        };
        let stops = self.gate.keeps(id, down, in_front);
        if self.closing {
            if !self.gate.close() {
                // SAFETY: a message to this thread's own queue.
                unsafe { PostQuitMessage(0) };
            }
        } else if in_front
            && let Some(key) = crate::remap::place(one.scanCode, extended, one.vkCode)
            && let Ok(mut heard) = self.heard.lock()
        {
            heard.push(Event {
                at: self.since.elapsed(),
                what: What::Key { key, down },
            });
        }
        stops
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use afla_core::input::{EXTENDED, PAUSE};
    use windows::Win32::UI::Input::KeyboardAndMouse::*;

    fn told(code: u32, extended: bool, virtual_key: VIRTUAL_KEY) -> KBDLLHOOKSTRUCT {
        KBDLLHOOKSTRUCT {
            vkCode: virtual_key.0.into(),
            scanCode: code,
            flags: if extended {
                LLKHF_EXTENDED
            } else {
                Default::default()
            },
            ..Default::default()
        }
    }

    fn hearing() -> Hearing {
        Hearing {
            front: 0,
            since: Instant::now(),
            heard: Default::default(),
            gate: Gate::new(),
            closing: false,
        }
    }

    fn keys(now: &Hearing) -> Vec<(u16, bool)> {
        let heard = now.heard.lock().unwrap();
        (heard.iter())
            .filter_map(|event| match event.what {
                What::Key { key, down } => Some((key, down)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn every_key_is_heard_and_stops_here() {
        let mut now = hearing();
        let all = [
            (told(0x1e, false, VK_A), 0x1e),
            (told(0x5b, true, VK_LWIN), 0x5b | EXTENDED),
            (told(0x0f, false, VK_TAB), 0x0f),
            (told(0x1c, true, VK_RETURN), 0x1c | EXTENDED),
            (told(0x45, false, VK_PAUSE), PAUSE),
            // Windows says it is extended, and it isn't.
            (told(0x36, true, VK_RSHIFT), 0x36),
            // Without a place, as many media keys.
            (told(0, true, VK_VOLUME_UP), 0x30 | EXTENDED),
        ];
        for (one, _) in &all {
            assert!(now.hear(one, true, true));
            assert!(now.hear(one, false, true));
        }
        let expected: Vec<_> = all
            .iter()
            .flat_map(|(_, key)| [(*key, true), (*key, false)])
            .collect();
        assert_eq!(keys(&now), expected);
    }

    /// The Ctrl that Windows adds before AltGr stops here, but no one pressed it.
    #[test]
    fn altgr_is_one_key() {
        let mut now = hearing();
        for (one, down) in [
            (told(0x21d, false, VK_LCONTROL), true),
            (told(0x38, true, VK_RMENU), true),
            (told(0x21d, false, VK_LCONTROL), false),
            (told(0x38, true, VK_RMENU), false),
        ] {
            assert!(now.hear(&one, down, true));
        }
        assert_eq!(keys(&now), [(0x138, true), (0x138, false)]);
    }

    #[test]
    fn with_another_window_in_front_nothing_is_heard_or_stopped() {
        let mut now = hearing();
        let a = told(0x1e, false, VK_A);
        assert!(!now.hear(&a, true, false));
        assert!(!now.hear(&a, false, false));
        assert!(keys(&now).is_empty());
    }

    /// The real hook, over a window that is never in front: it is set, and it
    /// goes away by itself.
    #[test]
    fn the_thread_ends_when_it_is_dropped() {
        let ear = KeyEar::open(1, Instant::now()).unwrap();
        assert!(ear.heard().is_empty());
        let left = Arc::downgrade(&ear.heard);
        drop(ear);
        let limit = Instant::now() + Duration::from_secs(5);
        while left.strong_count() > 0 && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(left.strong_count(), 0);
    }

    /// Real keys over a small window of its own: run it alone, with nobody at
    /// the PC. Win, Alt + Tab and another program's shortcut do nothing while
    /// it hears; the keyboard is back as soon as it ends.
    #[test]
    #[ignore = "presses real keys and comes in front"]
    fn no_real_key_leaves_the_window_in_front() {
        use windows::Win32::Foundation::HWND;
        use windows::core::w;

        fn press(window: HWND, key: VIRTUAL_KEY, down: bool) {
            // SAFETY: only asks which window it is, and sends one whole key.
            unsafe {
                assert!(!down || GetForegroundWindow() == window);
                let code = MapVirtualKeyW(key.0.into(), MAPVK_VK_TO_VSC) as u16;
                let mut flags = KEYBD_EVENT_FLAGS(0);
                if !down {
                    flags |= KEYEVENTF_KEYUP;
                }
                if matches!(key, VK_LWIN | VK_VOLUME_UP | VK_VOLUME_DOWN) {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                let input = INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: key,
                            wScan: code,
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                };
                SendInput(&[input], size_of::<INPUT>() as i32);
            }
        }
        /// What reached the thread of the window: hot keys and keys.
        fn reached(during: Duration) -> (usize, usize) {
            let (mut hot, mut keys) = (0, 0);
            let end = Instant::now() + during;
            while Instant::now() < end {
                let mut message = MSG::default();
                // SAFETY: the messages of this thread.
                while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                    hot += usize::from(message.message == WM_HOTKEY);
                    keys += usize::from(message.message == WM_KEYDOWN);
                    // SAFETY: as above.
                    unsafe { DispatchMessageW(&message) };
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            (hot, keys)
        }

        // SAFETY: a window and a shortcut of this thread, both given back.
        unsafe {
            let window = CreateWindowExW(
                WS_EX_TOPMOST,
                w!("STATIC"),
                w!("AFLA TWEAKS"),
                WS_POPUP | WS_VISIBLE | WS_BORDER,
                GetSystemMetrics(SM_CXSCREEN) + 200,
                200,
                300,
                120,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let _ = SetForegroundWindow(window);
            reached(Duration::from_millis(300));
            assert!(GetForegroundWindow() == window, "it must be in front");
            RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT, VK_F9.0.into()).unwrap();

            let ear = KeyEar::open(window.0 as isize, Instant::now()).unwrap();
            let all: [&[VIRTUAL_KEY]; 5] = [
                &[VK_LWIN],
                &[VK_LMENU, VK_TAB],
                &[VK_LCONTROL, VK_LMENU, VK_F9],
                &[VK_VOLUME_UP],
                &[VK_VOLUME_DOWN],
            ];
            for keys in all {
                keys.iter().for_each(|key| press(window, *key, true));
                keys.iter().rev().for_each(|key| press(window, *key, false));
                assert_eq!(reached(Duration::from_millis(600)), (0, 0), "{keys:?}");
                assert!(GetForegroundWindow() == window, "{keys:?}");
                assert_eq!(ear.heard().len(), keys.len() * 2, "{keys:?}");
            }

            // Over with a key still down: it is not left down anywhere.
            press(window, VK_A, true);
            drop(ear);
            reached(Duration::from_millis(100));
            press(window, VK_A, false);
            assert_eq!(reached(Duration::from_millis(300)), (0, 0));
            assert_eq!(GetAsyncKeyState(VK_A.0.into()), 0);
            // The keyboard is back.
            press(window, VK_A, true);
            press(window, VK_A, false);
            assert_eq!(reached(Duration::from_millis(300)), (0, 1));

            let _ = UnregisterHotKey(None, 1);
            DestroyWindow(window).unwrap();
        }
    }
}
