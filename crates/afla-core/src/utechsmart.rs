//! The UtechSmart Venus MMO on its cable: a flat memory on Holtek's chip like
//! Redragon's, laid out its own way. Nobody has tried one with this app yet.

use std::collections::BTreeMap;

use crate::mouse::{Answer, Change, Dial, State};
use crate::redragon::{self, Frame};

pub const VENDOR: u16 = 0x04d9;
pub const PRODUCT: u16 = 0xfc55;
pub const USAGE: (u16, u16) = (0xffa0, 1);
/// The part takes packets as long as its longest, which is this.
pub const PART: usize = 64;

const PROFILE: u16 = 0x2c;
/// Two bytes for each profile, the code of its rate first.
const RATE: u16 = 0x32;
/// Each profile's block: how many steps, a byte, the one in use, a byte, then
/// six bytes for each step.
const BASES: [u16; 5] = [0x40, 0x100, 0x1b0, 0x260, 0x310];
const MOST_STAGES: u8 = 10;
const RATES: [(u16, u8); 4] = [(125, 8), (250, 4), (500, 2), (1000, 1)];
/// The top step of its maker's program, with its code in the third range.
const TOP: (u16, u8) = (16_400, 124);
const THIRD: u8 = 4;

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    [("UtechSmart", "Venus MMO")].into_iter()
}

fn dpi(code: u8, range: u8) -> Option<u16> {
    match range {
        THIRD if code == TOP.1 => Some(TOP.0),
        THIRD => {
            let third = redragon::wide_dpi(code, 0)?;
            // Three times 4200 to 5300 are the steps past the second range.
            (4_200..=5_300).contains(&third).then(|| third * 3)
        }
        _ => redragon::wide_dpi(code, range),
    }
}

fn code(dpi: u16) -> Option<(u8, u8)> {
    if dpi == TOP.0 {
        return Some((TOP.1, THIRD));
    }
    if dpi <= 12_400 {
        return redragon::wide_code(dpi);
    }
    if !(12_600..=15_900).contains(&dpi) || !dpi.is_multiple_of(300) {
        return None;
    }
    let (code, _) = redragon::wide_code(dpi / 3)?;
    Some((code, THIRD))
}

pub fn ask(at: u16, len: u8) -> Frame {
    redragon::read(at, len)
}

pub fn answer(asked: &Frame, heard: &Frame) -> Answer {
    redragon::answer(0x60, asked, heard)
}

/// What the mouse's memory says of the profile in use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub profile: u8,
    count: u8,
    stage: u8,
    rate: [u8; 2],
    stages: Vec<[u8; 2]>,
}

/// Reads it; `None` for a profile or a count the mouse cannot have.
pub fn memory<E>(mut say: impl FnMut(&Frame) -> Result<Frame, E>) -> Result<Option<Memory>, E> {
    let mut bytes = |at: u16, len: u8| -> Result<[u8; 8], E> {
        let reply = say(&ask(at, len))?;
        let mut data = [0; 8];
        data.copy_from_slice(&reply[8..]);
        Ok(data)
    };
    let profile = bytes(PROFILE, 1)?[0];
    let Some(base) = BASES.get(usize::from(profile)).copied() else {
        return Ok(None);
    };
    let [count, _, stage, ..] = bytes(base, 4)?;
    if !(1..=MOST_STAGES).contains(&count) || stage >= count {
        return Ok(None);
    }
    let rate = bytes(RATE + 2 * u16::from(profile), 2)?;
    let mut stages = Vec::new();
    for at in 0..u16::from(count) {
        let data = bytes(base + 4 + 6 * at, 6)?;
        stages.push([data[1], data[2]]);
    }
    Ok(Some(Memory {
        profile,
        count,
        stage,
        rate: [rate[0], rate[1]],
        stages,
    }))
}

fn stages(memory: &Memory) -> Option<Vec<[u16; 2]>> {
    (memory.stages.iter())
        .map(|[code, range]| dpi(*code, *range).map(|one| [one; 2]))
        .collect()
}

pub fn state(memory: &Memory) -> State {
    let mut dials = BTreeMap::new();
    if let Some((hz, _)) = RATES.iter().find(|(_, code)| *code == memory.rate[0]) {
        dials.insert(Dial::Rate, *hz);
    }
    let stages = stages(memory).unwrap_or_default();
    if !stages.is_empty() {
        dials.insert(Dial::Stage, u16::from(memory.stage) + 1);
    }
    State {
        name: "UtechSmart Venus MMO".into(),
        on_cable: true,
        profile: memory.profile + 1,
        dials,
        choices: [(Dial::Rate, RATES.map(|(hz, _)| hz).to_vec())].into(),
        dpi: (200, TOP.0),
        dpi_step: 100,
        most_stages: stages.len(),
        same_stages: true,
        stages,
        ..Default::default()
    }
}

