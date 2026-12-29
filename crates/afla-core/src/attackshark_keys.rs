//! Attack Shark's keyboards and IROK's MG68. Nobody has tried one with this app
//! yet.
//!
//! They share their numbers and packets of 64 bytes: each says which one it
//! is.

use crate::aula_keys::{Knobs, level, levels, one_of, put};
use crate::keyboard::{Knob, Setting};

pub const VENDOR: u16 = 0x3151;
pub const USAGE: (u16, u16) = (0xffff, 2);
/// The number of the report, always 0, and its 64 bytes.
pub const LENGTH: usize = 65;
/// The K85 has one product number, the others share one.
pub const PRODUCTS: [u16; 2] = [0x4015, 0x502d];

/// The effects that can be told apart: number and name.
type Effects = &'static [(u8, &'static str)];

const K85_EFFECTS: Effects = &[
    (0, "Off"),
    (1, "Always On"),
    (2, "Breath"),
    (3, "Neon"),
    (4, "Wave"),
    (5, "Ripple"),
    (6, "Raindrop"),
    (7, "Snake"),
    (8, "Press Action"),
    (9, "Converge"),
    (10, "Sine Wave"),
    (11, "Kaleidoscope"),
    (12, "Line Wave"),
    (13, "User Picture"),
    (14, "Laser"),
    (15, "Circle Wave"),
    (16, "Dazzling"),
    (17, "Rain Down"),
    (18, "Meteor"),
    (19, "Press Action Off"),
    (20, "Music Follow 3"),
    (21, "Screen Color"),
    (22, "Music Follow 2"),
    (23, "Train"),
    (24, "Fireworks"),
    (66, "Custom"),
];
const MG68_EFFECTS: Effects = &[
    (0, "Off"),
    (1, "Static"),
    (2, "Breathing"),
    (3, "Neon"),
    (4, "Wave"),
    (5, "Key Ripple"),
    (6, "Starry Night"),
    (7, "Marquee"),
    (8, "Click Highlight"),
    (9, "Bloom"),
    (10, "Sine Wave"),
    (11, "Breathing Rhythm"),
    (12, "Hue Wave"),
    (14, "Instant Flash"),
    (15, "Spinning Windmill"),
    (16, "Rain Curtain"),
    (17, "Rain Walk"),
    (18, "Pixel Flow"),
    (19, "Snow Trace"),
    (23, "Horizontal Cycle"),
    (13, "Custom"),
];
/// The effects that need colors for every key: shown, never chosen.
const OWN_COLORS: [&str; 2] = ["Custom", "User Picture"];

/// What a keyboard can be told depends on its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Lights.
    K85,
    /// Lights and rate.
    Mg68,
    /// The depth of every key; the older firmware says nothing about it.
    Hall,
}

pub struct Model {
    pub maker: &'static str,
    pub name: &'static str,
    product: u16,
    /// The number it says it is.
    number: u16,
    pub kind: Kind,
}

const fn model(
    maker: &'static str,
    name: &'static str,
    product: u16,
    number: u16,
    kind: Kind,
) -> Model {
    Model {
        maker,
        name,
        product,
        number,
        kind,
    }
}

pub const MODELS: [Model; 4] = [
    model("Attack Shark", "K85", 0x4015, 1466, Kind::K85),
    model("Attack Shark", "R82 HE", 0x502d, 2844, Kind::Hall),
    model("Attack Shark", "X68 HE", 0x502d, 2902, Kind::Hall),
    model("IROK", "MG68", 0x502d, 2504, Kind::Mg68),
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| (model.maker, model.name))
}

impl Model {
    fn effects_of(&self) -> (Effects, u32) {
        match self.kind {
            Kind::K85 => (K85_EFFECTS, 5),
            Kind::Mg68 => (MG68_EFFECTS, 4),
            Kind::Hall => (&[], 0),
        }
    }

    pub fn effects(&self) -> Vec<&'static str> {
        self.effects_of().0.iter().map(|(_, name)| *name).collect()
    }
}

const INFO: u8 = 0x8f;
const RATE: u8 = 0x83;
const SET_RATE: u8 = 0x03;
const LIGHT: u8 = 0x87;
const SET_LIGHT: u8 = 0x07;
const DEPTHS: u8 = 0xe5;
const SET_DEPTHS: u8 = 0x65;
/// The place of a rate is its code.
const RATES: [u32; 7] = [8000, 4000, 2000, 1000, 500, 250, 125];
/// The places for keys, read 32 at a time and written 28 at a time.
pub const SLOTS: usize = 128;

pub type Packet = [u8; LENGTH];

/// The check goes in the eighth byte, or after the eight of the lights.
fn packet(data: &[u8], check: usize) -> Packet {
    let mut packet = [0; LENGTH];
    for (slot, byte) in packet[1..].iter_mut().zip(data) {
        *slot = *byte;
    }
    let sum = packet[1..=check]
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    packet[1 + check] = !sum;
    packet
}

pub fn ask_info() -> Packet {
    packet(&[INFO], 7)
}

pub fn ask_rate() -> Packet {
    packet(&[RATE], 7)
}

pub fn ask_light() -> Packet {
    packet(&[LIGHT], 7)
}

/// One of the four pages of depths.
pub fn ask_depths(page: u8) -> Packet {
    packet(&[DEPTHS, 0, 1, page], 7)
}

