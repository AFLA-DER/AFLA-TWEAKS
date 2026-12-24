//! The file with the optimizations that are on: saved from one PC, read on
//! another (or on the same one, after installing Windows again). It names the
//! optimizations and nothing else: what each one writes is always this
//! version's own catalog, never something read from the file.

use serde::{Deserialize, Serialize};

use crate::backup::BackupError;
use crate::tweaks::TweakId;

const FORMAT: &str = "afla-tweaks-list";
const VERSION: u32 = 1;
/// A list of names takes a few KB: anything bigger is another file.
pub const MAX_BYTES: u64 = 256 * 1024;

#[derive(Serialize, Deserialize)]
struct Stored {
    format: String,
    version: u32,
    app_version: String,
    created_unix: u64,
    /// Names, not `TweakId`: one a newer version added must not make the
    /// whole file unreadable.
    tweaks: Vec<String>,
}

/// What a file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TweakList {
    pub known: Vec<TweakId>,
    /// Names this version doesn't have.
    pub unknown: usize,
}

pub fn to_json(on: &[TweakId], app_version: &str, created_unix: u64) -> String {
    let stored = Stored {
        format: FORMAT.into(),
        version: VERSION,
        app_version: app_version.into(),
        created_unix,
        tweaks: on.iter().map(|id| id.key().to_string()).collect(),
    };
    serde_json::to_string_pretty(&stored).unwrap_or_default()
}

impl TweakList {
    pub fn from_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let mut list = TweakList::default();
        for name in names {
            match TweakId::ALL.into_iter().find(|id| id.key() == name) {
                Some(id) if list.known.contains(&id) => {}
                Some(id) => list.known.push(id),
                None => list.unknown += 1,
            }
        }
        list
    }
}

pub fn from_json(text: &str) -> Result<TweakList, BackupError> {
    // A file edited with Notepad may start with a byte order mark.
    let names = names(text.trim_start_matches('\u{feff}'))?;
    Ok(TweakList::from_names(names.iter().map(String::as_str)))
}

/// The names in the file, as they are written.
pub(crate) fn names(text: &str) -> Result<Vec<String>, BackupError> {
    let stored: Stored = serde_json::from_str(text).map_err(|_| BackupError::NotABackup)?;
    if stored.format != FORMAT {
        return Err(BackupError::NotABackup);
    }
    if stored.version > VERSION {
        return Err(BackupError::TooNew);
    }
    Ok(stored.tweaks)
}

/// What reading a file would do here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportPlan {
    /// To turn on, in the app's order.
    pub apply: Vec<TweakId>,
    /// On already.
    pub on: usize,
    /// Only in Pro mode.
    pub pro: Vec<TweakId>,
    /// This PC doesn't have what they change.
    pub absent: Vec<TweakId>,
    pub unknown: usize,
}

impl ImportPlan {
    /// `state`: whether an optimization is on, or why it can't be read;
    /// `here`: whether it makes sense on this PC.
    pub fn new(
        list: &TweakList,
        pro: bool,
        state: impl Fn(TweakId) -> Result<bool, String>,
        here: impl Fn(TweakId) -> bool,
    ) -> Self {
        let mut plan = Self {
            unknown: list.unknown,
            ..Self::default()
        };
        for id in TweakId::ALL {
            if !list.known.contains(&id) {
                continue;
            }
            if !here(id) {
                plan.absent.push(id);
            } else if id.pro_only() && !pro {
                plan.pro.push(id);
            } else if state(id) == Ok(true) {
                plan.on += 1;
            } else {
                plan.apply.push(id);
            }
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_back_as_it_was() {
        let on = [TweakId::ALL[0], TweakId::ALL[5]];
        let list = from_json(&to_json(&on, "0.4.0", 7)).unwrap();
        assert_eq!(list.known, on);
        assert_eq!(list.unknown, 0);
        // Every optimization can be written and read back.
        let all = from_json(&to_json(&TweakId::ALL, "0.4.0", 7)).unwrap();
        assert_eq!(all.known, TweakId::ALL);
    }

    #[test]
    fn a_name_of_another_version_does_not_spoil_the_file() {
        let key = TweakId::ALL[0].key();
        let text = format!(
            "\u{feff}{{\"format\":\"{FORMAT}\",\"version\":1,\"app_version\":\"9\",\
             \"created_unix\":0,\"tweaks\":[\"{key}\",\"{key}\",\"from_the_future\"]}}"
        );
        let list = from_json(&text).unwrap();
        assert_eq!(list.known, [TweakId::ALL[0]]);
        assert_eq!(list.unknown, 1);
    }

    #[test]
    fn other_files_are_refused() {
        for text in ["", "{}", "[1]", r#"{"format":"afla-tweaks-backup"}"#] {
            assert_eq!(from_json(text), Err(BackupError::NotABackup), "{text}");
        }
        let newer = to_json(&[], "9", 0).replace("\"version\": 1", "\"version\": 2");
        assert_eq!(from_json(&newer), Err(BackupError::TooNew));
        let other = to_json(&[], "9", 0).replace(FORMAT, "something-else");
        assert_eq!(from_json(&other), Err(BackupError::NotABackup));
    }

    #[test]
    fn the_plan_sorts_what_can_be_turned_on() {
        let pro = TweakId::ALL.into_iter().find(|id| id.pro_only()).unwrap();
        let mut plain = TweakId::ALL.into_iter().filter(|id| !id.pro_only());
        let (new, on, absent) = (
            plain.next().unwrap(),
            plain.next().unwrap(),
            plain.next().unwrap(),
        );
        let list = TweakList {
            known: vec![absent, on, new, pro],
            unknown: 2,
        };
        let state = |id| Ok(id == on);
        let here = |id| id != absent;
        let base = ImportPlan::new(&list, false, state, here);
        assert_eq!(base.apply, [new]);
        assert_eq!((base.on, base.unknown), (1, 2));
        assert_eq!((base.pro, base.absent), (vec![pro], vec![absent]));
        let full = ImportPlan::new(&list, true, state, here);
        assert_eq!(full.apply.len(), 2);
        assert!(full.apply.contains(&pro) && full.pro.is_empty());
        // One that can't be read is still tried: applying says what is wrong.
        let unread = ImportPlan::new(&list, false, |_| Err("no".into()), here);
        assert_eq!(unread.apply.len(), 2);
    }
}
