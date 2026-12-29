//! Wooting's keyboards with an ARM chip: how deep their keys act and Rapid
//! Trigger. Nobody has tried one with this app yet.
//!
//! The values for the whole keyboard are a protobuf message of the profile in
//! use. It goes back as it was read, with one number changed. A value is
//! offered only while no key has one of its own.

use std::ops::Range;

use crate::keyboard::{Knob, Setting, State};

pub const VENDOR: u16 = 0x31e3;
pub const USAGE: (u16, u16) = (0xff55, 1);

const MODELS: [(u16, &str); 9] = [
    (0x1230, "Two HE (ARM)"),
    (0x1310, "60HE (ARM)"),
    (0x1320, "60HE+"),
    (0x1322, "60HE+"),
    (0x1340, "60HE v2"),
    (0x1400, "80HE"),
    (0x1410, "80HE+"),
    (0x1500, "UwU"),
    (0x1510, "UwU RGB"),
];

pub fn model(product: u16) -> Option<&'static str> {
    let found = MODELS.iter().find(|(one, _)| *one == product)?;
    Some(found.1)
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    let names = MODELS.into_iter().map(|(_, name)| ("Wooting", name));
    // 0x1322 is a second number of the model before it.
    names
        .enumerate()
        .filter(|(at, _)| *at != 3)
        .map(|(_, name)| name)
}

/// What can be asked: plain reads, and nothing else can be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Version,
    Profile,
    /// The values for the whole keyboard.
    Base,
    /// The keys with a depth of their own.
    Depths,
    /// The keys with a Rapid Trigger of their own.
    Triggers,
}

impl Ask {
    fn number(self) -> u8 {
        match self {
            Ask::Version => 0x01,
            Ask::Profile => 0x0b,
            Ask::Base => 0x27,
            Ask::Depths => 0x31,
            Ask::Triggers => 0x3d,
        }
    }

    /// A packet of settings; `slot` is the profile.
    pub fn report(self, slot: u8) -> [u8; 8] {
        [1, 0xd1, 0xda, self.number(), slot, 0, 0, 0]
    }

    /// `None` when it is not the answer to this; `Some(None)` when the
    /// keyboard says it can't; else what follows the status.
    pub fn answer(self, heard: &[u8]) -> Option<Option<&[u8]>> {
        let [_, 0xd0 | 0xd1, 0xda, number, status, rest @ ..] = heard else {
            return None;
        };
        (*number == self.number()).then_some((*status == 0x88).then_some(rest))
    }
}

/// The part of an answer as long as it says.
pub fn blob(told: &[u8]) -> Option<&[u8]> {
    let (length, rest) = told.split_first_chunk()?;
    rest.get(..u16::from_le_bytes(*length).into())
}

/// The profile in use.
pub fn told_profile(told: &[u8]) -> Option<u8> {
    told.get(2).copied().filter(|slot| *slot < 0x20)
}

/// Older firmware keeps the keys' own values elsewhere.
pub fn told_recent(told: &[u8]) -> bool {
    matches!(told.get(2..5), Some([major, minor, _]) if (*major, *minor) >= (2, 10))
}

fn varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut all = 0;
    for shift in (0..63).step_by(7) {
        let byte = *bytes.get(*at)?;
        *at += 1;
        all |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(all);
        }
    }
    None
}

fn to_varint(mut value: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    while value >= 0x80 {
        bytes.push(value as u8 | 0x80);
        value >>= 7;
    }
    bytes.push(value as u8);
    bytes
}

/// Where the one field with this number and kind has its value.
fn field(message: &[u8], number: u64, kind: u64) -> Option<Range<usize>> {
    let mut at = 0;
    let mut found = None;
    while at < message.len() {
        let tag = varint(message, &mut at)?;
        let mut from = at;
        match tag & 7 {
            0 => {
                varint(message, &mut at)?;
            }
            2 => {
                let length = usize::try_from(varint(message, &mut at)?).ok()?;
                from = at;
                at = at.checked_add(length)?;
            }
            1 => at += 8,
            5 => at += 4,
            _ => return None,
        }
        if at > message.len() {
            return None;
        }
        if tag >> 3 == number && (tag & 7 != kind || found.replace(from..at).is_some()) {
            return None;
        }
    }
    found
}

