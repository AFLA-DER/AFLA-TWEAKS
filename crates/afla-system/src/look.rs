//! Reads and changes the looks of Windows for the Personalization page, all
//! of the user the window runs as: no administrator needed.

#[cfg(windows)]
pub use imp::{
    accent, read, refresh, selection, set_background, set_fit, set_picture, set_selection,
    wallpaper, write,
};

#[cfg(windows)]
mod imp {
    use crate::com::Com;
    use afla_core::look::{Fit, Param, Part, Place, Rgb, Screen, Switch, Wallpaper};
    use windows::Win32::Foundation::{COLORREF, LPARAM, WPARAM};
    use windows::Win32::Graphics::Gdi::{COLOR_HIGHLIGHT, COLOR_HOTLIGHT, SetSysColors};
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::{
        ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, DESKTOP_WALLPAPER_POSITION,
        DSS_SLIDESHOW, DesktopWallpaper, IDesktopWallpaper, SHAppBarMessage, SHCNE_ASSOCCHANGED,
        SHCNF_IDLIST, SHChangeNotify,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

    use crate::tweaks::{read_dword, read_text, write_dword, write_text};

    const COLORS: &str = r"Control Panel\Colors";

    /// What to ask Windows for a switch: to read it, and to change it.
    /// None for the taskbar, which has a way of its own.
    fn actions(
        param: Param,
    ) -> Option<(SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_ACTION)> {
        Some(match param {
            Param::Controls => (SPI_GETCLIENTAREAANIMATION, SPI_SETCLIENTAREAANIMATION),
            Param::Menus => (SPI_GETMENUANIMATION, SPI_SETMENUANIMATION),
            Param::Tooltips => (SPI_GETTOOLTIPANIMATION, SPI_SETTOOLTIPANIMATION),
            Param::SelectionFade => (SPI_GETSELECTIONFADE, SPI_SETSELECTIONFADE),
            Param::PointerShadow => (SPI_GETCURSORSHADOW, SPI_SETCURSORSHADOW),
            Param::WindowShadows => (SPI_GETDROPSHADOW, SPI_SETDROPSHADOW),
            Param::ComboBoxes => (SPI_GETCOMBOBOXANIMATION, SPI_SETCOMBOBOXANIMATION),
            Param::ListBoxes => (SPI_GETLISTBOXSMOOTHSCROLLING, SPI_SETLISTBOXSMOOTHSCROLLING),
            Param::Dragging => (SPI_GETDRAGFULLWINDOWS, SPI_SETDRAGFULLWINDOWS),
            Param::FontSmoothing => (SPI_GETFONTSMOOTHING, SPI_SETFONTSMOOTHING),
            Param::TaskbarHides => return None,
        })
    }

    /// Asks the taskbar what it does (`ABM_GETSTATE`), or tells it what to do
    /// (`ABM_SETSTATE`).
    fn taskbar(message: u32, state: u32) -> u32 {
        let mut about = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            lParam: LPARAM(state as isize),
            ..Default::default()
        };
        // SAFETY: the structure is alive for the call and says its own size.
        unsafe { SHAppBarMessage(message, &mut about) as u32 }
    }

    /// The value of a switch now; the optimizations have their own way.
    pub fn read(switch: &Switch) -> Result<Option<u32>, String> {
        match switch.place {
            Place::Registry { path, name, .. } | Place::Number { path, name, .. } => {
                read_dword(path, name)
            }
            Place::Param(param) => {
                let Some((ask, _)) = actions(param) else {
                    let hides = taskbar(ABM_GETSTATE, 0) & ABS_AUTOHIDE != 0;
                    return Ok(Some(hides.into()));
                };
                let mut on = BOOL(0);
                // SAFETY: Windows writes a BOOL there for every one of these.
                unsafe {
                    SystemParametersInfoW(
                        ask,
                        0,
                        Some(&mut on as *mut BOOL as *mut _),
                        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                    )
                }
                .map_err(|error| error.message())?;
                Ok(Some(on.as_bool().into()))
            }
            Place::Tweak { .. } => Err("an optimization".into()),
        }
    }

