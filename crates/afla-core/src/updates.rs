//! Update check: reading the latest release that GitHub reports and comparing
//! it with the running version. No network code here: the app fetches the text
//! (only when the user chose automatic updates) and hands it over.

use serde::{Deserialize, Serialize};

use crate::settings::Language;

/// How the user wants to hear about new versions. Chosen in the first-run
/// setup and in Settings › About.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateMode {
    /// About once a day, also while only the icon is left, the app asks GitHub
    /// for the latest version (the default, shown and changeable in the
    /// first-run setup). "automatic" until 0.2.1.
    #[default]
    #[serde(alias = "automatic")]
    Daily,
    /// Each time the window opens, never in the background.
    AtLaunch,
    /// The app never connects on its own.
    Manual,
}

impl UpdateMode {
    /// Whether the app asks GitHub by itself.
    pub fn automatic(self) -> bool {
        self != Self::Manual
    }
}

/// How long automatic updates wait between two checks while the app stays in
/// the background.
pub const CHECK_EVERY_SECS: u64 = 24 * 60 * 60;

/// The last check that got an answer, kept in `update-check.json`: the
/// background check waits its turn and tells each version only once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckRecord {
    /// When, in Unix seconds.
    pub checked: u64,
    /// The newest version the user was told about.
    pub told: String,
    /// What GitHub answered for that version, so the window offers it again
    /// without asking before a day has passed.
    pub found: Option<LatestRelease>,
}

impl CheckRecord {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str::<Self>(text)
            .map(|mut record| {
                // The file is the user's to edit: the same rule as for an answer.
                if let Some(found) = &mut record.found {
                    found.page = found.page.take().filter(|url| on_github(url));
                }
                record
            })
            .unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Whether a day has passed; a time in the future (the clock was changed)
    /// doesn't stop the checks.
    pub fn due(&self, now: u64) -> bool {
        now < self.checked || now - self.checked >= CHECK_EVERY_SECS
    }
}

/// "v1.2.3" or "1.2.3" as numbers; anything after a '-' or '+' is ignored.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let core = text
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?;
    let mut parts = core.split('.').map(|part| part.parse::<u64>().ok());
    let major = parts.next()??;
    let minor = parts.next().unwrap_or(Some(0))?;
    let patch = parts.next().unwrap_or(Some(0))?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Whether `latest` is a newer version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

/// The latest release in a GitHub "latest release" answer: its version name
/// ("tag_name"), its notes ("body", the text the author wrote, at most
/// 40000 characters; `notes_in` makes them readable) and its page ("html_url", kept only when it is a GitHub
/// address: the update button opens it in the browser).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestRelease {
    pub tag: String,
    pub notes: String,
    pub page: Option<String>,
}

fn on_github(url: &str) -> bool {
    url.starts_with("https://github.com/")
}

pub fn latest_release(json: &str) -> Option<LatestRelease> {
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        html_url: Option<String>,
    }
    let release = serde_json::from_str::<Release>(json).ok()?;
    parse_version(&release.tag_name)?;
    Some(LatestRelease {
        tag: release.tag_name,
        notes: release
            .body
            .unwrap_or_default()
            .trim()
            .chars()
            .take(40_000)
            .collect(),
        page: release.html_url.filter(|url| on_github(url)),
    })
}

/// A line of the release notes, as the update window shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteLine {
    Heading(String),
    Item(String),
    Text(String),
}

/// The release notes in `language`, without Markdown and HTML marks. Notes
/// with no section of their own for that language are given whole.
pub fn notes_in(notes: &str, language: Language) -> Vec<NoteLine> {
    let title = match language {
        Language::It => "## Italiano",
        Language::En => "## English",
    };
    let lines: Vec<&str> = notes
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .collect();
    let section = match lines
        .iter()
        .position(|line| line.eq_ignore_ascii_case(title))
    {
        Some(at) => {
            let rest = &lines[at + 1..];
            let end = rest.iter().position(|line| line.starts_with("## "));
            &rest[..end.unwrap_or(rest.len())]
        }
        None => &lines[..],
    };
    let mut out = Vec::new();
    let mut code = false;
    for &line in section {
        if line.starts_with("```") {
            code = !code;
            continue;
        }
        if code {
            if !line.is_empty() {
                out.push(NoteLine::Text(line.to_string()));
            }
            continue;
        }
        let heading = line.starts_with('#') || line.starts_with("<summary>");
        let item = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
        let text = plain(item.unwrap_or(line.trim_start_matches('#')));
        if text.is_empty() {
            continue;
        }
        out.push(if heading {
            NoteLine::Heading(text)
        } else if item.is_some() {
            NoteLine::Item(text)
        } else {
            NoteLine::Text(text)
        });
    }
    out
}

