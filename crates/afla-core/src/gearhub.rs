//! Mice of several makers with the same inside: Attack Shark, AJAZZ, Lingbao
//! and XINMENG. Which one it is, only the mouse says: they share their USB
//! numbers. Nobody has tried one with this app yet.
//!
//! Left out on purpose: what its buttons do, and Bluetooth.

use crate::mouse::{Battery, Change, Dial, NEVER, State};

/// The number of the report, always zero, and 64 bytes.
pub type Frame = [u8; 65];
pub const VENDOR: u16 = 0x3151;
pub const RECEIVERS: [u16; 3] = [0x402d, 0x5007, 0x5045];
pub const CABLES: [u16; 2] = [0x4026, 0x5043];
pub const USAGE: (u16, u16) = (0xffff, 2);

const WHO: u8 = 0x8f;

/// Where each value is, the number of the report counted, and what reads and
/// writes it. The older mice are told all their options together, the newer
/// ones each by itself.
#[derive(Debug, PartialEq)]
struct Kind {
    read: u8,
    read_dpi: u8,
    write_dpi: u8,
    rate: usize,
    debounce: usize,
    debounces: (u16, u16),
    snap: usize,
    ripple: (usize, u8),
    /// With the receiver, and with Bluetooth.
    sleeps: [usize; 2],
    sleep_choices: &'static [u16],
    /// The set of settings in use, for those that have more.
    profile: Option<usize>,
    write: Write,
}

#[derive(Debug, PartialEq)]
enum Write {
    Together(u8),
    /// The command of each place, and how many bytes it has.
    Alone(&'static [(usize, u8, usize)]),
}

const OLDER: Kind = Kind {
    read: 0xd3,
    read_dpi: 0xd4,
    write_dpi: 0x54,
    rate: 10,
    debounce: 11,
    debounces: (0, 10),
    snap: 54,
    ripple: (13, 4),
    sleeps: [45, 41],
    sleep_choices: &[15, 30, 60, 120, 300, NEVER],
    profile: None,
    write: Write::Together(0x53),
};

const NEWER: Kind = Kind {
    read: 0x9f,
    read_dpi: 0x90,
    write_dpi: 0x10,
    rate: 16,
    debounce: 10,
    debounces: (1, 10),
    snap: 18,
    ripple: (19, 1),
    sleeps: [12, 14],
    sleep_choices: &[15, 30, 60, 300, 600, 1800, NEVER],
    profile: Some(9),
    write: Write::Alone(&[
        (10, 0x04, 1),
        (12, 0x06, 2),
        (14, 0x07, 2),
        (16, 0x08, 1),
        (18, 0x12, 1),
        (19, 0x13, 1),
    ]),
};

/// Where the rest is, the same in all of them.
mod place {
    pub const CHECK: usize = 8;
    /// From here on, what is read is written back.
    pub const DATA: usize = 9;
    /// Two bytes the maker's program always writes the same.
    pub const FIXED: usize = 18;
    pub const LIFT_OFF: usize = 53;