    /// Changes it, or deletes its registry value with none.
    pub fn write(switch: &Switch, value: Option<u32>) -> Result<(), String> {
        match switch.place {
            Place::Registry { path, name, .. } | Place::Number { path, name, .. } => {
                write_dword(path, name, value)
            }
            Place::Param(param) => {
                let on = u32::from(value.unwrap_or(0) != 0);
                let Some((_, change)) = actions(param) else {
                    // What else it does stays as it is.
                    let others = taskbar(ABM_GETSTATE, 0) & !ABS_AUTOHIDE;
                    taskbar(ABM_SETSTATE, others | (on * ABS_AUTOHIDE));
                    return match taskbar(ABM_GETSTATE, 0) & ABS_AUTOHIDE == on * ABS_AUTOHIDE {
                        true => Ok(()),
                        false => Err("the taskbar did not answer".into()),
                    };
                };
                // The two old ones take the number apart, the others in place
                // of the pointer.
                let (number, pointer) = match param {
                    Param::Dragging | Param::FontSmoothing => (on, None),
                    _ => (0, Some(on as usize as *mut core::ffi::c_void)),
                };
                // SAFETY: for these actions the pointer is a number, never read.
                unsafe {
                    SystemParametersInfoW(
                        change,
                        number,
                        pointer,
                        SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
                    )
                }
                .map_err(|error| error.message())
            }
            Place::Tweak { .. } => Err("an optimization".into()),
        }
    }

    /// Tells the taskbar, the desktop and the open windows to look again.
    pub fn refresh() {
        for what in [w!("TraySettings"), w!("ImmersiveColorSet")] {
            // SAFETY: the texts live as long as the program.
            unsafe {
                SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_SETTINGCHANGE,
                    WPARAM(0),
                    LPARAM(what.as_ptr() as isize),
                    SMTO_ABORTIFHUNG,
                    200,
                    None,
                );
            }
        }
        // SAFETY: this event has no items.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }

    /// Windows' accent color; none when it can't be read.
    pub fn accent() -> Option<Rgb> {
        let color = read_dword(r"Software\Microsoft\Windows\DWM", "AccentColor");
        // The color as Windows writes it (red in the lowest byte), and its opacity.
        color.ok().flatten().map(Rgb::from_colorref)
    }

    /// The color of the selection rectangle as the registry has it.
    pub fn selection(part: Part) -> Result<Option<String>, String> {
        read_text(COLORS, part.name())
    }

    /// Changes it now and for the next sign-ins; with none, Windows' own.
    pub fn set_selection(part: Part, color: Option<&str>) -> Result<(), String> {
        write_text(COLORS, part.name(), color)?;
        let now = color.and_then(Rgb::from_registry).unwrap_or(part.default());
        let element = match part {
            Part::Fill => COLOR_HOTLIGHT,
            Part::Border => COLOR_HIGHLIGHT,
        };
        // SAFETY: one element and one color, as said.
        unsafe { SetSysColors(1, &element.0, &COLORREF(now.colorref())) }
            .map_err(|error| error.message())
    }

    fn desktop() -> Result<IDesktopWallpaper, String> {
        // SAFETY: plain COM creation; the object is released when dropped.
        unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
            .map_err(|error| error.message())
    }

    /// A text Windows gave, freed after the copy.
    fn take(text: PWSTR) -> String {
        // SAFETY: a zero-terminated text allocated by Windows for the caller.
        unsafe {
            let copy = text.to_string().unwrap_or_default();
            CoTaskMemFree(Some(text.as_ptr() as *const _));
            copy
        }
    }

