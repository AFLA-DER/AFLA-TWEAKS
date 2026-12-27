//! The drawn keyboard: which keys it has, where they are and how big.

use serde::{Deserialize, Serialize};

use crate::input::{ESC, Key, PAUSE};

/// How much of a whole keyboard there is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Size {
    #[default]
    #[serde(rename = "100")]
    Full,
    #[serde(rename = "96")]
    Compact,
    #[serde(rename = "80")]
    NoNumbers,
    #[serde(rename = "75")]
    SeventyFive,
    #[serde(rename = "65")]
    SixtyFive,
    #[serde(rename = "60")]
    Sixty,
}

impl Size {
    pub const ALL: [Size; 6] = [
        Size::Full,
        Size::Compact,
        Size::NoNumbers,
        Size::SeventyFive,
        Size::SixtyFive,
        Size::Sixty,
    ];

    pub fn percent(self) -> u8 {
        match self {
            Size::Full => 100,
            Size::Compact => 96,
            Size::NoNumbers => 80,
            Size::SeventyFive => 75,
            Size::SixtyFive => 65,
            Size::Sixty => 60,
        }
    }
}

/// The Enter key: two rows high in Europe, one row and wide in America.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Iso,
    Ansi,
}

/// The keyboard the page draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    /// The number of a Windows layout; `None` follows the one in use.
    pub layout: Option<u32>,
    pub size: Size,
    /// `None`: the usual one for the layout.
    pub shape: Option<Shape>,
    /// `None`: what the app can tell by itself.
    pub kind: Option<Switches>,
}

/// What is under the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Switches {
    Mechanical,
    /// Hall effect: the key says how far down it is.
    Magnetic,
    /// Rubber domes and laptops.
    Other,
}

impl Switches {
    /// What the keyboards are, by the names they give themselves; `None` when
    /// they don't tell. The one of a laptop has no name worth a look.
    pub fn told(names: &[String], laptop: bool) -> Option<Self> {
        /// Makers and models with magnetic switches only.
        const MAGNETIC: [&str; 12] = [
            "wooting",
            "drunkdeer",
            "apex pro",
            "huntsman v3",
            "analog",
            "hall effect",
            "magnetic",
            "rapid trigger",
            "hfx",
            "tmr",
            "falcata",
            "melgeek made68",
        ];
        const MECHANICAL: [&str; 9] = [
            "mechanical",
            "keychron",
            "ducky",
            "filco",
            "varmilo",
            "leopold",
            "akko",
            "vulcan",
            "blackwidow",
        ];
        const OTHER: [&str; 4] = ["membrane", "k120", "k380", "mx keys"];
        let of = |name: &String| {
            let low = name.to_lowercase();
            let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
            // "K2 HE", "60HE": the usual mark of the Hall effect.
            let marked = (low.split(|letter: char| !letter.is_alphanumeric())).any(|word| {
                let number = word.strip_suffix("he");
                number.is_some_and(|number| number.chars().all(|one| one.is_ascii_digit()))
            });
            if marked || has(&MAGNETIC) {
                Some(Self::Magnetic)
            } else if has(&MECHANICAL) {
                Some(Self::Mechanical)
            } else {
                has(&OTHER).then_some(Self::Other)
            }
        };
        let mut others = names.iter().filter(|name| !of_laptop(name)).peekable();
        match others.peek() {
            None => laptop.then_some(Self::Other),
            Some(_) => others.find_map(of),
        }
    }
}

/// The keyboard of a laptop that says a name: the chip under it, not a model.
pub fn of_laptop(name: &str) -> bool {
    ["n-key device", "ite device"].contains(&name.to_lowercase().as_str())
}

impl Board {
    /// The shape drawn with this layout. American ones are wide.
    pub fn shape(&self, layout: u32) -> Shape {
        self.shape.unwrap_or(match layout & 0xffff {
            0x0409 => Shape::Ansi,
            _ => Shape::Iso,
        })
    }
}

