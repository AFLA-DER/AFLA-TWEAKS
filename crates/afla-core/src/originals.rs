//! How things were before the app changed them, for the pages with many small
//! values of Windows (Power, Personalization): a key for each value and what
//! it held. The app saves it before every change; `None` means the value did
//! not exist.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A value of Windows: a number, a text, or raw bytes as a hexadecimal text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Original {
    Number(u32),
    Text(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Originals(BTreeMap<String, Option<Original>>);

impl Originals {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Before a change: what the value holds, unless its first original is
    /// already here.
    pub fn before(&mut self, key: &str, value: Option<Original>) {
        self.0.entry(key.to_string()).or_insert(value);
    }

    /// After a change: an original the value is back to goes.
    pub fn after(&mut self, key: &str, value: &Option<Original>) {
        if self.0.get(key) == Some(value) {
            self.0.remove(key);
        }
    }

    pub fn get(&self, key: &str) -> Option<&Option<Original>> {
        self.0.get(key)
    }

    pub fn forget(&mut self, key: &str) {
        self.0.remove(key);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The values `now` has otherwise: the key, what it is now and what it is
    /// here. One that `now` doesn't have can't be compared: it is left out.
    pub fn changed_in(&self, now: &Self) -> Vec<(String, Option<Original>, Option<Original>)> {
        self.0
            .iter()
            .filter_map(|(key, here)| {
                let now = now.0.get(key).filter(|now| *now != here)?;
                Some((key.clone(), now.clone(), here.clone()))
            })
            .collect()
    }

    /// Every original whose key starts with `prefix`, with the rest of it.
    pub fn under<'a>(
        &'a self,
        prefix: &'a str,
    ) -> impl Iterator<Item = (&'a str, &'a Option<Original>)> {
        self.0
            .iter()
            .filter_map(move |(key, value)| Some((key.strip_prefix(prefix)?, value)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_original_stays_until_the_value_is_back() {
        let number = |n| Some(Original::Number(n));
        let mut kept = Originals::default();
        kept.before("power/a", number(100));
        kept.after("power/a", &number(99));
        kept.before("power/a", number(99));
        kept.after("power/a", &number(50));
        assert_eq!(kept.get("power/a"), Some(&number(100)));
        let read = Originals::from_json(&kept.to_json());
        assert_eq!(read, kept);
        assert_eq!(read.under("power/").count(), 1);
        assert_eq!(read.under("look/").count(), 0);
        kept.after("power/a", &number(100));
        assert_eq!(kept.get("power/a"), None);
    }

    #[test]
    fn a_backup_finds_only_what_can_be_compared() {
        let number = |n| Some(Original::Number(n));
        let mut kept = Originals::default();
        kept.before("same", number(1));
        kept.before("other", number(2));
        kept.before("was-missing", None);
        kept.before("gone-plan", number(4));
        let mut now = Originals::default();
        now.before("same", number(1));
        now.before("other", number(3));
        now.before("was-missing", number(5));
        now.before("new", number(6));
        assert_eq!(
            kept.changed_in(&now),
            [
                ("other".to_string(), number(3), number(2)),
                ("was-missing".to_string(), number(5), None),
            ]
        );
        assert!(Originals::default().changed_in(&now).is_empty());
        assert!(Originals::default().is_empty() && !kept.is_empty());
    }

    #[test]
    fn a_value_that_did_not_exist_is_remembered_as_such() {
        let mut kept = Originals::default();
        let text = Some(Original::Text("0 120 215".into()));
        kept.before("look/a", None);
        kept.after("look/a", &text);
        assert_eq!(kept.get("look/a"), Some(&None));
        assert_eq!(Originals::from_json(&kept.to_json()), kept);
        kept.after("look/a", &None);
        assert_eq!(kept.get("look/a"), None);
    }
}