fn number_of(knob: Knob) -> Option<u64> {
    match knob {
        Knob::Depth => Some(1),
        Knob::RapidTrigger => Some(3),
        Knob::Press => Some(4),
        _ => None,
    }
}

/// Distances are 4096ths of a millimeter above this.
const ZERO: u64 = 16384;

fn hundredths(raw: u64) -> Option<u32> {
    let above = raw.checked_sub(ZERO).filter(|above| *above <= 4 * 4096)?;
    Some(((above * 100 + 2048) / 4096) as u32)
}

fn raw(hundredths: u32) -> u64 {
    ZERO + (u64::from(hundredths) * 4096 + 50) / 100
}

fn told(base: &[u8], knob: Knob) -> Option<u32> {
    let inner = base.get(field(base, 1, 2)?)?;
    let mut at = field(inner, number_of(knob)?, 0)?.start;
    let value = varint(inner, &mut at)?;
    match knob {
        Knob::RapidTrigger => (value <= 1).then_some(value as u32),
        _ => hundredths(value),
    }
}

fn setting(knob: Knob, now: u32) -> Setting {
    let mut choices: Vec<u32> = match knob {
        Knob::RapidTrigger => vec![0, 1],
        // Every hundredth, so that any value can be put back.
        Knob::Press => (10..=250).collect(),
        _ => (10..=400).collect(),
    };
    // What another program set outside of these.
    if let Err(at) = choices.binary_search(&now) {
        choices.insert(at, now);
    }
    Setting { now, choices }
}

/// `depths` and `triggers` are the answers about the keys' own values, empty
/// when none has one; `None` is not knowing.
pub fn state(name: &str, base: &[u8], depths: Option<&[u8]>, triggers: Option<&[u8]>) -> State {
    let same = |own: Option<&[u8]>| own.is_some_and(<[u8]>::is_empty);
    let (depth, trigger) = (same(depths), same(triggers));
    let knobs = [
        (Knob::Depth, depth),
        (Knob::RapidTrigger, trigger),
        // One sensitivity, both ways.
        (Knob::Press, trigger),
    ];
    let knobs = knobs.into_iter().filter(|(_, offered)| *offered);
    State {
        name: format!("Wooting {name}"),
        knobs: knobs
            .filter_map(|(knob, _)| Some((knob, setting(knob, told(base, knob)?))))
            .collect(),
        ..Default::default()
    }
}

/// The message as read, with one number changed.
pub fn changed(base: &[u8], knob: Knob, value: u32) -> Option<Vec<u8>> {
    let now = told(base, knob)?;
    if !setting(knob, now).takes(value) {
        return None;
    }
    let outer = field(base, 1, 2)?;
    let inner = base.get(outer.clone())?;
    let place = field(inner, number_of(knob)?, 0)?;
    let new = match knob {
        Knob::RapidTrigger => u64::from(value),
        _ => raw(value),
    };
    let mut edited = inner.to_vec();
    edited.splice(place, to_varint(new));
    // The message opens with this field: its tag and its length come before.
    if base.first() != Some(&0x0a) {
        return None;
    }
    let mut start = 1;
    varint(base, &mut start)?;
    if start != outer.start {
        return None;
    }
    let mut message = vec![0x0a];
    message.extend(to_varint(edited.len() as u64));
    message.extend(edited);
    message.extend(base.get(outer.end..)?);
    Some(message)
}

