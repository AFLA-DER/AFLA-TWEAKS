//! The color profiles of each screen, as Windows' Color Management has them for
//! this user. No administrator.

/// The profiles of one screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profiles {
    /// Windows' own path of the monitor.
    pub id: String,
    /// File names, as `sRGB Color Space Profile.icm`.
    pub list: Vec<String>,
    /// The one in use; none: Windows' own colors (sRGB).
    pub chosen: Option<String>,
}

/// The files Windows takes.
pub const KINDS: [&str; 4] = ["icc", "icm", "cdmp", "camp"];

#[cfg(not(windows))]
mod imp {
    use super::Profiles;

    pub fn read() -> Vec<Profiles> {
        Vec::new()
    }
    pub fn choose(_id: &str, _name: Option<&str>) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn import(_file: &std::path::Path) -> Result<String, String> {
        Err("Windows only".into())
    }
}

/// `choose` with no name leaves the screen without any profile of the user.
pub use imp::{choose, import, read};

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows::Win32::Foundation::{GetLastError, HLOCAL, LocalFree};
    use windows::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW};
    use windows::Win32::UI::ColorSystem::*;
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    use super::Profiles;
    use crate::display::hdr;
    use crate::display::layout::{Target, targets};

    /// `CLASS_MONITOR` of `icm.h`: "mntr".
    const MONITOR_CLASS: u32 = u32::from_be_bytes(*b"mntr");

    /// With HDR or automatic color management on, Windows keeps a separate
    /// list.
    fn kind(target: &Target) -> (bool, COLORPROFILESUBTYPE) {
        let advanced = hdr::advanced(target);
        let kind = if advanced {
            CPST_EXTENDED_DISPLAY_COLOR_MODE
        } else {
            CPST_STANDARD_DISPLAY_COLOR_MODE
        };
        (advanced, kind)
    }

    fn scope(target: &Target) -> WCS_PROFILE_MANAGEMENT_SCOPE {
        // SAFETY: plain values.
        unsafe { ColorProfileGetDisplayUserScope(target.adapter, target.source) }
            .unwrap_or(WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER)
    }

    fn list(target: &Target, scope: WCS_PROFILE_MANAGEMENT_SCOPE) -> Vec<String> {
        let mut names: *mut PWSTR = std::ptr::null_mut();
        let mut count = 0;
        // SAFETY: Windows gives one block with the names, freed here.
        unsafe {
            let read = ColorProfileGetDisplayList(
                scope,
                target.adapter,
                target.source,
                &mut names,
                &mut count,
            );
            if read.is_err() || names.is_null() {
                return Vec::new();
            }
            let found = (0..count as usize)
                .filter_map(|at| (*names.add(at)).to_string().ok())
                .collect();
            let _ = LocalFree(Some(HLOCAL(names.cast())));
            found
        }
    }

    fn chosen(target: &Target, scope: WCS_PROFILE_MANAGEMENT_SCOPE) -> Option<String> {
        // SAFETY: Windows gives a text, freed here.
        unsafe {
            let name = ColorProfileGetDisplayDefault(
                scope,
                target.adapter,
                target.source,
                CPT_ICC,
                kind(target).1,
            )
            .ok()?;
            let text = name.to_string().ok();
            let _ = LocalFree(Some(HLOCAL(name.0.cast())));
            text.filter(|text| !text.is_empty())
        }
    }

    pub fn read() -> Vec<Profiles> {
        targets()
            .into_iter()
            .map(|target| {
                let scope = scope(&target);
                let mut names = list(&target, scope);
                let chosen = chosen(&target, scope);
                names.extend(chosen.clone().filter(|name| !names.contains(name)));
                Profiles {
                    id: target.id,
                    list: names,
                    chosen,
                }
            })
            .collect()
    }

    fn connected(id: &str) -> Result<Target, String> {
        let target = targets().into_iter().find(|target| target.id == id);
        target.ok_or("this screen is not connected".into())
    }

    /// Windows' "Use my settings for this device": without it the profiles of
    /// this user don't count.
    fn use_own(target: &Target) -> Result<(), String> {
        if scope(target) == WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER {
            return Ok(());
        }
        let mut screen = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: the structure says its size; its key ends with a zero.
        unsafe {
            EnumDisplayDevicesW(&HSTRING::from(&target.device), 0, &mut screen, 0)
                .ok()
                .map_err(|error| error.message())?;
            WcsSetUsePerUserProfiles(PCWSTR(screen.DeviceKey.as_ptr()), MONITOR_CLASS, true)
                .ok()
                .map_err(|error| error.message())
        }
    }

    pub fn choose(id: &str, name: Option<&str>) -> Result<(), String> {
        let target = connected(id)?;
        let (advanced, kind) = kind(&target);
        use_own(&target)?;
        let user = WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER;
        let Some(name) = name else {
            // With one left Windows would go on to that.
            let all = list(&target, user);
            return all.iter().try_for_each(|name| remove(&target, name));
        };
        let file = HSTRING::from(name);
        // SAFETY: the name lives through the calls.
        unsafe {
            if !list(&target, user).iter().any(|one| one == name) {
                ColorProfileAddDisplayAssociation(
                    user,
                    &file,
                    target.adapter,
                    target.source,
                    true,
                    advanced,
                )
                .map_err(|error| error.message())?;
            }
            ColorProfileSetDisplayDefaultAssociation(
                user,
                &file,
                CPT_ICC,
                kind,
                target.adapter,
                target.source,
            )
            .map_err(|error| error.message())?;
        }
        match chosen(&target, scope(&target)) {
            Some(now) if now.eq_ignore_ascii_case(name) => Ok(()),
            now => Err(format!("{now:?}")),
        }
    }

    /// Takes a profile off the screen's list; its file stays in Windows.
    fn remove(target: &Target, name: &str) -> Result<(), String> {
        let advanced = kind(target).0;
        // SAFETY: the name lives through the call.
        unsafe {
            ColorProfileRemoveDisplayAssociation(
                WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
                &HSTRING::from(name),
                target.adapter,
                target.source,
                advanced,
            )
        }
        .map_err(|error| error.message())
    }

    /// Copies a profile where Windows keeps them; its name there.
    pub fn import(file: &Path) -> Result<String, String> {
        let name = file.file_name().ok_or("no file")?;
        // SAFETY: the path lives through the call.
        unsafe {
            if !InstallColorProfileW(PCWSTR::null(), &HSTRING::from(file)).as_bool() {
                return Err(windows::core::Error::from(GetLastError().to_hresult()).message());
            }
        }
        Ok(name.to_string_lossy().into_owned())
    }

    #[cfg(test)]
    mod tests {
        #[test]
        #[ignore = "reads this PC"]
        fn prints_the_profiles() {
            println!("{:#?}", super::read());
        }

        /// AFLA_TEST_SCREEN: a piece of the screen's path. Gives it the sRGB
        /// profile for a moment.
        #[test]
        #[ignore = "changes a real screen"]
        fn a_profile_goes_on_and_comes_back() {
            let piece = std::env::var("AFLA_TEST_SCREEN").unwrap();
            let before = super::read();
            let before = before.iter().find(|one| one.id.contains(&piece)).unwrap();
            println!("{before:?}");
            super::choose(&before.id, Some("sRGB Color Space Profile.icm")).unwrap();
            println!("{:?}", super::read());
            super::choose(&before.id, before.chosen.as_deref()).unwrap();
            let after = super::read();
            let after = after.iter().find(|one| one.id == before.id).unwrap();
            println!("{after:?}");
            assert_eq!(after.chosen, before.chosen);
        }
    }
}