    pub const PROFILE: usize = 2;
    pub const STAGE: usize = 3;
    pub const COUNT: usize = 4;
    pub const X: usize = 9;
    pub const Y: usize = 25;
}
const SLOTS: usize = 8;

const RATES: [(u16, u8); 7] = [
    (125, 8),
    (250, 4),
    (500, 2),
    (1000, 1),
    (2000, 132),
    (4000, 130),
    (8000, 129),
];
/// On the cable no mouse goes faster.
const ON_CABLE: u16 = 1000;
const LOWEST: u16 = 50;

#[derive(Debug, PartialEq)]
pub struct Model {
    ids: &'static [u32],
    maker: &'static str,
    name: &'static str,
    /// How high it can be lifted, in tenths of a millimeter.
    lift_offs: &'static [u16],
    most_dpi: u16,
    fastest: u16,
    kind: &'static Kind,
    /// Steps that are off are among the others, with no DPI.
    has_gaps: bool,
}

const fn paw3395(
    ids: &'static [u32],
    maker: &'static str,
    name: &'static str,
    has_gaps: bool,
) -> Model {
    Model {
        ids,
        maker,
        name,
        lift_offs: &[10, 20],
        most_dpi: 26_000,
        fastest: 8000,
        kind: &OLDER,
        has_gaps,
    }
}

const fn paw3950(
    ids: &'static [u32],
    maker: &'static str,
    name: &'static str,
    has_gaps: bool,
) -> Model {
    Model {
        ids,
        maker,
        name,
        lift_offs: &[7, 10, 20],
        most_dpi: 42_000,
        fastest: 8000,
        kind: &OLDER,
        has_gaps,
    }
}

const MODELS: [Model; 8] = [
    paw3950(&[1893, 3009], "Attack Shark", "R2", false),
    paw3395(&[1643, 3485], "Attack Shark", "R3", false),
    paw3950(&[3309, 3310], "Attack Shark", "R3", false),
    paw3395(&[1660], "Attack Shark", "X3 Pro", false),
    paw3950(&[1755], "AJAZZ", "AJ159 Apex", true),
    paw3395(&[1851], "AJAZZ", "AJ179 PRO", true),
    paw3395(&[2285], "Lingbao", "M5 Pro", false),
    Model {
        ids: &[3854],
        maker: "XINMENG",
        name: "M3",
        lift_offs: &[],
        most_dpi: 24_000,
        fastest: 1000,
        kind: &NEWER,
        has_gaps: true,
    },
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    // The R3 has two sensors and one name.
    (MODELS.iter().enumerate())
        .filter(|(at, model)| MODELS[..*at].iter().all(|one| one.name != model.name))
        .map(|(_, model)| (model.maker, model.name))
}

fn checked(mut frame: Frame) -> Frame {
    let sum = (frame[1..place::CHECK].iter()).fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    frame[place::CHECK] = !sum;
    frame
}

fn ask(command: u8, profile: u8) -> Frame {
    let mut frame = [0; 65];
    frame[1..=place::PROFILE].copy_from_slice(&[command, profile]);
    checked(frame)
}

pub fn ask_who() -> Frame {
    ask(WHO, 0)
}

impl Model {
    pub fn full_name(&self) -> String {
        format!("{} {}", self.maker, self.name)
    }

    pub fn ask_options(&self) -> Frame {
        ask(self.kind.read, 0)
    }

    /// The steps of the settings in use, which the options say.
    pub fn ask_dpi(&self, options: &Frame) -> Frame {
        ask(self.kind.read_dpi, self.profile(options))
    }

    fn profile(&self, options: &Frame) -> u8 {
        self.kind.profile.map_or(0, |at| options[at])
    }
}

/// Whether `heard` answers `asked`.
pub fn is_answer(asked: &Frame, heard: &Frame) -> bool {
    heard[1] == asked[1] && heard != asked
}

/// `None`: a mouse this app doesn't know.
pub fn told_who(heard: &Frame) -> Option<&'static Model> {
    let id = u32::from_le_bytes([heard[2], heard[3], heard[4], heard[5]]);
    MODELS.iter().find(|model| model.ids.contains(&id))
}

/// What the receiver itself understands: no check on these.
fn receiver(bytes: [u8; 2]) -> Frame {
    let mut frame = [0; 65];
    frame[1..3].copy_from_slice(&bytes);
    frame
}

/// What follows is for the mouse, not for a keyboard on the same receiver.
pub fn for_the_mouse() -> Frame {
    receiver([0xf6, 5])
}

pub fn ask_receiver() -> Frame {
    receiver([0xf7, 0])
}

/// The answer that waits in the receiver can be read.
pub fn take_answer() -> Frame {
    receiver([0xfc, 0])
}

#[derive(Debug, PartialEq)]
pub struct Receiver {
    pub has_answer: bool,
    pub is_free: bool,
    pub battery: Option<Battery>,
    pub is_on: bool,
}

pub fn told_receiver(heard: &Frame) -> Receiver {
    Receiver {
        has_answer: heard[1] == 1,
        // Whether it is charging isn't known.
        battery: (1..=100).contains(&heard[3]).then_some(Battery {
            percent: heard[3],
            charging: false,
        }),
        is_on: heard[5] == 0,
        is_free: heard[6] == 1,
    }
}

fn number(frame: &Frame, at: usize) -> u16 {
    u16::from_le_bytes([frame[at], frame[at + 1]])
}

/// All its settings, as it says them.
#[derive(Debug, Clone, Copy)]
pub struct Memory {
    model: &'static Model,
    on_cable: bool,
    options: Frame,
    dpi: Frame,
    /// Which of the eight places have a step.
    used: [bool; SLOTS],
}

