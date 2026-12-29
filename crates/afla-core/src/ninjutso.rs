//! Ninjutso's Sora V3 and TEN mice about their maker's page. Nobody has tried
//! one with this app yet.
//!
//! Left out: lift-off, whose heights are not said; the Sora V2, which answers
//! in more than one way; lights, modes, clicks and the number of steps.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, State};

pub const VENDOR: u16 = 0x093a;
/// Feature reports are as long as the longest, the one that pauses the mouse.
pub const LENGTH: usize = 64;
const REPORT: u8 = 6;
const CONTROL: u8 = 3;

const PROFILE: u8 = 16;
const CHARGING: u8 = 17;
const PERCENT: u8 = 18;
const DPI: u8 = 4;
const RATE: u8 = 6;
const SYNC: u8 = 14;
const SLEEP: u8 = 25;
const ACTIVE: u8 = 28;
const COUNT: u8 = 30;
const PAIRED: u8 = 167;

const SET_DPI: u8 = 3;
const SET_RATE: u8 = 5;
const SET_SYNC: u8 = 13;
const SET_SLEEP: u8 = 24;
const SET_ACTIVE: u8 = 27;

const STAGES: u8 = 4;
/// The rates, which the mouse numbers from one.
const SPEEDS: [u16; 4] = [1000, 2000, 4000, 8000];
/// Minutes before sleep.
const MINUTES: u16 = 15;

pub type Report = [u8; LENGTH];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    pub on_cable: bool,
    product: u16,
    /// Its DPI is written as it is, not in steps of fifty.
    direct: bool,
}

const fn model(product: u16, on_cable: bool, direct: bool, name: &'static str) -> Model {
    Model {
        name,
        on_cable,
        product,
        direct,
    }
}

pub const MODELS: [Model; 3] = [
    model(0xe010, true, true, "Sora V3"),
    model(0xe020, true, false, "TEN"),
    model(0xea01, true, false, "TEN"),
];
const RECEIVERS: [u16; 2] = [0xeb01, 0xeb02];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS[..2].iter().map(|model| ("Ninjutso", model.name))
}

pub fn on_cable(product: u16) -> Option<Model> {
    MODELS.into_iter().find(|model| model.product == product)
}

pub fn is_receiver(product: u16) -> bool {
    RECEIVERS.contains(&product)
}

fn report(command: u8, args: &[u8]) -> Report {
    let mut report = [0; LENGTH];
    report[..7].copy_from_slice(&[REPORT, command, 0, 0, 1, 0, args.len() as u8]);
    report[8..8 + args.len()].copy_from_slice(args);
    report
}

/// The set of settings is said with what belongs to one.
fn with(command: u8, profile: u8, args: &[u8]) -> Report {
    let mut report = report(command, args);
    report[7] = profile;
    report
}

/// Asks the receiver which mouse it has.
pub fn ask_paired() -> Report {
    report(PAIRED, &[])
}

pub fn behind(heard: &Report) -> Option<Model> {
    let product = u16::from_le_bytes([heard[8], heard[9]]);
    on_cable(product).map(|model| Model {
        on_cable: false,
        ..model
    })
}

pub fn ask_profile() -> Report {
    report(PROFILE, &[])
}

pub fn ask_percent() -> Report {
    report(PERCENT, &[])
}

pub fn ask_charging() -> Report {
    report(CHARGING, &[])
}

pub fn ask_active(profile: u8) -> Report {
    with(ACTIVE, profile, &[])
}

pub fn ask_count(profile: u8) -> Report {
    with(COUNT, profile, &[])
}

pub fn ask_dpi(profile: u8, stage: u8) -> Report {
    with(DPI, profile, &[stage])
}

pub fn ask_rate(profile: u8) -> Report {
    with(RATE, profile, &[])
}

pub fn ask_sync(profile: u8) -> Report {
    with(SYNC, profile, &[])
}

pub fn ask_sleep(profile: u8) -> Report {
    with(SLEEP, profile, &[])
}

pub fn answers(sent: &Report, heard: &Report) -> bool {
    heard[1] == sent[1]
}

