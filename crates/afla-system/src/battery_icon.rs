//! The mouse's battery by the clock: an icon of its own beside the app's, in
//! the resident, and the notices to unplug and to charge it. It puts itself
//! where it is always in view, unless the user hid it. What it shows is what
//! `mouse_watch` wrote down last; this never
//! speaks to the mouse. The drawings are in [`afla_core::battery_icon`].

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use afla_core::battery_icon::{
    Look, Notice, PICTURE_BYTES, Show, Words, draw, notice, picture_file, tip,
};
use afla_core::mouse::{Battery, Charges};
use afla_core::tray::{TIP_MAX_UNITS, TrayInput, decode_battery_msg, now_us, tooltip_units};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RegSetKeyValueW};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

use crate::installed::registry::{dword, string, subkeys};

const WM_ICON: u32 = WM_APP + 1;
/// From [`Control`]: the look changed.
const WM_LOOK: u32 = WM_APP + 2;
/// Not the app's own icon's: Windows remembers by number which ones stay in
/// view.
const ICON_ID: u32 = 2;
const EVERY_MS: u32 = 5_000;
/// While it looks for its line among Windows' icons.
const LOOKING_MS: u32 = 1_000;
const LOOKS: u8 = 30;
/// Older than this, it says nothing about now.
const OLDEST: u64 = 24 * 60 * 60;
/// Far more than a month of charges takes.
const LARGEST: u64 = 4 << 20;

/// Changes the icon from any thread. Without [`run`] it only remembers.
#[derive(Default)]
pub struct Control {
    look: Mutex<Look>,
    window: AtomicIsize,
    /// Asked to close, maybe before there was a window.
    closed: AtomicBool,
}

impl Control {
    pub fn set(&self, look: Look) {
        *self.look.lock().unwrap_or_else(PoisonError::into_inner) = look;
        if let Some(window) = self.window() {
            // SAFETY: a message that carries nothing.
            let _ = unsafe { PostMessageW(Some(window), WM_LOOK, WPARAM(0), LPARAM(0)) };
        }
    }

    /// Takes the icon away before it returns, or gives up after a second.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if let Some(window) = self.window() {
            let (none, empty) = (WPARAM(0), LPARAM(0));
            // SAFETY: a message that carries nothing.
            unsafe {
                SendMessageTimeoutW(window, WM_CLOSE, none, empty, SMTO_ABORTIFHUNG, 1000, None)
            };
        }
    }

    fn look(&self) -> Look {
        *self.look.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn window(&self) -> Option<HWND> {
        let window = self.window.load(Ordering::SeqCst);
        (window != 0).then_some(HWND(window as *mut _))
    }
}

/// What the icon was drawn from: the same again needs no new one.
type Drawn = (Look, Battery, bool, i32, String);

struct Icon<'a, W> {
    control: &'a Control,
    file: PathBuf,
    /// When the file read last was written.
    read_at: Option<SystemTime>,
    charges: Charges,
    /// The readings up to this moment were looked at for the notices.
    told_at: u64,
    words: W,
    notify: fn(&str, &str),
    spot: Spot,
    /// Milliseconds between two refreshes.
    every: u32,
}

/// Its place on the taskbar.
#[derive(Default)]
struct Spot {
    icon: HICON,
    drawn: Option<Drawn>,
    /// It is on the taskbar.
    shown: bool,
    /// How many more times to look for its line among Windows' icons, which
    /// Explorer writes a moment after the icon comes.
    looks: u8,
}

impl Spot {
    /// Out of the hidden ones, the first time it is seen.
    fn come_out(&mut self, window: HWND) {
        if !self.shown || self.looks == 0 {
            return;
        }
        self.looks -= 1;
        match in_view() {
            None => {}
            Some(moved) => {
                self.looks = 0;
                if moved {
                    // Added again, Explorer reads where it goes.
                    self.hide(window);
                }
            }
        }
    }

