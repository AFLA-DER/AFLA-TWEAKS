//! The Redragon M690 PRO and M910-KS, on their cable or their receiver: one
//! block of settings read and written whole. Nobody has tried one with this app
//! yet.
//!
//! The maker's program writes the block of the buttons after the one of the
//! settings on the M690 PRO: this does the same, as it was read.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, State};

pub const VENDOR: u16 = 0x258a;
pub const CABLE: u16 = 0x002e;
pub const RECEIVER: u16 = 0x002f;
/// The part of the mouse that takes these packets.
pub const USAGE: (u16, u16) = (0xff00, 1);
/// A short command and its answer, the number of the report first.
pub const COMMAND: usize = 8;
/// A block, and the length of every packet sent.
pub const FRAME: usize = 520;
pub type Frame = [u8; FRAME];
pub const COMMAND_REPORT: u8 = 5;
pub const BLOCK_REPORT: u8 = 8;

const IDENTIFY: u8 = 0x01;
const LINK: u8 = 0x80;
const STATUS: u8 = 0x90;
/// The bytes of each block that mean something.
const SETTINGS: usize = 154;
const BUTTONS: usize = 88;

const RATES: [u16; 4] = [125, 250, 500, 1000];
const STAGES: usize = 5;
/// The DPI a step can have; the block holds the place in this list, from 1.
const DPI: [u16; 24] = [
    250, 500, 800, 1000, 1200, 1500, 1750, 2000, 2250, 2400, 2750, 3000, 3200, 3500, 3750, 4000,
    4500, 5000, 5500, 6000, 6500, 7000, 7500, 8000,
];

/// Which of the two it says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    M690Pro,
    M910Ks,
}

impl Model {
    pub fn name(self) -> &'static str {
        match self {
            Model::M690Pro => "M690 PRO",
            Model::M910Ks => "M910-KS",
        }
    }

    /// The M910-KS has two other values in the list.
    fn dpi(self) -> [u16; 24] {
        let mut all = DPI;
        if self == Model::M910Ks {
            (all[2], all[12]) = (750, 3250);
        }
        all
    }
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    [Model::M690Pro, Model::M910Ks]
        .into_iter()
        .map(|model| ("Redragon", model.name()))
}

pub fn is_known(vendor: u16, product: u16) -> bool {
    vendor == VENDOR && [CABLE, RECEIVER].contains(&product)
}

/// A command, as long as the longest packet.
fn command(number: u8) -> Frame {
    let mut frame = [0; FRAME];
    frame[..2].copy_from_slice(&[COMMAND_REPORT, number]);
    frame
}

pub fn ask_identity() -> Frame {
    command(IDENTIFY)
}

pub fn ask_link() -> Frame {
    command(LINK)
}

pub fn ask_status() -> Frame {
    command(STATUS)
}

pub fn told_identity(reply: &[u8; COMMAND]) -> Option<Model> {
    match reply {
        [COMMAND_REPORT, IDENTIFY, b'2', b'9', b'4', b'5', ..] => Some(Model::M690Pro),
        [COMMAND_REPORT, IDENTIFY, b'2', b'8', b'7', b'6', ..] => Some(Model::M910Ks),
        _ => None,
    }
}

/// Whether the mouse behind the receiver is awake.
pub fn told_link(reply: &[u8; COMMAND]) -> Option<bool> {
    matches!(reply, [COMMAND_REPORT, LINK, ..]).then_some(reply[2] == 1)
}

/// On the cable the mouse says only that it is filling up or full.
pub fn told_battery(reply: &[u8; COMMAND]) -> Option<Battery> {
    let [COMMAND_REPORT, STATUS, flags, raw, ..] = *reply else {
        return None;
    };
    let wireless = flags & 1 == 1;
    let percent = match (wireless, raw) {
        (true, 0..=100) => raw,
        (false, 2) => 100,
        _ => return None,
    };
    Some(Battery {
        percent,
        charging: false,
    })
}

/// The command that gets a block ready, and the number it comes back with.
pub fn ask_settings(on_cable: bool) -> Frame {
    command(if on_cable { 0x11 } else { 0x21 })
}

