//! The Power page: Windows' power plans, their settings and the plans the app
//! suggests. No OS calls here (they live in `afla_system::power`).
//!
//! Plans, groups and settings go by their GUID, in lowercase
//! ("381b4222-f694-41f0-9685-ff5bb260df2e").

use serde::{Deserialize, Serialize};

/// Windows' "Balanced", the plan the suggested ones start from.
pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

pub const PROCESSOR: &str = "54533251-82be-4824-96c1-47b60b740d00";
pub const PROCESSOR_MIN: &str = "893dee8e-2bef-41e0-89c6-b55d0929964c";
pub const PROCESSOR_MAX: &str = "bc5038f7-23e0-4960-96da-33abaf5935ec";
pub const PROCESSOR_BOOST: &str = "be337238-0d82-4146-a960-4f3749d470c7";
pub const PROCESSOR_COOLING: &str = "94d3a615-a899-4ac5-ae2b-e4d8f634367f";
pub const SCREEN: &str = "7516b95f-f776-4464-8c53-06167f40cc99";
pub const SCREEN_OFF: &str = "3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e";
pub const SLEEP: &str = "238c9fa8-0aad-41ed-83f4-97be242c8f20";
pub const SLEEP_AFTER: &str = "29f6c1db-86da-48c5-9fdb-f2b67b1f44da";
pub const HIBERNATE_AFTER: &str = "9d7815a6-7ee4-497e-8888-515a05f02364";
pub const BUTTONS: &str = "4f971e89-eebd-4455-a8de-9e59040e7347";
pub const LID: &str = "5ca83367-6e45-459f-a27b-476b1d01c936";
pub const POWER_BUTTON: &str = "7648efa3-dd9c-4e3e-b566-50f929386280";
pub const DISK: &str = "0012ee47-9041-4b5d-9b77-535fba8b1442";
pub const DISK_OFF: &str = "6738e2c4-e8a5-4a42-b16a-e040e769756e";
pub const PCIE: &str = "501a4d13-42af-4429-9fd1-a8218c268e20";
pub const PCIE_SAVING: &str = "ee12f906-d277-404b-b6da-e5fa1a576df5";

/// The settings the page shows first, whatever the plan.
pub const FIRST: [(&str, &str); 9] = [
    (PROCESSOR, PROCESSOR_MAX),
    (PROCESSOR, PROCESSOR_MIN),
    (PROCESSOR, PROCESSOR_BOOST),
    (PROCESSOR, PROCESSOR_COOLING),
    (SCREEN, SCREEN_OFF),
    (SLEEP, SLEEP_AFTER),
    (SLEEP, HIBERNATE_AFTER),
    (BUTTONS, LID),
    (BUTTONS, POWER_BUTTON),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub id: String,
    pub name: String,
    pub description: String,
    pub active: bool,
}

/// Where the PC takes its power from: a plan has a value for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supply {
    PluggedIn,
    Battery,
}

impl Supply {
    pub const BOTH: [Self; 2] = [Self::PluggedIn, Self::Battery];

    pub fn key(self) -> &'static str {
        match self {
            Self::PluggedIn => "ac",
            Self::Battery => "dc",
        }
    }
}

/// What a setting can be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Values {
    /// Named choices, in Windows' words.
    Choices(Vec<(u32, String)>),
    Range {
        min: u32,
        max: u32,
        step: u32,
        /// Windows' word ("%", "Seconds").
        unit: String,
    },
}

/// A setting of a plan, with Windows' own name and description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub group: String,
    pub id: String,
    pub name: String,
    pub description: String,
    /// Windows' advanced options don't show it.
    pub hidden: bool,
    pub values: Values,
    /// Plugged in, then on battery.
    pub now: [u32; 2],
}

/// The usual waits before the screen, the disk or the PC goes off, in seconds.
const WAITS: [u32; 14] = [
    0, 60, 120, 180, 300, 600, 900, 1_200, 1_800, 2_700, 3_600, 7_200, 10_800, 18_000,
];
const PERCENTS: [u32; 9] = [0, 5, 10, 25, 50, 75, 90, 99, 100];

impl Setting {
    /// Windows counts its waits in seconds ("Seconds", "Secondi").
    pub fn in_seconds(&self) -> bool {
        matches!(&self.values, Values::Range { unit, .. } if unit.to_lowercase().starts_with("sec"))
    }

    /// The values offered with a click; the others can be typed.
    pub fn offered(&self) -> Vec<u32> {
        let (min, max, percent) = match &self.values {
            Values::Choices(choices) => return choices.iter().map(|(value, _)| *value).collect(),
            Values::Range { min, max, unit, .. } => (*min, *max, unit.trim() == "%"),
        };
        let usual: &[u32] = if self.in_seconds() {
            &WAITS
        } else if percent {
            &PERCENTS
        } else {
            &[]
        };
        let mut offered: Vec<u32> = usual
            .iter()
            .copied()
            .filter(|value| (min..=max).contains(value))
            .chain(self.now)
            .collect();
        offered.sort_unstable();
        offered.dedup();
        offered
    }

    /// A typed number as the setting's value: minutes for those in seconds,
    /// inside its limits and on its steps. `None` for named choices.
    pub fn typed(&self, number: u32) -> Option<u32> {
        let Values::Range { min, max, step, .. } = self.values else {
            return None;
        };
        let value = if self.in_seconds() {
            number.saturating_mul(60)
        } else {
            number
        };
        let value = value.clamp(min, max);
        Some(min + (value - min) / step.max(1) * step.max(1))
    }