    fn hide(&mut self, window: HWND) {
        if std::mem::take(&mut self.shown) {
            // SAFETY: the data is whole.
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data(window)) };
        }
    }

    /// `now`: what the pixels of `draw` come from; the same as before needs
    /// nothing new.
    fn show(&mut self, window: HWND, now: &Drawn, draw: impl FnOnce() -> Vec<u8>) {
        if self.shown && self.drawn.as_ref() == Some(now) {
            return;
        }
        let pixels = draw();
        if pixels.is_empty() {
            return self.hide(window);
        }
        let (.., px, tip) = now;
        let Some(icon) = made(&pixels, *px) else {
            return;
        };
        let mut shell = NOTIFYICONDATAW {
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_ICON,
            hIcon: icon,
            ..data(window)
        };
        for (slot, unit) in
            (shell.szTip.iter_mut()).zip(tooltip_units(tip).iter().take(TIP_MAX_UNITS))
        {
            *slot = *unit;
        }
        // SAFETY: the data is whole, and the icon lives until the next one.
        unsafe {
            if self.shown {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &shell);
            } else if Shell_NotifyIconW(NIM_ADD, &shell).as_bool()
                || Shell_NotifyIconW(NIM_MODIFY, &shell).as_bool()
            {
                self.shown = true;
                // The program's file may have another name than the last
                // time, and then Windows takes it for a new icon.
                self.looks = LOOKS;
                shell.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &shell);
            }
        }
        self.replace(icon);
        self.drawn = Some(now.clone());
    }

    fn replace(&mut self, icon: HICON) {
        let old = std::mem::replace(&mut self.icon, icon);
        if !old.is_invalid() {
            // SAFETY: made here, and the shell has the new one.
            let _ = unsafe { DestroyIcon(old) };
        }
    }
}

/// Shows the icons while the look asks for one and the mouse's battery is
/// known, until [`Control::close`]. `notify` shows a title and a text;
/// `on_input` gets each click, with its time.
pub fn run(
    folder: &Path,
    control: &Control,
    words: impl Fn() -> Words,
    notify: fn(&str, &str),
    on_input: impl Fn(TrayInput, u64),
) {
    let Some(window) = window() else {
        return;
    };
    // SAFETY: a plain call.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    if crate::processes::is_elevated() {
        // Explorer's messages to an elevated window, as for the app's icon.
        for message in [taskbar_created, WM_ICON] {
            // SAFETY: this thread's own window.
            let _ = unsafe { ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, None) };
        }
    }
    let mut icon = Icon {
        control,
        file: folder.join(crate::mouse_watch::CHARGES),
        read_at: None,
        charges: Charges::default(),
        told_at: now_us() / 1_000_000,
        words,
        notify,
        spot: Spot::default(),
        every: EVERY_MS,
    };
    control.window.store(window.0 as isize, Ordering::SeqCst);
    if control.closed.load(Ordering::SeqCst) {
        return;
    }
    icon.refresh(window);
    // SAFETY: this thread's own window and messages.
    unsafe {
        SetTimer(Some(window), 1, EVERY_MS, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            match message.message {
                WM_LOOK | WM_TIMER => {
                    icon.refresh(window);
                    let every = match icon.spot.shown && icon.spot.looks > 0 {
                        true => LOOKING_MS,
                        false => EVERY_MS,
                    };
                    if every != icon.every {
                        icon.every = every;
                        SetTimer(Some(window), 1, every, None);
                    }
                }
                WM_ICON => {
                    let input = decode_battery_msg(message.wParam.0, message.lParam.0);
                    if let Some(input) = input {
                        on_input(input, now_us());
                    }
                }
                other if other == taskbar_created => {
                    icon.spot.shown = false;
                    icon.refresh(window);
                }
                _ => {
                    DispatchMessageW(&message);
                }
            }
        }
    }
    control.window.store(0, Ordering::SeqCst);
    icon.spot.replace(HICON::default());
}

