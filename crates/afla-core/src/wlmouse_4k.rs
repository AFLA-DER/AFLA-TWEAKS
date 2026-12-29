//! WLMouse's Beast X 4K, which speaks otherwise than its sisters. Nobody has
//! tried one with this app yet.
//!
//! The settings are a block read and written in pieces; only the pieces that
//! change are sent. Left out on purpose: DPI different across and up, whose
//! place is not known, the click filter and the profile switch.

use crate::mouse::{Change, Dial, State};

pub const VENDOR: u16 = 0x36a7;
pub const PRODUCT: u16 = 0xa887;
/// A report, its number first.
pub const LENGTH: usize = 64;
const REPORT_ID: u8 = 4;

const OPEN: u8 = 0x01;
const CLOSE: u8 = 0x02;
const READ: u8 = 0x05;
const WRITE: u8 = 0x06;

/// The most bytes of one packet.
const PIECE: usize = 24;
/// The settings of a set, which start at its number times 128.
pub const BLOCK: usize = 0x75;
pub type Block = [u8; BLOCK];

const COUNT: usize = 0x09;
const FAST: usize = 0x0a;
const RATE: usize = 0x0b;
const ACTIVE: usize = 0x0c;
const LIFT: usize = 0x0d;
const STEPS: usize = 0x0e;
const STEP: usize = 9;
const SLEEP: usize = 0x56;
const DEBOUNCE: usize = 0x5a;
const SYNC: usize = 0x5c;

const STAGES: usize = 8;
const DPI: (u16, u16) = (50, 26_000);
const RATES: [u16; 6] = [125, 250, 500, 1000, 2000, 4000];
const SLEEPS: [u16; 3] = [30, 60, 300];
const DEBOUNCE_MOST: u16 = 12;

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("WLMouse", "Beast X 4K"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    pub report: [u8; LENGTH],
}

fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xffff, |mut crc, byte| {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            let carry = crc & 1;
            crc >>= 1;
            if carry == 1 {
                crc ^= 0xa001;
            }
        }
        crc
    })
}

fn packet(command: u8, address: u16, data: &[u8], length: usize) -> Packet {
    let mut report = [0; LENGTH];
    report[0] = REPORT_ID;
    report[3] = command;
    report[4] = length as u8;
    report[5..7].copy_from_slice(&address.to_le_bytes());
    report[8..8 + data.len()].copy_from_slice(data);
    let sum = crc(&report[3..32]);
    report[1..3].copy_from_slice(&sum.to_le_bytes());
    Packet { report }
}

impl Packet {
    /// The data of the answer to this packet, or that the mouse said no.
    pub fn answer(&self, heard: &[u8]) -> Option<Result<[u8; PIECE], ()>> {
        let heard: &[u8; 32] = heard.first_chunk()?;
        if heard[0] != REPORT_ID || heard[3] != self.report[3] || heard[5..7] != self.report[5..7] {
            return None;
        }
        if heard[7] >= 0xfe {
            return Some(Err(()));
        }
        // A read that comes back short is of no use.
        if heard[3] == READ && heard[4] < self.report[4] {
            return None;
        }
        heard[8..].first_chunk().copied().map(Ok)
    }
}

/// Which set of settings is in use.
pub fn ask_profile() -> Packet {
    packet(READ, 0, &[], 1)
}

fn base(profile: u8) -> u16 {
    u16::from(profile) << 7
}

/// The pieces of the block of a set.
pub fn ask_block(profile: u8) -> impl Iterator<Item = Packet> {
    (0..BLOCK).step_by(PIECE).map(move |at| {
        let length = PIECE.min(BLOCK - at);
        packet(READ, base(profile) + at as u16, &[], length)
    })
}

fn word(block: &Block, at: usize) -> u16 {
    u16::from_le_bytes([block[at], block[at + 1]])
}

fn count(block: &Block) -> usize {
    usize::from(block[COUNT])
}

/// Whether the block holds settings.
pub fn fits(block: &Block) -> bool {
    (1..=STAGES).contains(&count(block))
        && usize::from(block[ACTIVE]) < count(block)
        && (1..=30_000).contains(&word(block, STEPS + 2))
}

