//! Cooler Master's MM712, on its cable or on its receiver. Nobody has tried one
//! with this app yet.
//!
//! Left out on purpose: the lift-off, whose millimeters are not known.

use crate::mouse::{Battery, Change, Dial, NEVER, State};

pub const VENDOR: u16 = 0x2516;
pub const USAGE: (u16, u16) = (0xff0a, 1);
pub const NAME: &str = "Cooler Master MM712";

const PROFILE: u8 = 0x44;
const STATUS: u8 = 0x46;
const PERFORMANCE: u8 = 0x4a;
const COMMIT: u8 = 0x54;
const DEBOUNCE: u8 = 0x5c;
const SINGLE: u8 = 0x81;
const READ: u8 = 1;
const WRITE: u8 = 2;

/// The block of performance and the places in it.
pub const BLOCK: usize = 76;
pub type Block = [u8; BLOCK];
const FLAGS: usize = 0;
const ACTIVE: usize = 1;
const RATE: usize = 7;
const SLEEP: usize = 12;
const ON: usize = 15;
const STAGES: usize = 16;

const LEVELS: usize = 7;
const PROFILES: u8 = 5;
const DPI: (u16, u16, u16) = (100, 38_000, 50);
/// Each rate at the place of its code, from 1.
const RATES: [u16; 4] = [125, 250, 500, 1000];
const DEBOUNCES: [u16; 6] = [1, 2, 3, 4, 5, 6];
const SLEEPS: [u16; 7] = [60, 120, 180, 300, 600, 900, NEVER];
/// What the maker's program writes for never.
const SLEEP_NEVER: u16 = 0x5c10;

/// A way the mouse is connected.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    pub product: u16,
    pub on_cable: bool,
    /// How long its reports are, their number included.
    pub length: usize,
}

const MODELS: [Model; 2] = [
    Model {
        product: 0x0169,
        on_cable: true,
        length: 65,
    },
    Model {
        product: 0x01b7,
        on_cable: false,
        length: 33,
    },
];

pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    (MODELS.iter()).find(|model| vendor == VENDOR && model.product == product)
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("Cooler Master", "MM712"))
}

impl Model {
    /// The bytes of a block that one report carries.
    fn page(&self) -> usize {
        if self.length == 33 { 19 } else { 61 }
    }

    fn packet(&self, bytes: &[u8]) -> Vec<u8> {
        let mut packet = vec![0; self.length];
        for (to, byte) in packet[1..].iter_mut().zip(bytes) {
            *to = *byte;
        }
        packet
    }

    pub fn ask_status(&self) -> Vec<u8> {
        self.packet(&[STATUS, SINGLE, 0])
    }

    pub fn ask_profile(&self) -> Vec<u8> {
        self.packet(&[PROFILE, SINGLE, WRITE])
    }

    pub fn ask_debounce(&self) -> Vec<u8> {
        self.packet(&[DEBOUNCE, SINGLE, READ])
    }

    pub fn ask_page(&self, page: u8) -> Vec<u8> {
        self.packet(&[PERFORMANCE, SINGLE, READ, page])
    }

    /// How many answers make the block.
    pub fn pages(&self) -> u8 {
        BLOCK.div_ceil(self.page()) as u8
    }

    /// The block from the answers to `ask_page`, in their order.
    pub fn block(&self, pages: &[Vec<u8>]) -> Option<Block> {
        let bytes: Vec<u8> = (pages.iter())
            .filter_map(|page| page.get(3..3 + self.page()))
            .flatten()
            .copied()
            .collect();
        bytes.first_chunk().copied()
    }

    /// The reports that write the whole block.
    fn write(&self, block: &Block) -> Vec<Vec<u8>> {
        let pages = self.pages();
        (block.chunks(self.page()).enumerate())
            .map(|(page, chunk)| {
                let head = if page == 0 { 0x80 | pages } else { page as u8 };
                let mut bytes = vec![PERFORMANCE, head, WRITE];
                bytes.extend_from_slice(chunk);
                self.packet(&bytes)
            })
            .collect()
    }

    /// The answer to `asked`, without the number of the report: its first byte
    /// is one more than the question's.
    pub fn answer(&self, asked: &[u8], heard: &[u8]) -> Option<Vec<u8>> {
        if heard.len() != self.length || asked.len() != self.length {
            return None;
        }
        let (asked, heard) = (&asked[1..], &heard[1..]);
        if heard[0] != asked[0] + 1 {
            return None;
        }
        let ours = match asked[..3] {
            [STATUS, ..] => heard[1] == SINGLE,
            [PERFORMANCE, SINGLE, READ] if asked[3] == 0 => heard[2] == READ && heard[1] > 0x80,
            [PERFORMANCE, SINGLE, READ] => heard[1..3] == [asked[3], READ],
            _ => heard[1..3] == asked[1..3],
        };
        ours.then(|| heard.to_vec())
    }
}

