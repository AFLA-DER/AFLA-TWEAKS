//! The newer mice of ATK and VXE. Each says its own two numbers, also behind a
//! receiver, and only the known ones are touched. Nobody has tried one with
//! this app yet.
//!
//! Left out on purpose: the lift-off, which not all of them count alike, and
//! the sensor's modes, which are three and not a switch.

use crate::mouse::{Battery, Change, Dial, State};

/// The number of the report and 63 bytes.
pub type Frame = [u8; 64];
pub const VENDOR: u16 = 0x373b;
pub const USAGE: (u16, u16) = (0xff05, 1);
const REPORT: u8 = 8;
const CODE: u8 = 0x72;
const WRONG: u8 = 0xff;

/// A command: its number, how long it says it is, how long its data are.
type Command = (u8, u8, u8);
const SET_RATE: Command = (1, 3, 1);
const SET_DPI: Command = (2, 12, 10);
const BATTERY: Command = (7, 2, 1);
const SETTINGS: Command = (9, 19, 17);
const SET_SNAP: Command = (11, 3, 1);
const SET_RIPPLE: Command = (12, 3, 1);
const SET_MOTION: Command = (13, 3, 1);
const CHARGING: Command = (15, 2, 1);
const SET_SLEEP: Command = (21, 5, 2);
const SET_DEBOUNCE: Command = (22, 3, 1);
const MEMORY: Command = (23, 10, 13);
const LINK: Command = (26, 2, 1);
const WHO: Command = (74, 8, 6);

/// The steps are kept in `CHUNKS` pieces, from the first place on.
const CHUNK: usize = 10;
pub const CHUNKS: usize = 7;
const SLOTS: usize = 8;

const RATES: [(u16, u8); 7] = [
    (125, 3),
    (250, 2),
    (500, 1),
    (1000, 0),
    (2000, 6),
    (4000, 5),
    (8000, 4),
];
/// Each kind of receiver or cable, with its fastest rate.
const LINKS: [(To, u16); 8] = [
    (To::BehindReceiver, 1000),
    (To::BehindReceiver, 4000),
    (To::Plugged, 1000),
    (To::Plugged, 8000),
    (To::BehindReceiver, 2000),
    (To::BehindReceiver, 8000),
    (To::Plugged, 2000),
    (To::Plugged, 4000),
];
const SLEEPS: [u16; 6] = [30, 60, 120, 300, 600, 1800];
const DEBOUNCES: std::ops::RangeInclusive<u16> = 1..=15;

/// The lowest DPI, the highest and between one and the next. Where the sensor
/// goes further with wider steps, the widest or the end of the narrow ones.
pub type Sensor = (u16, u16, u16);
const MASTER: Sensor = (50, 40_000, 50);
const ULTRA: Sensor = (50, 30_000, 50);
const DM: Sensor = (50, 36_000, 50);
const FAST_3395: Sensor = (100, 30_000, 50);
const SE_3395: Sensor = (200, 18_000, 50);
const CORE: Sensor = (100, 26_000, 100);
const LOW_3315: Sensor = (200, 16_000, 100);
const LOW_3311: Sensor = (200, 15_000, 100);