/// A hidden window, top-level so that Explorer's "TaskbarCreated" reaches it.
fn window() -> Option<HWND> {
    // SAFETY: the class and the name are static; the procedure is below.
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("AFLA TWEAKS Battery"),
            ..Default::default()
        };
        RegisterClassExW(&class);
        let (name, style) = (class.lpszClassName, WS_EX_TOOLWINDOW);
        let made = CreateWindowExW(
            style,
            name,
            name,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        );
        made.ok()
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: plain calls on this thread's own window. Explorer's sent
    // messages come here, not to the loop: they go on to it.
    unsafe {
        match message {
            WM_ICON => {
                let _ = PostMessageW(Some(window), message, wparam, lparam);
                LRESULT(0)
            }
            WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_DPICHANGED => {
                let _ = PostMessageW(Some(window), WM_LOOK, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            WM_CLOSE | WM_ENDSESSION if message == WM_CLOSE || wparam.0 != 0 => {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data(window));
                let _ = DestroyWindow(window);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: ICON_ID,
        ..Default::default()
    }
}

/// Where Windows 11 keeps which icons stay in view: a line for each program
/// and number, with the choice of the user once there is one.
const ICONS: &str = r"Control Panel\NotifyIconSettings";
const CHOICE: &str = "IsPromoted";

/// Puts this program's icon among those in view if nobody chose yet: one that
/// the user hid stays hidden. Whether it moved; `None`: Windows has no line
/// for it yet.
fn in_view() -> Option<bool> {
    // Its name now, as Explorer sees it: a copy that was replaced while it ran
    // has another one (`protected`), and an icon of its own for Windows.
    let program = crate::mouse_watch::file_of(std::process::id())?;
    let program = program.to_string_lossy();
    let line = (subkeys(HKEY_CURRENT_USER, ICONS).into_iter())
        .map(|line| format!(r"{ICONS}\{line}"))
        .find(|line| {
            dword(HKEY_CURRENT_USER, line, "UID") == Some(ICON_ID)
                && string(HKEY_CURRENT_USER, line, "ExecutablePath")
                    .is_some_and(|path| is_program(&path, &program))
        })?;
    if dword(HKEY_CURRENT_USER, &line, CHOICE).is_some() {
        return Some(false);
    }
    let yes = 1u32;
    // SAFETY: the number lives through the call, and its size is said.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(line),
            &HSTRING::from(CHOICE),
            REG_DWORD.0,
            Some((&raw const yes).cast()),
            size_of::<u32>() as u32,
        )
    };
    Some(status.is_ok())
}

/// Whether a path as Windows writes it there is this program: a known folder
/// is its GUID, `{6D809377-...}\AFLA TWEAKS\afla-tweaks.exe`.
fn is_program(path: &str, program: &str) -> bool {
    let (path, program) = (path.to_lowercase(), program.to_lowercase());
    match path.strip_prefix('{').and_then(|rest| rest.split_once('}')) {
        Some((_, tail)) => tail.starts_with('\\') && program.ends_with(tail),
        None => path == program,
    }
}

