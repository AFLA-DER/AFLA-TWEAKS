//! Noir's M2-NEX and AJAZZ's AJ139 V2 MC: two mice with the same inside,
//! which only their names tell apart. Nobody has tried one with this app yet.
//!
//! Left out on purpose, and written back as they were: the lift-off, the wait
//! of the buttons and the sleep, whose units are not known.

use crate::mouse::{Battery, Change, Dial, State};

/// The number of the report, always zero, and 64 bytes.
pub type Frame = [u8; 65];
pub const CABLE: u16 = 0xa8a4;
pub const RECEIVER: u16 = 0xa8a5;
pub const PRODUCT: u16 = 0x2255;
pub const USAGE: (u16, u16) = (0xff01, 0x10);

const START: u8 = 0x55;
const READ: u8 = 0x0e;
const WRITE: u8 = 0x0f;
const BATTERY: u8 = 0x30;

const RATES: [u16; 4] = [125, 250, 500, 1000];
const LOWEST: u16 = 200;
const HIGHEST: u16 = 12_000;
const STEP: u16 = 100;
const SLOTS: usize = 6;

/// Where each value is, the number of the report counted.
mod place {
    pub const LIGHT: usize = 10;
    pub const RATE: usize = 11;
    pub const COUNT: usize = 12;
    pub const STAGE: usize = 13;
    pub const DPI: usize = 14;
    pub const REST: usize = 49;
    /// Read here, and written one place before.
    pub const WAKE: usize = 56;
}

const MODELS: [(&str, &str); 2] = [("Noir Gear", "M2-NEX"), ("AJAZZ", "AJ139 V2 MC")];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.into_iter()
}

/// The whole name of the mouse that gives itself this one.
pub fn known(says: &str) -> Option<String> {
    let plain = |name: &str| {
        let kept = name.chars().filter(|one| !matches!(one, ' ' | '-' | '_'));
        kept.collect::<String>().to_lowercase()
    };
    let (maker, name) = MODELS.iter().find(|(maker, name)| {
        [plain(name), plain(&format!("{maker}{name}"))].contains(&plain(says))
    })?;
    Some(format!("{maker} {name}"))
}

fn frame(command: u8, head: &[u8]) -> Frame {
    let mut frame = [0; 65];
    frame[1..3].copy_from_slice(&[START, command]);
    frame[3..3 + head.len()].copy_from_slice(head);
    frame
}

pub fn ask() -> Frame {
    frame(READ, &[0xa5, 0x0b, 0x2f, 1, 1])
}

pub fn ask_battery() -> Frame {
    frame(BATTERY, &[0xa5, 0x0b, 0x2e, 1, 1])
}

fn is_answer(command: u8, heard: &[u8]) -> bool {
    heard.len() == size_of::<Frame>() && heard[2] == command
}

pub fn told_battery(heard: &[u8]) -> Option<Battery> {
    (is_answer(BATTERY, heard) && heard[9] <= 100).then(|| Battery {
        percent: heard[9],
        charging: heard[10] != 0,
    })
}

/// All its settings, as it says them in one answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Memory(Frame);

/// The mouse's answer to `ask`, when it makes sense.
pub fn answer(heard: &[u8]) -> Option<Memory> {
    let memory = Memory(*heard.first_chunk()?);
    let fine = is_answer(READ, heard)
        && (1..=SLOTS).contains(&memory.count())
        && (1..=memory.count()).contains(&memory.0[place::STAGE].into())
        && (memory.stages().iter()).all(|dpi| (LOWEST..=HIGHEST).contains(&dpi[0]));
    fine.then_some(memory)
}

impl Memory {
    fn count(&self) -> usize {
        self.0[place::COUNT].into()
    }

    fn stages(&self) -> Vec<[u16; 2]> {
        let all = self.0[place::DPI..].as_chunks::<2>().0;
        let used = all.iter().take(self.count());
        used.map(|dpi| [u16::from_le_bytes(*dpi); 2]).collect()
    }

    pub fn state(&self, name: &str, on_cable: bool, battery: Option<Battery>) -> State {
        let mut state = State {
            name: name.into(),
            on_cable,
            battery,
            stages: self.stages(),
            dpi: (LOWEST, HIGHEST),
            dpi_step: STEP,
            most_stages: self.count(),
            same_stages: true,
            choices: [(Dial::Rate, RATES.to_vec())].into(),
            ..Default::default()
        };
        let stage = self.0[place::STAGE].into();
        state.dials.insert(Dial::Stage, stage);
        let rate = usize::from(self.0[place::RATE]).checked_sub(1);
        if let Some(hz) = rate.and_then(|at| RATES.get(at)) {
            state.dials.insert(Dial::Rate, *hz);
        }
        state
    }