    pub fn wallpaper() -> Result<Wallpaper, String> {
        let _com = Com::start();
        let desktop = desktop()?;
        let mut screens = Vec::new();
        // SAFETY: calls on a live object; texts live through each call.
        unsafe {
            for index in 0..desktop
                .GetMonitorDevicePathCount()
                .map_err(|error| error.message())?
            {
                let Ok(id) = desktop.GetMonitorDevicePathAt(index).map(take) else {
                    continue;
                };
                let name = HSTRING::from(&id);
                // Windows also lists the screens that are no longer connected.
                let Ok(area) = desktop.GetMonitorRECT(&name) else {
                    continue;
                };
                screens.push(Screen {
                    x: area.left,
                    y: area.top,
                    width: area.right - area.left,
                    height: area.bottom - area.top,
                    picture: desktop.GetWallpaper(&name).map(take).unwrap_or_default(),
                    id,
                });
            }
            Ok(Wallpaper {
                screens,
                fit: desktop
                    .GetPosition()
                    .ok()
                    .and_then(|fit| Fit::of(fit.0))
                    .unwrap_or(Fit::Fill),
                color: Rgb::from_colorref(
                    desktop
                        .GetBackgroundColor()
                        .map_err(|error| error.message())?
                        .0,
                ),
                slideshow: desktop
                    .GetStatus()
                    .is_ok_and(|status| status.0 & DSS_SLIDESHOW.0 != 0),
            })
        }
    }

    /// A picture for a screen; an empty path takes it away.
    pub fn set_picture(screen: &str, picture: &str) -> Result<(), String> {
        if !picture.is_empty() && !std::path::Path::new(picture).is_file() {
            return Err(format!("not found: {picture}"));
        }
        let (screen, picture) = (HSTRING::from(screen), HSTRING::from(picture));
        let _com = Com::start();
        // SAFETY: both texts live through the call.
        unsafe { desktop()?.SetWallpaper(PCWSTR(screen.as_ptr()), PCWSTR(picture.as_ptr())) }
            .map_err(|error| error.message())
    }

    pub fn set_fit(fit: Fit) -> Result<(), String> {
        let _com = Com::start();
        // SAFETY: a plain call on a live object.
        unsafe { desktop()?.SetPosition(DESKTOP_WALLPAPER_POSITION(fit as i32)) }
            .map_err(|error| error.message())
    }

    pub fn set_background(color: Rgb) -> Result<(), String> {
        let _com = Com::start();
        // SAFETY: a plain call on a live object.
        unsafe { desktop()?.SetBackgroundColor(COLORREF(color.colorref())) }
            .map_err(|error| error.message())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use afla_core::look::{EFFECTS_CHOICE, Part, Place, TASKBAR, all};

    use super::*;

    /// Read-only: every switch, both colors and the background can be read.
    #[test]
    fn reads_every_look() {
        for switch in all() {
            if !matches!(switch.place, Place::Tweak { .. }) {
                read(switch).unwrap_or_else(|error| panic!("{}: {error}", switch.key));
            }
        }
        read(&EFFECTS_CHOICE).unwrap();
        for part in Part::BOTH {
            selection(part).unwrap();
        }
    }

    /// The taskbar hides, or stays, and then does again what it did.
    #[test]
    #[ignore = "moves the taskbar for a moment"]
    fn the_taskbar_hides_and_comes_back() {
        let hides = TASKBAR
            .iter()
            .find(|switch| switch.key == "taskbar_hides")
            .unwrap();
        let before = read(hides).unwrap();
        for now in [1 - before.unwrap(), before.unwrap()] {
            write(hides, Some(now)).unwrap();
            assert_eq!(read(hides), Ok(Some(now)));
        }
    }

    /// Read-only, by hand: what this PC says, to compare with Windows.
    #[test]
    #[ignore = "prints this PC's looks"]
    fn what_this_pc_says() {
        for switch in all() {
            println!(
                "{}: {:?}",
                switch.key,
                read(switch).map(|v| switch.is_on(v))
            );
        }
        let found = wallpaper().unwrap();
        println!(
            "{} screens, {:?}, {}, slideshow {}",
            found.screens.len(),
            found.fit,
            found.color.hex(),
            found.slideshow
        );
    }
}
