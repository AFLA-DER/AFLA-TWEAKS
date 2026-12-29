//! Rapoo's MT760 on its receiver. Nobody has tried one with this app yet.
//!
//! Left out on purpose: the same mouse on its cable, where its writes
//! are not known, the number of DPI steps, which the mouse's button can undo, and the
//! other Rapoo mice.

use crate::mouse::{Battery, Change, Dial, State};

/// What goes out, the number of the report first.
pub type Packet = [u8; 32];
pub const VENDOR: u16 = 0x24ae;
pub const PRODUCT: u16 = 0x1870;
pub const USAGE: (u16, u16) = (0xff00, 0x0e);
pub const NAME: &str = "Rapoo MT760";
pub const REPORT: u8 = 0xba;
const RECEIVER: u8 = 0xa5;
const READ: u8 = 0xa4;
const WRITE: u8 = 0xa5;
const BATTERY: u8 = 0xaa;
const DONE: u8 = 1;

/// Where the rates are. Its block runs into the next one.
pub const RATE_AT: u32 = 0x630;
/// Where the seven DPI steps, their number and the one in use are.
pub const DPI_AT: u32 = 0x638;
const STAGE_AT: u32 = 0x648;
pub const BLOCK: usize = 24;
/// Both blocks hold these bytes, from `DPI_AT` on.
const SHARED: usize = 16;

const DPI: (u16, u16, u16) = (50, 4000, 50);
const LEVELS: usize = 7;
/// Each rate and the byte that says it.
const RATES: [(u16, u8); 4] = [(125, 8), (250, 4), (500, 2), (1000, 1)];

/// The two blocks the settings are in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Blocks {
    pub rate: [u8; BLOCK],
    pub dpi: [u8; BLOCK],
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("Rapoo", "MT760"))
}

fn packet(command: u8, address: u32, length: usize, data: &[u8]) -> Packet {
    let mut packet = [0; 32];
    packet[..4].copy_from_slice(&[REPORT, RECEIVER, command, length as u8]);
    packet[4..8].copy_from_slice(&address.to_le_bytes());
    for (to, byte) in packet[8..].iter_mut().zip(data) {
        *to = *byte;
    }
    packet
}

pub fn ask_block(address: u32) -> Packet {
    packet(READ, address, BLOCK, &[])
}

pub fn ask_battery() -> Packet {
    packet(BATTERY, 0, 0, &[])
}

/// The answer without the report's number, which Windows may or may not keep.
fn data(heard: &[u8]) -> &[u8] {
    heard.strip_prefix(&[REPORT]).unwrap_or(heard)
}

pub fn block(heard: &[u8]) -> Option<[u8; BLOCK]> {
    let data = data(heard);
    (*data.first()? == DONE).then_some(())?;
    data.get(4..)?.first_chunk().copied()
}

pub fn taken(heard: &[u8]) -> bool {
    data(heard).first() == Some(&DONE)
}

pub fn battery(heard: &[u8]) -> Option<Battery> {
    let [DONE, 1 | 2, percent, ref rest @ ..] = *data(heard) else {
        return None;
    };
    (percent <= 100 && rest.iter().all(|byte| *byte == 0)).then_some(Battery {
        percent,
        charging: false,
    })
}

/// The number of steps in use and the one the mouse is on, from 0.
fn steps(blocks: &Blocks) -> Option<(usize, usize)> {
    // Answers don't name their block: the shared bytes show a late one.
    if blocks.rate[BLOCK - SHARED..] != blocks.dpi[..SHARED] {
        return None;
    }
    let count = usize::from(blocks.dpi[14]) + 1;
    let active = usize::from(blocks.dpi[16]);
    (count <= LEVELS && active < count).then_some((count, active))
}

fn level(blocks: &Blocks, at: usize) -> u16 {
    u16::from_le_bytes([blocks.dpi[at * 2], blocks.dpi[at * 2 + 1]])
}

/// `None` when the blocks make no sense.
pub fn state(blocks: &Blocks, battery: Option<Battery>) -> Option<State> {
    let (count, active) = steps(blocks)?;
    let top = DPI.1 / DPI.2;
    if !(0..count).all(|at| (1..=top).contains(&level(blocks, at))) {
        return None;
    }
    let mut state = State {
        name: NAME.into(),
        battery,
        stages: (0..count)
            .map(|at| [level(blocks, at) * DPI.2; 2])
            .collect(),
        dials: [(Dial::Stage, active as u16 + 1)].into(),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        most_stages: count,
        same_stages: true,
        ..Default::default()
    };
    if let Some((hz, _)) = RATES.iter().find(|(_, byte)| *byte == blocks.rate[1]) {
        state.dials.insert(Dial::Rate, *hz);
        let all = RATES.iter().map(|(hz, _)| *hz).collect();
        state.choices.insert(Dial::Rate, all);
    }
    Some(state)
}

