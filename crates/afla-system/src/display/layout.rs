//! Where the screens are, their size and how they are turned (0.4.0): all
//! changed together, tried first and saved only when kept, as a single mode
//! is (see `super::set_mode`). No administrator rights.

use afla_core::screens::Placed;

/// The diagonals that make sense, in tenths of an inch.
pub const INCHES: std::ops::RangeInclusive<u16> = 50..=1500;

/// What Windows says of a size of another shape than the screen's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filling {
    /// Widened to the whole screen.
    Whole,
    /// The driver doesn't say: it answers so also when it scales the picture
    /// itself (seen on NVIDIA, 28/12/2026).
    Unsure,
    /// In the middle, with black bars.
    Bars,
}

/// A screen as it is now, and what it can be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub now: Placed,
    /// Windows' short name, e.g. `\\.\DISPLAY1`.
    pub device: String,
    /// Its own name, e.g. "LG ULTRAGEAR".
    pub name: String,
    pub main: bool,
    /// The sizes it offers, not turned, the largest first.
    pub sizes: Vec<(i32, i32)>,
    /// Its diagonal in tenths of an inch, as the monitor says it. Some say it
    /// wrong, and projectors say none.
    pub inches: Option<u16>,
    /// `None`: Windows doesn't say.
    pub filling: Option<Filling>,
}

#[cfg(not(windows))]
pub fn spots() -> Result<Vec<Spot>, i32> {
    Ok(Vec::new())
}

#[cfg(not(windows))]
pub fn names() -> Vec<(String, String)> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn filling(_name: &str) -> Option<Filling> {
    None
}

#[cfg(not(windows))]
pub fn place(_screens: &[Placed]) -> Result<(), i32> {
    Err(0)
}

#[cfg(not(windows))]
pub fn keep() -> Result<(), i32> {
    Err(0)
}

#[cfg(not(windows))]
pub fn put_back() -> Result<(), i32> {
    Ok(())
}

#[cfg(windows)]
pub(super) use imp::{Target, targets};
#[cfg(windows)]
pub use imp::{filling, keep, names, place, put_back, spots};

#[cfg(windows)]
mod imp {
    use std::sync::atomic::Ordering;
    use std::sync::{Mutex, PoisonError};

    use afla_core::screens::{Placed, Turn};
    use windows::Win32::Devices::Display::*;
    use windows::Win32::Foundation::LUID;
    use windows::Win32::Graphics::Gdi::{
        CreateDCW, DISPLAYCONFIG_PATH_MODE_IDX_INVALID, DeleteDC, GetDeviceCaps, HORZSIZE, VERTSIZE,
    };
    use windows::core::{HSTRING, PCWSTR};

    use super::{Filling, INCHES, Spot};
    use crate::display::{CLOSING, SWITCHING};

    /// Windows' whole arrangement: which screen shows what, and the modes.
    #[derive(Clone)]
    pub(super) struct Config {
        pub paths: Vec<DISPLAYCONFIG_PATH_INFO>,
        pub modes: Vec<DISPLAYCONFIG_MODE_INFO>,
    }

    /// The arrangement before the one on trial, to go back to.
    static BEFORE: Mutex<Option<Config>> = Mutex::new(None);

    fn text(wide: &[u16]) -> String {
        let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
        String::from_utf16_lossy(&wide[..end]).trim().to_string()
    }

    fn done(code: i32) -> Result<(), i32> {
        if code == 0 { Ok(()) } else { Err(code) }
    }

