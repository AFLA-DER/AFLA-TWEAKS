//! Keyboards with magnetic switches that say and take how deep each key acts.
//! Only one family has a public protocol: the maker publishes the firmware.
//! A change lasts until the keyboard is unplugged; saving is another message.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::board::Size;
use crate::key_lights::{Report, echoed, report};
pub use crate::keymap::Place;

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

pub const KEYCHRON: u16 = 0x3434;
pub const LEMOKEY: u16 = 0x362d;

/// The maker's number, the models', their name before "HE" and how their keys
/// are wired.
type Listed = (u16, &'static [u16], &'static str, u8, u8, Size);

const MODELS: [Listed; 17] = [
    (
        KEYCHRON,
        &[0x0e20, 0x0e21, 0x0e22],
        "K2",
        6,
        16,
        Size::SeventyFive,
    ),
    (
        KEYCHRON,
        &[0x0e40, 0x0e41, 0x0e42],
        "K4",
        6,
        19,
        Size::Compact,
    ),
    (KEYCHRON, &[0x0e60], "K6", 5, 15, Size::SixtyFive),
    (
        KEYCHRON,
        &[0x0e80, 0x0e81, 0x0e82],
        "K8",
        6,
        16,
        Size::NoNumbers,
    ),
    (KEYCHRON, &[0x0ea0, 0x0ea1], "K10", 6, 21, Size::Full),
    (KEYCHRON, &[0x0b00], "Q0", 6, 5, Size::Full),
    (
        KEYCHRON,
        &[0x0b10, 0x0b11, 0x0b12],
        "Q1",
        6,
        15,
        Size::SeventyFive,
    ),
    (KEYCHRON, &[0x0b20], "Q2", 5, 15, Size::SixtyFive),
    (
        KEYCHRON,
        &[0x0b30, 0x0b31, 0x0b32],
        "Q3",
        6,
        16,
        Size::NoNumbers,
    ),
    (KEYCHRON, &[0x0b40], "Q4", 5, 14, Size::Sixty),
    (
        KEYCHRON,
        &[0x0b50, 0x0b51, 0x0b52],
        "Q5",
        6,
        19,
        Size::Compact,
    ),
    (KEYCHRON, &[0x0b60, 0x0b61, 0x0b62], "Q6", 6, 21, Size::Full),
    (KEYCHRON, &[0x0bc0, 0x0bc1], "Q12", 6, 19, Size::Compact),
    (LEMOKEY, &[0x0510], "L1", 6, 16, Size::SeventyFive),
    (
        LEMOKEY,
        &[0x0610, 0x0611, 0x0612],
        "P1",
        6,
        15,
        Size::SeventyFive,
    ),
    (LEMOKEY, &[0x0620], "P2", 5, 15, Size::SixtyFive),
    (LEMOKEY, &[0x0630], "P3", 6, 16, Size::NoNumbers),
];

pub fn model(vendor: u16, product: u16) -> Option<Model> {
    let found = MODELS
        .iter()
        .find(|(maker, models, ..)| *maker == vendor && models.contains(&product))?;
    let (.., rows, columns, size) = *found;
    Some(Model {
        rows,
        columns,
        size,
    })
}

/// The names of a maker's models.
pub fn names(maker: u16) -> impl Iterator<Item = &'static str> {
    (MODELS.into_iter())
        .filter(move |(one, ..)| *one == maker)
        .map(|(_, _, name, ..)| name)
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
    /// Four bytes with the values packed; the rest is about its other
    /// functions.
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

/// What a key does at one of the points of its way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    #[default]
    None = 0,
    Release = 1,
    Press = 2,
    Tap = 6,
    /// Lets go and presses again.
    Again = 7,
}

impl Act {
    pub const ALL: [Act; 5] = [Act::None, Act::Press, Act::Tap, Act::Release, Act::Again];

    fn from_number(number: u8) -> Act {
        (Act::ALL.into_iter())
            .find(|act| *act as u8 == number)
            .unwrap_or_default()
    }
}

/// The points of the way of a key: going down, at its bottom, coming up from
/// there and letting go.
pub const POINTS: usize = 4;
/// How many keys one can press on its way.
pub const PRESSED: usize = 4;

