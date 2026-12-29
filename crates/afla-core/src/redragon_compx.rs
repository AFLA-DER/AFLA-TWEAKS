//! Redragon's mice on CompX's radio with their maker's own way of writing the
//! DPI (M719 Pro, M913 Impact Elite) and the AQIRYS Polaris. Nobody has tried
//! one with this app yet.
//!
//! Left out on purpose: the command that makes some of them forget their
//! settings, and the M991, which has the M913's numbers and whose name the
//! device is not known to say.

use std::collections::BTreeMap;

use crate::mouse::{Answer, Battery, Change, Dial, State};

pub const VENDOR: u16 = 0x25a7;
/// Every packet and every answer, the number of the report first.
pub const FRAME: usize = 17;
pub type Frame = [u8; FRAME];
/// Where packets go and where the answers come from.
pub const OUT_PAGE: u16 = 0xff02;
pub const IN_PAGE: u16 = 0xff01;

const REPORT: u8 = 8;
const REPLY: u8 = 9;
/// Every packet, and every record of the memory, adds up to this.
const WHOLE: u8 = 0x55;

const LINK: u8 = 0x03;
const POWER: u8 = 0x04;
const WRITE: u8 = 0x07;
const READ: u8 = 0x08;

/// Where each record is.
const RATE: u16 = 0;
const COUNT: u16 = 2;
const STAGE: u16 = 4;
const LIFT: u16 = 10;
const DPI: u16 = 12;

const RATES: [(u16, u8); 4] = [(125, 8), (250, 4), (500, 2), (1000, 1)];

/// The M719 Pro's numbers for 200 to 5000 DPI, a hundred apart; in the second
/// range each is worth double.
const M719: [u8; 49] = [
    4, 6, 8, 11, 13, 15, 18, 20, 22, 25, 27, 29, 32, 34, 36, 39, 41, 43, 46, 48, 50, 52, 55, 57,
    59, 62, 64, 66, 69, 71, 73, 76, 78, 80, 83, 85, 87, 90, 92, 94, 97, 99, 101, 104, 106, 108,
    111, 113, 115,
];

/// The M913's numbers, each with its DPI.
const M913: [(u16, u8); 55] = [
    (100, 0x00),
    (200, 0x02),
    (300, 0x03),
    (400, 0x04),
    (500, 0x05),
    (600, 0x06),
    (700, 0x07),
    (800, 0x09),
    (900, 0x0a),
    (1000, 0x0b),
    (1100, 0x0c),
    (1200, 0x0d),
    (1300, 0x0e),
    (1400, 0x10),
    (1500, 0x11),
    (1600, 0x12),
    (1700, 0x13),
    (1800, 0x14),
    (1900, 0x16),
    (2000, 0x17),
    (2100, 0x18),
    (2200, 0x19),
    (2300, 0x1a),
    (2400, 0x1b),
    (2500, 0x1d),
    (2600, 0x1e),
    (2700, 0x1f),
    (2800, 0x20),
    (2900, 0x21),
    (3000, 0x23),
    (3200, 0x26),
    (3600, 0x2a),
    (4000, 0x2f),
    (4800, 0x39),
    (5000, 0x3b),
    (5500, 0x41),
    (6000, 0x47),
    (6400, 0x4c),
    (6600, 0x4f),
    (7000, 0x53),
    (7200, 0x56),
    (7300, 0x57),
    (7400, 0x58),
    (7500, 0x59),
    (8000, 0x5f),
    (8500, 0x65),
    (9000, 0x6b),
    (9600, 0x73),
    (10_000, 0x77),
    (11_000, 0x83),
    (12_000, 0x8f),
    (13_000, 0x9b),
    (14_000, 0xa7),
    (15_000, 0xb3),
    (16_000, 0xbd),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    M719Pro,
    M913,
    Polaris,
}

