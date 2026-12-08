//! The project's addresses. The links open in the default browser, only when
//! the user clicks. The one exception is `RELEASES_API`, which the app reads by
//! itself, and only when the user chose automatic updates.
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
/// TikTok profile.
pub const TIKTOK: Option<&str> = None;
/// The project on GitHub, for "Star it on GitHub" (proposal in the design
/// catalog). Set once the repository is public (step 20 of docs/PIANO.md).
pub const GITHUB: Option<&str> = None;
/// GitHub's "latest release" address for the project, read by the update check
/// (only with automatic updates on). e.g.
/// "https://api.github.com/repos/<owner>/<repo>/releases/latest".
pub const RELEASES_API: Option<&str> = None;
/// The GPL-3.0 text of the project (the LICENSE file), opened from the installer.
pub const LICENSE: Option<&str> = Some("https://github.com/AFLA-DER/AFLA-TWEAKS/blob/main/LICENSE");
/// Microsoft's guide to making an account an administrator, from the notice
/// shown when Pro mode can't start on a standard account (PRD §6.1).
pub const ACCOUNT_TYPE: Option<&str> = Some(
    "https://support.microsoft.com/windows/make-an-account-an-administrator-db55461d-c5f8-4254-8799-c59fd29ad00a",
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_secure_addresses() {
        for link in [
            DONATE,
            DISCORD,
            WEBSITE,
            TIKTOK,
            GITHUB,
            RELEASES_API,
            LICENSE,
            ACCOUNT_TYPE,
        ]
        .into_iter()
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