impl<W: Fn() -> Words> Icon<'_, W> {
    fn refresh(&mut self, window: HWND) {
        let look = self.control.look();
        if look.shown() == Show::Nothing {
            // Nothing reads the battery, and nothing is told.
            self.told_at = now_us() / 1_000_000;
            return self.spot.hide(window);
        }
        let battery = self.battery();
        self.tell(look);
        let Some(battery) = battery else {
            return self.spot.hide(window);
        };
        self.spot.come_out(window);
        // Windows' own colors, not the programs'.
        const COLORS: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        let light = dword(HKEY_CURRENT_USER, COLORS, "SystemUsesLightTheme") == Some(1);
        let px = crate::tray::icon_px();
        let tip = tip(&self.charges, battery, &(self.words)());
        let now = (look, battery, light, px, tip);
        let picture = || self.picture(look.picture(battery)?);
        // Read only when it is drawn again.
        let picture = match self.spot.drawn.as_ref() == Some(&now) && self.spot.shown {
            true => None,
            false => picture(),
        };
        self.spot.show(window, &now, || {
            draw(look, battery, light, px as u32, picture.as_deref())
        });
    }

    /// The reminder for the readings written since the last look.
    fn tell(&mut self, look: Look) {
        let Some(last) = self.charges.list.last() else {
            return;
        };
        let notice = notice(&self.charges, self.told_at, look);
        self.told_at = self.told_at.max(last.at);
        let words = (self.words)();
        let [title, text] = match notice {
            None => return,
            Some(Notice::Unplug) => words.tell_full,
            Some(Notice::Recharge) => words.tell_low,
        }
        .map(|text| {
            text.replace("{mouse}", &self.charges.mouse)
                .replace("{n}", &last.percent.to_string())
        });
        (self.notify)(&title, &text);
    }

    /// The pixels of one of the user's pictures.
    fn picture(&self, which: usize) -> Option<Vec<u8>> {
        let path = self.file.with_file_name(picture_file(which));
        let size = std::fs::metadata(&path).ok()?.len();
        (size == PICTURE_BYTES as u64).then(|| std::fs::read(path).ok())?
    }

    /// The last battery written down, unless it is too old.
    fn battery(&mut self) -> Option<Battery> {
        let file = std::fs::metadata(&self.file).ok()?;
        let written = file.modified().ok();
        if written != self.read_at && file.len() <= LARGEST {
            self.read_at = written;
            self.charges = std::fs::read_to_string(&self.file)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
        }
        let last = self.charges.list.last()?;
        (now_us() / 1_000_000 < last.at + OLDEST).then_some(Battery {
            percent: last.percent,
            charging: last.charging,
        })
    }
}

/// An icon of `px` by `px` RGBA pixels.
fn made(pixels: &[u8], px: i32) -> Option<HICON> {
    let mut colors = pixels.to_vec();
    let (dots, _) = colors.as_chunks_mut::<4>();
    for dot in dots {
        dot.swap(0, 2);
    }
    // One bit for each pixel, in rows of whole 16 bits: all from the colors.
    let mask = vec![0u8; ((px + 15) / 16 * 2 * px) as usize];
    // SAFETY: both buffers are as large as the bitmaps read; the bitmaps are
    // copied into the icon and deleted.
    unsafe {
        let color = CreateBitmap(px, px, 1, 32, Some(colors.as_ptr().cast()));
        let mask = CreateBitmap(px, px, 1, 1, Some(mask.as_ptr().cast()));
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        });
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon.ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use afla_core::battery_icon::Theme;

    #[test]
    fn windows_names_a_program_with_or_without_a_known_folder() {
        let program = r"C:\Program Files\AFLA TWEAKS\afla-tweaks.exe";
        let folder = r"{6D809377-6AF0-444B-8957-A3773F02200E}\AFLA TWEAKS\afla-tweaks.exe";
        assert!(is_program(folder, program));
        assert!(is_program(&program.to_uppercase(), program));
        for other in [
            r"{6D809377-6AF0-444B-8957-A3773F02200E}\Other\afla-tweaks.exe",
            r"D:\AFLA TWEAKS\afla-tweaks.exe",
            r"{6D809377}",
            "",
        ] {
            assert!(!is_program(other, program), "{other}");
        }
    }

    #[test]
    fn windows_makes_an_icon_of_every_theme() {
        let battery = Battery {
            percent: 60,
            charging: true,
        };
        let picture = vec![255; PICTURE_BYTES];
        for (theme, show) in Theme::ALL
            .into_iter()
            .flat_map(|theme| [Show::Drawing, Show::Percent, Show::Both].map(|show| (theme, show)))
        {
            for px in [16, 20, 24, 32] {
                let mut look = Look {
                    theme,
                    ..Look::default()
                };
                look.choose(show);
                look.pictures = [1; 3];
                let pixels = draw(look, battery, false, px as u32, Some(&picture));
                let icon = made(&pixels, px).unwrap();
                // SAFETY: made just above.
                unsafe { DestroyIcon(icon) }.unwrap();
            }
        }
    }
}
