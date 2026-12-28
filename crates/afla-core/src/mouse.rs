//! The settings a mouse keeps inside itself, for the family of mice this app
//! can talk to: what to ask, what to tell and what an answer means. Then the
//! battery over time.
//!
//! The packets hold only the settings listed here: nothing resets the mouse
//! or touches its firmware.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// What goes to the mouse, after the number of the report (always 0).
pub const PACKET: usize = 64;
/// What comes back, the number of the report first.
pub const REPLY: usize = PACKET + 1;
/// The part of the device that takes these packets.
pub const USAGE: (u16, u16) = (0xffff, 0);
pub const VENDOR: u16 = 0x373e;
pub const MOST_STAGES: usize = 6;
pub const DPI: (u16, u16) = (100, 42_000);
/// The colors of the DPI steps, one byte for red, green and blue.
pub type Color = [u8; 3];

/// A mouse this app knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    cable: u16,
    receiver: u16,
    /// Someone used this app with one: the others only share its packets.
    pub tried: bool,
}

pub const MODELS: [Model; 4] = [
    model("Attack Shark R5 Ultra", 0x0046, 0x0047, true),
    model("Attack Shark M5 Ultra", 0x0051, 0x0050, false),
    model("Attack Shark R6", 0x0021, 0x0022, false),
    model("Attack Shark R8", 0x003a, 0x003b, false),
];

const fn model(name: &'static str, cable: u16, receiver: u16, tried: bool) -> Model {
    Model {
        name,
        cable,
        receiver,
        tried,
    }
}

impl Model {
    /// The mouse with these numbers, and whether it is on its cable.
    pub fn find(vendor: u16, product: u16) -> Option<(Model, bool)> {
        MODELS
            .into_iter()
            .filter(|_| vendor == VENDOR)
            .find(|one| product == one.cable || product == one.receiver)
            .map(|one| (one, product == one.cable))
    }
}

/// How many times a second it speaks: 1000 at most on the cable.
pub fn rates(on_cable: bool) -> &'static [u16] {
    const ALL: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
    if on_cable { &ALL[..4] } else { &ALL }
}

/// The DPI to turn through, close together where a hand feels the
/// difference; every other one can be typed.
pub fn dpi_steps((least, most): (u16, u16)) -> Vec<u32> {
    let mut steps = vec![u32::from(least)];
    let mut dpi = u32::from(least);
    while dpi < u32::from(most) {
        let by = match dpi {
            ..2_000 => 50,
            2_000..5_000 => 100,
            5_000..10_000 => 200,
            10_000..20_000 => 500,
            _ => 1_000,
        };
        dpi = (dpi / by * by + by).min(most.into());
        steps.push(dpi);
    }
    steps
}

/// One setting with one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dial {
    /// Times a second.
    Rate,
    /// The DPI step in use, from 1.
    Stage,
    /// Tenths of a millimeter.
    LiftOff,
    AngleSnap,
    MotionSync,
    Ripple,
    /// The sensor reads as fast as it can: what makers call performance or
    /// competitive mode.
    Performance,
    /// The step above, on the mice that have it.
    Hyper,
    /// Milliseconds.
    Debounce,
    /// Seconds; `NEVER` to stay awake.
    Sleep,
}

/// `Dial::Sleep`: never.
pub const NEVER: u16 = u16::MAX;
/// The most milliseconds of `Dial::Debounce`.
pub const MOST_DEBOUNCE: u16 = 15;

impl Dial {
    pub const ALL: [Dial; 10] = [
        Dial::Rate,
        Dial::Stage,
        Dial::LiftOff,
        Dial::AngleSnap,
        Dial::MotionSync,
        Dial::Ripple,
        Dial::Performance,
        Dial::Hyper,
        Dial::Debounce,
        Dial::Sleep,
    ];

