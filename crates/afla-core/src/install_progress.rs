//! What WinGet shows while it installs a program, read from its console.
//!
//! WinGet draws its progress only in a console, never into a pipe, so the app
//! runs it inside a hidden pseudo console (`afla_system::console`) and reads
//! here what it draws:
//! - the taskbar progress sequence `ESC ] 9 ; 4 ; state ; percent ESC \`:
//!   state 1 carries the percent of the download, state 3 means "working,
//!   end unknown" (finding the package, starting the download, running the
//!   installer);
//! - the line beside the bar, "  15.0 MB /  113 MB", for the speed.
//!
//! Reads can cut a sequence anywhere, so the reader keeps its place between
//! pieces. Checked against WinGet 1.29 (28/11/2026).

use crate::winget::download_sizes;

/// Something WinGet showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallEvent {
    /// Working without a known end.
    Busy,
    /// How much of the download is done, 0-100.
    Percent(u8),
    /// Bytes downloaded and the whole size.
    Bytes { done: u64, total: u64 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Text,
    /// After ESC.
    Escape,
    /// ESC [ … up to its final letter: colors and cursor moves.
    Csi,
    /// ESC ] … up to BEL or ESC \: the window title, the taskbar progress.
    Osc,
    /// ESC inside an OSC: "\" ends it.
    OscEscape,
}

/// Reads WinGet's console output, piece by piece.
#[derive(Clone, Debug, Default)]
pub struct ConsoleReader {
    mode: Mode,
    sequence: Vec<u8>,
    line: Vec<u8>,
    last_line: String,
}

impl ConsoleReader {
    /// Reads the next piece of output; `on_event` hears what it shows.
    pub fn feed(&mut self, bytes: &[u8], mut on_event: impl FnMut(InstallEvent)) {
        for &byte in bytes {
            match self.mode {
                Mode::Text => match byte {
                    0x1B => self.mode = Mode::Escape,
                    b'\r' | b'\n' => self.end_line(&mut on_event),
                    0x07 => {}
                    _ => self.line.push(byte),
                },
                Mode::Escape => self.after_escape(byte),
                Mode::Csi => {
                    if (0x40..=0x7E).contains(&byte) {
                        self.mode = Mode::Text;
                        match byte {
                            // The cursor jumps elsewhere: what follows is another line.
                            b'H' | b'f' | b'J' => self.end_line(&mut on_event),
                            // The cursor moves right: keep the words apart.
                            b'C' => self.line.push(b' '),
                            _ => {}
                        }
                    }
                }
                Mode::Osc => match byte {
                    0x07 => self.end_osc(&mut on_event),
                    0x1B => self.mode = Mode::OscEscape,
                    _ => self.sequence.push(byte),
                },
                Mode::OscEscape => {
                    self.end_osc(&mut on_event);
                    // ESC \ only ends it; any other ESC starts a new sequence.
                    if byte != b'\\' {
                        self.after_escape(byte);
                    }
                }
            }
        }
    }

    /// The last line of text WinGet wrote (not its bar or its spinner): on a
    /// failure, the reason.
    pub fn last_line(&self) -> &str {
        &self.last_line
    }

    fn after_escape(&mut self, byte: u8) {
        self.sequence.clear();
        self.mode = match byte {
            b'[' => Mode::Csi,
            b']' => Mode::Osc,
            _ => Mode::Text,
        };
    }

    fn end_osc(&mut self, on_event: &mut impl FnMut(InstallEvent)) {
        self.mode = Mode::Text;
        let text = String::from_utf8_lossy(&self.sequence).into_owned();
        self.sequence.clear();
        let mut parts = text.split(';');
        if (parts.next(), parts.next()) != (Some("9"), Some("4")) {
            return;
        }
        match (
            parts.next(),
            parts.next().and_then(|value| value.parse::<u16>().ok()),
        ) {
            (Some("1"), Some(percent)) => on_event(InstallEvent::Percent(percent.min(100) as u8)),
            (Some("3"), _) => on_event(InstallEvent::Busy),
            _ => {}
        }
    }

