//! MotoSpeed's X6, on its cable or on its receiver. Nobody has tried one with
//! this app yet.
//!
//! Left out on purpose: the lift-off, whose millimeters are not known. It
//! stays as it is, like the direction of the wheel.

use crate::mouse::{Battery, Change, Dial, State};

pub const VENDOR: u16 = 0x0bda;
pub const RECEIVER: u16 = 0xffe0;
pub const CABLE: u16 = 0xfff1;
pub const USAGE_PAGE: u16 = 0xffc1;
pub const NAME: &str = "MotoSpeed X6";

const ASK: [u8; 2] = [0xb3, 0x06];
const REPLY: [u8; 2] = [0xb4, 0x06];
const TELL: u8 = 0xb5;
const SLEEP: u8 = 0x0a;
const DPI: u8 = 0x40;
const RATE: u8 = 0x41;
const GENERAL: u8 = 0x42;
const DEBOUNCE: u8 = 0x43;

const RATES: [u16; 6] = [125, 500, 1000, 2000, 4000, 8000];
const RANGE: (u16, u16, u16) = (100, 26_000, 100);
const MOST_DEBOUNCE: u16 = 20;
const MINUTES: [u16; 9] = [1, 2, 3, 5, 10, 15, 20, 30, 60];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("MotoSpeed", "X6"))
}

/// As long as a report has to be, the number of the report first.
fn packet(bytes: &[u8], length: usize) -> Vec<u8> {
    let mut packet = bytes.to_vec();
    packet.resize(length, 0);
    packet
}

pub fn ask(length: usize) -> Vec<u8> {
    packet(&ASK, length)
}

/// All the settings, as the mouse says them in one answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Memory([u8; 21]);

/// Where each value is.
mod place {
    pub const RATE: usize = 3;
    pub const STAGE: usize = 5;
    pub const DPI: usize = 6;
    pub const FLAGS: usize = 16;
    pub const COUNT: usize = 17;
    pub const DEBOUNCE: usize = 18;
    pub const SLEEP: usize = 19;
    pub const POWER: usize = 20;
}

/// In the flags: how high it's lifted, a bit nobody knows, and the wheel.
const LIFT: u8 = 0x03;
const UNKNOWN: u8 = 0x20;
const WHEEL: u8 = 0x40;
const SWITCHES: [(Dial, u8); 4] = [
    (Dial::MotionSync, 0x04),
    (Dial::AngleSnap, 0x08),
    (Dial::Ripple, 0x10),
    (Dial::Performance, 0x80),
];

/// The mouse's answer to `ask`, when it makes sense.
pub fn answer(heard: &[u8]) -> Option<Memory> {
    let memory = Memory(*heard.first_chunk()?);
    let fine = memory.0[..2] == REPLY
        && (1..=5).contains(&memory.0[place::COUNT])
        && memory.0[place::STAGE] < memory.0[place::COUNT]
        && memory
            .stages()
            .iter()
            .all(|dpi| (RANGE.0..=RANGE.1).contains(dpi));
    fine.then_some(memory)
}

impl Memory {
    fn all(&self) -> [u16; 5] {
        let at = |one| place::DPI + 2 * one;
        std::array::from_fn(|one| u16::from_le_bytes([self.0[at(one)], self.0[at(one) + 1]]))
    }

    fn stages(&self) -> Vec<u16> {
        self.all()[..usize::from(self.0[place::COUNT].min(5))].to_vec()
    }

    fn general(&self) -> bool {
        let flags = self.0[place::FLAGS];
        matches!(flags & LIFT, 1 | 2) && flags & UNKNOWN == 0
    }

    pub fn battery(&self, on_cable: bool) -> Option<Battery> {
        let power = self.0[place::POWER];
        // On the cable the number means nothing.
        (!on_cable && power & 0x7f <= 100).then_some(Battery {
            percent: power & 0x7f,
            charging: power & 0x80 != 0,
        })
    }

