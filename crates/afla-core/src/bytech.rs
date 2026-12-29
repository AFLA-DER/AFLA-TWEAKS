//! The IPI Float 88, on Bytech's firmware, on its cable or its receiver. Nobody
//! has tried one with this app yet.
//!
//! Left out on purpose: the DPI, whose answers can't be told from one another
//! and of which only the step in use can be written.

use std::collections::BTreeMap;

use crate::mouse::{Answer, Battery, Change, Dial, State};

pub const VENDOR: u16 = 0x372e;
pub const RECEIVER: u16 = 0x1014;
pub const CABLE: u16 = 0x1015;
/// The part of the mouse that takes these packets.
pub const USAGE: (u16, u16) = (0xff00, 1);
/// Every packet and every answer, the number of the report first.
pub const FRAME: usize = 64;
pub type Frame = [u8; FRAME];

const REPORT: u8 = 3;
/// Each rate has the place it takes here as its number.
const RATES: [u16; 7] = [1000, 500, 250, 125, 8000, 4000, 2000];
const WAITS: [u16; 7] = [60, 120, 180, 300, 600, 900, 1800];
const MOST_DEBOUNCE: u16 = 60;
/// The bits of the switches.
const SWITCHES: [(Dial, u8); 3] = [
    (Dial::AngleSnap, 0x01),
    (Dial::Ripple, 0x10),
    (Dial::MotionSync, 0x20),
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    [("IPI", "Float 88")].into_iter()
}

pub fn is_known(vendor: u16, product: u16) -> bool {
    vendor == VENDOR && [RECEIVER, CABLE].contains(&product)
}

fn packet(rest: &[u8]) -> Frame {
    let mut frame = [0; FRAME];
    frame[0] = REPORT;
    frame[2] = 0x50;
    frame[3..3 + rest.len()].copy_from_slice(rest);
    frame[1] = frame[2..]
        .iter()
        .fold(0, |sum, byte| sum.wrapping_add(*byte));
    frame
}

pub fn ask_settings() -> Frame {
    packet(&[0, 10, 79, 64])
}

pub fn ask_battery() -> Frame {
    packet(&[0, 2, 79, 129])
}

/// An answer repeats a byte of its question; the question itself given back is
/// not one.
pub fn answer(asked: &Frame, heard: &Frame) -> Answer {
    if heard[0] == REPORT && heard[4] == asked[4] && heard != asked {
        Answer::Yes
    } else {
        Answer::Other
    }
}

pub fn told_battery(reply: &Frame) -> Option<Battery> {
    let percent = match reply[6] {
        0xe4 => 100,
        percent @ 0..=100 => percent,
        _ => return None,
    };
    Some(Battery {
        percent,
        charging: false,
    })
}

/// What the mouse says of its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    rates: u8,
    lift: u8,
    debounce: u8,
    flags: u8,
    wait: u8,
}

impl Settings {
    /// `None` when the lift-off, which is 1 or 2, is neither.
    pub fn told(reply: &Frame) -> Option<Self> {
        let [rates, _, lift, debounce, flags, _, _, wait] = *reply[7..].first_chunk()?;
        matches!(lift, 1 | 2).then_some(Settings {
            rates,
            lift,
            debounce,
            flags,
            wait,
        })
    }

    pub fn state(&self, on_cable: bool, battery: Option<Battery>) -> State {
        let code = if on_cable {
            (self.rates >> 4) & 7
        } else {
            self.rates & 7
        };
        let mut dials = BTreeMap::from([(Dial::LiftOff, u16::from(self.lift) * 10)]);
        if let Some(hz) = RATES.get(usize::from(code)) {
            dials.insert(Dial::Rate, *hz);
        }
        if u16::from(self.debounce) <= MOST_DEBOUNCE {
            dials.insert(Dial::Debounce, self.debounce.into());
        }
        for (dial, bit) in SWITCHES {
            dials.insert(dial, u16::from(self.flags & bit != 0));
        }
        if self.wait > 0 {
            dials.insert(Dial::Sleep, u16::from(self.wait) * 30);
        }
        let mut rates = RATES.to_vec();
        rates.sort_unstable();
        State {
            name: "IPI Float 88".into(),
            on_cable,
            battery,
            profile: 1,
            dials,
            choices: [
                (Dial::Rate, rates),
                (Dial::LiftOff, vec![10, 20]),
                (Dial::Debounce, (0..=MOST_DEBOUNCE).collect()),
                (Dial::Sleep, WAITS.to_vec()),
            ]
            .into(),
            ..Default::default()
        }
    }

