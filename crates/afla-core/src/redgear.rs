//! Redgear's X13 Pro. Nobody has tried one with this app yet.
//!
//! Left out on purpose: the DPI, one of seven the mouse has by itself, which
//! can only be chosen and not written.

use crate::mouse::{Change, Dial, State};

/// All the settings in one report, its number first.
pub type Memory = [u8; 40];
pub const VENDOR: u16 = 0x1b80;
pub const PRODUCT: u16 = 0xb412;
pub const USAGE: (u16, u16) = (0xff00, 1);
pub const REPORT: u8 = 3;
pub const NAME: &str = "Redgear X13 Pro";

const DPI: usize = 1;
const DPI_STEPS: u8 = 7;
const RATE: usize = 2;
const RATES: [u16; 4] = [125, 250, 500, 1000];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("Redgear", "X13 Pro"))
}

/// `None`: these are not the settings this app knows.
pub fn state(memory: &Memory) -> Option<State> {
    let rate = *RATES.get(usize::from(memory[RATE]))?;
    (memory[0] == REPORT && memory[DPI] < DPI_STEPS).then(|| State {
        name: NAME.into(),
        on_cable: true,
        dials: [(Dial::Rate, rate)].into(),
        choices: [(Dial::Rate, RATES.to_vec())].into(),
        ..Default::default()
    })
}

/// The settings just read, with the change and nothing else.
pub fn tell(now: &Memory, change: &Change) -> Option<Memory> {
    state(now)?;
    let Change::Dial(Dial::Rate, hz) = change else {
        return None;
    };
    let mut after = *now;
    after[RATE] = RATES.iter().position(|one| one == hz)? as u8;
    Some(after)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Memory {
        let mut memory = std::array::from_fn(|at| at as u8 | 0x80);
        memory[..3].copy_from_slice(&[REPORT, 2, 3]);
        memory
    }

    #[test]
    fn only_the_rate_changes() {
        for hz in RATES {
            let change = Change::Dial(Dial::Rate, hz);
            let after = tell(&memory(), &change).unwrap();
            assert_eq!(change.before(&state(&after).unwrap()), Some(change));
            let changed = (0..40).filter(|at| after[*at] != memory()[*at]);
            assert!(changed.into_iter().all(|at| at == RATE));
        }
        assert_eq!(tell(&memory(), &Change::Dial(Dial::Rate, 2000)), None);
        assert_eq!(tell(&memory(), &Change::Dial(Dial::Stage, 1)), None);
    }

    #[test]
    fn settings_nobody_knows_are_left_alone() {
        for (at, byte) in [(0, 4), (DPI, 7), (RATE, 4)] {
            let mut odd = memory();
            odd[at] = byte;
            assert_eq!(state(&odd), None);
            assert_eq!(tell(&odd, &Change::Dial(Dial::Rate, 500)), None);
        }
    }
}