/// The key and its width; key 0 is a gap.
pub type Row = Vec<(Key, f32)>;

/// The Fn key of a small keyboard, which keeps it for itself: Windows never
/// hears it.
pub const FN: Key = 0x7ff;

/// The keys a rectangle touches, by two opposite corners of it: how many keys
/// from the left and how many rows from the top.
pub fn touched(rows: &[Row], from: (f32, f32), to: (f32, f32)) -> Vec<Key> {
    let (left, right) = (from.0.min(to.0), from.0.max(to.0));
    let (top, bottom) = (from.1.min(to.1), from.1.max(to.1));
    let mut all = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let mut x = 0.;
        for (key, width) in row {
            let (start, end) = (x, x + width);
            x = end;
            let at = at as f32;
            let (first, last) = match cap(*key, *width) {
                Cap::Plain => (at, at + 1.),
                Cap::Tall => (at, at + 2.),
                Cap::Enter => (at - 1., at + 1.),
            };
            let inside = left < end && right > start && top < last && bottom > first;
            if *key != 0 && inside {
                all.push(*key);
            }
        }
    }
    all
}

/// How a key is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Plain,
    /// It goes on in the row below: the numbers' + and Enter.
    Tall,
    /// The European Enter: it starts in the row above, where it is wider.
    Enter,
}

pub fn cap(key: Key, width: f32) -> Cap {
    match key {
        0x4e | 0x11c => Cap::Tall,
        0x1c if width < 2. => Cap::Enter,
        _ => Cap::Plain,
    }
}

