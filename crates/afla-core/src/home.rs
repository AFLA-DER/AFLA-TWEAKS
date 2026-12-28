//! The home page: what it shows (a user choice, saved with the settings), the
//! greeting for the time of day and which logo fits above it.

use serde::{Deserialize, Serialize};

/// Seconds on the home page before the Discord button offers help.
pub const HELP_HINT_AFTER_SECS: u64 = 60;
/// Seconds on the home page before the donation heart asks for support (once per launch).
pub const SUPPORT_HINT_AFTER_SECS: u64 = 20;

/// What the home page shows. All of it is on by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HomeOptions {
    /// Active optimizations, top left.
    pub tweaks: bool,
    /// The latest notifications, top right.
    pub notifications: bool,
    /// The downloads, top left under the optimizations.
    pub downloads: bool,
    /// What is worth doing on this PC, under the search.
    pub advice: bool,
    /// The search box in the middle; the one in the title bar steps aside.
    pub search: bool,
    /// At night, a reminder that changes are better made rested.
    pub night_notice: bool,
    /// The Discord button, bottom right.
    pub discord: bool,
    /// After a minute on the home page, the Discord button offers help.
    pub help_hint: bool,
    /// "Star it on GitHub", bottom left.
    pub star: bool,
    /// That button was pressed: it stays yellow.
    pub starred: bool,
    /// The donation heart, bottom left.
    pub donate: bool,
    /// After a short while on the home page, the heart asks for support.
    pub support_hint: bool,
}

impl Default for HomeOptions {
    fn default() -> Self {
        Self {
            tweaks: true,
            notifications: true,
            downloads: true,
            advice: true,
            search: true,
            night_notice: true,
            discord: true,
            help_hint: true,
            star: true,
            starred: false,
            donate: true,
            support_hint: true,
        }
    }
}

/// The part of the day the greeting follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPart {
    /// 05:00-12:59
    Morning,
    /// 13:00-17:59
    Afternoon,
    /// 18:00-22:59
    Evening,
    /// 23:00-04:59: the home page also suggests leaving changes for tomorrow.
    Night,
}

impl DayPart {
    /// `hour` is 0-23, local time.
    pub fn of(hour: u32) -> Self {
        match hour {
            5..=12 => DayPart::Morning,
            13..=17 => DayPart::Afternoon,
            18..=22 => DayPart::Evening,
            _ => DayPart::Night,
        }
    }
}

/// Width / height of assets/home-logo.png (wings, "A" and name).
pub const LOGO_RATIO: f32 = 1200. / 720.;
/// The full logo is at most this tall (pixels at 100% text).
pub const LOGO_MAX_HEIGHT: f32 = 320.;
/// Below this height the full logo is too small to read: the wings and the "A"
/// alone take its place.
pub const LOGO_FULL_MIN_HEIGHT: f32 = 140.;
/// The wings and the "A" alone sit in a 2:1 box at most this tall.
pub const EMBLEM_MAX_HEIGHT: f32 = 96.;
/// Below this the logo is left out: the greeting comes first.
pub const EMBLEM_MIN_HEIGHT: f32 = 40.;

/// Which logo the home page shows in the space left above the greeting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LogoFit {
    /// Wings, "A" and name, this tall (as wide as `LOGO_RATIO` times that).
    Full(f32),
    /// The wings and the "A" alone, this tall (twice as wide).
    Emblem(f32),
    /// No room for either.
    Hidden,
}

impl LogoFit {
    /// The logo for a free space `width` × `height` (pixels at 100% text):
    /// the full one as large as it fits, up to `LOGO_MAX_HEIGHT`; the wings
    /// alone when the full one would be shorter than `LOGO_FULL_MIN_HEIGHT`;
    /// nothing when even they would be shorter than `EMBLEM_MIN_HEIGHT`.
    pub fn for_space(width: f32, height: f32) -> Self {
        let full = height.min(LOGO_MAX_HEIGHT).min(width / LOGO_RATIO);
        if full >= LOGO_FULL_MIN_HEIGHT {
            return LogoFit::Full(full);
        }
        let emblem = height.min(EMBLEM_MAX_HEIGHT).min(width / 2.);
        if emblem >= EMBLEM_MIN_HEIGHT {
            LogoFit::Emblem(emblem)
        } else {
            LogoFit::Hidden
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hour_has_its_part_of_the_day() {
        assert_eq!(DayPart::of(4), DayPart::Night);
        assert_eq!(DayPart::of(5), DayPart::Morning);
        assert_eq!(DayPart::of(12), DayPart::Morning);
        assert_eq!(DayPart::of(13), DayPart::Afternoon);
        assert_eq!(DayPart::of(17), DayPart::Afternoon);
        assert_eq!(DayPart::of(18), DayPart::Evening);
        assert_eq!(DayPart::of(22), DayPart::Evening);
        assert_eq!(DayPart::of(23), DayPart::Night);
        assert_eq!(DayPart::of(0), DayPart::Night);
    }

    fn same(a: LogoFit, b: LogoFit) -> bool {
        match (a, b) {
            (LogoFit::Full(x), LogoFit::Full(y)) | (LogoFit::Emblem(x), LogoFit::Emblem(y)) => {
                (x - y).abs() < 0.01
            }
            (LogoFit::Hidden, LogoFit::Hidden) => true,
            _ => false,
        }
    }

    #[test]
    fn the_full_logo_takes_the_room_up_to_its_limit() {
        assert!(same(LogoFit::for_space(1000., 500.), LogoFit::Full(320.)));
        // Lower space: shorter logo.
        assert!(same(LogoFit::for_space(1000., 200.), LogoFit::Full(200.)));
        // Narrow space: the width decides (300 / (1200 / 720) = 180).
        assert!(same(LogoFit::for_space(300., 400.), LogoFit::Full(180.)));
    }

    #[test]
    fn a_full_logo_too_small_to_read_becomes_the_wings_alone() {
        assert!(same(LogoFit::for_space(1000., 120.), LogoFit::Emblem(96.)));
        assert!(same(LogoFit::for_space(1000., 60.), LogoFit::Emblem(60.)));
        // Narrow: the wings are twice as wide as tall.
        assert!(same(LogoFit::for_space(100., 400.), LogoFit::Emblem(50.)));
    }

    #[test]
    fn with_no_room_the_logo_steps_aside() {
        assert!(same(LogoFit::for_space(1000., 30.), LogoFit::Hidden));
        assert!(same(LogoFit::for_space(60., 400.), LogoFit::Hidden));
        // The corners take more than the page is wide.
        assert!(same(LogoFit::for_space(-50., 400.), LogoFit::Hidden));
    }

    #[test]
    fn missing_options_stay_on() {
        // "backup" was the last-backup corner, replaced by the notifications.
        let options: HomeOptions =
            serde_json::from_str(r#"{"backup":false,"notifications":false}"#).unwrap();
        assert!(!options.notifications);
        assert!(options.tweaks && options.search && options.discord && options.downloads);
        assert!(options.support_hint && options.advice);
    }
}
