//! VAXEE's wireless mice, on a cable or on their receiver. Nobody has tried
//! one with this app yet.
//!
//! Left out on purpose: the lift-off, whose millimeters are not known.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, State};

/// A packet, the number of the report first.
pub type Packet = [u8; 64];
pub const VENDOR: u16 = 0x3057;
pub const USAGE: (u16, u16) = (0xff05, 1);
const RECEIVERS: [u16; 5] = [0x0005, 0x1001, 0x1002, 0x2001, 0x2002];
/// Those that go over 1000 Hz.
const FAST: [u16; 3] = [0x1002, 0x2001, 0x2002];
/// Those that keep performance mode and motion sync in two bytes.
const APART: [u16; 3] = [0x2002, 0x1014, 0x1015];
const MODELS: [(u16, &str); 13] = [
    (0x1003, "XE Wireless"),
    (0x1004, "NP-01S Wireless"),
    (0x1005, "AX Wireless"),
    (0x1006, "NP-01 Wireless"),
    (0x1007, "XE-S Wireless"),
    (0x1008, "XE-S-L Wireless"),
    (0x1009, "x Ninjutso Sora"),
    (0x1010, "E1 Wireless"),
    (0x1011, "NP-01S V2 Wireless"),
    (0x1012, "XE V2 Wireless"),
    (0x1013, "NP-01S Ergo Wireless"),
    (0x1014, "NP-01S V3 Wireless"),
    (0x1015, "NP-01 Ergo Wireless"),
];

const STAGE: u8 = 0x02;
const DPI: u8 = 0x04;
const DEBOUNCE: u8 = 0x05;
const RATE: u8 = 0x07;
const TRACKING: u8 = 0x08;
const MODEL: u8 = 0x0a;
const BATTERY: u8 = 0x0b;
const CHARGING: u8 = 0x10;

const STAGES: u8 = 4;
const RANGE: (u16, u16, u16) = (100, 26_000, 50);
const RATES: [(u16, u8); 4] = [(500, 1), (1000, 2), (2000, 3), (4000, 4)];
/// Each wait of the buttons and the byte that says it.
const WAITS: [(u16, u8); 5] = [(0, 5), (2, 1), (3, 2), (4, 3), (8, 4)];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.into_iter().map(|(_, name)| ("VAXEE", name))
}

/// Whether this product, on USB, is one of these mice or a receiver of theirs.
pub fn known(product: u16) -> bool {
    RECEIVERS.contains(&product) || model(product).is_some()
}

pub fn on_cable(product: u16) -> bool {
    !RECEIVERS.contains(&product)
}

fn model(number: u16) -> Option<&'static str> {
    let found = MODELS.iter().find(|(one, _)| *one == number);
    found.map(|(_, name)| *name)
}

fn packet(what: u8, write: bool, length: u8, bytes: &[u8]) -> Packet {
    let mut packet = [0; 64];
    packet[..5].copy_from_slice(&[0x0e, 0xa5, what, if write { 2 } else { 1 }, length]);
    for (to, byte) in packet[5..].iter_mut().zip(bytes) {
        *to = *byte;
    }
    packet
}

fn ask(what: u8, length: u8) -> Packet {
    packet(what, false, length, &[])
}

fn write(what: u8, bytes: &[u8]) -> Packet {
    packet(what, true, bytes.len() as u8, bytes)
}

/// Whether this is the answer to a packet that asks.
pub fn answers(sent: &Packet, heard: &Packet) -> bool {
    let whole = heard[..4] == sent[..4] && heard[4] >= sent[4];
    // The answer about a DPI step says which one it is.
    whole && (sent[2] != DPI || heard[5] == sent[5])
}

pub fn ask_model() -> Packet {
    ask(MODEL, 2)
}

/// The mouse's name, when it's one of those known.
pub fn name(heard: &Packet) -> Option<String> {
    let name = model(u16::from_le_bytes([heard[5], heard[6]]))?;
    Some(format!("VAXEE {name}"))
}

pub fn ask_battery() -> [Packet; 2] {
    [ask(BATTERY, 1), ask(CHARGING, 1)]
}

pub fn battery(steps: &Packet, charging: &Packet) -> Option<Battery> {
    (steps[5] <= 20).then(|| Battery {
        percent: steps[5] * 5,
        charging: charging[5] != 0,
    })
}

/// What the mouse has inside, each part as its answer says it.
#[derive(Debug, Clone, PartialEq)]
pub struct Memory {
    product: u16,
    stage: u8,
    stages: [u16; STAGES as usize],
    rate: u8,
    debounce: Option<u8>,
    /// Performance mode and motion sync.
    tracking: Option<[bool; 2]>,
}

