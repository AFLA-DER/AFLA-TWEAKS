//! The Hall-effect keyboards Redragon and Wraith build on the M484. Nobody has
//! tried one with this app yet.

use crate::aula_keys::{Knobs, level, levels, one_of, put};
use crate::keyboard::{Knob, Setting};

pub const VENDOR: u16 = 0x0416;
pub const PRODUCT: u16 = 0x7372;
pub const USAGE: (u16, u16) = (0xff1b, 0x91);
pub const LENGTH: usize = 64;

/// Only these firmware builds are written to: what each says of itself.
pub struct Model {
    pub maker: &'static str,
    pub name: &'static str,
    identity: &'static str,
    build: &'static str,
}

pub const MODELS: [Model; 2] = [
    Model {
        maker: "Redragon",
        name: "K721WRB",
        identity: "M484,22,KB,FR,7272USZAXNHJHERGB,V1_13_00",
        build: "Aug 19 2024,13:42:28",
    },
    Model {
        maker: "Wraith",
        name: "W75 V1",
        identity: "M484,22,KB,ML,GM081XHERGB,V1.13.12",
        build: "Apr  9 2025,14:22:32",
    },
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| (model.maker, model.name))
}

pub fn find(identity: &str, build: &str) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|model| (model.identity, model.build) == (identity, build))
}

const REPORT: u8 = 1;
const LIGHT: u8 = 0x07;
const MODES: u8 = 0x0a;
const IDENTITY: u8 = 0x0d;
const MAGNETIC: u8 = 0x21;
const RATE: u8 = 0x09;
const RATES: [u32; 4] = [1000, 2000, 4000, 8000];

pub type Packet = [u8; LENGTH];

fn packet(data: &[u8]) -> Packet {
    let mut packet = [0; LENGTH];
    packet[0] = REPORT;
    for (slot, byte) in packet[1..].iter_mut().zip(data) {
        *slot = *byte;
    }
    packet
}

pub fn ask_identity() -> Packet {
    packet(&[IDENTITY])
}

pub fn ask_modes() -> Packet {
    packet(&[MODES])
}

pub fn ask_light() -> Packet {
    packet(&[LIGHT, 1])
}

pub fn ask_rate() -> Packet {
    packet(&[MAGNETIC, 0, 0, 0, 1, RATE])
}

/// The page of an identity answer, 0 or 1, and its text.
pub fn identity(heard: &[u8]) -> Option<(u8, String)> {
    let [REPORT, IDENTITY, 0, 0, page @ (0 | 1), length, rest @ ..] = heard else {
        return None;
    };
    let body = rest.get(..usize::from(*length))?;
    let text = body.split(|byte| *byte == 0).next()?;
    Some((*page, String::from_utf8(text.to_vec()).ok()?))
}

/// The body of the answer to a question, after its length.
pub fn answer<'a>(sent: &Packet, heard: &'a [u8]) -> Option<&'a [u8]> {
    let [REPORT, command, 0, 0, 0, length, rest @ ..] = heard else {
        return None;
    };
    let body = rest.get(..usize::from(*length))?;
    // The magnetic commands share a number: the next one tells them apart.
    let same = *command == sent[1] && (sent[1] != MAGNETIC || body.first() == Some(&sent[6]));
    same.then_some(body)
}

/// What was read, as it came.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// Its effects, then a5 5a, the fastest speed and the brightest level.
    pub modes: Vec<u8>,
    /// Effect, brightness, speed, color, background, direction, whether
    /// every color, whether off.
    pub light: Vec<u8>,
    /// The number of the question and the thousands of times a second.
    pub rate: Vec<u8>,
}

/// The effects with a color of one's own.
const COLORED: [u8; 14] = [0, 1, 2, 3, 4, 6, 7, 8, 9, 11, 12, 14, 15, 16];

