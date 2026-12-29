//! Wuque's magnetic keyboards: how often they speak. Nobody has tried one with
//! this app yet.

use crate::keyboard::{Knob, Setting, State};

pub const PAGES: [u16; 2] = [0xffb0, 0xff80];
pub const USAGE: u16 = 1;
/// A packet with the number of its report, always 0.
pub const REPORT: usize = 65;

pub type Report = [u8; REPORT];

/// The maker's number, the model's and its name.
const MODELS: [(u16, u16, &str); 3] = [
    (0x1ca6, 0x1b10, "BABAO60 HE"),
    (0x36b5, 0x75d4, "BABAO80 HE"),
    (0x1ca6, 0x1b09, "ZOOM TIGA HE"),
];

pub fn model(vendor: u16, product: u16) -> Option<&'static str> {
    let ours = |one: &&(u16, u16, &str)| (one.0, one.1) == (vendor, product);
    Some(MODELS.iter().find(ours)?.2)
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.into_iter().map(|(.., name)| ("Wuque", name))
}

/// Times a second, by the number that says it.
const RATES: [u32; 7] = [8000, 4000, 2000, 1000, 500, 250, 125];
/// The group of what is for the whole keyboard, and the rate inside it.
const RATE: [u8; 2] = [2, 5];
const LIST: u8 = 0;
const NOW: u8 = 1;
const WRITE: u8 = 2;

fn report(args: &[u8]) -> Report {
    let mut bytes = [0; REPORT];
    bytes[1..3].copy_from_slice(&RATE);
    bytes[3..3 + args.len()].copy_from_slice(args);
    bytes
}

pub fn ask_rates() -> Report {
    report(&[LIST])
}

pub fn ask_rate() -> Report {
    report(&[NOW])
}

/// `None` when it is not the answer to `sent`; `Some(None)` when the keyboard
/// says it can't; else what follows the echo.
pub fn answer<'a>(sent: &Report, heard: &'a [u8]) -> Option<Option<&'a [u8]>> {
    let [0, group, command, rest @ ..] = heard else {
        return None;
    };
    if *group != sent[1] {
        return None;
    }
    if *command == 0xff {
        return Some(None);
    }
    let (echo, rest) = rest.split_first()?;
    (*command == sent[2] && *echo == sent[3]).then_some(Some(rest))
}

fn hertz(code: u8) -> Option<u32> {
    RATES.get(usize::from(code)).copied()
}

/// From the answers to `ask_rate` and `ask_rates`.
pub fn state(name: &str, now: &[u8], list: &[u8]) -> State {
    let mut choices: Vec<u32> = list.split_first().map_or(Vec::new(), |(count, codes)| {
        let codes = codes.get(..usize::from(*count)).unwrap_or_default();
        codes.iter().filter_map(|code| hertz(*code)).collect()
    });
    choices.sort_unstable();
    choices.dedup();
    let now = now.first().and_then(|code| hertz(*code));
    let rate = now
        .filter(|now| choices.contains(now))
        .map(|now| (Knob::Rate, Setting { now, choices }));
    State {
        name: format!("Wuque {name}"),
        knobs: rate.into_iter().collect(),
        ..Default::default()
    }
}

pub fn tell(knob: Knob, value: u32) -> Option<Report> {
    let code = RATES.iter().position(|rate| *rate == value)?;
    (knob == Knob::Rate).then(|| report(&[WRITE, code as u8]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTED: [u8; 7] = [6, 0, 1, 2, 3, 4, 5];

    #[test]
    fn says_back_what_it_was_told() {
        for value in state("x", &[0], &LISTED).knobs[&Knob::Rate].choices.clone() {
            let packet = tell(Knob::Rate, value).unwrap();
            assert_eq!(packet[..4], [0, 2, 5, 2]);
            assert!(packet[5..].iter().all(|byte| *byte == 0));
            let kept = state("x", &packet[4..5], &LISTED);
            assert_eq!(kept.knobs[&Knob::Rate].now, value);
        }
    }

    #[test]
    fn only_what_it_lists() {
        assert!(state("x", &[6], &LISTED).knobs.is_empty());
        assert!(state("x", &[0], &[9, 0]).knobs.is_empty());
        assert!(state("x", &[], &LISTED).knobs.is_empty());
        assert_eq!(tell(Knob::Rate, 3000), None);
        assert_eq!(tell(Knob::Sleep, 1000), None);
    }

    #[test]
    fn answers_belong_to_their_question() {
        let asked = ask_rate();
        assert_eq!(answer(&asked, &[0, 2, 5, 1, 3]), Some(Some(&[3][..])));
        assert_eq!(answer(&asked, &[0, 2, 0xff, 0]), Some(None));
        assert_eq!(answer(&asked, &[0, 2, 5, 0, 3]), None);
        assert_eq!(answer(&asked, &[0, 4, 5, 1, 3]), None);
        assert_eq!(answer(&asked, &[0, 2, 5]), None);
    }

    #[test]
    fn product_ids_are_unique() {
        for (at, one) in MODELS.iter().enumerate() {
            let other = |other: &(u16, u16, &str)| (other.0, other.1) != (one.0, one.1);
            assert!(MODELS[at + 1..].iter().all(other));
        }
    }
}
