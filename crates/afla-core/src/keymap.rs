//! What each key of a keyboard means, inside the keyboard itself: it stays so
//! on every PC. The messages are the ones of VIA, the same for every keyboard
//! it can set up.

use std::collections::{BTreeMap, BTreeSet};

use crate::board::FN;
use crate::input::{EXTENDED, Key, PAUSE};
use crate::key_lights::{Report, echoed, report};
use crate::macros::Button;
use crate::remap::{Does, Keys, MEDIA};

/// The place of a key in the wiring: row and column. A knob has two, one for
/// each way it turns: its number over `KNOB`, and 1 when it turns clockwise.
pub type Place = (u8, u8);

/// Over any row.
pub const KNOB: u8 = 0xe0;
/// How many knobs are looked for.
pub const KNOBS: u8 = 4;

const VERSION: u8 = 0x01;
const GET: u8 = 0x04;
const SET: u8 = 0x05;
const LAYERS: u8 = 0x11;
const MANY: u8 = 0x12;
const GET_KNOB: u8 = 0x14;
const SET_KNOB: u8 = 0x15;
/// Only of one maker.
const BASE: u8 = 0xa3;

/// Key of a layer that does what the one below does.
const BELOW: u16 = 0x0001;

pub fn ask_version() -> Report {
    report(&[VERSION])
}

pub fn version(sent: &Report, heard: &[u8]) -> Option<u16> {
    echoed(sent, heard, 1).map(|heard| u16::from_be_bytes([heard[2], heard[3]]))
}

/// How many sets of keys it has, one over the other.
pub fn ask_layers() -> Report {
    report(&[LAYERS])
}

/// Which set of keys is in use: some have one for each system.
pub fn ask_base() -> Report {
    report(&[BASE])
}

pub fn one(sent: &Report, heard: &[u8]) -> Option<u8> {
    echoed(sent, heard, 1).map(|heard| heard[2])
}

pub fn ask_key(layer: u8, (row, column): Place) -> Report {
    match row.checked_sub(KNOB) {
        Some(knob) => report(&[GET_KNOB, layer, knob, column]),
        None => report(&[GET, layer, row, column]),
    }
}

pub fn tell_key(layer: u8, (row, column): Place, code: u16) -> Report {
    let [high, low] = code.to_be_bytes();
    match row.checked_sub(KNOB) {
        Some(knob) => report(&[SET_KNOB, layer, knob, column, high, low]),
        None => report(&[SET, layer, row, column, high, low]),
    }
}

pub fn key(sent: &Report, heard: &[u8]) -> Option<u16> {
    echoed(sent, heard, 4).map(|heard| u16::from_be_bytes([heard[5], heard[6]]))
}

/// How many keys fit in an answer.
pub const AT_ONCE: u16 = 14;

/// The keys from the number `from`: layer by layer, each row by row.
pub fn ask_keys(from: u16, count: u16) -> Report {
    let [high, low] = (from * 2).to_be_bytes();
    report(&[MANY, high, low, count as u8 * 2])
}

pub fn keys(sent: &Report, heard: &[u8]) -> Option<Vec<u16>> {
    let heard = echoed(sent, heard, 4)?;
    let bytes = &heard[5..5 + usize::from(sent[4])];
    Some(
        (bytes
            .as_chunks()
            .0
            .iter()
            .map(|one| u16::from_be_bytes(*one)))
        .collect(),
    )
}

/// The widest and the tallest wiring looked for.
pub const WIDEST: u8 = 24;
pub const TALLEST: u8 = 16;

/// How many columns there are. A keyboard doesn't say it, but the same keys can
/// be asked one by one and all in a row: `all` in a row, `some` of the first
/// layer by their place. `None` when more than one answer is right.
pub fn columns(all: &[u16], some: &[(Place, u16)]) -> Option<u8> {
    only((2..=WIDEST).filter(|columns| {
        some.iter()
            .filter(|((_, column), _)| column < columns)
            .all(|((row, column), code)| {
                let at = usize::from(*row) * usize::from(*columns) + usize::from(*column);
                all.get(at) == Some(code)
            })
    }))
}

