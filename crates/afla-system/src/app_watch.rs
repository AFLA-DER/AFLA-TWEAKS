//! Tells when an app opens and closes, and when a shortcut is pressed, for a
//! measurement of Live monitor made while the app is open.

use std::sync::mpsc;

use afla_core::app_measure::{Seen, Watched};
use afla_core::macros::Trigger;
use afla_core::mouse_profiles::is_program;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::mouse_watch::Programs;

/// How often the open programs are looked at.
const EVERY_MS: u32 = 1000;
/// The number of the shortcut on its thread.
const KEY: usize = 0;

/// Watches until it is dropped; the shortcut is free again then.
pub struct AppWatch {
    thread: u32,
    waiting: Option<std::thread::JoinHandle<()>>,
}

impl AppWatch {
    /// `say` is called from another thread.
    pub fn start(app: Watched, key: Trigger, say: impl Fn(Seen) + Send + 'static) -> Option<Self> {
        let (ready, started) = mpsc::channel();
        let waiting = std::thread::Builder::new()
            .name("app-watch".into())
            .spawn(move || watch(&app, key, &ready, &say))
            .ok()?;
        Some(Self {
            thread: started.recv().ok()?,
            waiting: Some(waiting),
        })
    }
}

impl Drop for AppWatch {
    fn drop(&mut self) {
        // SAFETY: a message without addresses, for a thread of the app that
        // has its queue.
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(waiting) = self.waiting.take() {
            let _ = waiting.join();
        }
    }
}

/// A sound of Windows: with a game in front nothing on the screen says that
/// the shortcut was heard.
pub fn beep(done: bool) {
    let which = if done { MB_OK } else { MB_ICONWARNING };
    // SAFETY: only plays a sound, without waiting for it.
    let _ = unsafe { MessageBeep(which) };
}

fn watch(app: &Watched, key: Trigger, ready: &mpsc::Sender<u32>, say: &dyn Fn(Seen)) {
    let mut programs = Programs::default();
    let mut open = None;
    // How it is now comes at once, then only what changes.
    let mut look = || {
        programs.look();
        let now = programs.has(|file| is_program(file, &app.file, app.folder));
        if open.replace(now) != Some(now) {
            say(if now { Seen::Opened } else { Seen::Closed });
        }
    };
    let mut message = MSG::default();
    // SAFETY: the shortcut and the timer belong to this thread, which has its
    // own queue from the first look at it, and go away with it.
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let _ = ready.send(GetCurrentThreadId());
        if !crate::macro_player::register(KEY, key) {
            say(Seen::Taken);
        }
        look();
        let timer = SetTimer(None, 0, EVERY_MS, None);
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            match message.message {
                WM_HOTKEY => say(Seen::Pressed),
                WM_TIMER => look(),
                _ => {}
            }
        }
        let _ = KillTimer(None, timer);
        let _ = UnregisterHotKey(None, KEY as i32);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn an_open_app_is_seen_at_once_and_the_watch_ends() {
        let (say, said) = mpsc::channel();
        let own = Watched {
            name: String::new(),
            file: std::env::current_exe().unwrap(),
            folder: false,
        };
        // Not a key: nothing is taken from the user's keyboard.
        let watch = AppWatch::start(own, Trigger::default(), move |seen| {
            let _ = say.send(seen);
        });
        assert!(watch.is_some());
        let mut heard = std::iter::from_fn(|| said.recv_timeout(Duration::from_secs(5)).ok());
        let open = heard.find(|seen| *seen != Seen::Taken);
        assert_eq!(open, Some(Seen::Opened));
        drop(watch);
        assert!(said.recv().is_err());
    }
}