/// One key that presses up to four others at different depths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Steps {
    /// Where each point is; they go down and then up again.
    pub depths: [u8; POINTS],
    /// The keys, by the numbers of USB; zero for none.
    pub keys: [u16; PRESSED],
    /// What becomes of each key at each point.
    pub acts: [[Act; POINTS]; PRESSED],
}

/// How the keyboard keeps the four points: the two where the way begins and
/// ends come first.
const KEPT: [usize; POINTS] = [0, 3, 1, 2];

impl Steps {
    /// The key that is pressed at the first point and let go of at the last,
    /// with room for another at the bottom.
    pub fn new(key: u16) -> Steps {
        let mut acts = [[Act::None; POINTS]; PRESSED];
        (acts[0][0], acts[0][3]) = (Act::Press, Act::Release);
        (acts[1][1], acts[1][2]) = (Act::Press, Act::Release);
        Steps {
            depths: [15, 35, 34, 15],
            keys: [key, 0, 0, 0],
            acts,
        }
    }

    /// Moves a point, and with it the ones that would be on its wrong side.
    pub fn move_point(&mut self, point: usize, depth: u8) {
        let [down, bottom, up, end] = &mut self.depths;
        match point {
            0 => {
                *down = depth.min(MOST - 1);
                *bottom = (*bottom).max(*down + 1);
            }
            1 => {
                *bottom = depth.max(LEAST + 1);
                *down = (*down).min(*bottom - 1);
                *up = (*up).min(*bottom);
                *end = (*end).min(*up);
            }
            2 => {
                *up = depth;
                *bottom = (*bottom).max(*up);
                *end = (*end).min(*up);
            }
            _ => {
                *end = depth;
                *up = (*up).max(*end);
                *bottom = (*bottom).max(*up);
            }
        }
    }

    fn read(bytes: &[u8; STEPS]) -> Steps {
        let depths = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]);
        let mut steps = Steps::default();
        for (place, point) in KEPT.into_iter().enumerate() {
            steps.depths[point] = (depths >> (place * 6) & 0x3f) as u8;
            for (key, acts) in steps.acts.iter_mut().enumerate() {
                let byte = bytes[11 + key * 2 + place / 2];
                acts[point] = Act::from_number(byte >> (place % 2 * 4) & 0xf);
            }
        }
        for (key, code) in steps.keys.iter_mut().enumerate() {
            *code = u16::from_le_bytes([bytes[3 + key * 2], bytes[4 + key * 2]]);
        }
        steps
    }

    /// The four depths one by one, then the keys and what becomes of them.
    fn told(&self) -> [u8; POINTS + PRESSED * 4] {
        let mut told = [0; POINTS + PRESSED * 4];
        for (place, point) in KEPT.into_iter().enumerate() {
            told[place] = self.depths[point];
            for (key, acts) in self.acts.iter().enumerate() {
                told[12 + key * 2 + place / 2] |= (acts[point] as u8) << (place % 2 * 4);
            }
        }
        for (key, code) in self.keys.iter().enumerate() {
            told[4 + key * 2..6 + key * 2].copy_from_slice(&code.to_le_bytes());
        }
        told
    }

    fn fits(&self) -> bool {
        let real = |depth: &u8| (LEAST..=MOST).contains(depth);
        let [down, bottom, up, end] = self.depths;
        self.depths.iter().all(real)
            && down < bottom
            && up <= bottom
            && end <= up
            && self.keys.iter().all(|code| *code <= 0xe7)
    }
}

/// Another function of a key, over its depth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Extra {
    #[default]
    None,
    Steps(Steps),
    /// It moves a stick or presses a button of a game controller.
    Pad(u8),
    /// Pressed once it stays down, pressed again it comes up.
    Toggle,
    /// One this app doesn't know, and leaves alone.
    Other(u8, u8),
}

/// The buttons of a game controller come after its sticks.
pub const PAD_BUTTONS: u8 = 13;
const PAD_END: u8 = 45;

/// How a key acts, all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Acts {
    pub switch: Switch,
    pub extra: Extra,
}

