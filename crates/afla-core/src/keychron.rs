//! Keychron's mice of the "1k" and "4k" protocols of its web launcher. Nobody
//! has tried one with this app yet.
//!
//! Left out on purpose: the mice of the "8k" protocols and the Nape trackball,
//! which speak other things; the lift-off of the 4K mice, whose two levels
//! have no sure height; the profile switch, buttons, macros and lights.

use std::collections::BTreeMap;

use crate::mouse::{Answer, Battery, Change, Dial, State};

pub const VENDOR: u16 = 0x3434;
/// The part that takes the "1k" packets, as feature reports.
pub const ONE_USAGE: (u16, u16) = (0x8c, 1);
/// The part that takes the "4k" packets, as output and input reports.
pub const FOUR_USAGE: (u16, u16) = (0xff0a, 1);
/// A part of the "8k" mice: with it, neither of these protocols is used.
pub const OTHER_PAGE: u16 = 0xffc1;
/// A "1k" feature report, its number first.
pub const ONE: usize = 21;
/// A "4k" report, its number (0) first.
pub const FOUR: usize = 65;

const RECEIVERS: [u16; 8] = [
    0xd024, 0xd026, 0xd027, 0xd028, 0xd029, 0xd030, 0xd031, 0xd05a,
];

// The "1k" commands.
const LIST: u8 = 0x03;
const IDENTITY: u8 = 0x06;
const STATUS: u8 = 0x07;
const SET_DPI: u8 = 0x40;
const SET_RATE: u8 = 0x41;
const SET_SENSOR: u8 = 0x42;
const SET_DEBOUNCE: u8 = 0x43;

// The "4k" commands: the first byte, the third and the fourth.
const VERSION: [u8; 3] = [0x00, 0x81, 0x00];
const POWER: [u8; 3] = [0x01, 0x81, 0x01];
const READ: [u8; 3] = [0x04, 0x81, 0x01];
const WRITE: [u8; 3] = [0x04, 0xb5, 0x02];
const SAVE: [u8; 3] = [0x0a, 0x81, 0x01];

const STAGES: usize = 5;
const DEBOUNCE_MOST: u16 = 20;
const ONE_RATES: [u16; 3] = [125, 500, 1000];
const FOUR_RATES: [u16; 5] = [125, 500, 1000, 2000, 4000];
const SLEEPS: [u16; 5] = [60, 120, 300, 600, 1800];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    One,
    Four,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    pub kind: Kind,
    product: u16,
    /// What a "4k" mouse answers about its version, 0 for the others.
    number: u16,
    dpi: (u16, u16),
    /// It has lift-off, straight lines, motion sync and ripple to choose.
    sensor: bool,
}

const fn one(product: u16, name: &'static str, least: u16, most: u16, sensor: bool) -> Model {
    Model {
        name,
        kind: Kind::One,
        product,
        number: 0,
        dpi: (least, most),
        sensor,
    }
}

const fn four(product: u16, number: u16, name: &'static str) -> Model {
    Model {
        name,
        kind: Kind::Four,
        product,
        number,
        dpi: (100, 26_000),
        sensor: true,
    }
}