    /// The packet of a change, the other values as they were.
    pub fn tell(&self, change: &Change, on_cable: bool) -> Option<Frame> {
        let Change::Dial(dial, value) = *change else {
            return None;
        };
        let sensor = |lift, debounce, flags| Some(packet(&[3, 50, 53, 3, lift, debounce, flags]));
        match dial {
            Dial::Rate => {
                let code = RATES.iter().position(|hz| *hz == value)? as u8;
                // The cable's rate is in one half and the receiver's in the
                // other; above 1000 only the receiver speaks.
                let rates = if on_cable {
                    if value > 1000 {
                        return None;
                    }
                    (code << 4) | (self.rates & 0x0f)
                } else {
                    (self.rates & 0xf0) | code
                };
                Some(packet(&[1, 49, 53, 1, rates]))
            }
            Dial::Sleep if WAITS.contains(&value) => {
                Some(packet(&[1, 49, 53, 8, (value / 30) as u8]))
            }
            Dial::LiftOff => {
                let lift = match value {
                    10 => 1,
                    20 => 2,
                    _ => return None,
                };
                sensor(lift, self.debounce, self.flags)
            }
            Dial::Debounce if value <= MOST_DEBOUNCE => sensor(self.lift, value as u8, self.flags),
            _ => {
                let (_, bit) = SWITCHES.iter().find(|(one, _)| *one == dial)?;
                let flags = match value {
                    0 => self.flags & !bit,
                    1 => self.flags | bit,
                    _ => return None,
                };
                sensor(self.lift, self.debounce, flags)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Settings = Settings {
        rates: 0,
        lift: 1,
        debounce: 2,
        flags: 0xc2,
        wait: 2,
    };

    fn tell(mouse: &mut Settings, change: &Change, on_cable: bool) -> Option<()> {
        let sent = mouse.tell(change, on_cable)?;
        // Only the three writes of settings.
        assert_eq!((sent[0], sent[2], sent[5]), (REPORT, 0x50, 53));
        assert!(matches!(
            (sent[3], sent[4], sent[6]),
            (1, 49, 1 | 8) | (3, 50, 3)
        ));
        match sent[6] {
            1 => mouse.rates = sent[7],
            8 => mouse.wait = sent[7],
            _ => [mouse.lift, mouse.debounce, mouse.flags] = [sent[7], sent[8], sent[9]],
        }
        Some(())
    }

    #[test]
    fn it_says_back_what_it_was_told() {
        for on_cable in [true, false] {
            let mut mouse = START;
            let state = mouse.state(on_cable, None);
            for dial in Dial::ALL {
                let switch = SWITCHES.iter().any(|(one, _)| *one == dial);
                let values = match state.choices.get(&dial) {
                    Some(all) => all.clone(),
                    None if switch => vec![1, 0],
                    None => continue,
                };
                for value in values {
                    if on_cable && dial == Dial::Rate && value > 1000 {
                        assert_eq!(tell(&mut mouse, &Change::Dial(dial, value), true), None);
                        continue;
                    }
                    tell(&mut mouse, &Change::Dial(dial, value), on_cable).unwrap();
                    assert_eq!(mouse.state(on_cable, None).dials[&dial], value);
                }
            }
            // What isn't offered stays.
            assert_eq!(mouse.flags & 0xc2, 0xc2);
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        for change in [
            Change::Dial(Dial::Rate, 333),
            Change::Dial(Dial::Debounce, 61),
            Change::Dial(Dial::Sleep, 30),
            Change::Dial(Dial::LiftOff, 7),
            Change::Dial(Dial::Ripple, 2),
            Change::Dial(Dial::Stage, 1),
            Change::Stages(vec![[800; 2]]),
        ] {
            assert_eq!(START.tell(&change, false), None, "{change:?}");
        }
    }

    #[test]
    fn an_answer_belongs_to_its_own_packet() {
        let asked = ask_settings();
        assert_eq!(answer(&asked, &asked), Answer::Other);
        let mut reply = asked;
        reply[7..15].copy_from_slice(&[0, 0x12, 1, 2, 0x20, 0, 0, 2]);
        assert_eq!(answer(&asked, &reply), Answer::Yes);
        assert_eq!(answer(&ask_battery(), &reply), Answer::Other);
        let state = Settings::told(&reply).unwrap().state(true, None);
        assert_eq!(state.dials[&Dial::Rate], 1000);
        assert_eq!(state.dials[&Dial::MotionSync], 1);
        assert_eq!(state.dials[&Dial::Sleep], 60);
        assert_eq!(Settings::told(&asked), None);
    }

    #[test]
    fn no_number_is_another_familys() {
        for product in [CABLE, RECEIVER] {
            assert!(crate::xvi::find(VENDOR, product).is_none());
            assert!(crate::compx::find(VENDOR, product).is_none());
        }
    }
}
