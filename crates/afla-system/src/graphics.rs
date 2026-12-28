//! The colors of each screen and what the drivers do to videos, through their
//! own libraries: `nvapi64.dll` and `nvcpl.dll` of NVIDIA, `atiadlxx.dll` and
//! `amdadlx64.dll` of AMD. No administrator.
//!
//! NVIDIA documents neither its color functions nor `nvcpl.dll`: a driver
//! that changes them could end the program that calls them. So the app calls
//! them only in a short-lived copy of itself (`ARG`) and reads its answer.

use std::time::Duration;

use afla_core::graphics::{Part, Saved, ScreenColors, Video, forgotten};

use crate::cleanup::run_quietly;

/// Starts the app as the copy that talks to the drivers.
pub const ARG: &str = "--graphics";
/// A driver that answers does it in less than a second.
const WITHIN: Duration = Duration::from_secs(20);

fn ask(args: &[&str]) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let args: Vec<&str> = std::iter::once(ARG).chain(args.iter().copied()).collect();
    match run_quietly(&exe, None, &args, WITHIN)? {
        (0, answer, _) => Ok(answer),
        (code, _, error) if error.trim().is_empty() => Err(format!("0x{code:08X}")),
        (_, _, error) => Err(error.trim().to_string()),
    }
}

/// The colors every screen in use offers. Off the window's thread, as all of
/// these.
pub fn colors() -> Result<Vec<ScreenColors>, String> {
    serde_json::from_str(ask(&["colors"])?.trim()).map_err(|error| error.to_string())
}

pub fn set_color(device: &str, part: Part, value: i32) -> Result<(), String> {
    ask(&["color", device, part.name(), &value.to_string()]).map(|_| ())
}

/// What the cards of this PC can do to videos, and how it is set.
pub fn videos() -> Result<Vec<(Video, u32)>, String> {
    serde_json::from_str(ask(&["videos"])?.trim()).map_err(|error| error.to_string())
}

pub fn set_video(video: Video, level: u32) -> Result<(), String> {
    ask(&["video", video.name(), &level.to_string()]).map(|_| ())
}

/// A driver without custom sizes: AMD's and Intel's own programs make them.
pub const NO_CUSTOM: &str = "no custom sizes";

/// The sizes somebody added to the driver for this screen; an error when it
/// can't add any.
pub fn custom_sizes(device: &str) -> Result<Vec<(u32, u32)>, String> {
    serde_json::from_str(ask(&["sizes", device])?.trim()).map_err(|error| error.to_string())
}

/// Adds a size to the ones Windows offers, over the screen's own signal: the
/// card stretches it. The screen may go black for a moment, then it is as it
/// was before.
pub fn add_size(device: &str, size: (u32, u32), native: (u32, u32), hz: u32) -> Result<(), String> {
    let numbers = [size.0, size.1, native.0, native.1, hz].map(|number| number.to_string());
    let mut args = vec!["add-size", device];
    args.extend(numbers.iter().map(String::as_str));
    ask(&args).map(|_| ())
}

pub fn remove_size(device: &str, (width, height): (u32, u32)) -> Result<(), String> {
    ask(&[
        "remove-size",
        device,
        &width.to_string(),
        &height.to_string(),
    ])
    .map(|_| ())
}

/// For the tests: they are not the app, so they have no copy to ask.
#[cfg(test)]
pub(crate) use imp::{add_size as own_add, custom_sizes as own_sizes, remove_size as own_remove};