pub const MODELS: &[Model] = &[
    one(0xd033, "M3", 100, 26_000, true),
    one(0xd035, "M1", 100, 26_000, true),
    one(0xd036, "M3 Mini", 100, 26_000, true),
    one(0xd03b, "M2", 100, 26_000, true),
    one(0xd03d, "M2 Mini", 100, 26_000, true),
    one(0xd03f, "M6", 100, 26_000, true),
    one(0xd043, "M4", 100, 26_000, true),
    one(0xd044, "M7", 100, 26_000, true),
    one(0xd04a, "M3 KM", 50, 26_000, true),
    one(0xd04c, "M3 Combo", 50, 12_000, false),
    one(0xd04d, "M2 Mini Combo", 50, 26_000, true),
    one(0xd04e, "M3 Combo", 50, 12_000, false),
    one(0xd04f, "M3 Mini", 50, 12_000, false),
    one(0xd058, "BM22", 100, 2_400, false),
    one(0xd059, "M1", 100, 26_000, true),
    one(0xd061, "BM24", 100, 2_400, false),
    one(0xd062, "BM25", 100, 2_400, false),
    one(0xd063, "BM26", 100, 2_400, false),
    one(0xd064, "M6", 50, 12_000, false),
    one(0xd067, "M6 SE", 50, 12_000, false),
    one(0xd068, "M5", 50, 12_000, false),
    one(0xd069, "M7", 50, 12_000, false),
    four(0xd040, 0x0621, "M4 4K"),
    four(0xd046, 0x0624, "M6 4K"),
    four(0xd03c, 0x07a0, "M3 4K"),
    four(0xd037, 0x0620, "M3 Mini 4K"),
    four(0xd041, 0x0622, "M3 Mini 4K"),
    four(0xd045, 0x0623, "M2 4K"),
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| ("Keychron", model.name))
}

pub fn is_receiver(product: u16) -> bool {
    RECEIVERS.contains(&product)
}

/// The mouse with this number of its own, of this protocol.
pub fn model(kind: Kind, product: u16) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|model| model.kind == kind && model.product == product)
}

/// A mouse and how it is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub model: &'static Model,
    /// 0 on the cable, 1 on the receiver, 2 the other way of the "1k" mice.
    pub link: u8,
}

/// A packet, with the number of its report first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    bytes: [u8; FOUR],
    pub kind: Kind,
}

impl Packet {
    pub fn bytes(&self) -> &[u8] {
        match self.kind {
            Kind::One => &self.bytes[..ONE],
            Kind::Four => &self.bytes,
        }
    }

    /// The body of an answer to this packet, without the report's number.
    pub fn answer(&self, heard: &[u8]) -> Option<[u8; FOUR - 1]> {
        let mine = match self.kind {
            Kind::One => heard.len() >= ONE && heard[..2] == self.bytes[..2],
            // The receiver adds 0x40 to the first byte.
            Kind::Four => {
                heard.len() >= FOUR
                    && heard[1] & 0xbf == self.bytes[1] & 0xbf
                    && heard[4] == self.bytes[4]
            }
        };
        mine.then(|| {
            let mut body = [0; FOUR - 1];
            for (to, from) in body.iter_mut().zip(&heard[1..]) {
                *to = *from;
            }
            body
        })
    }

    /// For a feature report: there, not there, or another's.
    pub fn check(&self, heard: &[u8; ONE]) -> Answer {
        match self.answer(heard) {
            Some(_) => Answer::Yes,
            None => Answer::Other,
        }
    }
}

pub type Body = [u8; FOUR - 1];

fn one_packet(command: u8, args: &[u8]) -> Packet {
    let mut bytes = [0; FOUR];
    bytes[0] = 0x51;
    bytes[1] = command;
    bytes[2..2 + args.len()].copy_from_slice(args);
    Packet {
        bytes,
        kind: Kind::One,
    }
}

/// `body` is what goes after the report's number; the last byte is a sum.
fn four_packet(mut body: Body, [first, third, fourth]: [u8; 3], routed: bool) -> Packet {
    body[0] = first | if routed { 0x40 } else { 0 };
    body[2] = third;
    body[3] = fourth;
    let sum = body[..63]
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    body[63] = 0xa1u8.wrapping_sub(sum);
    let mut bytes = [0; FOUR];
    bytes[1..].copy_from_slice(&body);
    Packet {
        bytes,
        kind: Kind::Four,
    }
}

/// What a "1k" device says of its mouse: who, how linked, its charge.
pub fn ask_identity() -> Packet {
    one_packet(IDENTITY, &[])
}

/// The number of the mouse and the link, from the identity.
pub fn told_identity(body: &Body) -> (u16, u8) {
    (u16::from_le_bytes([body[5], body[6]]), body[9] & 0x07)
}

