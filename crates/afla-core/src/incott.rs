//! Incott's mice. Nobody has tried one with this app yet.
//!
//! Left out: performance modes, buttons, macros, the receiver's light, DPI
//! colours and the number of steps.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, RATES, State};

pub const VENDOR: u16 = 0x093a;
/// On the receiver, then on the cable.
pub const PRODUCTS: [u16; 2] = [0x522c, 0x622c];
pub const USAGE_PAGE: u16 = 0xff05;
/// Every feature report, its number first.
pub const LENGTH: usize = 64;
const REPORT: u8 = 9;

const SET_RATE: u8 = 0x01;
const SET_DPI: u8 = 0x02;
const SET_STAGE: u8 = 0x03;
const SET_SENSOR: u8 = 0x04;
const SET_TIMING: u8 = 0x05;
const RATE: u8 = 0x81;
const DPI: u8 = 0x82;
const CYCLE: u8 = 0x83;
const SENSOR: u8 = 0x84;
const TIMING: u8 = 0x85;
const BATTERY: u8 = 0x8e;
const WHO: u8 = 0x8f;

/// Within the sensor's values.
const LIFT: u8 = 1;
const RIPPLE: u8 = 2;
const SNAP: u8 = 3;
const SYNC: u8 = 4;
/// Within the timing's.
const DEBOUNCE: u8 = 1;
const SLEEP: u8 = 3;

const STAGES: u8 = 6;
const DEBOUNCE_MOST: u16 = 30;
const SLEEPS: [u16; 6] = [30, 60, 120, 300, 600, 900];
/// The number the mouse gives each rate, in the order of `RATES`.
const CODES: [u8; 7] = [3, 2, 1, 0, 6, 5, 4];

const MODELS: [(u8, &str); 7] = [
    (0x01, "Ghero"),
    (0x02, "G23"),
    (0x03, "G24"),
    (0x06, "Zero 29"),
    (0x08, "G23V2"),
    (0x09, "Zero 39"),
    (0x0e, "G23V2"),
];

pub type Report = [u8; LENGTH];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS[..6].iter().map(|one| ("Incott", one.1))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    /// The newer sensor, against the PAW3395.
    newer: bool,
    fast: bool,
    pub on_cable: bool,
}

fn report(body: &[u8]) -> Report {
    let mut report = [0; LENGTH];
    report[0] = REPORT;
    report[1..1 + body.len()].copy_from_slice(body);
    report
}

pub fn ask_who() -> Report {
    report(&[WHO])
}

/// The mouse that answered, if this app knows it.
pub fn who(heard: &Report, on_cable: bool) -> Option<Model> {
    if heard[1] != WHO || heard[2] != 1 {
        return None;
    }
    let (_, name) = MODELS.iter().find(|one| one.0 == heard[3])?;
    Some(Model {
        name,
        newer: heard[5] == 0xf1 || heard[6] == 0xf1,
        fast: heard[4] == 2 && !on_cable,
        on_cable,
    })
}

pub fn ask_battery() -> Report {
    report(&[BATTERY, 1])
}

pub fn battery(heard: &Report) -> Option<Battery> {
    let percent = heard[6];
    (percent <= 100).then_some(Battery {
        percent,
        charging: false,
    })
}

pub fn ask_cycle() -> Report {
    report(&[CYCLE])
}

/// How many steps there are and which one is in use.
pub fn cycle(heard: &Report) -> Option<(u8, u8)> {
    let (count, active) = (heard[2], heard[3]);
    ((1..=STAGES).contains(&count) && active < count).then_some((count, active))
}

/// One way of a step: 1 across, 2 up.
pub fn ask_dpi(stage: u8, way: u8) -> Report {
    report(&[DPI, stage, way])
}

pub fn dpi(heard: &Report) -> u16 {
    let number = u16::from_le_bytes([heard[3], heard[4]]);
    number.saturating_add(1).saturating_mul(50)
}

pub fn ask_rate() -> Report {
    report(&[RATE])
}

pub fn ask_lift() -> Report {
    report(&[SENSOR, LIFT])
}

pub fn ask_ripple() -> Report {
    report(&[SENSOR, RIPPLE])
}

pub fn ask_snap() -> Report {
    report(&[SENSOR, SNAP])
}

pub fn ask_sync() -> Report {
    report(&[SENSOR, SYNC])
}

pub fn ask_debounce() -> Report {
    report(&[TIMING, DEBOUNCE])
}

pub fn ask_sleep() -> Report {
    report(&[TIMING, SLEEP])
}

/// Whether a report answers the one sent.
pub fn answers(sent: &Report, heard: &Report) -> bool {
    let same = heard[0] == REPORT && heard[1] == sent[1];
    // Some say again what was asked of them.
    let again = ![DPI, SENSOR, TIMING, BATTERY].contains(&sent[1]) || heard[2] == sent[2];
    let way = sent[1] != DPI || heard[8] == sent[3];
    same && again && way
}