impl Model {
    pub fn maker(self) -> &'static str {
        match self {
            Model::Polaris => "AQIRYS",
            _ => "Redragon",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Model::M719Pro => "M719 Pro",
            Model::M913 => "M913 Impact Elite",
            Model::Polaris => "Polaris",
        }
    }

    /// The most steps it holds.
    fn most_stages(self) -> u8 {
        if self == Model::Polaris { 7 } else { 5 }
    }

    /// The two codes of a DPI and the byte that says their range.
    fn code(self, dpi: u16) -> Option<(u8, u8)> {
        if self == Model::M719Pro {
            let range = u8::from(dpi > 5_000);
            let step = 100 * u16::from(range + 1);
            if dpi > 10_000 || !dpi.is_multiple_of(step) {
                return None;
            }
            let at = (dpi / step).checked_sub(2)?;
            return Some((*M719.get(usize::from(at))?, range));
        }
        let (_, code) = M913.iter().find(|(one, _)| *one == dpi)?;
        // The Polaris keeps no range.
        Some((*code, u8::from(self == Model::M913 && dpi > 5_000)))
    }

    fn dpi(self, code: u8, range: u8) -> Option<u16> {
        if self == Model::M719Pro {
            let at = M719.iter().position(|one| *one == code)? as u16;
            return (range < 2).then(|| (at + 2) * 100 * (u16::from(range) + 1));
        }
        let (dpi, _) = M913.iter().find(|(_, one)| *one == code)?;
        Some(*dpi)
    }

    fn limits(self) -> (u16, u16) {
        match self {
            Model::M719Pro => (200, 10_000),
            _ => (100, 16_000),
        }
    }
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    [Model::M719Pro, Model::M913, Model::Polaris]
        .into_iter()
        .map(|model| (model.maker(), model.name()))
}

/// The mouse with this number. The M913 shares its numbers with another, so
/// the name the device gives has to say it is one.
pub fn find(vendor: u16, product: u16, says: &str) -> Option<Model> {
    if vendor != VENDOR {
        return None;
    }
    let says = says.to_lowercase();
    match product {
        0xfa7e | 0xfab0 => Some(Model::M719Pro),
        0xfa07 | 0xfa08 if says.contains("m913") || says.contains("impact elite") => {
            Some(Model::M913)
        }
        0xfa0f | 0xfa0c => Some(Model::Polaris),
        _ => None,
    }
}

pub fn on_cable(product: u16) -> bool {
    matches!(product, 0xfab0 | 0xfa08 | 0xfa0c)
}

fn rest(bytes: &[u8]) -> u8 {
    bytes
        .iter()
        .fold(WHOLE, |left, byte| left.wrapping_sub(*byte))
}

fn packet(command: u8, at: u16, len: u8, data: &[u8]) -> Frame {
    let mut frame = [0; FRAME];
    let [high, low] = at.to_be_bytes();
    frame[..6].copy_from_slice(&[REPORT, command, 0, high, low, len]);
    frame[6..6 + data.len()].copy_from_slice(data);
    frame[FRAME - 1] = rest(&frame[..FRAME - 1]);
    frame
}

pub fn ask_link() -> Frame {
    packet(LINK, 0, 0, &[])
}

pub fn ask_power() -> Frame {
    packet(POWER, 0, 0, &[])
}

/// At most eight bytes from `at`.
pub fn ask_memory(at: u16, len: u8) -> Frame {
    packet(READ, at, len, &[])
}

/// An answer to `asked`, whole. A write is answered with whether it was taken.
pub fn answer(asked: &Frame, heard: &[u8]) -> Option<(Answer, Frame)> {
    let heard: Frame = *heard.first_chunk()?;
    if heard[0] != REPLY || heard[1] != asked[1] || rest(&heard[..FRAME - 1]) != heard[FRAME - 1] {
        return None;
    }
    if asked[1] == READ && heard[3..5] != asked[3..5] {
        return None;
    }
    let answer = if heard[2] == 0 {
        Answer::Yes
    } else {
        Answer::No
    };
    Some((answer, heard))
}

pub fn told_link(reply: &Frame) -> bool {
    reply[6] != 0
}

/// The charge, said in tenths.
pub fn told_battery(reply: &Frame) -> Option<Battery> {
    let [len, raw, charging] = [reply[5], reply[6], reply[7]];
    let tenths = raw & 0x7f;
    (tenths <= 10 && (len, raw, charging) != (0, 0, 0)).then_some(Battery {
        percent: tenths * 10,
        charging: charging != 0 || raw & 0x80 != 0,
    })
}

/// The memory from 0 up to the last step, as far as it was read.
pub type Memory = Vec<u8>;

impl Model {
    /// The reads that make up the memory, eight bytes at a time.
    pub fn asks(self) -> Vec<Frame> {
        let end = DPI + 4 * u16::from(self.most_stages());
        (0..end)
            .step_by(8)
            .map(|at| ask_memory(at, (end - at).min(8) as u8))
            .collect()
    }

    /// Adds what a read was answered.
    pub fn keep(self, memory: &mut Memory, asked: &Frame, reply: &Frame) {
        let len = usize::from(asked[5].min(8));
        memory.extend_from_slice(&reply[6..6 + len]);
    }

