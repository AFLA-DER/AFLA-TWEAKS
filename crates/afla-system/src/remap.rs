//! Keys and buttons that do something else, on every keyboard and mouse:
//! Windows asks here before giving a key to the program in front. Nothing is
//! remembered or written of what goes by, and with nothing changed Windows is
//! asked nothing.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use afla_core::input::{EXTENDED, Key, PAUSE};
use afla_core::macros::Button;
use afla_core::magnetic::Wins;
use afla_core::remap::{Does, Keys, Remaps, When};
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, HLOCAL, HWND, LPARAM, LRESULT, LocalFree, WAIT_ABANDONED, WAIT_OBJECT_0,
    WPARAM,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::macro_player::{pressed, send, typed};
use crate::processes::is_elevated;

pub const FILE: &str = "remaps.json";
/// The keys and buttons the user wants in programs run as administrator too:
/// in the kit's folder, where only an administrator can write.
pub(crate) const APPROVED: &str = "tasti.json";
/// Held by the one process that does this work.
const TURN: PCWSTR = w!(r"Local\AFLA TWEAKS remap");
/// Exists while a process with the administrator does this work or waits to:
/// Windows tells the others nothing in front of a program run as administrator.
const ABOVE: PCWSTR = w!(r"Local\AFLA TWEAKS remap administrator");
/// How often a process without the turn looks again.
const NEXT_TURN: Duration = Duration::from_secs(5);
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
    /// The administrator's folder has the same ones: they work everywhere.
    approved: bool,
    /// The ones held down, with the keys sent for each: to let go of them.
    held: BTreeMap<From, Vec<Sent>>,
    /// The keys down that may still be a tap or be held, and since when.
    waits: BTreeMap<Key, Instant>,
    /// The keys down that have an opposite one.
    fingers: BTreeSet<Key>,
    /// Windows' timer for the ones that wait; 0 for none.
    timer: usize,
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
            // Every key waits for this thread.
            // SAFETY: only this thread's priority.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
            let above = is_elevated();
            if above {
                // Open until the process ends; the one at work stands down.
                let _ = shared_event(ABOVE);
                look_again();
            }
            loop {
                let turn = Turn::wait(above);
                run(&folder.join(FILE), above);
                drop(turn);
            }
        });
}

/// The turn to do this work, given back when it is dropped.
struct Turn(HANDLE);

impl Turn {
    /// A process without the administrator lets one with it go first.
    fn wait(above: bool) -> Self {
        loop {
            if (above || !exists(ABOVE))
                && let Some(turn) = Self::take(above)
            {
                return turn;
            }
            std::thread::sleep(NEXT_TURN);
        }
    }

