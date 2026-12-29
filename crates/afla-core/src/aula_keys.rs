//! AULA's keyboards. Nobody has tried one with this app yet.
//!
//! They speak in four ways: the HERO 68 XS, the F75 on its cable, the F99 Pro
//! on its receiver and the MINI60HE MAX.

use std::collections::BTreeMap;

use crate::keyboard::{Knob, Setting};

pub type Knobs = BTreeMap<Knob, Setting>;

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    ["HERO 68 XS", "F75", "F99 Pro", "MINI60HE MAX"]
        .into_iter()
        .map(|model| ("AULA", model))
}

/// Level `level` of `most`, as a percentage.
pub fn percent(level: u32, most: u32) -> u32 {
    (level * 100 + most / 2) / most
}

/// The level that is this percentage.
pub fn level(value: u32, most: u32) -> Option<u8> {
    (0..=most)
        .find(|level| percent(*level, most) == value)
        .and_then(|level| level.try_into().ok())
}

/// A level from `low` to `most`, as a setting in percentages.
pub fn levels(now: u8, low: u32, most: u32) -> Option<Setting> {
    let now = u32::from(now);
    (low..=most).contains(&now).then(|| Setting {
        now: percent(now, most),
        choices: (low..=most).map(|level| percent(level, most)).collect(),
    })
}

/// A value among these; nothing when what was read isn't one of them.
pub fn one_of(now: u32, choices: impl IntoIterator<Item = u32>) -> Option<Setting> {
    let choices: Vec<u32> = choices.into_iter().collect();
    choices.contains(&now).then_some(Setting { now, choices })
}

pub fn put(knobs: &mut Knobs, knob: Knob, setting: Option<Setting>) {
    if let Some(setting) = setting {
        knobs.insert(knob, setting);
    }
}

fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, byte| sum.wrapping_add(*byte))
}

const HERO_EFFECTS: [&str; 20] = [
    "Off",
    "Static",
    "Breathing",
    "Rainbow",
    "Trigger",
    "Raindrop",
    "Rainbow Wheel",
    "Ripple",
    "Stars",
    "Snow",
    "Flow",
    "Wave",
    "Shadow",
    "Sine Wave",
    "Left-Right Scan",
    "Windmill",
    "Waterfall",
    "Blossom",
    "Vortex",
    "Custom",
];

/// The HERO 68 XS, on its cable.
pub mod hero {
    use super::*;

    pub const VENDOR: u16 = 0x372e;
    pub const PRODUCT: u16 = 0x103e;
    pub const USAGE: (u16, u16) = (0xff60, 0x61);
    pub const LENGTH: usize = 64;
    pub const EFFECTS: [&str; 20] = HERO_EFFECTS;
    pub const MODEL: [u8; 6] = [0x12, 0, 0, 0, 0, 0x10];

    const REPORT: u8 = 9;
    const INFO: u8 = 0x82;
    const READ: u8 = 0x84;
    const WRITE: u8 = 0x04;
    const LIGHT: u8 = 0x01;
    const WIN_LOCK: u8 = 0x15;
    const RATE: u8 = 0x17;
    /// The place of a rate is its code.
    const RATES: [u32; 7] = [1000, 500, 250, 125, 8000, 4000, 2000];

    pub type Packet = [u8; LENGTH];

    fn packet(command: u8, param: u8, data: &[u8]) -> Packet {
        let mut packet = [0; LENGTH];
        packet[..7].copy_from_slice(&[REPORT, command, param, 0, 1, 0, data.len() as u8]);
        for (slot, byte) in packet[7..63].iter_mut().zip(data) {
            *slot = *byte;
        }
        packet[63] = !sum(&packet[..63]);
        packet
    }

    pub fn ask_model() -> Packet {
        packet(INFO, 1, &[0; 6])
    }

    fn ask(param: u8) -> Packet {
        packet(READ, param, &[])
    }

