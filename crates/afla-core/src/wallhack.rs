//! WALLHACK's M-001. Nobody has tried one with this app yet.
//!
//! Left out on purpose: the DPI, which is kept with the color of its light, and
//! the wait of the buttons, whose unit is not known.

use std::collections::BTreeMap;

use crate::mouse::{Change, Dial, State};

/// A packet, the number of the report first.
pub type Packet = [u8; 64];
pub const VENDOR: u16 = 0x3879;
pub const PRODUCT: u16 = 0x1110;
pub const USAGE: (u16, u16) = (0xff1c, 0x92);
pub const NAME: &str = "WALLHACK M-001";

const READ: u8 = 0xa4;
const WRITE: u8 = 0xa5;

/// Where a value is, and each value with the byte that says it.
type Kept = (Dial, u8, &'static [(u16, u8)]);
const SWITCH: &[(u16, u8)] = &[(0, 0), (1, 1)];
pub const KEPT: [Kept; 5] = [
    (
        Dial::Rate,
        104,
        &[
            (125, 0),
            (250, 1),
            (500, 2),
            (1000, 3),
            (2000, 5),
            (4000, 9),
            (8000, 17),
        ],
    ),
    (Dial::LiftOff, 110, &[(7, 0), (10, 1), (20, 2)]),
    (Dial::AngleSnap, 111, SWITCH),
    (Dial::Ripple, 112, SWITCH),
    (Dial::MotionSync, 113, SWITCH),
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("WALLHACK", "M-001"))
}

fn packet(command: u8, at: u8, value: u8) -> Packet {
    let mut packet = [0; 64];
    packet[0] = 4;
    packet[3..6].copy_from_slice(&[command, 1, at]);
    packet[8] = value;
    packet
}

pub fn ask(at: u8) -> Packet {
    packet(READ, at, 0)
}

/// The byte that answers `ask(at)`.
pub fn answer(at: u8, heard: &[u8]) -> Option<u8> {
    let ours = heard.len() >= 9 && heard[0] == 4 && heard[3] == READ && heard[5..7] == [at, 0];
    ours.then(|| heard[8])
}

/// `bytes` in the order of `KEPT`. One the app doesn't know is not shown.
pub fn state(bytes: [Option<u8>; KEPT.len()]) -> State {
    let mut dials = BTreeMap::new();
    let mut choices = BTreeMap::new();
    for ((dial, _, values), byte) in KEPT.into_iter().zip(bytes) {
        if let Some((value, _)) = values.iter().find(|(_, one)| Some(*one) == byte) {
            dials.insert(dial, *value);
            choices.insert(dial, values.iter().map(|(value, _)| *value).collect());
        }
    }
    State {
        name: NAME.into(),
        on_cable: true,
        dials,
        choices,
        ..Default::default()
    }
}

pub fn tell(change: &Change) -> Option<Packet> {
    let Change::Dial(dial, wanted) = change else {
        return None;
    };
    let (_, at, values) = KEPT.iter().find(|(one, ..)| one == dial)?;
    let (_, byte) = values.iter().find(|(value, _)| value == wanted)?;
    Some(packet(WRITE, *at, *byte))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    #[test]
    fn it_says_back_what_it_was_told() {
        let before = [Some(3), Some(1), Some(0), Some(1), Some(0)];
        assert_eq!(state(before).dials.len(), KEPT.len());
        for (row, (dial, at, values)) in KEPT.into_iter().enumerate() {
            for (value, _) in values {
                let change = Change::Dial(dial, *value);
                let told = tell(&change).unwrap();
                assert_eq!(told[..8], [4, 0, 0, WRITE, 1, at, 0, 0]);
                let mut after = before;
                after[row] = Some(told[8]);
                assert_eq!(change.before(&state(after)), Some(change));
            }
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let values = (0..=300).chain([1000, 1500, 8000, NEVER]);
        for change in values.flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value))) {
            if let Some(told) = tell(&change) {
                assert_eq!(told[3], WRITE);
                assert!(KEPT.iter().any(|(_, at, _)| *at == told[5]));
            }
        }
        assert_eq!(tell(&Change::Dial(Dial::Rate, 1500)), None);
        assert_eq!(tell(&Change::Stages(vec![[800; 2]])), None);
    }

    #[test]
    fn an_answer_belongs_to_its_own_place() {
        let mut heard = ask(110);
        heard[8] = 2;
        assert_eq!(answer(110, &heard), Some(2));
        assert_eq!(answer(111, &heard), None);
        assert_eq!(answer(110, &heard[..8]), None);
        heard[3] = WRITE;
        assert_eq!(answer(110, &heard), None);
    }
}
