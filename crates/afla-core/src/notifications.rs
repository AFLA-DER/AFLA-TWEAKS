//! The app's notifications: things that happened that the user may want to see
//! later, like an update that was installed. They stay on this PC.

use serde::{Deserialize, Serialize};

/// The most notifications kept; older ones go.
pub const MAX_NOTIFICATIONS: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NotificationKind {
    /// The app runs a newer version than last time.
    UpdateInstalled { version: String },
    /// A newer version can be downloaded.
    UpdateAvailable { version: String },
    /// The Windows drive has little free space left.
    LowDiskSpace { drive: String, free_bytes: u64 },
    /// The graphics card (`card`) or the processor stayed too hot for some
    /// minutes.
    TooHot { card: bool, degrees: f64 },
    /// The cleanup that starts by itself did its work.
    CleanupDone { freed_bytes: u64, files: u64 },
    /// No backup yet (`days` None), or the newest is this many days old.
    BackupDue { days: Option<u64> },
    /// An optimization was switched on or off (`ok`), or couldn't be; `detail`
    /// is the system's message when it failed.
    TweakResult {
        title: String,
        on: bool,
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    /// The profile editor saved the name and picture, or couldn't (`problem`).
    ProfileSaved {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        problem: Option<ProfileProblem>,
    },
    /// The scheduled check found updates for `count` programs (28/11/2026).
    ProgramUpdates { count: u32 },
    /// Scheduled or put-off installs and updates are done: `done` went well,
    /// `failed` did not. Kept for the notifications saved before 29/11/2026.
    ProgramsUpdated { done: u32, failed: u32 },
    /// Installs, updates or uninstalls are over (29/11/2026, the user's
    /// request): the names that went well and those that did not.
    ProgramsFinished {
        action: ProgramAction,
        done: Vec<String>,
        failed: Vec<String>,
    },
    /// The resident made a change with the administrator that this window
    /// did not ask for (11/12/2026): what changed and the program that asked.
    AdminElsewhere { what: String, program: String },
    /// The first time the window's X kept AFLA TWEAKS running: where to find
    /// it, and how to close it completely.
    TrayHint,
    /// The user's own color does not read on the theme just chosen: the red
    /// stands in for it there.
    AccentRefused { theme: crate::settings::ThemeChoice },
}

/// What was done to programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgramAction {
    Install,
    Update,
    Uninstall,
}

/// Why a profile couldn't be saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileProblem {
    /// The picture is over the size limit.
    TooBig,
    /// The file isn't a picture the app can read.
    NotAPicture,
    /// Writing the profile file failed.
    NotSaved,
}

impl NotificationKind {
    /// Same subject: the same version, or the same drive.
    fn same_subject(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::UpdateInstalled { version: a }, Self::UpdateInstalled { version: b })
            | (Self::UpdateAvailable { version: a }, Self::UpdateAvailable { version: b }) => {
                a == b
            }
            (Self::LowDiskSpace { drive: a, .. }, Self::LowDiskSpace { drive: b, .. }) => a == b,
            (Self::BackupDue { .. }, Self::BackupDue { .. }) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    pub id: u64,
    pub created_unix: u64,
    pub read: bool,
    #[serde(flatten)]
    pub kind: NotificationKind,
}

/// Every notification, newest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NotificationList {
    pub items: Vec<Notification>,
    /// The app version of the last launch, to notice an update.
    pub last_version: Option<String>,
    next_id: u64,
}

/// What is read back from the file: entries of unknown kinds (from a newer
/// version) are skipped instead of losing the whole list.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Saved {
    items: Vec<serde_json::Value>,
    last_version: Option<String>,
    next_id: u64,
}

