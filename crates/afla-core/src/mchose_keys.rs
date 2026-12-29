//! MCHOSE's magnetic keyboards. Nobody has tried one with this app yet.
//!
//! The settings of a profile are a block of 64 bytes, and how the keys act a
//! table of 8 bytes for each. Both go back as they were read, with only what
//! was asked changed.

use crate::keyboard::{Knob, Setting, State};

pub const PAGE: (u16, u16) = (0x0001, 0x0000);
/// A packet with the number of its report, always 0.
pub const REPORT: usize = 65;
/// The most bytes a packet carries.
const CHUNK: usize = 56;

pub const BASE: usize = 56;
pub const CONFIG: usize = 64;
/// 128 places of 8 bytes; 128 of 3 for what each does out of the box.
pub const TRAVEL: usize = 1024;
pub const DEFAULTS: usize = 384;
const PROFILES: usize = 4;

pub type Report = [u8; REPORT];

/// What is kept: nothing else can be asked or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// Which profile is in use.
    Base,
    Config,
    Travel,
    Defaults,
}

impl Area {
    fn read(self) -> u8 {
        match self {
            Area::Base => 0x04,
            Area::Config => 0x05,
            Area::Travel => 0xa0,
            Area::Defaults => 0x07,
        }
    }

    fn write(self) -> Option<u8> {
        match self {
            Area::Config => Some(0x06),
            Area::Travel => Some(0xa1),
            Area::Base | Area::Defaults => None,
        }
    }
}

/// The maker's number, the model's, its name and whether it has the 87 keys.
const MODELS: [(u16, u16, &str, bool); 5] = [
    (0x41e4, 0x2132, "Ace 68 Air III", false),
    (0x41e4, 0x2120, "Ace 68 Air II", false),
    (0x41e4, 0x2116, "Ace 68 II", false),
    (0x3837, 0x300d, "Mix 87 III", true),
    (0x3837, 0x3024, "Ace 68 V2 III", false),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    full: bool,
}

pub fn model(vendor: u16, product: u16) -> Option<Model> {
    let found = MODELS
        .iter()
        .find(|one| (one.0, one.1) == (vendor, product))?;
    let (.., name, full) = *found;
    Some(Model { name, full })
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.into_iter().map(|(.., name, _)| ("MCHOSE", name))
}

/// The keys of the two layouts, by what they type out of the box; 255 is Fn.
const KEYS_68: [u8; 68] = [
    0x29, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2d, 0x2e, 0x2a, 0x49, 0x2b,
    0x14, 0x1a, 0x08, 0x15, 0x17, 0x1c, 0x18, 0x0c, 0x12, 0x13, 0x2f, 0x30, 0x31, 0x4c, 0x39, 0x04,
    0x16, 0x07, 0x09, 0x0a, 0x0b, 0x0d, 0x0e, 0x0f, 0x33, 0x34, 0x28, 0x4b, 0xe1, 0x1d, 0x1b, 0x06,
    0x19, 0x05, 0x11, 0x10, 0x36, 0x37, 0x38, 0xe5, 0x52, 0x4e, 0xe0, 0xe3, 0xe2, 0x2c, 0xe6, 0xff,
    0xe4, 0x50, 0x51, 0x4f,
];
const KEYS_87: [u8; 88] = [
    41, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 53, 30, 31, 32, 33, 34, 35, 36,
    37, 38, 39, 45, 46, 42, 73, 74, 75, 43, 20, 26, 8, 21, 23, 28, 24, 12, 18, 19, 47, 48, 49, 76,
    77, 78, 57, 4, 22, 7, 9, 10, 11, 13, 14, 15, 51, 52, 40, 225, 29, 27, 6, 25, 5, 17, 16, 54, 55,
    56, 229, 82, 224, 227, 226, 44, 230, 255, 101, 228, 80, 81, 79, // Its 87 keys and Fn.
    0,
];

/// What the key at a place types out of the box.
fn types(action: [u8; 3]) -> Option<u8> {
    match action {
        [0x10, 0, code] if code != 0 => Some(code),
        [0x10, bit, 0] if bit.is_power_of_two() => Some(0xe0 + bit.trailing_zeros() as u8),
        [0xf0, 0xff, _] => Some(0xff),
        _ => None,
    }
}

