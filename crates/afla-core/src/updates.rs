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

/// The version name in a GitHub "latest release" answer ("tag_name").
pub fn latest_tag(json: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
    }
    serde_json::from_str::<Release>(json)
        .ok()
        .map(|release| release.tag_name)
        .filter(|tag| parse_version(tag).is_some())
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
    fn the_tag_comes_from_the_release() {
        let json = r#"{"tag_name":"v0.0.2","name":"AFLA TWEAKS 0.0.2","draft":false}"#;
        assert_eq!(latest_tag(json).as_deref(), Some("v0.0.2"));
        assert_eq!(latest_tag(r#"{"message":"Not Found"}"#), None);
        assert_eq!(latest_tag("<html>"), None);
    }

    #[test]
    fn automatic_is_the_default() {
        assert_eq!(UpdateMode::default(), UpdateMode::Automatic);
    }
}