/// The rows from the top; all as wide as `width`.
pub fn rows(size: Size, shape: Shape) -> Vec<Row> {
    let iso = shape == Shape::Iso;
    let small = matches!(size, Size::Sixty | Size::SixtyFive);
    // Arrows squeezed under a short right Shift.
    let squeezed = matches!(size, Size::Compact | Size::SeventyFive | Size::SixtyFive);
    let ones = |keys: &[Key]| keys.iter().map(|key| (*key, 1.)).collect::<Row>();
    let run = |from: Key, to: Key| (from..=to).map(|key| (key, 1.)).collect::<Row>();

    let mut functions: Row = vec![(ESC, 1.)];
    if squeezed {
        functions.extend(run(0x3b, 0x44));
        functions.extend(ones(&[0x57, 0x58]));
    } else {
        functions.push((0, 1.));
        functions.extend(run(0x3b, 0x3e));
        functions.push((0, 0.5));
        functions.extend(run(0x3f, 0x42));
        functions.push((0, 0.5));
        functions.extend(ones(&[0x43, 0x44, 0x57, 0x58]));
    }

    // Without the row above, Esc takes the place of the first key.
    let mut numbers = vec![(if small { ESC } else { 0x29 }, 1.)];
    numbers.extend(run(0x02, 0x0d));
    numbers.push((0x0e, 2.));

    let mut top = vec![(0x0f, 1.5)];
    top.extend(run(0x10, 0x1b));
    top.push((if iso { 0 } else { 0x2b }, 1.5));

    let mut home = vec![(0x3a, 1.75)];
    home.extend(run(0x1e, 0x28));
    if iso {
        home.extend([(0x2b, 1.), (0x1c, 1.25)]);
    } else {
        home.push((0x1c, 2.25));
    }

    let mut low = if iso {
        vec![(0x2a, 1.25), (0x56, 1.)]
    } else {
        vec![(0x2a, 2.25)]
    };
    low.extend(run(0x2c, 0x35));
    let mut last: Row = vec![(0x1d, 1.25), (0x15b, 1.25), (0x38, 1.25), (0x39, 6.25)];
    if squeezed {
        low.extend([(0x36, 1.75), (0x148, 1.)]);
        last.extend(ones(&[0x138, 0x11d, FN, 0x14b, 0x150, 0x14d]));
    } else {
        low.push((0x36, 2.75));
        last.extend([(0x138, 1.25), (0x15c, 1.25), (0x15d, 1.25), (0x11d, 1.25)]);
    }

    let mut rows = vec![functions, numbers, top, home, low, last];
    let gap = (0, 0.5);
    match size {
        Size::Full | Size::NoNumbers => {
            for (row, more) in rows.iter_mut().zip([
                ones(&[0x137, 0x46, PAUSE]),
                ones(&[0x152, 0x147, 0x149]),
                ones(&[0x153, 0x14f, 0x151]),
                vec![(0, 3.)],
                ones(&[0, 0x148, 0]),
                ones(&[0x14b, 0x150, 0x14d]),
            ]) {
                row.push(gap);
                row.extend(more);
            }
            if size == Size::Full {
                for (row, more) in rows.iter_mut().zip([
                    vec![(0, 4.)],
                    ones(&[0x45, 0x135, 0x37, 0x4a]),
                    ones(&[0x47, 0x48, 0x49, 0x4e]),
                    ones(&[0x4b, 0x4c, 0x4d, 0]),
                    ones(&[0x4f, 0x50, 0x51, 0x11c]),
                    vec![(0x52, 2.), (0x53, 1.), (0, 1.)],
                ]) {
                    row.push(gap);
                    row.extend(more);
                }
            }
        }
        Size::Compact => {
            for (row, more) in rows.iter_mut().zip([
                ones(&[0x152, 0x153, 0x147, 0x14f, 0x149, 0x151]),
                ones(&[0x45, 0x135, 0x37, 0x4a]),
                ones(&[0x47, 0x48, 0x49, 0x4e]),
                ones(&[0x4b, 0x4c, 0x4d, 0]),
                ones(&[0x4f, 0x50, 0x51, 0x11c]),
                ones(&[0x52, 0x53, 0]),
            ]) {
                row.extend(more);
            }
        }
        Size::SeventyFive => {
            for (row, more) in rows.iter_mut().zip([
                ones(&[0x137, 0x153, 0x152]),
                ones(&[0x147]),
                ones(&[0x149]),
                ones(&[0x151]),
                ones(&[0x14f]),
                vec![],
            ]) {
                row.extend(more);
            }
        }
        Size::SixtyFive => {
            for (row, key) in rows.iter_mut().skip(1).zip([0x153, 0x149, 0x151, 0x14f]) {
                row.push((key, 1.));
            }
        }
        Size::Sixty => {}
    }
    if small {
        rows.remove(0);
    }
    rows
}

/// How wide the drawing is, in keys.
pub fn width(rows: &[Row]) -> f32 {
    rows.iter()
        .map(|row| row.iter().map(|(_, width)| width).sum())
        .fold(0., f32::max)
}