pub fn battery(percent: &Report, charging: &Report) -> Option<Battery> {
    (percent[8] <= 100).then_some(Battery {
        percent: percent[8],
        charging: charging[8] == 1,
    })
}

/// What was read from a mouse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub profile: u8,
    pub active: u8,
    pub rate: u8,
    pub sync: Option<u8>,
    pub sleep: Option<u8>,
    /// Each step as its two bytes and its tenths.
    pub stages: Vec<[u8; 3]>,
}

impl Memory {
    pub fn count(heard: &Report) -> Option<u8> {
        Some(heard[8]).filter(|count| (1..=STAGES).contains(count))
    }
}

impl Model {
    fn most(&self) -> u16 {
        if self.direct { 45_000 } else { 30_000 }
    }

    fn dpi(&self, step: [u8; 3]) -> u16 {
        let number = u16::from_le_bytes([step[0], step[1]]);
        if self.direct {
            number
        } else {
            number.saturating_add(1).saturating_mul(50)
        }
    }

    /// `None` when what was read makes no sense.
    pub fn state(&self, memory: &Memory) -> Option<State> {
        let stages: Vec<_> = (memory.stages.iter())
            .map(|step| [self.dpi(*step); 2])
            .collect();
        let sensible = |step: &[u16; 2]| (1..=self.most()).contains(&step[0]);
        if usize::from(memory.active) >= stages.len() || !stages.iter().all(sensible) {
            return None;
        }
        let dials = [
            (Dial::Stage, Some(u16::from(memory.active) + 1)),
            (
                Dial::Rate,
                SPEEDS
                    .get(usize::from(memory.rate).wrapping_sub(1))
                    .copied(),
            ),
            (
                Dial::MotionSync,
                memory.sync.filter(|on| *on < 2).map(u16::from),
            ),
            (
                Dial::Sleep,
                (memory.sleep.map(u16::from))
                    .filter(|minutes| (1..=MINUTES).contains(minutes))
                    .map(|minutes| minutes * 60),
            ),
        ];
        Some(State {
            name: format!("Ninjutso {}", self.name),
            on_cable: self.on_cable,
            profile: memory.profile,
            dials: (dials.into_iter())
                .filter_map(|(dial, value)| Some((dial, value?)))
                .collect::<BTreeMap<_, _>>(),
            choices: [
                (Dial::Rate, SPEEDS.to_vec()),
                (Dial::Sleep, (1..=MINUTES).map(|one| one * 60).collect()),
            ]
            .into(),
            most_stages: stages.len(),
            stages,
            dpi: (50, self.most()),
            dpi_step: 50,
            ..Default::default()
        })
    }

    /// The packets that make this change to what was just read; a DPI is
    /// written with the mouse paused, and it is woken after.
    pub fn tell(&self, change: &Change, memory: &Memory) -> Option<Vec<Report>> {
        let state = self.state(memory)?;
        let one = |command, args: &[u8]| Some(vec![with(command, memory.profile, args)]);
        match change {
            Change::Colors(_) => None,
            Change::Stages(all) => {
                let good = |&[x, y]: &[u16; 2]| {
                    x == y && (50..=self.most()).contains(&x) && x.is_multiple_of(50)
                };
                let changed: Vec<_> = (all.iter().zip(&state.stages))
                    .enumerate()
                    .filter(|(_, (new, old))| new != old)
                    .collect();
                if all.len() != state.stages.len() || !changed.iter().all(|(_, (new, _))| good(new))
                {
                    return None;
                }
                let writes = changed.iter().map(|(stage, (new, _))| {
                    let number = if self.direct { new[0] } else { new[0] / 50 - 1 };
                    let [low, high] = number.to_le_bytes();
                    with(SET_DPI, memory.profile, &[*stage as u8, low, high, 0])
                });
                let mut reports = vec![pause()];
                reports.extend(writes);
                reports.push(resume());
                Some(reports)
            }
            Change::Dial(dial, value) => {
                // Only what was read is written.
                state.dials.get(dial)?;
                let value = *value;
                match dial {
                    Dial::Stage => {
                        let stage = value.checked_sub(1)?;
                        (usize::from(stage) < state.stages.len()).then_some(())?;
                        one(SET_ACTIVE, &[stage as u8])
                    }
                    Dial::Rate => {
                        let at = SPEEDS.iter().position(|one| *one == value)?;
                        one(SET_RATE, &[at as u8 + 1])
                    }
                    Dial::MotionSync if value < 2 => one(SET_SYNC, &[value as u8]),
                    Dial::Sleep if value % 60 == 0 && (1..=MINUTES).contains(&(value / 60)) => {
                        one(SET_SLEEP, &[(value / 60) as u8])
                    }
                    _ => None,
                }
            }
        }
    }
}