impl Memory {
    /// `None`: they make no sense, and nothing is written over them.
    pub fn new(
        model: &'static Model,
        on_cable: bool,
        options: Frame,
        dpi: Frame,
    ) -> Option<Memory> {
        let count = usize::from(dpi[place::COUNT]);
        let stage = usize::from(dpi[place::STAGE]);
        let at = |slot| [place::X, place::Y].map(|axis| number(&dpi, axis + 2 * slot));
        let used =
            std::array::from_fn(|slot| slot < count && !(model.has_gaps && at(slot) == [0; 2]));
        let memory = Memory {
            model,
            on_cable,
            options,
            dpi,
            used,
        };
        let fits = |dpi| (LOWEST..=model.most_dpi).contains(&dpi);
        let fine = (1..=SLOTS).contains(&count)
            && stage < count
            && used[stage]
            && memory.slots().all(|slot| at(slot).into_iter().all(fits));
        fine.then_some(memory)
    }

    fn slots(&self) -> impl Iterator<Item = usize> {
        (0..SLOTS).filter(|slot| self.used[*slot])
    }

    fn rates(&self) -> impl Iterator<Item = (u16, u8)> {
        let link = if self.on_cable { ON_CABLE } else { u16::MAX };
        let most = link.min(self.model.fastest);
        RATES.into_iter().filter(move |(hz, _)| *hz <= most)
    }

    pub fn state(&self, battery: Option<Battery>) -> State {
        let stage = usize::from(self.dpi[place::STAGE]);
        let step = self.slots().take_while(|slot| *slot < stage).count() + 1;
        let stages: Vec<_> = (self.slots())
            .map(|slot| [place::X, place::Y].map(|axis| number(&self.dpi, axis + 2 * slot)))
            .collect();
        let mut state = State {
            name: self.model.full_name(),
            on_cable: self.on_cable,
            battery,
            dpi: (LOWEST, self.model.most_dpi),
            dpi_step: LOWEST,
            most_stages: stages.len(),
            same_stages: true,
            stages,
            ..Default::default()
        };
        let (options, kind) = (&self.options, self.model.kind);
        state.profile = self.model.profile(options);
        let dials = &mut state.dials;
        dials.insert(Dial::Stage, step as u16);
        if let Some((hz, _)) = (RATES.iter()).find(|(_, byte)| *byte == options[kind.rate]) {
            dials.insert(Dial::Rate, *hz);
        }
        let lift_off = usize::from(options[place::LIFT_OFF]);
        if let Some(height) = self.model.lift_offs.get(lift_off) {
            dials.insert(Dial::LiftOff, *height);
        }
        dials.insert(Dial::Debounce, options[kind.debounce].into());
        dials.insert(Dial::AngleSnap, (options[kind.snap] != 0).into());
        let ripple = options[kind.ripple.0] & kind.ripple.1 != 0;
        dials.insert(Dial::Ripple, ripple.into());
        let sleep = match number(options, kind.sleeps[0]) {
            0 => NEVER,
            seconds => seconds,
        };
        dials.insert(Dial::Sleep, sleep);
        state.choices = [
            (Dial::Rate, self.rates().map(|(hz, _)| hz).collect()),
            (Dial::LiftOff, self.model.lift_offs.to_vec()),
            (
                Dial::Debounce,
                (kind.debounces.0..=kind.debounces.1).collect(),
            ),
            (Dial::Sleep, kind.sleep_choices.to_vec()),
        ]
        .into();
        state
    }

    /// The options after the change: together as they were read but for it,
    /// or only those that changed.
    fn write(&self, after: &Frame) -> Vec<Frame> {
        match &self.model.kind.write {
            Write::Together(command) => {
                let mut frame = *after;
                frame[1..place::DATA].fill(0);
                frame[1] = *command;
                frame[place::FIXED..][..2].copy_from_slice(&[0xff, 8]);
                vec![checked(frame)]
            }
            Write::Alone(commands) => (commands.iter())
                .filter(|(at, _, size)| after[*at..][..*size] != self.options[*at..][..*size])
                .map(|(at, command, size)| {
                    let mut frame = [0; 65];
                    frame[1] = *command;
                    frame[2..2 + size].copy_from_slice(&after[*at..][..*size]);
                    checked(frame)
                })
                .collect(),
        }
    }