    /// The value of a record of two bytes, when it adds up.
    fn value(memory: &Memory, at: u16) -> Option<u8> {
        let [value, check] = *memory.get(usize::from(at)..)?.first_chunk()?;
        (rest(&[value]) == check).then_some(value)
    }

    fn stages(self, memory: &Memory) -> Option<Vec<[u16; 2]>> {
        let count = Self::value(memory, COUNT)?;
        if !(1..=self.most_stages()).contains(&count) {
            return None;
        }
        (0..count)
            .map(|at| {
                let from = usize::from(DPI) + 4 * usize::from(at);
                let record: [u8; 4] = *memory.get(from..)?.first_chunk()?;
                if rest(&record[..3]) != record[3] {
                    return None;
                }
                let [x, y, range, _] = record;
                Some([self.dpi(x, range)?, self.dpi(y, range)?])
            })
            .collect()
    }

    pub fn state(self, memory: &Memory, on_cable: bool, battery: Option<Battery>) -> State {
        let mut dials = BTreeMap::new();
        let mut choices: BTreeMap<Dial, Vec<u16>> =
            [(Dial::Rate, RATES.map(|(hz, _)| hz).to_vec())].into();
        let rate = Self::value(memory, RATE);
        if let Some((hz, _)) = RATES.iter().find(|(_, code)| Some(*code) == rate) {
            dials.insert(Dial::Rate, *hz);
        }
        let stages = self.stages(memory).unwrap_or_default();
        if let Some(at) = Self::value(memory, STAGE)
            && usize::from(at) < stages.len()
        {
            dials.insert(Dial::Stage, u16::from(at) + 1);
        }
        if self == Model::Polaris {
            if let Some(code @ 1..=2) = Self::value(memory, LIFT) {
                dials.insert(Dial::LiftOff, u16::from(code) * 10);
            }
            choices.insert(Dial::LiftOff, vec![10, 20]);
        }
        State {
            name: format!("{} {}", self.maker(), self.name()),
            on_cable,
            battery,
            profile: 1,
            dials,
            choices,
            dpi: self.limits(),
            dpi_step: 100,
            most_stages: stages.len(),
            same_stages: true,
            stages,
            ..Default::default()
        }
    }

