//! A color for each key, on the keyboards of the maker that publishes how.

use crate::key_lights::{Report, echoed, report};

const FEATURES: u8 = 0xa2;
const COLORS: u8 = 0xa8;
const SAVE: u8 = 0x02;
const COUNT: u8 = 0x05;
const WHERE: u8 = 0x06;
const KIND: u8 = 0x07;
const SET_KIND: u8 = 0x08;
const GET: u8 = 0x09;
const SET: u8 = 0x0a;

/// Hue, saturation and value, one byte each. How bright they are is the same
/// for all the keys, so the last one is left as it is.
pub type Color = [u8; 3];

/// How many colors fit in a message.
pub const AT_ONCE: usize = 9;
/// The widest wiring a keyboard says the lights of.
pub const WIDEST: u8 = 24;

/// What the colors do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Still,
    Breathe,
    /// Only where a key was just pressed.
    Touch,
    Around,
    Wave,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Still,
        Kind::Breathe,
        Kind::Touch,
        Kind::Around,
        Kind::Wave,
    ];

    pub fn from_number(number: u8) -> Option<Kind> {
        Kind::ALL.get(usize::from(number)).copied()
    }
}

pub fn ask_features() -> Report {
    report(&[FEATURES])
}

/// Whether it has a color for each key.
pub fn features(sent: &Report, heard: &[u8]) -> Option<bool> {
    echoed(sent, heard, 1).map(|heard| heard[3] & 0x80 != 0)
}

pub fn ask_count() -> Report {
    report(&[COLORS, COUNT])
}

pub fn ask_kind() -> Report {
    report(&[COLORS, KIND])
}

/// The answer to one of the two above.
pub fn one(sent: &Report, heard: &[u8]) -> Option<u8> {
    echoed(sent, heard, 2).map(|heard| heard[4])
}

/// Which light each key of a row has.
pub fn ask_where(row: u8) -> Report {
    report(&[COLORS, WHERE, row, 0xff, 0xff, 0xff])
}

/// None for a key without one.
pub fn found(sent: &Report, heard: &[u8]) -> Option<[Option<u8>; WIDEST as usize]> {
    let heard = echoed(sent, heard, 2)?;
    let mut lights = [None; WIDEST as usize];
    for (light, number) in lights.iter_mut().zip(&heard[4..]) {
        *light = (*number != 0xff).then_some(*number);
    }
    Some(lights)
}

pub fn ask_colors(from: u8, count: u8) -> Report {
    report(&[COLORS, GET, from, count])
}

pub fn colors(sent: &Report, heard: &[u8]) -> Option<Vec<Color>> {
    let heard = echoed(sent, heard, 2)?;
    let colors = heard[4..].as_chunks().0;
    Some(colors[..usize::from(sent[4])].to_vec())
}

/// The messages that change what differs, near lights together.
pub fn tell_colors(now: &[Color], to: &[Color]) -> Vec<Report> {
    let mut all = Vec::new();
    for (place, (now, to)) in now.chunks(AT_ONCE).zip(to.chunks(AT_ONCE)).enumerate() {
        if now != to {
            let from = (place * AT_ONCE) as u8;
            let mut sent = report(&[COLORS, SET, from, to.len() as u8]);
            sent[5..5 + to.len() * 3].copy_from_slice(to.as_flattened());
            all.push(sent);
        }
    }
    all
}

pub fn tell_kind(kind: Kind) -> Report {
    report(&[COLORS, SET_KIND, kind as u8])
}

/// Keeps the colors when the keyboard is unplugged.
pub fn save() -> Report {
    report(&[COLORS, SAVE])
}

/// `None` when it is not the answer to `sent`; false when it said no.
pub fn done(sent: &Report, heard: &[u8]) -> Option<bool> {
    echoed(sent, heard, 2).map(|heard| heard[3] == 0)
}

/// For the list of the original values: the kind and the colors.
pub fn to_text(kind: Kind, colors: &[Color]) -> String {
    let mut text = format!("{}:", kind as u8);
    for byte in colors.as_flattened() {
        text += &format!("{byte:02x}");
    }
    text
}

pub fn from_text(text: &str) -> Option<(Kind, Vec<Color>)> {
    let (kind, colors) = text.split_once(':')?;
    let bytes: Option<Vec<u8>> = (0..colors.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(colors.get(at..at + 2)?, 16).ok())
        .collect();
    let bytes = bytes?;
    let (colors, []) = bytes.as_chunks() else {
        return None;
    };
    Some((Kind::from_number(kind.parse().ok()?)?, colors.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_differs_is_told() {
        let now = vec![[0, 255, 255]; 20];
        let mut to = now.clone();
        assert!(tell_colors(&now, &to).is_empty());
        to[19] = [80, 200, 255];
        let sent = tell_colors(&now, &to);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0][..5], [0, 0xa8, 0x0a, 18, 2]);
        assert_eq!(sent[0][5..11], [0, 255, 255, 80, 200, 255]);
        to[0] = [1, 2, 3];
        assert_eq!(tell_colors(&now, &to).len(), 2);
    }

    #[test]
    fn answers_say_where_the_lights_are() {
        let sent = ask_where(2);
        assert_eq!(sent[..7], [0, 0xa8, 6, 2, 0xff, 0xff, 0xff]);
        let mut heard = sent;
        heard[3..].fill(0xff);
        (heard[3], heard[4], heard[6]) = (0, 30, 31);
        let lights = found(&sent, &heard).unwrap();
        assert_eq!(lights[..3], [Some(30), None, Some(31)]);
        assert_eq!(lights.iter().flatten().count(), 2);
        let sent = ask_colors(9, 2);
        let mut heard = sent;
        heard[4..10].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
        assert_eq!(colors(&sent, &heard), Some(vec![[1, 2, 3], [4, 5, 6]]));
        assert_eq!(colors(&sent, &[0; 33]), None);
        assert_eq!(done(&save(), &save()), Some(true));
    }

    #[test]
    fn the_colors_come_back_from_the_originals() {
        let colors = vec![[0, 255, 128], [16, 0, 1]];
        let text = to_text(Kind::Touch, &colors);
        assert_eq!(text, "2:00ff80100001");
        assert_eq!(from_text(&text), Some((Kind::Touch, colors)));
        assert_eq!(from_text("9:00ff80"), None);
        assert_eq!(from_text("0:00ff8"), None);
    }
}