/// The places of the model's keys in the table; `None` unless all are found.
pub fn places(model: Model, defaults: &[u8]) -> Option<Vec<usize>> {
    let keys: &[u8] = if model.full { &KEYS_87[..87] } else { &KEYS_68 };
    let (actions, _) = defaults.as_chunks::<3>();
    let place = |key: &u8| actions.iter().position(|one| types(*one) == Some(*key));
    keys.iter().map(place).collect()
}

/// The profile in use.
pub fn told_profile(base: &[u8]) -> Option<usize> {
    let [position, count, a, b, c, d, ..] = *base else {
        return None;
    };
    let (position, count) = (usize::from(position), usize::from(count));
    let order = [a, b, c, d];
    let ordered = (0..4).all(|one| order.contains(&one));
    if ordered && (1..=PROFILES).contains(&count) {
        (position < count).then(|| usize::from(order[position]))
    } else {
        (position < PROFILES).then_some(position)
    }
}

fn sum(bytes: &[u8]) -> u8 {
    bytes
        .iter()
        .fold(0, |all: u8, byte| all.wrapping_add(*byte))
}

fn frame(command: u8, offset: usize, size: usize, data: &[u8]) -> Report {
    let mut bytes = [0; REPORT];
    let [low, high] = (offset as u16).to_le_bytes();
    bytes[1..3].copy_from_slice(&[0x55, command]);
    bytes[5..8].copy_from_slice(&[size as u8, low, high]);
    bytes[9..9 + data.len()].copy_from_slice(data);
    bytes[4] = sum(&bytes[5..9 + data.len()]);
    bytes
}

/// Where a profile's block starts.
pub fn start(area: Area, profile: usize) -> usize {
    match area {
        Area::Config => CONFIG * profile,
        Area::Travel => TRAVEL * profile,
        Area::Base | Area::Defaults => 0,
    }
}

/// The packets that read `size` bytes from `from`.
pub fn reads(area: Area, from: usize, size: usize) -> impl Iterator<Item = Report> {
    let chunk = move |at| frame(area.read(), from + at, CHUNK.min(size - at), &[]);
    (0..size).step_by(CHUNK).map(chunk)
}

/// The packets that write what differs between the two, a chunk at a time.
pub fn writes(area: Area, from: usize, old: &[u8], new: &[u8]) -> Option<Vec<Report>> {
    let command = area.write()?;
    let chunks = old.chunks(CHUNK).zip(new.chunks(CHUNK)).enumerate();
    let changed = chunks.filter(|(_, (old, new))| old != new);
    Some(
        changed
            .map(|(at, (_, new))| frame(command, from + at * CHUNK, new.len(), new))
            .collect(),
    )
}

/// The bytes of the answer to `sent`: as many as asked, the sum right and, for
/// a write, the same.
pub fn answer(sent: &Report, heard: &[u8]) -> Option<Vec<u8>> {
    let heard: &Report = heard.first_chunk()?;
    let same = heard[1] == 0xaa && heard[2] == sent[2] && heard[5..8] == sent[5..8];
    let size = usize::from(heard[5]).min(CHUNK);
    if !same || heard[4] != sum(&heard[5..9 + size]) {
        return None;
    }
    let data = &heard[9..9 + size];
    let writing = sent[2] == 0x06 || sent[2] == 0xa1;
    (!writing || data == &sent[9..9 + size]).then(|| data.to_vec())
}

