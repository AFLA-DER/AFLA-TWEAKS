//! MCHOSE's A7 and L7 mice of the first "M HUB" protocol. Nobody has tried one
//! with this app yet.
//!
//! Every byte that is spelled out goes inverted, both ways. The settings are
//! one block: it is read, one thing in it changed, and all of it sent back.
//!
//! Left out on purpose: the three performance modes, the angle tuning, the
//! profile switch, buttons and macros, and the newer V3 mice, which speak
//! something else.

use std::collections::BTreeMap;

use crate::mouse::{Answer, Battery, Change, Dial, NEVER, State};

pub const USAGE: (u16, u16) = (0xff01, 1);
/// A feature report, its number first.
pub const LENGTH: usize = 65;
pub type Report = [u8; LENGTH];

const OWN: u16 = 0x3837;
/// The id of the maker of the chip, which some of them keep.
const CHIP: u16 = 0x5253;

const SHORT: u8 = 0x11;
const LONG: u8 = 0x12;
const BATTERY: u8 = 0x06;
const CONFIG: u8 = 0x67;
const WRITE_CONFIG: u8 = 0x57;
const WRITE_DPI: u8 = 0x40;
const SET_SLEEP: u8 = 0x0a;
const PERFORMANCE: u8 = 0x42;

/// The DPI steps a mouse keeps.
const STAGES: usize = 6;
const DPI_LEAST: u16 = 50;
const DPI_STEP: u16 = 50;
const RATES: [u16; 6] = [125, 500, 1000, 2000, 4000, 8000];
const DEBOUNCE_MOST: u8 = 20;
const SLEEPS: [u16; 7] = [60, 120, 180, 300, 600, 1800, NEVER];

// Places in the config block.
const WIRED: usize = 1;
const WIRELESS: usize = 2;
const TABLE: usize = 4;
const COUNT: usize = 16;
const SENSOR: usize = 17;
const DEBOUNCE: usize = 18;
const SLEEP: usize = 19;
const TABLE_Y: usize = 51;
/// The block, after the number of the report and the command.
pub const BLOCK: usize = LENGTH - 2;
pub type Block = [u8; BLOCK];

const RIPPLE: u8 = 0x04;
const LINE: u8 = 0x08;
const SYNC: u8 = 0x10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    /// The number the mouse says in its battery answer.
    product: u16,
    /// Its own numbers on the cable.
    cable: &'static [(u16, u16)],
    dpi_most: u16,
    /// The lift-off heights, and the number of the first; empty where the
    /// numbers are not certain.
    lifts: &'static [u16],
    first_lift: u8,
    /// The L7 Ultra: DPI across and up, written by a command of its own.
    two_axes: bool,
}

const A7: Model = Model {
    name: "",
    product: 0,
    cable: &[],
    dpi_most: 42_000,
    lifts: &[7, 10, 20],
    first_lift: 0,
    two_axes: false,
};
const PRO: Model = Model {
    dpi_most: 26_000,
    lifts: &[10, 20],
    ..A7
};

const fn of(like: Model, name: &'static str, product: u16, cable: &'static [(u16, u16)]) -> Model {
    Model {
        name,
        product,
        cable,
        ..like
    }
}

pub const MODELS: &[Model] = &[
    Model {
        first_lift: 1,
        ..of(PRO, "A7 V2 Pro", 0x4018, &[(OWN, 0x4018)])
    },
    Model {
        lifts: &[],
        ..of(PRO, "A7 V2 Pro+", 0x4023, &[(OWN, 0x4023)])
    },
    of(A7, "A7 V2 Ultra", 0x4019, &[(OWN, 0x4019)]),
    of(A7, "A7 V2 Ultra+", 0x4021, &[(OWN, 0x4021)]),
    of(A7, "A7 Ultra", 0x1011, &[(CHIP, 0x1011), (CHIP, 0x0011)]),
    Model {
        lifts: &[],
        ..of(PRO, "L7 Pro", 0x00b0, &[])
    },
    Model {
        first_lift: 1,
        ..of(PRO, "L7 Pro+", 0x4015, &[(OWN, 0x4015)])
    },
    Model {
        two_axes: true,
        ..of(A7, "L7 Ultra", 0x00b1, &[(CHIP, 0x00b1)])
    },
    Model {
        two_axes: true,
        ..of(A7, "L7 Ultra+", 0x4016, &[(OWN, 0x4016)])
    },
];

/// Each receiver, and whether it is the Bluetooth link.
const RECEIVERS: &[(u16, u16, bool)] = &[
    (OWN, 0x100b, false),
    (OWN, 0x100a, true),
    (CHIP, 0x1020, false),
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| ("MCHOSE", model.name))
}