fn stages(block: &Block) -> Vec<[u16; 2]> {
    (0..count(block).min(STAGES))
        .map(|at| [word(block, STEPS + at * STEP + 2); 2])
        .collect()
}

pub fn state(profile: u8, block: &Block) -> State {
    let switch = |at: usize| (block[at] < 2).then(|| u16::from(block[at]));
    let dials = [
        (Dial::Stage, Some(u16::from(block[ACTIVE]) + 1)),
        (Dial::Rate, RATES.get(usize::from(block[RATE])).copied()),
        (
            Dial::LiftOff,
            (block[LIFT] < 2).then(|| (u16::from(block[LIFT]) + 1) * 10),
        ),
        (Dial::Performance, switch(FAST)),
        (Dial::MotionSync, switch(SYNC)),
        (
            Dial::Debounce,
            Some(block[DEBOUNCE].into()).filter(|ms| *ms <= DEBOUNCE_MOST),
        ),
        (Dial::Sleep, Some(word(block, SLEEP))),
    ];
    State {
        name: "WLMouse Beast X 4K".into(),
        on_cable: false,
        profile: profile + 1,
        dials: dials
            .into_iter()
            .filter_map(|(dial, value)| Some((dial, value?)))
            .collect(),
        stages: stages(block),
        choices: [
            (Dial::Rate, RATES.to_vec()),
            (Dial::LiftOff, vec![10, 20]),
            (Dial::Debounce, (0..=DEBOUNCE_MOST).collect()),
            (Dial::Sleep, SLEEPS.to_vec()),
        ]
        .into(),
        dpi: DPI,
        dpi_step: 50,
        most_stages: STAGES,
        ..Default::default()
    }
}

/// The block with the change made; `None` for what this mouse doesn't have.
fn changed(change: &Change, block: &Block) -> Option<Block> {
    let mut new = *block;
    match change {
        Change::Colors(_) => return None,
        Change::Stages(all) => {
            let was = stages(block);
            let good = all.iter().enumerate().all(|(at, &[x, y])| {
                // A step that stays as it was may hold what it likes.
                was.get(at) == Some(&[x, y])
                    || x == y && (DPI.0..=DPI.1).contains(&x) && x.is_multiple_of(50)
            });
            if !(1..=STAGES).contains(&all.len())
                || usize::from(block[ACTIVE]) >= all.len()
                || !good
            {
                return None;
            }
            for (at, &[x, _]) in all.iter().enumerate() {
                new[STEPS + at * STEP + 2..][..2].copy_from_slice(&x.to_le_bytes());
            }
            new[COUNT] = all.len() as u8;
        }
        Change::Dial(dial, value) => {
            let value = *value;
            // Only what could be read is written.
            state(0, block).dials.get(dial)?;
            let switch = || (value < 2).then_some(value as u8);
            // The fast mode doesn't go over 1000 times a second.
            match dial {
                Dial::Stage => {
                    let at = usize::from(value.checked_sub(1)?);
                    new[ACTIVE] = (at < count(block)).then_some(at as u8)?;
                }
                Dial::Rate if value <= 1000 || block[FAST] == 0 => {
                    new[RATE] = RATES.iter().position(|rate| *rate == value)? as u8;
                }
                Dial::LiftOff => new[LIFT] = [10, 20].iter().position(|one| *one == value)? as u8,
                Dial::Performance => {
                    let slow = usize::from(block[RATE]) <= 3;
                    new[FAST] = switch().filter(|on| *on == 0 || slow)?;
                }
                Dial::MotionSync => new[SYNC] = switch()?,
                Dial::Debounce if value <= DEBOUNCE_MOST => new[DEBOUNCE] = value as u8,
                Dial::Sleep if SLEEPS.contains(&value) => {
                    new[SLEEP..SLEEP + 2].copy_from_slice(&value.to_le_bytes());
                }
                _ => return None,
            }
        }
    }
    Some(new)
}