/// How many rows there are, from some keys of the layers over the first.
pub fn rows(all: &[u16], columns: u8, some: &[(u8, Place, u16)]) -> Option<u8> {
    only((1..=TALLEST).filter(|rows| {
        some.iter().all(|(layer, (row, column), code)| {
            let row = usize::from(*layer) * usize::from(*rows) + usize::from(*row);
            all.get(row * usize::from(columns) + usize::from(*column)) == Some(code)
        })
    }))
}

fn only(mut found: impl Iterator<Item = u8>) -> Option<u8> {
    found.next().filter(|_| found.next().is_none())
}

/// The numbers a keyboard gives to what a key does. Two of them changed once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Codes {
    old: bool,
}

/// What a key does, as this app can show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Means {
    Does(Does),
    /// While it is held the keys are the ones of another layer, as Fn.
    Layer(u8),
    /// The same as on the layer below.
    Below,
    /// Something only the keyboard knows, as its lights.
    Other(u16),
}

const CLICKS: [Button; 5] = [
    Button::Left,
    Button::Right,
    Button::Middle,
    Button::Back,
    Button::Forward,
];
/// In the order of `MEDIA`.
const MEDIA_CODES: [u16; 8] = [0xa9, 0xaa, 0xa8, 0xae, 0xab, 0xac, 0xad, 0xb2];

impl Codes {
    /// `None` for the first keyboards, which speak another way.
    pub fn of(version: u16) -> Option<Self> {
        (version >= 9).then_some(Self { old: version < 11 })
    }

    fn click(self) -> u16 {
        if self.old { 0xf4 } else { 0xd1 }
    }

    fn layer(self) -> u16 {
        if self.old { 0x5100 } else { 0x5220 }
    }

    pub fn means(self, code: u16) -> Means {
        let (clicks, layers) = (self.click(), self.layer());
        match code {
            0 => Means::Does(Does::Nothing),
            BELOW => Means::Below,
            code if (clicks..clicks + 5).contains(&code) => {
                Means::Does(Does::Click(CLICKS[usize::from(code - clicks)]))
            }
            code if (layers..layers + 32).contains(&code) => Means::Layer((code - layers) as u8),
            // A key with the ones held on the left; the right ones have a flag.
            0x0002..=0x0fff => match known(code & 0xff) {
                Some(key) => {
                    let held = |flag| code & flag != 0;
                    Means::Does(Does::Keys(Keys {
                        key,
                        ctrl: held(CTRL),
                        shift: held(SHIFT),
                        alt: held(ALT),
                        win: held(WIN),
                    }))
                }
                None => Means::Other(code),
            },
            code => Means::Other(code),
        }
    }

    pub fn code_of(self, means: Means) -> Option<u16> {
        match means {
            Means::Does(does) => self.code(does),
            Means::Layer(layer) => Some(self.layer() + u16::from(layer)),
            Means::Below => Some(BELOW),
            Means::Other(code) => Some(code),
        }
    }

    /// `None` for a key no keyboard has a number for.
    pub fn code(self, does: Does) -> Option<u16> {
        match does {
            Does::Nothing => Some(0),
            Does::Click(button) => {
                let at = CLICKS.iter().position(|one| *one == button)?;
                Some(self.click() + at as u16)
            }
            Does::Keys(keys) => {
                let held = [
                    (keys.ctrl, CTRL),
                    (keys.shift, SHIFT),
                    (keys.alt, ALT),
                    (keys.win, WIN),
                ];
                let held = held.into_iter().filter(|(held, _)| *held);
                let held = held.fold(0, |all, (_, flag)| all | flag);
                plain(keys.key).map(|code| code | held)
            }
        }
    }

    /// Which key of the drawing each place is, from what the places mean when
    /// nobody has changed them. Two places are never the same key.
    pub fn seats(self, base: impl IntoIterator<Item = (Place, u16)>) -> BTreeMap<Place, Key> {
        let mut taken = BTreeSet::new();
        base.into_iter()
            .filter_map(|(place, code)| {
                let key = match self.means(code) {
                    Means::Layer(_) => FN,
                    _ => drawn(code)?,
                };
                taken.insert(key).then_some((place, key))
            })
            .collect()
    }
}

const CTRL: u16 = 0x0100;
const SHIFT: u16 = 0x0200;
const ALT: u16 = 0x0400;
const WIN: u16 = 0x0800;