const ATK: &str = "ATK";
const VXE: &str = "VXE";
pub type Model = (u8, u32, &'static str, &'static str, Sensor);
#[rustfmt::skip]
const MODELS: [Model; 64] = [
    (1, 1, ATK, "ZERO", ULTRA),
    (1, 2, ATK, "A9 Ultimate 3.0", ULTRA),
    (1, 3, ATK, "Ghost Ultimate", ULTRA),
    (1, 4, ATK, "A9 Mini +", MASTER),
    (1, 6, ATK, "A9 Air +", MASTER),
    (1, 7, ATK, "A9 ULTRA MAX 2.0 +", ULTRA),
    (1, 8, ATK, "ZERO +", MASTER),
    (1, 9, ATK, "A9 Ultimate +", MASTER),
    (1, 10, ATK, "PHANTOM ULTIMATE", MASTER),
    (1, 12, ATK, "X1 ULTIMATE 2.0+", MASTER),
    (1, 13, ATK, "X1 Ultra Max 2.0 + Tri-Mode", MASTER),
    (1, 14, ATK, "X1 Air+", MASTER),
    (1, 15, ATK, "A9 Ultimate +", MASTER),
    (1, 16, ATK, "A9 Mini", ULTRA),
    (1, 17, ATK, "F1 V3 ULTIMATE+", MASTER),
    (1, 18, ATK, "F1 V3 ULTIMATE+", MASTER),
    (1, 19, ATK, "F1 V3 ULTRA MAX", ULTRA),
    (1, 21, ATK, "PHANTOM ULTIMATE", MASTER),
    (1, 22, ATK, "A9 Ultimate", ULTRA),
    (1, 24, ATK, "ZERO + GENGAR EDITION", MASTER),
    (1, 26, ATK, "A9 Air", ULTRA),
    (1, 27, ATK, "F1 V3 ULTIMATE", ULTRA),
    (1, 28, ATK, "F1 V3 ULTIMATE+", MASTER),
    (1, 36, ATK, "PHANTOM ULTIMATE", MASTER),
    (2, 1, ATK, "A9 Pro Max 2.0 NK", FAST_3395),
    (2, 2, ATK, "A9 SE NK", LOW_3311),
    (2, 3, ATK, "A9 2.0 NK", SE_3395),
    (2, 4, ATK, "A9 Plus NK", FAST_3395),
    (2, 5, VXE, "V3 NK", LOW_3311),
    (2, 6, VXE, "V3 PRO NK", SE_3395),
    (2, 7, VXE, "V3 Plus", FAST_3395),
    (2, 9, VXE, "R1 S NK", LOW_3311),
    (2, 13, ATK, "A9 Plus 2.0+", ULTRA),
    (2, 14, ATK, "A9 Pro Max 2.0 NK", ULTRA),
    (2, 15, VXE, "V3 PRO Max", CORE),
    (2, 16, ATK, "X1 SE Nearlink", SE_3395),
    (2, 17, VXE, "R1 PRO MAX 2.0 NK", ULTRA),
    (2, 19, VXE, "R2 SE NK", LOW_3315),
    (2, 20, ATK, "A9 NB ULTRA", ULTRA),
    (2, 21, VXE, "V3 NK", LOW_3315),
    (2, 22, VXE, "R1 SE+", CORE),
    (2, 25, ATK, "U2 Plus NK", ULTRA),
    (2, 26, ATK, "A9 Plus NK", DM),
    (2, 27, ATK, "A9 Pro Max 2.0 NK", DM),
    (2, 28, VXE, "R1 NK", CORE),
    (2, 29, ATK, "A9 3.0 NK", CORE),
    (2, 30, VXE, "V3 PRO NK", CORE),
    (2, 31, VXE, "R1 S NK", LOW_3315),
    (2, 32, ATK, "A9 SE 3.0 NK", LOW_3315),
    (2, 33, ATK, "X1 SE NK", CORE),
    (2, 34, ATK, "A9 Plus 3.0 NK", ULTRA),
    (2, 35, ATK, "A9 Pro Max 3.0 NK", ULTRA),
    (2, 38, ATK, "A9 3.0 NK", CORE),
    (2, 39, ATK, "A9 SE 3.0 NK", LOW_3315),
    (2, 40, ATK, "A9 Plus 3.0 NK", ULTRA),
    (2, 41, ATK, "A9 Pro Max 3.0 NK", ULTRA),
    (2, 42, VXE, "R1 SE+", CORE),
    (2, 43, VXE, "R1 NK", CORE),
    (2, 44, VXE, "R1 S NK", LOW_3315),
    (2, 45, VXE, "V3 NK", LOW_3315),
    (2, 48, VXE, "V3 Silent NK", LOW_3315),
    (2, 49, VXE, "V3 Pro Silent NK", CORE),
    (2, 50, ATK, "X1 V3 SE NK", CORE),
    (8, 1, ATK, "ZERO +", MASTER),
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    // The same name can have more than one sensor.
    (MODELS.iter().enumerate())
        .filter(|(at, (_, _, maker, name, _))| {
            let same = |one: &Model| (one.2, one.3) == (*maker, *name);
            !MODELS[..*at].iter().any(same)
        })
        .map(|(_, (_, _, maker, name, _))| (*maker, *name))
}

/// The mouse itself, or what is plugged in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum To {
    Plugged,
    BehindReceiver,
}

fn frame(to: To, (number, length, size): Command, data: &[u8]) -> Frame {
    let mut frame = [0; 64];
    frame[0] = REPORT;
    let behind = u8::from(to == To::BehindReceiver);
    frame[2..8].copy_from_slice(&[CODE, length, 0, behind, number, size]);
    frame[8..8 + data.len()].copy_from_slice(data);
    frame[1] = (frame[2..].iter()).fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    frame
}

pub fn ask_who(to: To) -> Frame {
    frame(to, WHO, &[])
}

