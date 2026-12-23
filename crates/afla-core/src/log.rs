//! The app's log: everything it applied (optimizations, backups, presets,
//! imports), the notifications it raised and every error, with its time to the
//! second. Kept as one JSON line per entry in logs.jsonl; shown on the Logs
//! page in Pro mode. Entries that changed something keep how to take it back
//! (`LogUndo`): the Logs page can undo one, or everything from one onwards.

use serde::{Deserialize, Serialize};

use crate::settings::Settings;
use crate::tweaks::TweakId;

/// The most entries kept; older ones are dropped when the file is written.
pub const MAX_ENTRIES: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    /// Something done or noticed.
    Info,
    /// Something went wrong.
    Error,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Milliseconds since 1970-01-01 UTC.
    pub unix_ms: u64,
    pub level: LogLevel,
    pub text: String,
    /// The system's error code, when there is one ("5", "0x80070005").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// How to take this change back, when it can be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<LogUndo>,
    /// It was taken back from the Logs page.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undone: bool,
    /// What part of the app or the PC it is about (entries from before tags
    /// have none: see [`LogEntry::tag`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<LogTag>,
}

/// What an entry is about, for the tags and filters of the Logs page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogTag {
    /// AFLA TWEAKS itself: settings (theme, menu...), presets, profile, updates.
    App,
    /// A change inside Windows: the optimizations.
    Windows,
    /// Actions on running programs: priority, end task, restart Explorer.
    Processes,
    /// Backups made, restored, renamed, deleted, exported, imported.
    Backup,
    /// Programs installed with WinGet.
    Install,
    /// Notifications the app raised.
    Notifications,
}

impl LogTag {
    pub const ALL: [LogTag; 6] = [
        LogTag::App,
        LogTag::Windows,
        LogTag::Processes,
        LogTag::Backup,
        LogTag::Install,
        LogTag::Notifications,
    ];

    /// Place in `ALL` (and in the translated names).
    pub fn index(self) -> usize {
        self as usize
    }
}

/// How an operation went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogOutcome {
    Success,
    Error,
}

/// The Logs page's filters, kept with the settings (the search text is not).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogFilter {
    /// Only entries with this tag.
    pub tag: Option<LogTag>,
    /// Only operations that went this way.
    pub outcome: Option<LogOutcome>,
}

impl LogFilter {
    /// Whether `entry` passes the filters and holds `query` (in its text or
    /// error code; upper or lower case don't matter).
    pub fn keeps(&self, entry: &LogEntry, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        self.tag.is_none_or(|tag| entry.tag() == tag)
            && self
                .outcome
                .is_none_or(|outcome| entry.outcome() == outcome)
            && (query.is_empty()
                || entry.text.to_lowercase().contains(&query)
                || entry
                    .code
                    .as_deref()
                    .is_some_and(|code| code.to_lowercase().contains(&query)))
    }

    pub fn is_on(&self) -> bool {
        self.tag.is_some() || self.outcome.is_some()
    }
}

/// How many entries have each tag (in `LogTag::ALL` order), and how many went
/// well and how many failed.
pub fn counts(entries: &[LogEntry]) -> ([usize; 6], usize, usize) {
    let mut tags = [0; 6];
    let mut errors = 0;
    for entry in entries {
        tags[entry.tag().index()] += 1;
        if entry.outcome() == LogOutcome::Error {
            errors += 1;
        }
    }
    (tags, entries.len() - errors, errors)
}

/// What a change was, so it can be taken back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LogUndo {
    /// The settings before and after the change.
    Settings {
        before: Box<Settings>,
        after: Box<Settings>,
    },
    /// An optimization was switched; `was_on` is how it was before.
    Tweak { id: TweakId, was_on: bool },
}

/// The names of the settings a change touched (as in settings.json).
pub fn changed_settings(before: &Settings, after: &Settings) -> Vec<String> {
    let (Ok(serde_json::Value::Object(before)), Ok(serde_json::Value::Object(after))) =
        (serde_json::to_value(before), serde_json::to_value(after))
    else {
        return Vec::new();
    };
    after
        .iter()
        .filter(|(key, value)| before.get(*key) != Some(*value))
        .map(|(key, _)| key.clone())
        .collect()
}

/// Takes back one settings change: the settings it touched go back to how they
/// were before it; everything else stays as it is now.
pub fn revert_settings(current: &Settings, before: &Settings, after: &Settings) -> Settings {
    let (Ok(serde_json::Value::Object(mut now)), Ok(serde_json::Value::Object(then))) =
        (serde_json::to_value(current), serde_json::to_value(before))
    else {
        return *current;
    };
    for key in changed_settings(before, after) {
        if let Some(value) = then.get(&key) {
            now.insert(key, value.clone());
        }
    }
    serde_json::from_value(serde_json::Value::Object(now)).unwrap_or(*current)
}