/// The packets that make this change to the block just read, between the
/// order to start and the one to end.
pub fn tell(change: &Change, profile: u8, block: &Block) -> Option<Vec<Packet>> {
    if !fits(block) {
        return None;
    }
    let new = changed(change, block)?;
    let mut all = vec![packet(OPEN, 0, &[], 0)];
    for (at, (new, was)) in new.chunks(PIECE).zip(block.chunks(PIECE)).enumerate() {
        if new != was {
            let address = base(profile) + (at * PIECE) as u16;
            all.push(packet(WRITE, address, new, new.len()));
        }
    }
    all.push(packet(CLOSE, 0, &[], 0));
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Block {
        let mut block = [0; BLOCK];
        block[COUNT] = 4;
        block[RATE] = 3;
        block[ACTIVE] = 1;
        for at in 0..STAGES {
            let dpi = (400 * (at as u16 + 1)).to_le_bytes();
            block[STEPS + at * STEP + 2..][..2].copy_from_slice(&dpi);
        }
        block[SLEEP] = 60;
        block[DEBOUNCE] = 4;
        block[0x70] = 0x5a;
        block
    }

    fn told(block: &mut Block, change: &Change) {
        for one in tell(change, 2, block).unwrap() {
            let report = one.report;
            if report[3] == WRITE {
                let at = usize::from(u16::from_le_bytes([report[5], report[6]]) - base(2));
                let length = usize::from(report[4]);
                block[at..at + length].copy_from_slice(&report[8..8 + length]);
            }
        }
    }

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        let mut block = memory();
        let start = state(0, &block);
        for &dial in start.dials.keys() {
            let all = match start.choices(dial) {
                [] if dial == Dial::Stage => vec![1, 2, 3, 4],
                [] => vec![0, 1],
                all => all.to_vec(),
            };
            for value in all {
                told(&mut block, &Change::Dial(dial, value));
                assert_eq!(state(0, &block).dials.get(&dial), Some(&value), "{dial:?}");
            }
            // Down to a rate the fast mode takes.
            told(&mut block, &Change::Dial(Dial::Rate, 1000));
        }
        for dpi in [DPI.0, DPI.1] {
            let all = vec![[dpi, dpi]; 8];
            told(&mut block, &Change::Stages(all.clone()));
            assert_eq!(state(0, &block).stages, all);
        }
        assert_eq!(block[0x70], 0x5a);
    }

    #[test]
    fn what_the_mouse_does_not_have_makes_no_packet() {
        let block = memory();
        for change in [
            Change::Dial(Dial::Rate, 8000),
            Change::Dial(Dial::Stage, 5),
            Change::Dial(Dial::LiftOff, 7),
            Change::Dial(Dial::Ripple, 1),
            Change::Dial(Dial::Debounce, 13),
            Change::Dial(Dial::Sleep, 90),
            Change::Stages(vec![[800, 800]]),
            Change::Stages(vec![[800, 1600]; 4]),
            Change::Stages(vec![[30_000, 30_000]; 4]),
            Change::Colors(vec![[0; 3]]),
        ] {
            assert_eq!(tell(&change, 0, &block), None, "{change:?}");
        }
        assert_eq!(tell(&Change::Dial(Dial::Debounce, 2), 0, &[0; BLOCK]), None);
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let block = memory();
        let mut packets: Vec<_> = ask_block(7).chain([ask_profile()]).collect();
        for dial in Dial::ALL {
            for value in 0..=4000 {
                let told = tell(&Change::Dial(dial, value), 1, &block);
                packets.extend(told.into_iter().flatten());
            }
        }
        for one in packets {
            assert!([OPEN, CLOSE, READ, WRITE].contains(&one.report[3]));
        }
    }

    #[test]
    fn an_answer_belongs_to_its_packet() {
        assert_eq!(crc(b"123456789"), 0x4b37);
        let asked = ask_block(1).next().unwrap();
        assert_eq!(asked.report[3..7], [READ, 24, 128, 0]);
        assert!(asked.answer(&asked.report).unwrap().is_ok());
        assert_eq!(asked.answer(&ask_profile().report), None);
        assert_eq!(asked.answer(&asked.report[..20]), None);
        let mut no = asked.report;
        no[7] = 0xff;
        assert_eq!(asked.answer(&no), Some(Err(())));
    }
}
