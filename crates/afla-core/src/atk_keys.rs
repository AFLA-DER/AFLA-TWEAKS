//! ATK's magnetic keyboards and those made with them. Nobody has tried one with
//! this app yet.
//!
//! The rate isn't offered: a change of it restarts the keyboard.

use crate::aula_keys::{Knobs, one_of, put};
use crate::keyboard::{Knob, Setting};

#[path = "atk_keys_models.rs"]
mod models;
pub use models::MODELS;

pub const VENDOR: u16 = 0x373b;
pub const USAGE: (u16, u16) = (0xff60, 0x61);
/// The number of the report, always 0, and its 32 bytes.
pub const LENGTH: usize = 33;

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|(_, maker, name)| (*maker, *name))
}

pub fn find(product: u16) -> Option<(&'static str, &'static str)> {
    MODELS
        .iter()
        .find(|(one, ..)| *one == product)
        .map(|(_, maker, name)| (*maker, *name))
}

const GET: u8 = 0x02;
const SET: u8 = 0x03;
const SET_LIGHT: u8 = 0x07;
const GET_LIGHT: u8 = 0x08;
const CUSTOM: u8 = 0x96;
const FEATURE: u8 = 0x11;
const SLEEP: u8 = 0x26;
const LIGHT: u8 = 0x41;

pub type Packet = [u8; LENGTH];

fn packet(data: &[u8]) -> Packet {
    let mut packet = [0; LENGTH];
    for (slot, byte) in packet[1..].iter_mut().zip(data) {
        *slot = *byte;
    }
    packet
}

pub fn ask_feature() -> Packet {
    packet(&[GET, CUSTOM, FEATURE])
}

pub fn ask_sleep() -> Packet {
    packet(&[GET, CUSTOM, SLEEP])
}

pub fn ask_light() -> Packet {
    packet(&[GET_LIGHT, LIGHT])
}

/// Whether this is the answer to what was sent.
pub fn answer(sent: &Packet, heard: &[u8]) -> Option<Packet> {
    let heard: Packet = heard.try_into().ok()?;
    let length = match sent[1] {
        GET | SET => 3,
        _ => 2,
    };
    (heard[1..=length] == sent[1..=length]).then_some(heard)
}

/// The whole answers; empty for what it didn't say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// Lit area, keys swapped, Mac mode, Windows key off, rollover.
    pub feature: Vec<u8>,
    pub sleep: Vec<u8>,
    /// Effect, a zero, speed, color, brightness, whether every color.
    pub light: Vec<u8>,
}

pub fn knobs(memory: &Memory) -> Knobs {
    let mut knobs = Knobs::new();
    if let Some(lock) = memory.feature.get(7) {
        put(
            &mut knobs,
            Knob::NoWindowsKey,
            one_of((*lock).into(), [0, 1]),
        );
    }
    // In minutes, none being never.
    if let Some(minutes) = memory.sleep.get(4) {
        let now = u32::from(*minutes) * 60;
        let mut choices = vec![0, 60, 180, 300, 600, 900, 1800, now];
        choices.sort_unstable();
        choices.dedup();
        put(&mut knobs, Knob::Sleep, Some(Setting { now, choices }));
    }
    if let Some([_, _, _, red, green, blue, _, 0]) = memory.light.get(3..11) {
        let now = u32::from_be_bytes([0, *red, *green, *blue]);
        let choices = Vec::new();
        put(&mut knobs, Knob::Color, Some(Setting { now, choices }));
    }
    knobs
}

pub fn tell(memory: &Memory, knob: Knob, value: u32) -> Option<Packet> {
    if !knobs(memory).get(&knob)?.takes(value) {
        return None;
    }
    match knob {
        Knob::NoWindowsKey => {
            let mut data = [SET, CUSTOM, FEATURE, 0, 0, 0, 0, 0];
            data[3..].copy_from_slice(memory.feature.get(4..9)?);
            data[6] = value as u8;
            Some(packet(&data))
        }
        Knob::Sleep => {
            let minutes = u8::try_from(value / 60).ok()?;
            Some(packet(&[SET, CUSTOM, SLEEP, minutes]))
        }
        Knob::Color => {
            let mut data = [0; 10];
            data.copy_from_slice(memory.light.get(1..11)?);
            data[0] = SET_LIGHT;
            data[3] = 0;
            data[5..8].copy_from_slice(&value.to_be_bytes()[1..]);
            Some(packet(&data))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(data: &[u8]) -> Vec<u8> {
        packet(data).to_vec()
    }

    fn memory() -> Memory {
        Memory {
            feature: heard(&[GET, CUSTOM, FEATURE, 1, 0, 1, 0, 2, 3]),
            sleep: heard(&[GET, CUSTOM, SLEEP, 5]),
            light: heard(&[GET_LIGHT, LIGHT, 4, 0, 2, 9, 8, 7, 100, 0]),
        }
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        let memory = memory();
        let now = knobs(&memory);
        assert_eq!(now.len(), 3);
        for (knob, setting) in &now {
            let values = match setting.choices.is_empty() {
                true => vec![0, 0xff_ffff],
                false => setting.choices.clone(),
            };
            for value in values {
                let sent = tell(&memory, *knob, value).unwrap();
                let mut after = memory.clone();
                match sent[1..4] {
                    [SET, CUSTOM, FEATURE] => {
                        assert_eq!(sent[4..7], [1, 0, 1], "the rest as it was");
                        assert_eq!(sent[8], 2);
                        after.feature = heard(&sent[1..9]);
                        after.feature[1] = GET;
                    }
                    [SET, CUSTOM, SLEEP] => {
                        after.sleep = sent.to_vec();
                        after.sleep[1] = GET;
                    }
                    [SET_LIGHT, LIGHT, 4] => {
                        assert_eq!((sent[5], sent[9]), (2, 100), "speed and brightness");
                        after.light = sent.to_vec();
                        after.light[1] = GET_LIGHT;
                    }
                    _ => panic!("not a setting: {:?}", &sent[..4]),
                }
                assert_eq!(knobs(&after)[knob].now, value, "{knob:?}");
            }
        }
        assert_eq!(tell(&memory, Knob::Rate, 1000), None);
        assert_eq!(tell(&memory, Knob::Sleep, 61), None);
    }

    #[test]
    fn answers_belong_to_their_question() {
        let sent = ask_sleep();
        assert_eq!(answer(&sent, &sent), Some(sent));
        assert_eq!(answer(&sent, &ask_feature()), None);
        assert_eq!(answer(&sent, &sent[..20]), None);
    }

    #[test]
    fn products_are_unique() {
        let mut products: Vec<_> = MODELS.iter().map(|model| model.0).collect();
        products.sort_unstable();
        products.dedup();
        assert_eq!(products.len(), MODELS.len());
    }
}
