//! The AULA SC590 Pro, on its cable or its receiver. Nobody has tried one with
//! this app yet.
//!
//! Its DPI are numbers of a table of the sensor, known for one sensor only:
//! with another the steps are left out.

use std::collections::BTreeMap;

use crate::mouse::{Answer, Battery, Change, Dial, State};

pub const VENDOR: u16 = 0xb6a4;
pub const CABLE: u16 = 0x4000;
pub const RECEIVER: u16 = 0x4001;
/// The part of the mouse that takes these packets.
pub const USAGE: (u16, u16) = (0xff01, 1);
/// Every packet and every answer, the number of the report first.
pub const FRAME: usize = 41;
pub type Frame = [u8; FRAME];
/// The steps: which are on, the one in use, then two bytes each.
pub const DPI_BLOCK: usize = 20;

const REPORT: u8 = 6;
const ASK_STATUS: u8 = 0x81;
const ASK_RATE: u8 = 0x83;
const ASK_DPI: u8 = 0x86;
const WRITE_RATE: u8 = 0x03;
const WRITE_DPI: u8 = 0x06;
/// The sensor the table of DPI is of.
const SENSOR: u8 = 8;

const RATES: [(u16, u8); 4] = [(125, 8), (250, 4), (500, 2), (1000, 1)];
/// The number of 100, 200 and so on, up to 12000.
const CODES: [u8; 120] = [
    0, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 22, 23, 24, 25, 26, 27, 29, 30,
    31, 32, 33, 35, 37, 38, 39, 40, 41, 42, 44, 45, 46, 47, 48, 50, 51, 52, 53, 54, 56, 57, 58, 59,
    60, 62, 63, 64, 65, 66, 68, 69, 70, 71, 72, 74, 75, 76, 77, 78, 80, 81, 82, 83, 84, 86, 87, 88,
    89, 90, 92, 93, 94, 95, 96, 98, 99, 100, 101, 102, 104, 105, 106, 107, 108, 110, 111, 112, 113,
    114, 116, 117, 118, 119, 120, 122, 123, 124, 125, 126, 128, 129, 130, 131, 132, 134, 135, 136,
    137, 138, 140, 141, 142, 143,
];
/// The sixth step is worth double: its numbers go to 20000, 200 apart.
const DOUBLE: usize = 5;
const MOST: u16 = 20_000;

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    [("AULA", "SC590 Pro")].into_iter()
}

pub fn is_known(vendor: u16, product: u16) -> bool {
    vendor == VENDOR && [CABLE, RECEIVER].contains(&product)
}

/// A packet; the mouse's answer starts with the same eight bytes, `number`
/// among them.
fn packet(command: u8, number: u8, len: u8, data: &[u8]) -> Frame {
    let mut frame = [0; FRAME];
    frame[0] = REPORT;
    frame[3] = command;
    frame[4] = number;
    frame[8] = len;
    frame[9..9 + data.len()].copy_from_slice(data);
    frame
}

pub fn ask_status(number: u8) -> Frame {
    packet(ASK_STATUS, number, 3, &[])
}

pub fn ask_rate(number: u8) -> Frame {
    packet(ASK_RATE, number, 1, &[])
}

pub fn ask_dpi(number: u8) -> Frame {
    packet(ASK_DPI, number, DPI_BLOCK as u8, &[])
}

pub fn answer(asked: &Frame, heard: &Frame) -> Answer {
    if heard[..9] == asked[..9] {
        Answer::Yes
    } else {
        Answer::Other
    }
}

/// What the mouse answered to the three questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heard {
    pub status: Frame,
    pub rate: Frame,
    pub dpi: Frame,
}

impl Heard {
    pub fn battery(status: &Frame) -> Option<Battery> {
        let percent = status[10] & 0x7f;
        (percent <= 100).then_some(Battery {
            percent,
            charging: false,
        })
    }

    fn block(&self) -> [u8; DPI_BLOCK] {
        let mut block = [0; DPI_BLOCK];
        block.copy_from_slice(&self.dpi[9..9 + DPI_BLOCK]);
        block
    }

    fn stages(&self) -> Option<Vec<[u16; 2]>> {
        let block = self.block();
        // One bit for each step that is on.
        let count = block[0].trailing_ones() as usize;
        if self.status[11] != SENSOR || count == 0 || block[0].count_ones() as usize != count {
            return None;
        }
        (block[2..].as_chunks::<2>().0.iter().take(count).enumerate())
            .map(|(at, code)| {
                let place = CODES
                    .iter()
                    .position(|one| *one == code[0] && code[1] == 0)?;
                let step = if at == DOUBLE { 200 } else { 100 };
                let dpi = (place as u16 + 1) * step;
                (dpi <= MOST).then_some([dpi; 2])
            })
            .collect()
    }

    pub fn state(&self, on_cable: bool) -> State {
        let mut dials = BTreeMap::new();
        if let Some((hz, _)) = RATES.iter().find(|(_, code)| *code == self.rate[9]) {
            dials.insert(Dial::Rate, *hz);
        }
        let stages = self.stages().unwrap_or_default();
        let active = u16::from(self.dpi[10]);
        if (1..=stages.len()).contains(&active.into()) {
            dials.insert(Dial::Stage, active);
        }
        State {
            name: "AULA SC590 Pro".into(),
            on_cable,
            battery: Self::battery(&self.status),
            profile: 1,
            dials,
            choices: [(Dial::Rate, RATES.map(|(hz, _)| hz).to_vec())].into(),
            dpi: (100, MOST),
            dpi_step: 100,
            most_stages: stages.len(),
            same_stages: true,
            stages,
            ..Default::default()
        }
    }