/// The packets of a change. Only the rate needs a session, and its last packet
/// closes it: send that one whatever happens before.
pub fn tell(change: &Change, memory: &Memory) -> Option<Vec<Frame>> {
    let base = *BASES.get(usize::from(memory.profile))?;
    match change {
        Change::Dial(Dial::Rate, value) => {
            let (_, code) = RATES.iter().find(|(hz, _)| hz == value)?;
            let at = RATE + 2 * u16::from(memory.profile);
            Some(vec![
                redragon::open(),
                redragon::put(at, &[*code, memory.rate[1]]),
                redragon::commit(0x08),
                redragon::close(),
            ])
        }
        Change::Dial(Dial::Stage, value) => {
            let at = u8::try_from(value.checked_sub(1)?).ok()?;
            (at < memory.count).then(|| vec![redragon::put(base + 2, &[at])])
        }
        Change::Stages(wanted) => {
            let now = stages(memory)?;
            if wanted.len() != now.len() {
                return None;
            }
            let mut all = Vec::new();
            for (at, (stage, old)) in (0..).zip(wanted.iter().zip(&now)) {
                if stage == old {
                    continue;
                }
                if stage[0] != stage[1] {
                    return None;
                }
                let (code, range) = code(stage[0])?;
                all.push(redragon::put(base + 5 + 6 * at, &[code, range]));
            }
            Some(all)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(Vec<u8>);

    impl Fake {
        fn new() -> Self {
            let mut all = vec![0; 0x400];
            all[usize::from(PROFILE)] = 1;
            all[usize::from(RATE) + 2..][..2].copy_from_slice(&[1, 0x44]);
            all[0x100..0x104].copy_from_slice(&[5, 0, 1, 0]);
            for at in 0..5 {
                all[0x104 + 6 * at..][..3].copy_from_slice(&[1, 18, 0]);
            }
            Fake(all)
        }

        fn memory(&self) -> Memory {
            let say = |asked: &Frame| -> Result<Frame, ()> {
                let at = usize::from(u16::from_le_bytes([asked[2], asked[3]]));
                let len = usize::from(asked[4]);
                let mut reply = *asked;
                reply[1] = 8;
                reply[3] = 0x60 + asked[3];
                reply[6..8].copy_from_slice(&[0xfa, 0xfa]);
                reply[8..8 + len].copy_from_slice(&self.0[at..at + len]);
                assert_eq!(answer(asked, &reply), Answer::Yes);
                Ok(reply)
            };
            memory(say).unwrap().unwrap()
        }

        fn tell(&mut self, change: &Change) -> Option<()> {
            for packet in tell(change, &self.memory())? {
                let at = u16::from_le_bytes([packet[2], packet[3]]);
                match packet[1] {
                    0xf5 => assert!(packet[2] < 2),
                    0xf1 => assert_eq!(packet[2..4], [2, 8]),
                    0xf3 => {
                        let len = usize::from(packet[4]);
                        let rate = (RATE..RATE + 10).contains(&at) && len == 2;
                        let stage = BASES.iter().any(|base| at == base + 2) && len == 1;
                        let dpi = BASES
                            .iter()
                            .any(|base| (0..10).any(|one| at == base + 5 + 6 * one) && len == 2);
                        assert!(rate || stage || dpi);
                        self.0[usize::from(at)..][..len].copy_from_slice(&packet[8..8 + len]);
                    }
                    other => panic!("{other:#x}"),
                }
            }
            Some(())
        }
    }

    #[test]
    fn it_says_back_what_it_was_told() {
        let mut mouse = Fake::new();
        for (hz, _) in RATES {
            mouse.tell(&Change::Dial(Dial::Rate, hz)).unwrap();
            assert_eq!(state(&mouse.memory()).dials[&Dial::Rate], hz);
        }
        assert_eq!(mouse.0[usize::from(RATE) + 3], 0x44);
        for stage in 1..=5 {
            mouse.tell(&Change::Dial(Dial::Stage, stage)).unwrap();
            assert_eq!(state(&mouse.memory()).dials[&Dial::Stage], stage);
        }
        let all: Vec<u16> = (200..=TOP.0)
            .step_by(100)
            .filter(|dpi| code(*dpi).is_some())
            .collect();
        assert!(all.contains(&12_600) && all.contains(&16_400));
        for one in all {
            let mut stages = state(&mouse.memory()).stages;
            stages[4] = [one; 2];
            mouse.tell(&Change::Stages(stages.clone())).unwrap();
            assert_eq!(state(&mouse.memory()).stages, stages);
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let mouse = Fake::new();
        let memory = mouse.memory();
        let mut wrong = state(&memory).stages;
        wrong[0] = [16_200; 2];
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 6),
            Change::Dial(Dial::LiftOff, 10),
            Change::Stages(wrong),
            Change::Stages(vec![[800; 2]]),
        ] {
            assert_eq!(tell(&change, &memory), None, "{change:?}");
        }
        assert!(crate::redragon::find(VENDOR, PRODUCT).is_none());
        assert!(crate::compx::find(VENDOR, PRODUCT).is_none());
        assert!(crate::xvi::find(VENDOR, PRODUCT).is_none());
    }
}
