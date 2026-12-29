//! Redragon's mice on Holtek's chip (K1NG 1K, Predator, M901, M908, M808):
//! their settings are one flat memory, read and written a few bytes at a time.
//! Nobody has tried one with this app yet.
//!
//! Left out on purpose: the lift-off, whose heights in millimeters are not
//! known, and the change of profile.

use std::collections::BTreeMap;

use crate::mouse::{Answer, Change, Dial, State};

pub const VENDOR: u16 = 0x04d9;
/// The part of the mouse that takes these packets.
pub const USAGE: (u16, u16) = (0xffa0, 1);
/// Every packet and every answer, the number of the report first.
pub const FRAME: usize = 16;
pub type Frame = [u8; FRAME];

const REPORT: u8 = 2;
const WRITE: u8 = 0xf3;
const READ: u8 = 0xf2;
const SESSION: u8 = 0xf5;
const COMMIT: u8 = 0xf1;
/// What makes the mouse use what was written, one area each.
const COMMITS: [u8; 5] = [0x04, 0x01, 0x02, 0x08, 0x10];

/// The profile in use, from 0.
const PROFILE: u16 = 0x2c;
/// Two bytes for each profile, the code of its rate first.
const RATE: u16 = 0x32;
/// Each profile's block: the step in use, then the steps.
const BASES: [u16; 5] = [0x42, 0x102, 0x1b2, 0x262, 0x312];
const STAGES: usize = 5;
/// A step: whether it is on, then DPI and range across and up.
type Slot = [u8; 5];

/// Each rate with its code.
const RATES: [(u16, u8); 4] = [(125, 8), (250, 4), (500, 2), (1000, 1)];

/// The codes of 200 to 6200 DPI, a hundred apart. In the second range each
/// one is worth double.
const CODES: [u8; 61] = [
    4, 6, 9, 11, 13, 15, 18, 20, 22, 24, 27, 29, 31, 33, 36, 38, 40, 43, 45, 47, 49, 52, 54, 56,
    58, 61, 63, 65, 67, 70, 72, 74, 77, 79, 81, 83, 86, 88, 90, 92, 95, 97, 99, 102, 104, 106, 108,
    111, 113, 115, 117, 120, 122, 124, 127, 129, 131, 133, 135, 138, 140,
];

/// The DPI of each place of the Predator's slider.
const PREDATOR: [u16; 146] = [
    500, 570, 600, 640, 680, 700, 760, 800, 830, 870, 900, 950, 980, 1000, 1060, 1100, 1140, 1170,
    1200, 1250, 1300, 1330, 1360, 1400, 1440, 1480, 1500, 1550, 1600, 1630, 1670, 1700, 1740, 1780,
    1800, 1860, 1900, 1930, 1970, 2000, 2050, 2090, 2100, 2160, 2200, 2240, 2280, 2300, 2350, 2400,
    2430, 2470, 2500, 2540, 2580, 2600, 2660, 2700, 2730, 2770, 2800, 2850, 2880, 2900, 2960, 3000,
    3040, 3070, 3100, 3150, 3200, 3230, 3260, 3300, 3340, 3380, 3400, 3450, 3500, 3530, 3570, 3600,
    3640, 3680, 3700, 3760, 3800, 3830, 3870, 3900, 3950, 3990, 4000, 4100, 4180, 4250, 4330, 4400,
    4480, 4560, 4630, 4700, 4780, 4860, 4940, 5000, 5100, 5160, 5240, 5300, 5400, 5470, 5540, 5600,
    5700, 5770, 5850, 5900, 6000, 6080, 6150, 6230, 6300, 6380, 6460, 6530, 6600, 6680, 6760, 6840,
    6900, 7000, 7060, 7140, 7200, 7300, 7370, 7440, 7500, 7600, 7670, 7750, 7800, 7900, 7980, 8000,
];
/// From this place on the Predator's codes are in the second range.
const SECOND: usize = 93;

/// How a mouse writes a DPI down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scale {
    /// The place in `PREDATOR`.
    Predator,
    /// `CODES`, up to this DPI.
    Codes(u16),
}

