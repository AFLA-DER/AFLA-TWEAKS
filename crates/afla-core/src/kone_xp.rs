//! ROCCAT's Kone XP on its cable. Nobody has tried one with this app yet.
//!
//! One report of this mouse resets it when written: no packet here is it.

use crate::mouse::{Change, Dial, State};

pub const VENDOR: u16 = 0x1e7d;
pub const PRODUCT: u16 = 0x2c8b;
pub const USAGE: (u16, u16) = (0xff01, 1);
/// The longest report of the part that takes these.
pub const LONGEST: usize = 1043;
pub const NAME: &str = "ROCCAT Kone XP";

/// The numbers of the reports.
pub const SELECT: u8 = 0x04;
pub const PROFILE: u8 = 0x05;
pub const SETTINGS: u8 = 0x06;
/// Asks for the settings of a set, and not for its buttons.
const OF_SETTINGS: u8 = 0x80;

/// The whole settings report, its number and its checksum included.
pub type Settings = [u8; 174];

const MASK: usize = 5;
const STAGE: usize = 6;
/// Across, then up.
const X: usize = 7;
const Y: usize = 17;
const RATE: usize = 0x1d;
const SUM: usize = 0xac;

const LEVELS: usize = 5;
const DPI: (u16, u16, u16) = (50, 19_000, 50);
/// Each rate at the place of its code.
const RATES: [u16; 4] = [125, 250, 500, 1000];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("ROCCAT", "Kone XP"))
}

/// Which set the next settings report is of.
pub fn select(profile: u8) -> [u8; 4] {
    [SELECT, profile, OF_SETTINGS, 0]
}

/// What the mouse says after `select`: true when the set is ready, false while
/// it works, `None` when it says it can't.
pub fn selected(heard: &[u8]) -> Option<bool> {
    match heard.get(..2)? {
        [SELECT, 2] => None,
        [SELECT, state] => Some(*state == 1),
        _ => Some(false),
    }
}

/// The set in use.
pub fn profile(heard: &[u8]) -> Option<u8> {
    match *heard.first_chunk::<3>()? {
        [PROFILE, _, profile @ 0..5] => Some(profile),
        _ => None,
    }
}

fn sum(report: &Settings) -> u16 {
    report[..SUM]
        .iter()
        .fold(0, |sum, byte| sum.wrapping_add((*byte).into()))
}

/// The settings of `profile`, only if the report is whole and its own.
pub fn settings(profile: u8, heard: &[u8]) -> Option<Settings> {
    let mut report: Settings = *heard.first_chunk()?;
    // Asked with a long buffer, byte 1 can say its length and not the
    // report's, which is the one the checksum covers.
    if report[1] == LONGEST as u8 {
        report[1] = report.len() as u8;
    }
    let whole = report[..3] == [SETTINGS, report.len() as u8, profile]
        && report[SUM..] == sum(&report).to_le_bytes();
    whole.then_some(report)
}

fn dpi_of(report: &Settings, at: usize) -> u16 {
    u16::from_le_bytes([report[at], report[at + 1]]).saturating_mul(DPI.2)
}

fn levels(report: &Settings) -> Vec<usize> {
    (0..LEVELS)
        .filter(|one| report[MASK] >> one & 1 == 1)
        .collect()
}

fn is_dpi(dpi: u16) -> bool {
    (DPI.0..=DPI.1).contains(&dpi) && dpi.is_multiple_of(DPI.2)
}

/// `None` when the report makes no sense.
pub fn state(report: &Settings) -> Option<State> {
    let on = levels(report);
    let dpi: Vec<u16> = on
        .iter()
        .map(|level| dpi_of(report, X + 2 * level))
        .collect();
    if on.is_empty() || !dpi.iter().all(|dpi| is_dpi(*dpi)) {
        return None;
    }
    let mut state = State {
        name: NAME.into(),
        on_cable: true,
        profile: report[2],
        stages: dpi.iter().map(|dpi| [*dpi; 2]).collect(),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        most_stages: on.len(),
        same_stages: true,
        ..Default::default()
    };
    if let Some(at) = on
        .iter()
        .position(|level| *level == usize::from(report[STAGE]))
    {
        state.dials.insert(Dial::Stage, at as u16 + 1);
    }
    if let Some(rate) = RATES.get(usize::from(report[RATE])) {
        state.dials.insert(Dial::Rate, *rate);
        state.choices.insert(Dial::Rate, RATES.to_vec());
    }
    Some(state)
}

