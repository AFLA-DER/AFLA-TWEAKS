//! The mice on SinoWealth's chip that keep their settings in one block of 400
//! bytes, read and written whole: AULA SC380 Pro, LEOBOG GM3 and Royal Kludge
//! M30. Nobody has tried one with this app yet. The three share their numbers:
//! the mouse says which it is.
//!
//! Left out on purpose: the buttons and the macros, which cannot be read back,
//! and the lights.

use std::collections::BTreeMap;

use crate::mouse::{Answer, Battery, Change, Dial, NEVER, State};

pub const VENDOR: u16 = 0x258a;
pub const CABLE: u16 = 0x0136;
pub const RECEIVER: u16 = 0x0138;
/// The part of the mouse that takes these packets.
pub const USAGE: (u16, u16) = (0xff02, 2);
/// Every packet and every answer, the number of the report first.
pub const FRAME: usize = 520;
pub type Frame = [u8; FRAME];
pub const BLOCK: usize = 400;
pub type Block = [u8; BLOCK];

const REPORT: u8 = 9;
const WRITE_BLOCK: u8 = 0x04;
const SIGNATURE: u8 = 0x05;
const LINK: u8 = 0x07;
const BATTERY: u8 = 0x09;
const READ_BLOCK: u8 = 0x44;

const RATES: [u16; 4] = [125, 250, 500, 1000];
const DEBOUNCES: [u16; 6] = [2, 4, 6, 8, 10, 12];
/// The longest the GM3 can be told to wait, in minutes.
const MINUTES: u16 = 20;
const STAGES: usize = 6;
/// Where the DPI are, across and then up.
const ACROSS: usize = 7;
const UP: usize = 27;
const SLEEP: usize = 0x4a;

/// A mouse this app knows.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    pub maker: &'static str,
    pub name: &'static str,
    /// The last byte of its signature.
    signature: u8,
    cable: bool,
    most: u16,
    /// Each step is one value, not one across and one up.
    one_way: bool,
    /// It has debounce and sleep.
    timers: bool,
    pub battery: bool,
}

pub const MODELS: [Model; 3] = [
    Model {
        maker: "AULA",
        name: "SC380 Pro",
        signature: 0x2e,
        cable: false,
        most: 12_000,
        one_way: false,
        timers: false,
        battery: true,
    },
    Model {
        maker: "LEOBOG",
        name: "GM3",
        signature: 0x22,
        cable: true,
        most: 24_000,
        one_way: true,
        timers: true,
        battery: true,
    },
    Model {
        maker: "Royal Kludge",
        name: "M30",
        signature: 0x26,
        cable: true,
        most: 24_000,
        one_way: true,
        timers: false,
        battery: false,
    },
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| (model.maker, model.name))
}

/// A mouse and how it is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub model: &'static Model,
    pub on_cable: bool,
}

fn packet(command: u8, argument: u8, data: &[u8]) -> Frame {
    let mut frame = [0; FRAME];
    frame[0] = REPORT;
    frame[2..5].copy_from_slice(&[command, argument, 1]);
    frame[6..8].copy_from_slice(&(data.len() as u16).to_le_bytes());
    frame[8..8 + data.len()].copy_from_slice(data);
    frame[1] = sum(&frame[2..]);
    frame
}

fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, byte| sum.wrapping_add(*byte))
}

/// Which mouse is there: a plain read, to send before anything else.
pub fn ask_signature() -> Frame {
    packet(SIGNATURE, 1, &[0; 6])
}

/// Whether the mouse behind the receiver is awake.
pub fn ask_link() -> Frame {
    packet(LINK, 0, &[0])
}

pub fn ask_battery() -> Frame {
    packet(BATTERY, 1, &[0])
}

pub fn ask_block() -> Frame {
    packet(READ_BLOCK, 0, &[0; BLOCK])
}

pub fn write_block(block: &Block) -> Frame {
    packet(WRITE_BLOCK, 0, block)
}

/// An answer repeats the head of its question.
pub fn answer(asked: &Frame, heard: &Frame) -> Answer {
    if heard[0] == REPORT && heard[2..8] == asked[2..8] {
        Answer::Yes
    } else {
        Answer::Other
    }
}

pub fn told_link(reply: &Frame) -> bool {
    reply[8] == 1
}

pub fn told_battery(reply: &Frame) -> Option<Battery> {
    let percent = reply[8];
    (percent <= 100).then_some(Battery {
        percent,
        charging: false,
    })
}

/// The mouse of this product that gave this signature, if the app knows it.
pub fn told_signature(product: u16, reply: &Frame) -> Option<Mouse> {
    if ![CABLE, RECEIVER].contains(&product) || reply[8..13] != [4, 0, 0, 0, 0] {
        return None;
    }
    let model = MODELS.iter().find(|model| model.signature == reply[13])?;
    let on_cable = product == CABLE;
    (model.cable || !on_cable).then_some(Mouse { model, on_cable })
}

fn dpi_at(block: &Block, at: usize) -> u32 {
    (u32::from(u16::from_le_bytes([block[at], block[at + 1]])) + 1) * 100
}

