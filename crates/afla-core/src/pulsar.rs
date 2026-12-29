//! Pulsar's mice that have packets of their own: those of the "XS-1" driver and
//! those of the "Pro" one. Nobody has tried one with this app yet.
//!
//! Left out on purpose: the rate and the battery's cable state of the XS-1,
//! which are not sure; the lift-off and debounce of the Pro, whose
//! heights and limits are not known; the dongles of the XS-1, behind which
//! the mouse can't be told.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, NEVER, RATES, State};

pub const VENDOR: u16 = 0x3710;
/// Every report, its number (0) first.
pub const LENGTH: usize = 65;
/// The part of an XS-1 mouse that takes feature reports.
pub const XS1_USAGE: (u16, u16) = (0xffff, 1);
/// The part of the Pro receiver that takes output reports.
pub const PRO_USAGE: (u16, u16) = (1, 0);

pub type Report = [u8; LENGTH];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Xs1,
    Pro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    pub kind: Kind,
    product: u16,
    pub on_cable: bool,
}

const fn model(product: u16, kind: Kind, on_cable: bool, name: &'static str) -> Model {
    Model {
        name,
        kind,
        product,
        on_cable,
    }
}

pub const MODELS: &[Model] = &[
    model(0x3404, Kind::Xs1, true, "X2A v3"),
    model(0x5402, Kind::Xs1, false, "X3 M"),
    model(0x7401, Kind::Pro, true, "ZywOo The Chosen X"),
    model(0x5405, Kind::Pro, false, "Pro"),
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| ("Pulsar", model.name))
}

pub fn find(product: u16) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.product == product)
}

// The XS-1's groups and commands: to ask, the command has 0x80.
const DPI_GROUP: u8 = 0x05;
const SENSOR: u8 = 0x07;
const BUTTONS: u8 = 0x04;
const POWER: u8 = 0x08;
const READ: u8 = 0x80;

// The Pro's commands.
const PRO_DPI: u8 = 0xb1;
const PRO_RATE: u8 = 0xb2;
const PRO_BATTERY: u8 = 0xb4;
const PRO_SYNC: u8 = 0xb5;
const PRO_RIPPLE: u8 = 0xb6;
const PRO_SNAP: u8 = 0xb7;
const PRO_SLEEP: u8 = 0xc2;
/// The receiver is told to hand the change over.
const PRO_APPLY: u8 = 0xc3;
const PRO_PERFORMANCE: u8 = 0xc4;
const PRO_PROFILE: u8 = 0xc6;

const XS1_DPI: (u16, u16) = (50, 26_000);
const PRO_DPI_RANGE: (u16, u16) = (50, 32_000);
const DEBOUNCE_MOST: u16 = 15;
const PRO_SLEEPS: [u16; 7] = [10, 30, 60, 120, 300, 600, 1800];
const XS1_LIFTS: [u16; 3] = [7, 10, 20];
const STAGES: usize = 6;

/// What a mouse is asked, one kind at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Battery,
    Dpi,
    Rate,
    Sync,
    Ripple,
    Snap,
    Lift,
    Debounce,
    Performance,
    Sleep,
    Profile,
}

impl Ask {
    pub const ALL: [Ask; 11] = [
        Ask::Battery,
        Ask::Dpi,
        Ask::Rate,
        Ask::Sync,
        Ask::Ripple,
        Ask::Snap,
        Ask::Lift,
        Ask::Debounce,
        Ask::Performance,
        Ask::Sleep,
        Ask::Profile,
    ];
}

/// The answers of a mouse, without the number of the report.
pub type Memory = BTreeMap<Ask, [u8; LENGTH - 1]>;

fn xs1(body: &[u8]) -> Report {
    let mut report = [0; LENGTH];
    // A zero, then what is asked, and a sum in the last two places.
    report[2..2 + body.len()].copy_from_slice(body);
    let sum: u16 = report[1..63].iter().map(|byte| u16::from(*byte)).sum();
    report[63..].copy_from_slice(&sum.to_le_bytes());
    report
}

fn pro(body: &[u8]) -> Report {
    let mut report = [0; LENGTH];
    report[1..1 + body.len()].copy_from_slice(body);
    report
}

fn word(body: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([body[at], body[at + 1]])
}