impl Memory {
    /// Reads it with `say`, which gives the answer to a packet. `Ok(None)`
    /// when an answer makes no sense.
    pub fn read<E>(
        product: u16,
        say: impl Fn(&Packet) -> Result<Packet, E>,
    ) -> Result<Option<Self>, E> {
        let stage = say(&ask(STAGE, 1))?[5];
        let mut stages = [0; STAGES as usize];
        for (at, dpi) in (1..).zip(&mut stages) {
            let heard = say(&packet(DPI, false, 3, &[at]))?;
            *dpi = u16::from_le_bytes([heard[6], heard[7]]);
        }
        let rate = say(&ask(RATE, 1))?[5];
        let fine = (1..=STAGES).contains(&stage)
            && stages.iter().all(|dpi| (RANGE.0..=RANGE.1).contains(dpi));
        let two = APART.contains(&product);
        let tracking = say(&ask(TRACKING, if two { 2 } else { 1 })).ok();
        let tracking = tracking.and_then(|heard| match (two, heard[5], heard[6]) {
            (true, fast @ 0..=1, sync @ 0..=1) => Some([fast == 1, sync == 1]),
            (false, both @ 1..=4, _) => Some([both % 2 == 1, both > 2]),
            _ => None,
        });
        Ok(fine.then_some(Self {
            product,
            stage,
            stages,
            rate,
            debounce: say(&ask(DEBOUNCE, 1)).ok().map(|heard| heard[5]),
            tracking,
        }))
    }