pub fn knobs(memory: &Memory) -> Knobs {
    let mut knobs = Knobs::new();
    let most = match memory.modes[..] {
        [.., 0xa5, 0x5a, _, most] if most > 0 => Some(u32::from(most)),
        _ => None,
    };
    if let [
        effect,
        brightness,
        _,
        red,
        green,
        blue,
        _,
        _,
        _,
        _,
        colors,
        _,
    ] = memory.light[..]
    {
        if let Some(most) = most {
            put(&mut knobs, Knob::Brightness, levels(brightness, 0, most));
        }
        if colors == 0 && COLORED.contains(&effect) {
            let now = u32::from_be_bytes([0, red, green, blue]);
            let choices = Vec::new();
            put(&mut knobs, Knob::Color, Some(Setting { now, choices }));
        }
    }
    if let [RATE, thousands] = memory.rate[..] {
        let rate = u32::from(thousands) * 1000;
        put(&mut knobs, Knob::Rate, one_of(rate, RATES));
    }
    knobs
}

/// Neither write is answered.
pub fn tell(memory: &Memory, knob: Knob, value: u32) -> Option<Packet> {
    if !knobs(memory).get(&knob)?.takes(value) {
        return None;
    }
    if knob == Knob::Rate {
        let thousands = (value / 1000) as u8;
        return Some(packet(&[MAGNETIC, 0, 0, 0, 0, RATE, 1, thousands]));
    }
    let mut light: [u8; 12] = memory.light[..].try_into().ok()?;
    // Two effects say 6 or 7 for the directions they are told as 0 and 1.
    if matches!(light[0], 4 | 15) && matches!(light[9], 6 | 7) {
        light[9] -= 6;
    }
    match knob {
        Knob::Brightness => {
            let most = u32::from(*memory.modes.last()?);
            light[1] = level(value, most)?;
        }
        Knob::Color => light[3..6].copy_from_slice(&value.to_be_bytes()[1..]),
        _ => return None,
    }
    let mut data = [0; 19];
    data[..5].copy_from_slice(&[LIGHT, 0, 0, 0, 0x0e]);
    data[5..17].copy_from_slice(&light);
    Some(packet(&data))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Memory {
        Memory {
            modes: vec![0, 1, 2, 4, 0xa5, 0x5a, 4, 4],
            light: vec![4, 2, 3, 1, 2, 3, 4, 5, 6, 6, 0, 0],
            rate: vec![RATE, 1],
        }
    }

    #[test]
    fn says_back_what_it_was_told() {
        let memory = memory();
        let knobs_now = knobs(&memory);
        assert_eq!(knobs_now.len(), 3);
        for (knob, setting) in &knobs_now {
            let values = match setting.choices.is_empty() {
                true => vec![0, 0xff_ffff],
                false => setting.choices.clone(),
            };
            for value in values {
                let sent = tell(&memory, *knob, value).unwrap();
                let mut after = memory.clone();
                if sent[1] == MAGNETIC {
                    assert_eq!(sent[1..8], [0x21, 0, 0, 0, 0, 9, 1], "only the rate");
                    after.rate = vec![RATE, sent[8]];
                } else {
                    assert_eq!(sent[1..6], [7, 0, 0, 0, 0x0e], "only the light");
                    assert_eq!(sent[15], 0, "the direction as it is told");
                    after.light = sent[6..18].to_vec();
                }
                assert_eq!(knobs(&after)[knob].now, value, "{knob:?}");
            }
        }
        assert_eq!(tell(&memory, Knob::Rate, 500), None);
        assert_eq!(tell(&memory, Knob::Effect, 1), None);
    }

    #[test]
    fn knows_the_two_builds() {
        let build = "Apr  9 2025,14:22:32";
        let mut heard = vec![REPORT, IDENTITY, 0, 0, 1, build.len() as u8];
        heard.extend(build.bytes());
        heard.resize(LENGTH, 0);
        assert_eq!(identity(&heard), Some((1, build.to_string())));
        assert_eq!(identity(&heard[..10]), None);
        assert_eq!(
            find(MODELS[1].identity, build).map(|m| m.name),
            Some("W75 V1")
        );
        assert!(find(MODELS[0].identity, build).is_none());
    }

    #[test]
    fn answers_belong_to_their_question() {
        let mut heard = [0; LENGTH];
        heard[..8].copy_from_slice(&[REPORT, MAGNETIC, 0, 0, 0, 2, RATE, 4]);
        assert_eq!(answer(&ask_rate(), &heard), Some(&[RATE, 4][..]));
        assert_eq!(answer(&ask_light(), &heard), None);
        assert_eq!(answer(&ask_rate(), &heard[..7]), None);
        heard[6] = 0x0a;
        assert_eq!(answer(&ask_rate(), &heard), None);
    }
}
