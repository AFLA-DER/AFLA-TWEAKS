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

// Those Windows hides. The ones with a number are for the slower or faster
// cores of a processor with more kinds.
const PROCESSOR_MIN_1: &str = "893dee8e-2bef-41e0-89c6-b55d0929964d";
const PROCESSOR_MIN_2: &str = "893dee8e-2bef-41e0-89c6-b55d0929964e";
const PROCESSOR_MAX_1: &str = "bc5038f7-23e0-4960-96da-33abaf5935ed";
const PROCESSOR_MAX_2: &str = "bc5038f7-23e0-4960-96da-33abaf5935ee";
const BOOST_POLICY: &str = "45bcc044-d885-43e2-8605-ee0ec6e96b59";
/// How much the processor prefers saving to speed: 0, not at all.
const SAVING: &str = "36687f9e-e3a5-4dbf-b1dc-15eb381c6863";
const SAVING_1: &str = "36687f9e-e3a5-4dbf-b1dc-15eb381c6864";
const SAVING_2: &str = "36687f9e-e3a5-4dbf-b1dc-15eb381c6865";
/// How many cores never go to rest, in a hundred.
const AWAKE_CORES: &str = "0cc5b647-c1df-4637-891a-dec35c318583";
const AWAKE_CORES_1: &str = "0cc5b647-c1df-4637-891a-dec35c318584";
pub const USB: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
const USB_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
pub const WIFI: &str = "19cbb8fa-5279-450e-9fac-8a3d5fedd0c1";
const WIFI_SAVING: &str = "12bbebe6-58d6-4636-95bb-3217ef867c1a";
pub const GRAPHICS: &str = "5fb4938d-1ee8-4b0f-9a3c-5036b0ab995c";
const GRAPHICS_SAVING: &str = "dd848b2a-8a5d-4451-9ae2-39cd41658f6c";
pub const ENERGY_SAVER: &str = "de830923-a562-41af-a086-e3a2c6bad2da";
/// The charge under which Windows' energy saver starts by itself.
const ENERGY_SAVER_AT: &str = "e69653ca-cf7f-4f05-aa73-cb833fa90ad4";

pub const BATTERY: &str = "e73a048d-bf27-4f12-9731-8b2076e8891f";

/// The groups with a card of their own, in the page's order.
pub const SECTIONS: [&str; 11] = [
    PROCESSOR,
    SCREEN,
    DISK,
    SLEEP,
    PCIE,
    USB,
    GRAPHICS,
    WIFI,
    BUTTONS,
    BATTERY,
    ENERGY_SAVER,
];

/// The settings the cards show even when Windows hides them.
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

/// The plans the app suggests, for desktops and laptops alike: each has its own
/// values on battery. The one it recommends first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suggested {
    Performance,
    Balanced,
    Eco,
}

/// A group, a setting, and its value plugged in and on battery.
pub type Wanted = (&'static str, &'static str, [u32; 2]);

/// In every plan: nothing dims or turns off the screen, and the PC doesn't go
/// to sleep by itself. On the lock screen and after a wake too, which have
/// waits of their own.
const AWAKE: [Wanted; 6] = [
    (SCREEN, SCREEN_OFF, [0, 0]),
    (SCREEN, "17aaa29b-8b43-4b94-aafe-35f64daaf1ee", [0, 0]),
    (SCREEN, "8ec4b3a5-6868-48c2-be75-4f3044be88a7", [0, 0]),
    (SLEEP, SLEEP_AFTER, [0, 0]),
    (SLEEP, HIBERNATE_AFTER, [0, 0]),
    (SLEEP, "7bc4a2f9-d8fc-4469-b07b-33eb785aaca0", [0, 0]),
];

impl Suggested {
    /// As the page shows them, from the calmest to the fastest.
    pub const ALL: [Self; 3] = [Self::Eco, Self::Balanced, Self::Performance];

