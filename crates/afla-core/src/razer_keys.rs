//! Razer's keyboards: the brightness of their lights and how often they speak.
//! Nobody has tried one with this app yet. The packets are those of Razer's
//! mice.

use crate::keyboard::{Knob, Setting, State};
use crate::razer::{REPORT, Rates, Report};

/// The numbers a packet can carry: each model takes one of them.
pub const IDS: [u8; 4] = [0x1f, 0x3f, 0x9f, 0xff];
/// Where a packet's own bytes start, after the number of the report.
const ARGS: usize = 9;

const MODELS: [(u16, &str); 42] = [
    (0x0226, "Huntsman Elite"),
    (0x0227, "Huntsman"),
    (0x0228, "BlackWidow Elite"),
    (0x022a, "Cynosa Chroma"),
    (0x0235, "BlackWidow Lite"),
    (0x0237, "BlackWidow Essential"),
    (0x023f, "Cynosa Lite"),
    (0x0241, "BlackWidow 2019"),
    (0x0243, "Huntsman Tournament Edition"),
    (0x024e, "BlackWidow V3"),
    (0x0257, "Huntsman Mini"),
    (0x025a, "BlackWidow V3 Pro"),
    (0x025c, "BlackWidow V3 Pro"),
    (0x025d, "Ornata V2"),
    (0x025e, "Cynosa V2"),
    (0x0266, "Huntsman V2 Analog"),
    (0x026b, "Huntsman V2 Tenkeyless"),
    (0x026c, "Huntsman V2"),
    (0x0282, "Huntsman Mini Analog"),
    (0x0287, "BlackWidow V4"),
    (0x028d, "BlackWidow V4 Pro"),
    (0x028f, "Ornata V3"),
    (0x0290, "DeathStalker V2 Pro"),
    (0x0292, "DeathStalker V2 Pro"),
    (0x0293, "BlackWidow V4 X"),
    (0x0294, "Ornata V3 X"),
    (0x0295, "DeathStalker V2"),
    (0x0296, "DeathStalker V2 Pro TKL"),
    (0x0298, "DeathStalker V2 Pro TKL"),
    (0x02a1, "Ornata V3"),
    (0x02a2, "Ornata V3 X"),
    (0x02a3, "Ornata V3 Tenkeyless"),
    (0x02a5, "BlackWidow V4 75%"),
    (0x02a6, "Huntsman V3 Pro"),
    (0x02a7, "Huntsman V3 Pro Tenkeyless"),
    (0x02b0, "Huntsman V3 Pro Mini"),
    (0x02b9, "BlackWidow V4 Mini HyperSpeed"),
    (0x02ba, "BlackWidow V4 Mini HyperSpeed"),
    (0x02cf, "Huntsman V3 Pro 8KHz"),
    (0x02d5, "BlackWidow V4 TKL HyperSpeed"),
    (0x02d7, "BlackWidow V4 TKL HyperSpeed"),
    (0x0a24, "BlackWidow V3 TK"),
];

pub fn model(product: u16) -> Option<&'static str> {
    Some(MODELS.iter().find(|(one, _)| *one == product)?.1)
}

/// Whether its packets go to the part that Windows sees as a mouse: two models
/// take them elsewhere.
pub fn takes(product: u16, usage: (u16, u16)) -> bool {
    matches!(product, 0x026b | 0x02a7) || usage == (1, 2)
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    let first = |(at, (_, name)): (usize, (u16, &'static str))| {
        let again = MODELS[..at].iter().any(|(_, other)| *other == name);
        (!again).then_some(("Razer", name))
    };
    MODELS.into_iter().enumerate().filter_map(first)
}

fn report(id: u8, class: u8, command: u8, size: u8, args: &[u8]) -> Report {
    let mut bytes = [0; REPORT];
    bytes[2] = id;
    bytes[6..9].copy_from_slice(&[size, class, command]);
    bytes[ARGS..ARGS + args.len()].copy_from_slice(args);
    bytes[89] = bytes[3..89].iter().fold(0, |all, byte| all ^ byte);
    bytes
}

/// A plain read that every model answers: it finds the number of its packets.
pub fn ask_firmware(id: u8) -> Report {
    report(id, 0x00, 0x81, 2, &[])
}

/// The newer keyboards say the brightness in one way, the older in another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lights {
    Newer,
    Older,
}

/// The kept value of the backlight.
const KEPT: [u8; 2] = [1, 5];

