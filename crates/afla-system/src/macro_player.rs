//! Plays the macros. Windows says when one of their shortcuts is pressed; the
//! buttons of the mouse are asked about, and only while a macro waits for one.
//! Each macro plays on its own thread. The ones that use the real mouse and
//! keyboard play one at a time; the ones in a window of their own don't touch
//! them.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use afla_core::input::{EXTENDED, Key, PAUSE};
use afla_core::macros::{
    AROUND_DRAG_MS, Act, BETWEEN_CLICKS_MS, BETWEEN_NOTCHES_MS, Button, Macro, Macros, Point,
    Repeat, STARTING_BUTTONS, Trigger, Way,
};
use afla_core::mouse_profiles::is_program;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub use crate::program_window::Trouble;
use crate::program_window::{Window, in_front};

/// How often a macro looks at whether it has to stop.
const SLICE: Duration = Duration::from_millis(20);
/// How often the mouse's buttons are asked about.
const BUTTONS_MS: u32 = 15;
/// The pointer takes a new place this often while it drags.
const GLIDE_MS: u32 = 8;
/// After the pointer arrives, before it clicks. A game sees where the pointer is
/// once a frame, and clicks what it saw under it: this is two frames at 60 a
/// second. A window reads its messages in a row.
const ARRIVED: Duration = Duration::from_millis(35);
const ARRIVED_APART: Duration = Duration::from_millis(10);
/// A game that looks at the keys once a frame misses one that goes down and up
/// between two looks, and takes two quick presses for a long one: down or up, a
/// key and a button stay so for more than a frame at 60 a second.
const FRAME: Duration = Duration::from_millis(20);
/// Another window is in front.
const FRONT_CHANGED: u32 = WM_APP + 1;

/// The macros ready to play: their shortcuts are free again when it is
/// dropped, and no key or button stays down.
pub struct Player {
    stage: Arc<Stage>,
    thread: u32,
    waiting: Option<std::thread::JoinHandle<()>>,
}

struct Stage {
    macros: Vec<Macro>,
    /// Kept in the list, but they don't play (`Macros::rests`).
    rests: Vec<bool>,
    seats: Vec<Seat>,
    /// Everything ends.
    over: AtomicBool,
}

/// How each macro is doing.
#[derive(Default)]
struct Seat {
    playing: AtomicBool,
    stop: AtomicBool,
    /// Another program already uses its shortcut.
    taken: AtomicBool,
    /// The same, for the one that stops it: the other does it in its place.
    stop_taken: AtomicBool,
    trouble: Mutex<Option<Trouble>>,
    running: Mutex<Option<std::thread::JoinHandle<()>>>,
}

/// What the page shows of a macro.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doing {
    pub playing: bool,
    pub taken: bool,
    pub stop_taken: bool,
    pub trouble: Option<Trouble>,
}

impl Player {
    pub fn start(all: &Macros) -> Option<Self> {
        let macros = all.list.clone();
        let stage = Arc::new(Stage {
            seats: macros.iter().map(|_| Seat::default()).collect(),
            rests: (0..macros.len())
                .map(|at| all.rests(at).is_some())
                .collect(),
            macros,
            over: AtomicBool::new(false),
        });
        let (say, said) = mpsc::channel();
        let waiting = std::thread::Builder::new()
            .name("macros".into())
            .spawn({
                let stage = stage.clone();
                move || wait_for_triggers(&stage, &say)
            })
            .ok()?;
        let thread = said.recv().ok()?;
        Some(Self {
            stage,
            thread,
            waiting: Some(waiting),
        })
    }

    pub fn doing(&self) -> Vec<Doing> {
        (self.stage.seats.iter())
            .map(|seat| Doing {
                playing: seat.playing.load(Ordering::Relaxed),
                taken: seat.taken.load(Ordering::Relaxed),
                stop_taken: seat.stop_taken.load(Ordering::Relaxed),
                trouble: seat.trouble.lock().ok().and_then(|one| one.clone()),
            })
            .collect()
    }