impl LogEntry {
    pub fn info(unix_ms: u64, text: impl Into<String>) -> Self {
        Self {
            unix_ms,
            level: LogLevel::Info,
            text: text.into(),
            code: None,
            undo: None,
            undone: false,
            tag: None,
        }
    }

    /// A change that can be taken back.
    pub fn change(unix_ms: u64, text: impl Into<String>, undo: LogUndo) -> Self {
        Self {
            undo: Some(undo),
            ..Self::info(unix_ms, text)
        }
    }

    /// An error; its code is read from the system's message.
    pub fn error(unix_ms: u64, text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            unix_ms,
            level: LogLevel::Error,
            code: error_code(&text),
            text,
            undo: None,
            undone: false,
            tag: None,
        }
    }

    /// The same, with its tag.
    pub fn tagged(mut self, tag: LogTag) -> Self {
        self.tag = Some(tag);
        self
    }

    /// Its tag; entries from before tags get one from what they changed
    /// (an optimization: Windows; everything else: the app).
    pub fn tag(&self) -> LogTag {
        self.tag.unwrap_or(match self.undo {
            Some(LogUndo::Tweak { .. }) => LogTag::Windows,
            _ => LogTag::App,
        })
    }

    pub fn outcome(&self) -> LogOutcome {
        match self.level {
            LogLevel::Info => LogOutcome::Success,
            LogLevel::Error => LogOutcome::Error,
        }
    }

    pub fn to_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// A crash: the app stopped on an unexpected error. The entry says so
/// (`prefix`, translated), with the version, what went wrong and the code
/// file and line where it happened (the file's name only: a full path could
/// hold the user's name).
pub fn crash(
    unix_ms: u64,
    prefix: &str,
    version: &str,
    message: &str,
    file: Option<&str>,
    line: u32,
) -> LogEntry {
    let place = file
        .map(|file| {
            let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
            format!(" ({name}:{line})")
        })
        .unwrap_or_default();
    LogEntry::error(unix_ms, format!("{prefix} · v{version}: {message}{place}")).tagged(LogTag::App)
}