fn known(code: u16) -> Option<Key> {
    let media = MEDIA_CODES.iter().position(|one| *one == code);
    media.map(|at| MEDIA[at]).or_else(|| drawn(code))
}

/// The number of a key alone.
pub fn plain(key: Key) -> Option<u16> {
    let media = MEDIA.iter().position(|one| *one == key);
    media
        .map(|at| MEDIA_CODES[at])
        .or_else(|| (0x04..=0xe7).find(|code| drawn(*code) == Some(key)))
}

/// Everything the keys of a keyboard mean.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keymap {
    pub rows: u8,
    pub columns: u8,
    pub codes: Codes,
    /// The layer in use when nothing is held.
    pub base: u8,
    /// Every layer, row by row.
    pub layers: Vec<Vec<u16>>,
    /// What the knobs mean, on every layer.
    pub knobs: BTreeMap<(u8, Place), u16>,
}

impl Keymap {
    fn number(&self, (row, column): Place) -> usize {
        usize::from(row) * usize::from(self.columns) + usize::from(column)
    }

    pub fn at(&self, layer: u8, place: Place) -> Option<u16> {
        if place.0 >= KNOB {
            return self.knobs.get(&(layer, place)).copied();
        }
        let layer = self.layers.get(usize::from(layer))?;
        layer.get(self.number(place)).copied()
    }

    pub fn put(&mut self, layer: u8, place: Place, code: u16) {
        if let Some(one) = self.knobs.get_mut(&(layer, place)) {
            *one = code;
            return;
        }
        let at = self.number(place);
        let layer = self.layers.get_mut(usize::from(layer));
        if let Some(one) = layer.and_then(|layer| layer.get_mut(at)) {
            *one = code;
        }
    }

    /// The places where a key is: one that means something on some layer.
    pub fn places(&self) -> impl Iterator<Item = Place> {
        let columns = usize::from(self.columns);
        (0..usize::from(self.rows) * columns)
            .filter(|at| self.layers.iter().any(|layer| layer.get(*at) != Some(&0)))
            .map(move |at| ((at / columns) as u8, (at % columns) as u8))
            .chain((self.knobs.keys()).filter_map(|(layer, place)| (*layer == 0).then_some(*place)))
    }

