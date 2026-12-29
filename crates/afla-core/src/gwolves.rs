//! G-Wolves' mice with magnetic-era packets of 16 bytes (the HTX Ultra and its
//! kin). Nobody has tried one with this app yet. Their older mice are in
//! `xvi.rs`.
//!
//! Offered: the DPI in use and the polling rate. Left out: the switches, whose
//! writing is not known; lift-off, whose heights are not said; keys, triggers and calibration.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, RATES, State};

pub const VENDOR: u16 = 0x33e4;
pub const USAGE_PAGE: u16 = 0xff02;
/// Every report, its number first.
pub const LENGTH: usize = 17;
const REPORT: u8 = 8;
/// Every report, and every value in the memory, adds up to this.
const WHOLE: u8 = 0x55;

const HELLO: u8 = 1;
const POWER: u8 = 4;
const WRITE: u8 = 7;
const READ: u8 = 8;

const RATE_AT: u16 = 0;
const COUNT_AT: u16 = 2;
const ACTIVE_AT: u16 = 4;
const DPI_AT: u16 = 12;

const STAGES: u8 = 8;
const DPI: (u16, u16) = (50, 26_000);
/// How the mouse writes each of `RATES`.
const CODES: [u8; 7] = [8, 4, 2, 1, 16, 32, 64];

pub type Report = [u8; LENGTH];

/// The receiver they share.
pub const RECEIVER: u16 = 0x3854;

const CABLES: [(u16, &str); 12] = [
    (0x5618, "HTX Ultra"),
    (0x5619, "HTX Ultra"),
    (0x5219, "HTS Plus Pro"),
    (0x5418, "HTS Plus"),
    (0x5419, "HTS Plus"),
    (0x4718, "Lycan"),
    (0x4719, "Lycan"),
    (0x3619, "Fenrir Pro"),
    (0x2719, "HTX Mini"),
    (0x4219, "WARG"),
    (0x2619, "HTX Mini Asym"),
    (0x3519, "Fenrir Asym"),
];

/// What the receiver says it has behind it.
const BEHIND: [(u8, &str); 12] = [
    (2, "HTS Plus"),
    (4, "Lycan"),
    (5, "HTX Ultra"),
    (6, "Lycan"),
    (7, "HTX Ultra"),
    (8, "HTS Plus"),
    (9, "Fenrir Pro"),
    (10, "HTX Mini"),
    (11, "HTS Plus Pro"),
    (12, "WARG"),
    (13, "HTX Mini Asym"),
    (17, "Fenrir Asym"),
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    CABLES.iter().map(|(_, name)| ("G-Wolves", *name))
}

pub fn on_cable(product: u16) -> Option<&'static str> {
    CABLES.iter().find(|one| one.0 == product).map(|one| one.1)
}

fn report(body: &[u8]) -> Report {
    let mut report = [0; LENGTH];
    report[0] = REPORT;
    report[1..1 + body.len()].copy_from_slice(body);
    let sum = report.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    report[LENGTH - 1] = WHOLE.wrapping_sub(sum);
    report
}

fn whole(bytes: &[u8]) -> bool {
    bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)) == WHOLE
}

/// Asks the receiver which mouse it has.
pub fn hello() -> Report {
    report(&[HELLO, 0, 0, 0, 8, 0x4f, 0x4d, 0x53, 0x01])
}

/// The mouse behind the receiver, if this app knows it.
pub fn behind(heard: &[u8]) -> Option<&'static str> {
    let heard = heard.first_chunk::<LENGTH>()?;
    if heard[1] != HELLO || !whole(heard) {
        return None;
    }
    let number = if heard[11] == 0 { 2 } else { heard[11] };
    BEHIND.iter().find(|one| one.0 == number).map(|one| one.1)
}

fn read(at: u16, length: u8) -> Report {
    let [high, low] = at.to_be_bytes();
    report(&[READ, 0, high, low, length])
}

fn write(at: u16, data: &[u8]) -> Report {
    let [high, low] = at.to_be_bytes();
    let mut body = vec![WRITE, 0, high, low, data.len() as u8];
    body.extend_from_slice(data);
    report(&body)
}

pub fn ask_power() -> Report {
    report(&[POWER])
}

pub fn ask_rate() -> Report {
    read(RATE_AT, 2)
}

pub fn ask_count() -> Report {
    read(COUNT_AT, 2)
}

pub fn ask_active() -> Report {
    read(ACTIVE_AT, 2)
}

pub fn ask_step(active: u8) -> Report {
    read(DPI_AT + u16::from(active) * 4, 4)
}

/// Whether a report answers the one sent: `Err` when the mouse says no.
pub fn answer(sent: &Report, heard: &[u8]) -> Option<Result<Report, ()>> {
    let heard = *heard.first_chunk::<LENGTH>()?;
    if heard[..2] != sent[..2] || !whole(&heard) {
        return None;
    }
    if heard[2] != 0 {
        return Some(Err(()));
    }
    let reads_or_writes = [READ, WRITE].contains(&sent[1]);
    (!reads_or_writes || heard[3..5] == sent[3..5]).then_some(Ok(heard))
}

pub fn battery(heard: &Report) -> Option<Battery> {
    let percent = heard[6];
    (percent <= 100).then_some(Battery {
        percent,
        charging: heard[7] == 1,
    })
}

/// A number kept with what completes it.
fn value(heard: &Report) -> Option<u8> {
    whole(&heard[6..8]).then_some(heard[6])
}