impl Scale {
    fn dpi(self, code: u8, range: u8) -> Option<u16> {
        match self {
            Scale::Predator => {
                let code = usize::from(code);
                let at = match range {
                    0 => code.checked_sub(14).filter(|at| *at < SECOND)?,
                    1 => Some(code + 39).filter(|at| *at >= SECOND)?,
                    _ => return None,
                };
                PREDATOR.get(at).copied()
            }
            Scale::Codes(most) => {
                let at = CODES.iter().position(|one| *one == code)? as u16;
                let dpi = (range < 2).then(|| (at + 2) * 100 * (u16::from(range) + 1))?;
                (dpi <= most).then_some(dpi)
            }
        }
    }

    /// The code and the range of exactly this DPI.
    fn code(self, dpi: u16) -> Option<(u8, u8)> {
        match self {
            Scale::Predator => {
                let at = PREDATOR.iter().position(|one| *one == dpi)?;
                Some(if at < SECOND {
                    (at as u8 + 14, 0)
                } else {
                    ((at - 39) as u8, 1)
                })
            }
            Scale::Codes(most) => {
                let range = u8::from(dpi > 6_200);
                let step = 100 * u16::from(range + 1);
                if dpi > most || !dpi.is_multiple_of(step) {
                    return None;
                }
                let at = (dpi / step).checked_sub(2)?;
                Some((*CODES.get(usize::from(at))?, range))
            }
        }
    }

    fn limits(self) -> ((u16, u16), u16) {
        match self {
            Scale::Predator => ((500, 8_000), 10),
            Scale::Codes(most) => ((200, most), 100),
        }
    }
}

/// A mouse this app knows.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    pub product: u16,
    /// What its answers add to the high byte of the address.
    base: u8,
    scale: Scale,
}

const fn model(name: &'static str, product: u16, base: u8, scale: Scale) -> Model {
    Model {
        name,
        product,
        base,
        scale,
    }
}

const WIDE: Scale = Scale::Codes(12_400);

pub const MODELS: [Model; 5] = [
    model("K1NG 1K (M724)", 0xfc7a, 0x32, WIDE),
    model("Predator M612", 0xfc61, 0x32, Scale::Predator),
    model("M901 Perdition", 0xfc5e, 0x60, WIDE),
    model("M908 Impact", 0xfc4d, 0x60, WIDE),
    model("M808 Storm", 0xfc5f, 0x60, Scale::Codes(6_200)),
];

pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|model| vendor == VENDOR && model.product == product)
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| ("Redragon", model.name))
}

fn frame(command: u8, rest: [u8; 3]) -> Frame {
    let mut frame = [0; FRAME];
    frame[..2].copy_from_slice(&[REPORT, command]);
    frame[2..5].copy_from_slice(&rest);
    frame
}

pub(crate) fn read(at: u16, len: u8) -> Frame {
    let [low, high] = at.to_le_bytes();
    frame(READ, [low, high, len.min(8)])
}

/// An answer echoes the place, with this added to its high half.
pub(crate) fn answer(base: u8, asked: &Frame, heard: &Frame) -> Answer {
    let [_, _, low, high, len, ..] = *asked;
    let head = [REPORT, 8, low, base.wrapping_add(high), len];
    if heard.starts_with(&head) && heard[6..8] == [0xfa, 0xfa] {
        Answer::Yes
    } else {
        Answer::Other
    }
}

/// The packet of one write, with no session around it.
pub(crate) fn put(at: u16, bytes: &[u8]) -> Frame {
    let [low, high] = at.to_le_bytes();
    let mut packet = frame(WRITE, [low, high, bytes.len() as u8]);
    packet[8..8 + bytes.len()].copy_from_slice(bytes);
    packet
}

pub(crate) fn open() -> Frame {
    frame(SESSION, [0; 3])
}

pub(crate) fn commit(code: u8) -> Frame {
    frame(COMMIT, [2, code, 0])
}

/// The DPI of a code of the sensor these share, up to 12400.
pub(crate) fn wide_dpi(code: u8, range: u8) -> Option<u16> {
    WIDE.dpi(code, range)
}

pub(crate) fn wide_code(dpi: u16) -> Option<(u8, u8)> {
    WIDE.code(dpi)
}