fn control(body: [u8; 5]) -> Report {
    let mut report = [0; LENGTH];
    report[0] = CONTROL;
    report[1..6].copy_from_slice(&body);
    report
}

fn pause() -> Report {
    control([27, 26, 0, 0, 1])
}

/// The packet that wakes the mouse again.
pub fn resume() -> Report {
    control([28, 27, 0, 0, 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Memory {
        Memory {
            profile: 1,
            active: 1,
            rate: 1,
            sync: Some(0),
            sleep: Some(5),
            stages: vec![[15, 0, 0]; 3],
        }
    }

    fn take(memory: &mut Memory, sent: &Report) {
        if sent[0] == CONTROL {
            return;
        }
        assert_eq!(sent[7], memory.profile);
        match sent[1] {
            SET_ACTIVE => memory.active = sent[8],
            SET_RATE => memory.rate = sent[8],
            SET_SYNC => memory.sync = Some(sent[8]),
            SET_SLEEP => memory.sleep = Some(sent[8]),
            SET_DPI => memory.stages[usize::from(sent[8])] = [sent[9], sent[10], sent[11]],
            other => panic!("{other}"),
        }
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for model in MODELS {
            let mut memory = memory();
            let start = model.state(&memory).unwrap();
            for &dial in start.dials.keys() {
                let all = match start.choices(dial) {
                    [] if dial == Dial::Stage => vec![1, 2, 3],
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
                let all = vec![[dpi, dpi]; 3];
                let sent = model.tell(&Change::Stages(all.clone()), &memory).unwrap();
                assert_eq!((sent[0], sent[sent.len() - 1]), (pause(), resume()));
                sent.iter().for_each(|one| take(&mut memory, one));
                assert_eq!(model.state(&memory).unwrap().stages, all);
            }
        }
    }

    #[test]
    fn what_a_mouse_does_not_have_makes_no_packet() {
        let model = MODELS[1];
        for change in [
            Change::Dial(Dial::Stage, 4),
            Change::Dial(Dial::Stage, 0),
            Change::Dial(Dial::Rate, 500),
            Change::Dial(Dial::Sleep, 90),
            Change::Dial(Dial::Sleep, 960),
            Change::Dial(Dial::LiftOff, 10),
            Change::Stages(vec![[800, 800]; 2]),
            Change::Stages(vec![[825, 825]; 3]),
            Change::Stages(vec![[30_050, 30_050]; 3]),
            Change::Colors(vec![[0; 3]]),
        ] {
            assert_eq!(model.tell(&change, &memory()), None, "{change:?}");
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        for dial in Dial::ALL {
            for value in 0..=2000 {
                let told = MODELS[0].tell(&Change::Dial(dial, value), &memory());
                for sent in told.into_iter().flatten() {
                    assert!([SET_ACTIVE, SET_RATE, SET_SYNC, SET_SLEEP].contains(&sent[1]));
                }
            }
        }
    }

    #[test]
    fn an_answer_belongs_to_its_packet() {
        assert!(answers(&ask_rate(1), &ask_rate(1)));
        assert!(!answers(&ask_rate(1), &ask_sync(1)));
        let mut heard = ask_paired();
        heard[8..10].copy_from_slice(&[0x10, 0xe0]);
        let found = behind(&heard).unwrap();
        assert_eq!((found.name, found.on_cable), ("Sora V3", false));
        assert_eq!(behind(&ask_paired()), None);
    }
}