    /// Starts a macro without its key, or stops it.
    pub fn press(&self, at: usize) {
        press(&self.stage, at, By::Page);
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stage.over.store(true, Ordering::Relaxed);
        // SAFETY: a message without addresses, for a thread of the app that
        // has its queue.
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(waiting) = self.waiting.take() {
            let _ = waiting.join();
        }
        for seat in &self.stage.seats {
            let running = seat.running.lock().ok().and_then(|mut one| one.take());
            if let Some(running) = running {
                let _ = running.join();
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    /// The shortcut that starts it, or its button of the mouse.
    Start,
    /// The one that only stops it.
    Stop,
    /// Its button on the page.
    Page,
}

/// The trigger of a macro, or its button on the page: it starts, or it stops
/// if it was playing. One that uses the real mouse stops the other that does.
/// A macro with a shortcut of its own to stop leaves that work to it.
fn press(stage: &Arc<Stage>, at: usize, by: By) {
    let (Some(seat), Some(one)) = (stage.seats.get(at), stage.macros.get(at)) else {
        return;
    };
    if by == By::Stop {
        if seat.playing.load(Ordering::Relaxed) {
            seat.stop.store(true, Ordering::Relaxed);
        }
        return;
    }
    let busy = (stage.seats.iter().zip(&stage.macros))
        .enumerate()
        .find(|(other, (seat, has))| {
            let same = *other == at || !has.is_apart() && !one.is_apart();
            same && seat.playing.load(Ordering::Relaxed)
        });
    if let Some((_, (busy, has))) = busy {
        let only_its_own =
            has.own_stop().is_some() && !busy.stop_taken.load(Ordering::Relaxed) && by == By::Start;
        if !only_its_own {
            busy.stop.store(true, Ordering::Relaxed);
        }
        return;
    }
    if stage.rests[at] {
        return;
    }
    seat.stop.store(false, Ordering::Relaxed);
    seat.playing.store(true, Ordering::Relaxed);
    let running = std::thread::Builder::new().name("macro".into()).spawn({
        let stage = stage.clone();
        move || {
            let trouble = play(&stage, at, by == By::Start).err();
            if let Ok(mut place) = stage.seats[at].trouble.lock() {
                *place = trouble;
            }
            stage.seats[at].playing.store(false, Ordering::Relaxed);
        }
    });
    match running {
        Ok(running) => {
            if let Ok(mut place) = seat.running.lock() {
                *place = Some(running);
            }
        }
        Err(_) => seat.playing.store(false, Ordering::Relaxed),
    }
}

unsafe extern "system" fn front_changed(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // SAFETY: Windows calls this on the thread that asked: the message is for
    // its own queue.
    unsafe {
        let _ = PostThreadMessageW(GetCurrentThreadId(), FRONT_CHANGED, WPARAM(0), LPARAM(0));
    }
}

fn is_for_front(one: &Macro) -> bool {
    (one.target.as_ref()).is_some_and(|target| target.way == Way::Front)
}

/// A shortcut of the macro in a place: the one that starts it, or the one that
/// only stops it. Windows knows it by a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Shortcut {
    at: usize,
    stops: bool,
}

impl Shortcut {
    fn number(self) -> usize {
        self.at * 2 + usize::from(self.stops)
    }

    fn of_number(number: usize) -> Self {
        Self {
            at: number / 2,
            stops: number % 2 == 1,
        }
    }

    fn trigger(self, macros: &[Macro]) -> Trigger {
        let one = &macros[self.at];
        if self.stops {
            one.own_stop().unwrap_or_default()
        } else {
            one.trigger
        }
    }

    fn press(self, stage: &Arc<Stage>) {
        press(
            stage,
            self.at,
            if self.stops { By::Stop } else { By::Start },
        );
    }
}

/// The shortcuts that answer while this program is in front.
fn live(macros: &[Macro], rests: &[bool], front: Option<&Path>) -> BTreeSet<Shortcut> {
    let is_live = |one: &Macro| match &one.target {
        Some(target) if target.way == Way::Front => {
            front.is_some_and(|front| is_program(front, &target.file, target.folder))
        }
        _ => true,
    };
    let all = macros.iter().zip(rests).enumerate();
    all.filter(|(_, (one, rests))| !**rests && is_live(one))
        .flat_map(|(at, (one, _))| {
            let stop = one.own_stop().map(|_| Shortcut { at, stops: true });
            [Some(Shortcut { at, stops: false }), stop]
        })
        .flatten()
        .collect()
}

fn wait_for_triggers(stage: &Arc<Stage>, say: &mpsc::Sender<u32>) {
    let macros = &stage.macros;
    let by_button = |one: &Shortcut| one.trigger(macros).button().is_some();
    let mut ready = BTreeSet::new();
    let mut message = MSG::default();
    let mut down = [false; STARTING_BUTTONS.len()];
    // SAFETY: the shortcuts and the hook belong to this thread, which has its
    // own queue from the first look at it, and go away with it.
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let _ = say.send(GetCurrentThreadId());
        let hook = macros.iter().any(is_for_front).then(|| {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(front_changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        });
        let mut look = true;
        loop {
            if std::mem::take(&mut look) {
                let front = hook.is_some().then(in_front).flatten();
                let now = live(macros, &stage.rests, front.as_deref());
                for one in ready.difference(&now).filter(|one| !by_button(one)) {
                    let _ = UnregisterHotKey(None, one.number() as i32);
                }
                for one in now.difference(&ready).filter(|one| !by_button(one)) {
                    let refused = !register(one.number(), one.trigger(macros));
                    let seat = &stage.seats[one.at];
                    let taken = if one.stops {
                        &seat.stop_taken
                    } else {
                        &seat.taken
                    };
                    taken.store(refused, Ordering::Relaxed);
                }
                ready = now;
            }
            if ready.iter().any(by_button) {
                MsgWaitForMultipleObjects(None, false, BUTTONS_MS, QS_ALLINPUT);
                for (was, (key, _)) in down.iter_mut().zip(STARTING_BUTTONS) {
                    let trigger = Trigger {
                        key,
                        ..Default::default()
                    };
                    // Also a click shorter than the time between two looks.
                    let state = GetAsyncKeyState(virtual_key(trigger).0.into());
                    let pressed = state != 0 && !*was;
                    *was = state < 0;
                    if pressed {
                        (ready.iter())
                            .filter(|one| one.trigger(macros) == trigger)
                            .for_each(|one| one.press(stage));
                    }
                }
                if !PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    continue;
                }
            } else {
                let _ = GetMessageW(&mut message, None, 0, 0);
            }
            match message.message {
                WM_QUIT => break,
                WM_HOTKEY if !stage.over.load(Ordering::Relaxed) => {
                    Shortcut::of_number(message.wParam.0).press(stage);
                }
                FRONT_CHANGED => look = true,
                _ => {}
            }
        }
        if let Some(hook) = hook {
            let _ = UnhookWinEvent(hook);
        }
    }
}

/// Asks Windows for a shortcut; false when another program has it.
pub(crate) fn register(at: usize, trigger: Trigger) -> bool {
    let mut with = MOD_NOREPEAT;
    for (held, key) in [
        (trigger.ctrl, MOD_CONTROL),
        (trigger.alt, MOD_ALT),
        (trigger.shift, MOD_SHIFT),
    ] {
        if held {
            with |= key;
        }
    }
    // SAFETY: numbers only; it belongs to this thread.
    unsafe { RegisterHotKey(None, at as i32, with, virtual_key(trigger).0.into()) }.is_ok()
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
    match trigger.button() {
        Some(Button::Back) => return VK_XBUTTON1,
        Some(Button::Forward) => return VK_XBUTTON2,
        Some(_) => return VK_MBUTTON,
        None => {}
    }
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

/// Plays a macro as many times as it says, until it is told to stop.
fn play(stage: &Stage, at: usize, by_key: bool) -> Result<(), Trouble> {
    let (one, seat) = (&stage.macros[at], &stage.seats[at]);
    let own = virtual_key(one.trigger);
    let holding = by_key && one.repeat == Repeat::Held;
    let stopped = || stage.over.load(Ordering::Relaxed) || seat.stop.load(Ordering::Relaxed);
    if by_key && !holding && !one.is_apart() {
        // The keys that started it are still down: they would mix in.
        let limit = Instant::now() + Duration::from_secs(2);
        let shortcut = [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, own];
        while shortcut.into_iter().any(is_down) {
            if Instant::now() > limit || stopped() {
                return Ok(());
            }
            std::thread::sleep(SLICE);
        }
    }
    let window = (one.target.as_ref())
        .map(|target| Window::find(&target.file, target.folder))
        .transpose()?;
    let hands = match window {
        Some(window) if one.is_apart() => Hands::apart(window),
        window => Hands::Real(window),
    };
    if let (false, Hands::Real(Some(window))) = (by_key, &hands) {
        window.bring_to_front();
        let limit = Instant::now() + Duration::from_secs(1);
        while !window.is_front() && Instant::now() < limit {
            std::thread::sleep(SLICE);
        }
    }
    // Windows drops what is sent to a program run as administrator, and says
    // that all went well.
    if matches!(&hands, Hands::Real(window) if window.is_none_or(Window::is_front))
        && !crate::processes::is_elevated()
        && crate::remap::front_elevation() == Some(true)
    {
        return Err(Trouble::Refused);
    }
    // Waits; false when the macro has to end.
    let wait = |time: Duration| {
        let until = Instant::now() + time;
        loop {
            if stopped() || holding && !is_down(own) || !hands.can_go_on() {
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
        Repeat::Held if !by_key => 1,
        Repeat::Times(times) => times,
        Repeat::Held | Repeat::Loop => u32::MAX,
    };
    perform(one, times, &hands, &wait)?;
    match hands {
        Hands::Apart { window, .. } if !window.is_open() => Err(Trouble::NotOpen),
        _ => Ok(()),
    }
}

/// What is down now, to let it go whatever happens.
#[derive(Default)]
struct Held {
    keys: Vec<Key>,
    button: Option<(Button, Point)>,
    /// When each key and each button last went down or up.
    changed: (BTreeMap<Key, Instant>, BTreeMap<Button, Instant>),
}

fn perform(
    one: &Macro,
    times: u32,
    hands: &Hands,
    wait: &dyn Fn(Duration) -> bool,
) -> Result<(), Trouble> {
    let mut held = Held::default();
    let mut all = || {
        for time in 0..times {
            if time > 0 && !wait(one.gap()) {
                return Ok(());
            }
            for stroke in &one.strokes {
                if !wait(Duration::from_millis(stroke.wait_ms.into()))
                    || !act(stroke.act, hands, wait, &mut held)?
                {
                    return Ok(());
                }
            }
        }
        Ok(())
    };
    let done = all();
    for key in std::mem::take(&mut held.keys) {
        let _ = hands.key(key, false);
    }
    if let Some((button, place)) = held.button {
        let _ = hands.button(button, false, false, place);
    }
    done
}

/// One step; false when it was told to stop in the middle.
fn act(
    act: Act,
    hands: &Hands,
    wait: &dyn Fn(Duration) -> bool,
    held: &mut Held,
) -> Result<bool, Trouble> {
    let ms = |ms: u32| Duration::from_millis(ms.into());
    // Messages stay in a row: only the real ones can be missed.
    let seen = |changed: Option<&Instant>| {
        let left = changed.map_or(Duration::ZERO, |at| FRAME.saturating_sub(at.elapsed()));
        left.is_zero() || matches!(hands, Hands::Apart { .. }) || wait(left)
    };
    // From where the pointer is to `to`, in as many small moves as fit.
    let glide = |to: Point, time: u32, held: Option<Button>| {
        let from = hands.here();
        let moves = (time / GLIDE_MS).max(1);
        for step in 1..=moves {
            if time > 0 && !wait(ms(time) / moves) {
                return Ok(false);
            }
            let part = |from: i32, to: i32| {
                from + ((to - from) as i64 * step as i64 / moves as i64) as i32
            };
            let place = Point {
                x: part(from.x, to.x),
                y: part(from.y, to.y),
            };
            hands.go(place, held)?;
        }
        Ok(true)
    };
    match act {
        Act::Key { key, down } => {
            if !seen(held.changed.0.get(&key)) {
                return Ok(false);
            }
            hands.key(key, down)?;
            held.changed.0.insert(key, Instant::now());
            held.keys.retain(|one| *one != key);
            if down {
                held.keys.push(key);
            }
        }
        Act::Click {
            click,
            times,
            hold_ms,
            at,
        } => {
            if let Some(at) = at
                && !arrive(at, hands, wait)?
            {
                return Ok(false);
            }
            let place = at.unwrap_or_else(|| hands.here());
            for time in 0..times {
                if time > 0 && !wait(ms(BETWEEN_CLICKS_MS)) {
                    return Ok(false);
                }
                if !seen(held.changed.1.get(&click)) {
                    return Ok(false);
                }
                held.button = Some((click, place));
                hands.button(click, true, time % 2 == 1, place)?;
                held.changed.1.insert(click, Instant::now());
                if !wait(ms(hold_ms)) || !seen(held.changed.1.get(&click)) {
                    return Ok(false);
                }
                hands.button(click, false, false, place)?;
                held.changed.1.insert(click, Instant::now());
                held.button = None;
            }
        }
        Act::Drag {
            drag,
            from,
            to,
            ms: time,
        } => {
            if !arrive(from, hands, wait)? {
                return Ok(false);
            }
            held.button = Some((drag, from));
            hands.button(drag, true, false, from)?;
            if !wait(ms(AROUND_DRAG_MS)) || !glide(to, time, Some(drag))? {
                return Ok(false);
            }
            held.button = Some((drag, to));
            if !wait(ms(AROUND_DRAG_MS)) {
                return Ok(false);
            }
            hands.button(drag, false, false, to)?;
            held.changed.1.insert(drag, Instant::now());
            held.button = None;
        }
        Act::Move { go, ms } => return glide(go, ms, None),
        Act::Wheel { wheel, at } => {
            if let Some(at) = at
                && !arrive(at, hands, wait)?
            {
                return Ok(false);
            }
            let place = at.unwrap_or_else(|| hands.here());
            for _ in 0..wheel.unsigned_abs() {
                hands.wheel(wheel > 0, place)?;
                if !wait(ms(BETWEEN_NOTCHES_MS)) {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

/// The pointer goes to a place and rests there long enough to be seen.
fn arrive(at: Point, hands: &Hands, wait: &dyn Fn(Duration) -> bool) -> Result<bool, Trouble> {
    hands.go(at, None)?;
    if let Hands::Real(_) = hands {
        // Some games count only how far the mouse moves, and a jump has no
        // length: one step away and back, then the very place again.
        for input in nudge() {
            send(input)?;
        }
        hands.go(at, None)?;
        return Ok(wait(ARRIVED));
    }
    Ok(wait(ARRIVED_APART))
}

/// Who presses. Places are counted as the macro counts them.
enum Hands {
    /// The user's own mouse and keyboard, over this window if there is one.
    Real(Option<Window>),
    /// Messages to a window, with a pointer that only it knows.
    Apart {
        window: Window,
        pointer: Cell<Point>,
    },
}

impl Hands {
    fn apart(window: Window) -> Self {
        Hands::Apart {
            window,
            pointer: Cell::default(),
        }
    }

    /// The program is still open, and in front if it has to be: what is meant
    /// for it never lands on another.
    fn can_go_on(&self) -> bool {
        match self {
            Hands::Real(None) => true,
            Hands::Real(Some(window)) => window.is_front(),
            Hands::Apart { window, .. } => window.is_open(),
        }
    }

    fn here(&self) -> Point {
        let real = || {
            let mut point = POINT::default();
            // SAFETY: writes one point.
            let _ = unsafe { GetCursorPos(&mut point) };
            Point {
                x: point.x,
                y: point.y,
            }
        };
        match self {
            Hands::Real(None) => real(),
            Hands::Real(Some(window)) => window.inside(real()),
            Hands::Apart { pointer, .. } => pointer.get(),
        }
    }

    fn go(&self, place: Point, held: Option<Button>) -> Result<(), Trouble> {
        match self {
            Hands::Real(window) => {
                let place = window.map_or(place, |window| window.on_screen(place));
                send(moved(place, screens()))
            }
            Hands::Apart { window, pointer } => {
                pointer.set(place);
                window.go(place, held)
            }
        }
    }

    /// `again`: as the second of a double click. Windows counts the real ones.
    fn button(&self, button: Button, down: bool, again: bool, place: Point) -> Result<(), Trouble> {
        match self {
            // SAFETY: only asks whether the two buttons are exchanged.
            Hands::Real(_) => send(pressed(button, down, unsafe {
                GetSystemMetrics(SM_SWAPBUTTON) != 0
            })),
            Hands::Apart { window, .. } => window.button(button, down, again, place),
        }
    }

    fn wheel(&self, away: bool, place: Point) -> Result<(), Trouble> {
        match self {
            Hands::Real(_) => send(mouse(MOUSEINPUT {
                mouseData: if away { 120 } else { -120i32 as u32 },
                dwFlags: MOUSEEVENTF_WHEEL,
                ..Default::default()
            })),
            Hands::Apart { window, .. } => window.wheel(away, place),
        }
    }

    fn key(&self, key: Key, down: bool) -> Result<(), Trouble> {
        match self {
            Hands::Real(_) => send(typed(key, down)),
            Hands::Apart { window, .. } => window.key(key, down),
        }
    }
}

/// The corner and the size of all the screens together.
fn screens() -> (Point, (i32, i32)) {
    // SAFETY: only asks for numbers.
    unsafe {
        let corner = Point {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
        };
        let size = (
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        );
        (corner, size)
    }
}

fn mouse(mi: MOUSEINPUT) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi },
    }
}

/// Windows wants a place as a part of the screens, out of 65536: the smallest
/// one that falls on the pixel.
fn moved(place: Point, (corner, (width, height)): (Point, (i32, i32))) -> INPUT {
    let part = |at: i32, of: i32| {
        let (at, of) = (
            i64::from(at.clamp(0, (of - 1).max(0))),
            i64::from(of.max(1)),
        );
        ((at * 65536 + of - 1) / of) as i32
    };
    mouse(MOUSEINPUT {
        dx: part(place.x - corner.x, width),
        dy: part(place.y - corner.y, height),
        dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        ..Default::default()
    })
}

/// The smallest movement of a mouse, and back.
fn nudge() -> [INPUT; 2] {
    [1, -1].map(|dx| {
        mouse(MOUSEINPUT {
            dx,
            dwFlags: MOUSEEVENTF_MOVE,
            ..Default::default()
        })
    })
}

pub(crate) fn pressed(button: Button, down: bool, exchanged: bool) -> INPUT {
    // Windows exchanges what is sent, too: it is asked for the other one.
    let button = match button {
        Button::Left if exchanged => Button::Right,
        Button::Right if exchanged => Button::Left,
        button => button,
    };
    let (goes_down, goes_up, side) = match button {
        Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        Button::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        Button::Back => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
        Button::Forward => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
    };
    mouse(MOUSEINPUT {
        mouseData: side,
        dwFlags: if down { goes_down } else { goes_up },
        ..Default::default()
    })
}

pub(crate) fn typed(key: Key, down: bool) -> INPUT {
    if key == PAUSE {
        // Its place is two keys together: Windows takes it by name.
        let flags = if down {
            Default::default()
        } else {
            KEYEVENTF_KEYUP
        };
        return INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_PAUSE,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
    }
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

/// Windows refuses it when the PC is locked.
pub(crate) fn send(input: INPUT) -> Result<(), Trouble> {
    // SAFETY: one whole structure of the size given.
    if unsafe { SendInput(&[input], size_of::<INPUT>() as i32) } == 1 {
        Ok(())
    } else {
        let error = windows::core::Error::from_thread();
        Err(Trouble::Failed(error.message()))
    }
}

/// The real mouse and keyboard are never used here: they belong to who runs
/// the tests.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::program_window::test_window;
    use afla_core::macros::{Stroke, Target};

    const HERE: Point = Point { x: 20, y: 30 };
    const THERE: Point = Point { x: 120, y: 80 };

    fn acting(acts: &[Act]) -> Macro {
        Macro {
            strokes: (acts.iter())
                .map(|act| Stroke {
                    act: *act,
                    wait_ms: 0,
                })
                .collect(),
            ..Default::default()
        }
    }

    fn double(at: Option<Point>) -> Act {
        Act::Click {
            click: Button::Left,
            times: 2,
            hold_ms: 10,
            at,
        }
    }

    #[test]
    fn a_macro_plays_in_a_window_by_messages_only() {
        let window = test_window::new();
        let hands = Hands::apart(window);
        let one = acting(&[
            double(Some(HERE)),
            Act::Drag {
                drag: Button::Left,
                from: HERE,
                to: THERE,
                ms: 50,
            },
            Act::Wheel {
                wheel: 2,
                at: Some(HERE),
            },
        ]);
        perform(&one, 1, &hands, &|_| true).unwrap();
        let told = test_window::told();
        let place = |at: Point| (at.x | at.y << 16) as isize;
        let kinds: Vec<u32> = told.iter().map(|one| one.0).collect();
        assert_eq!(
            kinds[..6],
            [
                WM_MOUSEMOVE,
                WM_LBUTTONDOWN,
                WM_LBUTTONUP,
                WM_LBUTTONDBLCLK,
                WM_LBUTTONUP,
                WM_MOUSEMOVE
            ]
        );
        // It drags with the button down, in small moves, and ends in place.
        let up = kinds
            .iter()
            .rposition(|kind| *kind == WM_LBUTTONUP)
            .unwrap();
        assert_eq!(told[6], (WM_LBUTTONDOWN, 1, place(HERE)));
        assert_eq!(told[up - 1], (WM_MOUSEMOVE, 1, place(THERE)));
        assert!(up - 7 > 3);
        assert_eq!(told[up], (WM_LBUTTONUP, 0, place(THERE)));
        assert_eq!(
            kinds[up + 1..],
            [WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOUSEWHEEL]
        );
        test_window::close(window);
    }

    #[test]
    fn a_macro_that_is_stopped_lets_everything_go() {
        let window = test_window::new();
        let hands = Hands::apart(window);
        let key = Act::Key {
            key: 0x1e,
            down: true,
        };
        let one = acting(&[key, double(Some(HERE))]);
        // Told to stop with the key and the button down.
        let left = Cell::new(3);
        let wait = |_| {
            left.set(left.get() - 1);
            left.get() >= 0
        };
        perform(&one, u32::MAX, &hands, &wait).unwrap();
        let kinds: Vec<u32> = test_window::told().iter().map(|one| one.0).collect();
        assert_eq!(
            kinds,
            [
                WM_KEYDOWN,
                WM_MOUSEMOVE,
                WM_LBUTTONDOWN,
                WM_KEYUP,
                WM_LBUTTONUP
            ]
        );
        test_window::close(window);
    }

    #[test]
    fn the_real_pointer_lands_on_the_very_pixel() {
        let corner = Point { x: -1920, y: -40 };
        let size = (1920 + 2560, 1480);
        for x in [-1920, -1919, -1, 0, 1, 777, 2558, 2559] {
            let input = moved(Point { x, y: 0 }, (corner, size));
            // SAFETY: `moved` fills this side of the union.
            let mi = unsafe { input.Anonymous.mi };
            let lands = (i64::from(mi.dx) * i64::from(size.0) / 65536) as i32 + corner.x;
            assert_eq!(lands, x);
        }
        // A place that is no longer on any screen stays at the edge.
        let far = Point { x: 9000, y: 9000 };
        // SAFETY: as above.
        let mi = unsafe { moved(far, (corner, size)).Anonymous.mi };
        assert!(mi.dx < 65536 && mi.dy < 65536);
    }

    #[test]
    fn exchanged_buttons_are_asked_for_by_what_they_do() {
        // SAFETY: `pressed` fills this side of the union.
        let flags =
            |button, exchanged| unsafe { pressed(button, true, exchanged).Anonymous.mi.dwFlags };
        assert_eq!(flags(Button::Left, false), MOUSEEVENTF_LEFTDOWN);
        assert_eq!(flags(Button::Left, true), MOUSEEVENTF_RIGHTDOWN);
        assert_eq!(flags(Button::Back, true), MOUSEEVENTF_XDOWN);
    }

    #[test]
    fn a_macro_answers_only_while_its_program_is_in_front() {
        let aimed = |file: &str, way| Macro {
            target: Some(Target {
                file: file.into(),
                way,
                ..Default::default()
            }),
            ..Default::default()
        };
        let all = [
            Macro::default(),
            aimed(r"C:\a\one.exe", Way::Front),
            aimed(r"C:\a\two.exe", Way::Front),
            aimed(r"C:\a\two.exe", Way::Window),
        ];
        let places = |front: Option<&str>| -> Vec<usize> {
            let live = live(&all, &[false; 4], front.map(Path::new));
            live.into_iter().map(|one| one.at).collect()
        };
        assert_eq!(places(Some(r"D:\other\ONE.exe")), [0, 1, 3]);
        assert_eq!(places(Some(r"C:\a\two.exe")), [0, 2, 3]);
        assert_eq!(places(None), [0, 3]);
    }

    #[test]
    fn a_shortcut_that_stops_has_a_number_of_its_own() {
        let f = |key| Trigger {
            key,
            ..Default::default()
        };
        let mut all = vec![Macro::default(); 3];
        for (at, one) in all.iter_mut().enumerate() {
            one.trigger = f(0x3b + at as Key);
        }
        all[1].stop = Some(f(0x44));
        let one = |at, stops| Shortcut { at, stops };
        // The third one rests: neither of its shortcuts is asked for.
        let live = Vec::from_iter(live(&all, &[false, false, true], None));
        assert_eq!(live, [one(0, false), one(1, false), one(1, true)]);
        let numbers: Vec<usize> = live.iter().map(|one| one.number()).collect();
        assert_eq!(numbers, [0, 2, 3]);
        for one in live {
            assert_eq!(Shortcut::of_number(one.number()), one);
        }
        assert_eq!(one(1, true).trigger(&all), f(0x44));
        assert_eq!(one(1, false).trigger(&all), f(0x3c));
    }

    /// Without shortcuts or hands: only who stops whom.
    #[test]
    fn a_macro_with_its_own_stop_is_stopped_only_by_it() {
        let stage = |stop| {
            let mut one = Macro {
                stop,
                ..Default::default()
            };
            one.trigger.key = 0x3b;
            let stage = Stage {
                macros: vec![one],
                rests: vec![false],
                seats: vec![Seat::default()],
                over: AtomicBool::new(false),
            };
            stage.seats[0].playing.store(true, Ordering::Relaxed);
            Arc::new(stage)
        };
        let stops = |stage: &Arc<Stage>, by| {
            stage.seats[0].stop.store(false, Ordering::Relaxed);
            press(stage, 0, by);
            stage.seats[0].stop.load(Ordering::Relaxed)
        };
        let same = stage(None);
        assert!(stops(&same, By::Start) && stops(&same, By::Page));
        let own = stage(Some(Trigger {
            key: 0x3c,
            ..Default::default()
        }));
        assert!(!stops(&own, By::Start));
        assert!(stops(&own, By::Stop) && stops(&own, By::Page));
        // Another program has that shortcut: there must be a way to stop.
        own.seats[0].stop_taken.store(true, Ordering::Relaxed);
        assert!(stops(&own, By::Start));
    }

    #[test]
    fn the_pointer_moves_a_little_and_comes_back() {
        let moves = nudge().map(|input| {
            // SAFETY: `nudge` fills this side of the union.
            let mi = unsafe { input.Anonymous.mi };
            assert_eq!(mi.dwFlags, MOUSEEVENTF_MOVE);
            (mi.dx, mi.dy)
        });
        assert_eq!(moves, [(1, 0), (-1, 0)]);
    }

    #[test]
    fn a_stroke_goes_back_as_it_came() {
        let sent = |key, down| {
            // SAFETY: `typed` fills this side of the union.
            let ki = unsafe { typed(key, down).Anonymous.ki };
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
            (0x402, VK_MBUTTON),
            (0x403, VK_XBUTTON1),
            (0x404, VK_XBUTTON2),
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
        let player = Player::start(&Macros::default()).unwrap();
        assert!(player.doing().is_empty());
        drop(player);
    }

    /// A macro for a program that isn't there: no shortcut is taken, and
    /// starting it by hand says why it can't.
    #[test]
    fn a_macro_says_why_it_did_not_play() {
        let mut one = acting(&[double(Some(HERE))]);
        one.target = Some(Target {
            file: r"C:\no\such.exe".into(),
            ..Default::default()
        });
        one.trigger.key = 0x3b;
        let all = Macros {
            on: true,
            list: vec![one],
        };
        let player = Player::start(&all).unwrap();
        player.press(0);
        let limit = Instant::now() + Duration::from_secs(5);
        while player.doing()[0].trouble.is_none() && Instant::now() < limit {
            std::thread::sleep(SLICE);
        }
        assert_eq!(player.doing()[0].trouble, Some(Trouble::NotOpen));
        drop(player);
    }

    /// A pretend game, a window of the test on the second screen: it hears the
    /// keys and the mouse in the three ways games do. Real keys and the real
    /// pointer: run it alone, with nobody at the PC.
    #[test]
    #[ignore = "presses real keys, moves the pointer and comes in front"]
    fn a_game_sees_all_of_a_macro() {
        use crate::input::{Usage, each, raw, register};
        use afla_core::input::What;
        use windows::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
        };
        use windows::Win32::UI::Input::{HRAWINPUT, RAWINPUTDEVICE_FLAGS, RIM_TYPEKEYBOARD};

        const KEYS: Usage = (1, 6, RAWINPUTDEVICE_FLAGS(0));
        const MOUSE: Usage = (1, 2, RAWINPUTDEVICE_FLAGS(0));
        const TIMES: u32 = 3;
        // What Windows calls each key a game asks about, and its place.
        const ASKED: [(VIRTUAL_KEY, Key); 7] = [
            (VK_W, 0x11),
            (VK_D, 0x20),
            (VK_LCONTROL, 0x1d),
            (VK_RSHIFT, 0x36),
            (VK_K, 0x25),
            (VK_UP, 0x148),
            (VK_RETURN, 0x11c),
        ];
        const FAR: Point = Point { x: 250, y: 150 };

        // SAFETY: only this process, before its first window.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }
            .unwrap();
        let window = test_window::make();
        let mut before = POINT::default();
        // SAFETY: the window made above and one point.
        unsafe {
            let (x, y) = (GetSystemMetrics(SM_CXSCREEN) + 200, 200);
            let _ = GetCursorPos(&mut before);
            SetWindowLongW(window.hwnd(), GWL_EXSTYLE, 0);
            SetWindowPos(
                window.hwnd(),
                Some(HWND_TOPMOST),
                x,
                y,
                300,
                200,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            )
            .unwrap();
        }
        // Windows lets a program come in front by itself only at times: a click
        // on it always does.
        send(moved(window.on_screen(FAR), screens())).unwrap();
        for down in [true, false] {
            test_window::told();
            std::thread::sleep(ARRIVED);
            send(pressed(Button::Left, down, false)).unwrap();
        }
        let limit = Instant::now() + Duration::from_secs(1);
        while !window.is_front() && Instant::now() < limit {
            test_window::told();
            std::thread::sleep(SLICE);
        }
        std::thread::sleep(ARRIVED);
        test_window::told();
        assert!(window.is_front(), "it must be in front");
        register(KEYS, Some(window.hwnd())).unwrap();
        register(MOUSE, Some(window.hwnd())).unwrap();

        // Two presses in a row that last nothing, a key held, a combination, two
        // extended keys, and one time after the other without a pause.
        let key = |key, down, wait_ms| Stroke::key(key, down, wait_ms);
        let mut strokes = vec![
            key(0x11, true, 0),
            key(0x11, false, 0),
            key(0x11, true, 0),
            key(0x11, false, 0),
            key(0x20, true, 50),
            key(0x20, false, 300),
            key(0x1d, true, 50),
            key(0x36, true, 0),
            key(0x25, true, 0),
            key(0x25, false, 50),
            key(0x36, false, 0),
            key(0x1d, false, 0),
            key(0x148, true, 0),
            key(0x148, false, 0),
            key(0x11c, true, 0),
            key(0x11c, false, 0),
        ];
        let keys: Vec<(Key, bool)> = (strokes.iter())
            .filter_map(|one| match one.act {
                Act::Key { key, down } => Some((key, down)),
                _ => None,
            })
            .collect();
        let click = |click, at| Act::Click {
            click,
            times: 1,
            hold_ms: 10,
            at: Some(at),
        };
        for act in [
            click(Button::Left, HERE),
            double(Some(THERE)),
            click(Button::Right, HERE),
            Act::Drag {
                drag: Button::Left,
                from: HERE,
                to: FAR,
                ms: 100,
            },
            Act::Move { go: THERE, ms: 100 },
            Act::Wheel {
                wheel: -2,
                at: Some(HERE),
            },
        ] {
            strokes.push(Stroke { act, wait_ms: 0 });
        }
        let all = Macros {
            on: true,
            list: vec![Macro {
                trigger: Trigger {
                    key: 0x43,
                    ctrl: true,
                    alt: true,
                    shift: false,
                },
                repeat: Repeat::Times(TIMES),
                strokes,
                target: Some(Target {
                    file: std::env::current_exe().unwrap(),
                    ..Default::default()
                }),
                ..Default::default()
            }],
        };
        assert_eq!(all.rests(0), None);

        // The third way: what is down now, once a frame, and where the pointer is.
        let over = Arc::new(AtomicBool::new(false));
        let looking = std::thread::spawn({
            let over = over.clone();
            move || {
                let mut looks: Vec<(BTreeSet<u16>, Point)> = Vec::new();
                while !over.load(Ordering::Relaxed) {
                    let buttons = [VK_LBUTTON, VK_RBUTTON];
                    let all = ASKED.iter().map(|one| one.0).chain(buttons);
                    let down = all.filter(|key| is_down(*key)).map(|key| key.0).collect();
                    let place = window.inside(Hands::Real(None).here());
                    if looks.last().is_none_or(|(was, _)| *was != down) {
                        looks.push((down, place));
                    }
                    std::thread::sleep(Duration::from_millis(16));
                }
                looks
            }
        });

        let player = Player::start(&all).unwrap();
        player.press(0);
        let (mut told, mut mouse) = (Vec::new(), Vec::new());
        let (mut from_device, mut moves, mut buttons) = (Vec::new(), 0, Vec::new());
        let mut message = MSG::default();
        let limit = Instant::now() + Duration::from_secs(20);
        let mut quiet = Instant::now();
        while quiet.elapsed() < Duration::from_millis(300) && Instant::now() < limit {
            if player.doing()[0].playing {
                quiet = Instant::now();
            }
            // SAFETY: the messages of this thread's own window.
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                let about = message.lParam.0;
                match message.message {
                    WM_KEYDOWN | WM_KEYUP => {
                        let extended = if about >> 24 & 1 == 1 { EXTENDED } else { 0 };
                        let place = (about >> 16) as Key & 0x7f | extended;
                        told.push((place, message.message == WM_KEYDOWN));
                    }
                    WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP => {
                        let place = Point {
                            x: i32::from(about as i16),
                            y: i32::from((about >> 16) as i16),
                        };
                        mouse.push((message.message, place));
                    }
                    WM_MOUSEWHEEL => mouse.push((WM_MOUSEWHEEL, HERE)),
                    WM_INPUT => {
                        let input = raw(HRAWINPUT(about as *mut _)).unwrap().known;
                        if input.header.dwType == RIM_TYPEKEYBOARD.0 {
                            // SAFETY: the type says which part Windows filled.
                            let one = unsafe { input.data.keyboard };
                            let extended = if one.Flags & 2 != 0 { EXTENDED } else { 0 };
                            from_device.push((one.MakeCode | extended, one.Flags & 1 == 0));
                        }
                        each(&input, |what| match what {
                            What::Move { .. } => moves += 1,
                            what => buttons.push(what),
                        });
                    }
                    _ => {}
                }
                // SAFETY: as above.
                unsafe { DispatchMessageW(&message) };
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let doing = player.doing()[0].clone();
        drop(player);
        over.store(true, Ordering::Relaxed);
        let looks = looking.join().unwrap();
        // SAFETY: puts the pointer back.
        let _ = unsafe { SetCursorPos(before.x, before.y) };
        let _ = (register(KEYS, None), register(MOUSE, None));
        test_window::close(window);

        println!("{doing:?}\nmessages {told:x?}\nraw {from_device:x?}");
        println!("mouse {mouse:?}\nraw {buttons:?}, {moves} moves\nlooks {looks:x?}");
        assert_eq!(doing.trouble, None);
        let keys = keys.repeat(TIMES as usize);
        assert_eq!(told, keys, "by messages");
        assert_eq!(from_device, keys, "by raw input");
        let presses = |key: VIRTUAL_KEY| {
            let down = |one: &(BTreeSet<u16>, Point)| one.0.contains(&key.0);
            (looks.windows(2))
                .filter(|two| !down(&two[0]) && down(&two[1]))
                .count()
        };
        for (key, place) in ASKED {
            let wanted = keys.iter().filter(|one| **one == (place, true)).count();
            assert_eq!(presses(key), wanted, "once a frame, {place:x}");
        }
        let together = [VK_LCONTROL, VK_RSHIFT, VK_K].map(|key| key.0);
        let whole = |one: &&(BTreeSet<u16>, Point)| together.iter().all(|key| one.0.contains(key));
        assert_eq!(looks.iter().filter(whole).count(), TIMES as usize);

        let clicks = [
            (WM_LBUTTONDOWN, HERE),
            (WM_LBUTTONUP, HERE),
            (WM_LBUTTONDOWN, THERE),
            (WM_LBUTTONUP, THERE),
            (WM_LBUTTONDOWN, THERE),
            (WM_LBUTTONUP, THERE),
            (WM_RBUTTONDOWN, HERE),
            (WM_RBUTTONUP, HERE),
            (WM_LBUTTONDOWN, HERE),
            (WM_LBUTTONUP, FAR),
            (WM_MOUSEWHEEL, HERE),
            (WM_MOUSEWHEEL, HERE),
        ]
        .repeat(TIMES as usize);
        assert_eq!(mouse, clicks, "by messages");
        assert_eq!(buttons.len(), clicks.len(), "by raw input");
        assert!(moves > 0);
        assert_eq!(presses(VK_LBUTTON), 4 * TIMES as usize, "once a frame");
        assert_eq!(presses(VK_RBUTTON), TIMES as usize, "once a frame");
        let pressed_at: Vec<Point> = (looks.windows(2))
            .filter(|two| two[0].0.is_empty() && two[1].0.contains(&VK_LBUTTON.0))
            .map(|two| two[1].1)
            .collect();
        let wanted = [HERE, THERE, THERE, HERE].repeat(TIMES as usize);
        assert_eq!(pressed_at, wanted, "where the pointer is at a click");
    }
}