    fn take(waits: bool) -> Option<Self> {
        // SAFETY: a fixed name; the handle is closed here or on drop.
        unsafe {
            let turn = CreateMutexW(None, false, TURN).ok()?;
            let got = WaitForSingleObject(turn, if waits { INFINITE } else { 0 });
            if got == WAIT_OBJECT_0 || got == WAIT_ABANDONED {
                return Some(Self(turn));
            }
            let _ = CloseHandle(turn);
        }
        None
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        // SAFETY: taken by this same thread in `take`.
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

/// An event that the user's processes with and without the administrator can
/// both open: Windows' own choice would leave out the second ones.
fn shared_event(name: PCWSTR) -> Option<HANDLE> {
    let sid = crate::resident::current_sid().ok()?;
    let rights = HSTRING::from(format!("D:P(A;;GA;;;{sid})(A;;GA;;;SY)S:(ML;;NW;;;ME)"));
    // SAFETY: the descriptor lives until the event is made, then it is freed.
    unsafe {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &rights,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
        .ok()?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let event = CreateEventW(Some(&attributes), false, false, name);
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
        event.ok()
    }
}

/// These work in programs run as administrator too: what
/// [`approve`] kept is the same.
pub fn is_approved(all: &Remaps) -> bool {
    is_kept_in(&crate::recovery::kit_dir(), all)
}

fn is_kept_in(dir: &Path, all: &Remaps) -> bool {
    std::fs::read_to_string(dir.join(APPROVED)).is_ok_and(|text| Remaps::from_json(&text) == *all)
}

/// Keeps a copy where only an administrator can write: the user's file can be
/// changed by any program, which could then type into those run as
/// administrator. Needs the administrator.
pub(crate) fn approve(all: &Remaps) -> Result<(), String> {
    let dir = crate::recovery::kit_dir();
    let file = dir.join(APPROVED);
    let kept = if all.is_empty() {
        match std::fs::remove_file(&file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    } else {
        let text = serde_json::to_string(all).map_err(|error| error.to_string())?;
        crate::recovery::secure_folder(&dir)?;
        crate::atomic_file::write(&file, text.as_bytes()).map_err(|error| error.to_string())
    };
    look_again();
    kept.map_err(|error| format!("{APPROVED}: {error}"))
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

fn exists(event: PCWSTR) -> bool {
    // SAFETY: a fixed name; the handle is closed right after.
    unsafe {
        OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, event)
            .map(|event| drop(CloseHandle(event)))
            .is_ok()
    }
}

fn read(file: &Path) -> Remaps {
    std::fs::read_to_string(file)
        .map(|text| Remaps::from_json(&text))
        .unwrap_or_default()
}

/// Follows the file; without the administrator, until a process with it comes.
fn run(file: &Path, above: bool) {
    let Some(news) = shared_event(NEWS) else {
        std::thread::sleep(NEXT_TURN);
        return;
    };
    while above || !exists(ABOVE) {
        let rests = exists(RESTING);
        let mut all = read(file);
        let approved = above && is_approved(&all);
        if rests || !all.on {
            all = Remaps::default();
        }
        let hooks = Hooks::over(all, approved);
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
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    if message.message == WM_TIMER {
                        time_is_over();
                    }
                }
                what.0
            };
            // The news, or the time is over.
            if what != 1 {
                break;
            }
        }
        drop(hooks);
    }
    // SAFETY: opened above, and used by no one else.
    let _ = unsafe { CloseHandle(news) };
}

/// The two procedures, only the ones there is something for, and what tells
/// when keys can go up without them.
struct Hooks(Vec<HHOOK>, Vec<HWINEVENTHOOK>);

impl Hooks {
    fn over(all: Remaps, approved: bool) -> Self {
        let (keys, buttons) = (all.changes_keys(), !all.buttons.is_empty());
        NOW.with_borrow_mut(|now| (now.all, now.approved) = (all, approved));
        let mut hooks = Vec::new();
        let mut events = Vec::new();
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
            if keys || buttons {
                events.extend(
                    [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_DESKTOPSWITCH].map(|event| {
                        let flags = WINEVENT_OUTOFCONTEXT;
                        SetWinEventHook(event, event, None, Some(on_event), 0, 0, flags)
                    }),
                );
            }
        }
        Self(hooks, events)
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        for hook in &self.0 {
            // SAFETY: set by this thread, and taken away only here.
            let _ = unsafe { UnhookWindowsHookEx(*hook) };
        }
        for event in &self.1 {
            // SAFETY: the same.
            let _ = unsafe { UnhookWinEvent(*event) };
        }
        let_go_of_all();
        NOW.with_borrow_mut(|now| now.held.clear());
    }
}

/// What is still down would stay so, and a key gone up unseen would count as
/// under a finger for good. What Windows refuses to take waits for next time.
fn let_go_of_all() {
    let held = NOW.with_borrow_mut(Now::forget);
    for (from, sent) in held {
        if !give(&let_go(&sent)) {
            NOW.with_borrow_mut(|now| {
                now.held.entry(from).or_insert(sent);
            });
        }
    }
    follow_time();
}

/// The screen that asks for the password or the administrator tells nobody of
/// the keys; a program run as administrator tells only those that are too.
unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let unseen = || !is_elevated() && front_elevation() != Some(false);
    if event == EVENT_SYSTEM_DESKTOPSWITCH || unseen() {
        let_go_of_all();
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
        return NOW.with_borrow(|now| now.is_mine(From::Key(ALTGR)));
    }
    let extended = one.flags.contains(LLKHF_EXTENDED);
    place(one.scanCode, extended, one.vkCode).is_some_and(|key| go(From::Key(key), down))
}