/// Bytes to put at a place of the memory, at most eight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    at: u16,
    bytes: Vec<u8>,
}

fn write(at: u16, bytes: &[u8]) -> Write {
    Write {
        at,
        bytes: bytes.to_vec(),
    }
}

/// The packets of those writes. The last one closes the session and must be
/// sent whatever happens before it: a mouse left open hangs until unplugged.
pub fn session(writes: &[Write]) -> Vec<Frame> {
    let mut all = vec![open()];
    all.extend(writes.iter().map(|one| put(one.at, &one.bytes)));
    all.extend(COMMITS.map(commit));
    all.push(close());
    all
}

pub fn close() -> Frame {
    frame(SESSION, [1, 0, 0])
}

/// What the mouse's memory says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub profile: u8,
    stage: u8,
    rate: [u8; 2],
    slots: [Slot; STAGES],
}

impl Model {
    /// The packet that asks for `len` bytes from `at`.
    pub fn read(&self, at: u16, len: u8) -> Frame {
        read(at, len)
    }

    pub fn answer(&self, asked: &Frame, heard: &Frame) -> Answer {
        answer(self.base, asked, heard)
    }

    /// Reads everything this app shows; `say` sends a packet and gives back
    /// its own answer. `None` for a profile the mouse cannot have.
    pub fn memory<E>(
        &self,
        mut say: impl FnMut(&Frame) -> Result<Frame, E>,
    ) -> Result<Option<Memory>, E> {
        let mut bytes = |at: u16, len: u8| -> Result<[u8; 8], E> {
            let reply = say(&self.read(at, len))?;
            let mut data = [0; 8];
            data.copy_from_slice(&reply[8..]);
            Ok(data)
        };
        let profile = bytes(PROFILE, 1)?[0];
        let Some(base) = BASES.get(usize::from(profile)).copied() else {
            return Ok(None);
        };
        let stage = bytes(base, 1)?[0];
        let rate = bytes(RATE + 2 * u16::from(profile), 2)?;
        let mut slots = [Slot::default(); STAGES];
        for (slot, at) in slots.iter_mut().zip(0..) {
            let data = bytes(base + 2 + 6 * at, 5)?;
            slot.copy_from_slice(&data[..5]);
        }
        Ok(Some(Memory {
            profile,
            stage,
            rate: [rate[0], rate[1]],
            slots,
        }))
    }

    /// All the steps, or none when one holds a code this app doesn't know.
    fn stages(&self, memory: &Memory) -> Option<Vec<[u16; 2]>> {
        let dpi = |[_, x, x_range, y, y_range]: &Slot| {
            Some([self.scale.dpi(*x, *x_range)?, self.scale.dpi(*y, *y_range)?])
        };
        memory.slots.iter().map(dpi).collect()
    }

    pub fn state(&self, memory: &Memory) -> State {
        let mut dials = BTreeMap::new();
        if let Some((hz, _)) = RATES.iter().find(|(_, code)| *code == memory.rate[0]) {
            dials.insert(Dial::Rate, *hz);
        }
        let stages = self.stages(memory).unwrap_or_default();
        if usize::from(memory.stage) < stages.len() {
            dials.insert(Dial::Stage, u16::from(memory.stage) + 1);
        }
        let (dpi, dpi_step) = self.scale.limits();
        State {
            name: format!("Redragon {}", self.name),
            on_cable: true,
            profile: memory.profile + 1,
            dials,
            choices: [(Dial::Rate, RATES.map(|(hz, _)| hz).to_vec())].into(),
            dpi,
            dpi_step,
            most_stages: stages.len(),
            same_stages: true,
            stages,
            ..Default::default()
        }
    }

