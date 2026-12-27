//! Keyboards that VIA can set up: what each key means inside them, and what
//! one maker's let change of themselves.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use afla_core::board::Size;
use afla_core::key_inside::{self, Inside, MAKERS, Now};
use afla_core::key_lights::{Report, VIA_REPORT, VIA_USAGE};
use afla_core::keymap::*;
use afla_core::magnetic;

use crate::hid::{self, Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(250);

/// One conversation at a time: an answer doesn't say whom it is for.
pub(crate) fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|held| held.into_inner())
}

/// The maker's number and the model's.
pub(crate) fn id(part: &Part) -> String {
    format!("{:04x}-{:04x}", part.vendor, part.product)
}

pub(crate) fn is_via(part: &Part) -> bool {
    part.usage == VIA_USAGE
        && usize::from(part.lengths.output) == VIA_REPORT
        && usize::from(part.lengths.input) == VIA_REPORT
}

/// Who answers a message: a keyboard, or a made-up one in the tests.
pub(crate) trait Answers {
    /// The first report that `is` the answer.
    fn hear(&self, sent: &Report, is: &dyn Fn(&[u8]) -> bool) -> Result<Report, Trouble>;
}

impl Answers for Talk {
    fn hear(&self, sent: &Report, is: &dyn Fn(&[u8]) -> bool) -> Result<Report, Trouble> {
        self.ask(sent, WITHIN, |heard| {
            heard.first_chunk().filter(|heard| is(&heard[..])).copied()
        })
    }
}

/// Sends a message and reads its own answer.
pub(crate) fn say<T>(
    who: &dyn Answers,
    sent: Report,
    answer: impl Fn(&Report, &[u8]) -> Option<T>,
) -> Result<T, Trouble> {
    // A keyboard that doesn't know the message sends it back marked so.
    let unknown = |heard: &[u8]| heard[1] == 0xff && heard[3..] == sent[3..];
    let heard = who.hear(&sent, &|heard| {
        unknown(heard) || answer(&sent, heard).is_some()
    })?;
    answer(&sent, &heard).ok_or(Trouble::Refused)
}

/// The same for a message that can be turned down.
pub(crate) fn tell(
    who: &dyn Answers,
    sent: Report,
    done: impl Fn(&Report, &[u8]) -> Option<bool>,
) -> Result<(), Trouble> {
    match say(who, sent, done)? {
        true => Ok(()),
        false => Err(Trouble::Refused),
    }
}

/// A keyboard whose keys can change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    pub name: String,
    pub id: String,
    pub keymap: Keymap,
    /// How much of a whole keyboard it is, for the models this app knows.
    pub size: Option<Size>,
    pub inside: BTreeMap<Inside, Now>,
}

pub fn boards() -> Vec<Board> {
    let _one = alone();
    let mut all: Vec<Board> = Vec::new();
    for part in hid::parts().iter().filter(|part| is_via(part)) {
        let id = id(part);
        if all.iter().any(|board| board.id == id) {
            continue;
        }
        let Ok(talk) = part.talk() else {
            continue;
        };
        if let Ok(keymap) = keymap(&talk, part.vendor, part.product) {
            let name = part.open_shared().map(|open| open.names().0);
            all.push(Board {
                name: name.unwrap_or_default(),
                id,
                keymap,
                size: magnetic::model(part.vendor, part.product).map(|model| model.size),
                inside: inside(&talk, part.vendor),
            });
        }
    }
    all
}

/// Everything the keys mean, when it is clear how they are wired.
pub(crate) fn keymap(who: &dyn Answers, maker: u16, model: u16) -> Result<Keymap, Trouble> {
    const MOST: u8 = 32;
    let codes = Codes::of(say(who, ask_version(), version)?).ok_or(Trouble::Refused)?;
    let layers = say(who, ask_layers(), one)?;
    if !(1..=MOST).contains(&layers) {
        return Err(Trouble::Refused);
    }
    let (rows, columns) = match magnetic::model(maker, model) {
        Some(model) => (model.rows, model.columns),
        None => wiring(who, layers)?,
    };
    // These have a switch with a set of keys for each system.
    const WINDOWS: u8 = 2;
    let base = if MAKERS.contains(&maker) {
        say(who, ask_base(), one).unwrap_or(WINDOWS)
    } else {
        0
    };
    let size = usize::from(rows) * usize::from(columns);
    let all = in_a_row(who, size * usize::from(layers))?;
    let knobs = knobs(who, layers);
    Ok(Keymap {
        rows,
        columns,
        codes,
        base: if base < layers { base } else { 0 },
        layers: all.chunks(size).map(<[u16]>::to_vec).collect(),
        knobs,
    })
}

/// What the knobs mean. A knob that isn't there means nothing on any layer.
fn knobs(who: &dyn Answers, layers: u8) -> BTreeMap<(u8, Place), u16> {
    let mut all = BTreeMap::new();
    for knob in KNOB..KNOB + KNOBS {
        let mut one = Vec::new();
        for layer in 0..layers {
            for way in 0..2 {
                let at = (layer, (knob, way));
                // A keyboard without knobs doesn't know the question.
                let Ok(code) = say(who, ask_key(at.0, at.1), key) else {
                    return all;
                };
                one.push((at, code));
            }
        }
        if one.iter().all(|(_, code)| *code == 0) {
            break;
        }
        all.extend(one);
    }
    all
}

