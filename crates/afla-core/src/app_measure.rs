//! A measurement of Live monitor made while an app is open: what starts it,
//! how long it lasts and what stops it. `afla_system::app_watch` says when the
//! app opens and closes and when the shortcut is pressed; the values are those
//! of the page.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::macros::Trigger;
use crate::monitor::{Part, Quantity, Reading, Sensor, Unit};

/// The app to wait for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watched {
    pub name: String,
    /// Its file, or the folder all its programs are in.
    pub file: PathBuf,
    pub folder: bool,
}

/// A value that stops the measurement when it gets too high.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cap {
    CpuHeat,
    GpuHeat,
    CpuUse,
    GpuUse,
}

impl Cap {
    pub const ALL: [Self; 4] = [Self::CpuHeat, Self::GpuHeat, Self::CpuUse, Self::GpuUse];

    fn is_heat(self) -> bool {
        matches!(self, Self::CpuHeat | Self::GpuHeat)
    }

    pub fn unit(self) -> Unit {
        if self.is_heat() {
            Unit::Celsius
        } else {
            Unit::Percent
        }
    }

    pub fn values(self) -> Vec<u32> {
        if self.is_heat() {
            (50..=110).collect()
        } else {
            (50..=100).collect()
        }
    }

    /// Where it starts from when it is turned on.
    fn usual(self) -> u32 {
        match self {
            Self::CpuHeat => 95,
            Self::GpuHeat => 85,
            Self::CpuUse | Self::GpuUse => 100,
        }
    }

    /// Whether this sensor gives the value it is about.
    pub fn is_of(self, (part, quantity): &Sensor) -> bool {
        let wanted = if self.is_heat() {
            Quantity::Temperature
        } else {
            Quantity::Usage
        };
        *quantity == wanted
            && match part {
                Part::Cpu => matches!(self, Self::CpuHeat | Self::CpuUse),
                Part::Gpu(_) => matches!(self, Self::GpuHeat | Self::GpuUse),
                _ => false,
            }
    }

    /// The value it is about; the highest one with two graphics cards.
    fn read(self, reading: &Reading) -> Option<f64> {
        (reading.iter())
            .filter(|(sensor, _)| self.is_of(sensor))
            .map(|(_, value)| *value)
            .reduce(f64::max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limit {
    pub on: bool,
    pub at: u32,
}

/// The times offered, in seconds: from the opening of the app, of the whole
/// measurement, and above a limit.
pub const WAITS: [u32; 13] = [0, 5, 10, 15, 30, 45, 60, 120, 180, 300, 600, 900, 1800];
pub const LASTS: [u32; 14] = [
    30, 60, 120, 180, 300, 600, 900, 1200, 1800, 2700, 3600, 7200, 10800, 14400,
];
pub const HOLDS: [u32; 9] = [1, 2, 3, 5, 10, 15, 20, 30, 60];
/// With no length of its own it lasts while the app is open, and this long at
/// the most.
pub const LONGEST: u32 = 24 * 3600;

/// How the user wants it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    /// AFLA TWEAKS waits for the app.
    pub on: bool,
    pub app: Option<Watched>,
    /// Only the shortcut starts it, not the opening of the app.
    pub by_key: bool,
    /// Seconds between the opening of the app and the measurement.
    pub wait: u32,
    /// It ends by itself after `seconds`; otherwise with the app.
    pub timed: bool,
    pub seconds: u32,
    /// Starts it and stops it.
    pub key: Trigger,
    pub limits: BTreeMap<Cap, Limit>,
    /// For how many seconds a value has to stay above its limit.
    pub hold: u32,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            on: false,
            app: None,
            by_key: false,
            wait: 30,
            timed: false,
            seconds: 600,
            key: Trigger::MEASURE,
            limits: BTreeMap::new(),
            hold: 5,
        }
    }
}

impl Plan {
    /// Anything a file can hold becomes something that works.
    pub fn from_json(text: &str) -> Self {
        let mut plan: Self = serde_json::from_str(text).unwrap_or_default();
        plan.wait = plan.wait.min(WAITS[WAITS.len() - 1]);
        plan.seconds = plan.seconds.clamp(LASTS[0], LASTS[LASTS.len() - 1]);
        plan.hold = plan.hold.clamp(HOLDS[0], HOLDS[HOLDS.len() - 1]);
        plan.app = plan.app.filter(|app| !app.file.as_os_str().is_empty());
        plan.on &= plan.app.is_some();
        if plan.key.problem().is_some() {
            plan.key = Trigger::MEASURE;
        }
        for (cap, limit) in &mut plan.limits {
            let values = cap.values();
            limit.at = limit.at.clamp(values[0], values[values.len() - 1]);
        }
        plan
    }