    fn end_line(&mut self, on_event: &mut impl FnMut(InstallEvent)) {
        let text = String::from_utf8_lossy(&self.line).trim().to_string();
        self.line.clear();
        if let Some((done, total)) = download_sizes(&text) {
            on_event(InstallEvent::Bytes { done, total });
        } else if let Some(percent) = bar_percent(&text) {
            on_event(InstallEvent::Percent(percent));
        } else if text.chars().filter(|c| c.is_alphabetic()).count() >= 3 {
            self.last_line = text;
        }
    }
}

/// The percent in a bar made of text, as WSL draws it: "[====  45.0%      ]".
fn bar_percent(text: &str) -> Option<u8> {
    let bar = text.strip_prefix('[')?.strip_suffix(']')?;
    let number = bar.trim_matches(['=', ' ']).strip_suffix('%')?;
    let percent: f32 = number.replace(',', ".").parse().ok()?;
    Some(percent.clamp(0., 100.) as u8)
}

/// A download's speed in bytes per second, from the sizes seen over time,
/// smoothed so it doesn't jump at every reading.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpeedMeter {
    start: Option<f64>,
    last: Option<(f64, u64)>,
    rate: Option<f64>,
}

impl SpeedMeter {
    /// `bytes` were downloaded at `seconds` (counted from any fixed moment).
    pub fn sample(&mut self, seconds: f64, bytes: u64) {
        self.start.get_or_insert(seconds);
        if let Some((then, before)) = self.last {
            let elapsed = seconds - then;
            // Too close to the last reading to say anything.
            if elapsed < 0.25 {
                return;
            }
            let now = bytes.saturating_sub(before) as f64 / elapsed;
            self.rate = Some(self.rate.map_or(now, |rate| rate * 0.6 + now * 0.4));
        }
        self.last = Some((seconds, bytes));
    }