pub fn ask_buttons(on_cable: bool) -> Frame {
    command(if on_cable { 0x12 } else { 0x22 })
}

pub type Settings = [u8; SETTINGS];
pub type Buttons = [u8; BUTTONS];

/// The settings inside a block, when it is the one asked for and of this kind
/// of mouse.
pub fn told_settings(asked: &Frame, heard: &Frame) -> Option<Settings> {
    let block: Settings = *heard.first_chunk()?;
    let fits = block[..2] == [BLOCK_REPORT, asked[1]] && block[9] == 0x13;
    (fits && block[SETTINGS - 2] == 0xa5).then_some(block)
}

pub fn told_buttons(asked: &Frame, heard: &Frame) -> Option<Buttons> {
    let block: Buttons = *heard.first_chunk()?;
    (block[..2] == [BLOCK_REPORT, asked[1]]).then_some(block)
}

fn whole(block: &[u8]) -> Frame {
    let mut frame = [0; FRAME];
    frame[..block.len()].copy_from_slice(block);
    frame[3] = (block.len() - 8) as u8;
    frame
}

/// The blocks to send, in order. Buttons that read as all zero are not sent
/// back, and the M910-KS keeps them apart.
pub fn writes(model: Model, settings: &Settings, buttons: &Buttons) -> Vec<Frame> {
    let mut all = vec![whole(settings)];
    if model == Model::M690Pro && buttons[8..].iter().any(|byte| *byte != 0) {
        let mut frame = whole(buttons);
        frame[BUTTONS] = 0xa5;
        all.push(frame);
    }
    all
}

/// The steps, or none when one holds a place the list doesn't have.
fn stages(model: Model, block: &Settings) -> Option<Vec<[u16; 2]>> {
    let dpi = model.dpi();
    (0..STAGES)
        .map(|at| {
            let place = usize::from(block[13 + 2 * at]).checked_sub(1)?;
            dpi.get(place).map(|value| [*value; 2])
        })
        .collect()
}

pub fn state(model: Model, block: &Settings, on_cable: bool, battery: Option<Battery>) -> State {
    let mut dials = BTreeMap::new();
    if let Some(hz) = usize::from(block[10] & 0x0f)
        .checked_sub(1)
        .and_then(|at| RATES.get(at))
    {
        dials.insert(Dial::Rate, *hz);
    }
    let stages = stages(model, block).unwrap_or_default();
    let active = u16::from(block[11] >> 4);
    if (1..=stages.len()).contains(&active.into()) {
        dials.insert(Dial::Stage, active);
    }
    State {
        name: format!("Redragon {}", model.name()),
        on_cable,
        battery,
        profile: 1,
        dials,
        choices: [(Dial::Rate, RATES.to_vec())].into(),
        dpi: (250, 8_000),
        dpi_step: 50,
        most_stages: stages.len(),
        same_stages: true,
        stages,
        ..Default::default()
    }
}