    /// What to write for a change, with the neighbours as they were.
    pub fn tell(&self, change: &Change, memory: &Memory) -> Option<Vec<Write>> {
        let base = *BASES.get(usize::from(memory.profile))?;
        match change {
            Change::Dial(Dial::Rate, value) => {
                let (_, code) = RATES.iter().find(|(hz, _)| hz == value)?;
                let at = RATE + 2 * u16::from(memory.profile);
                Some(vec![write(at, &[*code, memory.rate[1]])])
            }
            Change::Dial(Dial::Stage, value) => {
                let at = usize::from(*value).checked_sub(1)?;
                // A step that is off cannot be the one in use.
                (memory.slots.get(at)?[0] != 0).then(|| vec![write(base, &[at as u8])])
            }
            Change::Stages(stages) => {
                let now = self.stages(memory)?;
                if stages.len() != now.len() {
                    return None;
                }
                let mut writes = Vec::new();
                for (at, (new, old)) in stages.iter().zip(&now).enumerate() {
                    if new == old {
                        continue;
                    }
                    let mut slot = memory.slots[at];
                    for axis in 0..2 {
                        if new[axis] != old[axis] {
                            let (code, range) = self.scale.code(new[axis])?;
                            slot[1 + 2 * axis..3 + 2 * axis].copy_from_slice(&[code, range]);
                        }
                    }
                    writes.push(write(base + 2 + 6 * at as u16, &slot));
                }
                Some(writes)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mouse's memory, spoken to with the packets themselves.
    struct Fake(Vec<u8>, &'static Model);

    impl Fake {
        fn new(model: &'static Model) -> Self {
            let mut all = vec![0; 0x500];
            all[usize::from(PROFILE)] = 1;
            all[usize::from(RATE) + 2..][..2].copy_from_slice(&[1, 0x77]);
            all[usize::from(BASES[1])] = 1;
            let start = model.scale.code(800).unwrap();
            for at in 0..STAGES {
                let slot = [1, start.0, start.1, start.0, start.1];
                all[usize::from(BASES[1]) + 2 + 6 * at..][..5].copy_from_slice(&slot);
            }
            Fake(all, model)
        }

        fn say(&self, asked: &Frame) -> Result<Frame, ()> {
            let at = usize::from(u16::from_le_bytes([asked[2], asked[3]]));
            let len = usize::from(asked[4]);
            let mut reply = *asked;
            reply[1] = 8;
            reply[3] = self.1.base + asked[3];
            reply[6..8].copy_from_slice(&[0xfa, 0xfa]);
            reply[8..8 + len].copy_from_slice(&self.0[at..at + len]);
            assert_eq!(self.1.answer(asked, &reply), Answer::Yes);
            Ok(reply)
        }

        fn memory(&self) -> Memory {
            self.1.memory(|asked| self.say(asked)).unwrap().unwrap()
        }

        fn tell(&mut self, change: &Change) -> Option<()> {
            for packet in session(&self.1.tell(change, &self.memory())?) {
                safe(&packet);
                if packet[1] == WRITE {
                    let at = usize::from(u16::from_le_bytes([packet[2], packet[3]]));
                    let len = usize::from(packet[4]);
                    self.0[at..at + len].copy_from_slice(&packet[8..8 + len]);
                }
            }
            Some(())
        }
    }

    /// Nothing but a read, a session, the commits and writes to the rate, the
    /// step in use and the steps.
    fn safe(packet: &Frame) {
        assert_eq!(packet[0], REPORT);
        let at = u16::from_le_bytes([packet[2], packet[3]]);
        match packet[1] {
            READ => {}
            SESSION => assert!(packet[2] < 2 && packet[3..].iter().all(|byte| *byte == 0)),
            COMMIT => assert!(packet[2] == 2 && COMMITS.contains(&packet[3])),
            WRITE => {
                let rate = (RATE..RATE + 10).contains(&at) && packet[4] == 2;
                let step = BASES.contains(&at) && packet[4] == 1;
                let slot = BASES.iter().any(|base| {
                    (0..STAGES as u16).any(|one| at == base + 2 + 6 * one) && packet[4] == 5
                });
                assert!(rate || step || slot, "{packet:?}");
            }
            other => panic!("{other:#x}"),
        }
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for model in &MODELS {
            let mut mouse = Fake::new(model);
            for hz in [125, 250, 500, 1000] {
                mouse.tell(&Change::Dial(Dial::Rate, hz)).unwrap();
                assert_eq!(model.state(&mouse.memory()).dials[&Dial::Rate], hz);
            }
            assert_eq!(mouse.0[usize::from(RATE) + 3], 0x77);
            for stage in 1..=5 {
                mouse.tell(&Change::Dial(Dial::Stage, stage)).unwrap();
                assert_eq!(model.state(&mouse.memory()).dials[&Dial::Stage], stage);
            }
            let ((least, most), step) = model.scale.limits();
            let all: Vec<u16> = (least..=most)
                .step_by(step.into())
                .filter(|dpi| model.scale.code(*dpi).is_some())
                .collect();
            assert_eq!((all[0], all[all.len() - 1]), (least, most));
            for dpi in all {
                let mut stages = model.state(&mouse.memory()).stages;
                stages[2] = [dpi, least];
                mouse.tell(&Change::Stages(stages.clone())).unwrap();
                assert_eq!(model.state(&mouse.memory()).stages, stages, "{dpi}");
            }
        }
    }

    #[test]
    fn what_a_mouse_cannot_have_makes_no_packet() {
        for model in &MODELS {
            let mut mouse = Fake::new(model);
            let stages = model.state(&mouse.memory()).stages;
            let mut wrong = stages.clone();
            wrong[0] = [model.scale.limits().0.1 + 200, 800];
            for change in [
                Change::Dial(Dial::Rate, 8000),
                Change::Dial(Dial::Stage, 0),
                Change::Dial(Dial::Stage, 6),
                Change::Dial(Dial::LiftOff, 10),
                Change::Stages(wrong),
                Change::Stages(stages[..4].to_vec()),
                Change::Colors(vec![]),
            ] {
                assert_eq!(mouse.tell(&change), None, "{change:?}");
            }
            // A step that is off.
            mouse.0[usize::from(BASES[1]) + 2 + 6] = 0;
            assert_eq!(mouse.tell(&Change::Dial(Dial::Stage, 2)), None);
            // A code nobody knows hides the steps.
            mouse.0[usize::from(BASES[1]) + 3] = 1;
            assert!(model.state(&mouse.memory()).stages.is_empty());
            mouse.0[usize::from(PROFILE)] = 5;
            assert_eq!(model.memory(|asked| mouse.say(asked)), Ok(None));
        }
    }

    #[test]
    fn known_codes_and_packets() {
        for (dpi, value, range) in [
            (800, 0x12, 0),
            (1_200, 0x1b, 0),
            (1_600, 0x24, 0),
            (2_400, 0x36, 0),
            (3_500, 0x4f, 0),
            (5_500, 0x7c, 0),
            (6_200, 0x8c, 0),
            (6_400, 0x48, 1),
            (12_400, 0x8c, 1),
        ] {
            assert_eq!(WIDE.code(dpi), Some((value, range)), "{dpi}");
            assert_eq!(WIDE.dpi(value, range), Some(dpi));
        }
        for (dpi, value, range) in [
            (500, 0x0e, 0),
            (760, 0x14, 0),
            (1_000, 0x1b, 0),
            (4_000, 0x6a, 0),
            (4_100, 0x36, 1),
            (6_150, 0x51, 1),
            (8_000, 0x6a, 1),
        ] {
            assert_eq!(Scale::Predator.code(dpi), Some((value, range)), "{dpi}");
            assert_eq!(Scale::Predator.dpi(value, range), Some(dpi));
        }
    }

    #[test]
    fn an_answer_belongs_to_its_own_packet() {
        let model = &MODELS[0];
        let asked = model.read(0x102, 5);
        assert_eq!(asked[..5], [2, 0xf2, 2, 1, 5]);
        let mut reply = [0; FRAME];
        reply[..8].copy_from_slice(&[2, 8, 2, 0x33, 5, 0, 0xfa, 0xfa]);
        assert_eq!(model.answer(&asked, &reply), Answer::Yes);
        assert_eq!(model.answer(&model.read(0x108, 5), &reply), Answer::Other);
        assert_eq!(MODELS[2].answer(&asked, &reply), Answer::Other);
        assert_eq!(model.answer(&asked, &[0; FRAME]), Answer::Other);
    }

    #[test]
    fn no_number_is_another_familys() {
        for (at, model) in MODELS.iter().enumerate() {
            assert!(MODELS[..at].iter().all(|one| one.product != model.product));
            assert!(crate::xvi::find(VENDOR, model.product).is_none());
            assert!(crate::compx::find(VENDOR, model.product).is_none());
        }
    }
}