    /// Whether Windows would take `value`.
    pub fn allows(&self, value: u32) -> bool {
        match &self.values {
            Values::Choices(choices) => choices.iter().any(|(choice, _)| *choice == value),
            Values::Range { min, max, .. } => (*min..=*max).contains(&value),
        }
    }
}

/// A group of settings, as Windows' advanced options have them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub settings: Vec<Setting>,
}

/// The original's key in `Originals`.
pub fn key(plan: &str, group: &str, setting: &str, supply: Supply) -> String {
    format!("power/{plan}/{group}/{setting}/{}", supply.key())
}

/// The plans the app suggests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Suggested {
    Desktop,
    Laptop,
}

/// A group, a setting, and its value plugged in and on battery.
pub type Wanted = (&'static str, &'static str, [u32; 2]);

impl Suggested {
    pub const ALL: [Self; 2] = [Self::Desktop, Self::Laptop];

    /// What it changes from Windows' "Balanced".
    pub fn wanted(self) -> &'static [Wanted] {
        match self {
            // Always ready: nothing goes to sleep but the screen.
            Self::Desktop => &[
                (PROCESSOR, PROCESSOR_MIN, [5, 5]),
                (PROCESSOR, PROCESSOR_MAX, [100, 100]),
                (PROCESSOR, PROCESSOR_COOLING, [1, 1]),
                (SCREEN, SCREEN_OFF, [900, 900]),
                (SLEEP, SLEEP_AFTER, [0, 0]),
                (SLEEP, HIBERNATE_AFTER, [0, 0]),
                (DISK, DISK_OFF, [0, 0]),
                (PCIE, PCIE_SAVING, [0, 0]),
            ],
            // Cooler and quieter: no turbo boost, short waits on battery.
            Self::Laptop => &[
                (PROCESSOR, PROCESSOR_MIN, [5, 5]),
                (PROCESSOR, PROCESSOR_MAX, [99, 99]),
                (PROCESSOR, PROCESSOR_COOLING, [1, 0]),
                (SCREEN, SCREEN_OFF, [600, 180]),
                (SLEEP, SLEEP_AFTER, [1_800, 600]),
                (PCIE, PCIE_SAVING, [0, 2]),
            ],
        }
    }
}

/// The plans the app made: only these can be renamed and deleted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnPlans {
    pub ids: Vec<String>,
    pub desktop: Option<String>,
    pub laptop: Option<String>,
}

impl OwnPlans {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn suggested(&mut self, which: Suggested) -> &mut Option<String> {
        match which {
            Suggested::Desktop => &mut self.desktop,
            Suggested::Laptop => &mut self.laptop,
        }
    }

    pub fn owns(&self, id: &str) -> bool {
        self.ids.iter().any(|own| own == id)
    }

    /// Those deleted outside the app go.
    pub fn keep_only(&mut self, plans: &[Plan]) {
        let there = |id: &String| plans.iter().any(|plan| &plan.id == id);
        self.ids.retain(there);
        self.desktop = self.desktop.take().filter(there);
        self.laptop = self.laptop.take().filter(there);
    }
}

/// The page's choices, kept with the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerView {
    /// Every setting, not only the first ones.
    pub all: bool,
    /// Those Windows hides too.
    pub hidden: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(max: u32, unit: &str, now: [u32; 2]) -> Setting {
        Setting {
            group: PROCESSOR.into(),
            id: PROCESSOR_MAX.into(),
            name: String::new(),
            description: String::new(),
            hidden: false,
            values: Values::Range {
                min: 0,
                max,
                step: 1,
                unit: unit.into(),
            },
            now,
        }
    }

    #[test]
    fn the_offered_values_have_99_and_the_present_ones() {
        let percent = range(100, "%", [85, 100]);
        assert_eq!(percent.offered(), [0, 5, 10, 25, 50, 75, 85, 90, 99, 100]);
        let wait = range(u32::MAX, "Secondi", [0, 450]);
        assert!(wait.offered().contains(&450));
        assert!(range(20, "mW", [3, 7]).offered() == [3, 7]);
    }

    #[test]
    fn typed_numbers_stay_inside_the_limits() {
        assert_eq!(range(100, "%", [1, 1]).typed(250), Some(100));
        assert_eq!(range(u32::MAX, "Seconds", [1, 1]).typed(12), Some(720));
        assert_eq!(
            range(u32::MAX, "Seconds", [1, 1]).typed(u32::MAX),
            Some(u32::MAX)
        );
        let mut choices = range(0, "", [0, 0]);
        choices.values = Values::Choices(vec![(0, "Off".into()), (2, "On".into())]);
        assert_eq!(choices.typed(2), None);
        assert!(choices.allows(2) && !choices.allows(1));
        assert_eq!(choices.offered(), [0, 2]);
    }

    #[test]
    fn plans_deleted_elsewhere_are_forgotten() {
        let mut own = OwnPlans {
            ids: vec!["a".into(), "b".into()],
            desktop: Some("a".into()),
            laptop: Some("b".into()),
        };
        own.keep_only(&[Plan {
            id: "b".into(),
            name: String::new(),
            description: String::new(),
            active: false,
        }]);
        assert_eq!(own.ids, ["b"]);
        assert_eq!((own.desktop, own.laptop), (None, Some("b".to_string())));
    }

    #[test]
    fn the_laptop_plan_keeps_the_processor_under_turbo_boost() {
        let max = |plan: Suggested| {
            plan.wanted()
                .iter()
                .find(|(_, setting, _)| *setting == PROCESSOR_MAX)
                .map(|(.., value)| *value)
        };
        assert_eq!(max(Suggested::Laptop), Some([99, 99]));
        assert_eq!(max(Suggested::Desktop), Some([100, 100]));
    }
}