impl Acts {
    /// Whether the keyboard takes it.
    pub fn fits(&self) -> bool {
        self.switch.fits()
            && match &self.extra {
                Extra::Steps(steps) => steps.fits(),
                Extra::Pad(place) => *place < PAD_END && *place != PAD_BUTTONS - 1,
                _ => true,
            }
    }
}

/// What happens when two keys are down together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wins {
    Deeper = 1,
    /// Both, when both are all the way down.
    DeeperOrBoth = 2,
    Last = 3,
    First = 4,
    Second = 5,
    Neither = 6,
}

impl Wins {
    pub const ALL: [Wins; 6] = [
        Wins::Last,
        Wins::Deeper,
        Wins::DeeperOrBoth,
        Wins::First,
        Wins::Second,
        Wins::Neither,
    ];

    fn from_number(number: u8) -> Option<Wins> {
        Wins::ALL.into_iter().find(|one| *one as u8 == number)
    }
}

/// Two keys, by their places in the keyboard or as Windows knows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pair<K = Place> {
    pub keys: [K; 2],
    pub wins: Wins,
}

/// The values of some keys, and the pairs: what is kept in the list of the
/// original values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Setup {
    pub keys: Vec<(Place, Acts)>,
    pub pairs: Vec<Pair>,
}

impl Setup {
    /// One word for each key and each pair.
    pub fn to_text(&self) -> String {
        let key = |((row, column), acts): &(Place, Acts)| {
            let Switch {
                mode,
                depth,
                press,
                release,
            } = acts.switch;
            let mode = mode as u8;
            let one = format!("{row}.{column}.{mode}.{depth}.{press}.{release}");
            match &acts.extra {
                Extra::None => one,
                Extra::Toggle => one + "+t",
                Extra::Pad(place) => format!("{one}+p{place}"),
                Extra::Other(mode, about) => format!("{one}+o{mode}.{about}"),
                Extra::Steps(steps) => {
                    let numbers = (steps.depths.into_iter().map(u16::from))
                        .chain(steps.keys)
                        .chain(steps.acts.as_flattened().iter().map(|act| *act as u16));
                    let numbers: Vec<_> = numbers.map(|one| one.to_string()).collect();
                    format!("{one}+s{}", numbers.join("."))
                }
            }
        };
        let pair = |pair: &Pair| {
            let [(row, column), (other_row, other_column)] = pair.keys;
            let wins = pair.wins as u8;
            format!("x{row}.{column}.{other_row}.{other_column}.{wins}")
        };
        (self.keys.iter().map(key))
            .chain(self.pairs.iter().map(pair))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn from_text(text: &str) -> Option<Setup> {
        let mut all = Setup::default();
        for word in text.split_whitespace() {
            match word.strip_prefix('x') {
                Some(pair) => {
                    let [row, column, other_row, other_column, wins] = numbers(pair)?;
                    all.pairs.push(Pair {
                        keys: [(row, column), (other_row, other_column)],
                        wins: Wins::from_number(wins)?,
                    });
                }
                None => all.keys.push(key_from_text(word)?),
            }
        }
        Some(all)
    }
}

fn numbers<T: std::str::FromStr, const N: usize>(text: &str) -> Option<[T; N]> {
    let all: Vec<T> = (text.split('.').map(str::parse))
        .collect::<Result<_, _>>()
        .ok()?;
    all.try_into().ok()
}

fn key_from_text(word: &str) -> Option<(Place, Acts)> {
    let (word, extra) = word.split_once('+').unwrap_or((word, ""));
    let [row, column, mode, depth, press, release] = numbers(word)?;
    let switch = Switch {
        mode: Mode::from_number(mode)?,
        depth: depth.try_into().ok()?,
        press: press.try_into().ok()?,
        release: release.try_into().ok()?,
    };
    let extra = match extra.split_at_checked(1) {
        None => Extra::None,
        Some(("t", "")) => Extra::Toggle,
        Some(("p", place)) => Extra::Pad(place.parse().ok()?),
        Some(("o", about)) => {
            let [mode, about] = numbers(about)?;
            Extra::Other(mode, about)
        }
        Some(("s", about)) => {
            let all: [u16; POINTS + PRESSED + POINTS * PRESSED] = numbers(about)?;
            let mut steps = Steps::default();
            for (depth, number) in steps.depths.iter_mut().zip(all) {
                *depth = number.try_into().ok()?;
            }
            steps.keys.copy_from_slice(&all[POINTS..POINTS + PRESSED]);
            let acts = steps.acts.as_flattened_mut().iter_mut();
            for (act, number) in acts.zip(&all[POINTS + PRESSED..]) {
                *act = Act::from_number((*number).try_into().ok()?);
            }
            Extra::Steps(steps)
        }
        _ => return None,
    };
    let place = (row.try_into().ok()?, column.try_into().ok()?);
    Some((place, Acts { switch, extra }))
}

/// Everything in one of the sets of values, as the keyboard keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    /// The values of the keys that have none of their own.
    pub whole: Switch,
    /// Every place, row by row.
    pub keys: Vec<Acts>,
    /// Which of its slots for `Steps` each place uses.
    slots: Vec<Option<u8>>,
    pub steps: u8,
    /// All its slots for pairs.
    pub pairs: Vec<Option<Pair>>,
}

