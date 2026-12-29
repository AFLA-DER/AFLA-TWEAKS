//! Human-readable formatting: the decimal comma in Italian, the point in English.

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether numbers are written the English way (Settings › Language).
static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

/// Formats a byte count with binary units: "812 MB", "11,4 GB".
pub fn bytes(value: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = value as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit <= 2 {
        format!("{:.0} {}", size, UNITS[unit])
    } else {
        format!("{} {}", decimal(size, 1), UNITS[unit])
    }
}

/// A whole number in groups of three digits: "1.112.470", in English
/// "1,112,470".
pub fn count(value: u64) -> String {
    count_in(value, ENGLISH.load(Ordering::Relaxed))
}

fn count_in(value: u64, english: bool) -> String {
    let digits = value.to_string();
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(if english { ',' } else { '.' });
        }
        text.push(digit);
    }
    text
}

/// Formats a percentage: "23%", or "0,4%" below 10.
pub fn percent(value: f32) -> String {
    if value < 10.0 {
        format!("{}%", decimal(value as f64, 1))
    } else {
        format!("{:.0}%", value)
    }
}

/// Whether temperatures are written in Fahrenheit (Live monitor › Options).
static FAHRENHEIT: AtomicBool = AtomicBool::new(false);

pub fn set_fahrenheit(on: bool) {
    FAHRENHEIT.store(on, Ordering::Relaxed);
}

/// Formats a temperature given in Celsius, in the user's unit: "71 °C".
pub fn temperature(celsius: f64) -> String {
    temperature_in(celsius, FAHRENHEIT.load(Ordering::Relaxed))
}

fn temperature_in(celsius: f64, fahrenheit: bool) -> String {
    if fahrenheit {
        format!("{:.0} °F", celsius * 1.8 + 32.)
    } else {
        format!("{celsius:.0} °C")
    }
}

/// Formats a frequency given in MHz: "4,62 GHz".
pub fn frequency(mhz: u64) -> String {
    if mhz >= 1000 {
        format!("{} GHz", decimal(mhz as f64 / 1000.0, 2))
    } else {
        format!("{mhz} MHz")
    }
}

/// Formats a transfer rate: "1,2 MB/s", "350 KB/s".
pub fn rate(bytes_per_sec: u64) -> String {
    format!("{}/s", bytes(bytes_per_sec))
}

/// The same in bits, as Internet plans are sold: "9,6 Mbit/s", "350 kbit/s".
/// Each unit is 1000 of the one before.
pub fn bit_rate(bytes_per_sec: u64) -> String {
    let kilobits = bytes_per_sec as f64 * 8. / 1000.;
    if kilobits < 999.5 {
        format!("{kilobits:.0} kbit/s")
    } else if kilobits < 999_950. {
        format!("{} Mbit/s", decimal(kilobits / 1000., 1))
    } else {
        format!("{} Gbit/s", decimal(kilobits / 1_000_000., 2))
    }
}

/// Formats a download speed: "8,7 MB/s" (one decimal from 1 MB/s up), "350 KB/s".
pub fn speed(bytes_per_sec: f64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    if bytes_per_sec >= MB {
        format!("{} MB/s", decimal(bytes_per_sec / MB, 1))
    } else {
        format!("{:.0} KB/s", bytes_per_sec / 1024.0)
    }
}

/// Formats a duration in seconds: "3 h 12 min", "45 min", "2 g 5 h" (in
/// English "2 d 5 h").
pub fn duration(secs: u64) -> String {
    duration_in(secs, ENGLISH.load(Ordering::Relaxed))
}

fn duration_in(secs: u64, english: bool) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let minutes = (secs % 3_600) / 60;
    if days > 0 {
        let day = if english { "d" } else { "g" };
        format!("{days} {day} {hours} h")
    } else if hours > 0 {
        format!("{hours} h {minutes} min")
    } else {
        format!("{minutes} min")
    }
}

/// A short time: "0,4 s", "12 s".
pub fn seconds(ms: u64) -> String {
    let seconds = ms as f64 / 1000.;
    let decimals = if seconds < 10. { 1 } else { 0 };
    format!("{} s", decimal(seconds, decimals))
}

/// Formats a number with a fixed count of decimals.
pub fn decimal(value: f64, decimals: usize) -> String {
    point(&format!("{value:.decimals$}"))
}

/// A number written with a point, as the language wants it: "0,5" or "0.5".
pub fn point(number: &str) -> String {
    point_in(number, ENGLISH.load(Ordering::Relaxed))
}

fn point_in(number: &str, english: bool) -> String {
    if english {
        number.to_string()
    } else {
        number.replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_follow_the_language() {
        assert_eq!(point_in("6.9", false), "6,9");
        assert_eq!(point_in("6.9", true), "6.9");
    }

    #[test]
    fn bytes_uses_binary_units() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(812 * 1024 * 1024), "812 MB");
        assert_eq!(bytes(11_982_445_773), "11,2 GB");
    }

    #[test]
    fn percent_keeps_one_decimal_below_ten() {
        assert_eq!(percent(0.42), "0,4%");
        assert_eq!(percent(23.4), "23%");
    }

    #[test]
    fn temperatures_follow_the_unit() {
        assert_eq!(temperature_in(71.4, false), "71 °C");
        assert_eq!(temperature_in(100., true), "212 °F");
        assert_eq!(temperature_in(-40., true), "-40 °F");
    }

    #[test]
    fn frequency_switches_to_ghz() {
        assert_eq!(frequency(4620), "4,62 GHz");
        assert_eq!(frequency(800), "800 MHz");
    }

    #[test]
    fn bits_count_by_the_thousand() {
        assert_eq!(bit_rate(0), "0 kbit/s");
        assert_eq!(bit_rate(43_750), "350 kbit/s");
        assert_eq!(bit_rate(124_990), "1,0 Mbit/s");
        assert_eq!(bit_rate(1_200_000), "9,6 Mbit/s");
        assert_eq!(bit_rate(125_000_000), "1,00 Gbit/s");
    }

    #[test]
    fn speed_has_one_decimal_in_megabytes() {
        assert_eq!(speed(8.7 * 1024.0 * 1024.0), "8,7 MB/s");
        assert_eq!(speed(350.0 * 1024.0), "350 KB/s");
    }

    #[test]
    fn duration_picks_the_largest_units() {
        assert_eq!(duration(45 * 60), "45 min");
        assert_eq!(duration(3 * 3600 + 12 * 60), "3 h 12 min");
        assert_eq!(duration_in(2 * 86_400 + 5 * 3600, false), "2 g 5 h");
        assert_eq!(duration_in(2 * 86_400 + 5 * 3600, true), "2 d 5 h");
    }
}

#[cfg(test)]
mod count_tests {
    #[test]
    fn groups_of_three_digits_follow_the_language() {
        for (value, italian, english) in [
            (0, "0", "0"),
            (999, "999", "999"),
            (1_000, "1.000", "1,000"),
            (1_112_470, "1.112.470", "1,112,470"),
        ] {
            assert_eq!(super::count_in(value, false), italian);
            assert_eq!(super::count_in(value, true), english);
        }
    }
}