/// What an answer to a packet is: `None` for another's.
pub fn answer(kind: Kind, sent: &Report, heard: &[u8]) -> Option<Result<[u8; LENGTH - 1], ()>> {
    let body: &[u8; LENGTH - 1] = heard.get(1..)?.first_chunk()?;
    match kind {
        Kind::Xs1 => (body[1..4] == sent[2..5]).then_some(Ok(*body)),
        // The mouse says no with 0xa6.
        Kind::Pro if body[0] == 0xa6 => Some(Err(())),
        Kind::Pro => (body[..2] == sent[1..3]).then_some(Ok(*body)),
    }
}

impl Model {
    /// `None` for what this mouse isn't asked.
    pub fn ask(&self, what: Ask) -> Option<Report> {
        match self.kind {
            Kind::Xs1 => {
                let [group, command, length] = match what {
                    Ask::Battery => [POWER, 0x01, 1],
                    Ask::Dpi => [DPI_GROUP, 0x02, 5],
                    Ask::Sync => [SENSOR, 0x05, 2],
                    Ask::Ripple => [SENSOR, 0x03, 2],
                    Ask::Snap => [SENSOR, 0x04, 2],
                    Ask::Lift => [SENSOR, 0x02, 3],
                    Ask::Debounce => [BUTTONS, 0x03, 3],
                    _ => return None,
                };
                Some(xs1(&[group, command | READ, length]))
            }
            Kind::Pro => {
                let command = match what {
                    Ask::Battery => PRO_BATTERY,
                    Ask::Dpi => PRO_DPI,
                    // The receiver's rates are not known.
                    Ask::Rate if self.on_cable => PRO_RATE,
                    Ask::Sync => PRO_SYNC,
                    Ask::Ripple => PRO_RIPPLE,
                    Ask::Snap => PRO_SNAP,
                    Ask::Sleep => PRO_SLEEP,
                    Ask::Performance => PRO_PERFORMANCE,
                    Ask::Profile => PRO_PROFILE,
                    _ => return None,
                };
                Some(pro(&[command, 0]))
            }
        }
    }

    pub fn battery(&self, memory: &Memory) -> Option<Battery> {
        let heard = memory.get(&Ask::Battery)?;
        let (percent, charging) = match self.kind {
            Kind::Xs1 => (heard[6], false),
            Kind::Pro => (heard[1], heard[6] == 1),
        };
        (percent <= 100).then_some(Battery { percent, charging })
    }

    fn dpi_range(&self) -> (u16, u16) {
        match self.kind {
            Kind::Xs1 => XS1_DPI,
            Kind::Pro => PRO_DPI_RANGE,
        }
    }

    fn stages(&self, memory: &Memory) -> Vec<[u16; 2]> {
        let Some(heard) = memory.get(&Ask::Dpi) else {
            return Vec::new();
        };
        match self.kind {
            // Only the step in use is said.
            Kind::Xs1 => vec![[word(heard, 7), word(heard, 9)]],
            Kind::Pro => {
                let count = usize::from(heard[2]).min(STAGES);
                let step = |at: usize| [word(heard, 4 + at * 4), word(heard, 6 + at * 4)];
                (0..count).map(step).collect()
            }
        }
    }

    /// Whether the DPI makes sense: without it there is nothing to show.
    pub fn fits(&self, memory: &Memory) -> bool {
        let stages = self.stages(memory);
        let active = match self.kind {
            Kind::Xs1 => 0,
            Kind::Pro => memory.get(&Ask::Dpi).map_or(0, |heard| heard[3].into()),
        };
        active < stages.len() && stages[active][0] > 0
    }

    fn switch(&self, what: Ask, memory: &Memory) -> Option<u16> {
        let at = match self.kind {
            Kind::Xs1 => 7,
            Kind::Pro => 2,
        };
        let value = memory.get(&what)?[at];
        (value < 2).then_some(value.into())
    }