    /// The data of the answer to this packet.
    pub fn answer<'a>(sent: &Packet, heard: &'a [u8]) -> Option<&'a [u8]> {
        let heard: &Packet = heard.try_into().ok()?;
        let ours = heard[0] == REPORT
            && heard[1..3] == sent[1..3]
            && heard[4..6] == sent[4..6]
            && heard[63] == !sum(&heard[..63]);
        let length = usize::from(heard[6]).min(56);
        ours.then(|| &heard[7..7 + length])
    }

    /// What was read, as it came.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Memory {
        /// Mode, whether every color, red, green, blue, brightness, speed and
        /// at times a direction.
        pub light: Vec<u8>,
        pub rate: Vec<u8>,
        pub win_lock: Vec<u8>,
    }

    pub fn asks() -> [Packet; 3] {
        [ask(LIGHT), ask(RATE), ask(WIN_LOCK)]
    }

    pub fn knobs(memory: &Memory) -> Knobs {
        let mut knobs = Knobs::new();
        if let [mode, colorful, red, green, blue, brightness, _, ..] = memory.light[..] {
            let all = 0..EFFECTS.len() as u32 - 1;
            let mode = u32::from(mode);
            if mode < EFFECTS.len() as u32 {
                let choices = all.collect();
                put(
                    &mut knobs,
                    Knob::Effect,
                    Some(Setting { now: mode, choices }),
                );
            }
            put(&mut knobs, Knob::Brightness, levels(brightness, 0, 20));
            if colorful == 0 {
                let now = u32::from_be_bytes([0, red, green, blue]);
                let choices = Vec::new();
                put(&mut knobs, Knob::Color, Some(Setting { now, choices }));
            }
        }
        let rate = memory
            .rate
            .first()
            .and_then(|code| RATES.get(usize::from(*code)));
        let mut rates = RATES;
        rates.sort_unstable();
        put(
            &mut knobs,
            Knob::Rate,
            rate.and_then(|now| one_of(*now, rates)),
        );
        if let Some(lock) = memory.win_lock.first() {
            let lock = u32::from(*lock != 0);
            put(&mut knobs, Knob::NoWindowsKey, one_of(lock, [0, 1]));
        }
        knobs
    }

    /// `None` for what it doesn't have or can't take.
    pub fn tell(memory: &Memory, knob: Knob, value: u32) -> Option<Packet> {
        if !knobs(memory).get(&knob)?.takes(value) {
            return None;
        }
        let mut light = memory.light.clone();
        match knob {
            Knob::Rate => {
                let code = RATES.iter().position(|rate| *rate == value)?;
                return Some(packet(WRITE, RATE, &[code as u8]));
            }
            Knob::NoWindowsKey => return Some(packet(WRITE, WIN_LOCK, &[value as u8])),
            Knob::Effect => *light.get_mut(0)? = value.try_into().ok()?,
            Knob::Brightness => *light.get_mut(5)? = level(value, 20)?,
            Knob::Color => light
                .get_mut(2..5)?
                .copy_from_slice(&value.to_be_bytes()[1..]),
            _ => return None,
        }
        Some(packet(WRITE, LIGHT, &light))
    }
}

/// The F75 on its cable: whole pages in feature reports.
pub mod f75 {
    use super::*;

    pub const VENDOR: u16 = 0x258a;
    pub const PRODUCT: u16 = 0x010c;
    pub const USAGE: (u16, u16) = (0xff00, 1);
    pub const LENGTH: usize = 520;
    /// Other keyboards share its numbers: only this answer is an F75.
    pub const IDENTITY: [u8; 6] = [3, 0, 0, 0, 0, 0xcd];

    const REPORT: u8 = 6;
    const INFO: u8 = 0x82;
    const READ_LIGHT: u8 = 0x84;
    const WRITE_LIGHT: u8 = 0x04;
    const PAGE: usize = 128;