    pub fn state(&self, on_cable: bool) -> State {
        let mut state = State {
            name: NAME.into(),
            on_cable,
            battery: self.battery(on_cable),
            stages: self.stages().into_iter().map(|dpi| [dpi; 2]).collect(),
            dpi: (RANGE.0, RANGE.1),
            dpi_step: RANGE.2,
            most_stages: usize::from(self.0[place::COUNT]),
            same_stages: true,
            ..Default::default()
        };
        let minutes = u16::from(self.0[place::SLEEP]);
        let dials = &mut state.dials;
        dials.insert(Dial::Stage, u16::from(self.0[place::STAGE]) + 1);
        dials.insert(Dial::Debounce, self.0[place::DEBOUNCE].into());
        dials.insert(Dial::Sleep, minutes * 60);
        if let Some(hz) = RATES.get(usize::from(self.0[place::RATE] >> 4)) {
            dials.insert(Dial::Rate, *hz);
        }
        // They are told all together, so all of them have to be known.
        if self.general() {
            let on = |bit| u16::from(self.0[place::FLAGS] & bit != 0);
            dials.extend(SWITCHES.map(|(dial, bit)| (dial, on(bit))));
        }
        state.choices = [
            (Dial::Rate, RATES.to_vec()),
            (Dial::Debounce, (0..=MOST_DEBOUNCE).collect()),
            (Dial::Sleep, MINUTES.map(|one| one * 60).to_vec()),
        ]
        .into();
        state
    }

