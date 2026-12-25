//! Windows' event logs and reliability history for the Diagnostics page:
//! what to ask Windows for, and what its answers mean.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The logs the page shows with a click.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogChoice {
    /// System and Application together.
    #[default]
    Main,
    System,
    Application,
    Setup,
    /// Only administrators can read it: the resident does.
    Security,
}

impl LogChoice {
    pub const ALL: [Self; 5] = [
        Self::Main,
        Self::System,
        Self::Application,
        Self::Setup,
        Self::Security,
    ];

    pub fn source(self) -> Source {
        match self {
            Self::Main => Source::Main,
            Self::System => Source::Log("System".into()),
            Self::Application => Source::Log("Application".into()),
            Self::Setup => Source::Log("Setup".into()),
            Self::Security => Source::Log(SECURITY.into()),
        }
    }
}

pub const SECURITY: &str = "Security";

/// Where events are read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    Main,
    /// A log of this PC, as Windows names it.
    Log(String),
    /// A saved `.evtx` file.
    File(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Period {
    Hour,
    Day,
    #[default]
    Week,
    Month,
    All,
}

impl Period {
    pub const ALL: [Self; 5] = [Self::Hour, Self::Day, Self::Week, Self::Month, Self::All];

    fn hours(self) -> Option<u64> {
        match self {
            Self::Hour => Some(1),
            Self::Day => Some(24),
            Self::Week => Some(24 * 7),
            Self::Month => Some(24 * 30),
            Self::All => None,
        }
    }
}

/// The levels Windows gives events: critical, error, warning, information,
/// verbose. The numbers are Windows' own; 0 counts as information.
pub const LEVELS: [u8; 5] = [1, 2, 3, 4, 5];

/// The place of a level in [`LEVELS`].
pub fn level_index(level: u8) -> usize {
    match level {
        1..=5 => usize::from(level) - 1,
        _ => 3,
    }
}

/// The two parts of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticsTab {
    #[default]
    Reliability,
    Events,
}

/// How the page is seen, kept in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagnosticsView {
    pub tab: DiagnosticsTab,
    pub log: LogChoice,
    pub levels: [bool; 5],
    pub period: Period,
    /// Equal events as one row.
    pub grouped: bool,
    /// Days of reliability shown.
    pub days: u16,
    /// Which records of the reliability history show, in the order of
    /// [`Kind::ALL`].
    pub kinds: [bool; 5],
}

impl Default for DiagnosticsView {
    fn default() -> Self {
        Self {
            tab: DiagnosticsTab::Reliability,
            log: LogChoice::Main,
            levels: [true, true, true, false, false],
            period: Period::Week,
            grouped: false,
            days: 30,
            kinds: [true; 5],
        }
    }
}

/// A view of the events the user saved with a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedView {
    pub name: String,
    pub source: Source,
    pub levels: [bool; 5],
    pub period: Period,
    pub ids: String,
}

/// Windows refuses longer conditions.
const MAX_IDS: usize = 20;

/// `41, 1000-1002, -7036`: numbers, ranges, and with a minus what to leave
/// out. `None` when it isn't that.
fn ids_condition(text: &str) -> Option<Vec<String>> {
    let (mut wanted, mut left_out) = (Vec::new(), Vec::new());
    let number = |text: &str| -> Option<u16> {
        let text = text.trim();
        text.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| text.parse().ok())?
    };
    for part in text.split([',', ';']).map(str::trim) {
        if part.is_empty() {
            continue;
        }
        if let Some(rest) = part.strip_prefix('-') {
            left_out.push(format!("EventID!={}", number(rest)?));
        } else if let Some((from, to)) = part.split_once('-') {
            let (from, to) = (number(from)?, number(to)?);
            wanted.push(format!("(EventID>={from} and EventID<={to})"));
        } else {
            wanted.push(format!("EventID={}", number(part)?));
        }
    }
    if wanted.len() + left_out.len() > MAX_IDS {
        return None;
    }
    let mut all = left_out;
    if !wanted.is_empty() {
        all.push(format!("({})", wanted.join(" or ")));
    }
    Some(all)
}

/// The question for Windows, in its XPath. `None`: the ids can't be read.
pub fn query(levels: [bool; 5], period: Period, ids: &str) -> Option<String> {
    let mut parts = Vec::new();
    if levels.contains(&false) {
        let wanted: Vec<String> = LEVELS
            .iter()
            .zip(levels)
            .filter(|(_, on)| *on)
            .map(|(level, _)| match level {
                4 => "Level=0 or Level=4".to_string(),
                _ => format!("Level={level}"),
            })
            .collect();
        // Nothing chosen: nothing found.
        parts.push(if wanted.is_empty() {
            "Level=255".to_string()
        } else {
            format!("({})", wanted.join(" or "))
        });
    }
    if let Some(hours) = period.hours() {
        parts.push(format!(
            "TimeCreated[timediff(@SystemTime) <= {}]",
            hours * 3_600_000
        ));
    }
    parts.extend(ids_condition(ids)?);
    Some(if parts.is_empty() {
        "*".into()
    } else {
        format!("*[System[{}]]", parts.join(" and "))
    })
}

