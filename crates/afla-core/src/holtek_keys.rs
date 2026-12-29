//! Cosmic Byte's CB-GK-31 Artemis, made with a Holtek chip. Nobody has tried
//! one with this app yet.

use crate::aula_keys::{Knobs, level, levels, put};
use crate::keyboard::{Knob, Setting};

pub const VENDOR: u16 = 0x04d9;
pub const PRODUCT: u16 = 0xa1ce;
pub const USAGE: (u16, u16) = (0xff01, 1);
/// The number of the report, always 0, and its 8 bytes.
pub const LENGTH: usize = 9;

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    [("Cosmic Byte", "CB-GK-31 Artemis")].into_iter()
}

const SET_LIGHT: u8 = 0x08;
const GET_LIGHT: u8 = 0x88;
const BRIGHTEST: u32 = 60;

pub const EFFECTS: [&str; 12] = [
    "Static",
    "Breathing",
    "Marquee",
    "Reactive",
    "Starlight",
    "Laser",
    "Wave",
    "Neon",
    "Raindrop",
    "Ripple",
    "Wave 2",
    "Vortex",
];

/// The command and seven bytes: in an answer about the lights, effect,
/// brightness, speed, direction, color and two bytes more.
pub type Packet = [u8; LENGTH];

pub fn ask_light() -> Packet {
    [0, GET_LIGHT, 0, 0, 0, 0, 0, 0x55, 0xaa]
}

pub fn answers(sent: &Packet, heard: &Packet) -> bool {
    // The question given back says nothing.
    heard[1] == sent[1] && heard != sent
}

pub fn knobs(light: &Packet) -> Knobs {
    let mut knobs = Knobs::new();
    if light[1] != GET_LIGHT {
        return knobs;
    }
    let effect = u32::from(light[2]);
    if effect < EFFECTS.len() as u32 {
        let choices = (0..EFFECTS.len() as u32).collect();
        let now = effect;
        put(&mut knobs, Knob::Effect, Some(Setting { now, choices }));
    }
    put(&mut knobs, Knob::Brightness, levels(light[3], 0, BRIGHTEST));
    knobs
}

/// The lights as they were read, with one value changed.
pub fn tell(light: &Packet, knob: Knob, value: u32) -> Option<Packet> {
    if !knobs(light).get(&knob)?.takes(value) {
        return None;
    }
    let mut next = *light;
    next[1] = SET_LIGHT;
    match knob {
        Knob::Effect => next[2] = value as u8,
        Knob::Brightness => next[3] = level(value, BRIGHTEST)?,
        _ => return None,
    }
    Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT: Packet = [0, GET_LIGHT, 1, 30, 3, 1, 6, 7, 9];

    #[test]
    fn says_back_what_it_was_told() {
        let now = knobs(&LIGHT);
        assert_eq!(now.len(), 2);
        for (knob, setting) in &now {
            for value in &setting.choices {
                let mut sent = tell(&LIGHT, *knob, *value).unwrap();
                assert_eq!(sent[1], SET_LIGHT, "never the recovery command");
                assert_eq!(sent[4..], LIGHT[4..], "the rest as it was");
                sent[1] = GET_LIGHT;
                assert_eq!(knobs(&sent)[knob].now, *value, "{knob:?}");
            }
        }
        assert_eq!(tell(&LIGHT, Knob::Effect, 12), None);
        assert_eq!(tell(&LIGHT, Knob::Speed, 1), None);
    }

    #[test]
    fn answers_belong_to_their_question() {
        let sent = ask_light();
        assert!(answers(&sent, &LIGHT));
        assert!(!answers(&sent, &sent));
        assert!(!answers(&sent, &[0; LENGTH]));
    }
}