pub fn ask_link() -> Frame {
    frame(To::Plugged, LINK, &[])
}

pub fn ask_settings(to: To) -> Frame {
    frame(to, SETTINGS, &[])
}

pub fn ask_battery(to: To) -> [Frame; 2] {
    [BATTERY, CHARGING].map(|command| frame(to, command, &[]))
}

pub fn ask_steps(to: To, chunk: usize) -> Frame {
    frame(to, MEMORY, &[(1 + chunk * CHUNK) as u8, 0, CHUNK as u8])
}

/// The data that answer `asked`; `Err` when the mouse says no.
pub fn answer(asked: &Frame, heard: &[u8]) -> Option<Result<Vec<u8>, ()>> {
    let ours = heard.len() >= 7 && heard[..2] == [REPORT, CODE] && heard[4..6] == asked[5..7];
    if !ours {
        return None;
    }
    if heard[2] == WRONG {
        return Some(Err(()));
    }
    // What follows is left from the answer before.
    let data = heard[7..].get(..heard[6].into())?;
    let places = asked[6] == MEMORY.0;
    if places && !data.starts_with(&asked[8..11]) {
        return None;
    }
    Some(Ok(data[if places { 3 } else { 0 }..].to_vec()))
}

/// `None`: a mouse this app doesn't know.
pub fn told_who(data: &[u8]) -> Option<&'static Model> {
    let maker = *data.get(1)?;
    let model = u32::from_le_bytes(*data.get(2..)?.first_chunk()?);
    MODELS.iter().find(|one| (one.0, one.1) == (maker, model))
}

/// Where the mouse is, and the fastest rate there.
pub fn told_link(data: &[u8]) -> Option<(To, u16)> {
    LINKS.get(usize::from(*data.first()?)).copied()
}

pub fn told_battery(percent: &[u8], charging: &[u8]) -> Option<Battery> {
    Some(Battery {
        percent: percent.first().copied().filter(|one| *one <= 100)?,
        charging: charging.first() == Some(&1),
    })
}

/// The two numbers and the name `told_who` found.
pub fn full_name((_, _, maker, name, _): &Model) -> String {
    format!("{maker} {name}")
}

/// All its settings, as it says them.
#[derive(Debug, Clone)]
pub struct Memory {
    model: &'static Model,
    to: To,
    fastest: u16,
    settings: Vec<u8>,
    steps: Vec<u8>,
    count: usize,
}

/// Where each value is in the settings.
mod place {
    pub const PROFILE: usize = 0;
    pub const RATE: usize = 2;
    pub const MOTION: usize = 6;
    pub const SNAP: usize = 7;
    pub const RIPPLE: usize = 8;
    pub const SLEEP: usize = 9;
    pub const DEBOUNCE: usize = 11;
}

impl Memory {
    /// `None`: they make no sense, and nothing is written.
    pub fn new(
        model: &'static Model,
        to: To,
        fastest: u16,
        settings: Vec<u8>,
        steps: Vec<u8>,
    ) -> Option<Memory> {
        let mut memory = Memory {
            model,
            to,
            fastest,
            settings,
            steps,
            count: 0,
        };
        if memory.settings.len() <= place::DEBOUNCE || memory.steps.len() < 2 + 8 * SLOTS {
            return None;
        }
        let places = usize::from(memory.steps[1]).min(SLOTS);
        memory.count = (0..places).take_while(|at| memory.dpi(*at)[0] != 0).count();
        (usize::from(memory.steps[0]) < memory.count).then_some(memory)
    }

    fn step(&self, at: usize) -> &[u8] {
        &self.steps[2 + 8 * at..][..8]
    }

    fn dpi(&self, at: usize) -> [u16; 2] {
        let step = self.step(at);
        [0, 2].map(|axis| u16::from_le_bytes([step[axis], step[axis + 1]]))
    }

    fn rates(&self) -> impl Iterator<Item = (u16, u8)> {
        RATES.into_iter().filter(|(hz, _)| *hz <= self.fastest)
    }