/// The same question to System and Application together.
pub fn main_query(query: &str) -> String {
    let query = query.replace('&', "&amp;").replace('<', "&lt;");
    let select = |log| format!("<Select Path=\"{log}\">{query}</Select>");
    format!(
        "<QueryList><Query Id=\"0\">{}{}</Query></QueryList>",
        select("System"),
        select("Application")
    )
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub log: String,
    /// Its number in the log.
    pub record: u64,
    /// Milliseconds since 1970, UTC.
    pub time: i64,
    pub level: u8,
    pub source: String,
    pub id: u32,
    pub computer: String,
    pub process: u32,
    pub thread: u32,
    pub message: String,
}

/// What only the open event shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventDetail {
    pub user: String,
    pub task: String,
    pub opcode: String,
    pub keywords: String,
    pub xml: String,
}

/// A log of this PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogInfo {
    pub name: String,
    pub enabled: bool,
    /// The five of Windows can't be turned off.
    pub classic: bool,
    /// None: only administrators can tell.
    pub records: Option<u64>,
    pub bytes: Option<u64>,
    pub max_bytes: u64,
}

/// The events whose source, id or message has all these words, equal ones
/// together when `grouped` (the most frequent first): the position of the
/// newest, and how many.
pub fn visible(events: &[Event], search: &str, grouped: bool) -> Vec<(usize, usize)> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let found = events.iter().enumerate().filter(|(_, event)| {
        words.is_empty() || {
            let text = format!("{} {} {}", event.source, event.id, event.message).to_lowercase();
            words.iter().all(|word| text.contains(word))
        }
    });
    if !grouped {
        return found.map(|(index, _)| (index, 1)).collect();
    }
    let mut groups: BTreeMap<(&str, u32, u8), (usize, usize)> = BTreeMap::new();
    for (index, event) in found {
        groups
            .entry((&event.source, event.id, event.level))
            .or_insert((index, 0))
            .1 += 1;
    }
    let mut groups: Vec<_> = groups.into_values().collect();
    groups.sort_by_key(|(index, count)| (std::cmp::Reverse(*count), *index));
    groups
}

/// The values an event carries, from its XML: for the events whose program
/// left no text to Windows.
pub fn event_data(xml: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<Data") {
        rest = &rest[start + 5..];
        let Some(open) = rest.find('>') else {
            break;
        };
        let (tag, after) = (&rest[..open], &rest[open + 1..]);
        rest = after;
        if tag.ends_with('/') {
            continue;
        }
        let Some(end) = after.find("</Data>") else {
            break;
        };
        let value = plain(&after[..end]);
        let name = tag
            .split_once("Name=")
            .and_then(|(_, name)| name.trim().get(1..name.trim().len().checked_sub(1)?))
            .unwrap_or_default();
        if !value.trim().is_empty() {
            found.push(if name.is_empty() {
                value
            } else {
                format!("{name}: {value}")
            });
        }
        rest = &after[end..];
    }
    found
}

fn plain(xml: &str) -> String {
    xml.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

// ---------------------------------------------------------------- Reliability

/// The rows of Windows' reliability history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    AppFailure,
    WindowsFailure,
    OtherFailure,
    Warning,
    Info,
}

impl Kind {
    pub const ALL: [Self; 5] = [
        Self::AppFailure,
        Self::WindowsFailure,
        Self::OtherFailure,
        Self::Warning,
        Self::Info,
    ];