    pub fn state(&self, memory: &Memory) -> State {
        let mut dials = BTreeMap::new();
        let mut add = |dial, value: Option<u16>| {
            if let Some(value) = value {
                dials.insert(dial, value);
            }
        };
        add(Dial::MotionSync, self.switch(Ask::Sync, memory));
        add(Dial::Ripple, self.switch(Ask::Ripple, memory));
        add(Dial::AngleSnap, self.switch(Ask::Snap, memory));
        add(Dial::Performance, self.switch(Ask::Performance, memory));
        let heard = |what: Ask| memory.get(&what);
        match self.kind {
            Kind::Xs1 => {
                add(Dial::Stage, heard(Ask::Dpi).map(|_| 1));
                let lift = heard(Ask::Lift).map(|heard| u16::from(heard[8]));
                add(Dial::LiftOff, lift.filter(|lift| XS1_LIFTS.contains(lift)));
                let debounce = heard(Ask::Debounce).map(|heard| u16::from(heard[7]));
                add(Dial::Debounce, debounce.filter(|ms| *ms <= DEBOUNCE_MOST));
            }
            Kind::Pro => {
                add(
                    Dial::Stage,
                    heard(Ask::Dpi).map(|heard| u16::from(heard[3]) + 1),
                );
                let rate = heard(Ask::Rate).map(|heard| word(heard, 2));
                add(Dial::Rate, rate.filter(|rate| RATES.contains(rate)));
                let sleep = heard(Ask::Sleep).and_then(|heard| heard[2..].first_chunk());
                let seconds = sleep.map(|ms| u32::from_le_bytes(*ms) / 1000);
                add(Dial::Sleep, seconds.and_then(|s| u16::try_from(s).ok()));
            }
        }
        State {
            name: format!("Pulsar {}", self.name),
            on_cable: self.on_cable,
            battery: self.battery(memory),
            profile: heard(Ask::Profile).map_or(0, |heard| heard[2].min(9)) + 1,
            dials,
            stages: self.stages(memory),
            choices: [
                (Dial::LiftOff, XS1_LIFTS.to_vec()),
                (Dial::Debounce, (0..=DEBOUNCE_MOST).collect()),
                (Dial::Sleep, PRO_SLEEPS.to_vec()),
            ]
            .into(),
            dpi: self.dpi_range(),
            dpi_step: 50,
            most_stages: match self.kind {
                Kind::Xs1 => 1,
                Kind::Pro => STAGES,
            },
            same_stages: true,
            ..Default::default()
        }
    }

    /// The packets that make this change, after what was just read. `None` for
    /// what this mouse doesn't have.
    pub fn tell(&self, change: &Change, memory: &Memory) -> Option<Vec<Report>> {
        if !self.fits(memory) {
            return None;
        }
        let state = self.state(memory);
        let good = |dpi: u16| {
            let (least, most) = self.dpi_range();
            (least..=most).contains(&dpi) && dpi.is_multiple_of(50)
        };
        let stages = match change {
            Change::Colors(_) => return None,
            Change::Stages(stages) => {
                let all_good = stages.iter().enumerate().all(|(at, &[x, y])| {
                    // A step that stays as it was may hold what it likes.
                    state.stages.get(at) == Some(&[x, y]) || good(x) && good(y)
                });
                if stages.len() != state.stages.len() || !all_good {
                    return None;
                }
                stages
            }
            Change::Dial(dial, value) => {
                // Only what was read is written.
                state.dials.get(dial)?;
                if *dial == Dial::Stage && self.kind == Kind::Pro {
                    let at = value.checked_sub(1)?;
                    if usize::from(at) >= state.stages.len() {
                        return None;
                    }
                    return Some(self.pro_dpi(at as u8, &state.stages));
                }
                return self.tell_dial(*dial, *value);
            }
        };
        match self.kind {
            Kind::Xs1 => {
                let [x, y] = *stages.first()?;
                let [a, b] = x.to_le_bytes();
                let [c, d] = y.to_le_bytes();
                Some(vec![xs1(&[DPI_GROUP, 0x02, 5, 0, 0, 1, a, b, c, d])])
            }
            Kind::Pro => Some(self.pro_dpi(memory.get(&Ask::Dpi)?[3], stages)),
        }
    }

    /// A change and, on the receiver, the order to hand it over.
    fn pro_write(&self, mut report: Vec<Report>) -> Vec<Report> {
        if !self.on_cable {
            report.push(pro(&[PRO_APPLY, 1]));
        }
        report
    }

    fn pro_dpi(&self, active: u8, stages: &[[u16; 2]]) -> Vec<Report> {
        let mut body = vec![PRO_DPI, 1, stages.len() as u8, active];
        body.extend(stages.iter().flatten().flat_map(|dpi| dpi.to_le_bytes()));
        self.pro_write(vec![pro(&body)])
    }