/// The first `count` keys, layer by layer.
fn in_a_row(who: &dyn Answers, count: usize) -> Result<Vec<u16>, Trouble> {
    let count = u16::try_from(count).map_err(|_| Trouble::Refused)?;
    let mut all = Vec::with_capacity(count.into());
    for from in (0..count).step_by(AT_ONCE.into()) {
        all.extend(say(who, ask_keys(from, AT_ONCE.min(count - from)), keys)?);
    }
    Ok(all)
}

/// How many rows and columns there are: the keyboard doesn't say it, but only
/// one answer fits the keys asked by their place.
fn wiring(who: &dyn Answers, layers: u8) -> Result<(u8, u8), Trouble> {
    /// Enough of them to tell.
    const COLUMNS: u8 = 8;
    const LAYERS: u8 = 4;
    let by_place = |layer, place| say(who, ask_key(layer, place), key);
    let all = in_a_row(who, usize::from(WIDEST) * 3)?;
    let mut some = Vec::new();
    for row in 1..3 {
        for column in 0..COLUMNS {
            some.push(((row, column), by_place(0, (row, column))?));
        }
    }
    let columns = columns(&all, &some).ok_or(Trouble::Refused)?;
    let layers = layers.min(LAYERS);
    let most = usize::from(layers) * usize::from(TALLEST) * usize::from(columns);
    let all = in_a_row(who, most)?;
    let mut some = Vec::new();
    for layer in 1..layers {
        for (row, column) in (0..3).flat_map(|row| (0..columns).map(move |column| (row, column))) {
            some.push((layer, (row, column), by_place(layer, (row, column))?));
        }
    }
    let rows = rows(&all, columns, &some).ok_or(Trouble::Refused)?;
    Ok((rows, columns))
}

fn open(id: &str) -> Result<Talk, Trouble> {
    (hid::parts().iter())
        .find(|part| is_via(part) && self::id(part) == id)
        .ok_or(Trouble::Asleep)?
        .talk()
}

/// Changes what a key means and reads it again. The keyboard keeps it.
pub fn change(id: &str, layer: u8, place: Place, code: u16) -> Result<(), Trouble> {
    let _one = alone();
    change_on(&open(id)?, layer, place, code)
}

fn change_on(who: &dyn Answers, layer: u8, place: Place, code: u16) -> Result<(), Trouble> {
    say(who, tell_key(layer, place, code), key)?;
    if say(who, ask_key(layer, place), key)? == code {
        Ok(())
    } else {
        Err(Trouble::Refused)
    }
}

fn inside(who: &dyn Answers, maker: u16) -> BTreeMap<Inside, Now> {
    if !MAKERS.contains(&maker) {
        return BTreeMap::new();
    }
    let has = say(who, key_inside::ask_what(), key_inside::what).unwrap_or_default();
    has.into_iter()
        .filter_map(|one| Some((one, inside_now(who, one).ok()?)))
        .collect()
}

fn inside_now(who: &dyn Answers, one: Inside) -> Result<Now, Trouble> {
    say(who, key_inside::ask(one), |sent, heard| {
        key_inside::now(one, sent, heard)
    })?
    .map_err(|()| Trouble::Refused)
}