    /// What a record says. `outcome`: the fourth value of Windows Installer's
    /// records, 0 when it worked (3010: after a restart).
    pub fn of(source: &str, id: u32, outcome: &str) -> Self {
        match (source, id) {
            ("Application Error" | "Application Hang" | ".NET Runtime", _) => Self::AppFailure,
            ("Microsoft-Windows-WER-SystemErrorReporting", _)
            | ("EventLog", 6008)
            | ("Microsoft-Windows-Kernel-Power", 41) => Self::WindowsFailure,
            ("MsiInstaller", 11708 | 11725 | 1024) => Self::Warning,
            ("MsiInstaller", 1033..=1038) if !matches!(outcome, "0" | "3010" | "") => Self::Warning,
            ("Microsoft-Windows-WindowsUpdateClient", 20) => Self::Warning,
            (
                "MsiInstaller"
                | "Microsoft-Windows-WindowsUpdateClient"
                | "Microsoft-Windows-UserPnp"
                | "EventLog",
                _,
            ) => Self::Info,
            _ => Self::OtherFailure,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Seconds since 1970, UTC.
    pub time: i64,
    pub kind: Kind,
    pub source: String,
    pub id: u32,
    pub product: String,
    pub message: String,
}

impl Record {
    /// Whether its program, source, number or text has all these words
    /// (lowercase).
    pub fn has(&self, words: &[String]) -> bool {
        words.is_empty() || {
            let text = format!(
                "{} {} {} {}",
                self.product, self.source, self.id, self.message
            )
            .to_lowercase();
            words.iter().all(|word| text.contains(word))
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reliability {
    /// When, and Windows' index from 1 to 10.
    pub index: Vec<(i64, f64)>,
    /// Newest first.
    pub records: Vec<Record>,
}

/// A day of the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    /// Days since 1970, in the user's time.
    pub number: i64,
    /// The last index of the day; days with the PC off have none.
    pub index: Option<f64>,
    /// How many records of each [`Kind`].
    pub counts: [usize; 5],
}

/// The last `days` days up to today. `local`: a UTC time in the user's.
pub fn days(found: &Reliability, today: i64, days: u16, local: impl Fn(i64) -> i64) -> Vec<Day> {
    let first = today - i64::from(days) + 1;
    let mut out: Vec<Day> = (first..=today)
        .map(|number| Day {
            number,
            index: None,
            counts: [0; 5],
        })
        .collect();
    let place = |time: i64| usize::try_from(day_of(local(time)) - first).ok();
    let mut newest = vec![i64::MIN; out.len()];
    for (time, index) in &found.index {
        if let Some(day) = place(*time).filter(|day| *day < out.len())
            && newest[day] < *time
        {
            newest[day] = *time;
            out[day].index = Some(*index);
        }
    }
    for record in &found.records {
        if let Some(day) = place(record.time).and_then(|day| out.get_mut(day)) {
            day.counts[record.kind as usize] += 1;
        }
    }
    out
}

pub fn day_of(local: i64) -> i64 {
    local.div_euclid(86_400)
}

/// The programs that failed most, with how many times.
pub fn worst(records: &[Record], since: i64) -> Vec<(String, usize)> {
    let mut found: BTreeMap<&str, usize> = BTreeMap::new();
    for record in records {
        if record.kind == Kind::AppFailure && record.time >= since && !record.product.is_empty() {
            *found.entry(&record.product).or_default() += 1;
        }
    }
    let mut found: Vec<_> = found
        .into_iter()
        .map(|(name, count)| (name.to_string(), count))
        .collect();
    found.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    found.truncate(3);
    found
}

/// WMI's `20261222200000.000000-000`, in seconds since 1970, UTC.
pub fn wmi_time(text: &str) -> Option<i64> {
    let part = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(4, 6)?, part(6, 8)?);
    let seconds = part(8, 10)? * 3600 + part(10, 12)? * 60 + part(12, 14)?;
    // The offset from UTC, in minutes.
    let offset = text.get(21..).and_then(|offset| offset.parse::<i64>().ok());
    // Days since 1970 of a Gregorian date, years starting in March.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    Some(days * 86_400 + seconds - offset.unwrap_or(0) * 60)
}

/// A table for a spreadsheet, a line for each row.
pub fn csv(rows: impl IntoIterator<Item = Vec<String>>) -> String {
    let mut out = String::from("\u{feff}");
    for row in rows {
        let cells: Vec<String> = row
            .iter()
            .map(|cell| {
                // A text that starts so would run as a formula.
                let guard = if cell.starts_with(['=', '+', '-', '@']) {
                    "'"
                } else {
                    ""
                };
                format!("\"{guard}{}\"", cell.replace('"', "\"\""))
            })
            .collect();
        out.push_str(&cells.join(";"));
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_is_found_by_any_of_its_words() {
        let record = Record {
            time: 0,
            kind: Kind::AppFailure,
            source: "Application Error".into(),
            id: 1000,
            product: "Game.exe".into(),
            message: "Faulting module: Engine.dll".into(),
        };
        let has = |text: &str| {
            let words: Vec<String> = text.split_whitespace().map(str::to_string).collect();
            record.has(&words)
        };
        assert!(has("") && has("game") && has("1000 engine"));
        assert!(!has("game driver"));
    }

    #[test]
    fn a_file_from_before_the_types_shows_them_all() {
        let view: DiagnosticsView = serde_json::from_str("{}").unwrap();
        assert_eq!(view.kinds, [true; 5]);
        let chosen = DiagnosticsView {
            kinds: [true, false, true, false, true],
            ..view
        };
        let text = serde_json::to_string(&chosen).unwrap();
        assert_eq!(
            serde_json::from_str::<DiagnosticsView>(&text)
                .unwrap()
                .kinds,
            chosen.kinds
        );
    }

    #[test]
    fn questions_for_windows() {
        let all = [true; 5];
        assert_eq!(query(all, Period::All, "").unwrap(), "*");
        assert_eq!(
            query(
                [true, true, false, true, false],
                Period::Day,
                " 41, 1000-1002; -7036 "
            )
            .unwrap(),
            "*[System[(Level=1 or Level=2 or Level=0 or Level=4) and \
             TimeCreated[timediff(@SystemTime) <= 86400000] and EventID!=7036 and \
             (EventID=41 or (EventID>=1000 and EventID<=1002))]]"
        );
        assert_eq!(
            query([false; 5], Period::All, "").unwrap(),
            "*[System[Level=255]]"
        );
        for wrong in ["abc", "1-", "--1", "70000", "1 or 1=1", "+5"] {
            assert_eq!(query(all, Period::All, wrong), None, "{wrong}");
        }
        assert!(main_query("*[a <= 1]").contains("<Select Path=\"System\">*[a &lt;= 1]</Select>"));
    }

    fn event(source: &str, id: u32, message: &str) -> Event {
        Event {
            source: source.into(),
            id,
            level: 2,
            message: message.into(),
            ..Default::default()
        }
    }

    #[test]
    fn events_are_searched_and_grouped() {
        let all = [
            event("Disk", 7, "bad block"),
            event("DCOM", 10016, "no permission"),
            event("DCOM", 10016, "no permission"),
        ];
        assert_eq!(visible(&all, "", false).len(), 3);
        assert_eq!(visible(&all, "disk BLOCK", false), [(0, 1)]);
        assert_eq!(visible(&all, "10016", true), [(1, 2)]);
        assert_eq!(visible(&all, "", true), [(1, 2), (0, 1)]);
    }

    #[test]
    fn values_come_out_of_the_xml() {
        let xml = "<EventData><Data Name='a'>x &lt; y</Data><Data/><Data>two</Data>\
                   <Data Name=\"b\"></Data></EventData>";
        assert_eq!(event_data(xml), ["a: x < y", "two"]);
        assert!(event_data("<Data Name='a'>cut").is_empty());
    }

    #[test]
    fn records_say_what_happened() {
        assert_eq!(Kind::of("Application Hang", 1002, ""), Kind::AppFailure);
        assert_eq!(Kind::of("EventLog", 6008, ""), Kind::WindowsFailure);
        assert_eq!(Kind::of("MsiInstaller", 1033, "0"), Kind::Info);
        assert_eq!(Kind::of("MsiInstaller", 1033, "1603"), Kind::Warning);
        assert_eq!(Kind::of("disk", 7, ""), Kind::OtherFailure);
    }

    #[test]
    fn days_keep_the_last_index_and_the_counts() {
        let day = 86_400;
        let record = |time, kind, product: &str| Record {
            time,
            kind,
            source: String::new(),
            id: 0,
            product: product.into(),
            message: String::new(),
        };
        let found = Reliability {
            index: vec![(10 * day + 7200, 5.), (10 * day + 3600, 9.), (2 * day, 1.)],
            records: vec![
                record(11 * day, Kind::AppFailure, "a.exe"),
                record(10 * day, Kind::AppFailure, "a.exe"),
                record(10 * day, Kind::AppFailure, "b.exe"),
                record(day, Kind::AppFailure, "old.exe"),
            ],
        };
        let shown = days(&found, 11, 3, |time| time);
        assert_eq!(shown.len(), 3);
        assert_eq!((shown[0].number, shown[0].index), (9, None));
        assert_eq!(shown[1].index, Some(5.));
        assert_eq!((shown[1].counts[0], shown[2].counts[0]), (2, 1));
        assert_eq!(
            worst(&found.records, 9 * day),
            [("a.exe".to_string(), 2), ("b.exe".to_string(), 1)]
        );
    }

    #[test]
    fn times_and_tables() {
        assert_eq!(wmi_time("19700101000000.000000-000"), Some(0));
        assert_eq!(wmi_time("20261222200000.000000-000"), Some(1_797_969_600));
        assert_eq!(wmi_time("20261222210000.000000+060"), Some(1_797_969_600));
        assert_eq!(wmi_time("2026"), None);
        assert_eq!(
            csv([vec!["a\"b".into(), "=1+1".into()]]),
            "\u{feff}\"a\"\"b\";\"'=1+1\"\r\n"
        );
    }
}