    /// The speed, once the readings span a second at least (a quick jump from
    /// 47% to 100% says nothing about it).
    pub fn bytes_per_second(&self) -> Option<f64> {
        let (start, (last, _)) = (self.start?, self.last?);
        (last - start >= 1.).then_some(self.rate?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;

    /// What WinGet 1.29 drew while downloading a 113 MB installer, cut down,
    /// with its real codes.
    const DOWNLOAD: &[u8] = "\u{1b}[?9001h\u{1b}[?1004h\u{1b}[2J\u{1b}[m\u{1b}]0;C:\\Program Files\\WindowsApps\\winget.exe\u{7}\u{1b}[?25l\
\u{1b}[HFound \u{1b}[96mNotion \u{1b}[m[\u{1b}[96mNotion.Notion\u{1b}[m] Version 7.44.1\r\n\
Downloading \u{1b}[94mhttps://example.com/Setup.exe\u{1b}]9;4;3;0\u{1b}\\\u{1b}[m\u{1b}[38;2;0;146;0m\r\n   - \u{1b}[m\u{1b}[38;2;0;146;0m\r   \\ \
\u{1b}[m\r\u{1b}[K\u{1b}[120C\u{1b}]9;4;0;0\u{1b}\\\u{1b}]9;4;1;0\u{1b}\\\
\r  \u{1b}[38;2;0;146;0m\u{1b}[48;2;0;48;0m\u{2588}\u{1b}[29X\u{1b}[m\u{1b}[29C  1024 KB /  113 MB\
\r  \u{1b}]9;4;1;13\u{1b}\\\u{1b}[38;2;0;146;0m\u{1b}[48;2;0;48;0m\u{2588}\u{2588}\u{2588}\u{2592}\u{1b}[26X\u{1b}[m\u{1b}[26C  15.0 MB /  113 MB\
\r  \u{1b}]9;4;1;100\u{1b}\\\u{1b}[38;2;0;146;0m\u{1b}[48;2;0;48;0m\u{2588}\u{2588}\u{2588}\u{2588}\u{1b}[m   113 MB /  113 MB\
\u{1b}]9;4;0;0\u{1b}\\\r\n\u{1b}[?25hSuccessfully verified installer hash\r\n\
\u{1b}]9;4;3;0\u{1b}\\\r   - \r   | \r\u{1b}[KInstaller failed with exit code: 1603\r\n"
        .as_bytes();

    fn read(pieces: &[&[u8]]) -> (Vec<InstallEvent>, String) {
        let mut reader = ConsoleReader::default();
        let mut events = Vec::new();
        for piece in pieces {
            reader.feed(piece, |event| events.push(event));
        }
        (events, reader.last_line().to_string())
    }

    #[test]
    fn a_bar_of_text_has_its_percent_too() {
        let bar =
            b"Downloading: Ubuntu\r\n\r[====     12.7%          ]\r[====100.0%====]\r\nDone it\r\n";
        let (events, last) = read(&[bar]);
        assert_eq!(
            events,
            [InstallEvent::Percent(12), InstallEvent::Percent(100)]
        );
        assert_eq!(last, "Done it");
    }

    fn expected() -> Vec<InstallEvent> {
        vec![
            InstallEvent::Busy,
            InstallEvent::Percent(0),
            InstallEvent::Bytes {
                done: MB,
                total: 113 * MB,
            },
            InstallEvent::Percent(13),
            InstallEvent::Bytes {
                done: 15 * MB,
                total: 113 * MB,
            },
            InstallEvent::Percent(100),
            InstallEvent::Bytes {
                done: 113 * MB,
                total: 113 * MB,
            },
            InstallEvent::Busy,
        ]
    }

    #[test]
    fn reads_the_percent_the_sizes_and_the_last_message() {
        let (events, last) = read(&[DOWNLOAD]);
        assert_eq!(events, expected());
        assert_eq!(last, "Installer failed with exit code: 1603");
    }

    #[test]
    fn sequences_cut_between_reads_are_still_read() {
        let pieces: Vec<&[u8]> = DOWNLOAD.chunks(1).collect();
        assert_eq!(read(&pieces), read(&[DOWNLOAD]));
        let pieces: Vec<&[u8]> = DOWNLOAD.chunks(7).collect();
        assert_eq!(read(&pieces), read(&[DOWNLOAD]));
    }

    #[test]
    fn the_spinner_and_the_bar_are_not_messages() {
        let (_, last) = read(&[b"No package found matching input criteria.\r\n   - \r   / \r  \xe2\x96\x88\xe2\x96\x88 \r"]);
        assert_eq!(last, "No package found matching input criteria.");
    }

    #[test]
    fn a_title_ended_by_another_escape_does_not_swallow_the_rest() {
        let (events, _) = read(&[b"\x1b]0;winget\x1b[?25l\x1b]9;4;1;42\x07"]);
        assert_eq!(events, vec![InstallEvent::Percent(42)]);
    }

    #[test]
    fn the_speed_shows_after_a_second_of_readings() {
        let near = |speed: Option<f64>, expected: f64| {
            speed.is_some_and(|speed| (speed - expected).abs() < 1.)
        };
        let mut meter = SpeedMeter::default();
        meter.sample(0., 0);
        meter.sample(0.5, 5 * MB);
        assert_eq!(meter.bytes_per_second(), None);
        meter.sample(1.0, 10 * MB);
        assert!(near(meter.bytes_per_second(), 10. * MB as f64));
        // Readings too close together are left out.
        meter.sample(1.1, 50 * MB);
        assert!(near(meter.bytes_per_second(), 10. * MB as f64));
        // A slower second moves it, but not all the way.
        meter.sample(2.0, 15 * MB);
        let speed = meter.bytes_per_second().unwrap();
        assert!(speed < 10. * MB as f64 && speed > 5. * MB as f64);
    }

    #[test]
    fn a_jump_to_the_end_gives_no_speed() {
        let mut meter = SpeedMeter::default();
        meter.sample(5.45, MB);
        meter.sample(5.46, 2 * MB);
        assert_eq!(meter.bytes_per_second(), None);
    }
}