/// `line` without HTML tags, bold and code marks; a link keeps its words.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(['<', '[']) {
        out.push_str(&rest[..at]);
        let from = &rest[at..];
        let after = &from[1..];
        let skipped = if from.starts_with('<') {
            after
                .starts_with(|c: char| c.is_ascii_alphabetic() || c == '/')
                .then(|| from.find('>'))
                .flatten()
                .map(|end| &from[end + 1..])
        } else {
            after.split_once("](").and_then(|(words, target)| {
                let end = target.find(')')?;
                (!words.contains('[')).then(|| {
                    out.push_str(words);
                    &target[end + 1..]
                })
            })
        };
        rest = skipped.unwrap_or_else(|| {
            out.push_str(&from[..1]);
            after
        });
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_background_check_waits_a_day() {
        let record = CheckRecord {
            checked: 1_000_000,
            told: "0.2.0".into(),
            found: Some(LatestRelease {
                tag: "v0.2.0".into(),
                notes: "- One".into(),
                page: Some("https://github.com/x".into()),
            }),
        };
        assert!(!record.due(1_000_000 + CHECK_EVERY_SECS - 1));
        assert!(record.due(1_000_000 + CHECK_EVERY_SECS));
        assert!(record.due(999_999), "a clock set back must not stop it");
        assert_eq!(CheckRecord::from_json(&record.to_json()), record);
        assert!(CheckRecord::from_json("broken").due(1_000_000));
        let edited = record.to_json().replace("github.com", "example.com");
        assert_eq!(CheckRecord::from_json(&edited).found.unwrap().page, None);
    }

    #[test]
    fn the_old_automatic_choice_becomes_the_daily_one() {
        let mode: UpdateMode = serde_json::from_str("\"automatic\"").unwrap();
        assert_eq!(mode, UpdateMode::Daily);
        assert_eq!(serde_json::to_string(&mode).unwrap(), "\"daily\"");
        assert!(UpdateMode::AtLaunch.automatic() && !UpdateMode::Manual.automatic());
    }

    #[test]
    fn the_notes_are_readable_and_in_one_language() {
        let notes = "\u{feff}## Italiano\r\n\r\nCiao.\r\n### Novità\r\n<details>\r\n<summary><b>Una cosa</b></summary>\r\n\r\n- Il **kit** in `C:\\X`, su [Ko-fi](https://ko-fi.com/x).\r\n</details>\r\n```powershell\r\nGet-FileHash <file>\r\n```\r\n## English\r\n\r\nHello.";
        assert_eq!(
            notes_in(notes, Language::It),
            [
                NoteLine::Text("Ciao.".into()),
                NoteLine::Heading("Novità".into()),
                NoteLine::Heading("Una cosa".into()),
                NoteLine::Item("Il kit in C:\\X, su Ko-fi.".into()),
                NoteLine::Text("Get-FileHash <file>".into()),
            ]
        );
        assert_eq!(
            notes_in(notes, Language::En),
            [NoteLine::Text("Hello.".into())]
        );
        // No sections: whole; marks that open nothing stay.
        assert_eq!(
            notes_in("a < b [x] <", Language::En),
            [NoteLine::Text("a < b [x] <".into())]
        );
    }

    /// The notes of every version in this repository, as the window shows them.
    #[test]
    fn the_published_notes_leave_no_marks() {
        for notes in [
            include_str!("../../../docs/release-notes/0.1.0.md"),
            include_str!("../../../docs/release-notes/0.2.0.md"),
            include_str!("../../../docs/release-notes/0.3.0.md"),
            include_str!("../../../docs/release-notes/0.4.0.md"),
        ] {
            for language in [Language::It, Language::En] {
                let lines = notes_in(notes, language);
                assert!(lines.len() > 3);
                for line in lines {
                    let (NoteLine::Heading(text) | NoteLine::Item(text) | NoteLine::Text(text)) =
                        line;
                    for mark in ["<b>", "details", "summary", "**", "](", "```", "##"] {
                        assert!(!text.contains(mark), "{mark} in {text}");
                    }
                }
            }
        }
    }

    #[test]
    fn versions_are_read_with_or_without_v() {
        assert_eq!(parse_version("v0.0.2"), Some((0, 0, 2)));
        assert_eq!(parse_version("1.4"), Some((1, 4, 0)));
        assert_eq!(parse_version("2.0.0-beta.1"), Some((2, 0, 0)));
        assert_eq!(parse_version("latest"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
    }

    #[test]
    fn only_a_higher_version_is_newer() {
        assert!(is_newer("v0.0.2", "0.0.1"));
        assert!(is_newer("0.1.0", "0.0.9"));
        assert!(!is_newer("v0.0.1", "0.0.1"));
        assert!(!is_newer("0.0.1", "0.1.0"));
        assert!(!is_newer("nonsense", "0.0.1"));
    }

    #[test]
    fn the_tag_notes_and_page_come_from_the_release() {
        let json = r#"{"tag_name":"v0.0.2","name":"AFLA TWEAKS 0.0.2","draft":false,"body":" Faster.\n","html_url":"https://github.com/AFLA-DER/AFLA-TWEAKS/releases/tag/v0.0.2"}"#;
        let release = latest_release(json).unwrap();
        assert_eq!(release.tag, "v0.0.2");
        assert_eq!(release.notes, "Faster.");
        assert!(release.page.is_some());
        let elsewhere = r#"{"tag_name":"v0.0.2","html_url":"https://example.com/x"}"#;
        assert_eq!(latest_release(elsewhere).unwrap().page, None);
        assert_eq!(latest_release(elsewhere).unwrap().notes, "");
        assert_eq!(latest_release(r#"{"message":"Not Found"}"#), None);
        assert_eq!(latest_release(r#"{"tag_name":"latest"}"#), None);
        assert_eq!(latest_release("<html>"), None);
    }

    #[test]
    fn automatic_is_the_default() {
        assert_eq!(UpdateMode::default(), UpdateMode::Daily);
    }
}
