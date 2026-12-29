//! Arbiter Studio's magnetic keyboards. Nobody has tried one with this app yet.
//!
//! Of the travel of the keys only the depth is offered: what turns rapid
//! trigger on isn't known.

use crate::aula_keys::{Knobs, one_of, percent, put};
use crate::keyboard::{Knob, Setting};

pub const USAGE: u16 = 1;
/// The number of the report, always 0, and its 64 bytes.
pub const LENGTH: usize = 65;
const OTHER_VENDOR: u16 = 0x371c;

pub struct Model {
    pub vendor: u16,
    pub product: u16,
    pub page: u16,
    pub name: &'static str,
    /// Entries in its table of travel.
    keys: usize,
    /// The last entry of that table isn't a key.
    spare: bool,
}

const fn model(vendor: u16, product: u16, page: u16, name: &'static str, keys: usize) -> Model {
    let spare = keys == 82;
    Model {
        vendor,
        product,
        page,
        name,
        keys,
        spare,
    }
}

pub const MODELS: [Model; 9] = [
    model(0x1a81, 0x2072, 0xff01, "Polar 65", 68),
    model(0x1a81, 0x2072, 0xff02, "Polar 65", 68),
    model(0x1a81, 0x208e, 0xff02, "Polar 65", 68),
    model(0x1a81, 0x2077, 0xff01, "Nimbus 65", 68),
    model(OTHER_VENDOR, 0xa005, 0xff02, "Polar 65", 68),
    model(OTHER_VENDOR, 0xa006, 0xff01, "Polar 65", 69),
    model(OTHER_VENDOR, 0xa003, 0xff02, "Polar 65 PRO", 68),
    model(OTHER_VENDOR, 0xa009, 0xff02, "Polar 65+", 68),
    model(OTHER_VENDOR, 0xa001, 0xff02, "Polar 75 PRO", 82),
];

/// The one with this part.
pub fn find(vendor: u16, product: u16, page: u16) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|model| (model.vendor, model.product, model.page) == (vendor, product, page))
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| ("Arbiter", model.name))
}

const SET_TRAVEL: u8 = 0;
const GET_TRAVEL: u8 = 1;
const SET_LIGHT: u8 = 24;
const GET_LIGHT: u8 = 25;
/// Added to a command whose data is a part of a table.
const PART: u8 = 0x40;
/// Keys in a part of the table.
const PER_PART: usize = 29;
/// On, effect, brightness, speed, which color and seven colors.
const LIGHT: usize = 26;

/// Off is the lights turned off, the others are the effects.
pub const EFFECTS: [&str; 17] = [
    "Off",
    "Spectral Cycle",
    "Static",
    "Left and Right Surf",
    "Breath",
    "Snake",
    "Magnetic",
    "Rotate",
    "Middle Surf",
    "Colorful Fountain",
    "Laser",
    "Cross Surf",
    "Traffic",
    "Rippling",
    "Dance Macabre",
    "Random Fountain",
    "Love",
];

pub type Packet = [u8; LENGTH];

fn check(frame: &[u8]) -> u8 {
    let sum = frame.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    85u8.wrapping_sub(sum)
}

fn packet(command: u8, data: &[u8]) -> Packet {
    let mut packet = [0; LENGTH];
    packet[2] = command;
    packet[4] = data.len() as u8;
    for (slot, byte) in packet[5..LENGTH - 1].iter_mut().zip(data) {
        *slot = *byte;
    }
    packet[LENGTH - 1] = check(&packet[1..LENGTH - 1]);
    packet
}

pub fn ask_light() -> Packet {
    packet(GET_LIGHT, &[])
}

impl Model {
    fn parts(&self) -> usize {
        self.keys.div_ceil(PER_PART)
    }

    /// The number of a part and how many there are.
    fn header(&self, part: usize) -> u8 {
        (part | self.parts() << 4) as u8
    }

    pub fn ask_travel(&self) -> impl Iterator<Item = Packet> {
        (0..self.parts()).map(|part| packet(GET_TRAVEL | PART, &[self.header(part)]))
    }
}

/// The data of a good answer to this question.
pub fn answer<'a>(sent: &Packet, heard: &'a [u8]) -> Option<&'a [u8]> {
    let heard: &Packet = heard.try_into().ok()?;
    let [_, _, command, status, size, ..] = *heard;
    let size = usize::from(size);
    let ours = command & 0x3f == sent[2] & 0x3f && status == 0;
    let whole = size <= 59 && heard[LENGTH - 1] == check(&heard[1..LENGTH - 1]);
    let data = heard.get(5..5 + size)?;
    // A part of the table says which one it is.
    let part = sent[2] == GET_TRAVEL | PART && data.first() != Some(&sent[5]);
    (ours && whole && !part).then_some(data)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub light: Vec<u8>,
    /// The depth and the other travel of every key, in tenths of a millimeter.
    pub travel: Vec<[u8; 2]>,
}