pub fn profile(heard: &[u8]) -> Option<u8> {
    heard.get(3).copied().filter(|profile| *profile < PROFILES)
}

pub fn debounce(heard: &[u8]) -> Option<u8> {
    heard.get(3).copied()
}

pub fn battery(status: &[u8]) -> Option<Battery> {
    let [percent, charging] = *status.get(10..)?.first_chunk()?;
    (percent <= 100).then_some(Battery {
        percent,
        charging: charging == 1,
    })
}

/// The levels the mouse goes through; the one in use always counts.
fn levels(block: &Block) -> Vec<usize> {
    (0..LEVELS)
        .filter(|one| block[ON] >> one & 1 == 1 || *one == usize::from(block[ACTIVE]))
        .collect()
}

fn dpi_of(block: &Block, at: usize) -> u16 {
    u16::from_le_bytes([block[at], block[at + 1]])
}

fn is_dpi(dpi: u16) -> bool {
    (DPI.0..=DPI.1).contains(&dpi) && dpi.is_multiple_of(DPI.2)
}

/// `None` when the block makes no sense.
pub fn state(
    model: &Model,
    profile: u8,
    block: &Block,
    debounce: u8,
    battery: Option<Battery>,
) -> Option<State> {
    let rate = *RATES.get(usize::from(block[RATE]).checked_sub(1)?)?;
    let active = usize::from(block[ACTIVE]);
    let on = levels(block);
    if active >= LEVELS {
        return None;
    }
    let mut state = State {
        name: NAME.into(),
        on_cable: model.on_cable,
        battery,
        profile,
        // The maker's program can leave 0 up.
        stages: (on.iter())
            .map(|level| {
                let at = STAGES + 4 * level;
                [dpi_of(block, at), dpi_of(block, at + 2)]
            })
            .collect(),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        most_stages: on.len(),
        same_stages: true,
        ..Default::default()
    };
    let at = on.iter().position(|level| *level == active)?;
    state.dials.insert(Dial::Stage, at as u16 + 1);
    state.dials.insert(Dial::Rate, rate);
    state.choices.insert(Dial::Rate, RATES.to_vec());
    state
        .dials
        .insert(Dial::AngleSnap, u16::from(block[FLAGS] & 1));
    let debounce = u16::from(debounce);
    if DEBOUNCES.contains(&debounce) {
        state.dials.insert(Dial::Debounce, debounce);
        state.choices.insert(Dial::Debounce, DEBOUNCES.to_vec());
    }
    let sleep = match dpi_of(block, SLEEP) {
        SLEEP_NEVER => NEVER,
        seconds => seconds,
    };
    if SLEEPS.contains(&sleep) {
        state.dials.insert(Dial::Sleep, sleep);
        state.choices.insert(Dial::Sleep, SLEEPS.to_vec());
    }
    Some(state)
}

