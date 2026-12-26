//! Keyboards with magnetic switches that say and take how deep each key acts.
//! Only one family has a public protocol: the maker publishes the firmware.
//! A change lasts until the keyboard is unplugged; saving is another message.

use crate::board::Size;
use crate::input::{EXTENDED, Key, PAUSE};
use crate::key_lights::{Report, VIA_REPORT, report};

/// Depths and sensitivities are tenths of a millimeter.
pub const LEAST: u8 = 1;
pub const MOST: u8 = 39;
/// How far down a key goes.
pub const TRAVEL: u8 = 40;

/// A keyboard whose keys can be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub rows: u8,
    pub columns: u8,
    pub size: Size,
}

/// The maker's number, the models' and how their keys are wired.
const MODELS: [(u16, &[u16], u8, u8, Size); 17] = [
    (0x3434, &[0x0e20, 0x0e21, 0x0e22], 6, 16, Size::SeventyFive),
    (0x3434, &[0x0e40, 0x0e41, 0x0e42], 6, 19, Size::Compact),
    (0x3434, &[0x0e60], 5, 15, Size::SixtyFive),
    (0x3434, &[0x0e80, 0x0e81, 0x0e82], 6, 16, Size::NoNumbers),
    (0x3434, &[0x0ea0, 0x0ea1], 6, 21, Size::Full),
    (0x3434, &[0x0b00], 6, 5, Size::Full),
    (0x3434, &[0x0b10, 0x0b11, 0x0b12], 6, 15, Size::SeventyFive),
    (0x3434, &[0x0b20], 5, 15, Size::SixtyFive),
    (0x3434, &[0x0b30, 0x0b31, 0x0b32], 6, 16, Size::NoNumbers),
    (0x3434, &[0x0b40], 5, 14, Size::Sixty),
    (0x3434, &[0x0b50, 0x0b51, 0x0b52], 6, 19, Size::Compact),
    (0x3434, &[0x0b60, 0x0b61, 0x0b62], 6, 21, Size::Full),
    (0x3434, &[0x0bc0, 0x0bc1], 6, 19, Size::Compact),
    (0x362d, &[0x0510], 6, 16, Size::SeventyFive),
    (0x362d, &[0x0610, 0x0611, 0x0612], 6, 15, Size::SeventyFive),
    (0x362d, &[0x0620], 5, 15, Size::SixtyFive),
    (0x362d, &[0x0630], 6, 16, Size::NoNumbers),
];

pub fn model(vendor: u16, product: u16) -> Option<Model> {
    let found = MODELS
        .iter()
        .find(|(maker, models, ..)| *maker == vendor && models.contains(&product))?;
    let (_, _, rows, columns, size) = *found;
    Some(Model {
        rows,
        columns,
        size,
    })
}

impl Model {
    pub fn keys(self) -> u16 {
        u16::from(self.rows) * u16::from(self.columns)
    }
}

/// How a key acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    /// As the values for the whole keyboard say.
    Whole = 0,
    /// Always at the same depth.
    Fixed = 1,
    /// It lets go as soon as it goes up, wherever it is.
    Rapid = 2,
}

impl Mode {
    fn from_number(number: u32) -> Option<Mode> {
        [Mode::Whole, Mode::Fixed, Mode::Rapid]
            .into_iter()
            .find(|mode| *mode as u32 == number)
    }
}

/// The values of a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Switch {
    pub mode: Mode,
    pub depth: u8,
    pub press: u8,
    pub release: u8,
}

impl Switch {
    /// Four bytes with the values packed; the rest is about functions of the
    /// key that this app leaves alone.
    pub fn read(bytes: [u8; 4]) -> Option<Switch> {
        let all = u32::from_le_bytes(bytes);
        let six = |from: u32| (all >> from & 0x3f) as u8;
        Some(Switch {
            mode: Mode::from_number(all & 3)?,
            depth: six(2),
            press: six(8),
            release: six(14),
        })
    }

    /// What it really acts with: zero, like `Whole`, is as the whole keyboard.
    pub fn real(self, whole: Switch) -> Switch {
        let or = |own: u8, other: u8| if own == 0 { other } else { own };
        let press = or(self.press, whole.press);
        Switch {
            mode: if self.mode == Mode::Whole {
                whole.mode
            } else {
                self.mode
            },
            depth: or(self.depth, whole.depth),
            press,
            release: or(self.release, or(whole.release, whole.press)),
        }
    }

