//! Update check: reading the latest release that GitHub reports and comparing
//! it with the running version. No network code here: the app fetches the text
//! (only when the user chose automatic updates) and hands it over.

use serde::{Deserialize, Serialize};

/// How the user wants to hear about new versions. Chosen in the first-run
/// setup and in Settings › About.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateMode {
    /// At launch the app asks GitHub for the latest version (the default, shown
    /// and changeable in the first-run setup).
    #[default]
    Automatic,
    /// The app never connects on its own.
    Manual,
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
/// ("tag_name"), its notes ("body", the text the author wrote, at most 6000
/// characters) and its page ("html_url", kept only when it is a GitHub
/// address: the update button opens it in the browser).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatestRelease {
    pub tag: String,
    pub notes: String,
    pub page: Option<String>,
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
            .take(6000)
            .collect(),
        page: release
            .html_url
            .filter(|url| url.starts_with("https://github.com/")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(UpdateMode::default(), UpdateMode::Automatic);
    }
}
