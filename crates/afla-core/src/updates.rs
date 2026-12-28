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
    /// for the latest version. "automatic" until 0.2.1.
    #[serde(alias = "automatic")]
    Daily,
    /// Each time the window opens, never in the background (the default since
    /// 0.5.0, shown and changeable in the first-run setup).
    #[default]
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
    /// The version that was put in place but didn't start, or could not be put
    /// in place: it waits for the user, never for another try by itself.
    pub refused: Option<Refused>,
}

/// A version the app could not move to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refused {
    pub version: String,
    pub why: Problem,
    /// What Windows said, for the log.
    #[serde(default)]
    pub detail: String,
}

/// Why an update stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// The file didn't arrive.
    Download,
    /// The file isn't the one GitHub describes.
    Damaged,
    /// Another window of the app didn't close.
    StillOpen,
    /// The new version could not be put in place or didn't start: the old one
    /// is back.
    PutBack,
}

impl CheckRecord {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str::<Self>(text)
            .map(|mut record| {
                // The file is the user's to edit: the same rule as for an answer.
                if let Some(found) = &mut record.found {
                    found.page = found.page.take().filter(|url| on_github(url));
                    let tag = found.tag.clone();
                    found.file = found.file.take().filter(|file| file.is_of(&tag));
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
    /// The setup file the app installs by itself; `None`: only the page.
    #[serde(default)]
    pub file: Option<UpdateFile>,
}

/// Where GitHub keeps the files of the project's releases.
const DOWNLOADS: &str = "https://github.com/AFLA-DER/AFLA-TWEAKS/releases/download/";
/// Largest setup file the app downloads (0.4.0 takes about 50 MB).
const FILE_MAX: u64 = 300 * 1024 * 1024;

/// The setup file of a release, as GitHub describes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateFile {
    pub url: String,
    /// In bytes.
    pub size: u64,
    /// In lowercase hex.
    pub sha256: String,
}

impl UpdateFile {
    /// Whether this is the setup file of the project's release `tag`, with a
    /// size and a fingerprint to check it against.
    fn is_of(&self, tag: &str) -> bool {
        let version = tag.trim_start_matches(["v", "V"].map(|v| v.as_bytes()[0] as char));
        self.url == format!("{DOWNLOADS}{tag}/AFLA-TWEAKS-{version}-setup.exe")
            && (1..=FILE_MAX).contains(&self.size)
            && self.sha256.len() == 64
            && self
                .sha256
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }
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
        #[serde(default)]
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        size: u64,
        #[serde(default)]
        digest: Option<String>,
        browser_download_url: String,
    }
    let release = serde_json::from_str::<Release>(json).ok()?;
    parse_version(&release.tag_name)?;
    let file = release
        .assets
        .into_iter()
        .filter_map(|asset| {
            Some(UpdateFile {
                url: asset.browser_download_url,
                size: asset.size,
                sha256: asset.digest?.strip_prefix("sha256:")?.to_string(),
            })
        })
        .find(|file| file.is_of(&release.tag_name));
    Some(LatestRelease {
        tag: release.tag_name,
        notes: release
            .body
            .unwrap_or_default()
            .trim()
            .chars()
            .take(NOTES_MAX)
            .collect(),
        page: release.html_url.filter(|url| on_github(url)),
        file,
    })
}

/// The longest notes kept, in characters: more than GitHub accepts.
const NOTES_MAX: usize = 130_000;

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
                file: None,
            }),
            refused: Some(Refused {
                version: "0.2.0".into(),
                why: Problem::PutBack,
                detail: "5".into(),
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
            include_str!("../../../docs/release-notes/0.5.0.md"),
        ] {
            assert!(
                notes.chars().count() < NOTES_MAX,
                "the English would be cut"
            );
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
    fn only_the_projects_own_setup_file_with_its_fingerprint_is_taken() {
        let sha = "8c1cc0500b7d8c034471599473012832a69ce081293cf7bce8e3b3c264a8b671";
        let good = format!(
            r#"{{"tag_name":"v0.3.0","assets":[{{"name":"notes.txt","size":3,"digest":null,"browser_download_url":"https://github.com/AFLA-DER/AFLA-TWEAKS/releases/download/v0.3.0/notes.txt"}},{{"name":"AFLA-TWEAKS-0.3.0-setup.exe","size":48764416,"digest":"sha256:{sha}","browser_download_url":"https://github.com/AFLA-DER/AFLA-TWEAKS/releases/download/v0.3.0/AFLA-TWEAKS-0.3.0-setup.exe"}}]}}"#
        );
        let file = latest_release(&good).unwrap().file.unwrap();
        assert_eq!((file.size, file.sha256.as_str()), (48_764_416, sha));
        for (from, to) in [
            (
                "AFLA-DER/AFLA-TWEAKS/releases/download/v0.3.0/AFLA",
                "someone/else/releases/download/v0.3.0/AFLA",
            ),
            ("v0.3.0/AFLA-TWEAKS-0.3.0", "v0.2.0/AFLA-TWEAKS-0.2.0"),
            ("48764416", "999999999999"),
            ("48764416", "0"),
            ("sha256:8c", "sha512:8c"),
            ("sha256:8c", "sha256:zz"),
            ("sha256:8c", "sha256:"),
        ] {
            let bad = good.replace(from, to);
            assert_ne!(bad, good);
            assert_eq!(latest_release(&bad).unwrap().file, None, "{to}");
        }
        // The saved answer is the user's to edit: the same rule.
        let record = CheckRecord {
            found: latest_release(&good),
            ..CheckRecord::default()
        };
        assert_eq!(CheckRecord::from_json(&record.to_json()), record);
        let edited = record.to_json().replace("AFLA-DER", "someone");
        assert_eq!(CheckRecord::from_json(&edited).found.unwrap().file, None);
        // Written by 0.3.0, without the file.
        let old = r#"{"checked":5,"told":"0.3.0","found":{"tag":"v0.3.0","notes":"","page":null}}"#;
        assert_eq!(CheckRecord::from_json(old).told, "0.3.0");
    }

    #[test]
    fn automatic_is_the_default() {
        assert_eq!(UpdateMode::default(), UpdateMode::AtLaunch);
    }
}