    /// Its name in the list of original values.
    pub fn key(self) -> &'static str {
        match self {
            Dial::Rate => "rate",
            Dial::Stage => "stage",
            Dial::LiftOff => "lift-off",
            Dial::AngleSnap => "angle-snap",
            Dial::MotionSync => "motion-sync",
            Dial::Ripple => "ripple",
            Dial::Performance => "performance",
            Dial::Hyper => "hyper",
            Dial::Debounce => "debounce",
            Dial::Sleep => "sleep",
        }
    }

    /// Length, group and command.
    fn code(self) -> [u8; 3] {
        match self {
            Dial::Rate => [2, 1, 0x00],
            Dial::Stage => [2, 1, 0x02],
            Dial::AngleSnap => [2, 1, 0x04],
            Dial::LiftOff => [2, 1, 0x08],
            Dial::MotionSync => [2, 1, 0x09],
            Dial::Ripple => [2, 1, 0x0a],
            Dial::Performance => [2, 1, 0x13],
            Dial::Hyper => [2, 1, 0x0b],
            Dial::Debounce => [2, 0, 0x08],
            Dial::Sleep => [3, 0, 0x07],
        }
    }

    /// The bytes of a value; `None` for one the mouse doesn't have.
    fn bytes(self, value: u16) -> Option<[u8; 2]> {
        let one = match self {
            Dial::Rate => match value {
                125 => 8,
                250 => 4,
                500 => 2,
                1000 => 1,
                2000 => 32,
                4000 => 64,
                8000 => 128,
                _ => return None,
            },
            Dial::Stage if (1..=MOST_STAGES as u16).contains(&value) => value as u8,
            Dial::LiftOff => match value {
                7 => 0x87,
                10 => 1,
                20 => 2,
                _ => return None,
            },
            Dial::AngleSnap | Dial::MotionSync | Dial::Ripple | Dial::Performance | Dial::Hyper
                if value < 2 =>
            {
                value as u8
            }
            Dial::Debounce if value <= MOST_DEBOUNCE => value as u8,
            Dial::Sleep if value >= 10 => return Some(value.to_be_bytes()),
            _ => return None,
        };
        Some([one, 0])
    }

    /// The value of an answer; `None` for one that makes no sense.
    fn value(self, bytes: [u8; 2]) -> Option<u16> {
        let one = u16::from(bytes[0]);
        Some(match self {
            Dial::Rate => match one {
                8 => 125,
                4 => 250,
                2 => 500,
                1 | 16 => 1000,
                32 => 2000,
                64 => 4000,
                128 => 8000,
                _ => return None,
            },
            Dial::LiftOff if one & 0x80 != 0 => one & 0x7f,
            Dial::LiftOff => one * 10,
            Dial::Sleep => u16::from_be_bytes(bytes),
            _ => one,
        })
    }
}

impl Dial {
    /// The value the app suggests, for the ones where one is better than the
    /// others for nearly everybody.
    pub fn advised(self) -> Option<u16> {
        match self {
            Dial::Rate => Some(1000),
            Dial::AngleSnap | Dial::Ripple => Some(0),
            _ => None,
        }
    }
}

/// What a mouse says of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub name: String,
    pub tried: bool,
    pub on_cable: bool,
    pub battery: Option<Battery>,
    /// Which of its sets of settings it uses.
    pub profile: u8,
    pub dials: BTreeMap<Dial, u16>,
    pub stages: Vec<[u16; 2]>,
    pub colors: Option<[Color; MOST_STAGES]>,
    /// The polling rates to choose from.
    pub rates: Vec<u16>,
    /// The lowest and the highest DPI.
    pub dpi: (u16, u16),
    pub most_stages: usize,
    /// It follows the settings its maker's program put inside it, and only
    /// that program changes them.
    pub locked: bool,
}

impl State {
    /// Where the DPI in use is among the steps.
    pub fn stage(&self) -> Option<usize> {
        let at = usize::from(*self.dials.get(&Dial::Stage)?).checked_sub(1)?;
        (at < self.stages.len()).then_some(at)
    }

    /// The steps with another DPI for the one in use.
    pub fn with_dpi(&self, dpi: u16) -> Option<Vec<[u16; 2]>> {
        let mut stages = self.stages.clone();
        *stages.get_mut(self.stage()?)? = [dpi.clamp(self.dpi.0, self.dpi.1); 2];
        Some(stages)
    }
}

/// One thing to change in the mouse, as it is also remembered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Dial(Dial, u16),
    Stages(Vec<[u16; 2]>),
    Colors([Color; MOST_STAGES]),
}