impl Mouse {
    /// The block inside an answer. `None` when it isn't one: the mice add it
    /// up right only through the receiver, and the GM3 isn't said to.
    pub fn told_block(&self, reply: &Frame) -> Option<Block> {
        let summed = !self.on_cable && !self.model.timers;
        if summed && reply[1] != sum(&reply[2..8 + BLOCK]) {
            return None;
        }
        let block: Block = *reply[8..].first_chunk()?;
        // The lowest DPI and the sensor, which every block starts with.
        (block[0] == 0x64 && block[1] & 0x1f == 0x18).then_some(block)
    }

    fn most_dpi(&self) -> u32 {
        u32::from(self.model.most)
    }

    /// The steps that are on.
    fn stages(&self, block: &Block) -> Option<Vec<[u16; 2]>> {
        let count = usize::from(block[3] & 0x0f);
        if !(1..=STAGES).contains(&count) {
            return None;
        }
        (0..count)
            .map(|at| {
                let [across, up] = [ACROSS, UP].map(|table| dpi_at(block, table + 2 * at));
                let fits = across <= self.most_dpi() && up <= self.most_dpi();
                // The mice with one value keep it twice.
                let agrees = !self.model.one_way || across == up;
                (fits && agrees).then_some([across as u16, up as u16])
            })
            .collect()
    }

    pub fn state(&self, block: &Block, battery: Option<Battery>) -> State {
        let mut dials = BTreeMap::new();
        let mut choices: BTreeMap<Dial, Vec<u16>> = [(Dial::Rate, RATES.to_vec())].into();
        if let Some(hz) = usize::from(block[2] & 0x0f)
            .checked_sub(1)
            .and_then(|at| RATES.get(at))
        {
            dials.insert(Dial::Rate, *hz);
        }
        let stages = self.stages(block).unwrap_or_default();
        let active = u16::from(block[3] >> 4);
        if (1..=stages.len()).contains(&active.into()) {
            dials.insert(Dial::Stage, active);
        }
        if self.model.timers {
            if let Some(ms) = usize::from(block[5])
                .checked_sub(1)
                .and_then(|at| DEBOUNCES.get(at))
            {
                dials.insert(Dial::Debounce, *ms);
            }
            match u16::from(block[SLEEP]) {
                0 => _ = dials.insert(Dial::Sleep, NEVER),
                minutes @ 1..=MINUTES => _ = dials.insert(Dial::Sleep, minutes * 60),
                _ => {}
            }
            choices.insert(Dial::Debounce, DEBOUNCES.to_vec());
            let waits = (1..=MINUTES).map(|minutes| minutes * 60);
            choices.insert(Dial::Sleep, waits.chain([NEVER]).collect());
        }
        State {
            name: format!("{} {}", self.model.maker, self.model.name),
            on_cable: self.on_cable,
            battery,
            profile: 1,
            dials,
            choices,
            dpi: (100, self.model.most),
            dpi_step: 100,
            most_stages: stages.len(),
            same_stages: true,
            stages,
            ..Default::default()
        }
    }