    pub fn limit(&self, cap: Cap) -> Limit {
        self.limits.get(&cap).copied().unwrap_or(Limit {
            on: false,
            at: cap.usual(),
        })
    }

    /// The most it can last, in seconds.
    pub fn longest(&self) -> u32 {
        if self.timed { self.seconds } else { LONGEST }
    }
}

/// What `app_watch` tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Opened,
    Closed,
    Pressed,
    /// Another program already has the shortcut.
    Taken,
}

/// Why it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Time,
    Closed,
    /// By the user, with the shortcut or the button.
    Hand,
    /// A value stayed above its limit; how much it was.
    Over(Cap, u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    /// For the app, or for the shortcut once it is open.
    #[default]
    Waiting,
    /// It starts at this moment.
    Soon(f64),
    Measuring,
    Done(End),
}

/// What there is to do now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Start,
    Stop(End),
    /// The shortcut was pressed, but the app isn't open.
    NotOpen,
}

/// How a plan is going. Moments are seconds from any fixed one.
#[derive(Clone, Debug, Default)]
pub struct Course {
    pub stage: Stage,
    pub open: bool,
    /// Another program has the shortcut.
    pub taken: bool,
    /// Since when each value is above its limit.
    above: BTreeMap<Cap, f64>,
}

impl Course {
    pub fn hear(&mut self, seen: Seen, plan: &Plan, now: f64) -> Option<Step> {
        match seen {
            Seen::Taken => {
                self.taken = true;
                None
            }
            // The watch started again, after another shortcut.
            Seen::Opened if self.open => None,
            Seen::Opened => {
                self.open = true;
                if plan.by_key || self.stage == Stage::Measuring {
                    return None;
                }
                self.stage = Stage::Soon(now + f64::from(plan.wait));
                self.due(now)
            }
            Seen::Closed => {
                self.open = false;
                match self.stage {
                    Stage::Measuring => Some(self.stop(End::Closed)),
                    Stage::Soon(_) => {
                        self.stage = Stage::Waiting;
                        None
                    }
                    _ => None,
                }
            }
            Seen::Pressed if self.stage == Stage::Measuring => Some(self.stop(End::Hand)),
            Seen::Pressed if self.open => Some(self.start()),
            Seen::Pressed => Some(Step::NotOpen),
        }
    }

    /// The wait after the opening may be over.
    pub fn due(&mut self, now: f64) -> Option<Step> {
        matches!(self.stage, Stage::Soon(at) if now >= at).then(|| self.start())
    }

    fn start(&mut self) -> Step {
        self.above.clear();
        self.stage = Stage::Measuring;
        Step::Start
    }

    pub fn stop(&mut self, end: End) -> Step {
        self.stage = Stage::Done(end);
        Step::Stop(end)
    }