    /// Whether the keyboard takes these values.
    pub fn fits(self) -> bool {
        [self.depth, self.press, self.release]
            .iter()
            .all(|one| *one <= MOST)
    }
}

/// The place of a key in the wiring: row and column.
pub type Place = (u8, u8);

/// The values of some keys as a text, for the list of original values.
pub fn to_text(keys: &[(Place, Switch)]) -> String {
    let one = |((row, column), switch): &(Place, Switch)| {
        let Switch {
            mode,
            depth,
            press,
            release,
        } = switch;
        format!("{row}.{column}.{}.{depth}.{press}.{release}", *mode as u8)
    };
    keys.iter().map(one).collect::<Vec<_>>().join(" ")
}

pub fn from_text(text: &str) -> Option<Vec<(Place, Switch)>> {
    let one = |text: &str| {
        let numbers: Vec<u8> = (text.split('.').map(str::parse))
            .collect::<Result<_, _>>()
            .ok()?;
        let [row, column, mode, depth, press, release] = numbers[..] else {
            return None;
        };
        let mode = Mode::from_number(mode.into())?;
        let switch = Switch {
            mode,
            depth,
            press,
            release,
        };
        Some(((row, column), switch))
    };
    text.split_whitespace().map(one).collect()
}

const MAGNETIC: u8 = 0xa9;
const INFO: u8 = 0x10;
const RAW: u8 = 0x12;
const SET: u8 = 0x14;
const SAVE: u8 = 0x1f;
const LAYER: u8 = 0xa3;
const KEYS: u8 = 0x12;

/// Everything one keyboard remembers of a way of being set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    /// The one in use, of three.
    pub profile: u8,
    size: u16,
    /// How many of two other functions fit in it.
    others: [u8; 2],
}

impl Info {
    /// Whether what it remembers is laid out as this app knows it.
    pub fn is_of(&self, model: Model) -> bool {
        const NAME: u16 = 30;
        const CHECK: u16 = 2;
        let [first, second] = self.others.map(u16::from);
        self.size == 4 + model.keys() * 4 + first * 19 + second * 3 + NAME + CHECK
    }
}

pub fn ask_info() -> Report {
    report(&[MAGNETIC, INFO])
}

pub fn info(sent: &Report, heard: &[u8]) -> Option<Info> {
    let heard = echoed(sent, heard, 2)?;
    Some(Info {
        profile: heard[3],
        size: u16::from_le_bytes([heard[5], heard[6]]),
        others: [heard[7], heard[8]],
    })
}

/// How many keys fit in an answer.
pub const AT_ONCE: u16 = 6;

/// The values from the key number `from`; the first are those of the whole
/// keyboard, then the keys row by row.
pub fn ask_switches(profile: u8, from: u16, count: u16) -> Report {
    let [low, high] = (from * 4).to_le_bytes();
    report(&[MAGNETIC, RAW, profile, low, high, count as u8 * 4])
}

pub fn switches(sent: &Report, heard: &[u8]) -> Option<Vec<[u8; 4]>> {
    let heard = echoed(sent, heard, 6)?;
    let bytes = &heard[7..7 + usize::from(sent[6])];
    Some(bytes.as_chunks().0.to_vec())
}

/// Gives the same values to some keys.
pub fn tell(profile: u8, switch: Switch, keys: &[Place]) -> Report {
    let mut sent = report(&[
        MAGNETIC,
        SET,
        profile,
        switch.mode as u8,
        switch.depth,
        switch.press,
        switch.release,
        0,
    ]);
    for (row, column) in keys {
        sent[9 + usize::from(*row) * 3 + usize::from(*column) / 8] |= 1 << (column % 8);
    }
    sent
}

/// Keeps the values when the keyboard is unplugged.
pub fn save(profile: u8) -> Report {
    report(&[MAGNETIC, SAVE, profile])
}

/// `None` when it is not the answer to `sent`; false when it said no.
pub fn done(sent: &Report, heard: &[u8]) -> Option<bool> {
    echoed(sent, heard, 2).map(|heard| heard[3] == 0)
}

/// Which set of keys is in use: there is one for each system.
pub fn ask_layer() -> Report {
    report(&[LAYER])
}

