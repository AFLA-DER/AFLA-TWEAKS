//! Endgame Gear's 8K mice on their cable. Nobody has tried one with this app
//! yet.
//!
//! The settings are one long block: read, one thing changed, all of it sent
//! back. Left out on purpose: the DPI step in use, which the mouse doesn't
//! say; the 4K wireless mice and their dongle, which take their changes in
//! pieces; glass mode, buttons, click filters and every way to reset.

use std::collections::BTreeMap;

use crate::mouse::{Change, Dial, State};

pub const VENDOR: u16 = 0x3367;
/// The settings report, its number first.
pub const LENGTH: usize = 1041;
pub type Block = [u8; LENGTH];

/// The report of the settings and the one of the orders.
const CONFIG: u8 = 0xa0;
const COMMAND: u8 = 0xa1;
const LOAD: u8 = 0x12;
const STORE: u8 = 0x11;
const DONE: u8 = 0x01;

// Places in the block, the number of the report first.
const DIVIDER: usize = 21;
const LIFT: usize = 25;
const SNAP: usize = 26;
const RIPPLE: usize = 27;
const SYNC: usize = 28;
const COUNT: usize = 30;
/// Each step: whether the two ways differ, across, up.
const STEPS: usize = 51;
const GLASS: usize = 127;

const STAGES: usize = 4;
const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    product: u16,
    /// The lowest DPI, the highest, its multiple up to 10,000 and above.
    dpi: (u16, u16, u16, u16),
    /// The lift-off heights, each with the byte that says it.
    lifts: &'static [(u16, u8)],
    /// It has ripple to switch, apart from its other smoothing.
    ripple: bool,
    /// Motion sync works at 8000 times a second.
    fast_sync: bool,
    /// It has a mode for glass, which takes lift-off and rate for itself.
    glass: bool,
}

const LOW: &[(u16, u8)] = &[(7, 0), (10, 1), (20, 2)];
/// Every tenth from 0.7 to 1.7 mm.
const FINE: &[(u16, u8)] = &[
    (7, 0),
    (8, 1),
    (9, 2),
    (10, 3),
    (11, 4),
    (12, 5),
    (13, 6),
    (14, 7),
    (15, 8),
    (16, 9),
    (17, 10),
];
const EL1: &[(u16, u8)] = &[(7, 0xc2), (10, 0xc7), (12, 0xce), (15, 0xd2), (17, 0xd9)];

const FIRST: Model = Model {
    name: "",
    product: 0,
    dpi: (50, 26_000, 50, 50),
    lifts: LOW,
    ripple: true,
    fast_sync: false,
    glass: false,
};
const SECOND: Model = Model {
    dpi: (10, 30_000, 10, 50),
    lifts: FINE,
    fast_sync: true,
    glass: true,
    ..FIRST
};

const fn of(like: Model, product: u16, name: &'static str) -> Model {
    Model {
        name,
        product,
        ..like
    }
}

pub const MODELS: &[Model] = &[
    of(FIRST, 0x1964, "OP1 8K"),
    of(FIRST, 0x1966, "XM2 8K"),
    Model {
        dpi: (50, 30_000, 50, 50),
        fast_sync: true,
        glass: true,
        ..of(FIRST, 0x1976, "OP1 8K Purple Frost")
    },
    of(SECOND, 0x1978, "OP1 8K v2"),
    of(SECOND, 0x1980, "XM2 8K v2"),
    Model {
        dpi: (1, 40_000, 1, 1),
        lifts: EL1,
        ripple: false,
        glass: false,
        ..of(SECOND, 0x1988, "EL1")
    },
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| ("Endgame Gear", model.name))
}

pub fn find(product: u16) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.product == product)
}

fn report(id: u8, first: u8) -> Block {
    let mut block = [0; LENGTH];
    block[..2].copy_from_slice(&[id, first]);
    block
}

/// Asks the mouse to make its settings ready.
pub fn load() -> Block {
    report(COMMAND, LOAD)
}

/// Where the answer goes.
pub fn blank() -> Block {
    report(CONFIG, 0)
}

fn word(block: &Block, at: usize) -> u16 {
    u16::from_le_bytes([block[at], block[at + 1]])
}