impl Change {
    pub fn key(&self) -> &'static str {
        match self {
            Change::Dial(dial, _) => dial.key(),
            Change::Stages(_) => "stages",
            Change::Colors(_) => "colors",
        }
    }

    /// What the mouse has now in the same place.
    pub fn before(&self, state: &State) -> Option<Change> {
        match self {
            Change::Dial(dial, _) => {
                (state.dials.get(dial)).map(|value| Change::Dial(*dial, *value))
            }
            Change::Stages(_) => {
                (!state.stages.is_empty()).then(|| Change::Stages(state.stages.clone()))
            }
            Change::Colors(_) => state.colors.map(Change::Colors),
        }
    }

    pub fn packet(&self, profile: u8) -> Option<Packet> {
        match self {
            Change::Dial(dial, value) => tell(*dial, profile, *value),
            Change::Stages(stages) => tell_stages(profile, stages),
            Change::Colors(colors) => Some(tell_colors(profile, colors)),
        }
    }

    /// The packet that asks whether the mouse has kept it.
    pub fn check(&self, profile: u8) -> Packet {
        match self {
            Change::Dial(dial, _) => ask(*dial, profile),
            Change::Stages(_) => ask_stages(profile),
            Change::Colors(_) => ask_colors(profile),
        }
    }

    pub fn is_kept(&self, reply: &[u8; REPLY]) -> bool {
        match self {
            Change::Dial(dial, value) => told(*dial, reply) == Some(*value),
            Change::Stages(stages) => told_stages(reply).as_ref() == Some(stages),
            Change::Colors(colors) => told_colors(reply) == *colors,
        }
    }
}

/// A packet for the mouse. Only this module makes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet([u8; PACKET]);

fn packet([length, group, command]: [u8; 3], profile: u8, rest: &[u8]) -> Packet {
    let mut bytes = [0; PACKET];
    bytes[2..7].copy_from_slice(&[2, length, group, command, profile]);
    bytes[7..7 + rest.len()].copy_from_slice(rest);
    Packet(bytes)
}

/// The same command, to read.
const READ: u8 = 0x80;

/// What an answer to a packet is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Its bytes are there.
    Yes,
    /// Only the receiver answered: the mouse sleeps or is off.
    Asleep,
    /// This mouse doesn't have it.
    No,
    /// Not the answer to this packet: it may still come.
    Other,
}

impl Packet {
    /// As Windows wants it: the number of the report first.
    pub fn report(&self) -> [u8; REPLY] {
        let mut bytes = [0; REPLY];
        bytes[1..].copy_from_slice(&self.0);
        bytes
    }

    pub fn answer(&self, reply: &[u8; REPLY]) -> Answer {
        // Device, group and command come back as they went.
        if reply[3] != self.0[2] || reply[5..7] != self.0[4..6] {
            return Answer::Other;
        }
        match reply[1] {
            0xa1 => Answer::Yes,
            0xa0 => Answer::Asleep,
            0xa2..=0xa4 => Answer::No,
            _ => Answer::Other,
        }
    }

    pub fn is_read(&self) -> bool {
        self.0[5] & READ != 0
    }
}

pub fn ask(dial: Dial, profile: u8) -> Packet {
    let [length, group, command] = dial.code();
    packet([length, group, command | READ], profile, &[])
}

pub fn told(dial: Dial, reply: &[u8; REPLY]) -> Option<u16> {
    dial.value([reply[8], reply[9]])
}

pub fn tell(dial: Dial, profile: u8, value: u16) -> Option<Packet> {
    Some(packet(dial.code(), profile, &dial.bytes(value)?))
}

/// Which of its sets of settings the mouse uses.
pub fn ask_profile() -> Packet {
    packet([1, 0, 0x05 | READ], 0, &[])
}

pub fn told_profile(reply: &[u8; REPLY]) -> Option<u8> {
    (1..=3).contains(&reply[7]).then_some(reply[7])
}