    /// The block with one thing changed and all the rest as it was.
    pub fn tell(&self, change: &Change, block: &Block) -> Option<Block> {
        let mut new = *block;
        match change {
            Change::Dial(Dial::Rate, value) => {
                let at = RATES.iter().position(|hz| hz == value)?;
                new[2] = (new[2] & 0xf0) | (at as u8 + 1);
            }
            Change::Dial(Dial::Stage, value) => {
                let count = self.stages(block)?.len();
                if !(1..=count).contains(&usize::from(*value)) {
                    return None;
                }
                new[3] = ((*value as u8) << 4) | (new[3] & 0x0f);
            }
            Change::Stages(stages) => {
                let now = self.stages(block)?;
                if stages.len() != now.len() {
                    return None;
                }
                for (at, (stage, old)) in stages.iter().zip(&now).enumerate() {
                    if stage == old {
                        continue;
                    }
                    if self.model.one_way && stage[0] != stage[1] {
                        return None;
                    }
                    for (table, dpi) in [ACROSS, UP].into_iter().zip(stage) {
                        if !(100..=self.model.most).contains(dpi) || !dpi.is_multiple_of(100) {
                            return None;
                        }
                        let code = (dpi / 100 - 1).to_le_bytes();
                        new[table + 2 * at..][..2].copy_from_slice(&code);
                    }
                }
            }
            Change::Dial(Dial::Debounce, value) if self.model.timers => {
                new[5] = DEBOUNCES.iter().position(|ms| ms == value)? as u8 + 1;
            }
            Change::Dial(Dial::Sleep, value) if self.model.timers => {
                new[SLEEP] = match *value {
                    NEVER => 0,
                    seconds
                        if seconds.is_multiple_of(60)
                            && (1..=MINUTES).contains(&(seconds / 60)) =>
                    {
                        (seconds / 60) as u8
                    }
                    _ => return None,
                };
            }
            _ => return None,
        }
        Some(new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mice() -> Vec<Mouse> {
        MODELS
            .iter()
            .flat_map(|model| {
                let cable = model.cable.then_some(true);
                cable
                    .into_iter()
                    .chain([false])
                    .map(move |on_cable| Mouse { model, on_cable })
            })
            .collect()
    }

    fn block() -> Block {
        let mut block = [0xa5; BLOCK];
        block[..6].copy_from_slice(&[0x64, 0x18, 4, 0x26, 0, 1]);
        for table in [ACROSS, UP] {
            for at in 0..STAGES {
                block[table + 2 * at..][..2].copy_from_slice(&[7, 0]);
            }
        }
        block[SLEEP] = 3;
        block
    }

    /// The answer a mouse with this block gives.
    fn reply(mouse: &Mouse, block: &Block) -> Frame {
        let asked = ask_block();
        let mut reply = asked;
        reply[8..8 + BLOCK].copy_from_slice(block);
        reply[1] = sum(&reply[2..8 + BLOCK]);
        assert_eq!(answer(&asked, &reply), Answer::Yes);
        assert_eq!(mouse.told_block(&reply), Some(*block));
        reply
    }

    fn tell(mouse: &Mouse, block: &mut Block, change: &Change) -> Option<()> {
        let written = write_block(&mouse.tell(change, block)?);
        safe(&written);
        *block = *written[8..].first_chunk().unwrap();
        reply(mouse, block);
        Some(())
    }

    /// Only reads and the write of the block.
    fn safe(frame: &Frame) {
        assert_eq!((frame[0], frame[4]), (REPORT, 1));
        assert!(matches!(
            (frame[2], frame[3]),
            (WRITE_BLOCK | READ_BLOCK | LINK, 0) | (SIGNATURE | BATTERY, 1)
        ));
        assert_eq!(frame[1], sum(&frame[2..]));
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for asked in [ask_signature(), ask_link(), ask_battery(), ask_block()] {
            safe(&asked);
        }
        for mouse in mice() {
            let mut kept = block();
            let state = mouse.state(&kept, None);
            for dial in [Dial::Rate, Dial::Debounce, Dial::Sleep] {
                for value in state.choices.get(&dial).into_iter().flatten() {
                    tell(&mouse, &mut kept, &Change::Dial(dial, *value)).unwrap();
                    assert_eq!(mouse.state(&kept, None).dials[&dial], *value);
                }
            }
            for stage in 1..=6 {
                tell(&mouse, &mut kept, &Change::Dial(Dial::Stage, stage)).unwrap();
                assert_eq!(mouse.state(&kept, None).dials[&Dial::Stage], stage);
            }
            for dpi in (100..=mouse.model.most).step_by(100) {
                let mut stages = mouse.state(&kept, None).stages;
                stages[5] = [dpi, if mouse.model.one_way { dpi } else { 100 }];
                tell(&mouse, &mut kept, &Change::Stages(stages.clone())).unwrap();
                assert_eq!(mouse.state(&kept, None).stages, stages);
            }
            // Everything else is as it was.
            assert_eq!(kept[SLEEP + 1..], block()[SLEEP + 1..]);
        }
    }

    #[test]
    fn what_a_mouse_cannot_have_makes_no_packet() {
        for mouse in mice() {
            let kept = block();
            let stages = mouse.state(&kept, None).stages;
            let mut wrong = stages.clone();
            wrong[0] = [mouse.model.most + 100; 2];
            let mut between = stages.clone();
            between[0] = [850; 2];
            for change in [
                Change::Dial(Dial::Rate, 2000),
                Change::Dial(Dial::Stage, 7),
                Change::Dial(Dial::Debounce, 3),
                Change::Dial(Dial::Sleep, 21 * 60),
                Change::Dial(Dial::LiftOff, 10),
                Change::Stages(wrong),
                Change::Stages(between),
                Change::Stages(stages[..3].to_vec()),
            ] {
                assert_eq!(mouse.tell(&change, &kept), None, "{change:?}");
            }
        }
    }

    #[test]
    fn an_unknown_or_broken_answer_is_refused() {
        let mut said = ask_signature();
        said[8..14].copy_from_slice(&[4, 0, 0, 0, 0, 0x2e]);
        assert_eq!(
            told_signature(RECEIVER, &said).unwrap().model.name,
            "SC380 Pro"
        );
        // Only through its receiver.
        assert_eq!(told_signature(CABLE, &said), None);
        said[13] = 0x99;
        assert_eq!(told_signature(RECEIVER, &said), None);
        assert_eq!(told_signature(RECEIVER, &ask_signature()), None);
        let mouse = mice()[0];
        let mut broken = reply(&mouse, &block());
        broken[20] ^= 1;
        assert_eq!(mouse.told_block(&broken), None);
        assert_eq!(mouse.told_block(&ask_block()), None);
        assert_eq!(answer(&ask_block(), &ask_battery()), Answer::Other);
    }

    #[test]
    fn no_number_is_another_familys() {
        for product in [CABLE, RECEIVER] {
            assert!(crate::xvi::find(VENDOR, product).is_none());
            assert!(crate::compx::find(VENDOR, product).is_none());
            assert!(crate::redragon::find(VENDOR, product).is_none());
        }
    }
}