    /// The same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Self::Performance => "AFLA-PERFORMANCE",
            Self::Balanced => "AFLA-BALANCED",
            Self::Eco => "AFLA-ECO",
        }
    }

    /// What it changes from Windows' "Balanced". The numbers come from Windows'
    /// own "High performance", "Balanced" and "Power saver". The kind of plan
    /// stays "Balanced": with modern standby, Windows takes a plan of the high
    /// performance kind off its list as soon as another is in use.
    pub fn wanted(self) -> impl Iterator<Item = Wanted> {
        let own: &[Wanted] = match self {
            // The most on battery too. The cores may still rest between two
            // jobs: kept awake they run hotter, and turbo boost goes lower.
            Self::Performance => &[
                (PROCESSOR, PROCESSOR_MIN, [100, 100]),
                (PROCESSOR, PROCESSOR_MIN_1, [100, 100]),
                (PROCESSOR, PROCESSOR_MIN_2, [100, 100]),
                (PROCESSOR, PROCESSOR_MAX, [100, 100]),
                (PROCESSOR, PROCESSOR_MAX_1, [100, 100]),
                (PROCESSOR, PROCESSOR_MAX_2, [100, 100]),
                // The highest frequency: 0, no limit.
                (PROCESSOR, "75b0ae3f-bce0-45a7-8c89-c9611c25e100", [0, 0]),
                (PROCESSOR, "75b0ae3f-bce0-45a7-8c89-c9611c25e101", [0, 0]),
                (PROCESSOR, "75b0ae3f-bce0-45a7-8c89-c9611c25e102", [0, 0]),
                (PROCESSOR, PROCESSOR_BOOST, [2, 2]),
                (PROCESSOR, BOOST_POLICY, [100, 100]),
                (PROCESSOR, SAVING, [0, 0]),
                (PROCESSOR, SAVING_1, [0, 0]),
                (PROCESSOR, SAVING_2, [0, 0]),
                (PROCESSOR, AWAKE_CORES, [100, 100]),
                (PROCESSOR, AWAKE_CORES_1, [100, 100]),
                (PROCESSOR, PROCESSOR_COOLING, [1, 1]),
                // It speeds up at once and slows down a step at a time.
                (PROCESSOR, "06cadf0e-64ed-448a-8927-ce7bf90eb35d", [30, 30]),
                (PROCESSOR, "12a0ab44-fe28-4fa9-b3bd-4b64f44960a6", [10, 10]),
                (PROCESSOR, "465e1f50-b610-473a-ab58-00d1077dc418", [2, 2]),
                (PROCESSOR, "40fbefc7-2e9d-4d25-a185-0cfd8574bac6", [1, 1]),
                (PROCESSOR, "4d2b0152-7d5c-498b-88e2-34345392a2c5", [15, 15]),
                (PCIE, PCIE_SAVING, [0, 0]),
                (USB, USB_SUSPEND, [0, 0]),
                (USB, "d4e98f31-5ffe-4ce1-be31-1b38b384c009", [0, 0]),
                (WIFI, WIFI_SAVING, [0, 0]),
                (DISK, DISK_OFF, [0, 0]),
                // SATA links and NVMe drives stay ready.
                (DISK, "0b2d69d7-a2a1-449c-9680-f91c70521c60", [0, 0]),
                (DISK, "dab60367-53fe-4fbc-825e-521d069d2456", [0, 0]),
                (DISK, "fc95af4d-40e7-4b6d-835a-56d131dbc80e", [0, 0]),
                (DISK, "dbc9e238-6de9-49e3-92cd-8c2b4946b472", [0, 0]),
                (GRAPHICS, GRAPHICS_SAVING, [0, 0]),
                (ENERGY_SAVER, ENERGY_SAVER_AT, [0, 0]),
            ],
            Self::Balanced => &[
                (PROCESSOR, PROCESSOR_MIN, [5, 5]),
                (PROCESSOR, PROCESSOR_MAX, [100, 100]),
                (PROCESSOR, PROCESSOR_BOOST, [2, 3]),
                (PROCESSOR, BOOST_POLICY, [60, 40]),
                (PROCESSOR, SAVING, [33, 50]),
                (PROCESSOR, SAVING_1, [33, 50]),
                (PROCESSOR, SAVING_2, [33, 50]),
                (PROCESSOR, AWAKE_CORES, [100, 10]),
                (PROCESSOR, PROCESSOR_COOLING, [1, 0]),
                (PCIE, PCIE_SAVING, [1, 2]),
                (USB, USB_SUSPEND, [1, 1]),
                (WIFI, WIFI_SAVING, [0, 2]),
                (DISK, DISK_OFF, [1_200, 600]),
                (ENERGY_SAVER, ENERGY_SAVER_AT, [0, 30]),
            ],
            // Cooler and quieter: no turbo boost.
            Self::Eco => &[
                (PROCESSOR, PROCESSOR_MIN, [5, 5]),
                (PROCESSOR, PROCESSOR_MAX, [99, 80]),
                (PROCESSOR, PROCESSOR_MAX_1, [75, 75]),
                (PROCESSOR, PROCESSOR_MAX_2, [75, 75]),
                (PROCESSOR, PROCESSOR_BOOST, [0, 0]),
                (PROCESSOR, BOOST_POLICY, [0, 0]),
                (PROCESSOR, SAVING, [60, 60]),
                (PROCESSOR, SAVING_1, [60, 60]),
                (PROCESSOR, SAVING_2, [60, 60]),
                (PROCESSOR, AWAKE_CORES, [10, 10]),
                (PROCESSOR, PROCESSOR_COOLING, [0, 0]),
                (PCIE, PCIE_SAVING, [2, 2]),
                (USB, USB_SUSPEND, [1, 1]),
                (WIFI, WIFI_SAVING, [0, 3]),
                (DISK, DISK_OFF, [1_200, 300]),
                (GRAPHICS, GRAPHICS_SAVING, [0, 1]),
                (ENERGY_SAVER, ENERGY_SAVER_AT, [0, 30]),
            ],
        };
        AWAKE.iter().chain(own).copied()
    }

    /// Whether a plan is no longer as the app makes it. `settings`: those this
    /// PC has, whose choices are the same in every plan; `now`: the values of
    /// that plan, by group and setting.
    pub fn changed(
        self,
        settings: &[&Setting],
        now: impl Fn(&str, &str) -> Option<[u32; 2]>,
    ) -> bool {
        self.wanted().any(|(group, id, values)| {
            let there = (settings.iter()).find(|one| one.group == group && one.id == id);
            (there.zip(now(group, id))).is_some_and(|(setting, now)| {
                (values.into_iter().zip(now))
                    .any(|(value, now)| setting.allows(value) && value != now)
            })
        })
    }
}