/// The names of the backlight's effects, and whether each has a speed and a
/// color.
const EFFECTS: [(u8, &str, bool, bool); 24] = [
    (0, "Custom", false, false),
    (6, "Horiz Wave", true, true),
    (7, "Vert Wave", true, true),
    (8, "Center Spread", true, true),
    (9, "Star Twinkle", true, true),
    (4, "Breath", true, true),
    (1, "RainbowCycle", true, false),
    (5, "Disco", true, false),
    (3, "Constant On", false, true),
    (2, "Linear Grad", false, true),
    (11, "Bottom Up", true, true),
    (12, "Recip Rebound", true, true),
    (10, "Center Spin", true, true),
    (18, "Diag Flow", true, true),
    (19, "Laser Rain", true, true),
    (20, "Dot Twinkle", true, true),
    (21, "Fireworks", true, true),
    (22, "Triangle Bounce", true, true),
    (14, "Solid Ripple", true, true),
    (13, "Key Ripple", true, true),
    (15, "Key Trail", true, true),
    (16, "Key Firework", true, true),
    (17, "Key Beam", true, true),
    (255, "Off", false, false),
];

/// The polling rates these have, by the number that says each.
const RATES: [(u8, u32); 4] = [(1, 8000), (2, 4000), (3, 2000), (4, 1000)];

/// What was read of the profile in use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub config: Vec<u8>,
    /// The table, and the places of the keys in it.
    pub travel: Option<(Vec<u8>, Vec<usize>)>,
}

/// The value of a key, from its 8 bytes.
fn key_value(record: &[u8; 8], knob: Knob) -> Option<u32> {
    let nine =
        |low: usize, high: usize| u32::from(record[low]) + (u32::from(record[high] & 1) << 8) + 1;
    // Only the steps of a hundredth of a millimeter.
    let fine = record[3] & 0b1_1110 != 0;
    match knob {
        Knob::Depth => Some(nine(2, 3)),
        Knob::RapidTrigger => Some(u32::from(record[1] & 0x0f)).filter(|mode| *mode <= 1),
        Knob::Press => (!fine).then(|| nine(4, 5)),
        Knob::Release => (!fine).then(|| nine(6, 7)),
        _ => None,
    }
}

fn set_key(record: &mut [u8], knob: Knob, value: u32) {
    let (low, high) = match knob {
        Knob::Depth => (2, 3),
        Knob::Press => (4, 5),
        Knob::Release => (6, 7),
        _ => {
            record[1] = (record[1] & 0xf0) | value as u8;
            return;
        }
    };
    let [first, second, ..] = (value - 1).to_le_bytes();
    record[low] = first;
    record[high] = (record[high] & !1) | (second & 1);
}

/// The value all the keys have.
fn shared(travel: &(Vec<u8>, Vec<usize>), knob: Knob) -> Option<u32> {
    let (table, places) = travel;
    let (records, _) = table.as_chunks::<8>();
    let mut values = places
        .iter()
        .map(|place| key_value(records.get(*place)?, knob));
    let first = values.next()??;
    values.all(|one| one == Some(first)).then_some(first)
}

fn with(now: u32, mut choices: Vec<u32>) -> Setting {
    if let Err(at) = choices.binary_search(&now) {
        choices.insert(at, now);
    }
    Setting { now, choices }
}

pub fn state(model: Model, said: &Said) -> State {
    let mut knobs = Vec::new();
    let effects = EFFECTS.iter().map(|(_, name, ..)| *name).collect();
    if let Some(config) = said.config.first_chunk::<CONFIG>() {
        let rate = RATES.iter().find(|(code, _)| *code == config[4] & 0x0f);
        if let Some((_, now)) = rate {
            let choices = vec![1000, 2000, 4000, 8000];
            knobs.push((Knob::Rate, with(*now, choices)));
        }
        // With the keys of a Mac it has no Windows key to lock.
        if (config[1] & 0x0f) % 4 < 2 {
            let now = u32::from(config[6] & 1);
            knobs.push((Knob::NoWindowsKey, with(now, vec![0, 1])));
        }
        if config[9] <= 100 {
            let brightness = with(config[9].into(), (0..=100).collect());
            knobs.push((Knob::Brightness, brightness));
        }
        if let Some(at) = EFFECTS.iter().position(|one| one.0 == config[8]) {
            let (_, _, speed, color) = EFFECTS[at];
            let choices = (1..EFFECTS.len() as u32).collect();
            knobs.push((Knob::Effect, with(at as u32, choices)));
            // The slowest is 4.
            if speed && config[10] <= 4 {
                let now = u32::from(4 - config[10]) * 25;
                knobs.push((Knob::Speed, with(now, vec![0, 25, 50, 75, 100])));
            }
            // Not while it goes through the colors by itself.
            if color && config[12] == 0 {
                let now = u32::from_be_bytes([0, config[14], config[15], config[16]]);
                let choices = Vec::new();
                knobs.push((Knob::Color, Setting { now, choices }));
            }
        }
    }
    if let Some(travel) = &said.travel {
        // Every hundredth, so that any value can be put back.
        for (knob, choices) in [
            (Knob::Depth, (10..=340).collect()),
            (Knob::RapidTrigger, vec![0, 1]),
            (Knob::Press, (2..=200).collect()),
            (Knob::Release, (2..=200).collect()),
        ] {
            if let Some(now) = shared(travel, knob) {
                knobs.push((knob, with(now, choices)));
            }
        }
    }
    State {
        name: format!("MCHOSE {}", model.name),
        knobs: knobs.into_iter().collect(),
        effects,
        ..Default::default()
    }
}

