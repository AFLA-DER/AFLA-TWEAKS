//! How Razer's mice are asked about their settings, from what openrazer's
//! drivers document. Each packet carries a number that depends on the model:
//! `IDS` are tried in turn.

use crate::mouse::{Answer, Battery};

pub const VENDOR: u16 = 0x1532;
/// The number of the report, always 0, and then its bytes.
pub const REPORT: usize = 91;
pub const IDS: [u8; 3] = [0x1f, 0x3f, 0xff];
const ARGS: usize = 9;

pub type Report = [u8; REPORT];

fn report(id: u8, class: u8, command: u8, size: u8, args: &[u8]) -> Report {
    let mut bytes = [0; REPORT];
    bytes[2] = id;
    bytes[6..9].copy_from_slice(&[size, class, command]);
    bytes[ARGS..ARGS + args.len()].copy_from_slice(args);
    bytes[89] = bytes[3..89].iter().fold(0, |all, byte| all ^ byte);
    bytes
}

pub fn answer(sent: &Report, heard: &Report) -> Answer {
    if heard[7..9] != sent[7..9] {
        return Answer::Other;
    }
    match heard[1] {
        2 => Answer::Yes,
        4 => Answer::Asleep,
        3 | 5 => Answer::No,
        // Still at work.
        _ => Answer::Other,
    }
}

pub fn ask_battery(id: u8) -> Report {
    report(id, 0x07, 0x80, 2, &[])
}

pub fn ask_charging(id: u8) -> Report {
    report(id, 0x07, 0x84, 2, &[])
}

pub fn told_battery(level: &Report, charging: Option<&Report>) -> Battery {
    Battery {
        percent: (u16::from(level[ARGS + 1]) * 100 / 255) as u8,
        charging: charging.is_some_and(|heard| heard[ARGS + 1] == 1),
    }
}

pub fn ask_dpi(id: u8) -> Report {
    report(id, 0x04, 0x85, 7, &[])
}

/// Across and up.
pub fn told_dpi(heard: &Report) -> Option<[u16; 2]> {
    let number = |at: usize| u16::from_be_bytes([heard[at], heard[at + 1]]);
    let dpi = [number(ARGS + 1), number(ARGS + 3)];
    dpi.iter().all(|one| *one > 0).then_some(dpi)
}

/// The 1 asks the mouse to keep it when it is turned off.
pub fn tell_dpi(id: u8, [x, y]: [u16; 2]) -> Report {
    let ([a, b], [c, d]) = (x.to_be_bytes(), y.to_be_bytes());
    report(id, 0x04, 0x05, 7, &[1, a, b, c, d])
}

/// The two ways to say the polling rate: the second goes past 1000.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rates {
    Usual,
    Fast,
}

impl Rates {
    const fn codes(self) -> &'static [(u16, u8)] {
        match self {
            Rates::Usual => &[(125, 8), (500, 2), (1000, 1)],
            Rates::Fast => &[
                (125, 0x40),
                (500, 0x10),
                (1000, 8),
                (2000, 4),
                (4000, 2),
                (8000, 1),
            ],
        }
    }

    pub fn all(self) -> Vec<u16> {
        self.codes().iter().map(|(rate, _)| *rate).collect()
    }

    pub fn ask(self, id: u8) -> Report {
        match self {
            Rates::Usual => report(id, 0x00, 0x85, 1, &[]),
            Rates::Fast => report(id, 0x00, 0xc0, 1, &[]),
        }
    }

    pub fn told(self, heard: &Report) -> Option<u16> {
        let code = match self {
            Rates::Usual => heard[ARGS],
            Rates::Fast => heard[ARGS + 1],
        };
        (self.codes().iter())
            .find(|(_, one)| *one == code)
            .map(|(rate, _)| *rate)
    }

    /// What to send, in turn: some mice want the fast one said twice.
    pub fn tell(self, id: u8, rate: u16) -> Option<Vec<Report>> {
        let (_, code) = self.codes().iter().find(|(one, _)| *one == rate)?;
        Some(match self {
            Rates::Usual => vec![report(id, 0x00, 0x05, 1, &[*code])],
            Rates::Fast => [0, 1]
                .map(|turn| report(id, 0x00, 0x40, 2, &[turn, *code]))
                .to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(sent: &Report, status: u8, args: &[u8]) -> Report {
        let mut bytes = *sent;
        bytes[1] = status;
        bytes[ARGS..ARGS + args.len()].copy_from_slice(args);
        bytes
    }

    #[test]
    fn a_packet_has_its_parts_in_place() {
        let dpi = tell_dpi(0x1f, [1600, 800]);
        assert_eq!(dpi[..9], [0, 0, 0x1f, 0, 0, 0, 7, 0x04, 0x05]);
        assert_eq!(dpi[9..14], [1, 0x06, 0x40, 0x03, 0x20]);
        // The sum covers all but the status, the id and itself.
        assert_eq!(dpi[89], 7 ^ 4 ^ 5 ^ 1 ^ 0x06 ^ 0x40 ^ 0x03 ^ 0x20);
    }

    #[test]
    fn an_answer_is_told_from_the_others() {
        let sent = ask_dpi(0x3f);
        assert_eq!(answer(&sent, &heard(&sent, 2, &[])), Answer::Yes);
        assert_eq!(answer(&sent, &heard(&sent, 1, &[])), Answer::Other);
        assert_eq!(answer(&sent, &heard(&sent, 4, &[])), Answer::Asleep);
        assert_eq!(answer(&sent, &heard(&sent, 5, &[])), Answer::No);
        assert_eq!(answer(&sent, &ask_battery(0x3f)), Answer::Other);
    }

    #[test]
    fn the_answers_are_read() {
        let sent = ask_dpi(0xff);
        let dpi = told_dpi(&heard(&sent, 2, &[0, 0x06, 0x40, 0x06, 0x40]));
        assert_eq!(dpi, Some([1600, 1600]));
        assert_eq!(told_dpi(&heard(&sent, 2, &[0; 5])), None);
        let level = heard(&ask_battery(0xff), 2, &[0, 128]);
        let charging = heard(&ask_charging(0xff), 2, &[0, 1]);
        let battery = told_battery(&level, Some(&charging));
        assert_eq!((battery.percent, battery.charging), (50, true));
    }

    #[test]
    fn a_rate_is_read_as_it_was_said() {
        for way in [Rates::Usual, Rates::Fast] {
            for rate in way.all() {
                let sent = way.tell(0x1f, rate).unwrap();
                assert_eq!(way.told(&sent[0]), Some(rate));
            }
        }
        assert_eq!(Rates::Usual.tell(0x1f, 8000), None);
        assert_eq!(Rates::Fast.tell(0x1f, 8000).unwrap().len(), 2);
    }
}