/// Reads a log file, oldest first, skipping lines that aren't entries.
pub fn parse(text: &str) -> Vec<LogEntry> {
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// Writes a log file, keeping the newest [`MAX_ENTRIES`].
pub fn to_text(entries: &[LogEntry]) -> String {
    let start = entries.len().saturating_sub(MAX_ENTRIES);
    let mut text = String::new();
    for entry in &entries[start..] {
        text.push_str(&entry.to_line());
        text.push('\n');
    }
    text
}

/// Drops the entries older than `days` (0 keeps them all); whether any went.
pub fn keep_days(entries: &mut Vec<LogEntry>, now_ms: u64, days: u16) -> bool {
    if days == 0 {
        return false;
    }
    let oldest = now_ms.saturating_sub(u64::from(days) * 24 * 3600 * 1000);
    let before = entries.len();
    entries.retain(|entry| entry.unix_ms >= oldest);
    entries.len() != before
}

/// The error code in a system message: "Access denied. (os error 5)" gives
/// "5", "failed with 0x80070005" gives "0x80070005".
pub fn error_code(message: &str) -> Option<String> {
    if let Some(start) = message.find("os error ") {
        let digits: String = message[start + 9..]
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '-')
            .collect();
        if !digits.is_empty() {
            return Some(digits);
        }
    }
    let lower = message.to_ascii_lowercase();
    let start = lower.find("0x")?;
    let hex: String = message[start + 2..]
        .chars()
        .take_while(|c| c.is_ascii_hexdigit())
        .collect();
    (!hex.is_empty()).then(|| format!("0x{}", hex.to_ascii_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_entries_leave_after_the_chosen_days() {
        const DAY: u64 = 24 * 3600 * 1000;
        let now = 100 * DAY;
        let all: Vec<LogEntry> = [1, 60, 92, 93, 100]
            .map(|day| LogEntry::info(day * DAY, "x"))
            .into();
        let mut kept = all.clone();
        assert!(!keep_days(&mut kept, now, 0));
        assert_eq!(kept.len(), 5);
        assert!(keep_days(&mut kept, now, 7));
        assert_eq!(kept.len(), 2);
        assert!(!keep_days(&mut kept, now, 7));
    }

    #[test]
    fn a_crash_is_an_app_error_without_the_full_path() {
        let entry = crash(
            5,
            "Errore grave",
            "0.0.1",
            "index out of bounds",
            Some(r"C:\Users\Someone\.cargo\registry\src\gpui\div.rs"),
            703,
        );
        assert_eq!(entry.level, LogLevel::Error);
        assert_eq!(entry.tag(), LogTag::App);
        assert_eq!(
            entry.text,
            "Errore grave · v0.0.1: index out of bounds (div.rs:703)"
        );
        assert!(!entry.text.contains("Someone"));
        // A crash line added to a log file reads back with the rest.
        let text = format!(
            "{}{}\n",
            to_text(&[LogEntry::info(1, "a")]),
            entry.to_line()
        );
        assert_eq!(parse(&text).len(), 2);
    }

    #[test]
    fn tags_are_kept_and_old_entries_get_one() {
        let tagged = LogEntry::info(1, "Backup creato").tagged(LogTag::Backup);
        let read = parse(&tagged.to_line());
        assert_eq!(read[0].tag(), LogTag::Backup);
        let old_tweak = r#"{"unix_ms":2,"level":"info","text":"x","undo":{"kind":"tweak","id":"game_dvr","was_on":true}}"#;
        assert_eq!(parse(old_tweak)[0].tag(), LogTag::Windows);
        let old_plain = r#"{"unix_ms":3,"level":"error","text":"y"}"#;
        assert_eq!(parse(old_plain)[0].tag(), LogTag::App);
        assert_eq!(parse(old_plain)[0].outcome(), LogOutcome::Error);
    }

    #[test]
    fn filters_count_and_search() {
        let entries = vec![
            LogEntry::info(1, "Tema cambiato").tagged(LogTag::App),
            LogEntry::error(2, "Termina attività non riuscita (os error 5)")
                .tagged(LogTag::Processes),
            LogEntry::info(3, "Backup creato").tagged(LogTag::Backup),
        ];
        let (tags, ok, failed) = counts(&entries);
        assert_eq!(tags[LogTag::App.index()], 1);
        assert_eq!(tags[LogTag::Processes.index()], 1);
        assert_eq!((ok, failed), (2, 1));
        let errors = LogFilter {
            outcome: Some(LogOutcome::Error),
            ..LogFilter::default()
        };
        assert_eq!(entries.iter().filter(|e| errors.keeps(e, "")).count(), 1);
        let none = LogFilter::default();
        assert_eq!(
            entries.iter().filter(|e| none.keeps(e, "BACKUP")).count(),
            1
        );
        // The error code is searched too.
        assert_eq!(entries.iter().filter(|e| none.keeps(e, "5")).count(), 1);
        let app = LogFilter {
            tag: Some(LogTag::App),
            ..LogFilter::default()
        };
        assert!(app.is_on() && !none.is_on());
        assert_eq!(entries.iter().filter(|e| app.keeps(e, "tema")).count(), 1);
    }

    #[test]
    fn finds_error_codes() {
        assert_eq!(
            error_code("Accesso negato. (os error 5)").as_deref(),
            Some("5")
        );
        assert_eq!(
            error_code("RegSetValueEx failed: 0x80070005").as_deref(),
            Some("0x80070005")
        );
        assert_eq!(error_code("file not found"), None);
        assert_eq!(error_code("0x"), None);
    }

    #[test]
    fn round_trips_and_keeps_the_newest() {
        let mut entries: Vec<LogEntry> = (0..MAX_ENTRIES as u64 + 5)
            .map(|i| LogEntry::info(i, format!("entry {i}")))
            .collect();
        entries.push(LogEntry::error(99_999, "boom (os error 2)"));
        let back = parse(&to_text(&entries));
        assert_eq!(back.len(), MAX_ENTRIES);
        assert_eq!(back.last().unwrap().code.as_deref(), Some("2"));
        assert_eq!(back.last().unwrap().level, LogLevel::Error);
        assert_eq!(back[0].unix_ms, 6);
    }

    #[test]
    fn one_settings_change_is_taken_back_alone() {
        let start = Settings::default();
        let mut first = start;
        first.text_scale = 120;
        let mut second = first;
        second.smooth_scroll = !start.smooth_scroll;
        assert_eq!(
            changed_settings(&start, &first),
            vec!["text_scale".to_string()]
        );
        // Undoing the first change keeps the second one.
        let back = revert_settings(&second, &start, &first);
        assert_eq!(back.text_scale, start.text_scale);
        assert_eq!(back.smooth_scroll, second.smooth_scroll);
    }

    #[test]
    fn changes_round_trip_with_how_to_undo_them() {
        let entry = LogEntry::change(
            5,
            "Mouse",
            LogUndo::Tweak {
                id: TweakId::PointerPrecision,
                was_on: false,
            },
        );
        let back = parse(&to_text(std::slice::from_ref(&entry)));
        assert_eq!(back, vec![entry]);
        assert!(!LogEntry::info(1, "x").to_line().contains("undone"));
    }

    #[test]
    fn skips_broken_lines() {
        let line = LogEntry::info(1, "ok").to_line();
        assert_eq!(parse(&format!("{line}\nnot json\n{line}\n")).len(), 2);
    }
}