    pub const EFFECTS: [&str; 17] = [
        "Off",
        "Static",
        "Breathing",
        "Spectrum",
        "Ripple Row",
        "Raindrops",
        "Wave",
        "Ripple",
        "Twinkle",
        "Snake",
        "Stream",
        "Reactive",
        "Center Wave",
        "Rainbow Wheel",
        "Waterfall",
        "Center Flash",
        "Custom",
    ];
    /// The number of each effect above.
    const NUMBERS: [u8; 17] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 15, 16, 17, 32];

    pub type Packet = [u8; LENGTH];

    fn packet(command: u8, param: u8, length: usize, data: &[u8]) -> Packet {
        let mut packet = [0; LENGTH];
        let [low, high] = (length as u16).to_le_bytes();
        packet[..8].copy_from_slice(&[REPORT, command, param, 0, 1, 0, low, high]);
        for (slot, byte) in packet[8..].iter_mut().zip(data) {
            *slot = *byte;
        }
        packet
    }

    pub fn ask_identity() -> Packet {
        packet(INFO, 1, IDENTITY.len(), &[])
    }

    pub fn ask_light() -> Packet {
        packet(READ_LIGHT, 0, PAGE, &[])
    }

    /// The page in the answer to this packet.
    pub fn answer<'a>(sent: &Packet, heard: &'a [u8]) -> Option<&'a [u8]> {
        if heard.get(..8)? != &sent[..8] {
            return None;
        }
        let length = usize::from(u16::from_le_bytes([sent[6], sent[7]]));
        heard.get(8..8 + length)
    }

    pub fn is_page(page: &[u8]) -> bool {
        page.len() == PAGE && page[126..] == [0x5a, 0xa5]
    }

    /// Where the brightness of the effect in use is: off has none.
    fn slot(effect: u8) -> Option<usize> {
        (1..=34)
            .contains(&effect)
            .then(|| 56 + 2 * usize::from(effect))
    }

    pub fn knobs(page: &[u8]) -> Knobs {
        let mut knobs = Knobs::new();
        if !is_page(page) {
            return knobs;
        }
        if let Some(at) = NUMBERS.iter().position(|number| *number == page[10]) {
            // The last one needs colors for every key: it is only shown.
            let choices = (0..EFFECTS.len() as u32 - 1).collect();
            let now = at as u32;
            put(&mut knobs, Knob::Effect, Some(Setting { now, choices }));
        }
        if let Some(at) = slot(page[10]) {
            put(&mut knobs, Knob::Brightness, levels(page[at], 0, 9));
        }
        put(
            &mut knobs,
            Knob::NoWindowsKey,
            one_of(u32::from(page[15] != 0), [0, 1]),
        );
        let sleep = u32::from(page[24]) * 30;
        put(
            &mut knobs,
            Knob::Sleep,
            one_of(sleep, (2..=40).map(|half| half * 30)),
        );
        knobs
    }

    /// The whole page with one value changed.
    pub fn tell(page: &[u8], knob: Knob, value: u32) -> Option<Packet> {
        if !knobs(page).get(&knob)?.takes(value) {
            return None;
        }
        let mut next = page.to_vec();
        match knob {
            Knob::Effect => next[10] = *NUMBERS.get(value as usize)?,
            Knob::Brightness => next[slot(page[10])?] = level(value, 9)?,
            Knob::NoWindowsKey => next[15] = value as u8,
            Knob::Sleep => next[24] = (value / 30) as u8,
            _ => return None,
        }
        Some(packet(WRITE_LIGHT, 0, PAGE, &next))
    }
}

/// The F99 Pro on its receiver: a page in small pieces.
pub mod f99 {
    use super::*;

    pub const VENDOR: u16 = 0x3554;
    pub const PRODUCT: u16 = 0xfa09;
    pub const USAGE: (u16, u16) = (0xff02, 2);
    pub const LENGTH: usize = 20;
    pub const EFFECTS: [&str; 20] = HERO_EFFECTS;
    /// The sixth byte of the identity: the receiver serves other keyboards too.
    pub const MODEL: u8 = 0x58;

    const REPORT: u8 = 0x13;
    const IDENTITY: u8 = 0x05;
    const READ_LIGHT: u8 = 0x44;
    const WRITE_LIGHT: u8 = 0x04;
    pub const PAGE: usize = 128;
    const PIECE: usize = 14;
    const CUSTOM: u8 = 19;

    pub type Frame = [u8; LENGTH];

