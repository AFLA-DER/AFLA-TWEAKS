//! The whole keyboard for the desktop's window: Start, Alt + Tab and every
//! other shortcut of Windows go to Linux instead. Its button asks for it, and
//! Ctrl + Alt + Enter gives the keyboard back.
//!
//! The keys are kept only while that window is in front and Linux answers each
//! one. Here Windows is only asked things that answer at once: what could wait
//! for Linux is on other threads.

use std::io::Write;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use afla_core::input::{Event, What};
use afla_core::linux_keys::{Goes, Typing};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetForegroundWindow, IsWindow};
use windows::core::{HSTRING, PCWSTR};

use crate::key_ear::KeyEar;

/// How often the keys heard go to Linux.
const TURN: Duration = Duration::from_millis(3);

/// Follows the desktop's window until it closes, on a thread of its own.
pub(super) fn follow(name: &str, title: String) {
    let name = name.to_string();
    let _ = std::thread::Builder::new()
        .name("linux keys".into())
        .spawn(move || {
            let words = [("way", include_str!("keys.py"))];
            let text = "exec python3 -c \"$way\"\n";
            let Ok((mut child, input, said)) = super::begin(&name, false, &words, text) else {
                return;
            };
            serve(&Screen(HSTRING::from(title)), &writer(input), &said);
            let _ = child.kill();
            let _ = child.wait();
        });
}

/// Writes to Linux on a thread of its own: it may be stuck. Once the pipe is
/// broken nothing more can be sent.
fn writer(mut input: impl Write + Send + 'static) -> Sender<String> {
    let (send, words) = channel::<String>();
    std::thread::spawn(move || {
        for word in words {
            if input.write_all(format!("{word}\n").as_bytes()).is_err() || input.flush().is_err() {
                break;
            }
        }
    });
    send
}

/// What is asked of Windows; made up in the tests.
trait Windows {
    /// While there is one, the keys are Linux's.
    type Ear;
    /// The desktop's window, when it is the one in front.
    fn front(&self) -> Option<isize>;
    fn open(&self, window: isize) -> bool;
    /// No key is down: one pressed before would come up only for Linux, and
    /// stay down for Windows.
    fn hands_off(&self) -> bool;
    fn hear(&self, window: isize, since: Instant) -> Result<Self::Ear, String>;
    fn heard(&self, ear: &Self::Ear) -> Vec<Event>;
}

/// The window with this title.
struct Screen(HSTRING);

impl Windows for Screen {
    type Ear = KeyEar;

    fn front(&self) -> Option<isize> {
        // SAFETY: only asks which windows they are.
        unsafe {
            let window = FindWindowW(PCWSTR::null(), &self.0).ok()?;
            (GetForegroundWindow() == window).then_some(window.0 as isize)
        }
    }

    fn open(&self, window: isize) -> bool {
        // SAFETY: only asks whether it is still there.
        unsafe { IsWindow(Some(HWND(window as *mut _))) }.as_bool()
    }

    fn hands_off(&self) -> bool {
        // After the mouse's buttons.
        // SAFETY: plain numbers.
        (8..255).all(|key| unsafe { GetAsyncKeyState(key) } >= 0)
    }

    fn hear(&self, window: isize, since: Instant) -> Result<KeyEar, String> {
        KeyEar::open(window, since)
    }

    fn heard(&self, ear: &KeyEar) -> Vec<Event> {
        ear.heard()
    }
}

/// Waits for the window's button, as long as Linux is there.
fn serve(windows: &impl Windows, to: &Sender<String>, said: &Receiver<String>) {
    while let Ok(word) = said.recv() {
        if word == "enter"
            && let Some(window) = windows.front()
        {
            hold(windows, window, to, said);
            // The window takes its place back, and every key comes up.
            let _ = to.send("off".into());
        }
    }
}

