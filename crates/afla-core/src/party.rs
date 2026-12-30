//! The New Year theme: how long is left until midnight, its fireworks and the
//! words they write. Only numbers here; the app draws them (crates/afla-app/src/party).

pub mod fireworks;
pub mod letters;
pub mod signs;

/// The colors of the party. The app knows how each looks on its three themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Red,
    Gold,
    Ivory,
    Green,
    Blue,
    Smoke,
}

impl Tint {
    /// Those of the fireworks.
    pub const BRIGHT: [Self; 5] = [Self::Red, Self::Gold, Self::Ivory, Self::Green, Self::Blue];
}

/// The last seconds, each written in the sky.
pub const LAST: u64 = 60;
/// The seconds with the city going dark and the big red digits.
pub const FINAL: u64 = 10;
/// The new year is greeted until this day of January.
const GREETED_DAYS: u32 = 6;

/// What the party waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Eve {
    pub year: i32,
    /// It has come: the first days of January.
    pub here: bool,
}

/// The new year to wait for, or to greet, on this day.
pub fn eve(year: i32, month: u32, day: u32) -> Eve {
    let here = month == 1 && day <= GREETED_DAYS;
    Eve {
        year: if here { year } else { year + 1 },
        here,
    }
}

/// The days on which the Home offers the theme to who has it off.
pub fn in_season(month: u32, day: u32) -> bool {
    (month == 12 && day >= 20) || (month == 1 && day <= GREETED_DAYS)
}

/// The time left, as the countdown shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Left {
    pub days: u64,
    pub hours: u64,
    pub minutes: u64,
    pub seconds: u64,
    /// All of it in seconds.
    pub all: u64,
}

impl Left {
    /// A second begun counts whole, so that zero is midnight itself.
    pub fn of(ms: i64) -> Self {
        let all = u64::try_from(ms).unwrap_or(0).div_ceil(1000);
        Self {
            days: all / 86_400,
            hours: all / 3_600 % 24,
            minutes: all / 60 % 60,
            seconds: all % 60,
            all,
        }
    }

    /// "1 d 06:48:01", "48:01" in the last hour; without the seconds at rest,
    /// except in that hour.
    pub fn words(&self, day: &str, seconds: bool) -> String {
        if self.all < 3_600 {
            return format!("{:02}:{:02}", self.minutes, self.seconds);
        }
        let days = if self.days > 0 {
            format!("{} {day} ", self.days)
        } else {
            String::new()
        };
        let end = if seconds {
            format!(":{:02}", self.seconds)
        } else {
            String::new()
        };
        format!("{days}{:02}:{:02}{end}", self.hours, self.minutes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_party_waits_for_the_next_year_and_greets_it_for_six_days() {
        let waits = |year| Eve { year, here: false };
        assert_eq!(eve(2026, 12, 30), waits(2027));
        assert_eq!(
            eve(2027, 1, 1),
            Eve {
                year: 2027,
                here: true
            }
        );
        assert_eq!(
            eve(2027, 1, 6),
            Eve {
                year: 2027,
                here: true
            }
        );
        assert_eq!(eve(2027, 1, 7), waits(2028));
        assert!(in_season(12, 20) && in_season(1, 6));
        assert!(!in_season(12, 19) && !in_season(1, 7) && !in_season(6, 1));
    }

    #[test]
    fn a_second_begun_counts_whole() {
        assert_eq!(Left::of(60_000).all, 60);
        assert_eq!(Left::of(59_001).all, 60);
        assert_eq!(Left::of(1).all, 1);
        assert_eq!(Left::of(0).all, 0);
        assert_eq!(Left::of(-5_000).all, 0);
    }

    #[test]
    fn the_words_of_the_time_left() {
        let left = Left::of((86_400 + 6 * 3_600 + 48 * 60 + 1) * 1000);
        assert_eq!(left.words("g", true), "1 g 06:48:01");
        assert_eq!(left.words("g", false), "1 g 06:48");
        assert_eq!(Left::of(3_600_000).words("g", true), "01:00:00");
        assert_eq!(Left::of(59_000).words("g", false), "00:59");
    }
}
