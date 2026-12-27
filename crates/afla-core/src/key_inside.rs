//! What one maker's keyboards let change of themselves: how often they speak,
//! how long a key waits, how many keys count together and when they rest. The
//! maker publishes the firmware.

use crate::key_lights::{Report, echoed, report};

/// The makers of these keyboards, by their number.
pub const MAKERS: [u16; 2] = [0x3434, 0x362d];

const GROUP: u8 = 0xa7;
const WHAT: u8 = 0x01;
const WAIT: u8 = 0x05;
const REST: u8 = 0x0b;
const RATE: u8 = 0x0d;
const TOGETHER: u8 = 0x12;

/// The way of waiting that sends the press at once and then waits; and the one
/// that never waits.
const AT_ONCE: u8 = 4;
const NEVER: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Inside {
    /// How many times a second it speaks.
    Rate,
    /// Milliseconds a key waits before another press counts.
    Wait,
    /// Whether every key counts, however many are down.
    Together,
    /// Seconds without a key before the lights go off, and before it sleeps.
    Lights,
    Sleep,
}

impl Inside {
    pub const ALL: [Inside; 5] = [
        Inside::Rate,
        Inside::Wait,
        Inside::Together,
        Inside::Lights,
        Inside::Sleep,
    ];

    /// Its name in the list of original values.
    pub fn key(self) -> &'static str {
        match self {
            Inside::Rate => "rate",
            Inside::Wait => "wait",
            Inside::Together => "together",
            Inside::Lights => "lights",
            Inside::Sleep => "sleep",
        }
    }

    pub fn from_key(key: &str) -> Option<Inside> {
        Inside::ALL.into_iter().find(|one| one.key() == key)
    }

    /// Lights and sleep go in the same message.
    fn command(self) -> u8 {
        match self {
            Inside::Rate => RATE,
            Inside::Wait => WAIT,
            Inside::Together => TOGETHER,
            Inside::Lights | Inside::Sleep => REST,
        }
    }

    fn flag(self) -> u8 {
        match self {
            Inside::Rate => 1 << 5,
            Inside::Wait => 1 << 2,
            Inside::Together => 1 << 7,
            Inside::Lights | Inside::Sleep => 1 << 4,
        }
    }
}

pub fn ask_what() -> Report {
    report(&[GROUP, WHAT])
}

/// Which of these the keyboard has.
pub fn what(sent: &Report, heard: &[u8]) -> Option<Vec<Inside>> {
    let heard = echoed(sent, heard, 2)?;
    let has = |one: &Inside| heard[6] & one.flag() != 0;
    Some(Inside::ALL.into_iter().filter(has).collect())
}

pub fn ask(one: Inside) -> Report {
    report(&[GROUP, one.command()])
}

/// What it said of one of these: the value, and what the message that changes
/// it needs besides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub value: u32,
    other: u16,
}

impl Now {
    pub fn new(value: u32, other: u16) -> Self {
        Self { value, other }
    }
}

/// `None` when it is not the answer to `sent`; an error when it can't change.
pub fn now(one: Inside, sent: &Report, heard: &[u8]) -> Option<Result<Now, ()>> {
    let heard = echoed(sent, heard, 2)?;
    if heard[3] != 0 {
        return Some(Err(()));
    }
    let (lights, sleep) = (
        u16::from_le_bytes([heard[4], heard[5]]),
        u16::from_le_bytes([heard[6], heard[7]]),
    );
    Some(match one {
        Inside::Rate => match heard[4] {
            step @ 0..=6 => Ok(Now {
                value: 8000 >> step,
                other: heard[5].into(),
            }),
            _ => Err(()),
        },
        Inside::Wait => Ok(Now {
            value: if heard[5] == NEVER {
                0
            } else {
                heard[6].into()
            },
            other: heard[5].into(),
        }),
        // It says when it can't change, too.
        Inside::Together if heard[4] & 2 == 0 => Err(()),
        Inside::Together => Ok(Now {
            value: (heard[4] & 1).into(),
            other: 0,
        }),
        Inside::Lights => Ok(Now {
            value: lights.into(),
            other: sleep,
        }),
        Inside::Sleep => Ok(Now {
            value: sleep.into(),
            other: lights,
        }),
    })
}