    impl Config {
        pub fn now() -> Result<Self, i32> {
            // SAFETY: the two lists have the lengths Windows asked for.
            unsafe {
                let (mut paths, mut modes) = (0u32, 0u32);
                GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes)
                    .ok()
                    .map_err(|error| error.code().0)?;
                let mut config = Self {
                    paths: vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize],
                    modes: vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize],
                };
                QueryDisplayConfig(
                    QDC_ONLY_ACTIVE_PATHS,
                    &mut paths,
                    config.paths.as_mut_ptr(),
                    &mut modes,
                    config.modes.as_mut_ptr(),
                    None,
                )
                .ok()
                .map_err(|error| error.code().0)?;
                config.paths.truncate(paths as usize);
                config.modes.truncate(modes as usize);
                Ok(config)
            }
        }

        pub fn set(&self, flags: SET_DISPLAY_CONFIG_FLAGS) -> Result<(), i32> {
            // SAFETY: both lists live through the call.
            done(unsafe {
                SetDisplayConfig(
                    Some(&self.paths),
                    Some(&self.modes),
                    SDC_USE_SUPPLIED_DISPLAY_CONFIG | flags,
                )
            })
        }

        /// The place in `modes` of what a path draws.
        fn source(&self, path: &DISPLAYCONFIG_PATH_INFO) -> Option<usize> {
            // SAFETY: a plain number, whatever Windows wrote.
            let at = unsafe { path.sourceInfo.Anonymous.modeInfoIdx } as usize;
            let mode = self.modes.get(at)?;
            (mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE).then_some(at)
        }

        /// The screens of the arrangement: Windows' path of the monitor, its
        /// name, and where it is.
        fn screens(&self) -> Vec<(String, Placed)> {
            self.paths
                .iter()
                .filter_map(|path| {
                    let (id, name) = target(path)?;
                    // SAFETY: `source` checked that it is the source's mode.
                    let mode = unsafe { self.modes[self.source(path)?].Anonymous.sourceMode };
                    let turn = turn(path.targetInfo.rotation);
                    // Windows keeps the size as if the screen were not turned.
                    let (width, height) = turn.size((mode.width as i32, mode.height as i32));
                    Some((
                        name,
                        Placed {
                            id,
                            x: mode.position.x,
                            y: mode.position.y,
                            width,
                            height,
                            turn,
                        },
                    ))
                })
                .collect()
        }

        /// The same with these screens where they are asked to be; false when
        /// nothing changes. Those not named stay as they are.
        pub fn with(&mut self, screens: &[Placed]) -> bool {
            let mut changed = false;
            for index in 0..self.paths.len() {
                let path = self.paths[index];
                let Some((source, (id, _))) = self.source(&path).zip(target(&path)) else {
                    continue;
                };
                let Some(asked) = screens.iter().find(|one| one.id.eq_ignore_ascii_case(&id))
                else {
                    continue;
                };
                // SAFETY: `source` checked that it is the source's mode.
                let mode = unsafe { &mut self.modes[source].Anonymous.sourceMode };
                let rotation = rotation(asked.turn);
                let (width, height) = asked.turn.size((asked.width, asked.height));
                let size = (width as u32, height as u32);
                changed |= (mode.position.x, mode.position.y) != (asked.x, asked.y)
                    || (mode.width, mode.height) != size
                    || path.targetInfo.rotation != rotation;
                mode.position.x = asked.x;
                mode.position.y = asked.y;
                let resized = (mode.width, mode.height) != size;
                (mode.width, mode.height) = size;
                let target = &mut self.paths[index].targetInfo;
                target.rotation = rotation;
                if resized {
                    // Windows picks the signal for the new size.
                    target.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
                }
            }
            changed
        }
    }

    fn turn(rotation: DISPLAYCONFIG_ROTATION) -> Turn {
        match rotation {
            DISPLAYCONFIG_ROTATION_ROTATE90 => Turn::Portrait,
            DISPLAYCONFIG_ROTATION_ROTATE180 => Turn::LandscapeFlipped,
            DISPLAYCONFIG_ROTATION_ROTATE270 => Turn::PortraitFlipped,
            _ => Turn::Landscape,
        }
    }

    fn rotation(turn: Turn) -> DISPLAYCONFIG_ROTATION {
        match turn {
            Turn::Landscape => DISPLAYCONFIG_ROTATION_IDENTITY,
            Turn::Portrait => DISPLAYCONFIG_ROTATION_ROTATE90,
            Turn::LandscapeFlipped => DISPLAYCONFIG_ROTATION_ROTATE180,
            Turn::PortraitFlipped => DISPLAYCONFIG_ROTATION_ROTATE270,
        }
    }

    /// Windows' path of a path's monitor, and its name.
    fn target(path: &DISPLAYCONFIG_PATH_INFO) -> Option<(String, String)> {
        let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
        target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
        target.header.adapterId = path.targetInfo.adapterId;
        target.header.id = path.targetInfo.id;
        // SAFETY: the header says what the struct is and how big.
        (unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } == 0).then(|| {
            (
                text(&target.monitorDevicePath),
                text(&target.monitorFriendlyDeviceName),
            )
        })
    }

    /// Windows' short name of what a path draws, e.g. `\\.\DISPLAY1`.
    fn device(path: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
        source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
        source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
        source.header.adapterId = path.sourceInfo.adapterId;
        source.header.id = path.sourceInfo.id;
        // SAFETY: the header says what the struct is and how big.
        (unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } == 0)
            .then(|| text(&source.viewGdiDeviceName))
    }

    impl Config {
        fn names(&self) -> Vec<(String, String)> {
            self.paths
                .iter()
                .filter_map(|path| Some((target(path)?.0, device(path)?)))
                .collect()
        }
    }

    /// A monitor in use, as Windows' other functions want it named.
    pub struct Target {
        pub id: String,
        pub device: String,
        pub adapter: LUID,
        pub number: u32,
        /// What it draws, for the color profiles.
        pub source: u32,
    }

    fn filling_of(path: &DISPLAYCONFIG_PATH_INFO) -> Option<Filling> {
        match path.targetInfo.scaling {
            DISPLAYCONFIG_SCALING_STRETCHED => Some(Filling::Whole),
            DISPLAYCONFIG_SCALING_IDENTITY => Some(Filling::Unsure),
            DISPLAYCONFIG_SCALING_CENTERED | DISPLAYCONFIG_SCALING_ASPECTRATIOCENTEREDMAX => {
                Some(Filling::Bars)
            }
            _ => None,
        }
    }

    impl Config {
        fn path(&self, name: &str) -> Option<usize> {
            (self.paths.iter()).position(|path| device(path).as_deref() == Some(name))
        }
    }

    /// How the picture sits on the screen `name`, whatever its shape.
    pub fn filling(name: &str) -> Option<Filling> {
        let config = Config::now().ok()?;
        filling_of(&config.paths[config.path(name)?])
    }

    pub fn targets() -> Vec<Target> {
        let config = Config::now();
        let paths = config.iter().flat_map(|config| &config.paths);
        paths
            .filter_map(|path| {
                Some(Target {
                    id: target(path)?.0,
                    device: device(path)?,
                    adapter: path.targetInfo.adapterId,
                    number: path.targetInfo.id,
                    source: path.sourceInfo.id,
                })
            })
            .collect()
    }

    /// Every monitor in use: Windows' path of it, and the short name.
    pub fn names() -> Vec<(String, String)> {
        Config::now().map_or(Vec::new(), |config| config.names())
    }

    fn inches(device: &str) -> Option<u16> {
        let name = HSTRING::from(device);
        // SAFETY: the name lives through the call, and what is opened is closed.
        let (wide, high) = unsafe {
            let screen = CreateDCW(PCWSTR(name.as_ptr()), PCWSTR(name.as_ptr()), None, None);
            if screen.is_invalid() {
                return None;
            }
            let side = |which| GetDeviceCaps(Some(screen), which);
            let sides = (side(HORZSIZE), side(VERTSIZE));
            let _ = DeleteDC(screen);
            sides
        };
        // In millimeters.
        let tenths = ((wide as f32).hypot(high as f32) / 2.54).round() as u16;
        INCHES.contains(&tenths).then_some(tenths)
    }

    /// Every screen in use, the main one first.
    pub fn spots() -> Result<Vec<Spot>, i32> {
        let config = Config::now()?;
        let monitors = crate::display::monitors();
        let devices = config.names();
        let mut spots: Vec<Spot> = config
            .screens()
            .into_iter()
            .map(|(name, now)| {
                let device = devices
                    .iter()
                    .find(|(id, _)| *id == now.id)
                    .map_or(String::new(), |(_, device)| device.clone());
                let monitor = monitors.iter().find(|one| one.device == device);
                let (wide, high) = now.turn.size((now.width, now.height));
                // Windows lists the sizes the way the screen is turned now.
                let mut sizes: Vec<(i32, i32)> = monitor
                    .map(|monitor| monitor.resolution_choices(6))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(width, height)| {
                        let (width, height) = (width as i32, height as i32);
                        if (width > height) == (wide > high) {
                            (width, height)
                        } else {
                            (height, width)
                        }
                    })
                    .collect();
                if sizes.is_empty() {
                    sizes.push((wide, high));
                }
                Spot {
                    inches: inches(&device),
                    filling: (config.path(&device))
                        .and_then(|index| filling_of(&config.paths[index])),
                    device,
                    name: monitor.map_or(name, |monitor| monitor.name.clone()),
                    main: (now.x, now.y) == (0, 0),
                    sizes,
                    now,
                }
            })
            .collect();
        spots.sort_by_key(|spot| !spot.main);
        // Screens that show the same thing are one place on the desktop.
        let mut seen = std::collections::HashSet::new();
        spots.retain(|spot| seen.insert((spot.now.x, spot.now.y)));
        Ok(spots)
    }

    /// Tries an arrangement: in use at once and saved nowhere, so a restart
    /// or `put_back` brings back the one before.
    pub fn place(screens: &[Placed]) -> Result<(), i32> {
        // Held until the trial is noted, so closing the app waits for it.
        let _switching = SWITCHING.lock().unwrap_or_else(PoisonError::into_inner);
        if CLOSING.load(Ordering::SeqCst) {
            return Err(-1);
        }
        let before = Config::now()?;
        let mut asked = before.clone();
        if !asked.with(screens) {
            return Ok(());
        }
        // Asked first without changing anything, so a refused arrangement
        // never touches the screens.
        asked.set(SDC_VALIDATE)?;
        let mut kept = BEFORE.lock().unwrap_or_else(PoisonError::into_inner);
        // Set before the switch: whatever happens there, it can go back.
        kept.get_or_insert(before);
        drop(kept);
        asked.set(SDC_APPLY)
    }

    /// Saves the arrangement in use as the one Windows starts with.
    pub fn keep() -> Result<(), i32> {
        Config::now()?.set(SDC_APPLY | SDC_SAVE_TO_DATABASE)?;
        *BEFORE.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }

    /// Back to the arrangement before the trial; nothing without one.
    pub fn put_back() -> Result<(), i32> {
        let before = BEFORE.lock().unwrap_or_else(PoisonError::into_inner).take();
        let Some(before) = before else {
            return Ok(());
        };
        before.set(SDC_APPLY).or_else(|_| {
            // The one Windows has saved for these screens.
            // SAFETY: no lists go with this flag.
            done(unsafe { SetDisplayConfig(None, None, SDC_APPLY | SDC_USE_DATABASE_CURRENT) })
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Read-only: every screen is found, one of them the main one.
        #[test]
        fn reads_the_screens() {
            let Ok(spots) = spots() else { return };
            for spot in &spots {
                assert!(!spot.now.id.is_empty() && !spot.sizes.is_empty());
            }
            assert!(spots.is_empty() || spots.iter().filter(|spot| spot.main).count() == 1);
            // The same arrangement asks for no change.
            let same: Vec<Placed> = spots.into_iter().map(|spot| spot.now).collect();
            assert!(!Config::now().unwrap().with(&same));
        }

        /// AFLA_TEST_SCREEN: a piece of the screen's name. A size of another
        /// shape fills it, then all is as it was.
        #[test]
        #[ignore = "changes a real screen for some seconds"]
        fn a_size_of_another_shape_fills_the_screen() {
            let piece = std::env::var("AFLA_TEST_SCREEN").unwrap();
            let spots = spots().unwrap();
            let spot = spots.iter().find(|one| one.name.contains(&piece)).unwrap();
            let name = spot.device.as_str();
            let before = (crate::display::size(name), filling(name));
            println!("lend {:?}", crate::display::lend(name, 1024, 768));
            let filled = filling(name);
            let during = crate::display::size(name);
            println!("back {:?}", crate::display::put_back(name));
            std::thread::sleep(std::time::Duration::from_secs(2));
            let after = (crate::display::size(name), filling(name));
            println!("{before:?} -> {during:?} {filled:?} -> {after:?}");
            assert_eq!((after, during), (before, Some((1024, 768))));
            assert_eq!(filled, Some(Filling::Whole));
        }

        /// By hand; SDC_VALIDATE only asks, nothing on the screens changes.
        #[test]
        #[ignore = "asks this PC what it would accept"]
        fn what_this_pc_would_accept() {
            let spots = spots().unwrap();
            println!("{spots:#?}");
            let ask = |label: &str, screens: &[Placed]| {
                let mut config = Config::now().unwrap();
                let changed = config.with(screens);
                println!(
                    "{label}: changed {changed}, strict {:?}, with changes {:?}",
                    config.set(SDC_VALIDATE),
                    config.set(SDC_VALIDATE | SDC_ALLOW_CHANGES)
                );
            };
            let now: Vec<Placed> = spots.iter().map(|spot| spot.now.clone()).collect();
            ask("as now", &now);
            for (index, spot) in spots.iter().enumerate() {
                for turn in Turn::ALL {
                    let mut asked = now.clone();
                    let one = &mut asked[index];
                    (one.width, one.height) = turn.size(one.turn.size((one.width, one.height)));
                    one.turn = turn;
                    afla_core::screens::arrange(&mut asked, 0);
                    ask(&format!("{} {turn:?}", spot.name), &asked);
                }
                for &(width, height) in &spot.sizes {
                    let mut asked = now.clone();
                    (asked[index].width, asked[index].height) = (width, height);
                    afla_core::screens::arrange(&mut asked, 0);
                    ask(&format!("{} {width} x {height}", spot.name), &asked);
                }
            }
            let mut moved = now.clone();
            if let Some(last) = moved.last_mut() {
                last.x = -last.width;
                last.y = 0;
            }
            ask("last one on the left", &moved);
        }
    }
}