/// The mice a "1k" receiver knows.
pub fn ask_list() -> Packet {
    one_packet(LIST, &[])
}

/// The number of the one that is connected.
pub fn told_list(body: &Body) -> Option<u16> {
    let (all, _) = body.get(2..ONE - 1)?.as_chunks::<5>();
    (all.iter().take(body[1].into()))
        .find(|one| one[4] == 1)
        .map(|one| u16::from_le_bytes([one[2], one[3]]))
}

/// Asks a "4k" receiver to speak: it answers without the mouse.
pub fn ask_hello(routed: bool) -> Packet {
    four_packet([0; FOUR - 1], POWER, routed)
}

/// Whether the hello is that of the other protocol of the same part.
pub fn is_other(hello: &Body) -> bool {
    matches!(hello[6..8], [0x34, 0x34] | [0x2d, 0x36])
}

pub fn ask_version(routed: bool) -> Packet {
    four_packet([0; FOUR - 1], VERSION, routed)
}

/// The "4k" mouse that says this version.
pub fn told_version(version: &Body) -> Option<&'static Model> {
    let number = u16::from_le_bytes([version[4], version[5]]);
    MODELS
        .iter()
        .find(|model| model.kind == Kind::Four && model.number == number)
}

fn word(body: &Body, at: usize) -> u16 {
    u16::from_le_bytes([body[at], body[at + 1]])
}

impl Mouse {
    pub fn name(&self) -> String {
        format!("Keychron {}", self.model.name)
    }

    fn routed(&self) -> bool {
        self.link == 1
    }

    pub fn ask_power(&self) -> Packet {
        match self.model.kind {
            Kind::One => ask_identity(),
            Kind::Four => ask_hello(self.routed()),
        }
    }

    pub fn battery(&self, power: &Body) -> Option<Battery> {
        let (percent, charging) = match self.model.kind {
            Kind::One => (power[10], power[11] & 0x03 == 1),
            Kind::Four => (power[6], matches!(power[5], 1 | 3)),
        };
        (percent <= 100).then_some(Battery { percent, charging })
    }

    pub fn ask_settings(&self) -> Packet {
        match self.model.kind {
            Kind::One => one_packet(STATUS, &[]),
            Kind::Four => four_packet([0; FOUR - 1], READ, self.routed()),
        }
    }

    /// Whether the settings make sense: a mouse that sleeps says nothing.
    pub fn fits(&self, settings: &Body) -> bool {
        let count = self.count(settings);
        (1..=STAGES).contains(&count) && (1..=30_000).contains(&self.stages(settings)[0][0])
    }

    fn count(&self, settings: &Body) -> usize {
        match self.model.kind {
            Kind::One => usize::from(settings[16]),
            Kind::Four => (settings[6] & 0x1f).count_ones() as usize,
        }
    }

    fn active(&self, settings: &Body) -> usize {
        match self.model.kind {
            Kind::One => usize::from(settings[2 + usize::from(self.link.min(2))] & 0x0f),
            Kind::Four => usize::from(settings[7]),
        }
    }

    fn stages(&self, settings: &Body) -> Vec<[u16; 2]> {
        (0..self.count(settings).min(STAGES))
            .map(|at| match self.model.kind {
                Kind::One => [word(settings, 5 + at * 2); 2],
                Kind::Four => [word(settings, 8 + at * 4), word(settings, 10 + at * 4)],
            })
            .collect()
    }