    fn frame(command: u8, total: u8, index: u8, sub: u8, data: &[u8]) -> Frame {
        let mut frame = [0; LENGTH];
        let length = data.len().min(PIECE);
        frame[..5].copy_from_slice(&[REPORT, command, total, index, sub << 4 | length as u8]);
        frame[5..5 + length].copy_from_slice(&data[..length]);
        frame[19] = sum(&frame[..19]);
        frame
    }

    pub fn ask_identity() -> Frame {
        frame(IDENTITY, 1, 0, 0, &[])
    }

    pub fn ask_light() -> Frame {
        frame(READ_LIGHT, 1, 0, 0, &[])
    }

    /// One piece of an answer.
    #[derive(Debug, PartialEq, Eq)]
    pub struct Piece {
        pub total: u8,
        pub index: u8,
        pub data: Vec<u8>,
    }

    /// A piece of the answer to this question.
    pub fn piece(sent: &Frame, heard: &[u8]) -> Option<Piece> {
        let heard: &Frame = heard.try_into().ok()?;
        let [report, command, total, index, meta, ..] = *heard;
        let length = usize::from(meta & 0x0f);
        let ours = report == REPORT && command == sent[1] && meta >> 4 == 0;
        let whole = heard[19] == sum(&heard[..19]) && length <= PIECE && index < total;
        (ours && whole).then(|| Piece {
            total,
            index,
            data: heard[5..5 + length].to_vec(),
        })
    }

    pub fn is_page(page: &[u8]) -> bool {
        page.len() == PAGE && page[126..] == [0x5a, 0xa5]
    }

    /// Where the brightness of the effect in use is: off has none.
    fn brightness(effect: u8) -> Option<usize> {
        match effect {
            0 => None,
            CUSTOM => Some(0x75),
            effect if effect < CUSTOM => Some(0x3a + 2 * usize::from(effect - 1)),
            _ => None,
        }
    }

    pub fn knobs(page: &[u8]) -> Knobs {
        let mut knobs = Knobs::new();
        if !is_page(page) {
            return knobs;
        }
        let effect = page[0x0a];
        if effect <= CUSTOM {
            let choices = (0..u32::from(CUSTOM)).collect();
            let now = effect.into();
            put(&mut knobs, Knob::Effect, Some(Setting { now, choices }));
        }
        if let Some(at) = brightness(effect) {
            put(&mut knobs, Knob::Brightness, levels(page[at], 0, 9));
        }
        knobs
    }

    /// The frames of the whole page with one value changed.
    pub fn tell(page: &[u8], knob: Knob, value: u32) -> Option<Vec<Frame>> {
        if !knobs(page).get(&knob)?.takes(value) {
            return None;
        }
        let mut next = page.to_vec();
        match knob {
            Knob::Effect => {
                next[0x0a] = value.try_into().ok()?;
                next[0x09] = 0;
            }
            Knob::Brightness => next[brightness(page[0x0a])?] = level(value, 9)?,
            _ => return None,
        }
        let total = PAGE.div_ceil(PIECE) as u8;
        let pieces = next.chunks(PIECE).zip(0..);
        Some(
            pieces
                .map(|(data, index)| frame(WRITE_LIGHT, total, index, 1, data))
                .collect(),
        )
    }
}

/// The MINI60HE MAX, on its cable or its receiver: blocks read and written in
/// pieces, with a depth for every key.
pub mod hfd {
    use super::*;

    pub const VENDOR: u16 = 0x0c45;
    pub const CABLE: (u16, (u16, u16), usize) = (0x80a1, (0xff68, 0x61), 65);
    pub const RECEIVER: (u16, (u16, u16), usize) = (0xfefc, (0xff80, 1), 33);
    const INFO: u8 = 0x10;
    const HEADER: usize = 9;