pub fn has(rows: &[Row], key: Key) -> bool {
    rows.iter().flatten().any(|(one, _)| *one == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn a_keyboard_tells_its_switches_by_its_name() {
        let told = |name: &str| Switches::told(&[name.into()], true);
        for name in [
            "Keychron K2 HE",
            "DrunkDeer A75",
            "NuPhy Field75 HE",
            "60HE+",
        ] {
            assert_eq!(told(name), Some(Switches::Magnetic), "{name}");
        }
        assert_eq!(told("Keychron K8 Pro"), Some(Switches::Mechanical));
        assert_eq!(told("Logitech K120"), Some(Switches::Other));
        // Nothing in the name says it: the user does.
        assert_eq!(told("The USB Keyboard"), None);
        assert_eq!(Switches::told(&[], true), Some(Switches::Other));
        assert_eq!(told("N-KEY Device"), Some(Switches::Other));
        assert_eq!(Switches::told(&[], false), None);
    }

    #[test]
    fn a_rectangle_touches_keys() {
        let rows = rows(Size::Sixty, Shape::Iso);
        let whole = touched(&rows, (0., 0.), (99., 9.));
        let keys = rows.iter().flatten().filter(|(key, _)| *key != 0);
        assert_eq!(whole.len(), keys.count());
        // Tab is one and a half wide: Q W E, and A S D under them.
        let moves = touched(&rows, (4.2, 2.8), (1.9, 1.3));
        assert_eq!(moves, [0x10, 0x11, 0x12, 0x1e, 0x1f, 0x20]);
        // The European Enter starts in the row above its own.
        let enter = touched(&rows, (14.5, 1.2), (14.6, 1.4));
        assert_eq!(enter, [0x1c]);
    }

    #[test]
    fn every_keyboard_is_even_and_has_each_key_once() {
        for (size, keys, wide) in [
            (Size::Full, 105, 23.),
            (Size::Compact, 101, 19.),
            (Size::NoNumbers, 88, 18.5),
            (Size::SeventyFive, 85, 16.),
            (Size::SixtyFive, 69, 16.),
            (Size::Sixty, 62, 15.),
        ] {
            for shape in [Shape::Iso, Shape::Ansi] {
                let rows = rows(size, shape);
                for row in &rows {
                    let sum: f32 = row.iter().map(|(_, width)| width).sum();
                    assert_eq!(sum, wide, "{size:?} {shape:?} {row:x?}");
                }
                assert_eq!(width(&rows), wide);
                let all: Vec<Key> = rows
                    .iter()
                    .flatten()
                    .map(|(key, _)| *key)
                    .filter(|key| *key != 0)
                    .collect();
                assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len());
                // The wide shape has one key less, beside the left Shift.
                let expected = keys - usize::from(shape == Shape::Ansi);
                assert_eq!(all.len(), expected, "{size:?} {shape:?}");
                assert_eq!(has(&rows, 0x56), shape == Shape::Iso);
            }
        }
    }

    /// What a key covers besides its own place is a gap.
    #[test]
    fn a_key_of_two_rows_has_room_for_both() {
        let gap = |row: &Row, from: f32, to: f32| {
            let mut left = 0.;
            row.iter().any(|(key, width)| {
                let here = left;
                left += width;
                *key == 0 && here <= from && to <= left
            })
        };
        for size in Size::ALL {
            for shape in [Shape::Iso, Shape::Ansi] {
                let rows = rows(size, shape);
                for (at, row) in rows.iter().enumerate() {
                    let mut left = 0.;
                    for (key, width) in row {
                        let right = left + width;
                        match cap(*key, *width) {
                            Cap::Plain => {}
                            Cap::Tall => assert!(gap(&rows[at + 1], left, right), "{size:?}"),
                            Cap::Enter => {
                                assert!(gap(&rows[at - 1], left - 0.25, right), "{size:?}");
                            }
                        }
                        left = right;
                    }
                }
            }
        }
    }

    #[test]
    fn a_smaller_one_loses_the_side_keys() {
        assert!(!has(&rows(Size::NoNumbers, Shape::Iso), 0x4f));
        assert!(has(&rows(Size::NoNumbers, Shape::Iso), 0x148));
        assert!(!has(&rows(Size::Sixty, Shape::Iso), 0x148));
        assert!(!has(&rows(Size::Sixty, Shape::Iso), 0x3b));
        assert!(has(&rows(Size::Sixty, Shape::Iso), ESC));
    }

    #[test]
    fn the_shape_follows_the_layout_until_it_is_chosen() {
        let mut board = Board::default();
        assert_eq!(board.shape(0x0410), Shape::Iso);
        assert_eq!(board.shape(0x0002_0409), Shape::Ansi);
        board.shape = Some(Shape::Iso);
        assert_eq!(board.shape(0x0409), Shape::Iso);
        let text = serde_json::to_string(&board).unwrap();
        assert_eq!(serde_json::from_str::<Board>(&text).unwrap(), board);
    }
}
