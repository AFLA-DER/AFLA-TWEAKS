//! AJAZZ's NJ07 and NJ08, on their cable or their receiver: one block of
//! settings read and written whole. Nobody has tried one with this app yet.
//!
//! Left out: the lift-off distance, whose codes have no known length.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, NEVER, State};

pub const CABLE: u16 = 0xa8a4;
pub const RECEIVER: u16 = 0xa8a5;
pub const USAGE: (u16, u16) = (0xff01, 0x10);
/// Every packet, the number of the report first.
pub const FRAME: usize = 64;
pub type Frame = [u8; FRAME];

const REPORT: u8 = 0xf0;
const GET: u8 = 0x0e;
const PUT: u8 = 0x0f;
const BATTERY: u8 = 0x30;
const STAGES: u8 = 6;
/// The place of each rate is its code less one.
const RATES: [u16; 4] = [125, 250, 500, 1000];
/// What its maker's program offers.
const OFFERED: [u16; 3] = [125, 500, 1000];
const SLEEPS: [u16; 7] = [60, 180, 300, 600, 1200, 1800, 3600];

/// Each with its number and its highest DPI.
const MODELS: [(u16, &str, u16); 6] = [
    (0x2157, "NJ07", 12_800),
    (0x2158, "NJ08", 12_800),
    (0x2167, "NJ07 MC", 24_000),
    (0x2168, "NJ08 MC", 24_000),
    (0x2177, "NJ07 MC PRO", 24_000),
    (0x2178, "NJ08 MC PRO", 24_000),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    most: u16,
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|(_, name, _)| ("AJAZZ", *name))
}

pub fn find(vendor: u16, product: u16) -> Option<Model> {
    let (_, name, most) = MODELS.iter().find(|(one, ..)| *one == product)?;
    [CABLE, RECEIVER]
        .contains(&vendor)
        .then_some(Model { name, most: *most })
}

fn packet(head: &[u8]) -> Frame {
    let mut frame = [0; FRAME];
    frame[0] = REPORT;
    frame[1..=head.len()].copy_from_slice(head);
    frame
}

pub fn ask_settings() -> Frame {
    packet(&[GET, 1, 0x0b, 0x2e])
}

pub fn ask_battery() -> Frame {
    packet(&[BATTERY, 1])
}

/// What follows the report's number in an answer to `asked`, when it is one
/// and long enough.
pub fn answer(asked: &Frame, heard: &[u8]) -> Option<Frame> {
    let mut body = [0; FRAME];
    let rest = heard.get(1..).filter(|rest| rest.len() >= 54)?;
    if rest[0] != asked[1] {
        return None;
    }
    let len = rest.len().min(FRAME);
    body[..len].copy_from_slice(&rest[..len]);
    Some(body)
}

pub fn told_battery(reply: &Frame) -> Option<Battery> {
    (reply[0] == BATTERY && reply[7] <= 100).then_some(Battery {
        percent: reply[7],
        charging: reply[8] != 0,
    })
}

/// A memory never written reads all the same, and says nothing.
pub fn blank(block: &Frame) -> bool {
    matches!(block[13..16], [0, 0, 0] | [0xff, 0xff, 0xff])
}

fn stages(model: Model, block: &Frame) -> Option<Vec<[u16; 2]>> {
    let count = block[10];
    if blank(block) || !(1..=STAGES).contains(&count) {
        return None;
    }
    (0..usize::from(count))
        .map(|at| {
            let dpi = u16::from_le_bytes([block[12 + 2 * at], block[13 + 2 * at]]);
            (50..=model.most).contains(&dpi).then_some([dpi; 2])
        })
        .collect()
}

pub fn state(model: Model, block: &Frame, on_cable: bool, battery: Option<Battery>) -> State {
    let mut dials = BTreeMap::new();
    let mut choices = BTreeMap::new();
    let stages = stages(model, block).unwrap_or_default();
    if !blank(block) {
        if let Some(hz) = usize::from(block[9])
            .checked_sub(1)
            .and_then(|at| RATES.get(at))
        {
            dials.insert(Dial::Rate, *hz);
        }
        if (1..=stages.len()).contains(&usize::from(block[11])) {
            dials.insert(Dial::Stage, block[11].into());
        }
        let minutes = u16::from(block[51]);
        if minutes <= 100 {
            let seconds = if minutes == 0 { NEVER } else { minutes * 60 };
            dials.insert(Dial::Sleep, seconds);
        }
        choices.insert(Dial::Rate, OFFERED.to_vec());
        let mut sleeps = SLEEPS.to_vec();
        sleeps.push(NEVER);
        choices.insert(Dial::Sleep, sleeps);
    }
    State {
        name: format!("AJAZZ {}", model.name),
        on_cable,
        battery,
        profile: 1,
        dials,
        choices,
        dpi: (50, model.most),
        dpi_step: 50,
        most_stages: stages.len(),
        same_stages: true,
        stages,
        ..Default::default()
    }
}

