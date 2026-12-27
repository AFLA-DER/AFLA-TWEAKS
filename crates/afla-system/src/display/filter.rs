//! Windows' color filters (Accessibility), for who does not tell some colors
//! apart. They are for all the screens at once.
//!
//! The settings are Windows' own. What draws them is its broker for these tools:
//! asked to start the filter, it reads the settings again and turns it on or off
//! by `Active` (its command for the shortcut, instead, only turns it over). The
//! filter in use has a copy of the settings that wins over them, so that goes
//! first. Tried on 27/12/2026: on, another filter, off.

/// Windows' filters, by its numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Gray,
    Inverted,
    GrayInverted,
    /// Deuteranopia.
    GreenWeak,
    /// Protanopia.
    RedWeak,
    /// Tritanopia.
    BlueYellow,
}

impl Filter {
    /// In the order of the page: the ones for who confuses some colors first.
    pub const ALL: [Filter; 6] = [
        Filter::GreenWeak,
        Filter::RedWeak,
        Filter::BlueYellow,
        Filter::Gray,
        Filter::Inverted,
        Filter::GrayInverted,
    ];

    fn of(number: u32) -> Option<Self> {
        (Self::ALL.into_iter()).find(|filter| *filter as u32 == number)
    }

    /// The other ones have no intensity and no boost.
    pub fn adjustable(self) -> bool {
        matches!(self, Self::GreenWeak | Self::RedWeak | Self::BlueYellow)
    }
}

/// Windows' own values, when nobody chose others.
const INTENSITY: u32 = 100;
const BOOST: u32 = 70;

/// The filter as Windows has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub on: bool,
    /// The one in use, or the one it turns on with.
    pub filter: Filter,
    /// From 0 to 100.
    pub intensity: u32,
    /// How much it strengthens the colors that are confused, from 0 to 100.
    pub boost: u32,
}

impl State {
    /// For the originals. Off is off, whatever filter would be next.
    pub fn saved(&self) -> String {
        if !self.on {
            return "off".into();
        }
        let numbers = [self.filter as u32, self.intensity, self.boost];
        numbers.map(|number| number.to_string()).join(",")
    }

    /// This one, as `saved` says it was.
    pub fn back_to(self, saved: &str) -> Option<Self> {
        if saved == "off" {
            return Some(Self { on: false, ..self });
        }
        let mut numbers = saved.split(',').map(|number| number.parse::<u32>().ok());
        let mut next = || numbers.next().flatten();
        Some(Self {
            on: true,
            filter: Filter::of(next()?)?,
            intensity: next()?,
            boost: next()?,
        })
    }
}

/// `running`: the accessibility tools Windows has on, by comma; `active`: its
/// setting, that can be behind; `kinds`: the filter in use and the chosen one.
/// Without either, the first one is the default.
fn state(
    running: &str,
    active: Option<u32>,
    kinds: [Option<u32>; 2],
    [intensity, boost]: [Option<u32>; 2],
) -> Result<State, String> {
    let listed = running
        .split(',')
        .any(|tool| tool.trim().eq_ignore_ascii_case(NAME));
    let on = listed || active.unwrap_or(0) != 0;
    let kind = if on { kinds[0].or(kinds[1]) } else { kinds[1] }.unwrap_or(0);
    let filter = match Filter::of(kind) {
        Some(filter) => filter,
        // A filter of a later Windows that is off is in nobody's way.
        None if !on => Filter::Gray,
        None => return Err(format!("unknown filter {kind}")),
    };
    Ok(State {
        on,
        filter,
        intensity: intensity.unwrap_or(INTENSITY).min(100),
        boost: boost.unwrap_or(BOOST).min(100),
    })
}

/// Windows' name for it among its tools.
const NAME: &str = "colorfiltering";

#[cfg(windows)]
mod imp {
    use std::time::{Duration, Instant};

    use super::{NAME, State, state};
    use crate::tweaks::{delete_key, read_dword, read_text, write_dword};

    const KEY: &str = r"Software\Microsoft\ColorFiltering";
    const TOOLS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Accessibility";
    const IN_USE: &str =
        r"Software\Microsoft\Windows NT\CurrentVersion\Accessibility\ATConfig\colorfiltering";
    /// How long Windows has to say that it did it.
    const ANSWER: Duration = Duration::from_secs(4);

