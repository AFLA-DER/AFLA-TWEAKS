//! Keys and buttons that do something else, on every keyboard and mouse:
//! Windows asks here before giving a key to the program in front. Nothing is
//! remembered or written of what goes by, and with nothing changed Windows is
//! asked nothing.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use afla_core::input::{EXTENDED, Key, PAUSE};
use afla_core::macros::Button;
use afla_core::remap::{Does, Remaps};
use windows::Win32::Foundation::{CloseHandle, HANDLE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::macro_player::{pressed, send, typed};
use crate::mouse_watch::wait_for_turn;

pub const FILE: &str = "remaps.json";
/// Told when the file changes, or when a test starts or ends.
const NEWS: PCWSTR = w!(r"Local\AFLA TWEAKS remap news");
/// Exists while a test listens to the keys as they are.
const RESTING: PCWSTR = w!(r"Local\AFLA TWEAKS remap rests");
/// A window that ends in the middle of a test doesn't say so.
const RESTS_AGAIN: Duration = Duration::from_secs(1);

/// The Ctrl that Windows adds before AltGr.
const WITH_ALTGR: u32 = 0x21d;
const ALTGR: Key = 0x138;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum From {
    Key(Key),
    Button(Button),
}

/// What is sent in place of a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sent {
    Key(Key, bool),
    Button(Button, bool),
}

/// What goes by and what became of it.
#[derive(Default)]
struct Now {
    all: Remaps,
    /// The ones held down, with the keys sent for each: to let go of them.
    held: BTreeMap<From, Vec<Sent>>,
}

thread_local! {
    /// Windows calls the procedures on the thread that asked for them.
    static NOW: RefCell<Now> = RefCell::default();
}

/// Starts to follow the file in `folder`, on a thread that lasts as long as
/// the program. The window and the icon by the clock both call it: only one of
/// them works at a time.
pub fn start(folder: PathBuf) {
    let _ = std::thread::Builder::new()
        .name("remap".into())
        .spawn(move || {
            wait_for_turn(w!(r"Local\AFLA TWEAKS remap"));
            // Every key waits for this thread.
            // SAFETY: only this thread's priority.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
            run(&folder.join(FILE));
        });
}

/// The file has changed.
pub fn look_again() {
    // SAFETY: a fixed name; the handle is closed right after.
    unsafe {
        if let Ok(news) = OpenEventW(EVENT_MODIFY_STATE, false, NEWS) {
            let _ = SetEvent(news);
            let _ = CloseHandle(news);
        }
    }
}

/// While it lives keys and buttons do their own work.
pub struct Rest(HANDLE);

impl Rest {
    pub fn start() -> Option<Self> {
        // SAFETY: a fixed name; the handle is closed when it is dropped.
        let rest = unsafe { CreateEventW(None, true, false, RESTING) }.ok()?;
        look_again();
        Some(Self(rest))
    }
}

impl Drop for Rest {
    fn drop(&mut self) {
        // SAFETY: opened by `start`, and closed only here.
        let _ = unsafe { CloseHandle(self.0) };
        look_again();
    }
}

fn rests() -> bool {
    // SAFETY: a fixed name; the handle is closed right after.
    unsafe {
        OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, RESTING)
            .map(|rest| drop(CloseHandle(rest)))
            .is_ok()
    }
}

fn read(file: &Path) -> Remaps {
    std::fs::read_to_string(file)
        .map(|text| Remaps::from_json(&text))
        .unwrap_or_default()
}

fn run(file: &Path) {
    // SAFETY: a fixed name; it is kept until the process ends.
    let Ok(news) = (unsafe { CreateEventW(None, false, false, NEWS) }) else {
        return;
    };
    loop {
        let rests = rests();
        let mut all = read(file);
        if rests || !all.on {
            all = Remaps::default();
        }
        let hooks = Hooks::over(all);
        let wait = if rests {
            RESTS_AGAIN.as_millis() as u32
        } else {
            INFINITE
        };
        // The procedures are called while the messages go round.
        loop {
            let mut message = MSG::default();
            // SAFETY: one handle that lives, and this thread's own messages.
            let what = unsafe {
                let what = MsgWaitForMultipleObjects(Some(&[news]), false, wait, QS_ALLINPUT);
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {}
                what.0
            };
            // The news, or the time is over.
            if what != 1 {
                break;
            }
        }
        drop(hooks);
    }
}