    /// All the settings as they were read, but for the change.
    pub fn tell(&self, change: &Change) -> Option<Frame> {
        let mut told = frame(WRITE, &[0xae, 0x0a, 0x2f, 1, 1]);
        let slots = place::LIGHT..place::DPI + 2 * SLOTS;
        told[slots.clone()].copy_from_slice(&self.0[slots]);
        let rest = place::REST..place::WAKE - 1;
        told[rest.clone()].copy_from_slice(&self.0[rest]);
        told[place::WAKE - 1] = self.0[place::WAKE];
        match change {
            Change::Dial(Dial::Rate, hz) => {
                told[place::RATE] = RATES.iter().position(|one| one == hz)? as u8 + 1;
            }
            Change::Dial(Dial::Stage, step) => {
                let fits = (1..=self.count()).contains(&usize::from(*step));
                told[place::STAGE] = fits.then_some(*step as u8)?;
            }
            Change::Stages(wanted) if wanted.len() == self.count() => {
                for (at, (&[x, y], old)) in wanted.iter().zip(self.stages()).enumerate() {
                    let fits = (LOWEST..=HIGHEST).contains(&x) && x.is_multiple_of(STEP);
                    if x != y || (x != old[0] && !fits) {
                        return None;
                    }
                    told[place::DPI + 2 * at..][..2].copy_from_slice(&x.to_le_bytes());
                }
            }
            _ => return None,
        }
        Some(told)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four steps on, on the second, 1000 Hz.
    fn heard() -> Frame {
        let mut heard: Frame = std::array::from_fn(|at| at as u8);
        heard[..3].copy_from_slice(&[0, 0xaa, READ]);
        heard[place::RATE..place::DPI].copy_from_slice(&[4, 4, 2]);
        for (at, dpi) in [600u16, 800, 1600, 3200, 5000, 12_000].iter().enumerate() {
            heard[place::DPI + 2 * at..][..2].copy_from_slice(&dpi.to_le_bytes());
        }
        heard
    }

    /// What the mouse says after it was told.
    fn after(told: &Frame) -> Memory {
        assert_eq!(told[..8], [0, START, WRITE, 0xae, 0x0a, 0x2f, 1, 1]);
        let mut now = heard();
        now[place::LIGHT..26].copy_from_slice(&told[place::LIGHT..26]);
        now[place::REST..55].copy_from_slice(&told[place::REST..55]);
        now[place::WAKE] = told[55];
        answer(&now).unwrap()
    }

    #[test]
    fn it_says_back_what_it_was_told() {
        let mouse = answer(&heard()).unwrap();
        let steps = [[200; 2], [12_000; 2], [1600; 2], [3200; 2]];
        let mut wanted = vec![Change::Stages(steps.to_vec())];
        wanted.extend(RATES.map(|hz| Change::Dial(Dial::Rate, hz)));
        wanted.extend((1..=4).map(|step| Change::Dial(Dial::Stage, step)));
        for change in wanted {
            let then = after(&mouse.tell(&change).unwrap());
            let state = then.state("", true, None);
            assert_eq!(change.before(&state), Some(change));
            // Everything else is as it was.
            assert_eq!(then.0[22..], heard()[22..]);
            assert_eq!(then.0[place::LIGHT], heard()[place::LIGHT]);
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let mouse = answer(&heard()).unwrap();
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 0),
            Change::Dial(Dial::Stage, 5),
            Change::Dial(Dial::Debounce, 2),
            Change::Stages(vec![[800; 2]; 6]),
            Change::Stages(vec![[650; 2], [800; 2], [1600; 2], [3200; 2]]),
            Change::Stages(vec![[600, 800], [800; 2], [1600; 2], [3200; 2]]),
        ] {
            assert_eq!(mouse.tell(&change), None, "{change:?}");
        }
    }

    #[test]
    fn an_answer_that_makes_no_sense_is_refused() {
        for (at, byte) in [
            (2, BATTERY),
            (place::COUNT, 0),
            (place::COUNT, 7),
            (place::STAGE, 5),
            (place::DPI + 1, 0xff),
        ] {
            let mut odd = heard();
            odd[at] = byte;
            assert_eq!(answer(&odd), None, "{at}");
        }
        // Nothing was ever kept in it.
        assert_eq!(answer(&[0xff; 65]), None);
        assert_eq!(answer(&heard()[..64]), None);
    }

    #[test]
    fn only_the_two_names_are_known() {
        for says in ["AJAZZ AJ139 V2 MC", "AJ139 V2 MC"] {
            assert_eq!(known(says).unwrap(), "AJAZZ AJ139 V2 MC");
        }
        assert_eq!(known("M2-NEX").unwrap(), "Noir Gear M2-NEX");
        for says in ["", "USB Receiver", "AJAZZ AJ139 V2 MAX"] {
            assert_eq!(known(says), None);
        }
    }
}