    /// The packet that makes the change, `length` bytes long.
    pub fn tell(&self, change: &Change, length: usize) -> Option<Vec<u8>> {
        let dpi = |stage: u8, all: [u16; 5]| {
            let mut bytes = vec![TELL, DPI, 0xff, stage, 0xff];
            bytes.extend(all.iter().flat_map(|dpi| dpi.to_le_bytes()));
            bytes.push(self.0[place::COUNT]);
            bytes
        };
        let bytes = match change {
            Change::Dial(Dial::Rate, hz) => {
                let at = RATES.iter().position(|one| one == hz)? as u8;
                let mut bytes = vec![TELL, RATE, 0xff, at, 0xff];
                bytes.extend(RATES.iter().flat_map(|hz| hz.to_le_bytes()));
                bytes
            }
            Change::Dial(Dial::Debounce, wait @ 0..=MOST_DEBOUNCE) => {
                vec![TELL, DEBOUNCE, *wait as u8]
            }
            Change::Dial(Dial::Sleep, seconds) => {
                let minutes = MINUTES.iter().find(|one| **one * 60 == *seconds)?;
                vec![TELL, SLEEP, 1, *minutes as u8]
            }
            Change::Dial(Dial::Stage, step) => {
                let stage = u8::try_from(*step).ok()?.checked_sub(1)?;
                (stage < self.0[place::COUNT]).then(|| dpi(stage, self.all()))?
            }
            Change::Dial(dial, on @ 0..=1) if self.general() => {
                let (_, bit) = SWITCHES.iter().find(|(one, _)| one == dial)?;
                let mut flags = self.0[place::FLAGS] & !bit;
                if *on == 1 {
                    flags |= bit;
                }
                let is = |bit| flags & bit != 0;
                // The first three say 1 for on, the last two 2.
                let first = |bit| if is(bit) { 1 } else { 2 };
                let last = |bit| if is(bit) { 2 } else { 1 };
                let [motion, snap, ripple, fast] = SWITCHES.map(|(_, bit)| bit);
                vec![
                    TELL,
                    GENERAL,
                    flags & LIFT,
                    first(motion),
                    first(snap),
                    first(ripple),
                    0,
                    last(WHEEL),
                    last(fast),
                ]
            }
            Change::Stages(wanted) if wanted.len() == self.stages().len() => {
                let mut all = self.all();
                for (dpi, &[x, y]) in all.iter_mut().zip(wanted) {
                    let fits = (RANGE.0..=RANGE.1).contains(&x) && x.is_multiple_of(RANGE.2);
                    if x != y || (x != *dpi && !fits) {
                        return None;
                    }
                    *dpi = x;
                }
                dpi(self.0[place::STAGE], all)
            }
            _ => return None,
        };
        Some(packet(&bytes, length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// Three steps on, on the second, 1000 Hz, motion sync on.
    fn heard() -> [u8; 21] {
        let mut heard = [0; 21];
        heard[..6].copy_from_slice(&[0xb4, 6, 0, 0x22, 0, 1]);
        for (at, dpi) in [400u16, 800, 1600, 3200, 6400].into_iter().enumerate() {
            heard[6 + 2 * at..][..2].copy_from_slice(&dpi.to_le_bytes());
        }
        heard[16..].copy_from_slice(&[0x45, 3, 4, 10, 0x80 | 55]);
        heard
    }

    /// What the mouse says after it was told.
    fn after(told: &[u8]) -> Memory {
        let mut now = heard();
        assert_eq!((told[0], told.len()), (TELL, 64));
        match told[1] {
            SLEEP => now[place::SLEEP] = told[3],
            DEBOUNCE => now[place::DEBOUNCE] = told[2],
            RATE => now[place::RATE] = told[3] * 0x11,
            DPI => {
                now[place::STAGE] = told[3];
                now[place::DPI..][..10].copy_from_slice(&told[5..15]);
                now[place::COUNT] = told[15];
            }
            GENERAL => {
                let bit = |at: usize, on, bit| if told[at] == on { bit } else { 0 };
                now[place::FLAGS] = told[2]
                    | bit(3, 1, 0x04)
                    | bit(4, 1, 0x08)
                    | bit(5, 1, 0x10)
                    | bit(7, 2, 0x40)
                    | bit(8, 2, 0x80);
            }
            _ => panic!("{told:x?}"),
        }
        answer(&now).unwrap()
    }

    #[test]
    fn it_says_back_what_it_was_told() {
        let mouse = answer(&heard()).unwrap();
        let state = mouse.state(false);
        assert_eq!(state.dials[&Dial::Rate], 1000);
        assert_eq!(state.battery.unwrap().percent, 55);
        assert_eq!(mouse.state(true).battery, None);
        let mut wanted = vec![Change::Stages(vec![[100; 2], [26_000; 2], [1600; 2]])];
        for dial in state.dials.keys() {
            let own = state.choices.get(dial).cloned();
            let few = if *dial == Dial::Stage {
                vec![1, 2, 3]
            } else {
                vec![0, 1]
            };
            let values = own.unwrap_or(few).into_iter();
            wanted.extend(values.map(|value| Change::Dial(*dial, value)));
        }
        for change in wanted {
            let then = after(&mouse.tell(&change, 64).unwrap());
            assert_eq!(change.before(&then.state(false)), Some(change));
            // The wheel, the lift-off and the steps that are off stay.
            assert_eq!(then.0[place::FLAGS] & 0x43, 0x41);
            assert_eq!(then.all()[3..], [3200, 6400]);
            assert_eq!(then.0[place::COUNT], 3);
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let mouse = answer(&heard()).unwrap();
        for change in [
            Change::Dial(Dial::Stage, 0),
            Change::Dial(Dial::Stage, 4),
            Change::Dial(Dial::Rate, 250),
            Change::Dial(Dial::Debounce, 21),
            Change::Dial(Dial::Sleep, NEVER),
            Change::Dial(Dial::LiftOff, 1),
            Change::Stages(vec![[150; 2], [800; 2], [1600; 2]]),
            Change::Stages(vec![[400, 500], [800; 2], [1600; 2]]),
            Change::Stages(vec![[400; 2]; 5]),
        ] {
            assert_eq!(mouse.tell(&change, 64), None, "{change:?}");
        }
        // A bit nobody knows: what goes with it isn't told.
        let mut odd = heard();
        odd[place::FLAGS] |= UNKNOWN;
        let odd = answer(&odd).unwrap();
        assert_eq!(odd.tell(&Change::Dial(Dial::Ripple, 1), 64), None);
        assert!(!odd.state(false).dials.contains_key(&Dial::Ripple));
    }

    #[test]
    fn an_answer_that_makes_no_sense_is_refused() {
        for (at, byte) in [(0, 0xb3), (1, 7), (place::COUNT, 6), (place::STAGE, 3)] {
            let mut odd = heard();
            odd[at] = byte;
            assert_eq!(answer(&odd), None);
        }
        assert_eq!(answer(&heard()[..20]), None);
    }
}