/// The two procedures, only the ones there is something for.
struct Hooks(Vec<HHOOK>);

impl Hooks {
    fn over(all: Remaps) -> Self {
        let (keys, buttons) = (!all.keys.is_empty(), !all.buttons.is_empty());
        NOW.with_borrow_mut(|now| now.all = all);
        let mut hooks = Vec::new();
        // SAFETY: the procedures live as long as the program, and the hooks
        // are taken away when this is dropped.
        unsafe {
            let own = GetModuleHandleW(None).ok().map(Into::into);
            if keys {
                hooks.extend(SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), own, 0));
            }
            if buttons {
                hooks.extend(SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), own, 0));
            }
        }
        Self(hooks)
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        for hook in &self.0 {
            // SAFETY: set by this thread, and taken away only here.
            let _ = unsafe { UnhookWindowsHookEx(*hook) };
        }
        // What is still down would stay so.
        let held = NOW.with_borrow_mut(|now| std::mem::take(&mut now.held));
        held.into_values().for_each(|sent| give(&let_go(&sent)));
    }
}

/// Keys sent by programs are left alone: two of them that change the same keys
/// would never end.
fn is_real(injected: bool, tag: usize) -> bool {
    // Development builds only: the way to try this without hands.
    let dev = || cfg!(debug_assertions) && std::env::var("AFLA_DEV_REMAP_SENT").is_ok();
    !injected || tag != OWN && dev()
}