    /// What a block is read with, written with, and how long it is.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Block {
        read: u8,
        write: u8,
        pub length: usize,
    }

    pub const MODE: Block = Block {
        read: 0x11,
        write: 0x21,
        length: 56,
    };
    pub const LIGHT: Block = Block {
        read: 0x13,
        write: 0x23,
        length: 16,
    };
    /// Eight bytes for each of 128 places: switch, flags, then depth, press
    /// and release in hundredths of a millimeter.
    pub const KEYS: Block = Block {
        read: 0x17,
        write: 0x27,
        length: 1024,
    };

    pub const EFFECTS: [&str; 21] = [
        "Off",
        "Static",
        "Breathing",
        "Rainbow Wave",
        "Spectrum Cycle",
        "Ripple",
        "Reactive",
        "Trail",
        "Starlight",
        "Digital Rain",
        "Neon",
        "Mixed Flow",
        "Horizontal Scan",
        "Vortex",
        "Laser",
        "Radial Pulse",
        "Spiral",
        "Snake",
        "Reverse Glow",
        "Aurora",
        "Custom",
    ];
    /// The place of a rate is its code.
    const RATES: [u32; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];

    /// A piece of a block: its place in it and the packet that asks or gives it.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Chunk {
        pub at: usize,
        pub length: usize,
        pub packet: Vec<u8>,
    }

    fn chunks(command: u8, total: usize, data: Option<&[u8]>, size: usize) -> Vec<Chunk> {
        let most = size.saturating_sub(HEADER).max(1);
        (0..total)
            .step_by(most)
            .map(|at| {
                let length = most.min(total - at);
                let [low, high] = (at as u16).to_le_bytes();
                let last = u8::from(at + length == total);
                let mut packet = vec![0; size];
                packet[..HEADER].copy_from_slice(&[
                    0,
                    0xaa,
                    command,
                    length as u8,
                    low,
                    high,
                    0,
                    last,
                    0,
                ]);
                if let Some(data) = data.and_then(|data| data.get(at..at + length)) {
                    packet[HEADER..HEADER + length].copy_from_slice(data);
                }
                Chunk { at, length, packet }
            })
            .collect()
    }

    pub fn ask(block: Block, size: usize) -> Vec<Chunk> {
        chunks(block.read, block.length, None, size)
    }

    pub fn ask_info(size: usize) -> Vec<Chunk> {
        chunks(INFO, 56, None, size)
    }

    fn give(block: Block, data: &[u8], size: usize) -> Vec<Chunk> {
        chunks(block.write, block.length, Some(data), size)
    }

    /// The data of the answer to this piece; a write is answered without any.
    pub fn answer<'a>(sent: &Chunk, heard: &'a [u8]) -> Option<&'a [u8]> {
        let ours = heard.len() >= HEADER && heard[1] == 0x55 && heard[2] == sent.packet[2];
        if !ours || heard[4..6] != sent.packet[4..6] {
            return None;
        }
        let writes = sent.packet[2] >= MODE.write;
        let length = if writes { 0 } else { sent.length };
        heard.get(HEADER..HEADER + length)
    }

    /// Whether the information is of the MINI60HE MAX.
    pub fn is_ours(info: &[u8]) -> bool {
        info.get(4..8) == Some(&[0x45, 0x0c, 0xa1, 0x80])
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Memory {
        pub mode: Vec<u8>,
        pub light: Vec<u8>,
        pub keys: Vec<u8>,
    }

    /// The places that have a switch.
    fn switches(keys: &[u8]) -> impl Iterator<Item = &[u8; 8]> {
        keys.as_chunks().0.iter().filter(|key| key[0] != 0)
    }

    /// The value all the keys have, if they have the same.
    fn same(keys: &[u8], value: impl Fn(&[u8]) -> u32) -> Option<u32> {
        let mut all = switches(keys).map(|key| value(key));
        let first = all.next()?;
        all.all(|other| other == first).then_some(first)
    }

    fn word(key: &[u8], at: usize) -> u32 {
        u16::from_le_bytes([key[at], key[at + 1]]).into()
    }

    fn rapid(key: &[u8]) -> u32 {
        u32::from(word(key, 4) > 0 && word(key, 6) > 0)
    }

    pub fn knobs(memory: &Memory) -> Knobs {
        let mut knobs = Knobs::new();
        let mode = &memory.mode;
        if mode.len() == MODE.length {
            let lock = u32::from(mode[1] & 1);
            put(&mut knobs, Knob::NoWindowsKey, one_of(lock, [0, 1]));
            // Zero isn't said to mean never: it is left out.
            let sleep = u32::from(mode[3]) * 60;
            let minutes = (1..=30).map(|minute| minute * 60);
            put(&mut knobs, Knob::Sleep, one_of(sleep, minutes));
            let rate = RATES.get(usize::from(mode[5]));
            put(
                &mut knobs,
                Knob::Rate,
                rate.and_then(|rate| one_of(*rate, RATES)),
            );
        }
        let light = &memory.light;
        if light.len() == LIGHT.length && light[14..] == [0xaa, 0x55] {
            let effect = u32::from(light[0]);
            if effect < EFFECTS.len() as u32 {
                let choices = (0..EFFECTS.len() as u32 - 1).collect();
                let now = effect;
                put(&mut knobs, Knob::Effect, Some(Setting { now, choices }));
            }
            put(&mut knobs, Knob::Brightness, levels(light[9], 0, 5));
            if light[8] == 0 {
                let now = u32::from_be_bytes([0, light[1], light[2], light[3]]);
                let choices = Vec::new();
                put(&mut knobs, Knob::Color, Some(Setting { now, choices }));
            }
        }
        let keys = &memory.keys;
        if keys.len() != KEYS.length {
            return knobs;
        }
        let depth = same(keys, |key| word(key, 2));
        put(
            &mut knobs,
            Knob::Depth,
            depth.and_then(|now| one_of(now, 10..=380)),
        );
        let Some(on) = same(keys, rapid) else {
            return knobs;
        };
        put(&mut knobs, Knob::RapidTrigger, one_of(on, [0, 1]));
        if on == 1 {
            let press = same(keys, |key| word(key, 4));
            put(
                &mut knobs,
                Knob::Press,
                press.and_then(|now| one_of(now, 2..=200)),
            );
            let release = same(keys, |key| word(key, 6));
            put(
                &mut knobs,
                Knob::Release,
                release.and_then(|now| one_of(now, 2..=200)),
            );
        }
        knobs
    }

    /// The block with one value changed, and which block it is.
    fn next(memory: &Memory, knob: Knob, value: u32) -> Option<(Block, Vec<u8>)> {
        if !knobs(memory).get(&knob)?.takes(value) {
            return None;
        }
        let mut mode = memory.mode.clone();
        let mut light = memory.light.clone();
        let mut keys = memory.keys.clone();
        match knob {
            Knob::NoWindowsKey => mode[1] = mode[1] & !1 | value as u8,
            Knob::Sleep => mode[3] = (value / 60) as u8,
            Knob::Rate => mode[5] = RATES.iter().position(|rate| *rate == value)? as u8,
            Knob::Effect => light[0] = value as u8,
            Knob::Brightness => light[9] = level(value, 5)?,
            Knob::Color => light[1..4].copy_from_slice(&value.to_be_bytes()[1..]),
            Knob::Speed | Knob::Debounce => return None,
            Knob::Depth | Knob::RapidTrigger | Knob::Press | Knob::Release => {
                for key in keys
                    .as_chunks_mut::<8>()
                    .0
                    .iter_mut()
                    .filter(|key| key[0] != 0)
                {
                    let [low, high] = (value as u16).to_le_bytes();
                    match knob {
                        Knob::Depth => key[2..4].copy_from_slice(&[low, high]),
                        Knob::Press => key[4..6].copy_from_slice(&[low, high]),
                        Knob::Release => key[6..8].copy_from_slice(&[low, high]),
                        // On starts at a tenth of a millimeter.
                        _ if value == 1 => key[4..8].copy_from_slice(&[10, 0, 10, 0]),
                        _ => {
                            key[1] &= !1;
                            key[4..8].fill(0);
                        }
                    }
                }
                return Some((KEYS, keys));
            }
        }
        match knob {
            Knob::Effect | Knob::Brightness | Knob::Color => Some((LIGHT, light)),
            _ => Some((MODE, mode)),
        }
    }

    /// The pieces that write the change.
    pub fn tell(memory: &Memory, knob: Knob, value: u32, size: usize) -> Option<Vec<Chunk>> {
        next(memory, knob, value).map(|(block, data)| give(block, &data, size))
    }
}

#[cfg(test)]
#[path = "aula_keys_tests.rs"]
mod tests;