/// The packet that makes the change and what the blocks must say after it.
pub fn tell(change: &Change, mut blocks: Blocks) -> Option<(Packet, Blocks)> {
    // Only what the mouse says can be told to it.
    let now = state(&blocks, None)?;
    change.before(&now)?;
    let (count, _) = steps(&blocks)?;
    let told = match change {
        Change::Dial(Dial::Rate, hz) => {
            blocks.rate[1] = RATES.iter().find(|(one, _)| one == hz)?.1;
            packet(WRITE, RATE_AT, 4, &blocks.rate[..4])
        }
        Change::Dial(Dial::Stage, step) if (1..=count as u16).contains(step) => {
            blocks.dpi[16] = (*step - 1) as u8;
            packet(WRITE, STAGE_AT, 4, &blocks.dpi[16..20])
        }
        Change::Stages(stages) => {
            let fits = |&[x, y]: &[u16; 2]| {
                x == y && (DPI.0..=DPI.1).contains(&x) && x.is_multiple_of(DPI.2)
            };
            if stages.len() != count || !stages.iter().all(fits) {
                return None;
            }
            for (at, [dpi, _]) in stages.iter().enumerate() {
                let value = (dpi / DPI.2).to_le_bytes();
                blocks.dpi[at * 2..at * 2 + 2].copy_from_slice(&value);
            }
            blocks.rate[BLOCK - SHARED..].copy_from_slice(&blocks.dpi[..SHARED]);
            packet(WRITE, DPI_AT, SHARED, &blocks.dpi[..SHARED])
        }
        _ => return None,
    };
    Some((told, blocks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// Three steps, 400, 800 and 1600, on the second, 1000 Hz.
    fn memory() -> [u8; 32] {
        let mut memory = [0; 32];
        memory[..4].copy_from_slice(&[1, 1, 0xff, 0xff]);
        memory[8..14].copy_from_slice(&[8, 0, 16, 0, 32, 0]);
        memory[22] = 2;
        memory[24..28].copy_from_slice(&[1, 0, 2, 3]);
        memory
    }

    fn blocks(memory: &[u8; 32]) -> Blocks {
        Blocks {
            rate: memory[..BLOCK].try_into().unwrap(),
            dpi: memory[8..].try_into().unwrap(),
        }
    }

    fn write(memory: &mut [u8; 32], told: &Packet) {
        assert_eq!(told[..3], [REPORT, RECEIVER, WRITE]);
        let at = u32::from_le_bytes(told[4..8].try_into().unwrap()) - RATE_AT;
        let length = usize::from(told[3]);
        memory[at as usize..][..length].copy_from_slice(&told[8..8 + length]);
    }

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        let before = blocks(&memory());
        let now = state(&before, None).unwrap();
        assert_eq!(now.stages, vec![[400; 2], [800; 2], [1600; 2]]);
        assert_eq!(now.stage(), Some(1));
        let mut wanted: Vec<Change> = RATES.map(|(hz, _)| Change::Dial(Dial::Rate, hz)).to_vec();
        wanted.extend((1..=3).map(|step| Change::Dial(Dial::Stage, step)));
        wanted.push(Change::Stages(vec![[50; 2]; 3]));
        wanted.push(Change::Stages(vec![[4000; 2]; 3]));
        for change in wanted {
            let (told, expected) = tell(&change, before).unwrap();
            let mut then = memory();
            write(&mut then, &told);
            assert_eq!(blocks(&then), expected);
            let then = state(&expected, None).unwrap();
            assert_eq!(change.before(&then), Some(change));
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let before = blocks(&memory());
        let values = (0..=700).chain([1000, 2000, 4000, 8000, NEVER]);
        for change in values.flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value))) {
            if let Some((told, _)) = tell(&change, before) {
                let at = u32::from_le_bytes(told[4..8].try_into().unwrap());
                assert_eq!(told[2], WRITE);
                assert!(matches!(
                    (at, told[3]),
                    (RATE_AT | STAGE_AT, 4) | (DPI_AT, 16)
                ));
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        let before = blocks(&memory());
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 4),
            Change::Dial(Dial::Debounce, 1),
            Change::Stages(vec![[4050; 2]; 3]),
            Change::Stages(vec![[825; 2]; 3]),
            Change::Stages(vec![[800; 2]; 4]),
        ] {
            assert_eq!(tell(&change, before), None, "{change:?}");
        }
    }

    #[test]
    fn answers_are_checked() {
        let mut heard = [0; 32];
        heard[..3].copy_from_slice(&[DONE, 1, 59]);
        assert_eq!(battery(&heard).unwrap().percent, 59);
        heard[5] = 7;
        assert_eq!(battery(&heard), None);
        assert!(block(&heard).is_some());
        assert_eq!(block(&heard[..20]), None);
        heard[0] = 2;
        assert_eq!(block(&heard), None);
        assert!(!taken(&heard));
        // A late answer: the shared bytes are not the same.
        let mut late = blocks(&memory());
        late.rate = late.dpi;
        assert_eq!(state(&late, None), None);
    }
}