    /// The layer of the first key that opens one, as Fn does.
    pub fn over(&self) -> Option<u8> {
        self.places()
            .find_map(|place| match self.codes.means(self.at(self.base, place)?) {
                Means::Layer(layer) if usize::from(layer) < self.layers.len() => Some(layer),
                _ => None,
            })
    }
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
    use crate::board::{Shape, Size, has, rows as drawing};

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
        let whole = drawing(Size::Full, Shape::Iso);
        for meaning in 0x04..=0x65 {
            assert!(has(&whole, drawn(meaning).unwrap()), "{meaning:x}");
        }
    }

    /// Four layers of three rows of five: the third is the one in use.
    fn small() -> Keymap {
        let codes = Codes::of(12).unwrap();
        let base = [
            0x29, 0x1e, 0x1f, 0x20, 0x2a, 0x2b, 0x14, 0x1a, 0x08, 0, 0xe0, 0xe3, 0x2c, 0x5223, 0x4c,
        ];
        let over = [
            BELOW, 0x3a, 0x3b, 0x3c, 0x7820, BELOW, BELOW, 0xd1, BELOW, 0, BELOW, BELOW, BELOW,
            BELOW, 0x0149,
        ];
        let mut mac = base;
        mac[11] = 0xe2;
        Keymap {
            rows: 3,
            columns: 5,
            codes,
            base: 2,
            layers: vec![mac.into(), over.into(), base.into(), over.into()],
            knobs: BTreeMap::new(),
        }
    }

    #[test]
    fn the_wiring_is_the_only_one_that_fits() {
        let one = small();
        let all: Vec<u16> = one.layers.concat();
        let first = [(0, 0), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1)];
        let first: Vec<_> = first
            .into_iter()
            .map(|place| (place, one.at(0, place).unwrap()))
            .collect();
        assert_eq!(columns(&all, &first), Some(5));
        let others: Vec<_> = (1..4)
            .flat_map(|layer| (0..5).map(move |column| (layer, (0, column))))
            .map(|(layer, place)| (layer, place, one.at(layer, place).unwrap()))
            .collect();
        assert_eq!(rows(&all, 5, &others), Some(3));
        // A keyboard that means nothing yet doesn't say how it is made.
        let empty = [((1, 0), 0), ((2, 1), 0)];
        assert_eq!(columns(&[0; 60], &empty), None);
        // One that answers something else is left alone.
        assert_eq!(columns(&all, &[((1, 0), 0x99)]), None);
    }

    #[test]
    fn a_keymap_knows_its_keys_and_its_fn() {
        let mut one = small();
        assert_eq!(one.places().count(), 14);
        assert_eq!(one.over(), Some(3));
        let base = |map: &Keymap| -> Vec<_> {
            (map.places().map(|place| (place, map.at(2, place).unwrap()))).collect()
        };
        let seats = one.codes.seats(base(&one));
        assert_eq!(seats[&(0, 0)], 0x01);
        assert_eq!(seats[&(2, 3)], FN);
        // Two places that do the same are not the same key.
        one.put(2, (0, 0), 0x2b);
        let seats = one.codes.seats(base(&one));
        assert_eq!(
            (seats.get(&(0, 0)), seats.get(&(1, 0))),
            (Some(&0x0f), None)
        );
        assert_eq!(one.at(4, (0, 0)), None);
        assert_eq!(one.at(0, (3, 0)), None);
        let turned = (KNOB, 1);
        one.knobs.insert((0, turned), 0xa9);
        one.knobs.insert((2, turned), 0xa9);
        one.put(2, turned, 0xaa);
        assert_eq!((one.at(2, turned), one.places().count()), (Some(0xaa), 15));
        assert_eq!(one.places().last(), Some(turned));
        assert_eq!(ask_key(2, turned)[..5], [0, 0x14, 2, 0, 1]);
        assert_eq!(tell_key(2, turned, 0x1ff)[..7], [0, 0x15, 2, 0, 1, 1, 0xff]);
    }

    #[test]
    fn what_a_key_does_goes_there_and_back() {
        let (new, old) = (Codes::of(12).unwrap(), Codes::of(9).unwrap());
        assert_eq!(Codes::of(8), None);
        let with = Keys {
            ctrl: true,
            shift: true,
            ..Keys::alone(0x2e)
        };
        let all = [
            (Does::Nothing, 0),
            (Does::Keys(with), 0x0306),
            (Does::Keys(Keys::alone(0x15b)), 0xe3),
            (Does::Keys(Keys::alone(MEDIA[0])), 0xa9),
            (Does::Keys(Keys::alone(PAUSE)), 0x48),
        ];
        for codes in [new, old] {
            for (does, code) in all {
                assert_eq!(codes.code(does), Some(code), "{does:?}");
                assert_eq!(codes.means(code), Means::Does(does));
            }
        }
        let click = Does::Click(Button::Back);
        assert_eq!((new.code(click), old.code(click)), (Some(0xd4), Some(0xf7)));
        assert_eq!(old.means(0xf7), Means::Does(click));
        assert_eq!(
            (new.means(0x5223), old.means(0x5103)),
            (Means::Layer(3), Means::Layer(3))
        );
        assert_eq!(new.means(BELOW), Means::Below);
        assert_eq!(new.means(0x7820), Means::Other(0x7820));
        assert_eq!(new.means(0x1104), Means::Other(0x1104));
        assert_eq!(new.code(Does::Keys(Keys::alone(0x73))), None);
    }

    #[test]
    fn messages_are_the_ones_of_via() {
        assert_eq!(tell_key(2, (3, 1), 0x0106)[..7], [0, 5, 2, 3, 1, 1, 6]);
        let sent = ask_key(2, (3, 1));
        let mut heard = sent;
        heard[5..7].copy_from_slice(&[1, 6]);
        assert_eq!(key(&sent, &heard), Some(0x0106));
        assert_eq!(key(&ask_key(2, (3, 2)), &heard), None);
        let sent = ask_keys(85, 14);
        assert_eq!(sent[..5], [0, 0x12, 0, 170, 28]);
        let mut heard = sent;
        heard[5..7].copy_from_slice(&[0, 4]);
        assert_eq!(keys(&sent, &heard).unwrap()[0], 4);
        let mut heard = ask_version();
        heard[3] = 12;
        assert_eq!(version(&ask_version(), &heard), Some(12));
    }
}