/// Bytes of a set of steps and of a pair.
const STEPS: usize = 19;
const PAIR: usize = 3;
/// Under which numbers the keyboard keeps the other functions.
const KEPT_STEPS: u8 = 3;
const KEPT_PAD: u8 = 4;
const KEPT_TOGGLE: u8 = 5;

impl Profile {
    /// `None` when the keyboard keeps something else there.
    pub fn read(info: &Info, model: Model, bytes: &[u8]) -> Option<Profile> {
        let [steps, pairs] = info.others;
        let (whole, bytes) = bytes.split_first_chunk::<4>()?;
        let whole = Switch::read(*whole)?;
        // The whole keyboard has nothing else to follow.
        if whole.mode == Mode::Whole {
            return None;
        }
        let (keys, bytes) = bytes.split_at_checked(usize::from(model.keys()) * 4)?;
        let (all_steps, bytes) = bytes.split_at_checked(usize::from(steps) * STEPS)?;
        let (all_pairs, _) = bytes.split_at_checked(usize::from(pairs) * PAIR)?;
        let all_steps = all_steps.as_chunks::<STEPS>().0;
        let mut slots = Vec::new();
        let mut acts = Vec::new();
        for key in keys.as_chunks::<4>().0 {
            let (mode, about) = (key[2] >> 4, key[3]);
            let slot = (mode == KEPT_STEPS && about < steps).then_some(about);
            let extra = match (mode, slot) {
                (0, _) => Extra::None,
                (_, Some(slot)) => Extra::Steps(Steps::read(&all_steps[usize::from(slot)])),
                (KEPT_PAD, _) => Extra::Pad(about),
                (KEPT_TOGGLE, _) => Extra::Toggle,
                _ => Extra::Other(mode, about),
            };
            slots.push(slot);
            let switch = Switch::read(*key)?;
            acts.push(Acts { switch, extra });
        }
        let pair = |[first, second, wins]: &[u8; PAIR]| {
            Some(Pair {
                keys: [first, second].map(|one| (one & 7, one >> 3)),
                wins: Wins::from_number(*wins)?,
            })
        };
        Some(Profile {
            whole,
            keys: acts,
            slots,
            steps,
            pairs: all_pairs.as_chunks().0.iter().map(pair).collect(),
        })
    }