/// What was read from a mouse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub active: u8,
    pub stages: Vec<[u16; 2]>,
    pub rate: u8,
    pub lift: Option<u8>,
    pub ripple: Option<u8>,
    pub snap: Option<u8>,
    pub sync: Option<u8>,
    pub debounce: Option<u8>,
    pub sleep: Option<u16>,
}

impl Model {
    fn most(&self) -> u16 {
        if self.newer { 45_000 } else { 32_000 }
    }

    /// Heights in tenths of a millimetre, in the order the mouse numbers them.
    fn lifts(&self) -> &'static [u16] {
        if self.newer { &[10, 20, 7] } else { &[10, 20] }
    }

    fn rates(&self) -> &'static [u16] {
        &RATES[..if self.fast { 7 } else { 4 }]
    }

    /// `None` when what was read makes no sense.
    pub fn state(&self, memory: &Memory) -> Option<State> {
        let sensible = |step: &[u16; 2]| step.iter().all(|dpi| (50..=self.most()).contains(dpi));
        if usize::from(memory.active) >= memory.stages.len() || !memory.stages.iter().all(sensible)
        {
            return None;
        }
        let switch = |value: Option<u8>| value.filter(|on| *on < 2).map(u16::from);
        let rate = CODES.iter().position(|code| *code == memory.rate);
        let dials = [
            (Dial::Stage, Some(u16::from(memory.active) + 1)),
            (Dial::Rate, rate.map(|at| RATES[at])),
            (
                Dial::LiftOff,
                memory
                    .lift
                    .and_then(|at| self.lifts().get(usize::from(at)).copied()),
            ),
            (Dial::Ripple, switch(memory.ripple)),
            (Dial::AngleSnap, switch(memory.snap)),
            (Dial::MotionSync, switch(memory.sync)),
            (
                Dial::Debounce,
                memory
                    .debounce
                    .map(u16::from)
                    .filter(|ms| *ms <= DEBOUNCE_MOST),
            ),
            (
                Dial::Sleep,
                memory.sleep.filter(|seconds| (1..=900).contains(seconds)),
            ),
        ];
        let mut lifts = self.lifts().to_vec();
        lifts.sort_unstable();
        Some(State {
            name: format!("Incott {}", self.name),
            on_cable: self.on_cable,
            profile: 1,
            dials: (dials.into_iter())
                .filter_map(|(dial, value)| Some((dial, value?)))
                .collect::<BTreeMap<_, _>>(),
            choices: [
                (Dial::Rate, self.rates().to_vec()),
                (Dial::LiftOff, lifts),
                (Dial::Debounce, (0..=DEBOUNCE_MOST).collect()),
                (Dial::Sleep, SLEEPS.to_vec()),
            ]
            .into(),
            most_stages: memory.stages.len(),
            stages: memory.stages.clone(),
            dpi: (50, self.most()),
            dpi_step: 50,
            ..Default::default()
        })
    }

    /// The packets that make this change to what was just read.
    pub fn tell(&self, change: &Change, memory: &Memory) -> Option<Vec<Report>> {
        let state = self.state(memory)?;
        match change {
            Change::Colors(_) => None,
            Change::Stages(all) => {
                if all.len() != state.stages.len() {
                    return None;
                }
                let mut reports = Vec::new();
                for (stage, (new, old)) in all.iter().zip(&state.stages).enumerate() {
                    if new == old {
                        continue;
                    }
                    let [x, y] = *new;
                    if x != y || !(50..=self.most()).contains(&x) || !x.is_multiple_of(50) {
                        return None;
                    }
                    let [low, high] = (x / 50 - 1).to_le_bytes();
                    reports.push(report(&[SET_DPI, stage as u8, low, high]));
                }
                Some(reports)
            }
            Change::Dial(dial, value) => {
                // Only what was read is written.
                state.dials.get(dial)?;
                let value = *value;
                let switch = || (value < 2).then_some(value as u8);
                let sent = match dial {
                    Dial::Stage => {
                        let stage = u8::try_from(value.checked_sub(1)?).ok()?;
                        let count = state.stages.len() as u8;
                        (stage < count).then_some(())?;
                        report(&[SET_STAGE, count, stage])
                    }
                    Dial::Rate => {
                        let at = self.rates().iter().position(|rate| *rate == value)?;
                        report(&[SET_RATE, CODES[at]])
                    }
                    Dial::LiftOff => {
                        let at = self.lifts().iter().position(|lift| *lift == value)?;
                        report(&[SET_SENSOR, LIFT, at as u8])
                    }
                    Dial::Ripple => report(&[SET_SENSOR, RIPPLE, switch()?]),
                    Dial::AngleSnap => report(&[SET_SENSOR, SNAP, switch()?]),
                    Dial::MotionSync => report(&[SET_SENSOR, SYNC, switch()?]),
                    Dial::Debounce if value <= DEBOUNCE_MOST => {
                        report(&[SET_TIMING, DEBOUNCE, value as u8])
                    }
                    Dial::Sleep if SLEEPS.contains(&value) => {
                        let [low, high] = value.to_le_bytes();
                        report(&[SET_TIMING, SLEEP, low, high])
                    }
                    _ => return None,
                };
                Some(vec![sent])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Memory {
        Memory {
            active: 1,
            stages: vec![[800, 800]; 4],
            rate: 0,
            lift: Some(0),
            ripple: Some(0),
            snap: Some(0),
            sync: Some(1),
            debounce: Some(4),
            sleep: Some(60),
        }
    }

    fn take(memory: &mut Memory, sent: &Report) {
        match (sent[1], sent[2]) {
            (SET_RATE, code) => memory.rate = code,
            (SET_STAGE, _) => memory.active = sent[3],
            (SET_DPI, stage) => {
                let number = u16::from_le_bytes([sent[3], sent[4]]);
                memory.stages[usize::from(stage)] = [(number + 1) * 50; 2];
            }
            (SET_SENSOR, LIFT) => memory.lift = Some(sent[3]),
            (SET_SENSOR, RIPPLE) => memory.ripple = Some(sent[3]),
            (SET_SENSOR, SNAP) => memory.snap = Some(sent[3]),
            (SET_SENSOR, SYNC) => memory.sync = Some(sent[3]),
            (SET_TIMING, DEBOUNCE) => memory.debounce = Some(sent[3]),
            (SET_TIMING, SLEEP) => memory.sleep = Some(u16::from_le_bytes([sent[3], sent[4]])),
            other => panic!("{other:?}"),
        }
    }

    fn models() -> Vec<Model> {
        let mut heard = ask_who();
        heard[2..7].copy_from_slice(&[1, 2, 2, 0, 0]);
        let older = who(&heard, true).unwrap();
        heard[5] = 0xf1;
        vec![older, who(&heard, false).unwrap()]
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for model in models() {
            let mut memory = memory();
            let start = model.state(&memory).unwrap();
            for &dial in start.dials.keys() {
                let all = match start.choices(dial) {
                    [] if dial == Dial::Stage => vec![1, 2, 3, 4],
                    [] => vec![0, 1],
                    all => all.to_vec(),
                };
                for value in all {
                    for sent in model.tell(&Change::Dial(dial, value), &memory).unwrap() {
                        take(&mut memory, &sent);
                    }
                    let state = model.state(&memory).unwrap();
                    assert_eq!(state.dials.get(&dial), Some(&value), "{dial:?}");
                }
            }
            for dpi in [50, model.most()] {
                let all = vec![[dpi, dpi]; 4];
                let sent = model.tell(&Change::Stages(all.clone()), &memory).unwrap();
                sent.iter().for_each(|one| take(&mut memory, one));
                assert_eq!(model.state(&memory).unwrap().stages, all);
            }
        }
    }

    #[test]
    fn what_a_mouse_does_not_have_makes_no_packet() {
        let model = models()[0];
        for change in [
            Change::Dial(Dial::Stage, 5),
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::LiftOff, 7),
            Change::Dial(Dial::Performance, 1),
            Change::Dial(Dial::Debounce, 31),
            Change::Dial(Dial::Sleep, 1000),
            Change::Stages(vec![[800, 800]]),
            Change::Stages(vec![[825, 825]; 4]),
            Change::Stages(vec![[800, 1600]; 4]),
            Change::Stages(vec![[33_000, 33_000]; 4]),
            Change::Colors(vec![[0; 3]]),
        ] {
            assert_eq!(model.tell(&change, &memory()), None, "{change:?}");
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        for dial in Dial::ALL {
            for value in 0..=8000 {
                let told = models()[1].tell(&Change::Dial(dial, value), &memory());
                for sent in told.into_iter().flatten() {
                    assert!([SET_RATE, SET_STAGE, SET_SENSOR, SET_TIMING].contains(&sent[1]));
                }
            }
        }
    }

    #[test]
    fn an_answer_belongs_to_its_packet() {
        let mut heard = ask_dpi(1, 2);
        heard[8] = 2;
        assert!(answers(&ask_dpi(1, 2), &heard));
        assert!(!answers(&ask_dpi(1, 1), &heard));
        assert!(!answers(&ask_dpi(0, 2), &heard));
        assert!(!answers(&ask_lift(), &ask_snap()));
        assert!(!answers(&ask_rate(), &ask_cycle()));
        // An unknown number of model gets nothing.
        let mut heard = ask_who();
        heard[2..4].copy_from_slice(&[1, 0x40]);
        assert_eq!(who(&heard, true), None);
    }
}