/// Changes one of these and reads it again.
pub fn change_inside(id: &str, one: Inside, to: u32) -> Result<(), Trouble> {
    /// Some leave the PC and come back, to speak at another pace.
    const BACK: Duration = Duration::from_millis(300);
    const TIMES: usize = 10;
    let _one = alone();
    let talk = open(id)?;
    let now = inside_now(&talk, one)?;
    match tell(&talk, key_inside::tell(one, now, to), key_inside::done) {
        Err(Trouble::Refused) => return Err(Trouble::Refused),
        // It may have gone before answering.
        _ => drop(talk),
    }
    for _ in 0..TIMES {
        if let Ok(now) = open(id).and_then(|talk| inside_now(&talk, one)) {
            return if now.value == to {
                Ok(())
            } else {
                Err(Trouble::Refused)
            };
        }
        std::thread::sleep(BACK);
    }
    Err(Trouble::Asleep)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// A keyboard that keeps its keys as the public firmware does.
    struct Fake {
        rows: usize,
        columns: usize,
        version: u8,
        keys: RefCell<Vec<u16>>,
        knob: RefCell<BTreeMap<[u8; 2], u16>>,
    }

    impl Fake {
        const LAYERS: usize = 4;

        /// Letters on the first layer, a few keys on the others.
        fn new(rows: usize, columns: usize) -> Self {
            let keys = (0..Self::LAYERS * rows * columns)
                .map(|at| match at / (rows * columns) {
                    0 | 2 => 4 + (at % 90) as u16,
                    _ if at % 7 == 3 => 0x7800 + at as u16,
                    _ => 1,
                })
                .collect();
            Self {
                rows,
                columns,
                version: 12,
                keys: RefCell::new(keys),
                knob: RefCell::default(),
            }
        }
    }

    impl Answers for Fake {
        fn hear(&self, sent: &Report, is: &dyn Fn(&[u8]) -> bool) -> Result<Report, Trouble> {
            let mut heard = *sent;
            let mut keys = self.keys.borrow_mut();
            let at = |heard: &Report| {
                let [layer, row, column] = [heard[2], heard[3], heard[4]].map(usize::from);
                (row < self.rows && column < self.columns)
                    .then(|| (layer * self.rows + row) * self.columns + column)
            };
            match heard[1] {
                1 => heard[3] = self.version,
                4 => {
                    let code = at(&heard).map_or(0, |at| keys[at]);
                    heard[5..7].copy_from_slice(&code.to_be_bytes());
                }
                5 => {
                    if let Some(at) = at(&heard) {
                        keys[at] = u16::from_be_bytes([heard[5], heard[6]]);
                    }
                }
                0x11 => heard[2] = Self::LAYERS as u8,
                0x12 => {
                    let from = usize::from(u16::from_be_bytes([heard[2], heard[3]])) / 2;
                    for at in 0..usize::from(heard[4]) / 2 {
                        let code = keys.get(from + at).copied().unwrap_or(0);
                        heard[5 + at * 2..7 + at * 2].copy_from_slice(&code.to_be_bytes());
                    }
                }
                0x14 | 0x15 if !self.knob.borrow().is_empty() => {
                    let mut knob = self.knob.borrow_mut();
                    let at = [heard[2], heard[4]];
                    match knob.get_mut(&at).filter(|_| heard[3] == 0) {
                        Some(code) if heard[1] == 0x15 => {
                            *code = u16::from_be_bytes([heard[5], heard[6]]);
                        }
                        code => {
                            let code = code.map_or(0, |code| *code);
                            heard[5..7].copy_from_slice(&code.to_be_bytes());
                        }
                    }
                }
                _ => heard[1] = 0xff,
            }
            if is(&heard) {
                Ok(heard)
            } else {
                Err(Trouble::Asleep)
            }
        }
    }

    #[test]
    fn a_keyboard_says_how_it_is_wired() {
        for (rows, columns) in [(5, 15), (6, 17), (6, 21), (4, 12), (10, 8)] {
            let fake = Fake::new(rows, columns);
            let map = keymap(&fake, 0x1234, 1).unwrap();
            let wired = (usize::from(map.rows), usize::from(map.columns));
            assert_eq!(wired, (rows, columns));
            assert_eq!((map.layers.len(), map.base), (4, 0));
            assert_eq!(map.layers.concat(), *fake.keys.borrow());
        }
        // The same keys everywhere: nobody can tell.
        let fake = Fake::new(5, 15);
        fake.keys.borrow_mut().fill(4);
        assert_eq!(keymap(&fake, 0x1234, 1), Err(Trouble::Refused));
        let mut fake = Fake::new(5, 15);
        fake.version = 7;
        assert_eq!(keymap(&fake, 0x1234, 1), Err(Trouble::Refused));
    }

    #[test]
    fn the_windows_keys_are_the_third_set_when_it_does_not_say() {
        let fake = Fake::new(6, 17);
        assert_eq!(keymap(&fake, MAKERS[0], 1).unwrap().base, 2);
        assert!(inside(&fake, MAKERS[0]).is_empty());
    }

    #[test]
    fn a_change_is_read_again() {
        let fake = Fake::new(5, 15);
        assert_eq!(change_on(&fake, 2, (1, 2), 0x0106), Ok(()));
        assert_eq!(keymap(&fake, 1, 1).unwrap().at(2, (1, 2)), Some(0x0106));
        // A place it doesn't have.
        let nowhere = change_on(&fake, 2, (5, 2), 0x0106);
        assert_eq!(nowhere, Err(Trouble::Refused));
    }

    #[test]
    fn a_knob_changes_as_a_key_does() {
        let fake = Fake::new(6, 17);
        assert!(keymap(&fake, 1, 1).unwrap().knobs.is_empty());
        let both = (0..Fake::LAYERS as u8).flat_map(|layer| [[layer, 0], [layer, 1]]);
        *fake.knob.borrow_mut() = both.zip([0xaa, 0xa9].into_iter().cycle()).collect();
        assert_eq!(change_on(&fake, 0, (KNOB, 1), 0x4b), Ok(()));
        let map = keymap(&fake, 1, 1).unwrap();
        assert_eq!(map.knobs.len(), 8);
        assert_eq!(map.at(0, (KNOB, 1)), Some(0x4b));
        assert_eq!(map.at(1, (KNOB, 1)), Some(0xa9));
    }

    /// `cargo test -p afla-system via:: -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's keyboards"]
    fn what_this_pc_has() {
        println!("{:#?}", boards());
    }
}