    /// Every message that gives these values to the keys and leaves these
    /// pairs. `None` when there is no room for them.
    pub fn change(
        &self,
        profile: u8,
        model: Model,
        keys: &[(Place, Acts)],
        pairs: Option<&[Pair]>,
    ) -> Option<Vec<Report>> {
        let number = |(row, column): Place| {
            (row < model.rows && column < model.columns)
                .then(|| usize::from(row) * usize::from(model.columns) + usize::from(column))
        };
        let mut slots = self.slots.clone();
        let mut together: BTreeMap<Switch, Vec<Place>> = BTreeMap::new();
        let mut extras = Vec::new();
        // First the ones that leave a slot, so another key can take it.
        let mut keys = keys.to_vec();
        keys.sort_by_key(|(_, acts)| matches!(acts.extra, Extra::Steps(_)));
        for (place, acts) in keys {
            let at = number(place).filter(|_| acts.fits())?;
            let now = self.keys[at];
            if acts.switch != now.switch {
                together.entry(acts.switch).or_default().push(place);
            }
            if acts.extra == now.extra {
                continue;
            }
            let (row, column) = place;
            let mut sent = report(&[MAGNETIC, EXTRA, profile, 0, row, column]);
            match acts.extra {
                Extra::None => slots[at] = None,
                Extra::Pad(place) => {
                    slots[at] = None;
                    (sent[4], sent[7]) = (2, place);
                }
                Extra::Toggle => {
                    slots[at] = None;
                    sent[4] = 3;
                }
                Extra::Steps(steps) => {
                    let free = |slot: &u8| !slots.contains(&Some(*slot));
                    let slot = slots[at].or_else(|| (0..self.steps).find(free))?;
                    slots[at] = Some(slot);
                    (sent[4], sent[7]) = (1, slot);
                    let told = steps.told();
                    sent[8..8 + told.len()].copy_from_slice(&told);
                }
                Extra::Other(..) => return None,
            }
            extras.push(sent);
        }
        let depths = together
            .into_iter()
            .map(|(switch, places)| tell(profile, switch, &places));
        let mut all: Vec<Report> = depths.chain(extras).collect();
        if let Some(pairs) = pairs {
            all.extend(self.change_pairs(profile, pairs)?);
        }
        Some(all)
    }

    fn change_pairs(&self, profile: u8, pairs: &[Pair]) -> Option<Vec<Report>> {
        let gone = |slot: &Option<Pair>| slot.is_none_or(|pair| !pairs.contains(&pair));
        let mut new = pairs
            .iter()
            .filter(|pair| !self.pairs.contains(&Some(**pair)));
        let mut all = Vec::new();
        for (slot, now) in self.pairs.iter().enumerate().filter(|(_, now)| gone(now)) {
            let pair = new.next();
            if pair.is_none() && now.is_none() {
                continue;
            }
            let [(row, column), (other_row, other_column)] =
                pair.or(now.as_ref()).map(|pair| pair.keys)?;
            all.push(report(&[
                MAGNETIC,
                PAIRS,
                profile,
                row,
                column,
                other_row,
                other_column,
                slot as u8,
                pair.map_or(0, |pair| pair.wins as u8),
            ]));
        }
        new.next().is_none().then_some(all)
    }

    /// Whether these keys and these pairs are so.
    pub fn has(&self, model: Model, keys: &[(Place, Acts)], pairs: Option<&[Pair]>) -> bool {
        let mut now: Vec<Pair> = self.pairs.iter().copied().flatten().collect();
        now.sort_unstable();
        keys.iter().all(|((row, column), acts)| {
            let at = usize::from(*row) * usize::from(model.columns) + usize::from(*column);
            self.keys.get(at) == Some(acts)
        }) && pairs.is_none_or(|pairs| {
            let mut pairs = pairs.to_vec();
            pairs.sort_unstable();
            pairs == now
        })
    }
}

const MAGNETIC: u8 = 0xa9;
const INFO: u8 = 0x10;
const CHOOSE: u8 = 0x11;
const RAW: u8 = 0x12;
const SET: u8 = 0x14;
const EXTRA: u8 = 0x15;
const PAIRS: u8 = 0x16;
const SAVE: u8 = 0x1f;
const PAD: u8 = 0x22;
const SET_PAD: u8 = 0x23;

/// Everything one keyboard remembers of a way of being set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    /// The one in use, of three.
    pub profile: u8,
    /// How many there are.
    pub profiles: u8,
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

    /// How many bytes `Profile::read` needs.
    pub fn bytes(&self, model: Model) -> u16 {
        let [steps, pairs] = self.others.map(usize::from);
        4 + model.keys() * 4 + (steps * STEPS + pairs * PAIR) as u16
    }
}

pub fn ask_info() -> Report {
    report(&[MAGNETIC, INFO])
}

pub fn info(sent: &Report, heard: &[u8]) -> Option<Info> {
    let heard = echoed(sent, heard, 2)?;
    Some(Info {
        profile: heard[3],
        profiles: heard[4],
        size: u16::from_le_bytes([heard[5], heard[6]]),
        others: [heard[7], heard[8]],
    })
}

