//! Keys and buttons that do something else than their own work.
//! `afla_system::remap` applies them to every keyboard and mouse; a keyboard
//! with magnetic switches keeps its own inside.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::input::{ESC, Key};
use crate::macros::{Button, Trigger};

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

/// What the user changed, for every keyboard and mouse together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remaps {
    pub on: bool,
    pub keys: BTreeMap<Key, Does>,
    pub buttons: BTreeMap<Button, Does>,
}

impl Default for Remaps {
    fn default() -> Self {
        Self {
            on: true,
            keys: BTreeMap::new(),
            buttons: BTreeMap::new(),
        }
    }
}

impl Remaps {
    /// Without what no hand could take back: the left button always clicks.
    pub fn from_json(text: &str) -> Self {
        let mut all: Self = serde_json::from_str(text).unwrap_or_default();
        all.keys.retain(|key, does| *key != 0 && does.is_real());
        all.buttons
            .retain(|button, does| *button != Button::Left && does.is_real());
        all
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.buttons.is_empty()
    }

    /// `None`, or its own work: as if it had never been changed.
    pub fn set_key(&mut self, key: Key, does: Option<Does>) {
        match does.filter(|does| does.is_real() && *does != Does::Keys(Keys::alone(key))) {
            Some(does) => self.keys.insert(key, does),
            None => self.keys.remove(&key),
        };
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
        all.set_key(0x3a, Some(Does::Keys(Keys::alone(0x1d))));
        all.set_key(0x1e, Some(Does::Keys(Keys::alone(0x1e))));
        all.set_key(0x1f, Some(Does::Keys(Keys::default())));
        assert_eq!(all.keys.len(), 1);
        // With another key held it is something else.
        let copy = Does::Keys(Keys {
            ctrl: true,
            ..Keys::alone(0x2e)
        });
        all.set_key(0x2e, Some(copy));
        assert_eq!(all.keys.len(), 2);
        all.set_key(0x3a, None);
        all.set_key(0x2e, None);
        assert!(all.is_empty());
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