/// The plans the app made: only these can be renamed and deleted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnPlans {
    pub ids: Vec<String>,
    pub performance: Option<String>,
    pub balanced: Option<String>,
    pub eco: Option<String>,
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
            Suggested::Performance => &mut self.performance,
            Suggested::Balanced => &mut self.balanced,
            Suggested::Eco => &mut self.eco,
        }
    }

    pub fn owns(&self, id: &str) -> bool {
        self.ids.iter().any(|own| own == id)
    }

    pub fn made(&self, which: Suggested) -> Option<&str> {
        match which {
            Suggested::Performance => self.performance.as_deref(),
            Suggested::Balanced => self.balanced.as_deref(),
            Suggested::Eco => self.eco.as_deref(),
        }
    }

    /// A plan with the name of a suggested one is that one, also when the app
    /// doesn't remember making it: installed again, or another account did. The
    /// one in use first.
    pub fn adopt(&mut self, plans: &[Plan]) {
        for which in Suggested::ALL {
            let mut same: Vec<_> = (plans.iter())
                .filter(|plan| plan.name.trim().eq_ignore_ascii_case(which.name()))
                .collect();
            same.sort_by_key(|plan| !plan.active);
            if let (None, Some(plan)) = (self.made(which), same.first()) {
                *self.suggested(which) = Some(plan.id.clone());
                if !self.owns(&plan.id) {
                    self.ids.push(plan.id.clone());
                }
            }
        }
    }

    /// Those deleted outside the app go.
    pub fn keep_only(&mut self, plans: &[Plan]) {
        let there = |id: &String| plans.iter().any(|plan| &plan.id == id);
        self.ids.retain(there);
        for which in Suggested::ALL {
            let made = self.suggested(which);
            *made = made.take().filter(there);
        }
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
    fn a_plan_with_the_name_of_ours_is_ours() {
        let plan = |id: &str, name: &str, active| Plan {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            active,
        };
        let plans = [
            plan("a", "AFLA-ECO", false),
            plan("b", "afla-eco ", true),
            plan("c", "AFLA-BALANCED (copia)", false),
            plan("d", "AFLA-PERFORMANCE", false),
            plan("e", "Renamed", false),
        ];
        let mut own = OwnPlans {
            ids: vec!["e".into()],
            performance: Some("e".into()),
            ..OwnPlans::default()
        };
        own.adopt(&plans);
        assert_eq!(own.made(Suggested::Eco), Some("b"));
        assert_eq!(own.made(Suggested::Balanced), None);
        // The one the app made stays, whatever its name.
        assert_eq!(own.made(Suggested::Performance), Some("e"));
        assert_eq!(own.ids, ["e", "b"]);
    }

    #[test]
    fn a_plan_changed_is_told_by_what_this_pc_has() {
        let maximum = range(100, "%", [0, 0]);
        let mut boost = range(0, "", [0, 0]);
        boost.id = PROCESSOR_BOOST.into();
        // Without "aggressive", which the plan asks for.
        boost.values = Values::Choices(vec![(0, "Off".into()), (1, "On".into())]);
        let settings = [&maximum, &boost];
        let changed = |maximum: [u32; 2]| {
            Suggested::Performance.changed(&settings, |_, id| match id {
                PROCESSOR_MAX => Some(maximum),
                PROCESSOR_BOOST => Some([1, 1]),
                _ => None,
            })
        };
        assert!(!changed([100, 100]));
        assert!(changed([100, 99]));
    }

    #[test]
    fn plans_deleted_elsewhere_are_forgotten() {
        let mut own = OwnPlans {
            ids: vec!["a".into(), "b".into()],
            performance: Some("a".into()),
            eco: Some("b".into()),
            ..OwnPlans::default()
        };
        own.keep_only(&[Plan {
            id: "b".into(),
            name: String::new(),
            description: String::new(),
            active: false,
        }]);
        assert_eq!(own.ids, ["b"]);
        assert_eq!((own.performance, own.eco), (None, Some("b".to_string())));
    }

    #[test]
    fn the_plans_made_before_stay_the_apps_own() {
        let own = OwnPlans::from_json(r#"{"ids": ["a"], "desktop": null, "laptop": "a"}"#);
        assert!(own.owns("a"));
        assert_eq!((own.performance, own.balanced, own.eco), (None, None, None));
    }

    fn value(plan: Suggested, id: &str) -> [u32; 2] {
        let found: Vec<_> = plan.wanted().filter(|(_, one, _)| *one == id).collect();
        assert_eq!(found.len(), 1, "{plan:?} {id}");
        found[0].2
    }

    #[test]
    fn no_plan_turns_off_the_screen_or_sleeps() {
        for plan in Suggested::ALL {
            for id in [SCREEN_OFF, SLEEP_AFTER, HIBERNATE_AFTER] {
                assert_eq!(value(plan, id), [0, 0], "{plan:?} {id}");
            }
            let mut ids: Vec<_> = plan.wanted().map(|(_, id, _)| id).collect();
            let all = ids.len();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), all, "{plan:?} has a setting twice");
        }
    }

    #[test]
    fn performance_is_the_most_everywhere_and_eco_has_no_turbo_boost() {
        for id in [PROCESSOR_MIN, PROCESSOR_MAX, BOOST_POLICY, AWAKE_CORES] {
            assert_eq!(value(Suggested::Performance, id), [100, 100], "{id}");
        }
        for id in [SAVING, PCIE_SAVING, USB_SUSPEND, WIFI_SAVING, DISK_OFF] {
            assert_eq!(value(Suggested::Performance, id), [0, 0], "{id}");
        }
        assert_eq!(value(Suggested::Eco, PROCESSOR_BOOST), [0, 0]);
        assert!(
            value(Suggested::Eco, PROCESSOR_MAX)
                .iter()
                .all(|max| *max < 100)
        );
    }
}