/// How many bytes fit in an answer.
pub const AT_ONCE: u16 = 24;

/// What the keyboard keeps of a set of values, from a byte on.
pub fn ask_bytes(profile: u8, from: u16, count: u16) -> Report {
    let [low, high] = from.to_le_bytes();
    report(&[MAGNETIC, RAW, profile, low, high, count as u8])
}

pub fn bytes(sent: &Report, heard: &[u8]) -> Option<Vec<u8>> {
    let heard = echoed(sent, heard, 6)?;
    Some(heard[7..7 + usize::from(sent[6])].to_vec())
}

/// Uses another set of values.
pub fn choose(profile: u8) -> Report {
    report(&[MAGNETIC, CHOOSE, profile])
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

/// How the keyboard works as a game controller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadMode {
    /// As the one of an Xbox; otherwise as an older controller.
    pub xbox: bool,
    /// The keys also type.
    pub types: bool,
}

pub fn ask_pad() -> Report {
    report(&[MAGNETIC, PAD])
}

pub fn pad(sent: &Report, heard: &[u8]) -> Option<PadMode> {
    echoed(sent, heard, 2).map(|heard| PadMode {
        xbox: heard[4] & 1 != 0,
        types: heard[4] & 2 != 0,
    })
}

/// It doesn't say whether it was taken: `ask_pad` does.
pub fn tell_pad(mode: PadMode) -> Report {
    let mode = u8::from(mode.xbox) | u8::from(mode.types) << 1;
    report(&[MAGNETIC, SET_PAD, mode])
}

pub fn pad_told(sent: &Report, heard: &[u8]) -> Option<()> {
    echoed(sent, heard, 2).map(|_| ())
}