/// What a part of this PC is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Mouse(Mouse),
    /// The mouse says who it is in its battery answer.
    Receiver {
        bluetooth: bool,
    },
}

pub fn find(vendor: u16, product: u16) -> Option<Found> {
    let cable = |model: &&Model| model.cable.contains(&(vendor, product));
    if let Some(model) = MODELS.iter().find(cable) {
        return Some(Found::Mouse(Mouse {
            model,
            on_cable: true,
            bluetooth: false,
        }));
    }
    let receiver = |one: &&(u16, u16, bool)| (one.0, one.1) == (vendor, product);
    let (.., bluetooth) = *RECEIVERS.iter().find(receiver)?;
    Some(Found::Receiver { bluetooth })
}

/// The mouse behind a receiver, from the battery answer.
pub fn behind(bluetooth: bool, battery: &Block) -> Option<Mouse> {
    let product = u16::from_le_bytes([battery[2], battery[3]]);
    Some(Mouse {
        model: MODELS.iter().find(|model| model.product == product)?,
        on_cable: false,
        bluetooth,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    pub report: Report,
}

impl Packet {
    /// The first `spelled` places of the body are inverted, the rest is zero.
    fn new(id: u8, command: u8, args: &[u8], spelled: usize) -> Packet {
        let mut report = [0; LENGTH];
        report[0] = id;
        report[1] = !command;
        for (at, byte) in report.iter_mut().enumerate().take(spelled + 1).skip(2) {
            *byte = !args.get(at - 2).copied().unwrap_or(0);
        }
        Packet { report }
    }

    fn short(command: u8, args: &[u8]) -> Packet {
        Packet::new(SHORT, command, args, 20)
    }

    fn long(command: u8, args: &[u8]) -> Packet {
        Packet::new(LONG, command, args, LENGTH - 1)
    }

    pub fn answer(&self, heard: &Report) -> Answer {
        if heard[..2] != self.report[..2] {
            return Answer::Other;
        }
        let block = block(heard);
        // An echo with nothing in it: the mouse did not answer the receiver.
        if block[..19].iter().all(|byte| *byte == 0) {
            return Answer::Asleep;
        }
        let fine = match !self.report[1] {
            BATTERY => {
                let vendor = u16::from_le_bytes([block[0], block[1]]);
                (vendor == OWN || vendor == CHIP) && block[9] <= 100
            }
            CONFIG => {
                let first = u16::from_le_bytes([block[TABLE], block[TABLE + 1]]);
                (DPI_LEAST..=50_000).contains(&first) && usize::from(block[0]) < 3
            }
            _ => true,
        };
        if fine { Answer::Yes } else { Answer::Other }
    }
}

/// An answer with its number and command left out, the right way round.
pub fn block(heard: &Report) -> Block {
    std::array::from_fn(|at| !heard[at + 2])
}

pub fn ask_battery() -> Packet {
    Packet::short(BATTERY, &[])
}

pub fn ask_config() -> Packet {
    Packet::long(CONFIG, &[])
}

/// Whether two reads of the block say the same. Bytes after what means
/// something are left over from other answers.
pub fn same(one: &Block, two: &Block) -> bool {
    one[..=SLEEP] == two[..=SLEEP] && one[TABLE_Y..] == two[TABLE_Y..]
}

fn word(block: &Block, at: usize) -> u16 {
    u16::from_le_bytes([block[at], block[at + 1]])
}

impl Mouse {
    pub fn name(&self) -> String {
        format!("MCHOSE {}", self.model.name)
    }

    fn rates(&self) -> &'static [u16] {
        if self.bluetooth { &RATES[..3] } else { &RATES }
    }

    /// The byte with the rate and the DPI step of the link in use.
    fn link(&self) -> usize {
        if self.on_cable { WIRED } else { WIRELESS }
    }

    /// `None` when the mouse is not linked to its receiver.
    pub fn battery(&self, battery: &Block) -> Option<Battery> {
        let linked = self.on_cable || !self.model.two_axes || battery[8] & 0x08 != 0;
        linked.then_some(Battery {
            percent: battery[9].min(100),
            charging: battery[10] != 0,
        })
    }

    /// How many steps the block says are on, where that agrees with the step
    /// in use.
    fn count(&self, block: &Block) -> Option<usize> {
        let count = usize::from(block[COUNT]);
        let active = usize::from(block[self.link()] & 0x0f);
        ((1..=STAGES).contains(&count) && active < count).then_some(count)
    }

    fn stages(&self, block: &Block) -> Vec<[u16; 2]> {
        (0..self.count(block).unwrap_or(STAGES))
            .map(|at| {
                let x = word(block, TABLE + at * 2);
                let y = match self.model.two_axes {
                    true => word(block, TABLE_Y + at * 2),
                    false => x,
                };
                [x, y]
            })
            .collect()
    }

    fn lift(&self, block: &Block) -> Option<u16> {
        let at = (block[SENSOR] & 0x03).checked_sub(self.model.first_lift)?;
        self.model.lifts.get(usize::from(at)).copied()
    }

    pub fn state(&self, block: &Block, battery: Option<&Block>) -> State {
        let link = block[self.link()];
        let switch = |bit: u8| u16::from(block[SENSOR] & bit != 0);
        let mut dials = BTreeMap::from([
            (Dial::Stage, u16::from(link & 0x0f) + 1),
            (Dial::AngleSnap, switch(LINE)),
            (Dial::MotionSync, switch(SYNC)),
            (Dial::Ripple, switch(RIPPLE)),
            (Dial::Sleep, sleep_seconds(block[SLEEP])),
        ]);
        if let Some(rate) = self.rates().get(usize::from(link >> 4)) {
            dials.insert(Dial::Rate, *rate);
        }
        if block[DEBOUNCE] <= DEBOUNCE_MOST {
            dials.insert(Dial::Debounce, block[DEBOUNCE].into());
        }
        if let Some(lift) = self.lift(block) {
            dials.insert(Dial::LiftOff, lift);
        }
        State {
            name: self.name(),
            on_cable: self.on_cable,
            battery: battery.and_then(|battery| self.battery(battery)),
            profile: block[0] + 1,
            dials,
            stages: self.stages(block),
            choices: [
                (Dial::Rate, self.rates().to_vec()),
                (Dial::Debounce, (0..=DEBOUNCE_MOST.into()).collect()),
                (Dial::Sleep, SLEEPS.to_vec()),
                (Dial::LiftOff, self.model.lifts.to_vec()),
            ]
            .into(),
            dpi: (DPI_LEAST, self.model.dpi_most),
            dpi_step: DPI_STEP,
            most_stages: STAGES,
            same_stages: self.count(block).is_none(),
            ..Default::default()
        }
    }

    /// The packet that makes this change to the block just read. `None` for
    /// what this mouse doesn't have.
    pub fn tell(&self, change: &Change, block: &Block) -> Option<Packet> {
        match change {
            Change::Colors(_) => None,
            Change::Stages(stages) => self.tell_stages(stages, block),
            Change::Dial(dial, value) => self.tell_dial(*dial, *value, block),
        }
    }

    fn tell_dial(&self, dial: Dial, value: u16, block: &Block) -> Option<Packet> {
        let link = self.link();
        let mut new = *block;
        match dial {
            Dial::Rate => {
                let at = self.rates().iter().position(|rate| *rate == value)?;
                new[link] = (at as u8) << 4 | new[link] & 0x0f;
            }
            Dial::Stage => {
                let at = value.checked_sub(1).map(usize::from)?;
                if at >= self.count(block).unwrap_or(STAGES) {
                    return None;
                }
                new[link] = new[link] & 0xf0 | at as u8;
                if self.model.two_axes {
                    return Some(self.dpi_packet(&new));
                }
            }
            Dial::Debounce => {
                new[DEBOUNCE] = u8::try_from(value)
                    .ok()
                    .filter(|one| *one <= DEBOUNCE_MOST)?;
            }
            Dial::Sleep => {
                let minutes = match value {
                    NEVER => 0,
                    _ => (SLEEPS.contains(&value)).then_some((value / 60) as u8)?,
                };
                let args = [u8::from(minutes > 0), minutes];
                return Some(Packet::short(SET_SLEEP, &args));
            }
            Dial::LiftOff | Dial::AngleSnap | Dial::MotionSync | Dial::Ripple => {
                return self.performance(dial, value, block);
            }
            _ => return None,
        }
        Some(Packet::long(WRITE_CONFIG, &new))
    }

    /// One command for lift-off and switches: the lift-off always goes, and a
    /// switch at 0 is left as it is.
    fn performance(&self, dial: Dial, value: u16, block: &Block) -> Option<Packet> {
        // lift-off, ripple, straight lines, motion sync.
        let mut args = [block[SENSOR] & 0x03, 0, 0, 0];
        let switch = || match value {
            0 => Some(2),
            1 => Some(1),
            _ => None,
        };
        match dial {
            Dial::LiftOff => {
                let at = self.model.lifts.iter().position(|one| *one == value)?;
                args[0] = self.model.first_lift + at as u8;
            }
            Dial::Ripple => args[1] = switch()?,
            Dial::AngleSnap => args[2] = switch()?,
            Dial::MotionSync => args[3] = switch()?,
            _ => return None,
        }
        Some(Packet::short(PERFORMANCE, &args))
    }

    fn tell_stages(&self, stages: &[[u16; 2]], block: &Block) -> Option<Packet> {
        let counted = self.count(block);
        let active = usize::from(block[self.link()] & 0x0f);
        let fits = match counted {
            Some(_) => (1..=STAGES).contains(&stages.len()) && active < stages.len(),
            None => stages.len() == STAGES,
        };
        let good = |dpi: &u16| {
            (DPI_LEAST..=self.model.dpi_most).contains(dpi) && dpi.is_multiple_of(DPI_STEP)
        };
        let all_good = stages.iter().enumerate().all(|(at, [x, y])| {
            // A step that stays as it was may hold what it likes.
            let kept = self.stages(block).get(at) == Some(&[*x, *y]);
            kept || good(x) && good(y) && (self.model.two_axes || x == y)
        });
        if !fits || !all_good {
            return None;
        }
        let mut new = *block;
        for (at, [x, y]) in stages.iter().enumerate() {
            new[TABLE + at * 2..][..2].copy_from_slice(&x.to_le_bytes());
            if self.model.two_axes {
                new[TABLE_Y + at * 2..][..2].copy_from_slice(&y.to_le_bytes());
            }
        }
        if counted.is_some() {
            new[COUNT] = stages.len() as u8;
        }
        Some(match self.model.two_axes {
            true => self.dpi_packet(&new),
            false => Packet::long(WRITE_CONFIG, &new),
        })
    }

    /// The L7 Ultra's DPI command, made from a whole block. The step in use of
    /// both links goes with it.
    fn dpi_packet(&self, block: &Block) -> Packet {
        let mut args = vec![block[WIRED] & 0x0f, block[WIRELESS] & 0x0f, block[3]];
        args.extend(&block[TABLE..COUNT]);
        args.extend([block[COUNT], 0xff]);
        args.extend(&block[TABLE_Y..TABLE_Y + STAGES * 2]);
        Packet::long(WRITE_DPI, &args)
    }
}

/// A mouse and how it is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub model: &'static Model,
    pub on_cable: bool,
    bluetooth: bool,
}