    fn rates(&self) -> &'static [u16] {
        match self.model.kind {
            Kind::One => &ONE_RATES,
            Kind::Four => &FOUR_RATES,
        }
    }

    fn rate(&self, settings: &Body) -> Option<u16> {
        let at = match self.model.kind {
            // The other way of these mice has no rate of its own here.
            Kind::One if self.link > 1 => return None,
            Kind::One => usize::from(settings[2 + usize::from(self.link)] >> 4),
            Kind::Four => match settings[5] {
                0 => 0,
                wire @ 2.. => usize::from(wire - 1),
                1 => return None,
            },
        };
        self.rates().get(at).copied()
    }

    pub fn state(&self, settings: &Body, power: Option<&Body>) -> State {
        let kind = self.model.kind;
        let mut dials = BTreeMap::from([(Dial::Stage, self.active(settings) as u16 + 1)]);
        if let Some(rate) = self.rate(settings) {
            dials.insert(Dial::Rate, rate);
        }
        let (flags, debounce) = match kind {
            Kind::One => (settings[15], settings[17]),
            Kind::Four => (settings[4], settings[54]),
        };
        if u16::from(debounce) <= DEBOUNCE_MOST {
            dials.insert(Dial::Debounce, debounce.into());
        }
        if self.model.sensor {
            let bits = match kind {
                Kind::One => [
                    (Dial::Ripple, 0x04),
                    (Dial::AngleSnap, 0x08),
                    (Dial::MotionSync, 0x10),
                ],
                Kind::Four => [
                    (Dial::Ripple, 0x10),
                    (Dial::AngleSnap, 0x01),
                    (Dial::MotionSync, 0x20),
                ],
            };
            dials.extend(bits.map(|(dial, bit)| (dial, u16::from(flags & bit != 0))));
            if let (Kind::One, lift @ 1..=2) = (kind, flags & 0x03) {
                dials.insert(Dial::LiftOff, u16::from(lift) * 10);
            }
        }
        if kind == Kind::Four {
            dials.insert(Dial::Sleep, word(settings, 52));
        }
        State {
            name: self.name(),
            on_cable: self.link == 0,
            battery: power.and_then(|power| self.battery(power)),
            profile: match kind {
                Kind::One => settings[1].saturating_add(1),
                Kind::Four => power.map_or(0, |power| power[7].min(4)) + 1,
            },
            dials,
            stages: self.stages(settings),
            choices: [
                (Dial::Rate, self.rates().to_vec()),
                (Dial::LiftOff, vec![10, 20]),
                (Dial::Debounce, (0..=DEBOUNCE_MOST).collect()),
                (Dial::Sleep, SLEEPS.to_vec()),
            ]
            .into(),
            dpi: self.model.dpi,
            dpi_step: 50,
            most_stages: STAGES,
            ..Default::default()
        }
    }

    /// The packets that make this change to the settings just read, in order.
    /// `None` for what this mouse doesn't have.
    pub fn tell(&self, change: &Change, settings: &Body) -> Option<Vec<Packet>> {
        if !self.fits(settings) || matches!(change, Change::Colors(_)) {
            return None;
        }
        if let Change::Stages(stages) = change {
            self.checked(stages, settings)?;
        }
        match self.model.kind {
            Kind::One => self.tell_one(change, settings).map(|one| vec![one]),
            Kind::Four => self.tell_four(change, settings),
        }
    }

    fn checked(&self, stages: &[[u16; 2]], settings: &Body) -> Option<()> {
        let (least, most) = self.model.dpi;
        let was = self.stages(settings);
        let good = |dpi: u16| (least..=most).contains(&dpi) && dpi.is_multiple_of(50);
        let all_good = stages.iter().enumerate().all(|(at, &[x, y])| {
            // A step that stays as it was may hold what it likes.
            was.get(at) == Some(&[x, y])
                || good(x) && good(y) && (x == y || self.model.kind == Kind::Four)
        });
        let count = (1..=STAGES).contains(&stages.len()) && self.active(settings) < stages.len();
        (count && all_good).then_some(())
    }

    fn tell_one(&self, change: &Change, settings: &Body) -> Option<Packet> {
        // One step and one rate for each way of connecting: the others stay.
        let link = usize::from(self.link.min(2));
        let dpi = |stages: &[[u16; 2]], active: usize| {
            let mut args = [0; 14];
            for (at, to) in args.iter_mut().take(3).enumerate() {
                *to = settings[2 + at] & 0x0f;
            }
            args[link] = active as u8;
            for at in 0..STAGES {
                let new = stages.get(at).map(|stage| stage[0]);
                let old = word(settings, 5 + at * 2);
                args[3 + at * 2..][..2].copy_from_slice(&new.unwrap_or(old).to_le_bytes());
            }
            args[13] = stages.len() as u8;
            one_packet(SET_DPI, &args)
        };
        let (dial, value) = match change {
            Change::Stages(stages) => return Some(dpi(stages, self.active(settings))),
            Change::Dial(dial, value) => (*dial, *value),
            Change::Colors(_) => return None,
        };
        match dial {
            Dial::Stage => {
                let at = usize::from(value.checked_sub(1)?);
                (at < self.count(settings)).then(|| dpi(&self.stages(settings), at))
            }
            Dial::Rate if self.link < 2 => {
                let gear = ONE_RATES.iter().position(|rate| *rate == value)? as u8;
                let mut gears = [settings[2] >> 4, settings[3] >> 4];
                gears[link] = gear;
                Some(one_packet(SET_RATE, &[gears[0], gears[1], 0, 1, 2]))
            }
            Dial::Debounce => {
                (value <= DEBOUNCE_MOST).then(|| one_packet(SET_DEBOUNCE, &[value as u8]))
            }
            Dial::LiftOff | Dial::AngleSnap | Dial::MotionSync | Dial::Ripple => {
                if !self.model.sensor {
                    return None;
                }
                let flags = settings[15];
                let on = |bit: u8| if flags & bit != 0 { 1 } else { 2 };
                let reversed = if flags & 0x40 != 0 { 2 } else { 1 };
                let mut args = [flags & 0x03, on(0x04), on(0x08), on(0x10), 0, reversed];
                let switch = || (value < 2).then(|| 2 - value as u8);
                match dial {
                    Dial::LiftOff => {
                        args[0] = [10, 20].iter().position(|one| *one == value)? as u8 + 1;
                    }
                    Dial::Ripple => args[1] = switch()?,
                    Dial::AngleSnap => args[2] = switch()?,
                    _ => args[3] = switch()?,
                }
                Some(one_packet(SET_SENSOR, &args))
            }
            _ => None,
        }
    }

    /// The whole block goes back, then the order to keep it.
    fn tell_four(&self, change: &Change, settings: &Body) -> Option<Vec<Packet>> {
        let mut new = [0; FOUR - 1];
        new[4..55].copy_from_slice(&settings[4..55]);
        // The other bits say something else.
        new[4] &= 0xb1;
        match change {
            Change::Colors(_) => return None,
            Change::Stages(stages) => {
                for (at, [x, y]) in stages.iter().enumerate() {
                    new[8 + at * 4..][..2].copy_from_slice(&x.to_le_bytes());
                    new[10 + at * 4..][..2].copy_from_slice(&y.to_le_bytes());
                }
                new[6] = (1u8 << stages.len()) - 1;
            }
            Change::Dial(dial, value) => {
                let value = *value;
                let flag = |new: &mut Body, bit: u8| {
                    (value < 2).then(|| new[4] = (new[4] & !bit) | (bit * value as u8))
                };
                match dial {
                    Dial::Rate => {
                        let at = FOUR_RATES.iter().position(|rate| *rate == value)? as u8;
                        new[5] = if at > 0 { at + 1 } else { 0 };
                    }
                    Dial::Stage => {
                        let at = value.checked_sub(1)?;
                        if usize::from(at) >= self.count(settings) {
                            return None;
                        }
                        new[7] = at as u8;
                    }
                    Dial::Ripple => flag(&mut new, 0x10)?,
                    Dial::AngleSnap => flag(&mut new, 0x01)?,
                    Dial::MotionSync => flag(&mut new, 0x20)?,
                    Dial::Debounce if value <= DEBOUNCE_MOST => new[54] = value as u8,
                    Dial::Sleep if SLEEPS.contains(&value) => {
                        new[50..52].copy_from_slice(&value.to_le_bytes());
                        new[52..54].copy_from_slice(&value.to_le_bytes());
                    }
                    _ => return None,
                }
            }
        }
        Some(vec![
            four_packet(new, WRITE, self.routed()),
            four_packet([0; FOUR - 1], SAVE, self.routed()),
        ])
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn memory(kind: Kind) -> Body {
        let mut body = [0; FOUR - 1];
        match kind {
            Kind::One => {
                body[0] = STATUS;
                body[2..5].copy_from_slice(&[0x21, 0x21, 0x21]);
                for at in 0..STAGES {
                    let dpi = (400 * (at as u16 + 1)).to_le_bytes();
                    body[5 + at * 2..][..2].copy_from_slice(&dpi);
                }
                body[15] = 0x41;
                body[16] = 4;
                body[17] = 4;
            }
            Kind::Four => {
                body[4] = 0xa0;
                body[5] = 3;
                body[6] = 0x0f;
                body[7] = 1;
                for at in 0..STAGES {
                    let dpi = (400 * (at as u16 + 1)).to_le_bytes();
                    body[8 + at * 4..][..2].copy_from_slice(&dpi);
                    body[10 + at * 4..][..2].copy_from_slice(&dpi);
                }
                body[43] = 1;
                body[50..54].copy_from_slice(&[0x58, 0x02, 0x58, 0x02]);
                body[54] = 4;
            }
        }
        body
    }

    /// What the mouse does with a packet.
    fn take(body: &mut Body, packet: &Packet, link: usize) {
        let sent = &packet.bytes()[1..];
        let command = match packet.kind {
            Kind::One => sent[0],
            Kind::Four => sent[0] & 0xbf,
        };
        match (packet.kind, command) {
            (Kind::One, SET_DPI) => {
                for at in 0..3 {
                    body[2 + at] = body[2 + at] & 0xf0 | sent[1 + at];
                }
                body[5..15].copy_from_slice(&sent[4..14]);
                body[16] = sent[14];
            }
            (Kind::One, SET_RATE) => {
                if link < 2 {
                    body[2 + link] = body[2 + link] & 0x0f | sent[1 + link] << 4;
                }
            }
            (Kind::One, SET_SENSOR) => {
                let on = |at: usize, bit: u8| if sent[at] == 1 { bit } else { 0 };
                body[15] = sent[1] | on(2, 4) | on(3, 8) | on(4, 0x10);
                body[15] |= if sent[6] == 2 { 0x40 } else { 0 };
            }
            (Kind::One, SET_DEBOUNCE) => body[17] = sent[1],
            (Kind::Four, 0x04) => body[4..55].copy_from_slice(&sent[4..55]),
            (Kind::Four, 0x0a) => {}
            other => panic!("{other:?}"),
        }
    }

    fn mice() -> impl Iterator<Item = Mouse> {
        MODELS
            .iter()
            .flat_map(|model| [0, 1].map(|link| Mouse { model, link }))
    }

    fn told(mouse: Mouse, body: &mut Body, change: &Change) {
        for packet in mouse.tell(change, body).unwrap() {
            take(body, &packet, mouse.link.into());
        }
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for mouse in mice() {
            let mut body = memory(mouse.model.kind);
            let start = mouse.state(&body, None);
            for &dial in start.dials.keys() {
                let all = match start.choices(dial) {
                    [] if dial == Dial::Stage => vec![1, 2, 3, 4],
                    [] => vec![0, 1],
                    all => all.to_vec(),
                };
                for value in all {
                    told(mouse, &mut body, &Change::Dial(dial, value));
                    let state = mouse.state(&body, None);
                    assert_eq!(state.dials.get(&dial), Some(&value), "{dial:?}");
                }
                told(mouse, &mut body, &Change::Dial(Dial::Stage, 1));
            }
            for dpi in [mouse.model.dpi.0, mouse.model.dpi.1] {
                let stages = vec![[dpi, dpi]; 3];
                told(mouse, &mut body, &Change::Stages(stages.clone()));
                assert_eq!(mouse.state(&body, None).stages, stages);
            }
            // The wheel's direction stays.
            let (at, bit) = match mouse.model.kind {
                Kind::One => (15, 0x40),
                Kind::Four => (4, 0x80),
            };
            assert_ne!(body[at] & bit, 0);
        }
    }

    #[test]
    fn what_a_mouse_does_not_have_makes_no_packet() {
        for mouse in mice() {
            let body = memory(mouse.model.kind);
            for change in [
                Change::Dial(Dial::Rate, 8000),
                Change::Dial(Dial::Stage, 0),
                Change::Dial(Dial::Stage, 5),
                Change::Dial(Dial::LiftOff, 7),
                Change::Dial(Dial::AngleSnap, 2),
                Change::Dial(Dial::Debounce, 21),
                Change::Dial(Dial::Sleep, 90),
                Change::Dial(Dial::Hyper, 1),
                Change::Stages(vec![]),
                Change::Stages(vec![[825, 825]]),
                Change::Stages(vec![[50_000, 50_000]]),
                Change::Colors(vec![[0; 3]]),
            ] {
                assert_eq!(mouse.tell(&change, &body), None, "{change:?}");
            }
            let silent = [0; FOUR - 1];
            assert_eq!(mouse.tell(&Change::Dial(Dial::Debounce, 2), &silent), None);
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        for mouse in mice() {
            let body = memory(mouse.model.kind);
            let mut packets = vec![mouse.ask_power(), mouse.ask_settings()];
            for dial in Dial::ALL {
                for value in 0..=2000 {
                    packets.extend(
                        mouse
                            .tell(&Change::Dial(dial, value), &body)
                            .into_iter()
                            .flatten(),
                    );
                }
            }
            for packet in packets {
                let sent = packet.bytes();
                match packet.kind {
                    Kind::One => assert!(
                        [
                            IDENTITY,
                            STATUS,
                            SET_DPI,
                            SET_RATE,
                            SET_SENSOR,
                            SET_DEBOUNCE
                        ]
                        .contains(&sent[1])
                    ),
                    Kind::Four => {
                        let command = [sent[1] & 0xbf, sent[3], sent[4]];
                        assert!([POWER, READ, WRITE, SAVE].contains(&command));
                        let sum = sent[1..64]
                            .iter()
                            .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
                        assert_eq!(sent[64], 0xa1u8.wrapping_sub(sum));
                    }
                }
            }
        }
    }

    #[test]
    fn an_answer_belongs_to_its_packet() {
        let asked = ask_version(true);
        let mut heard = [0; FOUR];
        heard.copy_from_slice(asked.bytes());
        heard[5] = 0x21;
        heard[6] = 0x06;
        let body = asked.answer(&heard).unwrap();
        assert_eq!(told_version(&body).unwrap().name, "M4 4K");
        assert_eq!(ask_hello(true).answer(&heard), None);
        assert_eq!(asked.answer(&heard[..20]), None);
        let status = one_packet(STATUS, &[]);
        let mut heard = [0; ONE];
        heard[..2].copy_from_slice(&[0x51, STATUS]);
        assert_eq!(status.check(&heard), Answer::Yes);
        assert_eq!(ask_identity().check(&heard), Answer::Other);
        let mut list = [0; FOUR - 1];
        list[1] = 1;
        list[2..7].copy_from_slice(&[0, 0, 0x33, 0xd0, 1]);
        assert_eq!(told_list(&list), Some(0xd033));
    }

    #[test]
    fn numbers_are_one_mouse_each() {
        let mut seen = BTreeSet::new();
        assert!(MODELS.iter().all(|model| seen.insert(model.product)));
        assert!(RECEIVERS.iter().all(|one| seen.insert(*one)));
    }
}