/// The values it takes, the one it has among them.
pub fn values(one: Inside, now: Now) -> Vec<u32> {
    let mut all: Vec<u32> = match one {
        Inside::Rate => (0..=6)
            .rev()
            .filter(|step| now.other >> step & 1 == 1)
            .map(|step| 8000 >> step)
            .collect(),
        Inside::Wait => (0..=30).collect(),
        Inside::Together => vec![0, 1],
        Inside::Lights => vec![5, 10, 15, 30, 60, 120, 300, 600, 1200, 1800, 3600],
        Inside::Sleep => vec![60, 120, 300, 600, 900, 1200, 1800, 3600, 7200],
    };
    if let Err(place) = all.binary_search(&now.value) {
        all.insert(place, now.value);
    }
    all
}

pub fn tell(one: Inside, now: Now, to: u32) -> Report {
    // Asking and changing are one after the other.
    let command = one.command() + 1;
    let [low, high] = (to as u16).to_le_bytes();
    let [other_low, other_high] = now.other.to_le_bytes();
    match one {
        Inside::Rate => {
            let step = (0..=6).find(|step| 8000 >> step == to).unwrap_or(3);
            report(&[GROUP, command, step])
        }
        Inside::Wait => {
            let way = now.other as u8;
            let way = if way == NEVER { AT_ONCE } else { way };
            report(&[GROUP, command, way, to as u8])
        }
        Inside::Together => report(&[GROUP, command, to as u8]),
        Inside::Lights => report(&[GROUP, command, low, high, other_low, other_high]),
        Inside::Sleep => report(&[GROUP, command, other_low, other_high, low, high]),
    }
}

/// `None` when it is not the answer to `sent`; false when it said no.
pub fn done(sent: &Report, heard: &[u8]) -> Option<bool> {
    echoed(sent, heard, 2).map(|heard| heard[3] == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(one: Inside, bytes: &[u8]) -> Result<Now, ()> {
        let sent = ask(one);
        let mut heard = sent;
        heard[3..3 + bytes.len()].copy_from_slice(bytes);
        now(one, &sent, &heard).unwrap()
    }

    #[test]
    fn it_has_only_what_it_says() {
        let sent = ask_what();
        let mut heard = sent;
        heard[6] = 1 << 2 | 1 << 7;
        let all = what(&sent, &heard).unwrap();
        assert_eq!(all, [Inside::Wait, Inside::Together]);
        for one in Inside::ALL {
            assert_eq!(Inside::from_key(one.key()), Some(one));
        }
    }

    #[test]
    fn a_rate_is_one_of_those_it_can() {
        // 1000 times a second, of 8000, 4000 and 1000.
        let rate = said(Inside::Rate, &[0, 3, 0b1011]).unwrap();
        assert_eq!(rate.value, 1000);
        assert_eq!(values(Inside::Rate, rate), [1000, 4000, 8000]);
        assert_eq!(tell(Inside::Rate, rate, 8000)[..4], [0, 0xa7, 0x0e, 0]);
        assert_eq!(said(Inside::Rate, &[1]), Err(()));
        assert_eq!(said(Inside::Rate, &[0, 9]), Err(()));
    }

    #[test]
    fn a_wait_keeps_its_way() {
        let wait = said(Inside::Wait, &[0, 0, 5, 5]).unwrap();
        assert_eq!(wait.value, 5);
        assert_eq!(tell(Inside::Wait, wait, 8)[..5], [0, 0xa7, 6, 5, 8]);
        let never = said(Inside::Wait, &[0, 0, NEVER, 5]).unwrap();
        assert_eq!(never.value, 0);
        assert_eq!(tell(Inside::Wait, never, 3)[..5], [0, 0xa7, 6, AT_ONCE, 3]);
        let slow = said(Inside::Wait, &[0, 0, 4, 60]).unwrap();
        assert_eq!(values(Inside::Wait, slow).last(), Some(&60));
    }

    #[test]
    fn lights_and_sleep_leave_each_other_alone() {
        let bytes = [0, 30, 0, 0x58, 0x02];
        let lights = said(Inside::Lights, &bytes).unwrap();
        let sleep = said(Inside::Sleep, &bytes).unwrap();
        assert_eq!((lights.value, sleep.value), (30, 600));
        assert_eq!(tell(Inside::Lights, lights, 300)[3..7], [44, 1, 88, 2]);
        assert_eq!(tell(Inside::Sleep, sleep, 60)[3..7], [30, 0, 60, 0]);
        assert_eq!(said(Inside::Together, &[0, 1]), Err(()));
        assert_eq!(said(Inside::Together, &[0, 3]).unwrap().value, 1);
    }
}