/// The write of a change: the block as it was read but for the one thing.
pub fn tell(model: Model, change: &Change, block: &Frame) -> Option<Frame> {
    if blank(block) || block[0] != GET {
        return None;
    }
    let mut new = *block;
    match change {
        Change::Dial(Dial::Rate, value) if OFFERED.contains(value) => {
            new[9] = RATES.iter().position(|hz| hz == value)? as u8 + 1;
        }
        Change::Dial(Dial::Stage, value) => {
            if !(1..=stages(model, block)?.len() as u16).contains(value) {
                return None;
            }
            new[11] = *value as u8;
        }
        Change::Dial(Dial::Sleep, value) => {
            new[51] = match *value {
                NEVER => 0,
                value if SLEEPS.contains(&value) => (value / 60) as u8,
                _ => return None,
            };
        }
        Change::Stages(wanted) => {
            let now = stages(model, block)?;
            if wanted.len() != now.len() {
                return None;
            }
            for (at, (stage, old)) in wanted.iter().zip(&now).enumerate() {
                let [x, y] = *stage;
                if stage != old {
                    if x != y || !(50..=model.most).contains(&x) || !x.is_multiple_of(50) {
                        return None;
                    }
                    new[12 + 2 * at..14 + 2 * at].copy_from_slice(&x.to_le_bytes());
                }
            }
        }
        _ => return None,
    }
    // The head of a write, as its maker's program sends it.
    new[..9].copy_from_slice(&[PUT, 1, 0x0a, 0x2f, 0, 0, 0, 0, 0]);
    let mut frame = [0; FRAME];
    frame[0] = REPORT;
    frame[1..55].copy_from_slice(&new[..54]);
    Some(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> Frame {
        let mut block = [0; FRAME];
        block[..12].copy_from_slice(&[GET, 1, 0x0b, 0x2e, 0, 0, 0, 0, 0, 4, 6, 3]);
        for at in 0..6 {
            block[12 + 2 * at..14 + 2 * at].copy_from_slice(&800u16.to_le_bytes());
        }
        block[24..54].fill(0x37);
        block[51] = 10;
        block
    }

    fn change(model: Model, kept: &mut Frame, change: &Change) -> Option<()> {
        let sent = tell(model, change, kept)?;
        // Only ever the write of the settings.
        assert_eq!(sent[..5], [REPORT, PUT, 1, 0x0a, 0x2f]);
        let mut read = [0; FRAME];
        read[..54].copy_from_slice(&sent[1..55]);
        read[..4].copy_from_slice(&[GET, 1, 0x0b, 0x2e]);
        *kept = read;
        Some(())
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for (product, ..) in MODELS {
            let model = find(CABLE, product).unwrap();
            let mut kept = block();
            let state = |kept: &Frame| state(model, kept, true, None);
            for (dial, values) in state(&kept).choices {
                for value in values {
                    change(model, &mut kept, &Change::Dial(dial, value)).unwrap();
                    assert_eq!(state(&kept).dials[&dial], value);
                }
            }
            for stage in 1..=6 {
                change(model, &mut kept, &Change::Dial(Dial::Stage, stage)).unwrap();
                assert_eq!(state(&kept).dials[&Dial::Stage], stage);
            }
            for dpi in (50..=model.most).step_by(50) {
                let mut all = state(&kept).stages;
                all[5] = [dpi; 2];
                change(model, &mut kept, &Change::Stages(all.clone())).unwrap();
                assert_eq!(state(&kept).stages, all);
            }
            assert_eq!(kept[24..51], block()[24..51]);
            assert_eq!(kept[52..], block()[52..]);
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let model = find(RECEIVER, 0x2157).unwrap();
        for wrong in [
            Change::Dial(Dial::Rate, 250),
            Change::Dial(Dial::Stage, 7),
            Change::Dial(Dial::Sleep, 90),
            Change::Dial(Dial::LiftOff, 10),
            Change::Stages(vec![[12_850; 2]; 6]),
            Change::Stages(vec![[800; 2]]),
        ] {
            assert_eq!(tell(model, &wrong, &block()), None, "{wrong:?}");
        }
        let mut empty = block();
        empty[13..16].fill(0xff);
        assert_eq!(tell(model, &Change::Dial(Dial::Rate, 500), &empty), None);
    }

    #[test]
    fn an_answer_belongs_to_its_own_packet() {
        let mut heard = [0; FRAME];
        heard[1..55].copy_from_slice(&block()[..54]);
        assert_eq!(answer(&ask_settings(), &heard), Some(block()));
        assert_eq!(answer(&ask_battery(), &heard), None);
        assert_eq!(answer(&ask_settings(), &heard[..40]), None);
    }

    #[test]
    fn no_number_is_another_familys() {
        for (at, (product, ..)) in MODELS.iter().enumerate() {
            assert!(MODELS[at + 1..].iter().all(|other| other.0 != *product));
            for vendor in [CABLE, RECEIVER] {
                assert!(crate::xvi::find(vendor, *product).is_none());
                assert!(crate::compx::find(vendor, *product).is_none());
            }
        }
    }
}
