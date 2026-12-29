//! Corsair's Scimitar RGB Elite on its cable. Nobody has tried one with this
//! app yet.
//!
//! Only the angle snapping is offered. The polling rate can't be told without
//! the mouse leaving the USB, the DPI in use is forgotten when it is
//! unplugged, the DPI steps are in files of the mouse, and the lift-off has no
//! known millimeters.

use crate::mouse::{Change, Dial, State};

/// A packet, the number of the report first: the mouse has none, so 0.
pub type Packet = [u8; 129];
pub const VENDOR: u16 = 0x1b1c;
pub const PRODUCT: u16 = 0x1be3;
pub const PAGE: u16 = 0xff42;
pub const NAME: &str = "Corsair Scimitar RGB Elite";
/// The mouse itself, not one behind a receiver.
const HERE: u8 = 0x08;
const SET: u8 = 1;
const GET: u8 = 2;
const ANGLE_SNAP: u8 = 7;

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("Corsair", "Scimitar RGB Elite"))
}

fn packet(bytes: &[u8]) -> Packet {
    let mut packet = [0; 129];
    for (to, byte) in packet[1..].iter_mut().zip(bytes) {
        *to = *byte;
    }
    packet
}

pub fn ask() -> Packet {
    packet(&[HERE, GET, ANGLE_SNAP])
}

/// What the answer says of the question whose command is `command`: the
/// value, or `Err` when the mouse refuses. `None` for another report.
fn heard_of(command: u8, heard: &[u8]) -> Option<Result<u16, ()>> {
    let [0, 0, said, status, low, high] = *heard.first_chunk()? else {
        return None;
    };
    (heard.len() == 129 && said == command).then(|| match status {
        0 => Ok(u16::from_le_bytes([low, high])),
        _ => Err(()),
    })
}

pub fn answer(heard: &[u8]) -> Option<Result<u16, ()>> {
    heard_of(GET, heard)
}

/// What the mouse says after it was told.
pub fn kept(heard: &[u8]) -> Option<Result<u16, ()>> {
    heard_of(SET, heard)
}

/// `None` for a value that is neither on nor off.
pub fn state(snap: u16) -> Option<State> {
    (snap < 2).then(|| State {
        name: NAME.into(),
        on_cable: true,
        dials: [(Dial::AngleSnap, snap)].into(),
        ..Default::default()
    })
}

pub fn tell(change: &Change) -> Option<Packet> {
    match change {
        Change::Dial(Dial::AngleSnap, on @ (0 | 1)) => {
            Some(packet(&[HERE, SET, ANGLE_SNAP, 0, *on as u8]))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        for on in [0, 1] {
            let change = Change::Dial(Dial::AngleSnap, on);
            let sent = tell(&change).unwrap();
            assert_eq!(sent[1..6], [HERE, SET, ANGLE_SNAP, 0, on as u8]);
            let mut heard = [0; 129];
            (heard[2], heard[4]) = (GET, sent[5]);
            let now = state(answer(&heard).unwrap().unwrap()).unwrap();
            assert_eq!(change.before(&now), Some(change));
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        for value in (0..=700).chain([NEVER]) {
            for packet in Dial::ALL
                .map(|dial| tell(&Change::Dial(dial, value)))
                .into_iter()
                .flatten()
            {
                assert_eq!(packet[1..4], [HERE, SET, ANGLE_SNAP]);
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        for change in [
            Change::Dial(Dial::AngleSnap, 2),
            Change::Dial(Dial::Rate, 1000),
            Change::Stages(vec![[800; 2]]),
        ] {
            assert_eq!(tell(&change), None);
        }
        assert_eq!(state(2), None);
    }

    #[test]
    fn answers_are_checked() {
        let mut heard = [0; 129];
        heard[2] = GET;
        assert_eq!(answer(&heard), Some(Ok(0)));
        assert_eq!(kept(&heard), None);
        assert_eq!(answer(&heard[..8]), None);
        assert_eq!(answer(&[]), None);
        heard[3] = 5;
        assert_eq!(answer(&heard), Some(Err(())));
    }
}
