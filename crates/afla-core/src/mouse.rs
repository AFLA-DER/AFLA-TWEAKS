//! The settings a mouse keeps inside itself, whoever made it, then the battery
//! over time. How each family is spoken to is in the modules of its own.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The lowest and the highest DPI of the mice that do not say theirs.
pub const DPI: (u16, u16) = (100, 42_000);
/// The colors of the DPI steps, one byte for red, green and blue.
pub type Color = [u8; 3];

/// How many times a second a mouse can speak.
pub const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];

/// The DPI to turn through, close together where a hand feels the
/// difference; every other multiple of `step` can be typed.
pub fn dpi_steps((least, most): (u16, u16), step: u16) -> Vec<u32> {
    let mut steps = vec![u32::from(least)];
    let mut dpi = u32::from(least);
    while dpi < u32::from(most) {
        let by = match dpi {
            ..2_000 => 50,
            2_000..5_000 => 100,
            5_000..10_000 => 200,
            10_000..20_000 => 500,
            _ => 1_000,
        };
        let by = by.max(u32::from(step));
        dpi = (dpi / by * by + by).min(most.into());
        steps.push(dpi);
    }
    steps
}

/// One setting with one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dial {
    /// Times a second.
    Rate,
    /// The DPI step in use, from 1.
    Stage,
    /// Tenths of a millimeter.
    LiftOff,
    AngleSnap,
    MotionSync,
    Ripple,
    /// The sensor reads as fast as it can: what makers call performance or
    /// competitive mode.
    Performance,
    /// The step above, on the mice that have it.
    Hyper,
    /// Milliseconds.
    Debounce,
    /// Seconds; `NEVER` to stay awake.
    Sleep,
}

/// `Dial::Sleep`: never.
pub const NEVER: u16 = u16::MAX;

impl Dial {
    pub const ALL: [Dial; 10] = [
        Dial::Rate,
        Dial::Stage,
        Dial::LiftOff,
        Dial::AngleSnap,
        Dial::MotionSync,
        Dial::Ripple,
        Dial::Performance,
        Dial::Hyper,
        Dial::Debounce,
        Dial::Sleep,
    ];

    /// Its name in the list of original values.
    pub fn key(self) -> &'static str {
        match self {
            Dial::Rate => "rate",
            Dial::Stage => "stage",
            Dial::LiftOff => "lift-off",
            Dial::AngleSnap => "angle-snap",
            Dial::MotionSync => "motion-sync",
            Dial::Ripple => "ripple",
            Dial::Performance => "performance",
            Dial::Hyper => "hyper",
            Dial::Debounce => "debounce",
            Dial::Sleep => "sleep",
        }
    }

    /// The values to choose from on a mouse that doesn't say its own; empty
    /// for a switch.
    pub fn choices(self) -> &'static [u16] {
        match self {
            Dial::Rate => &RATES,
            Dial::LiftOff => &[7, 10, 20],
            Dial::Debounce => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            Dial::Sleep => &[10, 30, 60, 120, 300, 600, NEVER],
            _ => &[],
        }
    }

    /// The value the app suggests, for the ones where one is better than the
    /// others for nearly everybody.
    pub fn advised(self) -> Option<u16> {
        match self {
            Dial::Rate => Some(1000),
            Dial::AngleSnap | Dial::Ripple => Some(0),
            _ => None,
        }
    }
}

/// What a mouse says of itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub name: String,
    pub tried: bool,
    pub on_cable: bool,
    pub battery: Option<Battery>,
    /// Which of its sets of settings it uses.
    pub profile: u8,
    pub dials: BTreeMap<Dial, u16>,
    pub stages: Vec<[u16; 2]>,
    /// One for each step, or more.
    pub colors: Option<Vec<Color>>,
    /// The values this mouse has, where they are not `Dial::choices`.
    pub choices: BTreeMap<Dial, Vec<u16>>,
    /// The lowest and the highest DPI.
    pub dpi: (u16, u16),
    /// Every DPI is a multiple of it.
    pub dpi_step: u16,
    pub most_stages: usize,
    /// It always has all of them.
    pub same_stages: bool,
    /// It follows the settings its maker's program put inside it, and only
    /// that program changes them.
    pub locked: bool,
}

impl State {
    /// The values to choose from; empty for a switch.
    pub fn choices(&self, dial: Dial) -> &[u16] {
        self.choices
            .get(&dial)
            .map_or(dial.choices(), Vec::as_slice)
    }

    /// Whether the mouse can be told this.
    pub fn takes(&self, change: &Change) -> bool {
        match change {
            Change::Dial(Dial::Stage, _) | Change::Stages(_) | Change::Colors(_) => true,
            Change::Dial(dial, value) => match self.choices(*dial) {
                [] => *value < 2,
                all => all.contains(value),
            },
        }
    }

