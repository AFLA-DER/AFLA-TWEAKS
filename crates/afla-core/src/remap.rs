//! Keys and buttons that do something else than their own work.
//! `afla_system::remap` applies them to every keyboard and mouse; a keyboard
//! with magnetic switches keeps its own inside.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::input::{ESC, Key};
use crate::macros::{Button, HELD_WITH, Trigger};
use crate::magnetic::{Pair, Wins};

/// The left Ctrl, Shift, Alt and Win.
const HELD: [Key; 4] = [0x1d, 0x2a, 0x38, 0x15b];

/// Keys no drawing has: louder, quieter, no sound, play, next, previous, stop
/// and the calculator.
pub const MEDIA: [Key; 8] = [0x130, 0x12e, 0x120, 0x122, 0x119, 0x110, 0x124, 0x121];

/// Keys to choose without pressing them: a small keyboard doesn't have them,
/// and a page can't hear them. Esc, Delete, the picture of the screen, Win and
/// the menu.
pub const SPECIAL: [Key; 5] = [ESC, 0x153, 0x137, 0x15b, 0x15d];

/// A key, and the ones held with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
}

impl Keys {
    pub fn alone(key: Key) -> Self {
        Self {
            key,
            ..Default::default()
        }
    }

    /// What was just pressed or let go of, with the ones held until then. A
    /// key made to be held counts alone only when it goes up.
    pub fn heard(key: Key, down: bool, held: &BTreeSet<Key>) -> Option<Self> {
        if !down {
            return (held.len() == 1 && held.contains(&key)).then(|| Self::alone(key));
        }
        let with = Trigger::pressed(key, held)?;
        Some(Self {
            key,
            ctrl: with.ctrl,
            shift: with.shift,
            alt: with.alt,
            win: held.contains(&0x15b) || held.contains(&0x15c),
        })
    }

    /// The keys held with it, in the order they go down.
    pub fn held(self) -> impl DoubleEndedIterator<Item = Key> {
        let held = [self.ctrl, self.shift, self.alt, self.win];
        HELD.into_iter()
            .zip(held)
            .filter_map(|(key, held)| held.then_some(key))
    }

    pub fn is_held(self) -> bool {
        self.held().next().is_some()
    }

    /// Ctrl or the like: it is there to be held with others.
    pub fn holds(self) -> bool {
        HELD_WITH.contains(&self.key)
    }

    /// Its keys by name, as "Ctrl + Shift + A".
    pub fn title(self, name: impl Fn(Key) -> String) -> String {
        let all: Vec<String> = self.held().chain([self.key]).map(name).collect();
        all.join(" + ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Does {
    Nothing,
    Keys(Keys),
    Click(Button),
}

impl Does {
    fn is_real(self) -> bool {
        !matches!(self, Does::Keys(keys) if keys.key == 0)
    }
}

/// At which moment of its press a key does something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum When {
    #[default]
    Pressed,
    /// Down for longer than `Remaps::hold_ms`.
    Held,
    /// When it goes up, besides the rest.
    Released,
}

impl When {
    pub const ALL: [When; 3] = [When::Pressed, When::Held, When::Released];
}

/// How long a key stays down to be held, in thousandths of a second.
pub const HOLD_MS: std::ops::RangeInclusive<u16> = 100..=500;

/// Who can win between two keys that only say if they are down.
pub const WINS: [Wins; 4] = [Wins::Last, Wins::First, Wins::Second, Wins::Neither];

/// What the user changed, for every keyboard and mouse together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remaps {
    pub on: bool,
    pub keys: BTreeMap<Key, Does>,
    pub held: BTreeMap<Key, Does>,
    pub released: BTreeMap<Key, Does>,
    pub hold_ms: u16,
    /// Keys that are never down together.
    pub opposites: Vec<Pair<Key>>,
    pub buttons: BTreeMap<Button, Does>,
}

impl Default for Remaps {
    fn default() -> Self {
        Self {
            on: true,
            keys: BTreeMap::new(),
            held: BTreeMap::new(),
            released: BTreeMap::new(),
            hold_ms: 200,
            opposites: Vec::new(),
            buttons: BTreeMap::new(),
        }
    }
}