    pub fn state(&self, battery: Option<Battery>) -> State {
        let settings = &self.settings;
        let (lowest, highest, step) = self.model.4;
        let mut state = State {
            name: full_name(self.model),
            on_cable: self.to == To::Plugged,
            battery,
            profile: settings[place::PROFILE],
            stages: (0..self.count).map(|at| self.dpi(at)).collect(),
            dpi: (lowest, highest),
            dpi_step: step,
            most_stages: self.count,
            same_stages: true,
            ..Default::default()
        };
        let dials = &mut state.dials;
        dials.insert(Dial::Stage, u16::from(self.steps[0]) + 1);
        if let Some((hz, _)) = RATES.iter().find(|(_, one)| *one == settings[place::RATE]) {
            dials.insert(Dial::Rate, *hz);
        }
        for (dial, at) in [
            (Dial::MotionSync, place::MOTION),
            (Dial::AngleSnap, place::SNAP),
            (Dial::Ripple, place::RIPPLE),
        ] {
            dials.insert(dial, (settings[at] == 1).into());
        }
        let sleep = [settings[place::SLEEP], settings[place::SLEEP + 1]];
        dials.insert(Dial::Sleep, u16::from_le_bytes(sleep));
        dials.insert(Dial::Debounce, settings[place::DEBOUNCE].into());
        state.choices = [
            (Dial::Rate, self.rates().map(|(hz, _)| hz).collect()),
            (Dial::Sleep, SLEEPS.to_vec()),
            (Dial::Debounce, DEBOUNCES.collect()),
        ]
        .into();
        state
    }

    /// The step as it is but for its DPI, in use or not.
    fn tell_step(&self, at: usize, dpi: [u16; 2], in_use: bool) -> Frame {
        let mut data = [0; 10];
        data[0] = at as u8;
        data[1..3].copy_from_slice(&dpi[0].to_le_bytes());
        data[3..5].copy_from_slice(&dpi[1].to_le_bytes());
        // The light of the step.
        data[5..8].copy_from_slice(&self.step(at)[4..7]);
        data[9] = in_use.into();
        frame(self.to, SET_DPI, &data)
    }