impl NotificationList {
    pub fn from_json(text: &str) -> Self {
        let saved: Saved = serde_json::from_str(text).unwrap_or_default();
        let items: Vec<Notification> = saved
            .items
            .into_iter()
            .filter_map(|item| serde_json::from_value(item).ok())
            .take(MAX_NOTIFICATIONS)
            .collect();
        let next_id = items
            .iter()
            .map(|item| item.id + 1)
            .max()
            .unwrap_or(0)
            .max(saved.next_id);
        Self {
            items,
            last_version: saved.last_version,
            next_id,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Adds a notification on top and returns its id.
    pub fn push(&mut self, kind: NotificationKind, now_unix: u64) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.items.insert(
            0,
            Notification {
                id,
                created_unix: now_unix,
                read: false,
                kind,
            },
        );
        self.items.truncate(MAX_NOTIFICATIONS);
        id
    }

    /// Adds it only if there isn't one about the same thing from the last
    /// `within_secs`, so a lasting condition doesn't fill the list.
    pub fn push_unless_recent(
        &mut self,
        kind: NotificationKind,
        now_unix: u64,
        within_secs: u64,
    ) -> Option<u64> {
        let recent = self.items.iter().any(|item| {
            item.kind.same_subject(&kind)
                && now_unix.saturating_sub(item.created_unix) < within_secs
        });
        (!recent).then(|| self.push(kind, now_unix))
    }

    /// At every launch: when the version differs from last time, the app was updated.
    /// The very first launch notifies nothing.
    pub fn on_launch(&mut self, version: &str, now_unix: u64) {
        if let Some(previous) = &self.last_version
            && previous != version
        {
            self.push(
                NotificationKind::UpdateInstalled {
                    version: version.to_string(),
                },
                now_unix,
            );
        }
        self.last_version = Some(version.to_string());
    }

    pub fn unread_count(&self) -> usize {
        self.items.iter().filter(|item| !item.read).count()
    }

    pub fn mark_all_read(&mut self) {
        for item in &mut self.items {
            item.read = true;
        }
    }

    pub fn mark_read(&mut self, id: u64) {
        if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
            item.read = true;
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(free: u64) -> NotificationKind {
        NotificationKind::LowDiskSpace {
            drive: "C:".into(),
            free_bytes: free,
        }
    }

    #[test]
    fn an_update_is_noticed_only_after_the_first_launch() {
        let mut list = NotificationList::default();
        list.on_launch("0.0.1", 10);
        assert!(list.items.is_empty());
        list.on_launch("0.0.1", 20);
        assert!(list.items.is_empty());
        list.on_launch("0.0.2", 30);
        assert_eq!(
            list.items[0].kind,
            NotificationKind::UpdateInstalled {
                version: "0.0.2".into()
            }
        );
        assert_eq!(list.unread_count(), 1);
    }

    #[test]
    fn profile_results_round_trip() {
        let mut list = NotificationList::default();
        list.push(NotificationKind::ProfileSaved { problem: None }, 1);
        list.push(
            NotificationKind::ProfileSaved {
                problem: Some(ProfileProblem::TooBig),
            },
            2,
        );
        let json = list.to_json();
        assert!(json.contains(r#""kind": "profile_saved""#));
        assert!(json.contains(r#""problem": "too_big""#));
        assert_eq!(NotificationList::from_json(&json), list);
    }

    #[test]
    fn newest_first_and_never_more_than_the_limit() {
        let mut list = NotificationList::default();
        for now in 0..(MAX_NOTIFICATIONS as u64 + 5) {
            list.push(disk(now), now);
        }
        assert_eq!(list.items.len(), MAX_NOTIFICATIONS);
        assert_eq!(list.items[0].created_unix, MAX_NOTIFICATIONS as u64 + 4);
    }

    #[test]
    fn a_lasting_problem_is_not_repeated() {
        let mut list = NotificationList::default();
        assert!(list.push_unless_recent(disk(1), 1000, 3600).is_some());
        assert!(list.push_unless_recent(disk(2), 2000, 3600).is_none());
        assert!(list.push_unless_recent(disk(3), 5000, 3600).is_some());
    }

    #[test]
    fn reading_and_clearing() {
        let mut list = NotificationList::default();
        let first = list.push(disk(1), 1);
        list.push(disk(2), 2);
        list.mark_read(first);
        assert_eq!(list.unread_count(), 1);
        list.mark_all_read();
        assert_eq!(list.unread_count(), 0);
        list.clear();
        assert!(list.items.is_empty());
    }

    #[test]
    fn unknown_kinds_are_skipped_and_ids_keep_growing() {
        let mut list = NotificationList::default();
        list.push(disk(1), 1);
        let mut json: serde_json::Value = serde_json::from_str(&list.to_json()).unwrap();
        json["items"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"id": 7, "created_unix": 2, "read": false, "kind": "from_the_future"}));
        let mut read = NotificationList::from_json(&json.to_string());
        assert_eq!(read.items.len(), 1);
        let id = read.push(disk(2), 3);
        assert!(id > read.items[1].id);
        assert_eq!(
            NotificationList::from_json("not json"),
            NotificationList::default()
        );
    }

    #[test]
    fn the_tray_hint_is_just_its_kind() {
        let json = serde_json::to_value(&NotificationKind::TrayHint).unwrap();
        assert_eq!(json, serde_json::json!({"kind": "tray_hint"}));
        assert_eq!(
            serde_json::from_value::<NotificationKind>(json).unwrap(),
            NotificationKind::TrayHint
        );
        let mut list = NotificationList::default();
        list.push(disk(1), 1);
        let id = list.push(NotificationKind::TrayHint, 2);
        let text = list.to_json();
        assert!(text.contains(r#""kind": "tray_hint""#));
        let read = NotificationList::from_json(&text);
        assert_eq!(read, list);
        assert_eq!(read.items[0].id, id);
        assert_eq!(read.items[0].kind, NotificationKind::TrayHint);
    }

    #[test]
    fn a_file_from_before_the_tray_hint_still_loads() {
        let old = r#"{
          "items": [
            { "id": 3, "created_unix": 30, "read": false, "kind": "admin_elsewhere",
              "what": "Telemetria", "program": "AFLA TWEAKS" },
            { "id": 2, "created_unix": 20, "read": true, "kind": "backup_due", "days": null },
            { "id": 1, "created_unix": 10, "read": false, "kind": "low_disk_space",
              "drive": "C:", "free_bytes": 1024 }
          ],
          "last_version": "0.1.0",
          "next_id": 4
        }"#;
        let mut list = NotificationList::from_json(old);
        assert_eq!(list.items.len(), 3);
        assert_eq!(list.last_version.as_deref(), Some("0.1.0"));
        assert_eq!(list.unread_count(), 2);
        assert_eq!(list.push(NotificationKind::TrayHint, 40), 4);
    }
}