pub fn ask_battery() -> Packet {
    packet([2, 0, 0x03 | READ], 0, &[])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

pub fn told_battery(reply: &[u8; REPLY]) -> Option<Battery> {
    (reply[8] <= 100).then_some(Battery {
        percent: reply[8],
        charging: reply[7] == 1,
    })
}

pub fn ask_stages(profile: u8) -> Packet {
    packet([10, 1, 0x01 | READ], profile, &[MOST_STAGES as u8])
}

/// The DPI of every step, across and up.
pub fn told_stages(reply: &[u8; REPLY]) -> Option<Vec<[u16; 2]>> {
    let count = usize::from(reply[8]);
    if !(1..=MOST_STAGES).contains(&count) {
        return None;
    }
    let number = |at: usize| u16::from_be_bytes([reply[at], reply[at + 1]]);
    let stages: Vec<_> = (0..count)
        .map(|stage| [number(9 + stage * 4), number(11 + stage * 4)])
        .collect();
    let fits = |dpi: &u16| (DPI.0..=DPI.1).contains(dpi);
    stages.iter().flatten().all(fits).then_some(stages)
}

/// Every step at once: the mouse has no way to change only one.
pub fn tell_stages(profile: u8, stages: &[[u16; 2]]) -> Option<Packet> {
    let fits = |dpi: &u16| (DPI.0..=DPI.1).contains(dpi);
    if !(1..=MOST_STAGES).contains(&stages.len()) || !stages.iter().flatten().all(fits) {
        return None;
    }
    let mut rest = vec![stages.len() as u8];
    rest.extend(stages.iter().flatten().flat_map(|dpi| dpi.to_be_bytes()));
    Some(packet(
        [2 + 4 * stages.len() as u8, 1, 0x01],
        profile,
        &rest,
    ))
}

pub fn ask_colors(profile: u8) -> Packet {
    packet([0x13, 2, 0x01 | READ], profile, &[])
}

/// The color the mouse shows for a moment at every DPI step.
pub fn told_colors(reply: &[u8; REPLY]) -> [Color; MOST_STAGES] {
    std::array::from_fn(|stage| {
        let at = 8 + stage * 3;
        [reply[at], reply[at + 1], reply[at + 2]]
    })
}

pub fn tell_colors(profile: u8, colors: &[Color; MOST_STAGES]) -> Packet {
    packet([0x13, 2, 0x01], profile, colors.as_flattened())
}

/// What the battery was at a moment, in Unix seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charge {
    pub at: u64,
    pub percent: u8,
    pub charging: bool,
}

/// The battery over the last month, written by the app while it runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Charges {
    /// The mouse they are of.
    pub mouse: String,
    pub list: Vec<Charge>,
}

impl Charges {
    /// The last one read.
    pub fn now(&self) -> Option<Battery> {
        self.list.last().map(|last| Battery {
            percent: last.percent,
            charging: last.charging,
        })
    }
}

const HOUR: u64 = 3600;
const KEPT: u64 = 31 * 24 * HOUR;
/// Between two values further apart nobody knows what happened.
const GAP: u64 = 12 * HOUR;

impl Charges {
    /// Adds a value; false when it says nothing new.
    pub fn add(&mut self, mouse: &str, one: Charge) -> bool {
        const EVERY: u64 = 30 * 60;
        if self.mouse != mouse {
            self.mouse = mouse.into();
            self.list.clear();
        }
        // The PC's clock went back.
        self.list
            .retain(|has| has.at <= one.at && one.at - has.at < KEPT);
        if let Some(last) = self.list.last()
            && last.percent == one.percent
            && last.charging == one.charging
            && one.at - last.at < EVERY
        {
            return false;
        }
        self.list.push(one);
        true
    }

    /// The mean of each of `parts` equal parts of the last `hours`; `None`
    /// where nothing was read.
    pub fn over(&self, now: u64, hours: u64, parts: usize) -> Vec<Option<f32>> {
        let from = now.saturating_sub(hours * HOUR);
        let mut sums = vec![(0., 0); parts];
        for one in self
            .list
            .iter()
            .filter(|one| one.at > from && one.at <= now)
        {
            let part = (one.at - from - 1) as usize * parts / (hours * HOUR) as usize;
            sums[part].0 += f32::from(one.percent);
            sums[part].1 += 1;
        }
        sums.into_iter()
            .map(|(sum, count)| (count > 0).then(|| sum / count as f32))
            .collect()
    }

    /// Percent lost in an hour, the last time it was used long enough to say it.
    pub fn drain(&self) -> Option<f32> {
        self.pace(false, 2 * HOUR)
    }

    /// Percent gained or lost in an hour, over the newest stretch that went
    /// one way for at least `least` seconds.
    fn pace(&self, charging: bool, least: u64) -> Option<f32> {
        let mut list = self.list.iter().rev().peekable();
        while let Some(last) = list.next() {
            let mut first = last;
            while let Some(one) = list.next_if(|one| {
                let back = match charging {
                    true => one.percent <= first.percent,
                    false => one.percent >= first.percent,
                };
                one.charging == last.charging && back && first.at - one.at <= GAP
            }) {
                first = one;
            }
            let (moved, time) = (first.percent.abs_diff(last.percent), last.at - first.at);
            if last.charging == charging && moved >= 3 && time >= least {
                return Some(f32::from(moved) * HOUR as f32 / time as f32);
            }
        }
        None
    }