/// Gives the keyboard to Linux until the shortcut, or until something of it is
/// not there any more. The keys are free as soon as this returns.
fn hold(windows: &impl Windows, window: isize, to: &Sender<String>, said: &Receiver<String>) {
    let since = Instant::now();
    let mut typing = Typing::default();
    let mut ear = None;
    if to.send("on".into()).is_err() {
        return;
    }
    while windows.open(window) {
        loop {
            match said.try_recv() {
                Ok(word) if word == "ok" => typing.answered(),
                // It left the full screen by itself.
                Ok(word) if word == "leave" => return,
                Ok(_) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if typing.stuck(since.elapsed()) {
            return;
        }
        if windows.front() != Some(window) {
            if ear.take().is_some() {
                typing.let_go();
                if to.send("up".into()).is_err() {
                    return;
                }
            }
        } else if ear.is_none() && windows.hands_off() {
            match windows.hear(window, since) {
                Ok(one) => ear = Some(one),
                Err(_) => return,
            }
        }
        for event in ear.iter().flat_map(|ear| windows.heard(ear)) {
            let What::Key { key, down } = event.what else {
                continue;
            };
            let word = match typing.hear(key, down, event.at) {
                Some(Goes::There(code, true)) => format!("+{code}"),
                Some(Goes::There(code, false)) => format!("-{code}"),
                Some(Goes::Back) => return,
                None => continue,
            };
            if to.send(word).is_err() {
                return;
            }
        }
        std::thread::sleep(TURN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use afla_core::input::EXTENDED;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    const CTRL: u16 = 0x1d;
    const ALT: u16 = 0x38;
    const ENTER: u16 = 0x1c;
    const TAB: u16 = 0x0f;
    const WINDOWS: u16 = 0x5b | EXTENDED;

    /// A window and a keyboard that do one thing at each look, in this order;
    /// after the last one Linux ends.
    struct Made {
        does: RefCell<std::vec::IntoIter<Does>>,
        front: Cell<bool>,
        open: Cell<bool>,
        hands_off: Cell<bool>,
        keys: RefCell<Vec<Event>>,
        /// How many hold the keys now, and how many did.
        ears: Rc<Cell<usize>>,
        opened: Cell<usize>,
        linux: RefCell<Option<Sender<String>>>,
        /// Whether Linux answers.
        answers: Cell<bool>,
        asked: Receiver<String>,
        seen: RefCell<Vec<String>>,
    }

    #[derive(Clone, Copy)]
    enum Does {
        Key(u16, bool),
        Front(bool),
        HandsOff(bool),
        Close,
        Says(&'static str),
        Silent,
        Waits(Duration),
        /// How many hold the keys.
        Held(usize),
    }
    use Does::*;

    struct Ear(Rc<Cell<usize>>);

    impl Drop for Ear {
        fn drop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }

    impl Made {
        fn read(&self) {
            for word in self.asked.try_iter() {
                let key = word.starts_with(['+', '-']);
                if key && self.answers.get() {
                    self.say("ok");
                }
                self.seen.borrow_mut().push(word);
            }
        }

        fn say(&self, word: &str) {
            if let Some(linux) = self.linux.borrow().as_ref() {
                let _ = linux.send(word.into());
            }
        }
    }

    impl Windows for Made {
        type Ear = Ear;

        fn front(&self) -> Option<isize> {
            self.front.get().then_some(1)
        }

        /// The first thing asked at each turn.
        fn open(&self, _: isize) -> bool {
            self.read();
            match self.does.borrow_mut().next() {
                Some(Key(key, down)) => self.keys.borrow_mut().push(Event {
                    at: Duration::ZERO,
                    what: What::Key { key, down },
                }),
                Some(Front(front)) => self.front.set(front),
                Some(HandsOff(off)) => self.hands_off.set(off),
                Some(Close) => self.open.set(false),
                Some(Says(word)) => self.say(word),
                Some(Silent) => self.answers.set(false),
                Some(Waits(long)) => std::thread::sleep(long),
                Some(Held(count)) => assert_eq!(self.ears.get(), count),
                None => _ = self.linux.take(),
            }
            self.open.get()
        }

        fn hands_off(&self) -> bool {
            self.hands_off.get()
        }

        fn hear(&self, _: isize, _: Instant) -> Result<Ear, String> {
            self.ears.set(self.ears.get() + 1);
            self.opened.set(self.opened.get() + 1);
            Ok(Ear(self.ears.clone()))
        }

        fn heard(&self, _: &Ear) -> Vec<Event> {
            self.keys.take()
        }
    }

    /// Presses the button, does all this and says what reached Linux; the
    /// keyboard is free at the end, whatever happened.
    fn after(does: &[Does]) -> (Vec<String>, usize) {
        let (to, asked) = channel();
        let (linux, said) = channel();
        linux.send("enter".into()).unwrap();
        let made = Made {
            does: RefCell::new(does.to_vec().into_iter()),
            front: Cell::new(true),
            open: Cell::new(true),
            hands_off: Cell::new(true),
            keys: Default::default(),
            ears: Default::default(),
            opened: Default::default(),
            linux: RefCell::new(Some(linux)),
            answers: Cell::new(true),
            asked,
            seen: Default::default(),
        };
        let window = made.front();
        assert_eq!(said.recv().as_deref(), Ok("enter"));
        hold(&made, window.unwrap(), &to, &said);
        made.read();
        assert_eq!(made.ears.get(), 0, "the keyboard is not free");
        (made.seen.take(), made.opened.get())
    }

    #[test]
    fn windows_own_shortcuts_go_to_linux() {
        let (seen, _) = after(&[
            Held(0),
            Held(1),
            Key(WINDOWS, true),
            Key(WINDOWS, false),
            Key(ALT, true),
            Key(TAB, true),
            Key(TAB, false),
            Key(ALT, false),
            Held(1),
        ]);
        let all = ["on", "+125", "-125", "+56", "+15", "-15", "-56"];
        assert_eq!(seen, all);
    }

    #[test]
    fn the_shortcut_gives_the_keyboard_back_with_linux_stuck_too() {
        let (seen, _) = after(&[
            Held(0),
            Silent,
            Key(CTRL, true),
            Key(ALT, true),
            Key(ENTER, true),
            Key(WINDOWS, true),
        ]);
        assert_eq!(seen, ["on", "+29", "+56"]);
    }

    #[test]
    fn behind_another_window_the_keyboard_is_free() {
        let (seen, opened) = after(&[
            Held(0),
            Key(CTRL, true),
            Front(false),
            Held(0),
            Front(true),
            Held(1),
            // Its press was let go of when the window went behind.
            Key(CTRL, false),
            Key(TAB, true),
            Held(1),
        ]);
        assert_eq!(seen, ["on", "+29", "up", "+15"]);
        assert_eq!(opened, 2);
    }

    #[test]
    fn with_a_key_down_it_waits_for_it_to_come_up() {
        let (_, opened) = after(&[HandsOff(false), Held(0), Held(0), HandsOff(true), Held(1)]);
        assert_eq!(opened, 1);
    }

    #[test]
    fn without_an_answer_the_keyboard_comes_back() {
        let long = Waits(Duration::from_millis(600));
        let (seen, _) = after(&[Held(0), Silent, Key(TAB, true), long, Key(WINDOWS, true)]);
        assert_eq!(seen, ["on", "+15"]);
        // Slow, but it answers.
        let (seen, _) = after(&[
            Held(0),
            Key(TAB, true),
            Held(1),
            long,
            Key(TAB, false),
            Held(1),
        ]);
        assert_eq!(seen, ["on", "+15", "-15"]);
    }

    #[test]
    fn it_ends_with_the_window_and_when_linux_says_so() {
        for end in [Close, Says("leave")] {
            let (seen, _) = after(&[Held(0), Held(1), end, Key(TAB, true), Key(TAB, false)]);
            assert_eq!(seen, ["on"]);
        }
    }

    /// `after` ends Linux while it holds the keys, each time. Here the other
    /// half of the pipe breaks.
    #[test]
    fn a_broken_pipe_gives_the_keyboard_back() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let to = writer(Broken);
        let _ = to.send("on".into());
        let end = Instant::now() + Duration::from_secs(5);
        while to.send("+15".into()).is_ok() {
            assert!(Instant::now() < end);
            std::thread::sleep(TURN);
        }
    }

    /// The pipe is full and Linux reads nothing: sending doesn't wait.
    #[test]
    fn a_stuck_pipe_makes_nobody_wait() {
        struct Stuck(Receiver<()>);
        impl Write for Stuck {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                let _ = self.0.recv();
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let (_free, stuck) = channel();
        let to = writer(Stuck(stuck));
        let began = Instant::now();
        for _ in 0..1000 {
            to.send("+15".into()).unwrap();
        }
        assert!(began.elapsed() < Duration::from_millis(200));
    }

    #[test]
    fn the_button_does_nothing_from_behind() {
        struct Behind;
        impl Windows for Behind {
            type Ear = ();
            fn front(&self) -> Option<isize> {
                None
            }
            fn open(&self, _: isize) -> bool {
                unreachable!()
            }
            fn hands_off(&self) -> bool {
                unreachable!()
            }
            fn hear(&self, _: isize, _: Instant) -> Result<(), String> {
                unreachable!()
            }
            fn heard(&self, _: &()) -> Vec<Event> {
                unreachable!()
            }
        }
        let (to, asked) = channel();
        let (linux, said) = channel();
        linux.send("enter".into()).unwrap();
        drop(linux);
        serve(&Behind, &to, &said);
        drop(to);
        assert_eq!(asked.iter().count(), 0);
    }

    /// Real keys over a small window of its own, and a Linux that only
    /// answers: run it alone, with nobody at the PC.
    #[test]
    #[ignore = "presses real keys and comes in front"]
    fn real_keys_go_to_linux_until_the_shortcut() {
        use crate::macro_player::{send, typed};
        use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::w;

        const A: u16 = 0x1e;
        const NAME: PCWSTR = w!("Keys (Test)");

        /// The letters that reached the thread of the window.
        fn letters(during: Duration) -> usize {
            let mut letters = 0;
            let end = Instant::now() + during;
            while Instant::now() < end {
                let mut message = MSG::default();
                // SAFETY: the messages of this thread.
                while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                    letters += usize::from(message.message == WM_KEYDOWN);
                    // SAFETY: as above.
                    unsafe { DispatchMessageW(&message) };
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            letters
        }
        let press = |window: HWND, keys: &[u16]| {
            // SAFETY: only asks which window it is.
            assert!(unsafe { GetForegroundWindow() } == window);
            keys.iter().for_each(|key| send(typed(*key, true)).unwrap());
            (keys.iter().rev()).for_each(|key| send(typed(*key, false)).unwrap());
            letters(Duration::from_millis(400))
        };

        // SAFETY: a window of this thread, given back.
        let window = unsafe {
            let window = CreateWindowExW(
                WS_EX_TOPMOST,
                w!("STATIC"),
                NAME,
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
            // Windows lets only who has the input come in front.
            let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
            let own = GetCurrentThreadId();
            let _ = AttachThreadInput(own, front, true);
            let _ = SetForegroundWindow(window);
            let _ = AttachThreadInput(own, front, false);
            window
        };
        letters(Duration::from_millis(300));
        assert_eq!(press(window, &[A]), 1);

        let (to, asked) = channel::<String>();
        let (linux, said) = channel::<String>();
        let app =
            std::thread::spawn(move || serve(&Screen(HSTRING::from("Keys (Test)")), &to, &said));
        linux.send("enter".into()).unwrap();
        let (tell, told) = channel();
        let answering = std::thread::spawn(move || {
            for word in asked {
                if word.starts_with(['+', '-']) {
                    let _ = linux.send("ok".into());
                }
                let over = word == "off";
                let _ = tell.send(word);
                if over {
                    break;
                }
            }
        });
        letters(Duration::from_millis(200));
        for keys in [&[WINDOWS][..], &[ALT, TAB], &[A]] {
            assert_eq!(press(window, keys), 0, "{keys:?}");
            // SAFETY: only asks which window it is.
            let front = unsafe { GetForegroundWindow() };
            let who = crate::program_window::program_with(front);
            assert!(front == window, "{keys:?}, in front is {who:?}");
        }
        assert_eq!(press(window, &[CTRL, ALT, ENTER]), 0);
        let all: Vec<String> = told.try_iter().collect();
        let expected = "on +125 -125 +56 +15 -15 -56 +30 -30 +29 +56 off";
        assert_eq!(all.join(" "), expected);
        // The keyboard is back.
        assert_eq!(press(window, &[A]), 1);
        answering.join().unwrap();
        app.join().unwrap();
        // SAFETY: as above.
        unsafe { DestroyWindow(window).unwrap() };
    }
}