/// Whether this is the answer: the depths come with no name, only they must
/// not be the question given back.
pub fn answers(sent: &Packet, heard: &Packet) -> bool {
    match sent[1] {
        DEPTHS => heard[1..9] != sent[1..9],
        command => heard[1] == command,
    }
}

/// Which one the keyboard of this product says it is, and its firmware.
pub fn told_info(product: u16, heard: &Packet) -> Option<(&'static Model, u16)> {
    let number = u16::from_le_bytes([heard[2], heard[3]]);
    let model = MODELS
        .iter()
        .find(|model| (model.product, model.number) == (product, number))?;
    Some((model, u16::from_le_bytes([heard[8], heard[9]])))
}

/// How many counts make a millimeter for this firmware.
pub fn counts(model: &Model, version: u16) -> Option<u32> {
    match version {
        // No version said: known for one model only.
        0 => (model.number == 2844).then_some(200),
        1..0x0300 => None,
        0x0300..0x0500 => Some(100),
        _ => Some(200),
    }
}

/// What was read, as it came.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// The whole answers, empty when not asked.
    pub rate: Vec<u8>,
    pub light: Vec<u8>,
    /// Counts for every place; zero where there is no key.
    pub depths: Vec<u16>,
    pub counts: u32,
}

/// The depth all the keys have, if they have the same and it is a whole
/// number of hundredths.
fn depth(memory: &Memory) -> Option<u32> {
    let mut keys = memory.depths.iter().filter(|depth| **depth != 0);
    let first = *keys.next()?;
    let same = memory.depths.len() == SLOTS && keys.all(|other| *other == first);
    let hundredths = u32::from(first) * 100;
    (same && hundredths.checked_rem(memory.counts) == Some(0)).then(|| hundredths / memory.counts)
}

pub fn knobs(model: &Model, memory: &Memory) -> Knobs {
    let mut knobs = Knobs::new();
    let (effects, fastest) = model.effects_of();
    if let [_, RATE, _, code, ..] = memory.rate[..] {
        let rate = RATES.get(usize::from(code));
        let mut rates = RATES;
        rates.sort_unstable();
        put(
            &mut knobs,
            Knob::Rate,
            rate.and_then(|now| one_of(*now, rates)),
        );
    }
    if let [
        _,
        LIGHT,
        effect,
        delay,
        brightness,
        flags,
        red,
        green,
        blue,
        ..,
    ] = memory.light[..]
    {
        if let Some(at) = effects.iter().position(|(number, _)| *number == effect) {
            let choices = (effects.iter().zip(0..))
                .filter(|((_, name), _)| !OWN_COLORS.contains(name))
                .map(|(_, at)| at)
                .collect();
            let now = at as u32;
            put(&mut knobs, Knob::Effect, Some(Setting { now, choices }));
        }
        put(&mut knobs, Knob::Brightness, levels(brightness, 0, 4));
        // It is told how long to wait: the less, the faster.
        if let Some(speed) = fastest.checked_sub(delay.into()) {
            put(&mut knobs, Knob::Speed, levels(speed as u8, 0, fastest));
        }
        if flags & 0x0f != 8 {
            let now = u32::from_be_bytes([0, red, green, blue]);
            let choices = Vec::new();
            put(&mut knobs, Knob::Color, Some(Setting { now, choices }));
        }
    }
    if model.kind == Kind::Hall {
        let now = depth(memory);
        put(
            &mut knobs,
            Knob::Depth,
            now.and_then(|now| one_of(now, 10..=330)),
        );
    }
    knobs
}

/// The packets that write the change.
pub fn tell(model: &Model, memory: &Memory, knob: Knob, value: u32) -> Option<Vec<Packet>> {
    if !knobs(model, memory).get(&knob)?.takes(value) {
        return None;
    }
    let (effects, fastest) = model.effects_of();
    match knob {
        Knob::Rate => {
            let code = RATES.iter().position(|rate| *rate == value)?;
            Some(vec![packet(&[SET_RATE, 0, code as u8], 7)])
        }
        Knob::Depth => {
            let counts = u16::try_from(value * memory.counts / 100).ok()?;
            let next: Vec<u16> = (memory.depths.iter())
                .map(|depth| if *depth == 0 { 0 } else { counts })
                .collect();
            let pages = next.chunks(28).zip(0..);
            Some(
                pages
                    .map(|(values, page)| {
                        let last = u8::from(usize::from(page) == (SLOTS - 1) / 28);
                        let mut data = vec![SET_DEPTHS, 0, 1, page, last, 0, 0, 0];
                        data.extend(values.iter().flat_map(|value| value.to_le_bytes()));
                        packet(&data, 7)
                    })
                    .collect(),
            )
        }
        _ => {
            // The answer and the write have the same places.
            let mut data = [0; 8];
            data.copy_from_slice(memory.light.get(1..9)?);
            data[0] = SET_LIGHT;
            match knob {
                Knob::Effect => data[1] = effects.get(value as usize)?.0,
                Knob::Speed => {
                    data[2] = (fastest - u32::from(level(value, fastest)?)) as u8;
                }
                Knob::Brightness => data[3] = level(value, 4)?,
                Knob::Color => data[5..].copy_from_slice(&value.to_be_bytes()[1..]),
                _ => return None,
            }
            Some(vec![packet(&data, 8)])
        }
    }
}

#[cfg(test)]
#[path = "attackshark_keys_tests.rs"]
mod tests;