impl Model {
    fn dpi_fits(&self, dpi: u16) -> bool {
        let (least, most, fine, coarse) = self.dpi;
        let step = if dpi <= 10_000 { fine } else { coarse };
        (least..=most).contains(&dpi) && dpi.is_multiple_of(step)
    }

    fn count(block: &Block) -> usize {
        usize::from(block[COUNT])
    }

    /// Whether this is a whole answer with settings in it.
    pub fn fits(&self, block: &Block) -> bool {
        let first = word(block, STEPS + 1);
        block[1] == DONE
            && (1..=STAGES).contains(&Self::count(block))
            && block[DIVIDER] != 0
            && (self.dpi.0..=self.dpi.1).contains(&first)
    }

    fn stages(block: &Block) -> Vec<[u16; 2]> {
        (0..Self::count(block))
            .map(|at| STEPS + at * 5)
            .map(|at| [word(block, at + 1), word(block, at + 3)])
            .collect()
    }

    fn in_glass(&self, block: &Block) -> bool {
        self.glass && block[GLASS] != 0
    }

    pub fn state(&self, block: &Block) -> State {
        let switch = |at: usize| (block[at] < 2).then(|| u16::from(block[at]));
        let mut dials = BTreeMap::new();
        let mut add = |dial, value: Option<u16>| {
            if let Some(value) = value {
                dials.insert(dial, value);
            }
        };
        add(Dial::AngleSnap, switch(SNAP));
        add(Dial::MotionSync, switch(SYNC));
        if self.ripple {
            add(Dial::Ripple, switch(RIPPLE));
        }
        if !self.in_glass(block) {
            let rate = RATES
                .into_iter()
                .find(|rate| 8000 / rate == u16::from(block[DIVIDER]));
            add(Dial::Rate, rate);
            let lift = self.lifts.iter().find(|one| one.1 == block[LIFT]);
            add(Dial::LiftOff, lift.map(|one| one.0));
        }
        State {
            name: format!("Endgame Gear {}", self.name),
            on_cable: true,
            profile: 1,
            dials,
            stages: Self::stages(block),
            choices: [
                (Dial::Rate, RATES.to_vec()),
                (Dial::LiftOff, self.lifts.iter().map(|one| one.0).collect()),
            ]
            .into(),
            dpi: (self.dpi.0, self.dpi.1),
            dpi_step: self.dpi.2,
            most_stages: STAGES,
            ..Default::default()
        }
    }