impl Remaps {
    /// Without what no hand could take back: the left button always clicks.
    pub fn from_json(text: &str) -> Self {
        let mut all: Self = serde_json::from_str(text).unwrap_or_default();
        for keys in [&mut all.keys, &mut all.held, &mut all.released] {
            keys.retain(|key, does| *key != 0 && does.is_real());
        }
        all.hold_ms = all.hold_ms.clamp(*HOLD_MS.start(), *HOLD_MS.end());
        for pair in std::mem::take(&mut all.opposites) {
            all.add_opposites(pair);
        }
        all.buttons
            .retain(|button, does| *button != Button::Left && does.is_real());
        all.on |= all.is_empty();
        all
    }

    /// These, after a change made by hand to `before`. The switch only shows
    /// with something in the list: it never stays off with nothing to rest,
    /// and what is new works at once.
    pub fn chosen_after(mut self, before: &Self) -> Self {
        let is_new = (When::ALL.into_iter()).any(|when| {
            (self.at(when).iter()).any(|(key, does)| before.at(when).get(key) != Some(does))
        }) || (self.opposites.iter()).any(|pair| !before.opposites.contains(pair))
            || (self.buttons.iter()).any(|(one, does)| before.buttons.get(one) != Some(does));
        self.on |= is_new || self.is_empty();
        self
    }

    pub fn is_empty(&self) -> bool {
        !self.changes_keys() && self.buttons.is_empty()
    }

    pub fn changes_keys(&self) -> bool {
        [&self.keys, &self.held, &self.released]
            .into_iter()
            .any(|keys| !keys.is_empty())
            || !self.opposites.is_empty()
    }

    /// The keys that do something else at that moment.
    pub fn at(&self, when: When) -> &BTreeMap<Key, Does> {
        match when {
            When::Pressed => &self.keys,
            When::Held => &self.held,
            When::Released => &self.released,
        }
    }

    /// `None`, or its own work: as if it had never been changed.
    pub fn set_key(&mut self, when: When, key: Key, does: Option<Does>) {
        let (keys, own) = match when {
            When::Pressed => (&mut self.keys, Does::Keys(Keys::alone(key))),
            When::Held => (&mut self.held, Does::Keys(Keys::default())),
            When::Released => (&mut self.released, Does::Nothing),
        };
        match does.filter(|does| does.is_real() && *does != own) {
            Some(does) => keys.insert(key, does),
            None => keys.remove(&key),
        };
    }

    /// The pair a key is in.
    pub fn opposite(&self, key: Key) -> Option<Pair<Key>> {
        (self.opposites.iter().copied()).find(|pair| pair.keys.contains(&key))
    }

    /// A key is in one pair at most: the new one takes it from the others.
    pub fn add_opposites(&mut self, pair: Pair<Key>) {
        let [one, other] = pair.keys;
        if one == other || one == 0 || other == 0 || !WINS.contains(&pair.wins) {
            return;
        }
        (self.opposites).retain(|old| !old.keys.iter().any(|key| pair.keys.contains(key)));
        self.opposites.push(pair);
    }

