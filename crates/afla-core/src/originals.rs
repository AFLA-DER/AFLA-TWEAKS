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
