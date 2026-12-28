//! The mouse's battery by the clock: a drawing and a number, each an icon of
//! its own beside the app's, in the resident, and the notices to unplug and to
//! charge it. What they show is what `mouse_watch` wrote down last; this never
//! speaks to the mouse. The drawings are in [`afla_core::battery_icon`].

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use afla_core::battery_icon::{
    Look, Notice, PICTURE_BYTES, Words, draw, draw_number, notice, picture_file, tip,
};
use afla_core::mouse::{Battery, Charges};
use afla_core::tray::{TIP_MAX_UNITS, TrayInput, decode_tray_msg, now_us, tooltip_units};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use crate::installed::registry::dword;

const WM_ICON: u32 = WM_APP + 1;
/// From [`Control`]: the look changed.
const WM_LOOK: u32 = WM_APP + 2;
/// Not the app's own icon's: Windows remembers by number which ones stay in
/// view.
const ICON_ID: u32 = 2;
const NUMBER_ID: u32 = 3;
const EVERY_MS: u32 = 5_000;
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
    spots: [Spot; 2],
}

/// One place on the taskbar.
struct Spot {
    id: u32,
    icon: HICON,
    drawn: Option<Drawn>,
    /// It is on the taskbar.
    shown: bool,
}

impl Spot {
    fn new(id: u32) -> Self {
        Self {
            id,
            icon: HICON::default(),
            drawn: None,
            shown: false,
        }
    }

    fn hide(&mut self, window: HWND) {
        if std::mem::take(&mut self.shown) {
            // SAFETY: the data is whole.
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data(window, self.id)) };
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
            ..data(window, self.id)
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
        spots: [ICON_ID, NUMBER_ID].map(Spot::new),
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
                WM_LOOK | WM_TIMER => icon.refresh(window),
                WM_ICON => {
                    // Read like the app's own icon, whose number it is not.
                    let event = (message.lParam.0 & 0xFFFF) | 1 << 16;
                    if let Some(input) = decode_tray_msg(message.wParam.0, event) {
                        on_input(input, now_us());
                    }
                }
                other if other == taskbar_created => {
                    for spot in &mut icon.spots {
                        spot.shown = false;
                    }
                    icon.refresh(window);
                }
                _ => {
                    DispatchMessageW(&message);
                }
            }
        }
    }
    control.window.store(0, Ordering::SeqCst);
    for mut spot in icon.spots {
        spot.replace(HICON::default());
    }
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
                for id in [ICON_ID, NUMBER_ID] {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &data(window, id));
                }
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

fn data(window: HWND, id: u32) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: id,
        ..Default::default()
    }
}

impl<W: Fn() -> Words> Icon<'_, W> {
    fn refresh(&mut self, window: HWND) {
        let look = self.control.look();
        let battery = self.battery();
        self.tell(look);
        let Some(battery) = battery else {
            for spot in &mut self.spots {
                spot.hide(window);
            }
            return;
        };
        // Windows' own colors, not the programs'.
        const COLORS: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        let light = dword(HKEY_CURRENT_USER, COLORS, "SystemUsesLightTheme") == Some(1);
        let px = crate::tray::icon_px();
        let tip = tip(&self.charges, battery, &(self.words)());
        let now = (look, battery, light, px, tip);
        let picture = || self.picture(look.picture(battery)?);
        // Read only when it is drawn again.
        let picture = match self.spots[0].drawn.as_ref() == Some(&now) && self.spots[0].shown {
            true => None,
            false => picture(),
        };
        let [drawing, number] = &mut self.spots;
        let size = px as u32;
        drawing.show(window, &now, || {
            draw(look, battery, light, size, picture.as_deref())
        });
        number.show(window, &now, || draw_number(look, battery, light, size));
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
    use afla_core::battery_icon::{Number, Theme};

    #[test]
    fn windows_makes_an_icon_of_every_theme() {
        let battery = Battery {
            percent: 60,
            charging: true,
        };
        let picture = vec![255; PICTURE_BYTES];
        for (theme, number) in Theme::ALL.into_iter().zip(Number::ALL).skip(1) {
            for px in [16, 20, 24, 32] {
                let look = Look {
                    theme,
                    number,
                    ..Look::default()
                };
                let drawing = draw(look, battery, false, px as u32, Some(&picture));
                for pixels in [drawing, draw_number(look, battery, false, px as u32)] {
                    let icon = made(&pixels, px).unwrap();
                    // SAFETY: made just above.
                    unsafe { DestroyIcon(icon) }.unwrap();
                }
            }
        }
    }
}