    pub fn set_button(&mut self, button: Button, does: Option<Does>) {
        match does
            .filter(|does| button != Button::Left && does.is_real() && *does != Does::Click(button))
        {
            Some(does) => self.buttons.insert(button, does),
            None => self.buttons.remove(&button),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_with_its_own_work_is_not_changed() {
        let mut all = Remaps::default();
        let down = When::Pressed;
        all.set_key(down, 0x3a, Some(Does::Keys(Keys::alone(0x1d))));
        all.set_key(down, 0x1e, Some(Does::Keys(Keys::alone(0x1e))));
        all.set_key(down, 0x1f, Some(Does::Keys(Keys::default())));
        assert_eq!(all.keys.len(), 1);
        // With another key held it is something else.
        let copy = Does::Keys(Keys {
            ctrl: true,
            ..Keys::alone(0x2e)
        });
        all.set_key(down, 0x2e, Some(copy));
        assert_eq!(all.keys.len(), 2);
        all.set_key(down, 0x3a, None);
        all.set_key(down, 0x2e, None);
        assert!(all.is_empty());
        // Nothing more when it goes up is as always; nothing when it is held
        // isn't.
        all.set_key(When::Released, 0x3a, Some(Does::Nothing));
        assert!(all.is_empty());
        all.set_key(When::Held, 0x3a, Some(Does::Nothing));
        assert!(all.changes_keys());
    }

    #[test]
    fn a_key_is_in_one_pair() {
        let pair = |one, other, wins| Pair {
            keys: [one, other],
            wins,
        };
        let mut all = Remaps::default();
        all.add_opposites(pair(0x1e, 0x20, Wins::Last));
        all.add_opposites(pair(0x11, 0x1f, Wins::Neither));
        all.add_opposites(pair(0x1e, 0x1f, Wins::First));
        assert_eq!(all.opposites, [pair(0x1e, 0x1f, Wins::First)]);
        assert_eq!(all.opposite(0x20), None);
        // No key says how deep it is here.
        all.add_opposites(pair(0x11, 0x20, Wins::Deeper));
        all.add_opposites(pair(0x11, 0x11, Wins::Last));
        assert_eq!(all.opposites.len(), 1);
        let text = serde_json::to_string(&all).unwrap();
        assert_eq!(Remaps::from_json(&text), all);
        assert_eq!(Remaps::from_json(r#"{"hold_ms":9}"#).hold_ms, 100);
    }

    #[test]
    fn what_is_new_works_even_after_the_switch_was_turned_off() {
        let pair = |keys| Pair {
            keys,
            wins: Wins::Last,
        };
        let mut off = Remaps::default();
        off.add_opposites(pair([0x1e, 0x20]));
        off.add_opposites(pair([0x11, 0x1f]));
        off.on = false;
        // Turned off by hand, and one of two taken away: it stays off.
        assert!(!off.clone().chosen_after(&off).on);
        let mut fewer = off.clone();
        fewer.opposites.pop();
        assert!(!fewer.clone().chosen_after(&off).on);
        // The last one goes: there is no switch left to turn on.
        let none = Remaps {
            on: false,
            ..Default::default()
        };
        assert!(none.clone().chosen_after(&fewer).on);
        let text = serde_json::to_string(&none).unwrap();
        assert!(Remaps::from_json(&text).on);
        let text = serde_json::to_string(&off).unwrap();
        assert!(!Remaps::from_json(&text).on);
        // A new pair, another winner, a key.
        let mut more = fewer.clone();
        more.add_opposites(pair([0x11, 0x1f]));
        assert!(more.chosen_after(&fewer).on);
        let mut other = fewer.clone();
        other.opposites[0].wins = Wins::Neither;
        assert!(other.chosen_after(&fewer).on);
        let mut key = fewer.clone();
        key.set_key(When::Held, 0x3a, Some(Does::Nothing));
        assert!(key.chosen_after(&fewer).on);
    }

    #[test]
    fn a_shortcut_is_heard_whole_and_a_held_key_when_it_goes_up() {
        let held = BTreeSet::from([0x1d, 0x15b]);
        assert_eq!(Keys::heard(0x2a, true, &held), None);
        let copy = Keys {
            ctrl: true,
            win: true,
            ..Keys::alone(0x2e)
        };
        assert_eq!(Keys::heard(0x2e, true, &held), Some(copy));
        assert_eq!(Keys::heard(0x1d, false, &held), None);
        let one = BTreeSet::from([0x1d]);
        assert_eq!(Keys::heard(0x1d, false, &one), Some(Keys::alone(0x1d)));
        // Held since before the listening.
        assert_eq!(Keys::heard(0x1e, false, &one), None);
    }

    #[test]
    fn the_left_button_always_clicks() {
        let mut all = Remaps::default();
        all.set_button(Button::Left, Some(Does::Nothing));
        all.set_button(Button::Back, Some(Does::Click(Button::Back)));
        assert!(all.is_empty());
        all.set_button(Button::Back, Some(Does::Nothing));
        let text = serde_json::to_string(&all).unwrap();
        assert_eq!(Remaps::from_json(&text), all);
        let text = r#"{"buttons":{"left":"nothing"},"keys":{"0":"nothing","30":{"keys":{}}}}"#;
        assert_eq!(Remaps::from_json(text), Remaps::default());
        assert_eq!(Remaps::from_json("nonsense"), Remaps::default());
    }

    #[test]
    fn the_keys_held_come_first() {
        let keys = Keys {
            key: 0x1e,
            ctrl: true,
            win: true,
            ..Default::default()
        };
        assert_eq!(keys.held().collect::<Vec<_>>(), [0x1d, 0x15b]);
        assert_eq!(keys.title(|key| format!("{key:x}")), "1d + 15b + 1e");
    }
}