unsafe extern "system" fn on_key(code: i32, kind: WPARAM, about: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: Windows gives this structure with this code.
        let one = unsafe { &*(about.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(kind.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if is_real(one.flags.contains(LLKHF_INJECTED), one.dwExtraInfo) && key(one, down) {
            return LRESULT(1);
        }
    }
    // SAFETY: passes on what came.
    unsafe { CallNextHookEx(None, code, kind, about) }
}

unsafe extern "system" fn on_mouse(code: i32, kind: WPARAM, about: LPARAM) -> LRESULT {
    let kind_of = kind.0 as u32;
    // First of all: a fast mouse says it moved thousands of times a second.
    if kind_of != WM_MOUSEMOVE && code == HC_ACTION as i32 {
        // SAFETY: Windows gives this structure with this code.
        let one = unsafe { &*(about.0 as *const MSLLHOOKSTRUCT) };
        if is_real(one.flags & LLMHF_INJECTED != 0, one.dwExtraInfo)
            && let Some((button, down)) = button(kind_of, one.mouseData)
            && go(From::Button(button), down)
        {
            return LRESULT(1);
        }
    }
    // SAFETY: passes on what came.
    unsafe { CallNextHookEx(None, code, kind, about) }
}

fn button(kind: u32, about: u32) -> Option<(Button, bool)> {
    Some(match kind {
        WM_RBUTTONDOWN => (Button::Right, true),
        WM_RBUTTONUP => (Button::Right, false),
        WM_MBUTTONDOWN => (Button::Middle, true),
        WM_MBUTTONUP => (Button::Middle, false),
        WM_XBUTTONDOWN | WM_XBUTTONUP => {
            let button = match about >> 16 {
                1 => Button::Back,
                2 => Button::Forward,
                _ => return None,
            };
            (button, kind == WM_XBUTTONDOWN)
        }
        _ => return None,
    })
}

/// True when the key stops here.
fn key(one: &KBDLLHOOKSTRUCT, down: bool) -> bool {
    if one.scanCode == WITH_ALTGR {
        // It is a part of AltGr, and does what AltGr does.
        return NOW.with_borrow(|now| now.all.keys.contains_key(&ALTGR));
    }
    let extended = one.flags.contains(LLKHF_EXTENDED);
    place(one.scanCode, extended, one.vkCode).is_some_and(|key| go(From::Key(key), down))
}

/// Which key it is, as the rest of the app knows it.
fn place(code: u32, extended: bool, virtual_key: u32) -> Option<Key> {
    match VIRTUAL_KEY(virtual_key as u16) {
        VK_PAUSE | VK_CANCEL => return Some(PAUSE),
        VK_NUMLOCK => return Some(0x45),
        VK_SNAPSHOT => return Some(0x137),
        // Windows says it is extended, and it isn't.
        VK_RSHIFT => return Some(0x36),
        _ => {}
    }
    let (mut code, mut extended) = (code, extended);
    if code == 0 {
        // Some media keys come without a place: Windows knows it.
        // SAFETY: plain numbers.
        let known = unsafe { MapVirtualKeyW(virtual_key, MAPVK_VK_TO_VSC_EX) };
        (code, extended) = (known & 0xff, known >> 8 == 0xe0);
    }
    let key = u16::try_from(code)
        .ok()
        .filter(|key| (1..0x80).contains(key))?;
    Some(if extended { key | EXTENDED } else { key })
}

fn go(from: From, down: bool) -> bool {
    let sent = NOW.with_borrow_mut(|now| {
        let changed = match from {
            From::Key(key) => now.all.keys.contains_key(&key),
            From::Button(button) => now.all.buttons.contains_key(&button),
        };
        // What is held is let go of anywhere.
        let mine = changed && (now.held.contains_key(&from) || !front_is_elevated());
        mine.then(|| turn(now, from, down, is_down)).flatten()
    });
    if let Some(sent) = &sent {
        give(sent);
    }
    sent.is_some()
}

/// The icon by the clock can run as administrator, and this file is the
/// user's: a program that isn't one must not type into those that are.
fn front_is_elevated() -> bool {
    let mut id = 0;
    // SAFETY: the output lives until the call returns.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut id)) };
    crate::processes::is_other_elevated(id).unwrap_or(true)
}

fn is_down(key: Key) -> bool {
    let code = u32::from(key & 0xff) | if key & EXTENDED != 0 { 0xe000 } else { 0 };
    // SAFETY: plain numbers.
    unsafe {
        let key = MapVirtualKeyW(code, MAPVK_VSC_TO_VK_EX);
        GetAsyncKeyState(key as i32) < 0
    }
}

/// What to send in place of a key or a button; `None` lets it go by.
fn turn(now: &mut Now, from: From, down: bool, is_down: impl Fn(Key) -> bool) -> Option<Vec<Sent>> {
    if !down {
        // One that was down before this began goes by.
        return now.held.remove(&from).map(|sent| let_go(&sent));
    }
    let does = match from {
        From::Key(key) => now.all.keys.get(&key),
        From::Button(button) => now.all.buttons.get(&button),
    };
    let does = *does?;
    if let Some(sent) = now.held.get(&from) {
        // It repeats: only the last key does, not the ones held with it.
        let last = sent.last().copied();
        return Some(Vec::from_iter(
            last.filter(|sent| matches!(sent, Sent::Key(..))),
        ));
    }
    let sent: Vec<Sent> = match does {
        Does::Nothing => Vec::new(),
        Does::Click(button) => vec![Sent::Button(button, true)],
        // The ones already down are the user's, who lets go of them.
        Does::Keys(keys) => (keys.held().filter(|key| !is_down(*key)))
            .chain([keys.key])
            .map(|key| Sent::Key(key, true))
            .collect(),
    };
    now.held.insert(from, sent.clone());
    Some(sent)
}

/// The same keys, let go of: the last one first.
fn let_go(sent: &[Sent]) -> Vec<Sent> {
    (sent.iter().rev())
        .map(|one| match *one {
            Sent::Key(key, _) => Sent::Key(key, false),
            Sent::Button(button, _) => Sent::Button(button, false),
        })
        .collect()
}

/// Tells what this sends from the rest.
const OWN: usize = 0x4146_4c41;

fn give(sent: &[Sent]) {
    for one in sent {
        let mut input = match *one {
            Sent::Key(key, down) => typed(key, down),
            Sent::Button(button, down) => {
                // SAFETY: only reads a number.
                let exchanged = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
                pressed(button, down, exchanged)
            }
        };
        if input.r#type == INPUT_KEYBOARD {
            input.Anonymous.ki.dwExtraInfo = OWN;
        } else {
            input.Anonymous.mi.dwExtraInfo = OWN;
        }
        let _ = send(input);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use afla_core::remap::Keys;

    fn now(change: impl FnOnce(&mut Remaps)) -> Now {
        let mut now = Now::default();
        change(&mut now.all);
        now
    }

    #[test]
    fn a_key_goes_down_and_up_as_another() {
        let mut now = now(|all| all.set_key(0x3a, Some(Does::Keys(Keys::alone(0x1d)))));
        let caps = From::Key(0x3a);
        let up = |_| false;
        // Let go of a key pressed before: it is Windows' business.
        assert_eq!(turn(&mut now, caps, false, up), None);
        let down = Some(vec![Sent::Key(0x1d, true)]);
        assert_eq!(turn(&mut now, caps, true, up), down);
        assert_eq!(turn(&mut now, caps, true, up), down);
        assert_eq!(
            turn(&mut now, caps, false, up),
            Some(vec![Sent::Key(0x1d, false)])
        );
        assert_eq!(turn(&mut now, From::Key(0x1e), true, up), None);
        assert!(now.held.is_empty());
    }

    #[test]
    fn a_shortcut_repeats_its_key_and_lets_go_of_what_it_pressed() {
        let copy = Does::Keys(Keys {
            ctrl: true,
            shift: true,
            ..Keys::alone(0x2e)
        });
        let mut now = now(|all| all.set_button(Button::Back, Some(copy)));
        let back = From::Button(Button::Back);
        // Shift is already under the user's finger.
        let shift = |key| key == 0x2a;
        assert_eq!(
            turn(&mut now, back, true, shift),
            Some(vec![Sent::Key(0x1d, true), Sent::Key(0x2e, true)])
        );
        assert_eq!(
            turn(&mut now, back, true, shift),
            Some(vec![Sent::Key(0x2e, true)])
        );
        assert_eq!(
            turn(&mut now, back, false, shift),
            Some(vec![Sent::Key(0x2e, false), Sent::Key(0x1d, false)])
        );
    }

    #[test]
    fn a_key_turned_off_and_one_that_clicks() {
        let mut now = now(|all| {
            all.set_key(0x15b, Some(Does::Nothing));
            all.set_key(0x46, Some(Does::Click(Button::Middle)));
        });
        let up = |_| false;
        for down in [true, true, false] {
            assert_eq!(turn(&mut now, From::Key(0x15b), down, up), Some(vec![]));
        }
        let lock = From::Key(0x46);
        let click = |down| Some(vec![Sent::Button(Button::Middle, down)]);
        assert_eq!(turn(&mut now, lock, true, up), click(true));
        // A button held down doesn't press itself again.
        assert_eq!(turn(&mut now, lock, true, up), Some(vec![]));
        assert_eq!(turn(&mut now, lock, false, up), click(false));
    }

    #[test]
    fn keys_are_known_as_in_the_rest_of_the_app() {
        for (code, extended, virtual_key, key) in [
            (0x1e, false, 0x41, 0x1e),
            (0x1c, true, VK_RETURN.0, 0x11c),
            (0x45, false, VK_PAUSE.0, PAUSE),
            (0x45, true, VK_NUMLOCK.0, 0x45),
            (0x36, true, VK_RSHIFT.0, 0x36),
            (0x54, false, VK_SNAPSHOT.0, 0x137),
            (0x5b, true, VK_LWIN.0, 0x15b),
        ] {
            assert_eq!(place(code, extended, virtual_key.into()), Some(key));
        }
        // Half of a key.
        assert_eq!(place(0x22a, true, 0xff), None);
    }

    #[test]
    fn buttons_are_told_from_the_rest_of_the_mouse() {
        assert_eq!(button(WM_LBUTTONDOWN, 0), None);
        assert_eq!(button(WM_MOUSEWHEEL, 120 << 16), None);
        assert_eq!(button(WM_XBUTTONDOWN, 1 << 16), Some((Button::Back, true)));
        assert_eq!(
            button(WM_XBUTTONUP, 2 << 16),
            Some((Button::Forward, false))
        );
    }
}