impl Lights {
    pub fn ask(self, id: u8) -> Report {
        match self {
            Lights::Newer => report(id, 0x0f, 0x84, 3, &KEPT),
            Lights::Older => report(id, 0x03, 0x83, 3, &KEPT),
        }
    }

    pub fn told(self, heard: &Report) -> u32 {
        (u32::from(heard[ARGS + 2]) * 100 + 127) / 255
    }

    fn tell(self, id: u8, percent: u32) -> Option<Report> {
        let level = u8::try_from((percent.checked_mul(255)? + 50) / 100).ok()?;
        let [store, light] = KEPT;
        let args = [store, light, level];
        Some(match self {
            Lights::Newer => report(id, 0x0f, 0x04, 3, &args),
            Lights::Older => report(id, 0x03, 0x03, 3, &args),
        })
    }
}

/// The rate of the answer to `Rates::ask`.
pub fn told_rate(way: Rates, heard: &Report) -> Option<u32> {
    // The newer way has the rate second, or alone.
    let alone = || {
        let mut moved = *heard;
        moved[ARGS + 1] = moved[ARGS];
        way.told(&moved).filter(|_| way == Rates::Fast)
    };
    way.told(heard).or_else(alone).map(u32::from)
}

/// What the keyboard answered, with the way it did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Told {
    pub brightness: Option<(Lights, u32)>,
    pub rate: Option<(Rates, u32)>,
}

impl Told {
    pub fn state(&self, name: &str) -> State {
        let brightness = self.brightness.map(|(_, now)| {
            let choices = (0..=100).collect();
            (Knob::Brightness, Setting { now, choices })
        });
        let rate = self.rate.map(|(way, now)| {
            let choices = way.all().into_iter().map(u32::from).collect();
            (Knob::Rate, Setting { now, choices })
        });
        State {
            name: format!("Razer {name}"),
            knobs: brightness.into_iter().chain(rate).collect(),
            ..Default::default()
        }
    }

    pub fn tell(&self, id: u8, knob: Knob, value: u32) -> Option<Report> {
        if !self.state("").takes(knob, value) {
            return None;
        }
        match knob {
            Knob::Brightness => self.brightness?.0.tell(id, value),
            // Only the first of the packets a mouse is sent.
            Knob::Rate => {
                let all = self.rate?.0.tell(id, u16::try_from(value).ok()?)?;
                all.first().copied()
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAYS: [(Lights, Rates); 2] =
        [(Lights::Newer, Rates::Fast), (Lights::Older, Rates::Usual)];

    #[test]
    fn says_back_what_it_was_told() {
        for (lights, way) in WAYS {
            let told = Told {
                brightness: Some((lights, 50)),
                rate: Some((way, 1000)),
            };
            for (knob, setting) in told.state("x").knobs {
                for value in setting.choices {
                    let packet = told.tell(0x1f, knob, value).unwrap();
                    // Only the two writes, never anything else.
                    assert!(matches!(
                        packet[7..9],
                        [0x0f, 0x04] | [0x03, 0x03] | [0x00, 0x05] | [0x00, 0x40]
                    ));
                    let heard = match knob {
                        Knob::Brightness => lights.told(&packet),
                        _ => told_rate(way, &packet).unwrap(),
                    };
                    assert_eq!(heard, value);
                }
            }
        }
    }

    #[test]
    fn a_short_answer_has_the_rate_alone() {
        let mut heard = Rates::Fast.ask(0x1f);
        heard[ARGS] = 1;
        assert_eq!(told_rate(Rates::Fast, &heard), Some(8000));
        heard[ARGS..ARGS + 2].copy_from_slice(&[0, 8]);
        assert_eq!(told_rate(Rates::Fast, &heard), Some(1000));
    }

    #[test]
    fn impossible_values_make_nothing() {
        let told = Told {
            brightness: Some((Lights::Older, 0)),
            rate: Some((Rates::Usual, 1000)),
        };
        assert_eq!(told.tell(0x1f, Knob::Brightness, 101), None);
        assert_eq!(told.tell(0x1f, Knob::Rate, 8000), None);
        assert_eq!(Told::default().tell(0x1f, Knob::Rate, 1000), None);
    }

    #[test]
    fn product_ids_are_unique() {
        for (at, (product, _)) in MODELS.iter().enumerate() {
            assert!(MODELS[at + 1..].iter().all(|(other, _)| other != product));
        }
    }
}
