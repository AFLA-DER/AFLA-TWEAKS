//! The project's addresses. The links open in the default browser, only when
//! the user clicks. The one exception is `RELEASES_API`, which the app reads by
//! itself, and only when the user chose automatic updates: the new version it
//! downloads then is on GitHub too (afla_core::updates).
//!
//! `None` means the address isn't ready yet: the button looks normal but does
//! nothing (tooltip "Link coming soon"), and the update check is skipped.
//! Put the real address here (https only, no personal data in it).

/// "Support": Ko-fi, the only way to support the project until version 1.0
/// (the author's choice of 30/11/2026, PRD §4).
pub const DONATE: Option<&str> = Some("https://ko-fi.com/aflatweaks");
/// Community server on Discord.
pub const DISCORD: Option<&str> = Some("https://discord.gg/q7MpSYSnTU");
/// The project website.
pub const WEBSITE: Option<&str> = None;
/// The project on GitHub, for "Star it on GitHub" on the home page.
pub const GITHUB: Option<&str> = Some("https://github.com/AFLA-DER/AFLA-TWEAKS");
/// How to use the emergency kit when Windows doesn't start: the READMEs'
/// section, in the app's two languages.
pub const KIT_HELP: [Option<&str>; 2] = [
    Some("https://github.com/AFLA-DER/AFLA-TWEAKS/blob/main/README.it.md#se-windows-non-si-avvia"),
    Some("https://github.com/AFLA-DER/AFLA-TWEAKS/blob/main/README.md#if-windows-doesnt-start"),
];
/// GitHub's "latest release" address for the project, read by the update check
/// (only with automatic updates on).
pub const RELEASES_API: Option<&str> =
    Some("https://api.github.com/repos/AFLA-DER/AFLA-TWEAKS/releases/latest");
/// Microsoft's guide to making an account an administrator, from the notice
/// shown when Pro mode can't start on a standard account (PRD §6.1).
pub const ACCOUNT_TYPE: Option<&str> = Some(
    "https://support.microsoft.com/windows/make-an-account-an-administrator-db55461d-c5f8-4254-8799-c59fd29ad00a",
);

/// The page of a version on GitHub: its own once it is out (it has a date in
/// the changelog), the list of releases before.
pub fn release_page(version: &str) -> Option<String> {
    let releases = format!("{}/releases", GITHUB?);
    let out = afla_core::changelog::RELEASES
        .iter()
        .any(|release| release.version == version && release.date.is_some());
    Some(if out {
        format!("{releases}/tag/v{version}")
    } else {
        releases
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_out_leads_to_its_own_page() {
        let releases = "https://github.com/AFLA-DER/AFLA-TWEAKS/releases";
        assert_eq!(
            release_page("0.2.0"),
            Some(format!("{releases}/tag/v0.2.0"))
        );
        assert_eq!(
            release_page("0.3.0"),
            Some(format!("{releases}/tag/v0.3.0"))
        );
        // Never published on GitHub.
        assert_eq!(release_page("0.0.1").as_deref(), Some(releases));
    }

    #[test]
    fn the_kit_help_leads_to_a_section_of_the_readmes() {
        // The section is a question among others, with a name of its own.
        for (link, readme) in KIT_HELP.into_iter().zip([
            include_str!("../../../README.it.md"),
            include_str!("../../../README.md"),
        ]) {
            let (_, wanted) = link.and_then(|link| link.split_once('#')).unwrap();
            assert!(
                readme.contains(&format!("<a name=\"{wanted}\"></a>")),
                "{wanted}"
            );
        }
    }

    #[test]
    fn the_readmes_download_this_version() {
        // The file's name carries the version, so the button has to follow it.
        let version = env!("CARGO_PKG_VERSION");
        let name = format!("AFLA-TWEAKS-{version}-setup.exe");
        let button = format!("../../releases/download/v{version}/{name}\"><img");
        for readme in [
            include_str!("../../../README.it.md"),
            include_str!("../../../README.md"),
        ] {
            assert!(readme.contains(&button), "{button}");
            assert_eq!(
                readme.matches("-setup.exe").count(),
                readme.matches(&name).count()
            );
        }
    }

    #[test]
    fn links_are_secure_addresses() {
        for link in [DONATE, DISCORD, WEBSITE, GITHUB, RELEASES_API, ACCOUNT_TYPE]
            .into_iter()
            .chain(KIT_HELP)
            .flatten()
        {
            assert!(
                link.starts_with("https://"),
                "{link} must start with https://"
            );
            assert!(!link.contains('?'), "{link} must not carry parameters");
        }
    }
}