    /// The packet of a change, with the rest of the block as it was.
    pub fn tell(&self, change: &Change, number: u8) -> Option<Frame> {
        match change {
            Change::Dial(Dial::Rate, value) => {
                let (_, code) = RATES.iter().find(|(hz, _)| hz == value)?;
                Some(packet(WRITE_RATE, number, 1, &[*code]))
            }
            Change::Dial(Dial::Stage, value) => {
                let count = self.stages()?.len();
                if !(1..=count).contains(&usize::from(*value)) {
                    return None;
                }
                let mut block = self.block();
                block[1] = *value as u8;
                Some(packet(WRITE_DPI, number, DPI_BLOCK as u8, &block))
            }
            Change::Stages(stages) => {
                let now = self.stages()?;
                if stages.len() != now.len() {
                    return None;
                }
                let mut block = self.block();
                for (at, (stage, old)) in stages.iter().zip(&now).enumerate() {
                    if stage == old {
                        continue;
                    }
                    let [dpi, up] = *stage;
                    let step = if at == DOUBLE { 200 } else { 100 };
                    if dpi != up || !dpi.is_multiple_of(step) {
                        return None;
                    }
                    let place = usize::from(dpi / step).checked_sub(1)?;
                    block[2 + 2 * at..][..2].copy_from_slice(&[*CODES.get(place)?, 0]);
                }
                Some(packet(WRITE_DPI, number, DPI_BLOCK as u8, &block))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six steps at 800, the second in use.
    fn heard() -> Heard {
        let mut status = ask_status(1);
        status[9..12].copy_from_slice(&[0, 80, SENSOR]);
        let mut rate = ask_rate(2);
        rate[9] = 1;
        let mut dpi = ask_dpi(3);
        dpi[9..11].copy_from_slice(&[0x3f, 2]);
        for (at, two) in dpi[11..29].as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let place = if at == DOUBLE { 3 } else { 7 };
            two.copy_from_slice(&[CODES[place], 0]);
        }
        Heard { status, rate, dpi }
    }

    /// Only the writes of the rate and of the steps.
    fn tell(mouse: &mut Heard, change: &Change) -> Option<()> {
        let sent = mouse.tell(change, 9)?;
        assert_eq!((sent[0], sent[4]), (REPORT, 9));
        let len = usize::from(sent[8]);
        match sent[3] {
            WRITE_RATE => mouse.rate[9] = sent[9],
            WRITE_DPI => mouse.dpi[9..9 + len].copy_from_slice(&sent[9..9 + len]),
            other => panic!("{other:#x}"),
        }
        Some(())
    }

    #[test]
    fn it_says_back_what_it_was_told() {
        let mut mouse = heard();
        for (hz, _) in RATES {
            tell(&mut mouse, &Change::Dial(Dial::Rate, hz)).unwrap();
            assert_eq!(mouse.state(true).dials[&Dial::Rate], hz);
        }
        for stage in 1..=6 {
            tell(&mut mouse, &Change::Dial(Dial::Stage, stage)).unwrap();
            assert_eq!(mouse.state(true).dials[&Dial::Stage], stage);
        }
        for at in 0..6 {
            let step = if at == DOUBLE { 200 } else { 100 };
            let most = if at == DOUBLE { MOST } else { 12_000 };
            for dpi in (step..=most).step_by(step.into()) {
                let mut stages = mouse.state(true).stages;
                stages[at] = [dpi; 2];
                tell(&mut mouse, &Change::Stages(stages.clone())).unwrap();
                assert_eq!(mouse.state(true).stages, stages);
            }
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let mouse = heard();
        let stages = mouse.state(true).stages;
        let with = |at: usize, value: [u16; 2]| {
            let mut all = stages.clone();
            all[at] = value;
            Change::Stages(all)
        };
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 7),
            Change::Dial(Dial::Debounce, 4),
            with(0, [12_100; 2]),
            with(0, [800, 900]),
            with(5, [900; 2]),
            with(0, [50; 2]),
        ] {
            assert_eq!(mouse.tell(&change, 1), None, "{change:?}");
        }
        // Another sensor: its numbers aren't known.
        let mut other = heard();
        other.status[11] = 9;
        assert!(other.state(true).stages.is_empty());
        assert_eq!(other.tell(&Change::Dial(Dial::Stage, 1), 1), None);
    }

    #[test]
    fn an_answer_belongs_to_its_own_packet() {
        assert_eq!(answer(&ask_dpi(4), &ask_dpi(4)), Answer::Yes);
        assert_eq!(answer(&ask_dpi(5), &ask_dpi(4)), Answer::Other);
        assert_eq!(answer(&ask_rate(4), &ask_dpi(4)), Answer::Other);
        assert_eq!(ask_status(1)[..9], [6, 0, 0, 0x81, 1, 0, 0, 0, 3]);
    }

    #[test]
    fn no_number_is_another_familys() {
        for product in [CABLE, RECEIVER] {
            assert!(crate::xvi::find(VENDOR, product).is_none());
            assert!(crate::compx::find(VENDOR, product).is_none());
        }
    }
}