    /// Looks at the limits; while measuring, for each reading.
    pub fn read(&mut self, reading: &Reading, plan: &Plan, now: f64) -> Option<Step> {
        if self.stage != Stage::Measuring {
            return None;
        }
        let mut over = None;
        for cap in Cap::ALL {
            let limit = plan.limit(cap);
            // As it shows: 99,6% is 100%.
            let value = (cap.read(reading).map(f64::round))
                .filter(|value| limit.on && *value >= f64::from(limit.at));
            let Some(value) = value else {
                self.above.remove(&cap);
                continue;
            };
            let since = *self.above.entry(cap).or_insert(now);
            if over.is_none() && now - since >= f64::from(plan.hold) {
                over = Some(End::Over(cap, value as u32));
            }
        }
        over.map(|end| self.stop(end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan {
            on: true,
            app: Some(Watched {
                name: "Game".into(),
                file: r"C:\Games\Game".into(),
                folder: true,
            }),
            ..Plan::default()
        }
    }

    #[test]
    fn it_starts_some_time_after_the_app_and_ends_with_it() {
        let (plan, mut course) = (plan(), Course::default());
        assert_eq!(course.hear(Seen::Opened, &plan, 100.), None);
        assert_eq!(course.stage, Stage::Soon(130.));
        assert_eq!(course.due(129.), None);
        assert_eq!(course.due(130.), Some(Step::Start));
        assert_eq!(course.due(131.), None);
        let end = course.hear(Seen::Closed, &plan, 200.);
        assert_eq!(end, Some(Step::Stop(End::Closed)));
        // The next time the app opens it starts again.
        course.hear(Seen::Opened, &plan, 300.);
        assert_eq!(course.stage, Stage::Soon(330.));
        // Closed before the time: it goes back to waiting.
        assert_eq!(course.hear(Seen::Closed, &plan, 310.), None);
        assert_eq!(course.stage, Stage::Waiting);
    }

    #[test]
    fn without_a_wait_it_starts_at_once() {
        let plan = Plan { wait: 0, ..plan() };
        let mut course = Course::default();
        assert_eq!(course.hear(Seen::Opened, &plan, 1.), Some(Step::Start));
    }

    #[test]
    fn the_shortcut_starts_and_stops_it_only_with_the_app_open() {
        let plan = Plan {
            by_key: true,
            ..plan()
        };
        let mut course = Course::default();
        let press = |course: &mut Course| course.hear(Seen::Pressed, &plan, 1.);
        assert_eq!(press(&mut course), Some(Step::NotOpen));
        assert_eq!(course.hear(Seen::Opened, &plan, 2.), None);
        assert_eq!(course.stage, Stage::Waiting);
        assert_eq!(press(&mut course), Some(Step::Start));
        assert_eq!(press(&mut course), Some(Step::Stop(End::Hand)));
        assert_eq!(press(&mut course), Some(Step::Start));
    }

    #[test]
    fn a_value_has_to_stay_above_its_limit() {
        let mut plan = plan();
        plan.limits.insert(Cap::CpuUse, Limit { on: true, at: 100 });
        plan.limits
            .insert(Cap::GpuHeat, Limit { on: false, at: 50 });
        let mut course = Course::default();
        course.hear(Seen::Opened, &plan, 0.);
        let busy = |cpu: f64| {
            vec![
                ((Part::Cpu, Quantity::Usage), cpu),
                ((Part::Gpu(0), Quantity::Temperature), 90.),
            ]
        };
        // Nothing stops what hasn't started.
        assert_eq!(course.read(&busy(100.), &plan, 1.), None);
        course.due(30.);
        assert_eq!(course.read(&busy(99.7), &plan, 31.), None);
        assert_eq!(course.read(&busy(60.), &plan, 34.), None);
        assert_eq!(course.read(&busy(100.), &plan, 35.), None);
        assert_eq!(course.read(&busy(100.), &plan, 39.), None);
        let end = course.read(&busy(99.8), &plan, 40.);
        assert_eq!(end, Some(Step::Stop(End::Over(Cap::CpuUse, 100))));
        assert_eq!(course.stage, Stage::Done(End::Over(Cap::CpuUse, 100)));
    }

    #[test]
    fn the_hottest_of_two_cards_counts_and_a_missing_one_never_does() {
        let reading = vec![
            ((Part::Gpu(0), Quantity::Temperature), 61.),
            ((Part::Gpu(1), Quantity::Temperature), 83.),
        ];
        assert_eq!(Cap::GpuHeat.read(&reading), Some(83.));
        assert_eq!(Cap::CpuHeat.read(&reading), None);
    }

    #[test]
    fn a_plan_survives_its_file_and_a_broken_one_is_made_whole() {
        let mut one = plan();
        one.limits.insert(Cap::CpuHeat, Limit { on: true, at: 88 });
        let text = serde_json::to_string(&one).unwrap();
        assert_eq!(Plan::from_json(&text), one);
        assert_eq!(Plan::from_json("no"), Plan::default());
        let odd = r#"{"on":true,"wait":99999,"seconds":1,"hold":0,"key":{"key":1},
            "limits":{"cpu_heat":{"on":true,"at":900}}}"#;
        let odd = Plan::from_json(odd);
        assert!(!odd.on);
        assert_eq!((odd.wait, odd.seconds, odd.hold), (1800, 30, 1));
        assert_eq!(odd.key, Trigger::MEASURE);
        assert_eq!(odd.limit(Cap::CpuHeat), Limit { on: true, at: 110 });
    }
}