    pub fn tell(&self, change: &Change) -> Option<Vec<Frame>> {
        let kind = self.model.kind;
        let mut dpi = [0; 65];
        dpi[1..=place::PROFILE]
            .copy_from_slice(&[kind.write_dpi, self.model.profile(&self.options)]);
        let table = [place::STAGE, place::COUNT];
        for at in table.into_iter().chain(place::DATA..65) {
            dpi[at] = self.dpi[at];
        }
        let mut options = self.options;
        match change {
            Change::Stages(wanted) if wanted.len() == self.slots().count() => {
                for (slot, pair) in self.slots().zip(wanted) {
                    for (axis, value) in [place::X, place::Y].into_iter().zip(pair) {
                        let at = axis + 2 * slot;
                        let fits = (LOWEST..=self.model.most_dpi).contains(value)
                            && value.is_multiple_of(LOWEST);
                        if *value != number(&dpi, at) && !fits {
                            return None;
                        }
                        dpi[at..at + 2].copy_from_slice(&value.to_le_bytes());
                    }
                }
                return Some(vec![checked(dpi)]);
            }
            Change::Dial(Dial::Stage, step) => {
                let slot = self.slots().nth(usize::from(*step).checked_sub(1)?)?;
                dpi[place::STAGE] = slot as u8;
                return Some(vec![checked(dpi)]);
            }
            Change::Dial(Dial::Rate, hz) => {
                let (_, byte) = self.rates().find(|(one, _)| one == hz)?;
                options[kind.rate] = byte;
            }
            Change::Dial(Dial::LiftOff, height) => {
                let mut heights = self.model.lift_offs.iter();
                options[place::LIFT_OFF] = heights.position(|one| one == height)? as u8;
            }
            Change::Dial(Dial::Debounce, wait)
                if (kind.debounces.0..=kind.debounces.1).contains(wait) =>
            {
                options[kind.debounce] = *wait as u8;
            }
            Change::Dial(Dial::Sleep, wait) if kind.sleep_choices.contains(wait) => {
                let seconds = if *wait == NEVER { 0 } else { *wait };
                for at in kind.sleeps {
                    options[at..at + 2].copy_from_slice(&seconds.to_le_bytes());
                }
            }
            Change::Dial(Dial::AngleSnap, on @ 0..=1) => options[kind.snap] = *on as u8,
            Change::Dial(Dial::Ripple, on @ 0..=1) => {
                let (at, bit) = kind.ripple;
                options[at] = (options[at] & !bit) | (bit * *on as u8);
            }
            _ => return None,
        }
        Some(self.write(&options))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: u32) -> &'static Model {
        let mut heard = ask_who();
        heard[2..6].copy_from_slice(&id.to_le_bytes());
        assert!(is_answer(&ask_who(), &heard));
        told_who(&heard).unwrap()
    }

    /// Eight places, the second and the last ones empty, on the third.
    fn memory(id: u32, on_cable: bool) -> Memory {
        let mut options: Frame = std::array::from_fn(|at| at as u8);
        options[1] = model(id).kind.read;
        options[model(id).kind.rate] = 1;
        if let Some(at) = model(id).kind.profile {
            options[at] = 2;
        }
        options[place::LIFT_OFF] = 1;
        let mut dpi = [0x77; 65];
        dpi[1..5].copy_from_slice(&[model(id).kind.read_dpi, 0, 2, 8]);
        for (slot, value) in [400u16, 0, 800, 1600, 3200, 0, 0, 0]
            .into_iter()
            .enumerate()
        {
            for axis in [place::X, place::Y] {
                dpi[axis + 2 * slot..][..2].copy_from_slice(&value.to_le_bytes());
            }
        }
        if !model(id).has_gaps {
            dpi[place::COUNT] = 1;
            dpi[place::STAGE] = 0;
        }
        Memory::new(model(id), on_cable, options, dpi).unwrap()
    }

    /// What the mouse says after it was told.
    fn after(before: &Memory, told: &[Frame]) -> Memory {
        let kind = before.model.kind;
        let (mut options, mut dpi) = (before.options, before.dpi);
        for told in told {
            if told[1] == kind.write_dpi {
                assert_eq!(told[2], before.model.profile(&before.options));
                dpi[2..].copy_from_slice(&told[2..]);
                continue;
            }
            match &kind.write {
                Write::Together(command) => {
                    assert_eq!(told[1], *command);
                    options[place::DATA..].copy_from_slice(&told[place::DATA..]);
                }
                Write::Alone(all) => {
                    let (at, _, size) = all.iter().find(|one| one.1 == told[1]).unwrap();
                    options[*at..][..*size].copy_from_slice(&told[2..2 + size]);
                }
            }
        }
        Memory::new(before.model, before.on_cable, options, dpi).unwrap()
    }

    #[test]
    fn it_says_back_what_it_was_told() {
        for (id, on_cable) in [(1755, false), (1755, true), (3854, false), (3854, true)] {
            let mouse = memory(id, on_cable);
            let kind = mouse.model.kind;
            let state = mouse.state(None);
            assert_eq!(state.stages, [[400; 2], [800; 2], [1600; 2], [3200; 2]]);
            assert_eq!(state.dials[&Dial::Stage], 2);
            let wanted = vec![[50; 2], [24_000, 100], [1600; 2], [3200; 2]];
            let mut wanted = vec![Change::Stages(wanted)];
            for dial in state.dials.keys() {
                let few = match dial {
                    Dial::Stage => vec![1, 2, 3, 4],
                    _ => vec![0, 1],
                };
                let values = state.choices.get(dial).cloned().unwrap_or(few);
                wanted.extend(values.into_iter().map(|value| Change::Dial(*dial, value)));
            }
            for change in wanted {
                let told = mouse.tell(&change).unwrap();
                let then = after(&mouse, &told);
                assert_eq!(change.before(&then.state(None)), Some(change));
                // Its empty places, its colors and what nobody knows stay.
                assert_eq!(then.used, mouse.used);
                assert_eq!(then.dpi[41..], mouse.dpi[41..]);
                let own = [place::FIXED, place::FIXED + 1];
                let mut known = vec![kind.rate, kind.debounce, kind.snap, kind.ripple.0];
                known.extend(kind.sleeps.iter().flat_map(|at| [*at, at + 1]));
                known.push(place::LIFT_OFF);
                for at in (place::DATA..65).filter(|at| !own.contains(at) && !known.contains(at)) {
                    assert_eq!(then.options[at], mouse.options[at]);
                }
                let (at, bit) = kind.ripple;
                assert_eq!(then.options[at] & !bit, mouse.options[at] & !bit);
            }
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let mouse = memory(1851, true);
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::LiftOff, 7),
            Change::Dial(Dial::Debounce, 11),
            Change::Dial(Dial::Sleep, 7),
            Change::Dial(Dial::Stage, 0),
            Change::Dial(Dial::Stage, 5),
            Change::Dial(Dial::MotionSync, 1),
            Change::Stages(vec![[400; 2]; 3]),
            Change::Stages(vec![[410; 2], [800; 2], [1600; 2], [3200; 2]]),
            Change::Stages(vec![[42_000; 2], [800; 2], [1600; 2], [3200; 2]]),
        ] {
            assert_eq!(mouse.tell(&change), None, "{change:?}");
        }
    }

    #[test]
    fn settings_that_make_no_sense_are_left_alone() {
        let good = memory(1755, true);
        for (at, byte) in [
            (place::COUNT, 0),
            (place::COUNT, 9),
            (place::STAGE, 8),
            (place::STAGE, 1),
            (place::X + 1, 0xff),
        ] {
            let mut dpi = good.dpi;
            dpi[at] = byte;
            let odd = Memory::new(good.model, true, good.options, dpi);
            assert!(odd.is_none(), "{at} {byte}");
        }
    }

    #[test]
    fn every_command_has_its_check() {
        // The first seven bytes and the check make 255.
        let mouse = memory(2285, false);
        let told = mouse.tell(&Change::Dial(Dial::Rate, 8000)).unwrap();
        let model = mouse.model;
        let asked = [
            ask_who(),
            model.ask_options(),
            model.ask_dpi(&mouse.options),
        ];
        for frame in asked.into_iter().chain(told) {
            let sum: u32 = frame[1..=place::CHECK]
                .iter()
                .map(|one| u32::from(*one))
                .sum();
            assert_eq!(sum % 256, 255);
        }
    }

    #[test]
    fn a_mouse_nobody_knows_is_left_alone() {
        assert_eq!(told_who(&[0; 65]), None);
        assert!(!is_answer(&ask_who(), &[0; 65]));
        assert!(!is_answer(&ask_who(), &ask_who()));
        let heard = [0, 1, 0, 45, 1, 0, 1];
        let mut frame = [0; 65];
        frame[..7].copy_from_slice(&heard);
        let receiver = told_receiver(&frame);
        assert!(receiver.has_answer && receiver.is_free && receiver.is_on);
        assert_eq!(receiver.battery.unwrap().percent, 45);
        let names: Vec<_> = names().collect();
        assert_eq!(names.len(), 7);
    }
}