pub fn layer(sent: &Report, heard: &[u8]) -> Option<u8> {
    echoed(sent, heard, 1).map(|heard| heard[2])
}

/// How many meanings of keys fit in an answer.
pub const MEANINGS: u16 = 14;

/// What the keys from the number `from` mean.
pub fn ask_keys(model: Model, layer: u8, from: u16, count: u16) -> Report {
    let [high, low] = ((u16::from(layer) * model.keys() + from) * 2).to_be_bytes();
    report(&[KEYS, high, low, count as u8 * 2])
}

pub fn keys(sent: &Report, heard: &[u8]) -> Option<Vec<u16>> {
    let heard = echoed(sent, heard, 4)?;
    let bytes = &heard[5..5 + usize::from(sent[4])];
    Some(
        bytes
            .as_chunks()
            .0
            .iter()
            .map(|one| u16::from_be_bytes(*one))
            .collect(),
    )
}

/// The answer that begins with the first `count` bytes of what was sent.
fn echoed<'a>(sent: &Report, heard: &'a [u8], count: usize) -> Option<&'a [u8; VIA_REPORT]> {
    let heard: &Report = heard.first_chunk()?;
    (heard[1..=count] == sent[1..=count]).then_some(heard)
}

/// The key of the drawing for the number a keyboard gives it, the same of USB.
pub fn drawn(meaning: u16) -> Option<Key> {
    /// From A to the comma of the numbers, in the order of USB.
    const FIRST: [Key; 0x62] = [
        0x1e, 0x30, 0x2e, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18,
        0x19, 0x10, 0x13, 0x1f, 0x14, 0x16, 0x2f, 0x11, 0x2d, 0x15, 0x2c, 0x02, 0x03, 0x04, 0x05,
        0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x1c, 0x01, 0x0e, 0x0f, 0x39, 0x0c, 0x0d, 0x1a, 0x1b,
        0x2b, 0x2b, 0x27, 0x28, 0x29, 0x33, 0x34, 0x35, 0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40,
        0x41, 0x42, 0x43, 0x44, 0x57, 0x58, 0x137, 0x46, PAUSE, 0x152, 0x147, 0x149, 0x153, 0x14f,
        0x151, 0x14d, 0x14b, 0x150, 0x148, 0x45, 0x135, 0x37, 0x4a, 0x4e, 0x11c, 0x4f, 0x50, 0x51,
        0x4b, 0x4c, 0x4d, 0x47, 0x48, 0x49, 0x52, 0x53, 0x56, 0x15d,
    ];
    /// Left Ctrl, Shift, Alt and Win, then the right ones.
    const HELD: [Key; 8] = [
        0x1d,
        0x2a,
        0x38,
        EXTENDED | 0x5b,
        EXTENDED | 0x1d,
        0x36,
        EXTENDED | 0x38,
        EXTENDED | 0x5c,
    ];
    match meaning {
        0x04..=0x65 => Some(FIRST[usize::from(meaning - 4)]),
        0xe0..=0xe7 => Some(HELD[usize::from(meaning - 0xe0)]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Shape, has, rows};

    const ONE: Switch = Switch {
        mode: Mode::Rapid,
        depth: 12,
        press: 3,
        release: 5,
    };

    #[test]
    fn a_model_is_known_by_both_its_numbers() {
        let k6 = model(0x3434, 0x0e60).unwrap();
        assert_eq!((k6.rows, k6.columns, k6.keys()), (5, 15, 75));
        assert_eq!(model(0x362d, 0x0e60), None);
        // The same maker's keyboards with mechanical switches.
        assert_eq!(model(0x3434, 0x0280), None);
        // A message holds three bytes for each row.
        for (.., rows, columns, _) in MODELS {
            assert!(9 + usize::from(rows) * 3 <= VIA_REPORT && columns <= 24);
        }
    }

    #[test]
    fn a_switch_is_read_as_the_keyboard_packs_it() {
        // Two bits, then six for each of the three values, then the others.
        let packed: u32 = 2 | 12 << 2 | 3 << 8 | 5 << 14 | 4 << 20 | 0x7 << 24;
        assert_eq!(Switch::read(packed.to_le_bytes()), Some(ONE));
        assert_eq!(Switch::read([3, 0, 0, 0]), None);
        let whole = Switch {
            mode: Mode::Fixed,
            ..ONE
        };
        let nothing = Switch::read([0; 4]).unwrap();
        assert_eq!(nothing.real(whole), whole);
        assert_eq!(ONE.real(whole), ONE);
        // Each value on its own.
        let deep = Switch {
            depth: 30,
            ..nothing
        };
        assert_eq!(deep.real(whole), Switch { depth: 30, ..whole });
        assert!(ONE.fits() && !Switch { depth: 40, ..ONE }.fits());
    }

    #[test]
    fn keys_come_back_from_the_list_of_originals() {
        let keys = vec![((0, 3), ONE), ((5, 20), Switch { depth: 0, ..ONE })];
        assert_eq!(to_text(&keys), "0.3.2.12.3.5 5.20.2.0.3.5");
        assert_eq!(from_text(&to_text(&keys)), Some(keys));
        for wrong in ["1.2.2.12.3", "0.0.3.1.1.1", "0.0.2.999.3.5", "x"] {
            assert_eq!(from_text(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_message_names_its_keys_only() {
        let sent = tell(1, ONE, &[(0, 0), (2, 9), (5, 20)]);
        assert_eq!(sent[..9], [0, 0xa9, 0x14, 1, 2, 12, 3, 5, 0]);
        let mut keys = [0; 18];
        (keys[0], keys[7], keys[17]) = (1, 2, 1 << 4);
        assert_eq!(sent[9..27], keys);
    }

    #[test]
    fn answers_are_told_from_others() {
        let sent = ask_switches(1, 43, 6);
        assert_eq!(sent[..7], [0, 0xa9, 0x12, 1, 172, 0, 24]);
        let mut heard = sent;
        heard[7..11].copy_from_slice(&[0x32, 0x43, 0x01, 0]);
        let got = switches(&sent, &heard).unwrap();
        assert_eq!((got.len(), got[0]), (6, [0x32, 0x43, 0x01, 0]));
        assert_eq!(switches(&ask_switches(1, 49, 6), &heard), None);
        assert_eq!(switches(&sent, &heard[..20]), None);
        let sent = save(2);
        let mut heard = sent;
        heard[3] = 0;
        assert_eq!(done(&sent, &heard), Some(true));
        heard[3] = 1;
        assert_eq!(done(&sent, &heard), Some(false));
        let sent = ask_keys(model(0x3434, 0x0e60).unwrap(), 2, 14, 14);
        // The third layer of 75 keys of two bytes, from the fifteenth key.
        assert_eq!(sent[..5], [0, 0x12, 1, 72, 28]);
        let mut heard = sent;
        heard[5..7].copy_from_slice(&[0, 4]);
        assert_eq!(keys(&sent, &heard).unwrap()[0], 4);
    }

    #[test]
    fn a_keyboard_laid_out_another_way_is_left_alone() {
        let model = model(0x3434, 0x0e60).unwrap();
        let sent = ask_info();
        let mut heard = sent;
        let size: u16 = 4 + 75 * 4 + 20 * 19 + 20 * 3 + 32;
        heard[3..9].copy_from_slice(&[1, 3, size as u8, (size >> 8) as u8, 20, 20]);
        let right = info(&sent, &heard).unwrap();
        assert!(right.is_of(model) && right.profile == 1);
        heard[5] += 1;
        assert!(!info(&sent, &heard).unwrap().is_of(model));
    }

    #[test]
    fn the_numbers_of_usb_find_their_key() {
        // A, 1, Enter, Space, F12, Delete, up, the numbers' Enter, Menu, right
        // Win.
        let pairs = [
            (0x04, 0x1e),
            (0x1e, 0x02),
            (0x28, 0x1c),
            (0x2c, 0x39),
            (0x45, 0x58),
            (0x4c, 0x153),
            (0x52, 0x148),
            (0x58, 0x11c),
            (0x65, 0x15d),
            (0xe7, 0x15c),
        ];
        for (meaning, key) in pairs {
            assert_eq!(drawn(meaning), Some(key), "{meaning:x}");
        }
        assert_eq!(drawn(0), None);
        assert_eq!(drawn(0x5220), None);
        let whole = rows(Size::Full, Shape::Iso);
        for meaning in 0x04..=0x65 {
            assert!(has(&whole, drawn(meaning).unwrap()), "{meaning:x}");
        }
    }
}