/// The output report that puts the message in the profile and keeps it.
pub fn write(slot: u8, message: &[u8]) -> Option<Vec<u8>> {
    if slot >= 0x20 {
        return None;
    }
    let (report, size) = [(1, 32), (2, 62), (3, 254)]
        .into_iter()
        .find(|(_, size)| message.len() + 6 <= *size)?;
    let length = (message.len() as u16).to_le_bytes();
    let mut bytes = vec![report, 0xd1, 0xda, 0x11, 1 | slot << 1];
    bytes.extend(length);
    bytes.extend(message);
    bytes.resize(1 + size, 0);
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real 60HE+'s values: 0.20 mm, sensitivity 0.10 mm.
    const KNOWN: [u8; 22] = [
        0x0a, 0x14, 0x08, 0xb3, 0x86, 0x01, 0x10, 0x01, 0x18, 0x01, 0x20, 0x9a, 0x83, 0x01, 0x28,
        0x00, 0x30, 0x02, 0x38, 0x00, 0x48, 0x00,
    ];

    fn read(base: &[u8]) -> State {
        state("60HE+", base, Some(&[]), Some(&[]))
    }

    #[test]
    fn known_values() {
        let knobs = read(&KNOWN).knobs;
        assert_eq!(knobs[&Knob::Depth].now, 20);
        assert_eq!(knobs[&Knob::RapidTrigger].now, 1);
        assert_eq!(knobs[&Knob::Press].now, 10);
    }

    #[test]
    fn says_back_what_it_was_told_and_keeps_the_rest() {
        let mut memory = KNOWN.to_vec();
        for (knob, setting) in read(&KNOWN).knobs {
            for value in setting.choices {
                let message = changed(&memory, knob, value).unwrap();
                let report = write(2, &message).unwrap();
                assert_eq!(report[..5], [report[0], 0xd1, 0xda, 0x11, 5]);
                let body = blob(&report[5..]).unwrap();
                let mut after = read(body).knobs;
                assert_eq!(after.remove(&knob).unwrap().now, value);
                for (other, kept) in after {
                    assert_eq!(kept.now, read(&memory).knobs[&other].now);
                }
                memory = body.to_vec();
                assert_eq!(memory[memory.len() - 8..], KNOWN[14..]);
            }
        }
    }

    #[test]
    fn keys_with_their_own_values_hide_them() {
        let knobs = state("60HE+", &KNOWN, Some(&[0x22]), Some(&[])).knobs;
        assert!(!knobs.contains_key(&Knob::Depth));
        assert!(state("60HE+", &KNOWN, None, None).knobs.is_empty());
    }

    #[test]
    fn impossible_values_make_nothing() {
        assert_eq!(changed(&KNOWN, Knob::Depth, 401), None);
        assert_eq!(changed(&KNOWN, Knob::RapidTrigger, 2), None);
        assert_eq!(changed(&KNOWN, Knob::Rate, 1000), None);
        assert_eq!(changed(&KNOWN[..10], Knob::Depth, 100), None);
        assert_eq!(write(32, &KNOWN), None);
    }

    #[test]
    fn answers_belong_to_their_question() {
        let heard = [0, 0xd1, 0xda, 0x0b, 0x88, 0, 0, 3];
        let told = Ask::Profile.answer(&heard).unwrap().unwrap();
        assert_eq!(told_profile(told), Some(3));
        assert_eq!(Ask::Base.answer(&heard), None);
        assert_eq!(Ask::Profile.answer(&heard[..4]), None);
        assert_eq!(Ask::Base.answer(&[0, 0xd1, 0xda, 0x27, 0x66]), Some(None));
        assert_eq!(blob(&[5, 0, 1]), None);
        assert_eq!(told_profile(&[0]), None);
        assert!(told_recent(&[3, 0, 2, 13, 0]));
        assert!(!told_recent(&[3, 0, 2, 9, 0]));
    }

    #[test]
    fn product_ids_are_unique() {
        for (at, (product, _)) in MODELS.iter().enumerate() {
            assert!(MODELS[at + 1..].iter().all(|(other, _)| other != product));
        }
        assert_eq!(names().count(), 8);
    }
}