/// Which key it is, as the rest of the app knows it.
pub(crate) fn place(code: u32, extended: bool, virtual_key: u32) -> Option<Key> {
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
    let (sent, stops) = NOW.with_borrow_mut(|now| {
        // Another key says what the ones that wait are.
        let sent = if down && !now.waits.is_empty() {
            settle(now, from, Instant::now(), is_down)
        } else {
            Vec::new()
        };
        // What is held is let go of anywhere.
        let mine = now.is_mine(from) && (now.has(from) || now.may_type_there(front_is_elevated));
        let own = mine
            .then(|| press(now, from, down, Instant::now(), is_down))
            .flatten();
        let stops = own.is_some();
        ([sent, own.unwrap_or_default()].concat(), stops)
    });
    give(&sent);
    follow_time();
    stops
}

/// A key has been down long enough to be held.
fn time_is_over() {
    let sent = NOW.with_borrow_mut(|now| {
        if now.waits.is_empty() || now.may_type_there(front_is_elevated) {
            return held_enough(now, Instant::now(), is_down);
        }
        now.waits.clear();
        Vec::new()
    });
    give(&sent);
    follow_time();
}

/// The timer rings when the first of the keys that wait is held, and rests
/// without any.
fn follow_time() {
    NOW.with_borrow_mut(|now| {
        let hold = now.hold();
        let next = (now.waits.values().min()).map(|since| hold.saturating_sub(since.elapsed()));
        // SAFETY: a timer of this thread, without a window or a procedure.
        unsafe {
            match next {
                Some(left) => {
                    let left = left.as_millis() as u32 + 1;
                    now.timer = SetTimer(None, now.timer, left, None);
                }
                None if now.timer != 0 => {
                    let _ = KillTimer(None, now.timer);
                    now.timer = 0;
                }
                None => {}
            }
        }
    });
}

/// The icon by the clock can run as administrator, and the file is the
/// user's: a program that isn't one must not type into those that are.
fn front_is_elevated() -> bool {
    // Some games let nobody look at them. A program without the administrator
    // can't type into those that have it, whatever this says.
    front_elevation().unwrap_or_else(is_elevated)
}

/// Whether the program in front runs as administrator; `None` when Windows
/// doesn't say.
pub(crate) fn front_elevation() -> Option<bool> {
    let mut id = 0;
    // SAFETY: the output lives until the call returns.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut id)) };
    crate::processes::is_other_elevated(id)
}

fn is_down(key: Key) -> bool {
    let code = u32::from(key & 0xff) | if key & EXTENDED != 0 { 0xe000 } else { 0 };
    // SAFETY: plain numbers.
    unsafe {
        let key = MapVirtualKeyW(code, MAPVK_VSC_TO_VK_EX);
        GetAsyncKeyState(key as i32) < 0
    }
}

impl Now {
    /// The program in front is not run as administrator, or the user chose
    /// these for those too.
    fn may_type_there(&self, front_is_elevated: impl Fn() -> bool) -> bool {
        self.approved || !front_is_elevated()
    }

    /// It does something else, at one moment or another.
    fn is_mine(&self, from: From) -> bool {
        match from {
            From::Key(key) => {
                (When::ALL.iter()).any(|when| self.all.at(*when).contains_key(&key))
                    || self.all.opposite(key).is_some()
            }
            From::Button(button) => self.all.buttons.contains_key(&button),
        }
    }

    /// It is down, and this knows it.
    fn has(&self, from: From) -> bool {
        self.held.contains_key(&from)
            || matches!(from, From::Key(key)
                if self.waits.contains_key(&key) || self.fingers.contains(&key))
    }

    /// What it does when it goes down: its own work, for one that is changed
    /// only at another moment.
    fn does(&self, from: From) -> Option<Does> {
        match from {
            From::Key(key) => (self.all.keys.get(&key).copied())
                .or_else(|| self.is_mine(from).then(|| Does::Keys(Keys::alone(key)))),
            From::Button(button) => self.all.buttons.get(&button).copied(),
        }
    }

    /// As if no key was down; gives the ones to let go of.
    fn forget(&mut self) -> BTreeMap<From, Vec<Sent>> {
        self.waits.clear();
        self.fingers.clear();
        std::mem::take(&mut self.held)
    }

    fn hold(&self) -> Duration {
        Duration::from_millis(self.all.hold_ms.into())
    }
}