/// The entries of the table in the data of one of its parts.
pub fn entries(data: &[u8]) -> Vec<[u8; 2]> {
    data.get(1..).unwrap_or_default().as_chunks().0.to_vec()
}

fn depth(model: &Model, travel: &[[u8; 2]]) -> Option<u32> {
    if travel.len() != model.keys {
        return None;
    }
    let keys = &travel[..model.keys - usize::from(model.spare)];
    let first = keys.first()?[0];
    keys.iter()
        .all(|key| key[0] == first)
        .then(|| u32::from(first) * 10)
}

pub fn knobs(model: &Model, memory: &Memory) -> Knobs {
    let mut knobs = Knobs::new();
    if memory.light.len() == LIGHT {
        let (on, effect, brightness) = (memory.light[0], memory.light[1], memory.light[2]);
        let now = if on == 0 { 0 } else { u32::from(effect) + 1 };
        if now < EFFECTS.len() as u32 {
            let choices = (0..EFFECTS.len() as u32).collect();
            put(&mut knobs, Knob::Effect, Some(Setting { now, choices }));
        }
        let now = percent(brightness.into(), 255);
        put(&mut knobs, Knob::Brightness, one_of(now, 0..=100));
    }
    let depths = (10..=380).step_by(10);
    let now = depth(model, &memory.travel);
    put(
        &mut knobs,
        Knob::Depth,
        now.and_then(|now| one_of(now, depths)),
    );
    knobs
}

pub fn tell(model: &Model, memory: &Memory, knob: Knob, value: u32) -> Option<Vec<Packet>> {
    if !knobs(model, memory).get(&knob)?.takes(value) {
        return None;
    }
    if knob == Knob::Depth {
        let mut travel = memory.travel.clone();
        let keys = model.keys - usize::from(model.spare);
        for key in travel.get_mut(..keys)? {
            key[0] = (value / 10) as u8;
        }
        let parts = travel.chunks(PER_PART).enumerate();
        return Some(
            parts
                .map(|(part, keys)| {
                    let mut data = vec![model.header(part)];
                    data.extend(keys.iter().flatten());
                    packet(SET_TRAVEL | PART, &data)
                })
                .collect(),
        );
    }
    let mut light = memory.light.clone();
    match knob {
        Knob::Effect if value == 0 => light[0] = 0,
        Knob::Effect => {
            light[0] = 1;
            light[1] = (value - 1) as u8;
        }
        Knob::Brightness => light[2] = ((value * 255 + 50) / 100) as u8,
        _ => return None,
    }
    Some(vec![packet(SET_LIGHT, &light)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(model: &Model) -> Memory {
        let mut light = vec![0; LIGHT];
        light[..5].copy_from_slice(&[1, 3, 128, 2, 1]);
        let mut travel = vec![[15, 3]; model.keys];
        if model.spare {
            travel[81] = [0, 0];
        }
        Memory { light, travel }
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for model in &MODELS {
            let memory = memory(model);
            let now = knobs(model, &memory);
            assert_eq!(now.len(), 3);
            for (knob, setting) in &now {
                for value in &setting.choices {
                    let sent = tell(model, &memory, *knob, *value).unwrap();
                    let mut after = memory.clone();
                    match sent[0][2] {
                        SET_LIGHT => {
                            after.light = sent[0][5..5 + LIGHT].to_vec();
                            assert_eq!(after.light[3..], memory.light[3..]);
                        }
                        command => {
                            assert_eq!(command, SET_TRAVEL | PART, "not a setting");
                            after.travel = sent
                                .iter()
                                .flat_map(|part| entries(&part[5..5 + usize::from(part[4])]))
                                .collect();
                            assert!(after.travel.iter().all(|key| key[1] != 2));
                            assert_eq!(after.travel.len(), model.keys);
                        }
                    }
                    assert_eq!(knobs(model, &after)[knob].now, *value, "{knob:?}");
                }
            }
            assert_eq!(tell(model, &memory, Knob::Depth, 390), None);
            assert_eq!(tell(model, &memory, Knob::Speed, 1), None);
        }
    }

    #[test]
    fn answers_belong_to_their_question() {
        let model = &MODELS[0];
        let sent = model.ask_travel().nth(1).unwrap();
        assert_eq!(sent[2..6], [0x41, 0, 1, 0x31]);
        assert_eq!(answer(&sent, &sent), Some(&[0x31][..]));
        assert_eq!(answer(&sent, &model.ask_travel().next().unwrap()), None);
        assert_eq!(answer(&sent, &sent[..30]), None);
        let mut broken = sent;
        broken[64] ^= 1;
        assert_eq!(answer(&sent, &broken), None);
    }

    #[test]
    fn parts_are_unique() {
        // The other part of the 65+ is known not to answer.
        assert!(find(OTHER_VENDOR, 0xa009, 0xff01).is_none());
        for (at, model) in MODELS.iter().enumerate() {
            let same = MODELS.iter().position(|other| {
                (other.vendor, other.product, other.page)
                    == (model.vendor, model.product, model.page)
            });
            assert_eq!(same, Some(at));
        }
    }
}