/// Starts the copy that gives the drivers back the colors they forgot, and
/// doesn't wait for it.
pub fn start_restore() {
    use std::process::{Command, Stdio};
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut command = Command::new(exe);
    command
        .args([ARG, "restore"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = command.spawn();
}

/// The copy's whole work; `args`: what follows `ARG`.
pub fn run(args: &[String], saved: &[Saved]) -> i32 {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let answer = match args.as_slice() {
        ["colors"] => Ok(serde_json::json!(imp::colors()).to_string()),
        ["color", device, part, value] => match (Part::of(part), value.parse()) {
            (Some(part), Ok(value)) => imp::set_color(device, part, value).map(|()| String::new()),
            _ => Err("unknown color".into()),
        },
        ["videos"] => Ok(serde_json::json!(imp::videos()).to_string()),
        ["video", video, level] => match (Video::of(video), level.parse()) {
            (Some(video), Ok(level)) if level <= video.highest() => {
                imp::set_video(video, level).map(|()| String::new())
            }
            _ => Err("unknown level".into()),
        },
        ["sizes", device] => {
            imp::custom_sizes(device).map(|sizes| serde_json::json!(sizes).to_string())
        }
        ["add-size", device, numbers @ ..] => match numbers_of(numbers) {
            Some([width, height, wide, tall, hz]) => {
                imp::add_size(device, (width, height), (wide, tall), hz).map(|()| String::new())
            }
            None => Err("unknown size".into()),
        },
        ["remove-size", device, numbers @ ..] => match numbers_of(numbers) {
            Some([width, height]) => {
                imp::remove_size(device, (width, height)).map(|()| String::new())
            }
            None => Err("unknown size".into()),
        },
        ["restore"] => forgotten(saved, &imp::colors())
            .into_iter()
            .try_for_each(|(device, part, value)| imp::set_color(&device, part, value))
            .map(|()| String::new()),
        _ => Err("unknown request".into()),
    };
    match answer {
        Ok(answer) => {
            println!("{answer}");
            0
        }
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

fn numbers_of<const N: usize>(texts: &[&str]) -> Option<[u32; N]> {
    let numbers: Option<Vec<u32>> = texts.iter().map(|text| text.parse().ok()).collect();
    let numbers: [u32; N] = numbers?.try_into().ok()?;
    // The driver's structures hold them in 16 bits.
    numbers
        .iter()
        .all(|one| (1..=16384).contains(one))
        .then_some(numbers)
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn custom_sizes(_: &str) -> Result<Vec<(u32, u32)>, String> {
        Err(NO_CUSTOM.into())
    }

    pub fn add_size(_: &str, _: (u32, u32), _: (u32, u32), _: u32) -> Result<(), String> {
        Err(NO_CUSTOM.into())
    }

    pub fn remove_size(_: &str, _: (u32, u32)) -> Result<(), String> {
        Err(NO_CUSTOM.into())
    }

    pub fn colors() -> Vec<ScreenColors> {
        Vec::new()
    }

    pub fn set_color(_: &str, _: Part, _: i32) -> Result<(), String> {
        Err("Windows only".into())
    }

    pub fn videos() -> Vec<(Video, u32)> {
        Vec::new()
    }

    pub fn set_video(_: Video, _: u32) -> Result<(), String> {
        Err("Windows only".into())
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::{CString, c_char, c_void};
    use std::path::PathBuf;
    use std::ptr::null_mut;

    use afla_core::graphics::{Level, Part, ScreenColors, Video};
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
        LoadLibraryExW,
    };
    use windows::Win32::UI::Shell::FOLDERID_ProgramFiles;
    use windows::core::{HSTRING, PCSTR};

    pub fn colors() -> Vec<ScreenColors> {
        let nvidia = Nvidia::load();
        let amd = Amd::load();
        crate::display::layout::names()
            .into_iter()
            .map(|(id, device)| {
                let mut levels = nvidia.as_ref().map_or(Vec::new(), |it| it.levels(&device));
                if levels.is_empty() {
                    levels = amd.as_ref().map_or(Vec::new(), |it| it.levels(&device));
                }
                ScreenColors { id, device, levels }
            })
            .collect()
    }

    /// Sets a color and reads it again: a driver may say yes and do nothing.
    pub fn set_color(device: &str, part: Part, value: i32) -> Result<(), String> {
        let find = |levels: Vec<Level>| levels.into_iter().find(|level| level.part == part);
        let checked = |level: Level, set: &dyn Fn() -> Result<(), String>| {
            if !(level.min..=level.max).contains(&value) {
                return Err("out of range".to_string());
            }
            set()
        };
        let after = |level: Option<Level>| match level {
            Some(level) if level.now == value => Ok(()),
            level => Err(format!("{:?}", level.map(|level| level.now))),
        };
        if let Some(nvidia) = Nvidia::load()
            && let Some(level) = find(nvidia.levels(device))
        {
            checked(level, &|| nvidia.set(device, part, value))?;
            return after(find(nvidia.levels(device)));
        }
        if let Some(amd) = Amd::load()
            && let Some(level) = find(amd.levels(device))
        {
            checked(level, &|| amd.set(device, part, value))?;
            return after(find(amd.levels(device)));
        }
        Err("not offered by the driver".into())
    }

    pub fn videos() -> Vec<(Video, u32)> {
        let mut found = Vec::new();
        if let Some(panel) = Panel::open() {
            for video in [Video::RtxSuper, Video::RtxHdr] {
                found.extend(panel.level(video).map(|level| (video, level)));
            }
        }
        if let Some(adlx) = Adlx::start() {
            // The second is that of the cards without the first.
            let all = [Video::AmdSuper, Video::AmdUpscale];
            let one = |video| adlx.level(video).map(|level| (video, level));
            found.extend(all.into_iter().find_map(one));
        }
        found
    }

    /// Sets it and reads it again, as `set_color`.
    pub fn set_video(video: Video, level: u32) -> Result<(), String> {
        let none = "not offered by the driver";
        let now = match video {
            Video::RtxSuper | Video::RtxHdr => {
                let panel = Panel::open().ok_or(none)?;
                panel.level(video).ok_or(none)?;
                panel.set(video, level)?;
                panel.level(video)
            }
            Video::AmdSuper | Video::AmdUpscale => {
                let adlx = Adlx::start().ok_or(none)?;
                adlx.level(video).ok_or(none)?;
                adlx.set(video, level)?;
                adlx.level(video)
            }
        };
        if now == Some(level) {
            Ok(())
        } else {
            Err(format!("{now:?}"))
        }
    }

    pub fn custom_sizes(device: &str) -> Result<Vec<(u32, u32)>, String> {
        let sizes = Sizes::of(device).ok_or(super::NO_CUSTOM)?;
        Ok(sizes
            .all()?
            .iter()
            .map(|one| (one.width, one.height))
            .collect())
    }

    pub fn add_size(
        device: &str,
        size: (u32, u32),
        native: (u32, u32),
        hz: u32,
    ) -> Result<(), String> {
        let sizes = Sizes::of(device).ok_or(super::NO_CUSTOM)?;
        if sizes
            .all()?
            .iter()
            .any(|one| (one.width, one.height) == size)
        {
            return Ok(());
        }
        sizes.add(size, native, hz)
    }

    pub fn remove_size(device: &str, size: (u32, u32)) -> Result<(), String> {
        let sizes = Sizes::of(device).ok_or(super::NO_CUSTOM)?;
        let all = sizes.all()?;
        let ours = all
            .into_iter()
            .filter(|one| (one.width, one.height) == size);
        ours.into_iter().try_for_each(|one| sizes.remove(one))
    }

    /// Loads a driver's library: by name from System32, or by its full path.
    /// Never freed: this copy of the app ends right after.
    fn library(path: &str) -> Option<HMODULE> {
        let mut flags = LOAD_LIBRARY_SEARCH_SYSTEM32;
        if path.contains('\\') {
            flags |= LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR;
        }
        // SAFETY: only System32 or an administrator's folder is searched.
        unsafe { LoadLibraryExW(&HSTRING::from(path), None, flags) }.ok()
    }

    /// A function of a library as an address, for `transmute`.
    fn function(library: HMODULE, name: &str) -> Option<unsafe extern "system" fn() -> isize> {
        let name = CString::new(name).ok()?;
        // SAFETY: the name ends with a zero and lives through the call.
        unsafe { GetProcAddress(library, PCSTR(name.as_ptr().cast())) }
    }

    fn done(what: &str, code: i32) -> Result<(), String> {
        if code == 0 {
            Ok(())
        } else {
            Err(format!("{what} ({code})"))
        }
    }

    type Handle = *mut c_void;

    /// "Digital vibrance", 20 bytes.
    #[repr(C)]
    #[derive(Default)]
    struct Vibrance {
        version: u32,
        now: i32,
        min: i32,
        max: i32,
        default: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Hue {
        version: u32,
        now: i32,
        default: i32,
    }

    /// NVAPI writes a struct's size and version (1) in its first field.
    const fn version<T>() -> u32 {
        size_of::<T>() as u32 | 1 << 16
    }

    /// `NV_TIMING` of `nvapi.h`: the signal the screen gets.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Timing {
        horizontal: [u16; 5],
        horizontal_sync: u8,
        vertical: [u16; 5],
        vertical_sync: u8,
        interlaced: u16,
        clock: u32,
        flag: u32,
        rate: u16,
        rate_thousandths: u32,
        aspect: u32,
        repeated: u16,
        status: u32,
        name: [u8; 40],
    }

    /// `NV_TIMING_INPUT`.
    #[repr(C)]
    struct TimingInput {
        version: u32,
        width: u32,
        height: u32,
        rate: f32,
        /// Interlaced, format and scaling: C gives a whole number to each.
        flags: [u32; 3],
        /// 1: the one the driver would use.
        kind: i32,
    }

    /// `NV_CUSTOM_DISPLAY`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Custom {
        version: u32,
        width: u32,
        height: u32,
        depth: u32,
        format: i32,
        /// x, y, width and height of the part shown: all of it.
        part: [f32; 4],
        ratio: [f32; 2],
        timing: Timing,
        hardware_only: u32,
    }

    const _: () = assert!(
        size_of::<Timing>() == 96 && size_of::<TimingInput>() == 32 && size_of::<Custom>() == 144
    );

    /// NVAPI's answer past the last one of a list.
    const NO_MORE: i32 = -7;

    /// The sizes added to NVIDIA's driver for one screen. NVIDIA documents
    /// these functions in `nvapi.h`.
    struct Sizes {
        screen: u32,
        timing: unsafe extern "C" fn(u32, *mut TimingInput, *mut Timing) -> i32,
        list: unsafe extern "C" fn(u32, u32, *mut Custom) -> i32,
        test: unsafe extern "C" fn(*mut u32, u32, *mut Custom) -> i32,
        save: unsafe extern "C" fn(*mut u32, u32, u32, u32) -> i32,
        revert: unsafe extern "C" fn(*mut u32, u32) -> i32,
        delete: unsafe extern "C" fn(*mut u32, u32, *mut Custom) -> i32,
    }

    impl Sizes {
        /// `None`: the screen is not on an NVIDIA card.
        fn of(device: &str) -> Option<Self> {
            let find = nvapi()?;
            let name = CString::new(device).ok()?;
            let mut screen = 0u32;
            // SAFETY: signatures and numbers of NVIDIA's `nvapi.h` and
            // `nvapi_interface.h`; the name ends with a zero.
            unsafe {
                let number: unsafe extern "C" fn(*const c_char, *mut u32) -> i32 =
                    std::mem::transmute(find(0xAE45_7190)?);
                if number(name.as_ptr(), &mut screen) != 0 {
                    return None;
                }
                Some(Self {
                    screen,
                    timing: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(u32, *mut TimingInput, *mut Timing) -> i32,
                    >(find(0x1751_67E9)?),
                    list: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(u32, u32, *mut Custom) -> i32,
                    >(find(0xA207_2D59)?),
                    test: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(*mut u32, u32, *mut Custom) -> i32,
                    >(find(0x1F7D_B630)?),
                    save: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(*mut u32, u32, u32, u32) -> i32,
                    >(find(0x4988_2876)?),
                    revert: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(*mut u32, u32) -> i32,
                    >(find(0xCBBD_40F0)?),
                    delete: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(*mut u32, u32, *mut Custom) -> i32,
                    >(find(0x552E_5B9B)?),
                })
            }
        }

        fn empty() -> Custom {
            // SAFETY: numbers only: all zeros is a value.
            let mut one: Custom = unsafe { std::mem::zeroed() };
            one.version = version::<Custom>();
            one
        }

        fn all(&self) -> Result<Vec<Custom>, String> {
            let mut found = Vec::new();
            for index in 0..256 {
                let mut one = Self::empty();
                // SAFETY: the version field tells NVAPI the struct's size.
                match unsafe { (self.list)(self.screen, index, &mut one) } {
                    0 => found.push(one),
                    NO_MORE => break,
                    code => done("NVAPI", code)?,
                }
            }
            Ok(found)
        }

        /// Tried on the screen, saved in the driver's list, and taken off the
        /// screen: the app then switches to it as to any other size.
        fn add(&self, size: (u32, u32), native: (u32, u32), hz: u32) -> Result<(), String> {
            let mut asked = TimingInput {
                version: version::<TimingInput>(),
                width: native.0,
                height: native.1,
                rate: hz as f32,
                flags: [0; 3],
                kind: 1,
            };
            let mut one = Self::empty();
            (one.width, one.height, one.depth) = (size.0, size.1, 32);
            one.part = [0., 0., 1., 1.];
            one.ratio = [1., 1.];
            let mut screen = self.screen;
            // SAFETY: as above; one screen and one struct, as said.
            unsafe {
                done(
                    "NVAPI timing",
                    (self.timing)(screen, &mut asked, &mut one.timing),
                )?;
                done("NVAPI", (self.test)(&mut screen, 1, &mut one))?;
                // For this monitor on this socket.
                let saved = done("NVAPI save", (self.save)(&mut screen, 1, 1, 1));
                let back = done("NVAPI back", (self.revert)(&mut screen, 1));
                saved.and(back)
            }
        }

        fn remove(&self, mut one: Custom) -> Result<(), String> {
            one.version = version::<Custom>();
            let mut screen = self.screen;
            // SAFETY: as above.
            done("NVAPI", unsafe { (self.delete)(&mut screen, 1, &mut one) })
        }
    }

    /// NVAPI started: what finds its functions by their number.
    fn nvapi() -> Option<impl Fn(u32) -> Option<*const c_void>> {
        let query = function(library("nvapi64.dll")?, "nvapi_QueryInterface")?;
        // SAFETY: the signatures of NVIDIA's `nvapi.h`.
        unsafe {
            let query: unsafe extern "C" fn(u32) -> *const c_void = std::mem::transmute(query);
            let find = move |number| {
                let found = query(number);
                (!found.is_null()).then_some(found)
            };
            let start: unsafe extern "C" fn() -> i32 = std::mem::transmute(find(0x0150_E828)?);
            (start() == 0).then_some(find)
        }
    }

    /// NVAPI: every function comes from one, by its number.
    struct Nvidia {
        handle: unsafe extern "C" fn(*const c_char, *mut Handle) -> i32,
        vibrance: unsafe extern "C" fn(Handle, u32, *mut Vibrance) -> i32,
        set_vibrance: unsafe extern "C" fn(Handle, u32, *mut Vibrance) -> i32,
        hue: unsafe extern "C" fn(Handle, u32, *mut Hue) -> i32,
        set_hue: unsafe extern "C" fn(Handle, u32, i32) -> i32,
    }

    impl Nvidia {
        fn load() -> Option<Self> {
            let find = nvapi()?;
            // SAFETY: the signatures and numbers are those the open source
            // programs that use NVAPI share (NvAPIWrapper, NVIDIA_NvAPI).
            unsafe {
                Some(Self {
                    handle: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(*const c_char, *mut Handle) -> i32,
                    >(find(0x35C2_9134)?),
                    vibrance: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(Handle, u32, *mut Vibrance) -> i32,
                    >(find(0x0E45_002D)?),
                    set_vibrance: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(Handle, u32, *mut Vibrance) -> i32,
                    >(find(0x4A82_C2B1)?),
                    hue: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(Handle, u32, *mut Hue) -> i32,
                    >(find(0x95B6_4341)?),
                    set_hue: std::mem::transmute::<
                        *const c_void,
                        unsafe extern "C" fn(Handle, u32, i32) -> i32,
                    >(find(0xF5A0_F22C)?),
                })
            }
        }

        /// The screen, when it is on an NVIDIA card.
        fn screen(&self, device: &str) -> Option<Handle> {
            let name = CString::new(device).ok()?;
            let mut screen = null_mut();
            // SAFETY: the name ends with a zero; the handle is written there.
            (unsafe { (self.handle)(name.as_ptr(), &mut screen) } == 0).then_some(screen)
        }

        fn read_vibrance(&self, screen: Handle) -> Option<Vibrance> {
            let mut found = Vibrance {
                version: version::<Vibrance>(),
                ..Vibrance::default()
            };
            // SAFETY: the version field tells NVAPI the struct's size.
            (unsafe { (self.vibrance)(screen, 0, &mut found) } == 0 && found.min < found.max)
                .then_some(found)
        }

        fn levels(&self, device: &str) -> Vec<Level> {
            let Some(screen) = self.screen(device) else {
                return Vec::new();
            };
            let vibrance = self.read_vibrance(screen).map(|found| Level {
                part: Part::Vibrance,
                now: found.now,
                min: found.min,
                max: found.max,
                default: found.default,
                step: 1,
                light: false,
            });
            let mut hue = Hue {
                version: version::<Hue>(),
                ..Hue::default()
            };
            // SAFETY: as above.
            let hue = (unsafe { (self.hue)(screen, 0, &mut hue) } == 0).then_some(Level {
                part: Part::Hue,
                now: hue.now,
                min: 0,
                max: 359,
                default: hue.default,
                step: 1,
                light: false,
            });
            vibrance.into_iter().chain(hue).collect()
        }

        fn set(&self, device: &str, part: Part, value: i32) -> Result<(), String> {
            let screen = self.screen(device).ok_or("no screen")?;
            if part == Part::Hue {
                // SAFETY: a handle NVAPI gave and a number in its range.
                return done("NVAPI", unsafe { (self.set_hue)(screen, 0, value) });
            }
            let mut asked = self.read_vibrance(screen).ok_or("no vibrance")?;
            asked.version = version::<Vibrance>();
            asked.now = value;
            // SAFETY: as in `read_vibrance`.
            done("NVAPI", unsafe {
                (self.set_vibrance)(screen, 0, &mut asked)
            })
        }
    }

    const PATH: usize = 256;

    /// `AdapterInfo` of AMD's `adl_structures.h`.
    #[repr(C)]
    #[derive(Clone)]
    struct Adapter {
        size: i32,
        index: i32,
        udid: [u8; PATH],
        bus: i32,
        device: i32,
        function: i32,
        vendor: i32,
        name: [u8; PATH],
        display: [u8; PATH],
        present: i32,
        exists: i32,
        driver: [u8; PATH],
        driver_ext: [u8; PATH],
        pnp: [u8; PATH],
        os_index: i32,
    }

    /// `ADLDisplayInfo` of the same file.
    #[repr(C)]
    struct Shown {
        logical: i32,
        physical: i32,
        logical_adapter: i32,
        physical_adapter: i32,
        controller: i32,
        name: [u8; PATH],
        maker: [u8; PATH],
        kind: i32,
        output: i32,
        connector: i32,
        mask: i32,
        value: i32,
    }

    /// The sizes the C header gives them.
    const _: () = assert!(size_of::<Adapter>() == 1572 && size_of::<Shown>() == 552);

    /// Connected, and in use on the desktop.
    const IN_USE: i32 = 0x1 | 0x2;

    /// ADL asks the program for the memory of its lists. Never given back:
    /// this copy of the app ends right after.
    unsafe extern "system" fn memory(size: i32) -> *mut c_void {
        let words = (size.max(0) as usize).div_ceil(8);
        Box::leak(vec![0u64; words].into_boxed_slice())
            .as_mut_ptr()
            .cast()
    }

    type Memory = unsafe extern "system" fn(i32) -> *mut c_void;

    /// ADL, documented by AMD (GPUOpen, display-library).
    struct Amd {
        context: Handle,
        count: unsafe extern "C" fn(Handle, *mut i32) -> i32,
        adapters: unsafe extern "C" fn(Handle, *mut Adapter, i32) -> i32,
        shown: unsafe extern "C" fn(Handle, i32, *mut i32, *mut *mut Shown, i32) -> i32,
        #[allow(clippy::type_complexity)]
        color: unsafe extern "C" fn(
            Handle,
            i32,
            i32,
            i32,
            *mut i32,
            *mut i32,
            *mut i32,
            *mut i32,
            *mut i32,
        ) -> i32,
        set_color: unsafe extern "C" fn(Handle, i32, i32, i32, i32) -> i32,
    }

    impl Amd {
        fn load() -> Option<Self> {
            let module = library("atiadlxx.dll")?;
            let find = |name: &str| function(module, &format!("ADL2_{name}"));
            // SAFETY: the signatures are those of AMD's headers and sample.
            unsafe {
                let create: unsafe extern "C" fn(Memory, i32, *mut Handle) -> i32 =
                    std::mem::transmute(find("Main_Control_Create")?);
                let mut context = null_mut();
                // 1: only the adapters in use.
                if create(memory, 1, &mut context) != 0 {
                    return None;
                }
                Some(Self {
                    context,
                    count: std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "C" fn(Handle, *mut i32) -> i32,
                    >(find("Adapter_NumberOfAdapters_Get")?),
                    adapters: std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "C" fn(Handle, *mut Adapter, i32) -> i32,
                    >(find("Adapter_AdapterInfo_Get")?),
                    shown: std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "C" fn(Handle, i32, *mut i32, *mut *mut Shown, i32) -> i32,
                    >(find("Display_DisplayInfo_Get")?),
                    color: std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "C" fn(
                            Handle,
                            i32,
                            i32,
                            i32,
                            *mut i32,
                            *mut i32,
                            *mut i32,
                            *mut i32,
                            *mut i32,
                        ) -> i32,
                    >(find("Display_Color_Get")?),
                    set_color: std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "C" fn(Handle, i32, i32, i32, i32) -> i32,
                    >(find("Display_Color_Set")?),
                })
            }
        }

        /// ADL's numbers of the adapter and of the screen.
        fn screen(&self, device: &str) -> Option<(i32, i32)> {
            let mut count = 0;
            // SAFETY: the list has the length ADL gave, and its size goes along.
            let adapters = unsafe {
                if (self.count)(self.context, &mut count) != 0 || count <= 0 {
                    return None;
                }
                let mut list = vec![std::mem::zeroed::<Adapter>(); count as usize];
                let size = (size_of::<Adapter>() * list.len()) as i32;
                if (self.adapters)(self.context, list.as_mut_ptr(), size) != 0 {
                    return None;
                }
                list
            };
            let named = |adapter: &&Adapter| {
                let end = adapter.display.iter().position(|&byte| byte == 0);
                adapter.present != 0
                    && adapter.display[..end.unwrap_or(PATH)]
                        .eq_ignore_ascii_case(device.as_bytes())
            };
            adapters.iter().filter(named).find_map(|adapter| {
                let (mut count, mut list) = (0, null_mut());
                // SAFETY: ADL fills a list from `memory`, `count` long.
                let shown = unsafe {
                    let code = (self.shown)(self.context, adapter.index, &mut count, &mut list, 0);
                    if code != 0 || list.is_null() || count <= 0 {
                        return None;
                    }
                    std::slice::from_raw_parts(list, count as usize)
                };
                let here = shown.iter().find(|one| {
                    one.logical_adapter == adapter.index && one.value & IN_USE == IN_USE
                })?;
                Some((adapter.index, here.logical))
            })
        }

        /// ADL's number of a color.
        fn number(part: Part) -> Option<i32> {
            match part {
                Part::Brightness => Some(1),
                Part::Contrast => Some(2),
                Part::Saturation => Some(4),
                Part::Hue => Some(8),
                Part::Vibrance | Part::Gamma => None,
            }
        }

        fn levels(&self, device: &str) -> Vec<Level> {
            let Some((adapter, screen)) = self.screen(device) else {
                return Vec::new();
            };
            let read = |part| {
                let (mut now, mut default, mut min, mut max, mut step) = (0, 0, 0, 0, 0);
                // SAFETY: five numbers ADL writes.
                let code = unsafe {
                    (self.color)(
                        self.context,
                        adapter,
                        screen,
                        Self::number(part)?,
                        &mut now,
                        &mut default,
                        &mut min,
                        &mut max,
                        &mut step,
                    )
                };
                (code == 0 && min < max).then_some(Level {
                    part,
                    now,
                    min,
                    max,
                    default,
                    step: step.max(1),
                    light: false,
                })
            };
            Part::ALL.into_iter().filter_map(read).collect()
        }

        fn set(&self, device: &str, part: Part, value: i32) -> Result<(), String> {
            let (adapter, screen) = self.screen(device).ok_or("no screen")?;
            let number = Self::number(part).ok_or("no such color")?;
            // SAFETY: numbers ADL gave, and one in its range.
            done("ADL", unsafe {
                (self.set_color)(self.context, adapter, screen, number, value)
            })
        }
    }

    /// NVIDIA's control panel library, that of the NVIDIA app or the
    /// driver's own: each has its numbers for the same setting. Only these
    /// numbers are asked: an unknown one can crash it. As found by the open
    /// source program RHI (RtxVideoService.cs).
    struct Panel {
        app: bool,
        close: unsafe extern "system" fn() -> i32,
        get: Setting,
        set: Setting,
        execute: unsafe extern "system" fn(u32, *const c_void, i32) -> i32,
    }

    type Setting = unsafe extern "system" fn(u32, *mut u64, u32, *mut u32, u64) -> i32;

    /// Of the driver's library, super resolution then HDR: the level, and
    /// whether the card can.
    const DRIVER_LEVEL: [u32; 2] = [0x308, 0x309];
    const DRIVER_CAN: [u32; 2] = [0x30C, 0x30D];
    /// HDR on, as NVIDIA's own panel writes it there.
    const DRIVER_HDR_ON: u32 = 5;
    /// Of the app's: both together with their size, and the level to set.
    const APP_STATE: [(u32, u64); 2] = [(0x315, 20), (0x318, 48)];
    const APP_LEVEL: [u32; 2] = [0x317, 0x31A];
    /// Makes the driver use what was set.
    const APPLY: u32 = 0x10000;
    /// More than any setting asked here takes.
    const ROOM: usize = 256;

    impl Drop for Panel {
        fn drop(&mut self) {
            // SAFETY: opened in `load`.
            unsafe { (self.close)() };
        }
    }

    impl Panel {
        fn open() -> Option<Self> {
            let nvidia = |name: &String| name.to_uppercase().contains("NVIDIA");
            if !crate::display::adapters().iter().any(nvidia) {
                return None;
            }
            let app = crate::shortcuts::known(&FOLDERID_ProgramFiles)
                .ok()
                .map(|programs: PathBuf| {
                    programs.join(r"NVIDIA Corporation\NVIDIA App\NvCpl\NvCpl.dll")
                })
                .filter(|path| path.is_file())
                .and_then(|path| Self::load(&path.to_string_lossy(), true))
                // Left behind by an app uninstalled: it says it can't.
                .filter(|panel| panel.level(Video::RtxSuper).is_some());
            // By its full path: the name alone would give the app's library again,
            // already loaded, which takes other numbers.
            let driver = crate::drivers::system32("nvcpl.dll");
            app.or_else(|| Self::load(&driver.to_string_lossy(), false))
        }

        fn load(path: &str, app: bool) -> Option<Self> {
            let module = library(path)?;
            let find = |name: &str| function(module, &format!("NvCplApi{name}"));
            // SAFETY: the signatures are those RHI uses.
            unsafe {
                let start: unsafe extern "system" fn(*const c_void, *const c_void) -> i32 =
                    std::mem::transmute(find("Init")?);
                let panel = Self {
                    app,
                    close: std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "system" fn() -> i32,
                    >(find("Close")?),
                    get: std::mem::transmute::<unsafe extern "system" fn() -> isize, Setting>(
                        find("GetSetting")?,
                    ),
                    set: std::mem::transmute::<unsafe extern "system" fn() -> isize, Setting>(
                        find("SetSetting")?,
                    ),
                    execute: std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "system" fn(u32, *const c_void, i32) -> i32,
                    >(find("Execute")?),
                };
                if start(std::ptr::null(), std::ptr::null()) != 0 {
                    // Not opened: nothing to close.
                    std::mem::forget(panel);
                    return None;
                }
                Some(panel)
            }
        }

        fn read(&self, setting: u32, bytes: u64) -> Option<[u32; ROOM]> {
            let mut target = 0;
            let mut found = [0; ROOM];
            // SAFETY: there is far more room than the size said.
            let code = unsafe { (self.get)(1, &mut target, setting, found.as_mut_ptr(), bytes) };
            (code == 0).then_some(found)
        }

        /// The level in use; `None` when the card can't.
        fn level(&self, video: Video) -> Option<u32> {
            let at = usize::from(video == Video::RtxHdr);
            let (can, level) = if self.app {
                let (setting, bytes) = APP_STATE[at];
                let state = self.read(setting, bytes)?;
                (state[0] != 0, state[1])
            } else {
                let level = self.read(DRIVER_LEVEL[at], 4)?[0];
                let can = (self.read(DRIVER_CAN[at], 4)).is_some_and(|can| can[0] != 0);
                // Some drivers say no while it is off.
                let rtx = || {
                    crate::display::adapters()
                        .iter()
                        .any(|name| name.contains("RTX"))
                };
                (can || level != 0 || rtx(), level)
            };
            let level = match video {
                Video::RtxHdr => u32::from(level != 0),
                _ => level,
            };
            (can && level <= 5).then_some(level)
        }

        fn set(&self, video: Video, level: u32) -> Result<(), String> {
            let hdr = video == Video::RtxHdr;
            let settings = if self.app { APP_LEVEL } else { DRIVER_LEVEL };
            let setting = settings[usize::from(hdr)];
            let mut target = 0;
            let mut asked = [0; ROOM];
            asked[0] = if hdr && !self.app {
                level * DRIVER_HDR_ON
            } else {
                level
            };
            // SAFETY: as in `read`.
            unsafe {
                done(
                    "NvCpl",
                    (self.set)(1, &mut target, setting, asked.as_mut_ptr(), 4),
                )?;
                done("NvCpl", (self.execute)(APPLY, std::ptr::null(), -1))
            }
        }
    }

    /// ADLX, documented by AMD (GPUOpen, ADLX): objects whose first field is
    /// the table of their functions, in the order of its C headers.
    struct Adlx {
        end: unsafe extern "C" fn() -> i32,
        /// `IADLXMultimediaServices`.
        services: Handle,
        /// `IADLXGPU` of each card.
        cards: Vec<Handle>,
    }

    type Give = unsafe extern "system" fn(Handle, *mut Handle) -> i32;
    type Name = unsafe extern "system" fn(Handle, *const u16, *mut Handle) -> i32;
    type Length = unsafe extern "system" fn(Handle) -> u32;
    type At = unsafe extern "system" fn(Handle, u32, *mut Handle) -> i32;
    type For = unsafe extern "system" fn(Handle, Handle, *mut Handle) -> i32;
    type Tell = unsafe extern "system" fn(Handle, *mut u8) -> i32;
    type Turn = unsafe extern "system" fn(Handle, u8) -> i32;

    /// The place of a function in the table of its object.
    mod slot {
        pub const SYSTEM_CARDS: usize = 1;
        /// `IADLXSystem` has no `Acquire` and `Release` before it.
        pub const SYSTEM_QUERY: usize = 2;
        pub const SYSTEM2_MULTIMEDIA: usize = 4;
        pub const LIST_SIZE: usize = 3;
        pub const LIST_AT: usize = 11;
        pub const SERVICES_UPSCALE: usize = 4;
        pub const SERVICES_SUPER: usize = 5;
        pub const VIDEO_CAN: usize = 3;
        pub const VIDEO_ON: usize = 4;
        pub const SUPER_SET: usize = 5;
        pub const UPSCALE_SET: usize = 7;
    }

    /// A function of an object, for `transmute`.
    ///
    /// # Safety
    /// `object` is one ADLX gave, with at least `slot` + 1 functions.
    unsafe fn of(object: Handle, slot: usize) -> *const c_void {
        unsafe { *(*object.cast::<*const *const c_void>()).add(slot) }
    }

    /// The object a call gave, when it did.
    fn given(call: impl FnOnce(*mut Handle) -> i32) -> Option<Handle> {
        let mut object = null_mut();
        (call(&mut object) == 0 && !object.is_null()).then_some(object)
    }

    impl Drop for Adlx {
        fn drop(&mut self) {
            // SAFETY: started in `start`; its objects are not used after.
            unsafe { (self.end)() };
        }
    }

    impl Adlx {
        /// Without AMD's driver there is no such library.
        fn start() -> Option<Self> {
            let module = library("amdadlx64.dll")?;
            // SAFETY: the signatures and the order of the functions are those
            // of AMD's headers (ISystem.h, ISystem2.h, IMultiMedia.h).
            unsafe {
                type Plain = unsafe extern "system" fn() -> isize;
                let version = std::mem::transmute::<Plain, unsafe extern "C" fn(*mut u64) -> i32>(
                    function(module, "ADLXQueryFullVersion")?,
                );
                let start = std::mem::transmute::<
                    Plain,
                    unsafe extern "C" fn(u64, *mut Handle) -> i32,
                >(function(module, "ADLXInitialize")?);
                let end = std::mem::transmute::<Plain, unsafe extern "C" fn() -> i32>(function(
                    module,
                    "ADLXTerminate",
                )?);
                // The driver's own version, so that it never says ours is newer.
                let mut own = 0;
                if version(&mut own) != 0 {
                    return None;
                }
                let system = given(|to| start(own, to))?;
                let mut adlx = Self {
                    end,
                    services: null_mut(),
                    cards: Vec::new(),
                };
                let name = HSTRING::from("IADLXSystem2");
                let query: Name = std::mem::transmute(of(system, slot::SYSTEM_QUERY));
                let newer = given(|to| query(system, name.as_ptr(), to))?;
                let services: Give = std::mem::transmute(of(newer, slot::SYSTEM2_MULTIMEDIA));
                adlx.services = given(|to| services(newer, to))?;
                let cards: Give = std::mem::transmute(of(system, slot::SYSTEM_CARDS));
                let list = given(|to| cards(system, to))?;
                let size: Length = std::mem::transmute(of(list, slot::LIST_SIZE));
                let at: At = std::mem::transmute(of(list, slot::LIST_AT));
                adlx.cards = (0..size(list))
                    .filter_map(|one| given(|to| at(list, one, to)))
                    .collect();
                Some(adlx)
            }
        }

        /// The setting on each card that has it.
        fn settings(&self, video: Video) -> Vec<Handle> {
            let slot = match video {
                Video::AmdSuper => slot::SERVICES_SUPER,
                _ => slot::SERVICES_UPSCALE,
            };
            // SAFETY: as in `start`.
            unsafe {
                let find: For = std::mem::transmute(of(self.services, slot));
                (self.cards.iter())
                    .filter_map(|&card| given(|to| find(self.services, card, to)))
                    .filter(|&setting| Self::tell(setting, slot::VIDEO_CAN) == Some(true))
                    .collect()
            }
        }

        fn tell(setting: Handle, slot: usize) -> Option<bool> {
            let mut said = 0u8;
            // SAFETY: both answers are one byte.
            let code = unsafe {
                let tell: Tell = std::mem::transmute(of(setting, slot));
                tell(setting, &mut said)
            };
            (code == 0).then_some(said != 0)
        }

        /// 1 when it is on; `None` without a card that can.
        fn level(&self, video: Video) -> Option<u32> {
            let settings = self.settings(video);
            let on = (settings.iter()).filter_map(|&one| Self::tell(one, slot::VIDEO_ON));
            on.reduce(|one, other| one && other).map(u32::from)
        }

        fn set(&self, video: Video, level: u32) -> Result<(), String> {
            let slot = match video {
                Video::AmdSuper => slot::SUPER_SET,
                _ => slot::UPSCALE_SET,
            };
            self.settings(video).into_iter().try_for_each(|setting| {
                // SAFETY: as in `start`; the answer asked is one byte.
                done("ADLX", unsafe {
                    let turn: Turn = std::mem::transmute(of(setting, slot));
                    turn(setting, level as u8)
                })
            })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// By hand: only reads.
        #[test]
        #[ignore = "asks the drivers of this PC"]
        fn what_the_drivers_offer() {
            println!("{:#?}", colors());
            println!("videos: {:?}", videos());
        }
    }
}