/// What to send in place of a key or a button; `None` lets it go by.
fn press(
    now: &mut Now,
    from: From,
    down: bool,
    time: Instant,
    is_down: impl Fn(Key) -> bool,
) -> Option<Vec<Sent>> {
    let From::Key(key) = from else {
        return turn(now, from, down, is_down);
    };
    if let Some(pair) = now.all.opposite(key) {
        let [first, second] = pair.keys;
        let other = if key == first { second } else { first };
        return opposite(now, key, other, key == first, pair.wins, down, is_down);
    }
    if now.all.held.contains_key(&key) && !now.held.contains_key(&from) {
        if down {
            now.waits.entry(key).or_insert(time);
            return Some(Vec::new());
        }
        // It was down before this began, or it was only a tap.
        now.waits.remove(&key)?;
        let mut sent = turn(now, from, true, is_down).unwrap_or_default();
        sent.extend(up(now, key).unwrap_or_default());
        return Some(sent);
    }
    if down {
        turn(now, from, true, is_down)
    } else {
        up(now, key)
    }
}

/// A key goes up: what it pressed goes up, then comes what it does now.
fn up(now: &mut Now, key: Key) -> Option<Vec<Sent>> {
    let mut sent = let_go(&now.held.remove(&From::Key(key))?);
    if let Some(does) = now.all.released.get(&key) {
        let tap = pressed_by(*does, |_| false);
        let after = let_go(&tap);
        sent.extend(tap.into_iter().chain(after));
    }
    Some(sent)
}

/// One of two keys that are never down together.
fn opposite(
    now: &mut Now,
    key: Key,
    other: Key,
    is_first: bool,
    wins: Wins,
    down: bool,
    is_down: impl Fn(Key) -> bool,
) -> Option<Vec<Sent>> {
    let (from, rival) = (From::Key(key), From::Key(other));
    if !down {
        if !now.fingers.remove(&key) {
            return None;
        }
        let mut sent = up(now, key).unwrap_or_default();
        // The other finger is still there: its key comes back.
        if now.fingers.contains(&other) && !now.held.contains_key(&rival) {
            sent.extend(turn(now, rival, true, is_down).unwrap_or_default());
        }
        return Some(sent);
    }
    if !now.fingers.insert(key) {
        // It repeats, if it counts.
        let counts = now.held.contains_key(&from);
        return Some(if counts {
            turn(now, from, true, is_down).unwrap_or_default()
        } else {
            Vec::new()
        });
    }
    let (goes, stays) = if !now.fingers.contains(&other) {
        (true, true)
    } else {
        match wins {
            Wins::First => (is_first, !is_first),
            Wins::Second => (!is_first, is_first),
            Wins::Neither => (false, false),
            _ => (true, false),
        }
    };
    let mut sent = Vec::new();
    if !stays {
        sent.extend(let_go(&now.held.remove(&rival).unwrap_or_default()));
    }
    if goes {
        sent.extend(turn(now, from, true, is_down).unwrap_or_default());
    }
    Some(sent)
}

/// Another key goes down while some still wait. One that would hold Ctrl or
/// the like is held from now, and changes the new key; any other was a quick
/// tap, before it.
fn settle(now: &mut Now, new: From, time: Instant, is_down: impl Fn(Key) -> bool) -> Vec<Sent> {
    let mut sent = held_enough(now, time, &is_down);
    let others: Vec<Key> = (now.waits.keys().copied())
        .filter(|key| From::Key(*key) != new)
        .collect();
    for key in others {
        now.waits.remove(&key);
        let holds = matches!(now.all.held.get(&key), Some(Does::Keys(keys)) if keys.holds());
        if holds {
            sent.extend(hold(now, key, &is_down));
        } else {
            sent.extend(turn(now, From::Key(key), true, &is_down).unwrap_or_default());
        }
    }
    sent
}

/// The keys that waited long enough do what they do when they are held.
fn held_enough(now: &mut Now, time: Instant, is_down: impl Fn(Key) -> bool) -> Vec<Sent> {
    let long = now.hold();
    let ready: Vec<Key> = (now.waits.iter())
        .filter(|(_, since)| time.saturating_duration_since(**since) >= long)
        .map(|(key, _)| *key)
        .collect();
    let sent = ready.into_iter().map(|key| {
        now.waits.remove(&key);
        hold(now, key, &is_down)
    });
    sent.flatten().collect()
}