    /// The fast rates go only with performance mode.
    fn rates(&self) -> impl Iterator<Item = &'static (u16, u8)> {
        let fast = FAST.contains(&self.product) && self.tracking.is_some_and(|[fast, _]| fast);
        (RATES.iter()).filter(move |(hz, _)| fast || *hz <= 1000)
    }

    pub fn state(&self, name: &str) -> State {
        let mut state = State {
            name: name.into(),
            on_cable: on_cable(self.product),
            stages: self.stages.map(|dpi| [dpi; 2]).to_vec(),
            dials: [(Dial::Stage, u16::from(self.stage))].into(),
            choices: BTreeMap::new(),
            dpi: (RANGE.0, RANGE.1),
            dpi_step: RANGE.2,
            most_stages: usize::from(STAGES),
            same_stages: true,
            ..Default::default()
        };
        if let Some((hz, _)) = self.rates().find(|(_, byte)| *byte == self.rate) {
            state.dials.insert(Dial::Rate, *hz);
            let all = self.rates().map(|(hz, _)| *hz).collect();
            state.choices.insert(Dial::Rate, all);
        }
        let wait = WAITS.iter().find(|(_, byte)| Some(*byte) == self.debounce);
        if let Some((wait, _)) = wait {
            state.dials.insert(Dial::Debounce, *wait);
            let all = WAITS.map(|(wait, _)| wait).to_vec();
            state.choices.insert(Dial::Debounce, all);
        }
        if let Some([fast, sync]) = self.tracking {
            state.dials.insert(Dial::MotionSync, sync.into());
            // On its cable the mouse has no other mode.
            if !on_cable(self.product) {
                state.dials.insert(Dial::Performance, fast.into());
            }
        }
        state
    }

    /// The packets that make the change, or `None` when it can't be made.
    pub fn tell(&self, change: &Change) -> Option<Vec<Packet>> {
        let one = |what, byte| Some(vec![write(what, &[byte])]);
        match change {
            Change::Dial(Dial::Stage, step) if (1..=u16::from(STAGES)).contains(step) => {
                one(STAGE, *step as u8)
            }
            Change::Dial(Dial::Rate, hz) => one(RATE, self.rates().find(|(rate, _)| rate == hz)?.1),
            Change::Dial(Dial::Debounce, wait) => {
                self.debounce?;
                one(DEBOUNCE, WAITS.iter().find(|(one, _)| one == wait)?.1)
            }
            Change::Dial(dial @ (Dial::MotionSync | Dial::Performance), on @ 0..=1) => {
                let [mut fast, mut sync] = self.tracking?;
                if *dial == Dial::MotionSync {
                    sync = *on == 1;
                } else {
                    let slow = self.rate <= 2;
                    if on_cable(self.product) || (*on == 0 && !slow) {
                        return None;
                    }
                    fast = *on == 1;
                }
                if APART.contains(&self.product) {
                    return Some(vec![write(TRACKING, &[fast.into(), sync.into()])]);
                }
                let mode = if fast { 1 } else { 2 };
                one(TRACKING, mode + if sync { 2 } else { 0 })
            }
            Change::Stages(stages) if stages.len() == self.stages.len() => {
                let mut packets = Vec::new();
                for ((at, now), &[x, y]) in (1..).zip(self.stages).zip(stages) {
                    if [x, y] == [now; 2] {
                        continue;
                    }
                    if x != y || !(RANGE.0..=RANGE.1).contains(&x) || !x.is_multiple_of(RANGE.2) {
                        return None;
                    }
                    let [low, high] = x.to_le_bytes();
                    packets.push(write(DPI, &[at, low, high]));
                    // The sensor takes it when the step is chosen again.
                    if at == self.stage {
                        packets.push(write(STAGE, &[at]));
                    }
                }
                Some(packets)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    fn new(product: u16) -> Memory {
        Memory {
            product,
            stage: 2,
            stages: [400, 800, 1600, 3201],
            rate: 2,
            debounce: Some(3),
            tracking: Some([true, false]),
        }
    }

    /// The mouse's own answer to a packet that asks.
    fn say(mouse: &Memory, sent: &Packet) -> Packet {
        let mut heard = *sent;
        let [fast, sync] = mouse.tracking.unwrap();
        match sent[2] {
            STAGE => heard[5] = mouse.stage,
            DPI => {
                let dpi = mouse.stages[usize::from(sent[5]) - 1];
                heard[6..8].copy_from_slice(&dpi.to_le_bytes());
            }
            RATE => heard[5] = mouse.rate,
            DEBOUNCE => heard[5] = mouse.debounce.unwrap(),
            TRACKING if sent[4] == 2 => heard[5..7].copy_from_slice(&[fast.into(), sync.into()]),
            TRACKING => heard[5] = [[2, 4], [1, 3]][usize::from(fast)][usize::from(sync)],
            _ => panic!("{sent:x?}"),
        }
        heard
    }

    fn take(mouse: &mut Memory, told: &Packet) {
        assert_eq!((told[0], told[1], told[3]), (0x0e, 0xa5, 2));
        match told[2] {
            STAGE => mouse.stage = told[5],
            DPI => {
                mouse.stages[usize::from(told[5]) - 1] = u16::from_le_bytes([told[6], told[7]]);
            }
            RATE => mouse.rate = told[5],
            DEBOUNCE => mouse.debounce = Some(told[5]),
            TRACKING if told[4] == 2 => mouse.tracking = Some([told[5] == 1, told[6] == 1]),
            TRACKING => mouse.tracking = Some([told[5] % 2 == 1, told[5] > 2]),
            _ => panic!("{told:x?}"),
        }
    }

    fn heard(mouse: &Memory) -> Memory {
        let read = Memory::read(mouse.product, |sent| Ok::<_, ()>(say(mouse, sent)));
        read.unwrap().unwrap()
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for product in RECEIVERS.into_iter().chain(MODELS.map(|(one, _)| one)) {
            let mouse = new(product);
            assert_eq!(heard(&mouse), mouse);
            let state = mouse.state("");
            let mut wanted = vec![Change::Stages(vec![
                [100; 2],
                [26_000; 2],
                [50 * 9; 2],
                [3201; 2],
            ])];
            for dial in state.dials.keys() {
                let own = state.choices.get(dial).cloned();
                let values = own.unwrap_or(if *dial == Dial::Stage {
                    vec![1, 2, 3, 4]
                } else {
                    vec![0, 1]
                });
                wanted.extend(values.into_iter().map(|value| Change::Dial(*dial, value)));
            }
            for change in wanted {
                let mut mouse = mouse.clone();
                for packet in mouse.tell(&change).unwrap() {
                    take(&mut mouse, &packet);
                }
                assert_eq!(change.before(&heard(&mouse).state("")), Some(change));
            }
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let mouse = new(0x1002);
        let far = |dpi: u16| Change::Stages(vec![[dpi; 2], [800; 2], [1600; 2], [3201; 2]]);
        for change in [
            Change::Dial(Dial::Stage, 0),
            Change::Dial(Dial::Stage, 5),
            Change::Dial(Dial::Rate, 8000),
            Change::Dial(Dial::Debounce, 1),
            Change::Dial(Dial::Sleep, NEVER),
            far(50),
            far(26_050),
            far(425),
            Change::Stages(vec![[800; 2]; 3]),
        ] {
            assert_eq!(mouse.tell(&change), None, "{change:?}");
        }
        // The fast rates and the calm mode don't go together.
        let fast = Memory {
            rate: 4,
            ..new(0x1002)
        };
        assert_eq!(fast.tell(&Change::Dial(Dial::Performance, 0)), None);
        let calm = Memory {
            tracking: Some([false, false]),
            ..new(0x1002)
        };
        assert_eq!(calm.tell(&Change::Dial(Dial::Rate, 4000)), None);
        assert_eq!(new(0x1003).tell(&Change::Dial(Dial::Rate, 2000)), None);
        assert_eq!(new(0x1003).tell(&Change::Dial(Dial::Performance, 0)), None);
    }

    #[test]
    fn an_answer_belongs_to_its_own_packet() {
        let asked = packet(DPI, false, 3, &[2]);
        assert!(answers(&asked, &packet(DPI, false, 3, &[2, 0x88, 0x13])));
        assert!(!answers(&asked, &packet(DPI, false, 3, &[1, 0x88, 0x13])));
        assert!(!answers(&asked, &packet(RATE, false, 1, &[2])));
        assert!(!answers(&asked, &packet(DPI, true, 3, &[2, 0x88, 0x13])));
        assert_eq!(
            name(&packet(MODEL, false, 2, &[0x10, 0x10])).unwrap(),
            "VAXEE E1 Wireless"
        );
        assert_eq!(name(&packet(MODEL, false, 2, &[0, 0x10])), None);
    }
}