    /// One packet for each thing that changes, each whole by itself.
    pub fn tell(&self, change: &Change) -> Option<Vec<Frame>> {
        let one = |command, data: &[u8]| Some(vec![frame(self.to, command, data)]);
        let in_use = usize::from(self.steps[0]);
        match change {
            Change::Stages(wanted) if wanted.len() == self.count => {
                let (lowest, highest, step) = self.model.4;
                let mut told = Vec::new();
                for (at, &dpi) in wanted.iter().enumerate() {
                    if dpi == self.dpi(at) {
                        continue;
                    }
                    let fits = (lowest..=highest).contains(&dpi[0])
                        && dpi[0].is_multiple_of(step)
                        && dpi[0] == dpi[1];
                    told.push(fits.then(|| self.tell_step(at, dpi, at == in_use))?);
                }
                Some(told)
            }
            Change::Dial(Dial::Stage, step) => {
                let at = usize::from(*step).checked_sub(1)?;
                (at < self.count).then(|| vec![self.tell_step(at, self.dpi(at), true)])
            }
            Change::Dial(Dial::Rate, hz) => {
                let (_, byte) = self.rates().find(|(one, _)| one == hz)?;
                one(SET_RATE, &[byte])
            }
            Change::Dial(Dial::Sleep, wait) if SLEEPS.contains(wait) => {
                one(SET_SLEEP, &wait.to_le_bytes())
            }
            Change::Dial(Dial::Debounce, wait) if DEBOUNCES.contains(wait) => {
                one(SET_DEBOUNCE, &[*wait as u8])
            }
            Change::Dial(Dial::MotionSync, on @ 0..=1) => one(SET_MOTION, &[*on as u8]),
            Change::Dial(Dial::AngleSnap, on @ 0..=1) => one(SET_SNAP, &[*on as u8]),
            Change::Dial(Dial::Ripple, on @ 0..=1) => one(SET_RIPPLE, &[*on as u8]),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(fastest: u16) -> Memory {
        let model = told_who(&[0, 1, 1, 0, 0, 0]).unwrap();
        let mut settings = vec![0; 17];
        settings[place::PROFILE] = 1;
        settings[place::SLEEP] = 60;
        settings[place::DEBOUNCE] = 4;
        // Three steps, on the second; the table says eight.
        let mut steps = vec![1, 8];
        for dpi in [400u16, 800, 1600, 0, 0, 0, 0, 0] {
            steps.extend(dpi.to_le_bytes());
            steps.extend(dpi.to_le_bytes());
            steps.extend([7, 8, 9, 0]);
        }
        Memory::new(model, To::BehindReceiver, fastest, settings, steps).unwrap()
    }

    /// What the mouse keeps after it was told.
    fn after(mut now: Memory, told: &[Frame]) -> Memory {
        for frame in told {
            let sum: u32 = frame[2..].iter().map(|one| u32::from(*one)).sum();
            assert_eq!(u32::from(frame[1]), sum % 256);
            assert_eq!((frame[0], frame[2], frame[5]), (REPORT, CODE, 1));
            let data = &frame[8..];
            let at = match frame[6] {
                2 => {
                    let at = usize::from(data[0]);
                    now.steps[2 + 8 * at..][..7].copy_from_slice(&data[1..8]);
                    if data[9] == 1 {
                        now.steps[0] = data[0];
                    }
                    continue;
                }
                1 => place::RATE,
                11 => place::SNAP,
                12 => place::RIPPLE,
                13 => place::MOTION,
                21 => place::SLEEP,
                22 => place::DEBOUNCE,
                other => panic!("{other}"),
            };
            let size = usize::from(frame[7]);
            now.settings[at..at + size].copy_from_slice(&data[..size]);
        }
        now
    }

    #[test]
    fn it_says_back_what_it_was_told() {
        let mouse = memory(8000);
        let state = mouse.state(None);
        assert_eq!((state.name.as_str(), state.profile), ("ATK ZERO", 1));
        assert_eq!(state.stages, [[400; 2], [800; 2], [1600; 2]]);
        let mut wanted = vec![Change::Stages(vec![[50; 2], [30_000; 2], [1600; 2]])];
        for dial in state.dials.keys() {
            let few = match dial {
                Dial::Stage => vec![1, 2, 3],
                _ => vec![0, 1],
            };
            let values = state.choices.get(dial).cloned().unwrap_or(few);
            wanted.extend(values.into_iter().map(|value| Change::Dial(*dial, value)));
        }
        for change in wanted {
            let told = mouse.tell(&change).unwrap();
            let then = after(mouse.clone(), &told);
            assert_eq!(change.before(&then.state(None)), Some(change.clone()));
            for at in 0..SLOTS {
                assert_eq!(then.step(at)[4..], mouse.step(at)[4..]);
            }
            if !matches!(change, Change::Dial(Dial::Stage, _)) {
                assert_eq!(then.steps[0], 1);
            }
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let mouse = memory(1000);
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Debounce, 0),
            Change::Dial(Dial::Debounce, 16),
            Change::Dial(Dial::Sleep, crate::mouse::NEVER),
            Change::Dial(Dial::LiftOff, 10),
            Change::Dial(Dial::Stage, 0),
            Change::Dial(Dial::Stage, 4),
            Change::Stages(vec![[400; 2]; 4]),
            Change::Stages(vec![[400, 800], [800; 2], [1600; 2]]),
            Change::Stages(vec![[410; 2], [800; 2], [1600; 2]]),
        ] {
            assert_eq!(mouse.tell(&change), None, "{change:?}");
        }
    }

    #[test]
    fn an_answer_belongs_to_its_question() {
        let asked = ask_steps(To::Plugged, 2);
        let mut heard = [0xee; 64];
        heard[..10].copy_from_slice(&[REPORT, CODE, 0, 0x3a, 0, 23, 13, 21, 0, 10]);
        assert_eq!(answer(&asked, &heard), Some(Ok(vec![0xee; 10])));
        assert_eq!(answer(&ask_steps(To::Plugged, 3), &heard), None);
        assert_eq!(answer(&ask_steps(To::BehindReceiver, 2), &heard), None);
        assert_eq!(answer(&ask_link(), &heard), None);
        assert_eq!(answer(&asked, &heard[..12]), None);
        heard[2] = WRONG;
        assert_eq!(answer(&asked, &heard), Some(Err(())));
    }

    #[test]
    fn only_known_mice_are_touched() {
        assert_eq!(told_who(&[0, 2, 8, 0, 0, 0]), None);
        assert_eq!(told_who(&[0, 1, 1, 1, 0, 0]), None);
        assert_eq!(told_who(&[0, 1]), None);
        assert_eq!(told_link(&[99]), None);
        assert_eq!(told_link(&[5]), Some((To::BehindReceiver, 8000)));
        for (at, one) in MODELS.iter().enumerate() {
            assert!(
                MODELS[..at]
                    .iter()
                    .all(|two| (two.0, two.1) != (one.0, one.1))
            );
            assert_eq!((one.4.0 % one.4.2, one.4.1 % one.4.2), (0, 0));
        }
        // No step in use, or a table cut short.
        let mouse = memory(1000);
        let mut steps = mouse.steps.clone();
        steps[0] = 3;
        for steps in [steps, mouse.steps[..60].to_vec()] {
            let settings = mouse.settings.clone();
            assert!(Memory::new(mouse.model, mouse.to, 1000, settings, steps).is_none());
        }
    }
}