/// The packets that make the change, from what the mouse says now. The last
/// one has it saved: without it, it is forgotten when the mouse goes off.
pub fn tell(model: &Model, change: &Change, now: &State, block: &Block) -> Option<Vec<Vec<u8>>> {
    // Only what the mouse says can be told to it.
    change.before(now)?;
    let mut block = *block;
    let on = levels(&block);
    let save = model.packet(&[COMMIT, SINGLE, READ]);
    match change {
        Change::Dial(Dial::Debounce, ms) => {
            let ms = DEBOUNCES.contains(ms).then_some(*ms as u8)?;
            let told = model.packet(&[DEBOUNCE, SINGLE, WRITE, ms]);
            return Some(vec![told, save]);
        }
        Change::Dial(Dial::Rate, hz) => {
            block[RATE] = RATES.iter().position(|one| one == hz)? as u8 + 1;
        }
        Change::Dial(Dial::Stage, step) => {
            block[ACTIVE] = *on.get(usize::from(*step).checked_sub(1)?)? as u8;
            // The level that was in use stays among those gone through.
            for level in &on {
                block[ON] |= 1 << level;
            }
        }
        Change::Dial(Dial::AngleSnap, on @ (0 | 1)) => {
            block[FLAGS] = block[FLAGS] & !1 | *on as u8;
        }
        Change::Dial(Dial::Sleep, seconds) => {
            let seconds = SLEEPS.contains(seconds).then_some(*seconds)?;
            let raw = if seconds == NEVER {
                SLEEP_NEVER
            } else {
                seconds
            };
            block[SLEEP..SLEEP + 2].copy_from_slice(&raw.to_le_bytes());
        }
        Change::Stages(stages) => {
            if stages.len() != on.len() {
                return None;
            }
            for ((level, stage), was) in on.iter().zip(stages).zip(&now.stages) {
                for (side, (dpi, was)) in stage.iter().zip(was).enumerate() {
                    if dpi == was {
                        continue;
                    }
                    if !is_dpi(*dpi) {
                        return None;
                    }
                    let at = STAGES + 4 * level + 2 * side;
                    block[at..at + 2].copy_from_slice(&dpi.to_le_bytes());
                }
            }
        }
        _ => return None,
    }
    let mut packets = model.write(&block);
    packets.push(save);
    Some(packets)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block with levels 2 and 4 on, 4 in use.
    fn memory() -> (Block, u8) {
        let mut block = [0; BLOCK];
        let head = [4, 3, 0xff, 1, 0, 0, 1, 4, 0, 6, 7, 15, 0x2c, 1, 0, 0x0a];
        block[..16].copy_from_slice(&head);
        for (level, dpi) in [400u16, 800, 1200, 1600, 3200, 8000, 19_000]
            .into_iter()
            .enumerate()
        {
            let [low, high] = dpi.to_le_bytes();
            block[16 + 4 * level..][..4].copy_from_slice(&[low, high, low, high]);
        }
        (block, 3)
    }

    fn now(model: &Model, (block, debounce): (Block, u8)) -> State {
        state(model, 0, &block, debounce, None).unwrap()
    }

    fn after(model: &Model, mut memory: (Block, u8), packets: &[Vec<u8>]) -> (Block, u8) {
        for packet in packets {
            assert_eq!(packet.len(), model.length);
            match packet[1..4] {
                [PERFORMANCE, head, WRITE] => {
                    let page = if head & 0x80 != 0 {
                        0
                    } else {
                        usize::from(head)
                    };
                    let at = page * model.page();
                    let len = model.page().min(BLOCK - at);
                    memory.0[at..at + len].copy_from_slice(&packet[4..4 + len]);
                }
                [DEBOUNCE, SINGLE, WRITE] => memory.1 = packet[4],
                [COMMIT, SINGLE, READ] => {}
                _ => panic!("{packet:x?}"),
            }
        }
        memory
    }

    #[test]
    fn a_known_block_is_read() {
        let state = now(&MODELS[0], memory());
        assert_eq!(state.stages, vec![[800; 2], [1600; 2]]);
        assert_eq!((state.stage(), state.dials[&Dial::Rate]), (Some(1), 1000));
        assert_eq!(state.dials[&Dial::Sleep], 300);
        assert_eq!((MODELS[0].pages(), MODELS[1].pages()), (2, 4));
    }

    #[test]
    fn every_mouse_says_back_what_it_was_told() {
        for model in &MODELS {
            let before = now(model, memory());
            let mut wanted: Vec<Change> = Vec::new();
            for dial in before.dials.keys() {
                let values = match before.choices(*dial) {
                    _ if *dial == Dial::Stage => vec![1, 2],
                    [] => vec![0, 1],
                    all => all.to_vec(),
                };
                wanted.extend(values.into_iter().map(|value| Change::Dial(*dial, value)));
            }
            wanted.push(Change::Stages(vec![[100; 2]; 2]));
            wanted.push(Change::Stages(vec![[38_000, 850]; 2]));
            for change in wanted {
                let told = tell(model, &change, &before, &memory().0).unwrap();
                assert_eq!(told.last().unwrap()[1], COMMIT);
                let then = now(model, after(model, memory(), &told));
                assert_eq!(change.before(&then), Some(change));
            }
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let before = now(&MODELS[1], memory());
        let values = (0..=900).chain([1000, 2000, 4000, 8000, NEVER]);
        for change in values.flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value))) {
            let told = tell(&MODELS[1], &change, &before, &memory().0);
            for packet in told.into_iter().flatten() {
                assert!(matches!(packet[1], PERFORMANCE | DEBOUNCE | COMMIT));
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        let before = now(&MODELS[0], memory());
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 3),
            Change::Dial(Dial::Debounce, 7),
            Change::Dial(Dial::Sleep, 30),
            Change::Dial(Dial::LiftOff, 10),
            Change::Stages(vec![[800; 2]; 3]),
            Change::Stages(vec![[825; 2]; 2]),
        ] {
            let told = tell(&MODELS[0], &change, &before, &memory().0);
            assert_eq!(told, None, "{change:?}");
        }
    }

    #[test]
    fn answers_are_checked() {
        let model = &MODELS[1];
        let mut heard = model.packet(&[PERFORMANCE + 1, 0x84, READ]);
        assert!(model.answer(&model.ask_page(0), &heard).is_some());
        assert_eq!(model.answer(&model.ask_page(1), &heard), None);
        assert_eq!(model.answer(&model.ask_status(), &heard), None);
        assert_eq!(model.answer(&model.ask_page(0), &heard[..10]), None);
        heard[1] = STATUS + 1;
        assert_eq!(model.answer(&model.ask_page(0), &heard), None);
        assert_eq!(state(model, 0, &[0; BLOCK], 3, None), None);
        assert_eq!(model.block(&[heard]), None);
        assert_eq!(profile(&[0, 0, 0, 9]), None);
        assert_eq!(battery(&[0; 3]), None);
    }
}