    /// About how many minutes the battery lasts or, on the cable, takes to
    /// fill; `None` until enough was seen to say it.
    pub fn minutes(&self, now: Battery) -> Option<u32> {
        let (left, pace) = match now.charging {
            true => (100u8.saturating_sub(now.percent), self.pace(true, 600)?),
            false => (now.percent, self.drain()?),
        };
        Some((f32::from(left) / pace * 60.).round() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(packet: &Packet, status: u8, rest: &[u8]) -> [u8; REPLY] {
        let mut bytes = packet.report();
        bytes[1] = status;
        bytes[8..8 + rest.len()].copy_from_slice(rest);
        bytes
    }

    #[test]
    fn the_dpi_turns_through_round_numbers_to_both_ends() {
        let steps = dpi_steps(DPI);
        assert_eq!((steps[0], steps[1]), (100, 150));
        assert_eq!(steps.last(), Some(&42_000));
        assert!(steps.is_sorted_by(|one, next| one < next));
        for dpi in [400, 800, 1200, 1600, 3200, 6400] {
            assert!(steps.contains(&dpi), "{dpi}");
        }
        // Ends that are not round, as some mice have.
        let steps = dpi_steps((130, 25_600));
        assert_eq!(&steps[..3], [130, 150, 200]);
        assert_eq!(steps.last(), Some(&25_600));
    }

    #[test]
    fn every_value_comes_back_as_it_went() {
        let values = [
            (Dial::Rate, vec![125, 250, 500, 1000, 2000, 4000, 8000]),
            (Dial::Stage, vec![1, 6]),
            (Dial::LiftOff, vec![7, 10, 20]),
            (Dial::AngleSnap, vec![0, 1]),
            (Dial::MotionSync, vec![0, 1]),
            (Dial::Ripple, vec![0, 1]),
            (Dial::Performance, vec![0, 1]),
            (Dial::Hyper, vec![0, 1]),
            (Dial::Debounce, vec![0, 15]),
            (Dial::Sleep, vec![10, 600, NEVER]),
        ];
        assert_eq!(values.len(), Dial::ALL.len());
        for (dial, values) in values {
            for value in values {
                let told_it = tell(dial, 2, value).unwrap();
                assert!(!told_it.is_read());
                let asked = ask(dial, 2);
                assert!(asked.is_read());
                assert_eq!(asked.0[5], told_it.0[5] | READ);
                let back = reply(&asked, 0xa1, &told_it.0[7..9]);
                assert_eq!(asked.answer(&back), Answer::Yes);
                assert_eq!(told(dial, &back), Some(value), "{dial:?}");
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        for (dial, value) in [
            (Dial::Rate, 1500),
            (Dial::Stage, 0),
            (Dial::Stage, 7),
            (Dial::LiftOff, 15),
            (Dial::Performance, 2),
            (Dial::Hyper, 2),
            (Dial::Debounce, 16),
            (Dial::Sleep, 0),
        ] {
            assert_eq!(tell(dial, 1, value), None);
        }
        assert_eq!(tell_stages(1, &[]), None);
        assert_eq!(tell_stages(1, &[[50, 800]]), None);
        assert_eq!(tell_stages(1, &[[800, 800]; 7]), None);
    }

    /// Reset and the ways into the firmware have commands of their own.
    #[test]
    fn no_packet_can_reset_the_mouse_or_open_its_firmware() {
        let mut all: Vec<Packet> = Dial::ALL
            .into_iter()
            .flat_map(|dial| (0..=u16::MAX).filter_map(move |value| tell(dial, 1, value)))
            .collect();
        all.push(tell_stages(1, &[[800, 800]; 6]).unwrap());
        all.push(tell_colors(1, &[[1, 2, 3]; 6]));
        for one in all {
            let [group, command] = [one.0[4], one.0[5]];
            assert!((group, command) != (0, 0x0d) && (group, command) != (0, 0));
            assert!(group <= 2);
        }
    }

    #[test]
    fn the_steps_and_their_colors() {
        let stages = vec![[400, 400], [1600, 1650], [42_000, 100]];
        let told_it = tell_stages(1, &stages).unwrap();
        assert_eq!(told_it.0[3], 14);
        let asked = ask_stages(1);
        let back = reply(&asked, 0xa1, &told_it.0[7..20]);
        assert_eq!(told_stages(&back), Some(stages));
        assert_eq!(told_stages(&reply(&asked, 0xa1, &[9])), None);

        let colors = std::array::from_fn(|at| [at as u8, 100, 200]);
        let told_it = tell_colors(1, &colors);
        let back = reply(&ask_colors(1), 0xa1, &told_it.0[7..25]);
        assert_eq!(told_colors(&back), colors);
    }

    #[test]
    fn an_answer_is_of_its_own_packet() {
        let rate = ask(Dial::Rate, 1);
        assert_eq!(rate.answer(&reply(&rate, 0xa0, &[])), Answer::Asleep);
        assert_eq!(rate.answer(&reply(&rate, 0xa3, &[])), Answer::No);
        let other = reply(&ask(Dial::Ripple, 1), 0xa1, &[1]);
        assert_eq!(rate.answer(&other), Answer::Other);
        assert_eq!(rate.answer(&[0; REPLY]), Answer::Other);
    }

    #[test]
    fn a_change_knows_what_was_there_and_whether_it_stayed() {
        let mut state = State {
            name: String::new(),
            tried: true,
            on_cable: false,
            battery: None,
            profile: 1,
            dials: [(Dial::Stage, 2), (Dial::Rate, 1000)].into(),
            stages: vec![[400, 400], [1600, 1600]],
            colors: None,
            rates: rates(false).to_vec(),
            dpi: DPI,
            most_stages: MOST_STAGES,
            locked: false,
        };
        let change = Change::Stages(state.with_dpi(800).unwrap());
        assert_eq!(change, Change::Stages(vec![[400, 400], [800, 800]]));
        assert_eq!(
            change.before(&state),
            Some(Change::Stages(state.stages.clone()))
        );
        let sent = change.packet(1).unwrap();
        let back = reply(&change.check(1), 0xa1, &sent.0[7..20]);
        assert!(change.is_kept(&back));
        assert!(!Change::Stages(state.stages.clone()).is_kept(&back));
        assert_eq!(Change::Dial(Dial::Hyper, 1).before(&state), None);
        state.dials.insert(Dial::Stage, 5);
        assert_eq!(state.with_dpi(800), None);
        let text = serde_json::to_string(&change).unwrap();
        assert_eq!(serde_json::from_str::<Change>(&text).unwrap(), change);
        for dial in Dial::ALL {
            if let Some(value) = dial.advised() {
                assert!(tell(dial, 1, value).is_some());
            }
        }
    }

    #[test]
    fn the_battery_over_time() {
        let mut all = Charges::default();
        let start = 1_800_000_000;
        let mut add = |minutes: u64, percent, charging| {
            let at = start + minutes * 60;
            all.add(
                "a",
                Charge {
                    at,
                    percent,
                    charging,
                },
            )
        };
        assert!(add(0, 40, true));
        assert!(add(60, 90, true));
        assert!(add(70, 90, false));
        assert!(!add(80, 90, false), "nothing new");
        for hour in 1..=5 {
            add(70 + hour * 60, 90 - hour as u8 * 2, false);
        }
        assert!((all.drain().unwrap() - 2.).abs() < 0.01);
        let now = start + 370 * 60;
        let day = all.over(now, 24, 24);
        assert_eq!(day.len(), 24);
        assert_eq!(day[0], None);
        assert_eq!(day[23], Some(80.));
        // Off for a day: what happened in between is not known, and the pace
        // stays the one of before.
        all.add(
            "a",
            Charge {
                at: now + 86_400,
                percent: 60,
                charging: false,
            },
        );
        assert!((all.drain().unwrap() - 2.).abs() < 0.01);
        all.add(
            "b",
            Charge {
                at: now + 86_401,
                percent: 50,
                charging: false,
            },
        );
        assert_eq!((all.list.len(), all.drain()), (1, None));
    }

    #[test]
    fn only_known_mice_are_spoken_to() {
        let (found, cable) = Model::find(VENDOR, 0x0047).unwrap();
        assert!(found.tried && !cable);
        assert_eq!(rates(true).last(), Some(&1000));
        assert_eq!(Model::find(VENDOR, 0x9999), None);
        assert_eq!(Model::find(0x046d, 0x0047), None);
    }
}