fn hold(now: &mut Now, key: Key, is_down: impl Fn(Key) -> bool) -> Vec<Sent> {
    let does = now.all.held.get(&key).copied();
    let sent = does.map_or_else(Vec::new, |does| pressed_by(does, is_down));
    now.held.insert(From::Key(key), sent.clone());
    sent
}

/// The keys that go down for this; the ones already down are the user's, who
/// lets go of them.
fn pressed_by(does: Does, is_down: impl Fn(Key) -> bool) -> Vec<Sent> {
    match does {
        Does::Nothing => Vec::new(),
        Does::Click(button) => vec![Sent::Button(button, true)],
        Does::Keys(keys) => (keys.held().filter(|key| !is_down(*key)))
            .chain([keys.key])
            .map(|key| Sent::Key(key, true))
            .collect(),
    }
}

/// The same for one that does a single thing, or has only its own work.
fn turn(now: &mut Now, from: From, down: bool, is_down: impl Fn(Key) -> bool) -> Option<Vec<Sent>> {
    if !down {
        // One that was down before this began goes by.
        return now.held.remove(&from).map(|sent| let_go(&sent));
    }
    let does = now.does(from)?;
    if let Some(sent) = now.held.get(&from) {
        // It repeats: only the last key does, not the ones held with it.
        let last = sent.last().copied();
        return Some(Vec::from_iter(
            last.filter(|sent| matches!(sent, Sent::Key(..))),
        ));
    }
    let sent = pressed_by(does, is_down);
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

/// True when Windows took them all.
fn give(sent: &[Sent]) -> bool {
    let mut all = true;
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
        all &= send(input).is_ok();
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use afla_core::magnetic::Pair;

    fn now(change: impl FnOnce(&mut Remaps)) -> Now {
        let mut now = Now::default();
        change(&mut now.all);
        now
    }

    #[test]
    fn only_approved_keys_work_in_front_of_an_administrators_program() {
        let mut now = Now::default();
        assert!(now.may_type_there(|| false));
        assert!(!now.may_type_there(|| true));
        now.approved = true;
        assert!(now.may_type_there(|| true));
    }

    #[test]
    fn keys_changed_since_the_yes_are_not_approved() {
        let dir = std::env::temp_dir().join(format!("afla-approved-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut all = Remaps::default();
        all.set_key(When::Pressed, 0x3a, Some(Does::Nothing));
        assert!(!is_kept_in(&dir, &all));
        let text = serde_json::to_string(&all).unwrap();
        std::fs::write(dir.join(APPROVED), text).unwrap();
        assert!(is_kept_in(&dir, &all));
        // The user deleted the app's data: the copy left counts for nothing.
        let deleted = read(&dir.join(FILE));
        assert!(deleted.is_empty() && !is_kept_in(&dir, &deleted));
        // Another program wrote the user's file.
        all.set_key(When::Pressed, 0x1e, Some(Does::Nothing));
        assert!(!is_kept_in(&dir, &all));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_key_goes_down_and_up_as_another() {
        let mut now =
            now(|all| all.set_key(When::Pressed, 0x3a, Some(Does::Keys(Keys::alone(0x1d)))));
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
            all.set_key(When::Pressed, 0x15b, Some(Does::Nothing));
            all.set_key(When::Pressed, 0x46, Some(Does::Click(Button::Middle)));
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

    /// What goes out when these keys go down or up, so many thousandths of a
    /// second after the first one: "+1e -1e".
    fn story(now: &mut Now, events: &[(u64, Key, bool)]) -> String {
        let start = Instant::now();
        let mut all = Vec::new();
        for (ms, key, down) in events {
            let time = start + Duration::from_millis(*ms);
            all.extend(held_enough(now, time, |_| false));
            let from = From::Key(*key);
            if *down {
                all.extend(settle(now, from, time, |_| false));
            }
            match press(now, from, *down, time, |_| false) {
                Some(sent) => all.extend(sent),
                // It goes by as it is.
                None => all.push(Sent::Key(*key, *down)),
            }
        }
        let one = |sent: &Sent| match sent {
            Sent::Key(key, down) => format!("{}{key:x}", if *down { '+' } else { '-' }),
            Sent::Button(button, down) => format!("{button:?} {down}"),
        };
        all.iter().map(one).collect::<Vec<_>>().join(" ")
    }

    const CAPS: Key = 0x3a;

    #[test]
    fn a_tap_is_one_thing_and_a_held_key_another() {
        let mut now = now(|all| {
            all.set_key(When::Pressed, CAPS, Some(Does::Keys(Keys::alone(0x01))));
            all.set_key(When::Held, CAPS, Some(Does::Keys(Keys::alone(0x1d))));
        });
        // A tap, with what Windows repeats left out.
        let tap = [(0, CAPS, true), (50, CAPS, true), (90, CAPS, false)];
        assert_eq!(story(&mut now, &tap), "+1 -1");
        // Held, then with C: the time decides.
        let held = [
            (0, CAPS, true),
            (300, 0x2e, true),
            (350, 0x2e, false),
            (400, CAPS, false),
        ];
        assert_eq!(story(&mut now, &held), "+1d +2e -2e -1d");
        // C right after: Ctrl holds from now, without waiting.
        let quick = [
            (0, CAPS, true),
            (60, 0x2e, true),
            (90, 0x2e, false),
            (120, CAPS, false),
        ];
        assert_eq!(story(&mut now, &quick), "+1d +2e -2e -1d");
        assert!(now.held.is_empty() && now.waits.is_empty());
    }

    #[test]
    fn typing_fast_keeps_the_order_of_the_letters() {
        // A held for long is F1; it is A for who types.
        let mut now = now(|all| {
            all.set_key(When::Held, 0x1e, Some(Does::Keys(Keys::alone(0x3b))));
        });
        let fast = [
            (0, 0x1e, true),
            (40, 0x1f, true),
            (80, 0x1e, false),
            (100, 0x1f, false),
        ];
        assert_eq!(story(&mut now, &fast), "+1e +1f -1e -1f");
    }

    #[test]
    fn a_key_does_something_when_it_goes_up() {
        let mut now = now(|all| {
            all.set_key(When::Released, 0x2a, Some(Does::Keys(Keys::alone(0x2e))));
        });
        let one = [(0, 0x2a, true), (500, 0x2a, false)];
        assert_eq!(story(&mut now, &one), "+2a -2a +2e -2e");
        // One that was down before this began goes by.
        assert_eq!(story(&mut now, &[(0, 0x2a, false)]), "-2a");
    }

    #[test]
    fn opposite_keys_are_never_down_together() {
        const A: Key = 0x1e;
        const D: Key = 0x20;
        let of = |wins| {
            now(|all| {
                all.add_opposites(Pair { keys: [A, D], wins });
            })
        };
        // D while A is down, then D up with A still there.
        let both = [
            (0, A, true),
            (100, D, true),
            (150, D, true),
            (200, D, false),
            (300, A, false),
        ];
        for (wins, sent) in [
            (Wins::Last, "+1e -1e +20 +20 -20 +1e -1e"),
            (Wins::First, "+1e -1e"),
            (Wins::Second, "+1e -1e +20 +20 -20 +1e -1e"),
            (Wins::Neither, "+1e -1e +1e -1e"),
        ] {
            assert_eq!(story(&mut of(wins), &both), sent, "{wins:?}");
        }
    }

    #[test]
    fn a_key_that_went_up_unseen_does_not_come_back() {
        const A: Key = 0x1e;
        const D: Key = 0x20;
        let of = |wins| {
            now(|all| {
                all.add_opposites(Pair { keys: [A, D], wins });
            })
        };
        let after = [(100, D, true), (200, D, false)];
        for wins in [Wins::Last, Wins::First, Wins::Neither] {
            let mut now = of(wins);
            assert_eq!(story(&mut now, &[(0, A, true)]), "+1e");
            // The PC is locked, and A goes up there.
            let held: Vec<_> = now.forget().into_values().collect();
            assert_eq!(held, [[Sent::Key(A, true)]]);
            assert_eq!(story(&mut now, &after), "+20 -20", "{wins:?}");
            // Still under the finger: it repeats, and counts again.
            assert_eq!(story(&mut now, &[(300, A, true)]), "+1e");
        }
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