    fn tell_dial(&self, dial: Dial, value: u16) -> Option<Vec<Report>> {
        let switch = || (value < 2).then_some(value as u8);
        match self.kind {
            Kind::Xs1 => {
                let body = match dial {
                    Dial::MotionSync => vec![SENSOR, 0x05, 2, 0, 0, 1, switch()?],
                    Dial::Ripple => vec![SENSOR, 0x03, 2, 0, 0, 1, switch()?],
                    Dial::AngleSnap => vec![SENSOR, 0x04, 2, 0, 0, 1, switch()?],
                    Dial::LiftOff if XS1_LIFTS.contains(&value) => {
                        vec![SENSOR, 0x02, 3, 0, 0, 1, 2, value as u8]
                    }
                    Dial::Debounce if value <= DEBOUNCE_MOST => {
                        vec![BUTTONS, 0x03, 3, 0, 0, 1, value as u8]
                    }
                    _ => return None,
                };
                Some(vec![xs1(&body)])
            }
            Kind::Pro => {
                let body = match dial {
                    Dial::MotionSync => vec![PRO_SYNC, 1, switch()?],
                    Dial::Ripple => vec![PRO_RIPPLE, 1, switch()?],
                    Dial::AngleSnap => vec![PRO_SNAP, 1, switch()?],
                    Dial::Performance => vec![PRO_PERFORMANCE, 1, switch()?],
                    Dial::Rate if RATES.contains(&value) => {
                        let [low, high] = value.to_le_bytes();
                        vec![PRO_RATE, 1, low, high]
                    }
                    Dial::Sleep if value != NEVER && PRO_SLEEPS.contains(&value) => {
                        let mut body = vec![PRO_SLEEP, 1];
                        body.extend((u32::from(value) * 1000).to_le_bytes());
                        body
                    }
                    _ => return None,
                };
                Some(self.pro_write(vec![pro(&body)]))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// A simulated mouse: what it answers to each question.
    fn memory(model: &Model) -> Memory {
        let mut memory = Memory::new();
        for what in Ask::ALL {
            let Some(asked) = model.ask(what) else {
                continue;
            };
            let mut body = [0; LENGTH - 1];
            body.copy_from_slice(&asked[1..]);
            match (model.kind, what) {
                (Kind::Xs1, Ask::Dpi) => body[7..11].copy_from_slice(&[0x20, 3, 0x20, 3]),
                (Kind::Xs1, Ask::Lift) => body[8] = 10,
                (Kind::Pro, Ask::Dpi) => {
                    body[2..4].copy_from_slice(&[3, 1]);
                    for at in 0..3 {
                        body[4 + at * 4..][..4].copy_from_slice(&[0x20, 3, 0x20, 3]);
                    }
                }
                (Kind::Pro, Ask::Rate) => body[2..4].copy_from_slice(&1000u16.to_le_bytes()),
                (Kind::Pro, Ask::Sleep) => body[2..6].copy_from_slice(&60_000u32.to_le_bytes()),
                _ => {}
            }
            memory.insert(what, body);
        }
        memory
    }

    /// The simulated mouse takes a change.
    fn take(model: &Model, memory: &mut Memory, sent: &Report) {
        let (what, from, to) = match model.kind {
            Kind::Xs1 => {
                let what = match (sent[2], sent[3]) {
                    (DPI_GROUP, 2) => (Ask::Dpi, 8, 7, 4),
                    (SENSOR, 5) => (Ask::Sync, 8, 7, 1),
                    (SENSOR, 3) => (Ask::Ripple, 8, 7, 1),
                    (SENSOR, 4) => (Ask::Snap, 8, 7, 1),
                    (SENSOR, 2) => (Ask::Lift, 9, 8, 1),
                    (BUTTONS, 3) => (Ask::Debounce, 8, 7, 1),
                    other => panic!("{other:?}"),
                };
                let to = what.2;
                (what.0, &sent[what.1..what.1 + what.3], to)
            }
            Kind::Pro => {
                let what = match sent[1] {
                    PRO_DPI => Ask::Dpi,
                    PRO_RATE => Ask::Rate,
                    PRO_SYNC => Ask::Sync,
                    PRO_RIPPLE => Ask::Ripple,
                    PRO_SNAP => Ask::Snap,
                    PRO_SLEEP => Ask::Sleep,
                    PRO_PERFORMANCE => Ask::Performance,
                    PRO_APPLY => return,
                    other => panic!("{other:02x}"),
                };
                (what, &sent[3..63], 2)
            }
        };
        memory.get_mut(&what).unwrap()[to..to + from.len()].copy_from_slice(from);
    }

    fn told(model: &Model, memory: &mut Memory, change: &Change) {
        for report in model.tell(change, memory).unwrap() {
            take(model, memory, &report);
        }
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for model in MODELS {
            let mut memory = memory(model);
            let start = model.state(&memory);
            for &dial in start.dials.keys() {
                let all = match start.choices(dial) {
                    [] if dial == Dial::Stage && model.kind == Kind::Xs1 => vec![],
                    [] if dial == Dial::Stage => vec![1, 2, 3],
                    [] if dial == Dial::Rate => RATES.to_vec(),
                    [] => vec![0, 1],
                    all => all.to_vec(),
                };
                for value in all {
                    told(model, &mut memory, &Change::Dial(dial, value));
                    let state = model.state(&memory);
                    assert_eq!(state.dials.get(&dial), Some(&value), "{dial:?}");
                }
            }
            let (least, most) = model.dpi_range();
            for dpi in [least, most] {
                let stages = vec![[dpi, dpi]; start.stages.len()];
                told(model, &mut memory, &Change::Stages(stages.clone()));
                assert_eq!(model.state(&memory).stages, stages);
            }
        }
    }

    #[test]
    fn what_a_mouse_does_not_have_makes_no_packet() {
        for model in MODELS {
            let memory = memory(model);
            for change in [
                Change::Dial(Dial::Stage, 0),
                Change::Dial(Dial::Stage, 7),
                Change::Dial(Dial::AngleSnap, 2),
                Change::Dial(Dial::Sleep, NEVER),
                Change::Dial(Dial::Hyper, 1),
                Change::Stages(vec![]),
                Change::Stages(vec![[825, 825]; model.state(&memory).stages.len()]),
                Change::Colors(vec![[0; 3]]),
            ] {
                assert_eq!(model.tell(&change, &memory), None, "{change:?}");
            }
            assert_eq!(
                model.tell(&Change::Dial(Dial::Ripple, 1), &Memory::new()),
                None
            );
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        for model in MODELS {
            let memory = memory(model);
            let mut packets: Vec<_> = Ask::ALL.iter().filter_map(|one| model.ask(*one)).collect();
            for dial in Dial::ALL {
                for value in 0..=2000 {
                    let told = model.tell(&Change::Dial(dial, value), &memory);
                    packets.extend(told.into_iter().flatten());
                }
            }
            for packet in packets {
                match model.kind {
                    Kind::Xs1 => {
                        let command = (packet[2], packet[3] & !READ);
                        let known = [(8, 1), (5, 2), (7, 5), (7, 3), (7, 4), (7, 2), (4, 3)];
                        assert!(known.contains(&command), "{command:?}");
                    }
                    Kind::Pro => assert!(
                        [
                            PRO_DPI,
                            PRO_RATE,
                            PRO_BATTERY,
                            PRO_SYNC,
                            PRO_RIPPLE,
                            PRO_SNAP
                        ]
                        .into_iter()
                        .chain([PRO_SLEEP, PRO_APPLY, PRO_PERFORMANCE, PRO_PROFILE])
                        .any(|one| one == packet[1])
                    ),
                }
            }
        }
    }

    #[test]
    fn an_answer_belongs_to_its_packet() {
        let asked = MODELS[0].ask(Ask::Dpi).unwrap();
        assert_eq!(asked[..5], [0, 0, 5, 0x82, 5]);
        assert_eq!(asked[63..], [0x8c, 0]);
        assert!(answer(Kind::Xs1, &asked, &asked).unwrap().is_ok());
        assert_eq!(answer(Kind::Xs1, &asked, &[0; LENGTH]), None);
        assert_eq!(answer(Kind::Xs1, &asked, &asked[..9]), None);
        let asked = MODELS[2].ask(Ask::Dpi).unwrap();
        assert!(answer(Kind::Pro, &asked, &asked).unwrap().is_ok());
        let mut no = [0; LENGTH];
        no[1] = 0xa6;
        assert_eq!(answer(Kind::Pro, &asked, &no), Some(Err(())));
        assert_eq!(answer(Kind::Pro, &asked, &[0; LENGTH]), None);
    }

    #[test]
    fn numbers_are_one_mouse_each() {
        let mut seen = BTreeSet::new();
        assert!(MODELS.iter().all(|model| seen.insert(model.product)));
    }
}
