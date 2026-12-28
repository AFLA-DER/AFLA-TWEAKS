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
    /// The latest notifications, top right.
    pub notifications: bool,
    /// The downloads, top left.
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
    /// The donation heart, bottom left.
    pub donate: bool,
    /// After a short while on the home page, the heart asks for support.
    pub support_hint: bool,
}

impl Default for HomeOptions {
    fn default() -> Self {
        Self {
            notifications: true,
            downloads: true,
            advice: true,
            search: true,
            night_notice: true,
            discord: true,
            help_hint: true,
            star: true,
            donate: true,
            support_hint: true,
        }
    }
}

/// A part of the home page that a right click hides; the page's options bring
/// it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeSection {
    Notifications,
    Downloads,
    Advice,
    Search,
    Night,
    /// The heart and the star, under one name.
    Support,
    Discord,
}

impl HomeOptions {
    pub fn hide(&mut self, section: HomeSection) {
        match section {
            HomeSection::Notifications => self.notifications = false,
            HomeSection::Downloads => self.downloads = false,
            HomeSection::Advice => self.advice = false,
            HomeSection::Search => self.search = false,
            HomeSection::Night => self.night_notice = false,
            HomeSection::Support => (self.donate, self.star) = (false, false),
            HomeSection::Discord => self.discord = false,
        }
    }
}

/// Space between the logo and the greeting, and under the greeting (pixels at
/// 100% text, as everything below).
pub const LOGO_GAP: f32 = 26.;
/// Space under the search box, before what stands there.
pub const UNDER_SEARCH: f32 = 26.;
/// The advice shows from this height on; with less it would be a sliver.
pub const ADVICE_MIN_HEIGHT: f32 = 130.;

/// What the middle of the home page has to fit in the window's height.
#[derive(Clone, Copy, Debug, Default)]
pub struct HomeRoom {
    pub page: f32,
    pub search: f32,
    pub greeting: f32,
    /// How tall the column above the search must be to pass under the corners.
    pub corners: f32,
    /// How tall the logo would like to be.
    pub logo: f32,
    /// The night reminder, its gap included; 0 without it.
    pub night: f32,
    /// What is kept for the buttons at the bottom.
    pub foot: f32,
    pub advice: bool,
}

/// How it is shared out: the page never scrolls, so what doesn't fit gives way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HomeShare {
    /// The logo is at most this tall.
    pub logo: f32,
    /// The least height of the column above the search.
    pub above: f32,
    /// Whether the night reminder has room.
    pub night: bool,
    /// The advice is at most this tall, and scrolls inside; `None`: no room.
    pub advice: Option<f32>,
}

impl HomeRoom {
    /// What the column above the search can't do without.
    fn need(&self) -> f32 {
        self.corners.max(self.greeting + LOGO_GAP)
    }

    /// Under the search, down to the buttons at the bottom.
    fn under(&self, foot: f32) -> f32 {
        let half = (self.page - self.search) / 2.;
        self.page - self.search - UNDER_SEARCH - foot - self.need().max(half)
    }

    /// Whether `foot` can be kept at the bottom without reaching the search.
    pub fn fits(&self, foot: f32) -> bool {
        self.under(foot) >= 0.
    }

    /// The logo shrinks first, then the advice steps aside, then the night
    /// reminder. The search stays in the middle unless the corners or the logo
    /// push it down.
    pub fn share(&self) -> HomeShare {
        let half = (self.page - self.search) / 2.;
        let under = self.under(self.foot);
        let shows_night = under >= self.night;
        let night = if shows_night { self.night } else { 0. };
        let free = self.page - self.search - UNDER_SEARCH - self.foot - night;
        let need = self.need();
        let advised = self.advice && under - night >= ADVICE_MIN_HEIGHT;
        let limit = if advised {
            free - ADVICE_MIN_HEIGHT
        } else {
            free
        };
        let logo = self.logo.min(limit - self.greeting - 2. * LOGO_GAP).max(0.);
        let above = need.max(self.greeting + 2. * LOGO_GAP + logo);
        HomeShare {
            logo,
            above,
            night: shows_night,
            advice: advised.then(|| free - above.max(half)),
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
        assert!(options.search && options.discord && options.downloads);
        assert!(options.support_hint && options.advice);
    }

    #[test]
    fn hiding_a_section_leaves_the_others() {
        let mut options = HomeOptions::default();
        options.hide(HomeSection::Support);
        assert!(!options.donate && !options.star);
        options.hide(HomeSection::Advice);
        let left = HomeOptions {
            donate: false,
            star: false,
            advice: false,
            ..HomeOptions::default()
        };
        assert_eq!(options, left);
    }

    #[test]
    fn the_home_page_always_fits_its_window() {
        for page in [560., 632., 720., 900., 1300.] {
            for corners in [0., 180., 300.] {
                for (night, foot) in [(0., 84.), (70., 84.), (70., 214.)] {
                    for advice in [false, true] {
                        let room = HomeRoom {
                            page,
                            search: 52.,
                            greeting: 86.,
                            corners,
                            logo: 320.,
                            night,
                            foot,
                            advice,
                        };
                        let share = room.share();
                        let above = share.above.max((page - 52.) / 2.);
                        let night = if share.night { night } else { 0. };
                        let shown = share.advice.unwrap_or(0.);
                        let used = above + 52. + UNDER_SEARCH + night + shown;
                        if room.fits(foot) {
                            assert!(used + foot <= page + 0.01, "{room:?}");
                        } else {
                            assert!(night + shown == 0., "{room:?}");
                        }
                        assert!(share.advice.is_none_or(|tall| tall >= ADVICE_MIN_HEIGHT));
                    }
                }
            }
        }
    }

    #[test]
    fn the_logo_gives_way_before_the_advice() {
        let room = HomeRoom {
            page: 700.,
            search: 52.,
            greeting: 86.,
            logo: 320.,
            foot: 84.,
            advice: true,
            ..HomeRoom::default()
        };
        let share = room.share();
        assert!(share.logo < 320. && share.advice.is_some());
    }
}