    /// The writes of a change: whole records, only those that differ.
    pub fn tell(self, change: &Change, memory: &Memory) -> Option<Vec<Frame>> {
        let pair = |at, value: u8| packet(WRITE, at, 2, &[value, rest(&[value])]);
        match change {
            Change::Dial(Dial::Rate, value) => {
                let (_, code) = RATES.iter().find(|(hz, _)| hz == value)?;
                Some(vec![pair(RATE, *code)])
            }
            Change::Dial(Dial::Stage, value) => {
                let at = usize::from(*value).checked_sub(1)?;
                (at < self.stages(memory)?.len()).then(|| vec![pair(STAGE, at as u8)])
            }
            Change::Dial(Dial::LiftOff, value) if self == Model::Polaris => {
                let code = match value {
                    10 => 1,
                    20 => 2,
                    _ => return None,
                };
                Some(vec![pair(LIFT, code)])
            }
            Change::Stages(wanted) => {
                let now = self.stages(memory)?;
                if wanted.len() != now.len() {
                    return None;
                }
                let mut all = Vec::new();
                for (at, (stage, old)) in (0..).zip(wanted.iter().zip(&now)) {
                    if stage == old {
                        continue;
                    }
                    // The two ways share the range.
                    let ((x, range), (y, other)) = (self.code(stage[0])?, self.code(stage[1])?);
                    if range != other {
                        return None;
                    }
                    let check = rest(&[x, y, range]);
                    all.push(packet(WRITE, DPI + 4 * at, 4, &[x, y, range, check]));
                }
                Some(all)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Model; 3] = [Model::M719Pro, Model::M913, Model::Polaris];

    fn record(memory: &mut Memory, at: usize, bytes: &[u8]) {
        memory[at..at + bytes.len()].copy_from_slice(bytes);
        memory[at + bytes.len()] = rest(bytes);
    }

    fn start(model: Model) -> Memory {
        let mut memory = vec![0xee; usize::from(DPI) + 4 * usize::from(model.most_stages())];
        record(&mut memory, 0, &[1]);
        record(&mut memory, 2, &[model.most_stages()]);
        record(&mut memory, 4, &[0]);
        record(&mut memory, 10, &[1]);
        let (code, range) = model.code(800).unwrap();
        for at in 0..usize::from(model.most_stages()) {
            record(&mut memory, 12 + 4 * at, &[code, code, range]);
        }
        memory
    }

    /// Only reads and writes of the records, each packet adding up.
    fn safe(model: Model, frame: &Frame) {
        assert_eq!((frame[0], frame[2]), (REPORT, 0));
        assert_eq!(rest(&frame[..FRAME - 1]), frame[FRAME - 1]);
        let at = u16::from_be_bytes([frame[3], frame[4]]);
        match frame[1] {
            READ | LINK | POWER => {}
            WRITE => {
                let pair = [RATE, STAGE, LIFT].contains(&at) && frame[5] == 2;
                let stage = (0..u16::from(model.most_stages())).any(|one| at == DPI + 4 * one);
                assert!(pair || (stage && frame[5] == 4), "{frame:?}");
            }
            other => panic!("{other:#x}"),
        }
    }

    fn tell(model: Model, memory: &mut Memory, change: &Change) -> Option<()> {
        for frame in model.tell(change, memory)? {
            safe(model, &frame);
            let at = usize::from(u16::from_be_bytes([frame[3], frame[4]]));
            let len = usize::from(frame[5]);
            memory[at..at + len].copy_from_slice(&frame[6..6 + len]);
        }
        Some(())
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for model in ALL {
            for asked in model.asks() {
                safe(model, &asked);
            }
            let mut memory = start(model);
            let state = |memory: &Memory| model.state(memory, true, None);
            for (hz, _) in RATES {
                tell(model, &mut memory, &Change::Dial(Dial::Rate, hz)).unwrap();
                assert_eq!(state(&memory).dials[&Dial::Rate], hz);
            }
            for stage in 1..=u16::from(model.most_stages()) {
                tell(model, &mut memory, &Change::Dial(Dial::Stage, stage)).unwrap();
                assert_eq!(state(&memory).dials[&Dial::Stage], stage);
            }
            if model == Model::Polaris {
                tell(model, &mut memory, &Change::Dial(Dial::LiftOff, 20)).unwrap();
                assert_eq!(state(&memory).dials[&Dial::LiftOff], 20);
            }
            let (least, most) = model.limits();
            let all: Vec<u16> = (least..=most)
                .step_by(100)
                .filter(|dpi| model.code(*dpi).is_some())
                .collect();
            assert_eq!((all[0], all[all.len() - 1]), (least, most));
            for dpi in all {
                let mut stages = state(&memory).stages;
                stages[1] = [dpi; 2];
                tell(model, &mut memory, &Change::Stages(stages.clone())).unwrap();
                assert_eq!(state(&memory).stages, stages);
            }
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        for model in ALL {
            let memory = start(model);
            let mut wrong = model.state(&memory, true, None).stages;
            wrong[0] = [model.limits().1 + 100; 2];
            for change in [
                Change::Dial(Dial::Rate, 2000),
                Change::Dial(Dial::Stage, 8),
                Change::Dial(Dial::LiftOff, 7),
                Change::Dial(Dial::Debounce, 4),
                Change::Stages(wrong),
                Change::Stages(vec![[800; 2]]),
            ] {
                assert_eq!(model.tell(&change, &memory), None, "{change:?}");
            }
            let mut broken = memory.clone();
            broken[3] ^= 1;
            assert!(model.state(&broken, true, None).stages.is_empty());
        }
    }

    #[test]
    fn an_answer_belongs_to_its_own_packet() {
        let asked = ask_memory(8, 8);
        let mut reply = asked;
        reply[0] = REPLY;
        reply[FRAME - 1] = rest(&reply[..FRAME - 1]);
        assert_eq!(answer(&asked, &reply).unwrap().0, Answer::Yes);
        assert_eq!(answer(&ask_memory(16, 8), &reply), None);
        assert_eq!(answer(&ask_power(), &reply), None);
        assert_eq!(answer(&asked, &reply[..16]), None);
        reply[9] ^= 1;
        assert_eq!(answer(&asked, &reply), None);
    }

    #[test]
    fn no_number_is_another_familys() {
        for product in [0xfa7e, 0xfab0, 0xfa07, 0xfa08, 0xfa0f, 0xfa0c] {
            assert!(crate::xvi::find(VENDOR, product).is_none());
            assert!(crate::compx::find(VENDOR, product).is_none());
        }
        assert_eq!(find(VENDOR, 0xfa07, "Compx 2.4G Wireless Receiver"), None);
        assert_eq!(find(VENDOR, 0xfa07, "M913 Impact Elite"), Some(Model::M913));
    }
}