/// The report to write back: the one that was read, with only that changed.
pub fn tell(change: &Change, report: &Settings) -> Option<Settings> {
    state(report)?;
    let mut report = *report;
    let on = levels(&report);
    match change {
        Change::Dial(Dial::Rate, rate) => {
            report[RATE] = RATES.iter().position(|one| one == rate)? as u8;
        }
        Change::Dial(Dial::Stage, step) => {
            report[STAGE] = *on.get(usize::from(*step).checked_sub(1)?)? as u8;
        }
        Change::Stages(stages) => {
            let fits = |&[x, y]: &[u16; 2]| x == y && is_dpi(x);
            if stages.len() != on.len() || !stages.iter().all(fits) {
                return None;
            }
            for (level, [dpi, _]) in on.iter().zip(stages) {
                // The maker's program writes only across: what is up is
                // written only when across changes.
                if dpi_of(&report, X + 2 * level) != *dpi {
                    for at in [X + 2 * level, Y + 2 * level] {
                        report[at..at + 2].copy_from_slice(&(dpi / DPI.2).to_le_bytes());
                    }
                }
            }
        }
        _ => return None,
    }
    let sum = sum(&report).to_le_bytes();
    report[SUM..].copy_from_slice(&sum);
    Some(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// The second set of the mouse: 1800 DPI.
    const HEARD: [u8; 174] = [
        0x06, 0xae, 0x01, 0x06, 0x06, 0x01, 0x00, 0x24, 0x00, 0x1e, 0x00, 0x18, 0x00, 0x20, 0x00,
        0x40, 0x00, 0x08, 0x00, 0x10, 0x00, 0x18, 0x00, 0x20, 0x00, 0x40, 0x00, 0x00, 0x00, 0x03,
        0x04, 0x01, 0xb7, 0x0f, 0x00, 0x00, 0x14, 0xff, 0xff, 0x01, 0x00, 0x64, 0x14, 0xff, 0xff,
        0x01, 0x00, 0x64, 0x14, 0xff, 0xff, 0x0e, 0x00, 0x64, 0x14, 0xff, 0xff, 0x0e, 0x00, 0x64,
        0x14, 0xff, 0xff, 0x21, 0x00, 0x64, 0x14, 0xff, 0xff, 0x21, 0x00, 0x64, 0x14, 0xff, 0xff,
        0x31, 0x00, 0x64, 0x14, 0xff, 0xff, 0x31, 0x00, 0x64, 0x14, 0xff, 0xff, 0x41, 0x00, 0x64,
        0x14, 0xff, 0xfa, 0x5d, 0x00, 0x64, 0x14, 0xff, 0xf5, 0x69, 0x00, 0x64, 0x14, 0xff, 0xf5,
        0x69, 0x00, 0x64, 0x14, 0xff, 0xf0, 0x75, 0x00, 0x64, 0x14, 0xff, 0xf0, 0x75, 0x00, 0x64,
        0x14, 0xff, 0xeb, 0x81, 0x00, 0x64, 0x14, 0xff, 0xeb, 0x81, 0x00, 0x64, 0x14, 0xff, 0xe6,
        0x8b, 0x00, 0x64, 0x14, 0xff, 0xe6, 0x8b, 0x00, 0x64, 0x14, 0xff, 0xff, 0x50, 0x00, 0x64,
        0x14, 0xff, 0xff, 0x50, 0x00, 0x64, 0x01, 0x64, 0xff, 0xf4, 0x00, 0x00, 0x00, 0x80, 0x02,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2f, 0x3c,
    ];

    #[test]
    fn known_settings_are_read() {
        assert_eq!(settings(1, &HEARD), Some(HEARD));
        let now = state(&HEARD).unwrap();
        assert_eq!((now.profile, now.stages.clone()), (1, vec![[1800; 2]]));
        assert_eq!(now.dials[&Dial::Rate], 1000);
        // As some computers read it.
        let mut long = HEARD.to_vec();
        long[1] = 0x13;
        long.resize(LONGEST, 0);
        assert_eq!(settings(1, &long), Some(HEARD));
    }

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        let now = state(&HEARD).unwrap();
        let wanted = RATES
            .map(|rate| Change::Dial(Dial::Rate, rate))
            .into_iter()
            .chain([
                Change::Dial(Dial::Stage, 1),
                Change::Stages(vec![[50; 2]]),
                Change::Stages(vec![[19_000; 2]]),
                Change::Stages(now.stages.clone()),
            ]);
        for change in wanted {
            let told = tell(&change, &HEARD).unwrap();
            let then = state(&settings(1, &told).unwrap()).unwrap();
            assert_eq!(change.before(&then), Some(change));
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let values = (0..=700).chain([1000, 2000, 4000, 8000, NEVER]);
        for change in values.flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value))) {
            if let Some(told) = tell(&change, &HEARD) {
                assert_eq!(told[..3], [SETTINGS, 174, 1]);
            }
        }
        assert_eq!(select(3), [SELECT, 3, OF_SETTINGS, 0]);
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 2),
            Change::Dial(Dial::Debounce, 2),
            Change::Stages(vec![[825; 2]]),
            Change::Stages(vec![[800; 2]; 2]),
        ] {
            assert_eq!(tell(&change, &HEARD), None, "{change:?}");
        }
    }

    #[test]
    fn answers_are_checked() {
        assert_eq!(settings(2, &HEARD), None);
        assert_eq!(settings(1, &HEARD[..100]), None);
        let mut wrong = HEARD;
        wrong[RATE] ^= 1;
        assert_eq!(settings(1, &wrong), None);
        assert_eq!(profile(&[PROFILE, 4, 2, 0]), Some(2));
        assert_eq!(profile(&[PROFILE, 4, 9, 0]), None);
        assert_eq!(profile(&[6]), None);
        assert_eq!(selected(&[SELECT, 1]), Some(true));
        assert_eq!(selected(&[SELECT, 3]), Some(false));
        assert_eq!(selected(&[SELECT, 2]), None);
    }
}
