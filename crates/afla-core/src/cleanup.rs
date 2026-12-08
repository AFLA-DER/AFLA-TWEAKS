//! Cleanup without administrator (PRD §6.3): the items, which ones the user
//! ticked, and what a scan found or a run freed. The file work is in
//! `afla_system::cleanup`.
//!
//! The DNS cache is left out of the 0.1: without administrator
//! `ipconfig /flushdns` refuses, and the cache cannot be read to prove that
//! the API emptied it (test of 2/12/2026). It comes back with the items that
//! need the administrator.

use serde::{Deserialize, Serialize};

/// What the page can clean without administrator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CleanupItem {
    /// The user's temporary folder (%TEMP%), every file (the author's choice
    /// of 2/12/2026: no age limit; the app closes first so nothing of its own
    /// stays open).
    UserTemp,
    /// Explorer's thumbnail cache (`thumbcache_*.db`).
    Thumbnails,
}

impl CleanupItem {
    pub const ALL: [CleanupItem; 2] = [CleanupItem::UserTemp, CleanupItem::Thumbnails];

    pub fn index(self) -> usize {
        match self {
            CleanupItem::UserTemp => 0,
            CleanupItem::Thumbnails => 1,
        }
    }

    /// The item's name on the command line of the cleanup run.
    pub fn key(self) -> &'static str {
        match self {
            CleanupItem::UserTemp => "temp",
            CleanupItem::Thumbnails => "thumbnails",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.key() == key)
    }
}

/// The items the user ticked; kept between runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanupChoice {
    pub user_temp: bool,
    pub thumbnails: bool,
}

impl Default for CleanupChoice {
    fn default() -> Self {
        Self {
            user_temp: true,
            thumbnails: true,
        }
    }
}

impl CleanupChoice {
    pub fn has(self, item: CleanupItem) -> bool {
        match item {
            CleanupItem::UserTemp => self.user_temp,
            CleanupItem::Thumbnails => self.thumbnails,
        }
    }

    pub fn toggle(&mut self, item: CleanupItem) {
        match item {
            CleanupItem::UserTemp => self.user_temp = !self.user_temp,
            CleanupItem::Thumbnails => self.thumbnails = !self.thumbnails,
        }
    }
}

/// A number of files and their size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    pub files: u64,
    pub bytes: u64,
}

impl Tally {
    pub fn add(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }
}

/// One item's scan: what can go now, and what is in use now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sweep {
    pub free: Tally,
    pub held: Tally,
}

/// Why a file was not deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SkipReason {
    /// Another program holds it; `by` names the programs Windows reports
    /// (empty when it cannot tell).
    InUse { by: Vec<String> },
    /// Windows refused access (it belongs to another account or to the system).
    Denied,
    /// Any other error, as Windows wrote it.
    Other { message: String },
}

/// A file left in place, with its size and the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skipped {
    pub path: String,
    pub bytes: u64,
    pub reason: SkipReason,
}

/// What a cleanup run did: what went, and every file that stayed with its
/// reason. The run happens after the app has closed, so it is saved to
/// `cleanup-report.json` and shown when the app opens again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupReport {
    pub freed: Tally,
    pub skipped: Vec<Skipped>,
}

impl CleanupReport {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// The skipped files' total.
    pub fn skipped_tally(&self) -> Tally {
        let mut tally = Tally::default();
        for file in &self.skipped {
            tally.add(file.bytes);
        }
        tally
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_toggles_each_item_alone() {
        let mut choice = CleanupChoice::default();
        assert!(choice.has(CleanupItem::UserTemp) && choice.has(CleanupItem::Thumbnails));
        choice.toggle(CleanupItem::Thumbnails);
        assert!(choice.has(CleanupItem::UserTemp));
        assert!(!choice.has(CleanupItem::Thumbnails));
    }

    #[test]
    fn choice_missing_from_old_files_reads_as_default() {
        let choice: CleanupChoice = serde_json::from_str("{}").unwrap();
        assert_eq!(choice, CleanupChoice::default());
    }

    #[test]
    fn tally_counts_files_and_bytes() {
        let mut tally = Tally::default();
        tally.add(10);
        tally.add(5);
        assert_eq!(
            tally,
            Tally {
                files: 2,
                bytes: 15
            }
        );
    }

    #[test]
    fn item_keys_round_trip() {
        for item in CleanupItem::ALL {
            assert_eq!(CleanupItem::from_key(item.key()), Some(item));
        }
        assert_eq!(CleanupItem::from_key("dns"), None);
    }

    #[test]
    fn report_round_trips_with_every_reason() {
        let report = CleanupReport {
            freed: Tally {
                files: 3,
                bytes: 300,
            },
            skipped: vec![
                Skipped {
                    path: r"C:\T\a.tmp".into(),
                    bytes: 5,
                    reason: SkipReason::InUse {
                        by: vec!["Discord".into()],
                    },
                },
                Skipped {
                    path: r"C:\T\b".into(),
                    bytes: 7,
                    reason: SkipReason::Denied,
                },
                Skipped {
                    path: r"C:\T\c".into(),
                    bytes: 1,
                    reason: SkipReason::Other {
                        message: "x".into(),
                    },
                },
            ],
        };
        assert_eq!(
            CleanupReport::from_json(&report.to_json()),
            Some(report.clone())
        );
        assert_eq!(
            report.skipped_tally(),
            Tally {
                files: 3,
                bytes: 13
            }
        );
    }
}