    /// The report that makes this change to the block just read. `None` for
    /// what this mouse doesn't have.
    pub fn tell(&self, change: &Change, block: &Block) -> Option<Block> {
        if !self.fits(block) {
            return None;
        }
        let mut new = *block;
        new[..2].copy_from_slice(&[CONFIG, STORE]);
        match change {
            Change::Colors(_) => return None,
            Change::Stages(stages) => {
                let was = Self::stages(block);
                let good = stages.iter().enumerate().all(|(at, &[x, y])| {
                    // A step that stays as it was may hold what it likes.
                    was.get(at) == Some(&[x, y]) || self.dpi_fits(x) && self.dpi_fits(y)
                });
                if !(1..=STAGES).contains(&stages.len()) || !good {
                    return None;
                }
                for (step, &[x, y]) in stages.iter().enumerate() {
                    let at = STEPS + step * 5;
                    if was.get(step) == Some(&[x, y]) {
                        continue;
                    }
                    new[at] = u8::from(x != y);
                    new[at + 1..at + 3].copy_from_slice(&x.to_le_bytes());
                    new[at + 3..at + 5].copy_from_slice(&y.to_le_bytes());
                }
                new[COUNT] = stages.len() as u8;
            }
            Change::Dial(dial, value) => {
                let value = *value;
                let state = self.state(block);
                // Only what could be read is written.
                state.dials.get(dial)?;
                let switch = || (value < 2).then_some(value as u8);
                match dial {
                    Dial::AngleSnap => new[SNAP] = switch()?,
                    Dial::Ripple => new[RIPPLE] = switch()?,
                    Dial::MotionSync => {
                        let fast = block[DIVIDER] == 1;
                        if value == 1 && fast && !self.fast_sync {
                            return None;
                        }
                        new[SYNC] = switch()?;
                    }
                    Dial::Rate => {
                        let slow = self.fast_sync || block[SYNC] == 0;
                        if !RATES.contains(&value) || value == 8000 && !slow {
                            return None;
                        }
                        new[DIVIDER] = (8000 / value) as u8;
                    }
                    Dial::LiftOff => new[LIFT] = self.lifts.iter().find(|one| one.0 == value)?.1,
                    _ => return None,
                }
            }
        }
        Some(new)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn memory() -> Block {
        let mut block = report(CONFIG, DONE);
        block[DIVIDER] = 8;
        block[COUNT] = 4;
        for step in 0..STAGES {
            let dpi = (400 * (step as u16 + 1)).to_le_bytes();
            let at = STEPS + step * 5;
            block[at + 1..at + 3].copy_from_slice(&dpi);
            block[at + 3..at + 5].copy_from_slice(&dpi);
        }
        // The EL1 says the lift-off with other bytes, but takes these too.
        block[LIFT] = 0;
        block[200] = 0x5a;
        block
    }

    /// The mouse keeps what it is sent, and says it is done when asked.
    fn take(block: &mut Block, sent: &Block) {
        assert_eq!(sent[..2], [CONFIG, STORE]);
        *block = *sent;
        block[1] = DONE;
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for model in MODELS {
            let mut block = memory();
            block[LIFT] = model.lifts[0].1;
            let start = model.state(&block);
            for &dial in start.dials.keys() {
                let all = match start.choices(dial) {
                    [] => vec![0, 1],
                    all => all.to_vec(),
                };
                // Down again after 8000, for the older ones' motion sync.
                for value in all.iter().rev().chain(&all).copied() {
                    let change = Change::Dial(dial, value);
                    let Some(sent) = model.tell(&change, &block) else {
                        assert!(!model.fast_sync, "{dial:?} {value}");
                        continue;
                    };
                    take(&mut block, &sent);
                    let state = model.state(&block);
                    assert_eq!(state.dials.get(&dial), Some(&value), "{dial:?}");
                }
            }
            for dpi in [model.dpi.0, model.dpi.1] {
                let stages = vec![[dpi, dpi], [800, 1600]];
                take(
                    &mut block,
                    &model
                        .tell(&Change::Stages(stages.clone()), &memory())
                        .unwrap(),
                );
                assert_eq!(model.state(&block).stages, stages);
            }
            assert_eq!(block[200], 0x5a, "the rest of the block stays");
        }
    }

    #[test]
    fn what_a_mouse_does_not_have_makes_no_report() {
        for model in MODELS {
            let block = memory();
            for change in [
                Change::Dial(Dial::Rate, 333),
                Change::Dial(Dial::Stage, 1),
                Change::Dial(Dial::LiftOff, 30),
                Change::Dial(Dial::AngleSnap, 2),
                Change::Dial(Dial::Debounce, 2),
                Change::Dial(Dial::Sleep, 60),
                Change::Stages(vec![]),
                Change::Stages(vec![[800, 800]; 5]),
                Change::Stages(vec![[50_000, 50_000]]),
                Change::Colors(vec![[0; 3]]),
            ] {
                assert_eq!(model.tell(&change, &block), None, "{change:?}");
            }
            assert_eq!(model.tell(&Change::Dial(Dial::Rate, 500), &blank()), None);
        }
        let mut glass = memory();
        glass[GLASS] = 1;
        let state = MODELS[3].state(&glass);
        assert!(!state.dials.contains_key(&Dial::Rate));
    }

    #[test]
    fn no_report_can_reset_the_mouse() {
        assert_eq!(load()[..2], [COMMAND, LOAD]);
        for model in MODELS {
            let block = memory();
            for dial in Dial::ALL {
                for value in 0..=100 {
                    if let Some(sent) = model.tell(&Change::Dial(dial, value), &block) {
                        assert_eq!(sent[..2], [CONFIG, STORE]);
                    }
                }
            }
        }
    }

    #[test]
    fn numbers_are_one_mouse_each() {
        let mut seen = BTreeSet::new();
        assert!(MODELS.iter().all(|model| seen.insert(model.product)));
        assert!(!FIRST.fits(&blank()));
        // The dongle and the 4K mice, which the older ones share numbers with.
        assert!(
            [0x1968, 0x1970, 0x1972, 0x1982]
                .iter()
                .all(|one| find(*one).is_none())
        );
    }
}