fn sleep_seconds(minutes: u8) -> u16 {
    match minutes {
        0 => NEVER,
        _ => u16::from(minutes) * 60,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn mice() -> impl Iterator<Item = Mouse> {
        MODELS.iter().flat_map(|model| {
            [true, false].map(|on_cable| Mouse {
                model,
                on_cable,
                bluetooth: false,
            })
        })
    }

    fn memory() -> Block {
        let mut block = [0; BLOCK];
        block[WIRED] = 0x21;
        block[WIRELESS] = 0x21;
        for at in 0..STAGES {
            let dpi = (400 * (at as u16 + 1)).to_le_bytes();
            block[TABLE + at * 2..][..2].copy_from_slice(&dpi);
            block[TABLE_Y + at * 2..][..2].copy_from_slice(&dpi);
        }
        block[COUNT] = 4;
        block[SENSOR] = 0xa1;
        block[DEBOUNCE] = 4;
        block[SLEEP] = 5;
        block
    }

    /// What the mouse does with a packet.
    fn take(block: &mut Block, packet: &Packet) {
        let body: Vec<u8> = packet.report[2..].iter().map(|byte| !byte).collect();
        match !packet.report[1] {
            WRITE_CONFIG => block.copy_from_slice(&body),
            SET_SLEEP => block[SLEEP] = body[1],
            WRITE_DPI => {
                block[WIRED] = block[WIRED] & 0xf0 | body[0];
                block[WIRELESS] = block[WIRELESS] & 0xf0 | body[1];
                block[TABLE..COUNT].copy_from_slice(&body[3..15]);
                block[COUNT] = body[15];
                block[TABLE_Y..TABLE_Y + 12].copy_from_slice(&body[17..29]);
            }
            PERFORMANCE => {
                let mut sensor = block[SENSOR] & !0x03 | body[0];
                for (bit, say) in [(RIPPLE, body[1]), (LINE, body[2]), (SYNC, body[3])] {
                    match say {
                        1 => sensor |= bit,
                        2 => sensor &= !bit,
                        _ => {}
                    }
                }
                block[SENSOR] = sensor;
            }
            command => panic!("{command:02x}"),
        }
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for mouse in mice() {
            let mut block = memory();
            let start = mouse.state(&block, None);
            for dial in Dial::ALL {
                if !start.dials.contains_key(&dial) && dial != Dial::LiftOff {
                    continue;
                }
                let all = match start.choices(dial) {
                    [] if dial == Dial::Stage => vec![1, 2, 3, 4],
                    [] if dial == Dial::LiftOff => vec![],
                    [] => vec![0, 1],
                    all => all.to_vec(),
                };
                for value in all {
                    let change = Change::Dial(dial, value);
                    let packet = mouse.tell(&change, &block).unwrap();
                    take(&mut block, &packet);
                    let state = mouse.state(&block, None);
                    assert_eq!(state.dials.get(&dial), Some(&value), "{dial:?}");
                }
                let first = Change::Dial(Dial::Stage, 1);
                let packet = mouse.tell(&first, &block).unwrap();
                take(&mut block, &packet);
            }
            for dpi in [DPI_LEAST, mouse.model.dpi_most] {
                let stages = vec![[dpi, dpi]; 3];
                let change = Change::Stages(stages.clone());
                let packet = mouse.tell(&change, &block).unwrap();
                take(&mut block, &packet);
                assert_eq!(mouse.state(&block, None).stages, stages);
            }
            // The mode and the rest of the sensor byte stay.
            assert_eq!(block[SENSOR] & 0xe0, 0xa0);
        }
    }

    #[test]
    fn what_a_mouse_does_not_have_makes_no_packet() {
        for mouse in mice() {
            let block = memory();
            for change in [
                Change::Dial(Dial::Rate, 250),
                Change::Dial(Dial::Stage, 0),
                Change::Dial(Dial::Stage, 5),
                Change::Dial(Dial::LiftOff, 30),
                Change::Dial(Dial::AngleSnap, 2),
                Change::Dial(Dial::Debounce, 21),
                Change::Dial(Dial::Sleep, 90),
                Change::Dial(Dial::Hyper, 1),
                Change::Stages(vec![]),
                // The step in use would be gone.
                Change::Stages(vec![[800, 800]]),
                Change::Stages(vec![[825, 825]; 4]),
                Change::Stages(vec![[50_000, 50_000]; 4]),
                Change::Colors(vec![[0; 3]]),
            ] {
                assert_eq!(mouse.tell(&change, &block), None, "{change:?}");
            }
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        const ALLOWED: [u8; 6] = [
            BATTERY,
            CONFIG,
            WRITE_CONFIG,
            WRITE_DPI,
            SET_SLEEP,
            PERFORMANCE,
        ];
        for mouse in mice() {
            let block = memory();
            let mut packets = vec![ask_battery(), ask_config()];
            for dial in Dial::ALL {
                for value in (0..=10_000).chain([NEVER]) {
                    packets.extend(mouse.tell(&Change::Dial(dial, value), &block));
                }
            }
            packets.extend(mouse.tell(&Change::Stages(vec![[800, 800]; 4]), &block));
            for packet in packets {
                assert!(ALLOWED.contains(&!packet.report[1]));
                assert!([SHORT, LONG].contains(&packet.report[0]));
            }
        }
    }

    #[test]
    fn an_answer_belongs_to_its_packet() {
        let asked = ask_config();
        assert_eq!(&asked.report[..3], [0x12, 0x98, 0xff]);
        assert_eq!(&ask_battery().report[19..23], [0xff, 0xff, 0, 0]);
        let mut heard = asked.report;
        for (at, byte) in memory().iter().enumerate() {
            heard[at + 2] = !byte;
        }
        assert_eq!(asked.answer(&heard), Answer::Yes);
        assert_eq!(block(&heard), memory());
        assert_eq!(ask_battery().answer(&heard), Answer::Other);
        let mut empty = asked.report;
        empty[2..].fill(0xff);
        assert_eq!(asked.answer(&empty), Answer::Asleep);
        empty[2..].fill(0);
        assert_eq!(asked.answer(&empty), Answer::Other);
    }

    #[test]
    fn numbers_are_one_mouse_each() {
        let mut seen = BTreeSet::new();
        for model in MODELS {
            assert!(seen.insert((0, model.product)));
            assert!(model.cable.iter().all(|one| seen.insert(*one)));
        }
        assert!(RECEIVERS.iter().all(|one| seen.insert((one.0, one.1))));
        assert_eq!(find(OWN, 0x1018), None, "a V3 receiver");
        let mut heard = [0; BLOCK];
        heard[2..4].copy_from_slice(&0x4016_u16.to_le_bytes());
        assert_eq!(behind(false, &heard).unwrap().model.name, "L7 Ultra+");
        assert_eq!(behind(false, &[0; BLOCK]), None);
    }
}