    /// Where the DPI in use is among the steps.
    pub fn stage(&self) -> Option<usize> {
        let at = usize::from(*self.dials.get(&Dial::Stage)?).checked_sub(1)?;
        (at < self.stages.len()).then_some(at)
    }

    /// The steps with another DPI for the one in use.
    pub fn with_dpi(&self, dpi: u16) -> Option<Vec<[u16; 2]>> {
        let mut stages = self.stages.clone();
        let step = self.dpi_step.max(1);
        let dpi = dpi.clamp(self.dpi.0, self.dpi.1) / step * step;
        *stages.get_mut(self.stage()?)? = [dpi.max(self.dpi.0); 2];
        Some(stages)
    }
}

/// One thing to change in the mouse, as it is also remembered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Dial(Dial, u16),
    Stages(Vec<[u16; 2]>),
    Colors(Vec<Color>),
}

impl Change {
    pub fn key(&self) -> &'static str {
        match self {
            Change::Dial(dial, _) => dial.key(),
            Change::Stages(_) => "stages",
            Change::Colors(_) => "colors",
        }
    }

    /// What the mouse has now in the same place.
    pub fn before(&self, state: &State) -> Option<Change> {
        match self {
            Change::Dial(dial, _) => {
                (state.dials.get(dial)).map(|value| Change::Dial(*dial, *value))
            }
            Change::Stages(_) => {
                (!state.stages.is_empty()).then(|| Change::Stages(state.stages.clone()))
            }
            Change::Colors(_) => state.colors.clone().map(Change::Colors),
        }
    }
}

/// What an answer to a packet is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Its bytes are there.
    Yes,
    /// Only the receiver answered: the mouse sleeps or is off.
    Asleep,
    /// This mouse doesn't have it.
    No,
    /// Not the answer to this packet: it may still come.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

/// What the battery was at a moment, in Unix seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charge {
    pub at: u64,
    pub percent: u8,
    pub charging: bool,
}

/// The battery over the last month, written by the app while it runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Charges {
    /// The mouse they are of.
    pub mouse: String,
    pub list: Vec<Charge>,
}

impl Charges {
    /// The last one read.
    pub fn now(&self) -> Option<Battery> {
        self.list.last().map(|last| Battery {
            percent: last.percent,
            charging: last.charging,
        })
    }
}

const HOUR: u64 = 3600;
const KEPT: u64 = 31 * 24 * HOUR;
/// Between two values further apart nobody knows what happened.
const GAP: u64 = 12 * HOUR;

impl Charges {
    /// Adds a value; false when it says nothing new.
    pub fn add(&mut self, mouse: &str, one: Charge) -> bool {
        const EVERY: u64 = 30 * 60;
        if self.mouse != mouse {
            self.mouse = mouse.into();
            self.list.clear();
        }
        // The PC's clock went back.
        self.list
            .retain(|has| has.at <= one.at && one.at - has.at < KEPT);
        if let Some(last) = self.list.last()
            && last.percent == one.percent
            && last.charging == one.charging
            && one.at - last.at < EVERY
        {
            return false;
        }
        self.list.push(one);
        true
    }

    /// The mean of each of `parts` equal parts of the last `hours`; `None`
    /// where nothing was read.
    pub fn over(&self, now: u64, hours: u64, parts: usize) -> Vec<Option<f32>> {
        let from = now.saturating_sub(hours * HOUR);
        let mut sums = vec![(0., 0); parts];
        for one in self
            .list
            .iter()
            .filter(|one| one.at > from && one.at <= now)
        {
            let part = (one.at - from - 1) as usize * parts / (hours * HOUR) as usize;
            sums[part].0 += f32::from(one.percent);
            sums[part].1 += 1;
        }
        sums.into_iter()
            .map(|(sum, count)| (count > 0).then(|| sum / count as f32))
            .collect()
    }

    /// Percent lost in an hour, the last time it was used long enough to say it.
    pub fn drain(&self) -> Option<f32> {
        self.pace(false, 2 * HOUR)
    }

    /// Percent gained or lost in an hour, over the newest stretch that went
    /// one way for at least `least` seconds.
    fn pace(&self, charging: bool, least: u64) -> Option<f32> {
        let mut list = self.list.iter().rev().peekable();
        while let Some(last) = list.next() {
            let mut first = last;
            while let Some(one) = list.next_if(|one| {
                let back = match charging {
                    true => one.percent <= first.percent,
                    false => one.percent >= first.percent,
                };
                one.charging == last.charging && back && first.at - one.at <= GAP
            }) {
                first = one;
            }
            let (moved, time) = (first.percent.abs_diff(last.percent), last.at - first.at);
            if last.charging == charging && moved >= 3 && time >= least {
                return Some(f32::from(moved) * HOUR as f32 / time as f32);
            }
        }
        None
    }