    pub fn read() -> Result<State, String> {
        state(
            &read_text(TOOLS, "Configuration")?.unwrap_or_default(),
            read_dword(KEY, "Active")?,
            [
                read_dword(IN_USE, "FilterType")?,
                read_dword(KEY, "FilterType")?,
            ],
            [read_dword(KEY, "Intensity")?, read_dword(KEY, "Gain")?],
        )
    }

    pub fn set(to: State) -> Result<(), String> {
        let now = read()?;
        // A value nobody chose stays absent.
        if now.intensity != to.intensity {
            write_dword(KEY, "Intensity", Some(to.intensity))?;
        }
        if now.boost != to.boost {
            write_dword(KEY, "Gain", Some(to.boost))?;
        }
        write_dword(KEY, "FilterType", Some(to.filter as u32))?;
        write_dword(KEY, "Active", Some(to.on.into()))?;
        delete_key(IN_USE)?;
        let windows = std::env::var_os("SystemRoot").ok_or("no Windows folder")?;
        let broker = std::path::Path::new(&windows).join(r"System32\AtBroker.exe");
        // Its exit code is 1 also when it did it: what Windows has tells.
        std::process::Command::new(broker)
            .args(["/start", NAME])
            .status()
            .map_err(|error| error.to_string())?;
        let asked = Instant::now();
        loop {
            let running = read_text(TOOLS, "Configuration")?.unwrap_or_default();
            if running.split(',').any(|tool| tool == NAME) == to.on {
                return Ok(());
            }
            if asked.elapsed() > ANSWER {
                return Err("Windows did not answer".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::State;

    pub fn read() -> Result<State, String> {
        Err("Windows only".into())
    }

    pub fn set(_: State) -> Result<(), String> {
        Err("Windows only".into())
    }
}

/// Turns the filter on or off, or changes it; waits until Windows has done it.
pub use imp::{read, set};

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(running: &str, active: Option<u32>, kinds: [Option<u32>; 2]) -> Result<State, String> {
        state(running, active, kinds, [None, None])
    }

    #[test]
    fn only_a_filter_that_is_on_counts() {
        let on = |active, kind| seen("", active, [None, kind]).map(|state| state.on);
        assert_eq!(on(None, None), Ok(false));
        assert_eq!(on(Some(0), Some(3)), Ok(false));
        assert_eq!(on(Some(1), None), Ok(true));
        let now = seen("", Some(1), [None, Some(5)]).unwrap();
        assert_eq!(now.filter, Filter::BlueYellow);
        // A number of a later Windows: on, but which one is not known.
        assert!(on(Some(1), Some(9)).is_err());
        assert_eq!(on(Some(0), Some(9)), Ok(false));
    }

    /// As it was found on 25/12/2026, after Windows' command.
    #[test]
    fn a_running_filter_counts_even_with_its_setting_off() {
        let now = seen("magnifier,colorfiltering", Some(0), [Some(3), Some(0)]).unwrap();
        assert!(now.on && now.filter == Filter::GreenWeak);
        let off = seen("magnifier", Some(0), [Some(3), Some(5)]).unwrap();
        assert!(!off.on && off.filter == Filter::BlueYellow);
    }

    #[test]
    fn what_was_there_comes_back() {
        let was = State {
            on: true,
            filter: Filter::RedWeak,
            intensity: 80,
            boost: 40,
        };
        let off = State { on: false, ..was };
        assert_eq!(off.back_to(&was.saved()), Some(was));
        assert_eq!(was.back_to(&off.saved()), Some(off));
        assert_eq!(was.back_to("7,100,70"), None);
        // Off is the same whatever filter is next, so nothing is left changed.
        let other = State {
            filter: Filter::Gray,
            ..off
        };
        assert_eq!(off.saved(), other.saved());
    }

    /// Changes the colors of all the screens for some seconds.
    #[test]
    #[ignore = "changes the real screens"]
    fn goes_on_changes_and_goes_off() {
        let before = read().unwrap();
        assert!(!before.on, "a filter is on: leave it");
        for filter in [Filter::GreenWeak, Filter::Gray] {
            let to = State {
                on: true,
                filter,
                ..before
            };
            set(to).unwrap();
            assert_eq!(read().unwrap(), to);
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
        set(before).unwrap();
        assert_eq!(read().unwrap(), before);
    }
}