/// `None` when it is not the answer to `sent`; false when it said no.
pub fn done(sent: &Report, heard: &[u8]) -> Option<bool> {
    echoed(sent, heard, 2).map(|heard| heard[3] == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_lights::VIA_REPORT;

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
        assert_eq!(
            names(KEYCHRON).count() + names(LEMOKEY).count(),
            MODELS.len()
        );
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

    fn acts(extra: Extra) -> Acts {
        Acts { switch: ONE, extra }
    }

    #[test]
    fn a_setup_comes_back_from_the_list_of_originals() {
        let mut steps = Steps::new(0x1a);
        steps.keys[1] = 0xe1;
        let all = Setup {
            keys: vec![
                ((0, 3), acts(Extra::None)),
                ((5, 20), acts(Extra::Pad(14))),
                ((1, 1), acts(Extra::Toggle)),
                ((1, 2), acts(Extra::Other(9, 200))),
                ((2, 2), acts(Extra::Steps(steps))),
            ],
            pairs: vec![Pair {
                keys: [(3, 1), (3, 3)],
                wins: Wins::Last,
            }],
        };
        let text = all.to_text();
        assert!(text.starts_with("0.3.2.12.3.5 5.20.2.12.3.5+p14 1.1.2.12.3.5+t "));
        assert!(text.ends_with(" x3.1.3.3.3"));
        assert_eq!(Setup::from_text(&text), Some(all));
        for wrong in [
            "1.2.2.12.3",
            "0.0.3.1.1.1",
            "0.0.2.999.3.5",
            "x",
            "x1.1.2.2.9",
            "0.3.2.12.3.5+z",
            "0.3.2.12.3.5+s1.2",
        ] {
            assert_eq!(Setup::from_text(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn steps_are_packed_as_the_keyboard_keeps_them() {
        let mut steps = Steps::new(0x04);
        steps.keys[1] = 0x05;
        steps.acts[2] = [Act::Tap, Act::Again, Act::None, Act::Release];
        assert!(steps.fits());
        let told = steps.told();
        // Down, end, bottom and up; the keys; two points in each byte.
        assert_eq!(told[..8], [15, 15, 35, 34, 4, 0, 5, 0]);
        assert_eq!(told[12..18], [0x12, 0, 0, 0x12, 0x16, 0x07]);
        // Kept with the same keys, and the depths in six bits each.
        let depths: u32 = 15 | 15 << 6 | 35 << 12 | 34 << 18;
        let mut kept = [0; STEPS];
        kept[..3].copy_from_slice(&depths.to_le_bytes()[..3]);
        kept[3..].copy_from_slice(&told[4..]);
        assert_eq!(Steps::read(&kept), steps);
        steps.depths = [20, 20, 10, 10];
        assert!(!steps.fits());
    }

    #[test]
    fn the_points_stay_in_their_order() {
        for start in [Steps::new(4), {
            let mut one = Steps::new(4);
            one.depths = [1, 2, 1, 1];
            one
        }] {
            for point in 0..POINTS {
                for depth in LEAST..=MOST {
                    let mut steps = start;
                    steps.move_point(point, depth);
                    assert!(steps.fits(), "{point} {depth} {:?}", steps.depths);
                }
            }
        }
        let mut steps = Steps::new(4);
        steps.move_point(1, 10);
        assert_eq!(steps.depths, [9, 10, 10, 10]);
    }

    /// The keyboard of the maker's published firmware, only what it keeps.
    pub struct Fake {
        pub model: Model,
        pub kept: Vec<u8>,
    }

    impl Fake {
        const SLOTS: [u8; 2] = [20, 20];

        fn new() -> Self {
            let model = model(0x3434, 0x0e60).unwrap();
            let mut kept = vec![0; 4 + 75 * 4 + 20 * STEPS + 20 * PAIR];
            kept[0] = 1 | 20 << 2;
            Self { model, kept }
        }

        fn info(&self) -> Info {
            Info {
                profile: 0,
                profiles: 3,
                size: self.kept.len() as u16 + 32,
                others: Self::SLOTS,
            }
        }

        fn profile(&self) -> Profile {
            Profile::read(&self.info(), self.model, &self.kept).unwrap()
        }

        fn hear(&mut self, sent: &Report) {
            let data = &sent[1..];
            let steps = 4 + 75 * 4;
            let pairs = steps + 20 * STEPS;
            match data[1] {
                SET => {
                    let values = u32::from(data[3])
                        | u32::from(data[4]) << 2
                        | u32::from(data[5]) << 8
                        | u32::from(data[6]) << 14;
                    for at in 0..75 {
                        let (row, column) = (at / 15, at % 15);
                        if data[8 + row * 3 + column / 8] >> (column % 8) & 1 == 1 {
                            let key = &mut self.kept[4 + at * 4..8 + at * 4];
                            let more = key[2] & 0xf0;
                            key[..3].copy_from_slice(&values.to_le_bytes()[..3]);
                            key[2] |= more;
                        }
                    }
                }
                EXTRA => {
                    let at = 4 + (usize::from(data[4]) * 15 + usize::from(data[5])) * 4;
                    let (mode, about) =
                        [(0, 0), (3, data[6]), (4, data[6]), (5, 0)][usize::from(data[3])];
                    if mode == 3 {
                        let slot = steps + usize::from(about) * STEPS;
                        let [a, b, c, d] = [data[7], data[8], data[9], data[10]].map(u32::from);
                        let depths = a | b << 6 | c << 12 | d << 18;
                        self.kept[slot..slot + 3].copy_from_slice(&depths.to_le_bytes()[..3]);
                        self.kept[slot + 3..slot + STEPS].copy_from_slice(&data[11..27]);
                    }
                    self.kept[at + 2] = self.kept[at + 2] & 0xf | mode << 4;
                    self.kept[at + 3] = about;
                }
                PAIRS => {
                    let at = pairs + usize::from(data[7]) * PAIR;
                    let kept = [data[3] | data[4] << 3, data[5] | data[6] << 3, data[8]];
                    let kept = if data[8] == 0 { [0; 3] } else { kept };
                    self.kept[at..at + PAIR].copy_from_slice(&kept);
                }
                other => panic!("{other:x}"),
            }
        }

        fn change(&mut self, keys: &[(Place, Acts)], pairs: Option<&[Pair]>) -> bool {
            let Some(all) = self.profile().change(0, self.model, keys, pairs) else {
                return false;
            };
            all.iter().for_each(|sent| self.hear(sent));
            self.profile().has(self.model, keys, pairs)
        }
    }

    #[test]
    fn a_keyboard_takes_every_change_and_gives_it_back() {
        let mut fake = Fake::new();
        let empty = Acts {
            switch: Switch {
                mode: Mode::Whole,
                depth: 0,
                press: 0,
                release: 0,
            },
            extra: Extra::None,
        };
        assert_eq!(fake.profile().keys[0], empty);
        let steps = |key| acts(Extra::Steps(Steps::new(key)));
        let keys = [
            ((0, 0), steps(4)),
            ((0, 1), steps(5)),
            ((2, 3), acts(Extra::Pad(3))),
            ((4, 14), acts(Extra::Toggle)),
        ];
        let pairs = [
            Pair {
                keys: [(2, 1), (2, 3)],
                wins: Wins::Last,
            },
            Pair {
                keys: [(1, 2), (2, 2)],
                wins: Wins::Neither,
            },
        ];
        assert!(fake.change(&keys, Some(&pairs)));
        assert_eq!(fake.profile().slots[..2], [Some(0), Some(1)]);
        // Changing one keeps its slot; leaving one frees it for another, also
        // in the same change.
        assert!(fake.change(&[((0, 1), steps(6))], None));
        assert_eq!(fake.profile().slots[1], Some(1));
        assert!(fake.change(&[((3, 3), steps(7)), ((0, 0), empty)], None));
        let now = fake.profile();
        assert_eq!((now.slots[0], now.slots[48]), (None, Some(0)));
        // Only the pair that goes, and nothing about the other.
        let sent = now.change(0, fake.model, &[], Some(&pairs[1..])).unwrap();
        assert_eq!(sent.len(), 1);
        assert!(fake.change(&[], Some(&pairs[1..])));
        // The same values again: nothing to say.
        let sent = fake.profile().change(0, fake.model, &keys[1..2], None);
        assert_eq!(sent.map(|sent| sent.len()), Some(1));
        // No room for one more.
        let many: Vec<_> = (0..21).map(|at| ((at / 15, at % 15), steps(4))).collect();
        assert!(!fake.change(&many, None));
        assert!(!fake.change(&[((9, 0), empty)], None));
        assert!(!fake.change(&[((0, 0), acts(Extra::Pad(12)))], None));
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
        let sent = ask_bytes(1, 300, 24);
        assert_eq!(sent[..7], [0, 0xa9, 0x12, 1, 44, 1, 24]);
        let mut heard = sent;
        heard[7..11].copy_from_slice(&[0x32, 0x43, 0x01, 0]);
        let got = bytes(&sent, &heard).unwrap();
        assert_eq!((got.len(), &got[..4]), (24, &[0x32, 0x43, 0x01, 0][..]));
        assert_eq!(bytes(&ask_bytes(1, 324, 24), &heard), None);
        assert_eq!(bytes(&sent, &heard[..20]), None);
        let sent = save(2);
        let mut heard = sent;
        heard[3] = 0;
        assert_eq!(done(&sent, &heard), Some(true));
        heard[3] = 1;
        assert_eq!(done(&sent, &heard), Some(false));
        let mut heard = ask_pad();
        heard[4] = 2;
        let mode = pad(&ask_pad(), &heard).unwrap();
        assert!(!mode.xbox && mode.types);
        assert_eq!(tell_pad(mode)[..4], [0, 0xa9, 0x23, 2]);
    }

    #[test]
    fn a_keyboard_laid_out_another_way_is_left_alone() {
        let model = model(0x3434, 0x0e60).unwrap();
        let sent = ask_info();
        let mut heard = sent;
        let size: u16 = 4 + 75 * 4 + 20 * 19 + 20 * 3 + 32;
        heard[3..9].copy_from_slice(&[1, 3, size as u8, (size >> 8) as u8, 20, 20]);
        let right = info(&sent, &heard).unwrap();
        assert!(right.is_of(model) && right.profile == 1 && right.profiles == 3);
        assert_eq!(right.bytes(model), size - 32);
        heard[5] += 1;
        assert!(!info(&sent, &heard).unwrap().is_of(model));
    }
}