/// The block to write, as read but for what was asked.
pub fn changed(model: Model, said: &Said, knob: Knob, value: u32) -> Option<(Area, Vec<u8>)> {
    if !state(model, said).takes(knob, value) {
        return None;
    }
    if matches!(
        knob,
        Knob::Depth | Knob::RapidTrigger | Knob::Press | Knob::Release
    ) {
        let (table, places) = said.travel.as_ref()?;
        let mut table = table.clone();
        for place in places {
            set_key(table.get_mut(place * 8..place * 8 + 8)?, knob, value);
        }
        return Some((Area::Travel, table));
    }
    let mut config = said.config.clone();
    let byte = u8::try_from(value).ok();
    match knob {
        Knob::Rate => {
            let (code, _) = RATES.iter().find(|(_, rate)| *rate == value)?;
            config[4] = (config[4] & 0xf0) | code;
        }
        Knob::NoWindowsKey => config[6] = (config[6] & !1) | byte?,
        Knob::Brightness => config[9] = byte?,
        Knob::Effect => config[8] = EFFECTS.get(value as usize)?.0,
        Knob::Speed => config[10] = 4 - byte? / 25,
        Knob::Color => config[14..17].copy_from_slice(&value.to_be_bytes()[1..]),
        _ => return None,
    }
    Some((Area::Config, config))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults(keys: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; DEFAULTS];
        // The keys start at the third place.
        for (at, key) in keys.iter().enumerate() {
            let action = match key {
                0xff => [0xf0, 0xff, 0],
                0xe0.. if *key <= 0xe7 => [0x10, 1 << (key - 0xe0), 0],
                _ => [0x10, 0, *key],
            };
            bytes[(at + 2) * 3..(at + 3) * 3].copy_from_slice(&action);
        }
        bytes
    }

    fn ace() -> (Model, Said) {
        let model = model(0x41e4, 0x2132).unwrap();
        let places = places(model, &defaults(&KEYS_68)).unwrap();
        // 1.20 mm, 0.15 mm both ways, dead zones kept.
        let record = [0x12, 0x30, 119, 0, 14, 6, 14, 8];
        let table = record.repeat(128);
        let mut config = vec![0; CONFIG];
        config[4] = 0x24;
        config[7] = 0xe5;
        config[8] = 6;
        config[9] = 50;
        config[10] = 1;
        let travel = Some((table, places));
        (model, Said { config, travel })
    }

    #[test]
    fn says_back_what_it_was_told_and_keeps_the_rest() {
        let (model, mut memory) = ace();
        let before = memory.clone();
        for (knob, setting) in state(model, &before).knobs {
            let values = match knob {
                Knob::Color => vec![0, 0x12_34_56, 0xff_ffff],
                _ => setting.choices,
            };
            for value in values {
                let (area, block) = changed(model, &memory, knob, value).unwrap();
                match area {
                    Area::Travel => memory.travel.as_mut().unwrap().0 = block,
                    _ => memory.config = block,
                }
                // An effect can take away the speed or the color.
                if knob != Knob::Effect {
                    assert_eq!(state(model, &memory).knobs[&knob].now, value, "{knob:?}");
                }
            }
            memory = before.clone();
        }
        let (_, block) = changed(model, &before, Knob::Depth, 340).unwrap();
        // A place without a key, and what is not the depth.
        assert_eq!(block[..8], before.travel.as_ref().unwrap().0[..8]);
        assert_eq!(block[16..24], [0x12, 0x30, 0x53, 1, 14, 6, 14, 8]);
        let (_, block) = changed(model, &before, Knob::Rate, 8000).unwrap();
        assert_eq!(block[4], 0x21);
        assert_eq!(block[7], 0xe5);
    }

    #[test]
    fn keys_that_differ_hide_the_value() {
        let (model, mut said) = ace();
        said.travel.as_mut().unwrap().0[2 * 8 + 2] = 20;
        let knobs = state(model, &said).knobs;
        assert!(!knobs.contains_key(&Knob::Depth));
        assert!(knobs.contains_key(&Knob::Press));
        assert_eq!(changed(model, &said, Knob::Depth, 100), None);
        // Steps finer than a hundredth, and the other kind of Rapid Trigger.
        said.travel.as_mut().unwrap().0[2 * 8 + 3] = 0b1000;
        said.travel.as_mut().unwrap().0[2 * 8 + 1] = 0x32;
        let knobs = state(model, &said).knobs;
        assert!(!knobs.contains_key(&Knob::Press));
        assert!(!knobs.contains_key(&Knob::RapidTrigger));
    }

    #[test]
    fn every_key_is_found_or_none() {
        for (vendor, product, ..) in MODELS {
            let model = model(vendor, product).unwrap();
            let keys: &[u8] = if model.full { &KEYS_87[..87] } else { &KEYS_68 };
            assert_eq!(places(model, &defaults(keys)).unwrap().len(), keys.len());
            assert_eq!(places(model, &defaults(&keys[1..])), None);
        }
    }

    #[test]
    fn only_reads_and_the_two_writes() {
        let (model, said) = ace();
        for (knob, setting) in state(model, &said).knobs {
            let value = setting.choices.first().copied().unwrap_or(1);
            let (area, block) = changed(model, &said, knob, value).unwrap();
            let old = match area {
                Area::Travel => &said.travel.as_ref().unwrap().0,
                _ => &said.config,
            };
            let all = writes(area, start(area, 3), old, &block).unwrap();
            assert!(all.iter().all(|one| one[2] == 0x06 || one[2] == 0xa1));
        }
        assert_eq!(writes(Area::Base, 0, &[0], &[1]), None);
        let read: Vec<_> = reads(Area::Config, 64, CONFIG).collect();
        assert_eq!(read.len(), 2);
        assert_eq!(read[1][..9], [0, 0x55, 0x05, 0, 128, 8, 120, 0, 0]);
    }

    #[test]
    fn answers_belong_to_their_packet() {
        let sent = reads(Area::Base, 0, 4).next().unwrap();
        let mut heard = sent;
        heard[1] = 0xaa;
        heard[9..13].copy_from_slice(&[1, 2, 0, 1]);
        heard[4] = sum(&heard[5..13]);
        assert_eq!(answer(&sent, &heard), Some(vec![1, 2, 0, 1]));
        assert_eq!(answer(&sent, &heard[..20]), None);
        heard[9] = 9;
        assert_eq!(answer(&sent, &heard), None);
        assert_eq!(answer(&sent, &sent), None);
        assert_eq!(told_profile(&[1, 2, 0, 1, 2, 3]), Some(1));
        assert_eq!(told_profile(&[3, 2, 0, 1, 2, 3]), None);
        assert_eq!(told_profile(&[1]), None);
    }

    #[test]
    fn product_ids_are_unique() {
        for (at, one) in MODELS.iter().enumerate() {
            let other = |other: &(u16, u16, &str, bool)| (other.0, other.1) != (one.0, one.1);
            assert!(MODELS[at + 1..].iter().all(other));
        }
    }
}