    /// About how many minutes the battery lasts or, on the cable, takes to
    /// fill; `None` until enough was seen to say it.
    pub fn minutes(&self, now: Battery) -> Option<u32> {
        let (left, pace) = match now.charging {
            true => (100u8.saturating_sub(now.percent), self.pace(true, 600)?),
            false => (now.percent, self.drain()?),
        };
        Some((f32::from(left) / pace * 60.).round() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dpi_turns_through_round_numbers_to_both_ends() {
        let steps = dpi_steps(DPI, 1);
        assert_eq!((steps[0], steps[1]), (100, 150));
        assert_eq!(steps.last(), Some(&42_000));
        assert!(steps.is_sorted_by(|one, next| one < next));
        for dpi in [400, 800, 1200, 1600, 3200, 6400] {
            assert!(steps.contains(&dpi), "{dpi}");
        }
        // Ends that are not round, as some mice have.
        let steps = dpi_steps((130, 25_600), 1);
        assert_eq!(&steps[..3], [130, 150, 200]);
        assert_eq!(steps.last(), Some(&25_600));
        // A mouse that has only the hundreds.
        assert_eq!(&dpi_steps((100, 16_000), 100)[..3], [100, 200, 300]);
    }

    #[test]
    fn a_change_knows_what_was_there() {
        let mut state = State {
            dials: [(Dial::Stage, 2), (Dial::Rate, 1000)].into(),
            stages: vec![[400, 400], [1600, 1600]],
            choices: [(Dial::Rate, vec![500, 1000])].into(),
            dpi: DPI,
            ..Default::default()
        };
        let change = Change::Stages(state.with_dpi(800).unwrap());
        assert_eq!(change, Change::Stages(vec![[400, 400], [800, 800]]));
        assert_eq!(
            change.before(&state),
            Some(Change::Stages(state.stages.clone()))
        );
        assert_eq!(Change::Dial(Dial::Hyper, 1).before(&state), None);
        let text = serde_json::to_string(&change).unwrap();
        assert_eq!(serde_json::from_str::<Change>(&text).unwrap(), change);
        // As the versions before this one wrote the colors.
        let colors = r#"{"colors":[[1,2,3],[4,5,6],[0,0,0],[0,0,0],[0,0,0],[0,0,0]]}"#;
        assert!(matches!(serde_json::from_str(colors), Ok(Change::Colors(all)) if all.len() == 6));

        assert!(state.takes(&Change::Dial(Dial::Rate, 500)));
        assert!(!state.takes(&Change::Dial(Dial::Rate, 8000)));
        assert!(state.takes(&Change::Dial(Dial::LiftOff, 10)));
        assert!(!state.takes(&Change::Dial(Dial::Ripple, 2)));

        state.dpi_step = 100;
        assert_eq!(state.with_dpi(850).unwrap()[1], [800, 800]);
        assert_eq!(state.with_dpi(1).unwrap()[1], [100, 100]);
        state.dials.insert(Dial::Stage, 5);
        assert_eq!(state.with_dpi(800), None);
    }

    #[test]
    fn the_battery_over_time() {
        let mut all = Charges::default();
        let start = 1_800_000_000;
        let mut add = |minutes: u64, percent, charging| {
            let at = start + minutes * 60;
            all.add(
                "a",
                Charge {
                    at,
                    percent,
                    charging,
                },
            )
        };
        assert!(add(0, 40, true));
        assert!(add(60, 90, true));
        assert!(add(70, 90, false));
        assert!(!add(80, 90, false), "nothing new");
        for hour in 1..=5 {
            add(70 + hour * 60, 90 - hour as u8 * 2, false);
        }
        assert!((all.drain().unwrap() - 2.).abs() < 0.01);
        let now = start + 370 * 60;
        let day = all.over(now, 24, 24);
        assert_eq!(day.len(), 24);
        assert_eq!(day[0], None);
        assert_eq!(day[23], Some(80.));
        // Off for a day: what happened in between is not known, and the pace
        // stays the one of before.
        all.add(
            "a",
            Charge {
                at: now + 86_400,
                percent: 60,
                charging: false,
            },
        );
        assert!((all.drain().unwrap() - 2.).abs() < 0.01);
        all.add(
            "b",
            Charge {
                at: now + 86_401,
                percent: 50,
                charging: false,
            },
        );
        assert_eq!((all.list.len(), all.drain()), (1, None));
    }
}