/// The settings with one thing changed and all the rest as it was.
pub fn tell(model: Model, change: &Change, block: &Settings) -> Option<Settings> {
    let mut new = *block;
    match change {
        Change::Dial(Dial::Rate, value) => {
            let at = RATES.iter().position(|hz| hz == value)?;
            new[10] = (new[10] & 0xf0) | (at as u8 + 1);
        }
        Change::Dial(Dial::Stage, value) => {
            let at = usize::from(*value).checked_sub(1)?;
            // The byte after marks the steps that are off.
            if at >= STAGES || block[12] & (1 << at) != 0 {
                return None;
            }
            new[11] = ((at as u8 + 1) << 4) | (block[11] & 0x0f);
        }
        Change::Stages(wanted) => {
            let now = stages(model, block)?;
            if wanted.len() != now.len() {
                return None;
            }
            for (at, (stage, old)) in wanted.iter().zip(&now).enumerate() {
                if stage != old {
                    let place = model.dpi().iter().position(|dpi| *stage == [*dpi; 2])?;
                    new[13 + 2 * at] = place as u8 + 1;
                }
            }
        }
        _ => return None,
    }
    Some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> Settings {
        let mut block = [0x5a; SETTINGS];
        block[..2].copy_from_slice(&[BLOCK_REPORT, 0x11]);
        block[9..13].copy_from_slice(&[0x13, 0x04, 0x15, 0]);
        for at in 0..STAGES {
            block[13 + 2 * at] = 2;
        }
        block[SETTINGS - 2..].copy_from_slice(&[0xa5, 0]);
        block
    }

    fn change(model: Model, kept: &mut Settings, change: &Change) -> Option<()> {
        let new = tell(model, change, kept)?;
        let mut buttons = [0; BUTTONS];
        [buttons[0], buttons[8]] = [BLOCK_REPORT, 1];
        let sent = writes(model, &new, &buttons);
        assert_eq!(sent.len(), 1 + usize::from(model == Model::M690Pro));
        // Only the two blocks, each with its length.
        assert!(sent.iter().all(|frame| frame[0] == BLOCK_REPORT));
        assert_eq!(sent[0][3], 146);
        assert!(
            sent.iter()
                .skip(1)
                .all(|frame| (frame[3], frame[BUTTONS]) == (80, 0xa5))
        );
        let mut read: Settings = *sent[0].first_chunk().unwrap();
        read[3] = kept[3];
        *kept = read;
        Some(())
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for model in [Model::M690Pro, Model::M910Ks] {
            let mut kept = block();
            for hz in RATES {
                change(model, &mut kept, &Change::Dial(Dial::Rate, hz)).unwrap();
                assert_eq!(state(model, &kept, true, None).dials[&Dial::Rate], hz);
            }
            for stage in 1..=5 {
                change(model, &mut kept, &Change::Dial(Dial::Stage, stage)).unwrap();
                assert_eq!(state(model, &kept, true, None).dials[&Dial::Stage], stage);
            }
            for dpi in model.dpi() {
                let mut all = state(model, &kept, true, None).stages;
                all[1] = [dpi; 2];
                change(model, &mut kept, &Change::Stages(all.clone())).unwrap();
                assert_eq!(state(model, &kept, true, None).stages, all);
            }
            assert_eq!(kept[23..], block()[23..]);
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let mut kept = block();
        kept[12] = 0b10;
        let stages = state(Model::M690Pro, &kept, true, None).stages;
        let mut wrong = stages.clone();
        wrong[0] = [750; 2];
        let mut two = stages.clone();
        two[0] = [800, 1000];
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 2),
            Change::Dial(Dial::Stage, 6),
            Change::Dial(Dial::Debounce, 4),
            Change::Stages(wrong),
            Change::Stages(two),
        ] {
            assert_eq!(tell(Model::M690Pro, &change, &kept), None, "{change:?}");
        }
    }

    #[test]
    fn only_its_own_answers_count() {
        assert_eq!(told_identity(b"\x05\x012945\0\0"), Some(Model::M690Pro));
        assert_eq!(told_identity(b"\x05\x012315\0\0"), None);
        assert_eq!(told_link(&[5, 0x80, 0, 1, 0, 0, 0, 0]), Some(false));
        let battery = told_battery(&[5, 0x90, 1, 77, 0, 0, 0, 0]).unwrap();
        assert_eq!(battery.percent, 77);
        assert_eq!(told_battery(&[5, 0x90, 0, 1, 0, 0, 0, 0]), None);
        let asked = ask_settings(true);
        let mut heard = [0; FRAME];
        heard[..SETTINGS].copy_from_slice(&block());
        assert_eq!(told_settings(&asked, &heard), Some(block()));
        assert_eq!(told_settings(&ask_settings(false), &heard), None);
        heard[9] = 0x11;
        assert_eq!(told_settings(&asked, &heard), None);
    }

    #[test]
    fn no_number_is_another_familys() {
        for product in [CABLE, RECEIVER] {
            assert!(crate::xvi::find(VENDOR, product).is_none());
            assert!(crate::compx::find(VENDOR, product).is_none());
            assert!(![crate::sinowealth::CABLE, crate::sinowealth::RECEIVER].contains(&product));
        }
    }
}