/// The step in use, from how many there are and which one it is.
pub fn active(count: &Report, active: &Report) -> Option<u8> {
    let count = value(count).filter(|count| (1..=STAGES).contains(count))?;
    value(active).filter(|active| *active < count)
}

fn dpi(step: &Report) -> Option<u16> {
    let step = &step[6..10];
    (step[0] == step[1] && whole(step)).then(|| {
        let high = u16::from(step[2] >> 2 & 3);
        ((high << 8) + u16::from(step[0]) + 1) * 50
    })
}

/// `None` when what was read makes no sense.
pub fn state(
    name: &str,
    on_cable: bool,
    active: u8,
    rate: &Report,
    step: &Report,
) -> Option<State> {
    let dpi = dpi(step)?;
    let code = value(rate);
    let rate = CODES.iter().position(|one| Some(*one) == code);
    let dials: BTreeMap<_, _> = rate.map(|at| (Dial::Rate, RATES[at])).into_iter().collect();
    Some(State {
        name: format!("G-Wolves {name}"),
        on_cable,
        profile: active + 1,
        dials,
        stages: vec![[dpi, dpi]],
        dpi: DPI,
        dpi_step: 50,
        most_stages: 1,
        ..Default::default()
    })
}

/// The packet that makes this change to what was just read.
pub fn tell(change: &Change, active: u8, state: &State) -> Option<Report> {
    match change {
        Change::Dial(Dial::Rate, rate) if state.dials.contains_key(&Dial::Rate) => {
            let code = CODES[RATES.iter().position(|one| one == rate)?];
            Some(write(RATE_AT, &[code, WHOLE.wrapping_sub(code)]))
        }
        Change::Stages(all) => {
            let [[x, y]] = all[..] else {
                return None;
            };
            if x != y || !(DPI.0..=DPI.1).contains(&x) || !x.is_multiple_of(50) {
                return None;
            }
            let number = x / 50 - 1;
            let [low, high] = number.to_le_bytes();
            let marks = high << 2 | high << 6;
            let sum = low.wrapping_add(low).wrapping_add(marks);
            let data = [low, low, marks, WHOLE.wrapping_sub(sum)];
            Some(write(DPI_AT + u16::from(active) * 4, &data))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// A simulated memory and the answers from it.
    struct Mouse([u8; 64]);

    impl Mouse {
        fn new() -> Self {
            let mut memory = [0; 64];
            memory[..6].copy_from_slice(&[1, 0x54, 4, 0x51, 2, 0x53]);
            for step in 0..4 {
                memory[12 + step * 4..][..4].copy_from_slice(&[15, 15, 0, 0x37]);
            }
            Mouse(memory)
        }

        fn say(&mut self, sent: Report) -> Report {
            let at = usize::from(sent[4]);
            let length = usize::from(sent[5]);
            if sent[1] == WRITE {
                self.0[at..at + length].copy_from_slice(&sent[6..6 + length]);
            }
            let mut body = sent[1..16].to_vec();
            body[5..5 + length].copy_from_slice(&self.0[at..at + length]);
            answer(&sent, &report(&body)).unwrap().unwrap()
        }

        fn state(&mut self) -> (u8, State) {
            let count = self.say(ask_count());
            let used = self.say(ask_active());
            let used = active(&count, &used).unwrap();
            let rate = self.say(ask_rate());
            let step = self.say(ask_step(used));
            (used, state("HTX Ultra", true, used, &rate, &step).unwrap())
        }
    }

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        let mut mouse = Mouse::new();
        assert_eq!(mouse.state().1.stages, [[800, 800]]);
        let changes = RATES.map(|rate| Change::Dial(Dial::Rate, rate));
        for change in changes {
            let (used, state) = mouse.state();
            mouse.say(tell(&change, used, &state).unwrap());
            let Change::Dial(dial, rate) = change else {
                unreachable!()
            };
            assert_eq!(mouse.state().1.dials[&dial], rate);
        }
        for dpi in (DPI.0..=DPI.1).step_by(50) {
            let (used, state) = mouse.state();
            let sent = tell(&Change::Stages(vec![[dpi, dpi]]), used, &state).unwrap();
            assert!(whole(&sent) && sent[1] == WRITE);
            mouse.say(sent);
            assert_eq!(mouse.state().1.stages, [[dpi, dpi]]);
        }
    }

    #[test]
    fn what_the_mouse_does_not_have_makes_no_packet() {
        let (used, state) = Mouse::new().state();
        for change in [
            Change::Dial(Dial::Rate, 300),
            Change::Dial(Dial::Ripple, 1),
            Change::Dial(Dial::Stage, 2),
            Change::Stages(vec![[825, 825]]),
            Change::Stages(vec![[800, 1600]]),
            Change::Stages(vec![[800, 800]; 2]),
            Change::Colors(vec![[0; 3]]),
        ] {
            assert_eq!(tell(&change, used, &state), None, "{change:?}");
        }
    }

    #[test]
    fn an_answer_belongs_to_its_packet() {
        assert_eq!(answer(&ask_rate(), &ask_count()), None);
        assert_eq!(answer(&ask_rate(), &ask_rate()[..10]), None);
        assert_eq!(answer(&ask_power(), &[0; LENGTH]), None);
        assert_eq!(behind(&hello()), Some("HTS Plus"));
        assert_eq!(behind(&ask_power()), None);
    }

    #[test]
    fn numbers_are_one_mouse_each() {
        let mut seen = BTreeSet::from([RECEIVER]);
        assert!(CABLES.iter().all(|one| seen.insert(one.0)));
    }
}
