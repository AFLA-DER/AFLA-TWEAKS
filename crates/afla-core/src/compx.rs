//! How the mice built on CompX's radio are asked about their settings: ATK,
//! VXE, Pulsar, VGN, Scyrox, Zaopin and many others. All of them keep their
//! settings in the same places of a memory; each maker writes the DPI in its
//! own way. Nobody has tried one with this app yet.
//!
//! Left out on purpose: the commands that clear the settings, pair a receiver
//! or start an update.

mod models;

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, RATES, State};
use models::{ATK, PULSAR, SEEN};

/// Every packet, the number of the report first.
pub const LONGEST: usize = 17;
const REPORT: u8 = 8;
/// Some answer with this number.
const REPLY: u8 = 9;
/// Every packet, and every value in the memory, adds up to this.
const WHOLE: u8 = 0x55;

mod command {
    pub const HELLO: u8 = 1;
    pub const TAKE: u8 = 3;
    pub const POWER: u8 = 4;
    pub const WRITE: u8 = 7;
    pub const READ: u8 = 8;
    pub const WHO: u8 = 0x10;
}

/// Where each value is.
mod place {
    pub const RATE: u16 = 0;
    pub const COUNT: u16 = 2;
    pub const STAGE: u16 = 4;
    pub const LIFT: u16 = 10;
    pub const DPI: u16 = 12;
    pub const DEBOUNCE: u16 = 169;
    pub const MOTION: u16 = 171;
    pub const SLEEP: u16 = 173;
    pub const SNAP: u16 = 175;
    pub const RIPPLE: u16 = 177;
    /// For how long the sensor stays awake: some makers keep it as `SLEEP`.
    pub const AWAKE: u16 = 183;
    pub const WIDE_DPI: u16 = 0x1b00;
}

/// How a mouse writes a DPI down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scale {
    /// Of ten up to 10 000, of fifty up to 30 000, then of a hundred.
    Tens { most: u16 },
    /// Of fifty, and of a hundred after 30 000.
    Fifties { least: u16, most: u16 },
    /// From 200, of a hundred.
    Hundreds { most: u16 },
    /// Of fifty with numbers left out, and of a hundred after 10 000.
    Gaps,
    /// Two bytes for each way, the highest ones halved where the sensor wants.
    Wide { most: u16, halved: bool },
    /// Of ten up to 10 000, of a hundred up to 30 000, then of two hundred.
    Uneven,
}

/// The numbers `Scale::Gaps` never uses.
const GAPS: [u8; 35] = [
    7, 13, 20, 26, 33, 40, 46, 53, 60, 66, 73, 80, 86, 93, 100, 106, 113, 120, 126, 133, 140, 146,
    153, 160, 166, 173, 180, 186, 193, 200, 206, 213, 220, 226, 233,
];
/// After it the widest sensors keep half of the value.
const HALVED: u32 = 42_002;

impl Scale {
    /// The lowest, the highest, and what every value the app offers is a
    /// multiple of.
    fn range(self) -> (u16, u16, u16) {
        let step = |most| if most > 30_000 { 100 } else { 50 };
        match self {
            Scale::Tens { most } => (100, most, step(most)),
            Scale::Fifties { least, most } if most > 30_000 => (least.max(100), most, 100),
            Scale::Fifties { least, most } => (least, most, 50),
            Scale::Hundreds { most } => (200, most, 100),
            Scale::Gaps => (200, 18_000, 100),
            Scale::Wide { most, .. } => (50, most, 50),
            Scale::Uneven => (200, 45_000, 200),
        }
    }

    fn is_wide(self) -> bool {
        matches!(self, Scale::Wide { .. })
    }

    /// A DPI as its number and what goes in its half of the last byte.
    fn number(self, dpi: u16) -> Option<(u16, u8)> {
        let dpi = u32::from(dpi);
        let (number, mark) = match self {
            Scale::Tens { .. } => {
                let (half, mark) = if dpi > 30_000 { (dpi / 2, 1) } else { (dpi, 0) };
                if half > 10_000 {
                    ((half - 10_050) / 50, mark | 2)
                } else {
                    ((half / 10).checked_sub(1)?, mark)
                }
            }
            Scale::Fifties { .. } if dpi > 30_000 => (dpi / 100 - 1, 1),
            Scale::Fifties { .. } => ((dpi / 50).checked_sub(1)?, 0),
            Scale::Hundreds { .. } => (dpi.checked_sub(200)? / 100, 0),
            Scale::Gaps => {
                let (half, mark) = if dpi > 10_000 { (dpi / 2, 2) } else { (dpi, 0) };
                let mut used = (1..=235u8).filter(|one| !GAPS.contains(one));
                (used.nth((half / 50).checked_sub(1)? as usize)?.into(), mark)
            }
            Scale::Wide { halved, .. } if halved && dpi >= HALVED => (dpi / 2 - 1, 1),
            Scale::Wide { .. } => (dpi.checked_sub(1)?, 0),
            Scale::Uneven if dpi > 30_000 => (dpi / 200, 3),
            Scale::Uneven if dpi > 10_000 => (dpi / 100, 2),
            Scale::Uneven => ((dpi / 10).checked_sub(1)?, 0),
        };
        Some((number as u16, mark))
    }

    fn dpi(self, number: u16, mark: u8) -> Option<u16> {
        let number = u32::from(number);
        let dpi = match (self, mark) {
            (Scale::Tens { .. }, _) => {
                let one = if mark & 2 == 0 {
                    (number + 1) * 10
                } else {
                    10_050 + number * 50
                };
                one << (mark & 1)
            }
            (Scale::Fifties { .. }, 0 | 1) => ((number + 1) * 50) << mark,
            (Scale::Hundreds { .. }, 0) => 200 + number * 100,
            (Scale::Gaps, 0 | 2) => {
                let mut used = (1..=235).filter(|one| !GAPS.contains(one));
                let place = used.position(|one| u32::from(one) == number)?;
                ((place as u32 + 1) * 50) << (mark / 2)
            }
            (Scale::Wide { .. }, 0 | 1) => (number + 1) << mark,
            (Scale::Uneven, 0) => (number + 1) * 10,
            (Scale::Uneven, 2) => number * 100,
            (Scale::Uneven, 3) => number * 200,
            _ => return None,
        };
        dpi.try_into().ok()
    }

    fn pack(self, dpi: [u16; 2]) -> Option<Vec<u8>> {
        let (least, most, _) = self.range();
        let fits = |one: &u16| (least..=most).contains(one);
        let ((x, a), (y, b)) = (self.number(dpi[0])?, self.number(dpi[1])?);
        let ([low, high], [other, top]) = (x.to_le_bytes(), y.to_le_bytes());
        let mut row = if self.is_wide() {
            vec![low, high, other, top, a | b << 4]
        } else {
            vec![low, other, (high << 2 | a) | (top << 2 | b) << 4]
        };
        row.push(rest(&row));
        // What it can't say back as it was asked is not told at all.
        (dpi.iter().all(fits) && self.unpack(&row) == Some(dpi)).then_some(row)
    }

    fn unpack(self, row: &[u8]) -> Option<[u16; 2]> {
        let (values, _) = row.split_at_checked(row.len().checked_sub(1)?)?;
        if rest(values) != *row.last()? {
            return None;
        }
        let ((x, y), marks) = match *values {
            [a, b, c, d, marks] if self.is_wide() => {
                if marks & 0xcc != 0 {
                    return None;
                }
                let two = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
                (two, marks)
            }
            [x, y, marks] if !self.is_wide() => {
                let whole = |low: u8, high: u8| u16::from(low) | u16::from(high & 3) << 8;
                ((whole(x, marks >> 2), whole(y, marks >> 6)), marks)
            }
            _ => return None,
        };
        Some([self.dpi(x, marks & 3)?, self.dpi(y, marks >> 4 & 3)?])
    }
}

/// What makes the bytes add up.
fn rest(bytes: &[u8]) -> u8 {
    let sum = bytes.iter().fold(0u8, |sum, one| sum.wrapping_add(*one));
    WHOLE.wrapping_sub(sum)
}

/// The lift-offs of a mouse, in tenths of a millimeter, each with its number.
type Lifts = &'static [(u8, u16)];
const TWO: Lifts = &[(1, 10), (2, 20)];
const THREE: Lifts = &[(3, 7), (1, 10), (2, 20)];
const ELEVEN: Lifts = &[
    (1, 7),
    (2, 8),
    (3, 9),
    (4, 10),
    (5, 11),
    (6, 12),
    (7, 13),
    (8, 14),
    (9, 15),
    (10, 16),
    (11, 17),
];
const FIVE: Lifts = &[(1, 7), (2, 9), (3, 12), (4, 14), (5, 16)];

/// Where a mouse keeps how long it waits before it sleeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sleep {
    None,
    One,
    /// In two places, always the same.
    Both,
}

/// What a mouse has besides its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Has {
    scale: Scale,
    stages: u8,
    lifts: Lifts,
    sleep: Sleep,
    debounce: bool,
    motion: bool,
    /// It is sure where its angle snapping is.
    snap: bool,
    ripple: bool,
    /// Its polling rate is where the others keep it.
    rate: bool,
    /// It wants to be told when a program starts and stops asking.
    taken: bool,
}

const USUAL: Has = Has {
    scale: Scale::Fifties {
        least: 50,
        most: 26_000,
    },
    stages: 8,
    lifts: THREE,
    sleep: Sleep::One,
    debounce: true,
    motion: true,
    snap: true,
    ripple: true,
    rate: true,
    taken: false,
};
const P3950: Scale = Scale::Fifties {
    least: 50,
    most: 30_000,
};
const NEWEST: Scale = Scale::Wide {
    most: 50_000,
    halved: true,
};

/// A mouse and how it is connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub maker: &'static str,
    pub name: &'static str,
    has: Has,
    pub on_cable: bool,
    /// The most times a second it can speak as it is connected.
    fastest: u16,
}

const fn mouse(
    maker: &'static str,
    name: &'static str,
    has: Has,
    on_cable: bool,
    fastest: u16,
) -> Mouse {
    Mouse {
        maker,
        name,
        has,
        on_cable,
        fastest,
    }
}

const ATK_VENDOR: u16 = 0x373b;
const COMPX: u16 = 0x3554;
const PULSAR_VENDOR: u16 = 0x3710;
const ARESON: u16 = 0x25a7;
const ENDGAME: u16 = 0x3367;
const HATOR: u16 = 0x379a;
const DAREU: u16 = 0x260d;

/// Those of CompX's numbers that aren't of ATK: each maker has its own.
const GRAVASTAR: [u16; 6] = [0xf54b, 0xf575, 0xf548, 0xf577, 0xf576, 0xf549];
const TEEVOLUTION: [u16; 4] = [0xf520, 0xf522, 0xf523, 0xf5bb];
const SCYROX: [u16; 4] = [0xf515, 0xf517, 0xf5f6, 0xf5f7];
const ZAOPIN: [u16; 3] = [0xf524, 0xf526, 0xf527];
const NORDIC: [u16; 3] = [0xf507, 0xf508, 0xf509];
const REDRAGON: u16 = 0xfb35;

/// VXE's first mice, and where each one takes its settings in the usual way.
const R1: [[u8; 2]; 7] = [[2, 11], [2, 12], [2, 27], [2, 28], [2, 29], [2, 32], [2, 8]];
/// Their receivers that keep all but the DPI and the sleep elsewhere.
const R1_ELSEWHERE: [(u16, u16); 2] = [(ATK_VENDOR, 0x1085), (COMPX, 0xf58e)];

/// How a device is asked which mouse it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Known {
    /// Its number is enough.
    Mouse(Mouse),
    /// It has to be asked.
    Ask(Packet),
}

/// What a device answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    Mouse(Mouse),
    /// Only the receiver answers.
    Asleep,
    /// Not one this app knows: nothing is changed in it.
    Unknown,
}

pub fn find(vendor: u16, product: u16) -> Option<Known> {
    let known = |maker, name, has, on_cable, fastest| {
        Some(Known::Mouse(mouse(maker, name, has, on_cable, fastest)))
    };
    let asks = |command, rest: &[u8]| Some(Known::Ask(Packet::new(command, 0, rest, None)));
    // The first four bytes are of the app's choice.
    let hello = || asks(command::HELLO, &[0x4f, 0x4d, 0x53, 0x01, 0, 0, 0, 0]);
    let atlantis = Has {
        lifts: TWO,
        ..USUAL
    };
    let endgame = Has {
        scale: Scale::Fifties {
            least: 50,
            most: 12_800,
        },
        lifts: TWO,
        sleep: Sleep::None,
        debounce: false,
        motion: false,
        snap: false,
        ripple: false,
        ..USUAL
    };
    match (vendor, product) {
        (COMPX, 0xf50f) => known("Lamzu", "Atlantis", atlantis, true, 1000),
        (COMPX, 0xf50d) => known("Lamzu", "Atlantis", atlantis, false, 1000),
        (COMPX, 0xf510) => known("Lamzu", "Atlantis", atlantis, false, 4000),
        (COMPX, 0xfb56) => known("VGN", "Dragonfly F2 Master+", USUAL, false, 8000),
        (COMPX, 0xfb57) => known("VGN", "Dragonfly F2 Master+", USUAL, true, 8000),
        (COMPX, 0xf521) => known("Fantech", "Helios II Pro", USUAL, false, 4000),
        (COMPX, 0xf500) => {
            let nex = Has {
                scale: Scale::Fifties {
                    least: 400,
                    most: 12_000,
                },
                stages: 7,
                lifts: &[],
                sleep: Sleep::None,
                motion: false,
                ..USUAL
            };
            known("Noir Gear", "M1-NEX", nex, true, 1000)
        }
        (COMPX, 0xfb36) => {
            let Mouse { has, .. } = REDRAGON_ULT;
            known("Redragon", "M933-ULT", has, true, 1000)
        }
        (HATOR, 0x0cec) => {
            let quasar = Has {
                scale: P3950,
                stages: 6,
                ..USUAL
            };
            known("Hator", "Quasar 3 Ultra 8K", quasar, false, 8000)
        }
        (DAREU, 0x1117) => known("Dareu", "A950 PRO Mg", dareu(26_000), true, 1000),
        (DAREU, 0x1114) => known("Dareu", "A950 PRO Mg", dareu(26_000), false, 4000),
        (DAREU, 0x1196) => known("Dareu", "A950 Wing", dareu(30_000), true, 8000),
        (DAREU, 0x1154) => hello(),
        (ENDGAME, 0x1962 | 0x1972) => known("Endgame Gear", "OP1we", endgame, true, 1000),
        (ENDGAME, 0x1961 | 0x1970) => known("Endgame Gear", "OP1we", endgame, false, 1000),
        (ENDGAME, 0x1960 | 0x1968 | 0x1982) => known("Endgame Gear", "XM2we", endgame, false, 1000),
        (COMPX, REDRAGON) | (PULSAR_VENDOR | ARESON, _) => match (vendor, product) {
            // These speak in other ways.
            (PULSAR_VENDOR, 0x5405 | 0x7401 | 0x3404 | 0x5402 | 0x5403 | 0x5406) => None,
            (ARESON, one) if one != 0xfa7b && one != 0xfa7c => None,
            _ => hello(),
        },
        (COMPX, one)
            if [&GRAVASTAR[..], &TEEVOLUTION, &SCYROX, &ZAOPIN, &NORDIC]
                .concat()
                .contains(&one) =>
        {
            hello()
        }
        (ATK_VENDOR, _) => asks(command::WHO, &[]),
        (COMPX, 0xf58a | 0xf58e) => asks(command::WHO, &[]),
        (COMPX, one)
            if ATK
                .iter()
                .any(|row| (row.vendor, row.product) == (COMPX, one)) =>
        {
            asks(command::WHO, &[])
        }
        _ => None,
    }
}

/// Dareu's: only the rate and the DPI are known to be in their usual places.
const fn dareu(most: u16) -> Has {
    Has {
        scale: Scale::Fifties { least: 100, most },
        lifts: &[],
        sleep: Sleep::None,
        debounce: false,
        motion: false,
        snap: false,
        ripple: false,
        ..USUAL
    }
}

const REDRAGON_ULT: Mouse = mouse(
    "Redragon",
    "M933-ULT",
    Has {
        scale: Scale::Uneven,
        stages: 5,
        // It isn't known how it keeps this one.
        lifts: &[],
        ..USUAL
    },
    false,
    8000,
);

/// Who it is, from what it answered to `Known::Ask`.
pub fn told(vendor: u16, product: u16, reply: &[u8]) -> Who {
    let Some([a, b, c, d, cid, mid, kind, ..]) = reply.get(6..) else {
        return Who::Unknown;
    };
    if reply[1] == command::WHO {
        return match [*a, *b] {
            [0, 0] => Who::Asleep,
            code => atk(vendor, product, code).map_or(Who::Unknown, Who::Mouse),
        };
    }
    let _ = (c, d);
    if [*cid, *mid] == [0, 0] && vendor != ARESON {
        return Who::Asleep;
    }
    let on_cable = matches!(kind, 2 | 3);
    let fastest = match kind {
        1 => 4000,
        4 => 2000,
        3 | 5 => 8000,
        _ => 1000,
    };
    let is = |maker, name, has| Who::Mouse(mouse(maker, name, has, on_cable, fastest));
    let taken = Has {
        taken: true,
        ..USUAL
    };
    let deep = Has {
        scale: P3950,
        stages: 5,
        sleep: Sleep::Both,
        ..USUAL
    };
    let newest = Has {
        scale: NEWEST,
        lifts: FIVE,
        ..deep
    };
    match (vendor, product, *cid, *mid) {
        // The receiver takes other mice too.
        (DAREU, _, 10, 13) => Who::Mouse(mouse("Dareu", "A950 Wing", dareu(30_000), false, 8000)),
        (COMPX, REDRAGON, 0x17, 0x2f) => Who::Mouse(REDRAGON_ULT),
        (COMPX, one, 14, _) if TEEVOLUTION.contains(&one) => {
            let terra = Has {
                scale: Scale::Fifties {
                    least: 50,
                    most: 42_000,
                },
                stages: 4,
                ..taken
            };
            is("Teevolution", "Terra Pro", terra)
        }
        (COMPX, one, _, mid) if GRAVASTAR.contains(&one) => {
            let deep = matches!(mid, 3..=5);
            let scale = Scale::Fifties {
                least: 50,
                most: if deep { 32_000 } else { 26_000 },
            };
            let lifts = if deep { THREE } else { TWO };
            let has = Has {
                scale,
                lifts,
                ..taken
            };
            is("GravaStar", "", has)
        }
        (COMPX, one, 0x3e, mid) if SCYROX.contains(&one) => match mid {
            5 => is("Scyrox", "V8S", newest),
            1 | 10 | 11 => is("Scyrox", "V8", deep),
            2 | 12 | 13 => is("Scyrox", "V6", deep),
            _ => Who::Unknown,
        },
        (COMPX, one, 0x7c, mid) if SCYROX.contains(&one) => {
            let up_to = |most| Has {
                scale: Scale::Wide { most, halved: true },
                ..newest
            };
            match mid {
                0x0e => is("Attack Shark", "RS3 Ultra", up_to(52_000)),
                0x13 => is("Attack Shark", "V2 Air", up_to(60_000)),
                5 => {
                    let v8 = Has {
                        scale: Scale::Fifties {
                            least: 50,
                            most: 42_000,
                        },
                        stages: 6,
                        lifts: &[],
                        sleep: Sleep::One,
                        ..deep
                    };
                    is("Attack Shark", "V8", v8)
                }
                _ => Who::Unknown,
            }
        }
        (COMPX, one, 7, mid) if ZAOPIN.contains(&one) => {
            let old = Has {
                lifts: &[],
                ..USUAL
            };
            let new = Has {
                scale: P3950,
                ..USUAL
            };
            match mid {
                1 => is("Zaopin", "Z1 Pro", old),
                2 | 11 => is("Zaopin", "Z2", old),
                3 => is("Zaopin", "Z2 mini", old),
                4 => is("Zaopin", "Z1 Pro Max", new),
                5 => is("Zaopin", "Z2 Max", new),
                6 => is("Zaopin", "Z2 mini Max", new),
                _ => Who::Unknown,
            }
        }
        (COMPX | PULSAR_VENDOR, one, cid, mid) if vendor != COMPX || NORDIC.contains(&one) => {
            let code = u16::from_be_bytes([cid, mid]);
            let row = PULSAR.iter().find(|(_, codes)| codes.contains(&code));
            let has = if vendor == COMPX {
                // Its sleep is kept in another place, with another meaning.
                Has {
                    lifts: TWO,
                    sleep: Sleep::None,
                    ..taken
                }
            } else {
                Has {
                    scale: Scale::Tens { most: 32_000 },
                    sleep: Sleep::Both,
                    ..taken
                }
            };
            row.map_or(Who::Unknown, |(name, _)| is("Pulsar", name, has))
        }
        (ARESON, _, cid, mid) => {
            let of = |least, most, stages, sleep| Has {
                scale: Scale::Fifties { least, most },
                stages,
                sleep,
                ..taken
            };
            let (maker, name, has) = match [cid, mid] {
                [0x2a, 0x02] => ("Fallen", "Pantera Pro", of(100, 26_000, 8, Sleep::Both)),
                [0x27, 0x01] => ("Lamzu", "Atlantis OG", of(50, 26_000, 5, Sleep::None)),
                [0x08, 0x07] => ("Ardor Gaming", "Ulta", of(50, 26_000, 6, Sleep::Both)),
                // It doesn't say who it is, or only that it is a Pulsar.
                [0, 0] | [0x57, _] => ("Pulsar", "X2", of(50, 20_000, 4, Sleep::Both)),
                _ => return Who::Unknown,
            };
            let on_cable = product == 0xfa7b;
            Who::Mouse(mouse(maker, name, has, on_cable, 1000))
        }
        _ => Who::Unknown,
    }
}

/// The mouse of ATK or VXE with this answer. `None` when two of them share it
/// and keep the DPI in different ways, or when it is not in the table.
fn atk(vendor: u16, product: u16, code: [u8; 2]) -> Option<Mouse> {
    const RECEIVERS: [u16; 8] = [
        0x1040, 0x101a, 0x101b, 0x1085, 0x10c9, 0x11d9, 0x1278, 0x133f,
    ];
    const SLOW: [u16; 3] = [0x101a, 0x10c9, 0x133f];
    let of = |all: &mut dyn Iterator<Item = &'static models::Atk>| all.collect::<Vec<_>>();
    let ours = || ATK.iter().filter(|row| row.vendor == vendor);
    let by_product = of(&mut ours().filter(|row| row.product == product));
    let both = of(&mut by_product.iter().copied().filter(|row| row.code == code));
    // The table has some answers twice: these mice are told one by one.
    let seen = SEEN
        .iter()
        .filter(|row| (row.vendor, row.code) == (vendor, code));
    let seen = of(&mut seen.map(|row| row as &'static models::Atk));
    let rows = match (both.is_empty(), by_product.is_empty()) {
        _ if !seen.is_empty() => seen,
        (false, _) => both,
        // Many makers share the numbers of COMPX.
        (true, false) if vendor == COMPX => return None,
        (true, false) => by_product.clone(),
        (true, true) => of(&mut ours().filter(|row| row.code == code)),
    };
    let first = *rows.first()?;
    if rows.iter().any(|row| row.scale != first.scale) {
        return None;
    }
    let same = rows.iter().all(|row| row.name == first.name);
    let r1 = R1.contains(&code) && (vendor == COMPX || product == 0x1085);
    let elsewhere = r1 && R1_ELSEWHERE.contains(&(vendor, product));
    // Whether the others take settings is not known.
    let takes = match (vendor, product) {
        (COMPX, 0xf58a) => matches!(code, [2, 27 | 28 | 8]),
        (COMPX, 0xf58c) => matches!(code, [2, 27 | 28]),
        (COMPX, 0xf58f) => code == [2, 32],
        _ => true,
    };
    if !takes {
        return None;
    }
    // Only those seen one by one have a sure lift-off and angle snapping.
    let lifts = match code {
        _ if elsewhere => &[],
        _ if r1 => TWO,
        [2, 83] => TWO,
        [2, 37 | 39] => THREE,
        [1, 3 | 8 | 62 | 31 | 52] if vendor == ATK_VENDOR => ELEVEN,
        _ => &[],
    };
    let snap = r1 || (vendor == ATK_VENDOR && matches!(code, [2, 37 | 39 | 83] | [1, 3 | 62]));
    let has = Has {
        scale: first.scale,
        stages: if r1 { 8 } else { 6 },
        lifts,
        sleep: Sleep::One,
        debounce: !elsewhere,
        motion: !elsewhere,
        snap: snap && !elsewhere,
        ripple: !elsewhere,
        rate: !elsewhere,
        taken: false,
    };
    let slow = r1 || SLOW.contains(&product) || rows.iter().any(|row| row.slow);
    let in_the_air = by_product.is_empty()
        || (vendor == ATK_VENDOR && RECEIVERS.contains(&product))
        || (vendor == COMPX && matches!(product, 0xf58a | 0xf58e));
    Some(mouse(
        first.maker,
        if same { first.name } else { "" },
        has,
        !in_the_air,
        if slow { 1000 } else { 8000 },
    ))
}

/// Every mouse, its maker and its name, for the list of the app.
pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    const OTHERS: [(&str, &str); 28] = [
        ("Lamzu", "Atlantis"),
        ("Lamzu", "Atlantis OG"),
        ("Attack Shark", "RS3 Ultra"),
        ("Attack Shark", "V2 Air"),
        ("Attack Shark", "V8"),
        ("Scyrox", "V6"),
        ("Scyrox", "V8"),
        ("Scyrox", "V8S"),
        ("VGN", "Dragonfly F2 Master+"),
        ("Zaopin", "Z1 Pro"),
        ("Zaopin", "Z1 Pro Max"),
        ("Zaopin", "Z2"),
        ("Zaopin", "Z2 Max"),
        ("Zaopin", "Z2 mini"),
        ("Zaopin", "Z2 mini Max"),
        ("Endgame Gear", "OP1we"),
        ("Endgame Gear", "XM2we"),
        ("GravaStar", "Mercury M1 Pro"),
        ("Teevolution", "Terra Pro"),
        ("Fantech", "Helios II Pro"),
        ("Noir Gear", "M1-NEX"),
        ("Redragon", "M933-ULT"),
        ("Hator", "Quasar 3 Ultra 8K"),
        ("Dareu", "A950 PRO Mg"),
        ("Dareu", "A950 Wing"),
        ("Fallen", "Pantera Pro"),
        ("Ardor Gaming", "Ulta"),
        ("Pulsar", "X2"),
    ];
    let atk = ATK.iter().map(|row| (row.maker, row.name));
    let pulsar = PULSAR.iter().map(|(name, _)| ("Pulsar", *name));
    atk.chain(OTHERS).chain(pulsar)
}

/// A packet, and the place its answer is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet([u8; LONGEST]);

/// What an answer to a packet is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Yes(Vec<u8>),
    /// This mouse doesn't have it.
    No,
}

impl Packet {
    /// `len`: how many bytes are asked for, when it isn't those sent.
    fn new(command: u8, at: u16, rest_of: &[u8], len: Option<u8>) -> Packet {
        let mut all = [0; LONGEST];
        let [high, low] = at.to_be_bytes();
        let len = len.unwrap_or(rest_of.len() as u8);
        all[..6].copy_from_slice(&[REPORT, command, 0, high, low, len]);
        all[6..6 + rest_of.len()].copy_from_slice(rest_of);
        all[LONGEST - 1] = rest(&all[..LONGEST - 1]);
        Packet(all)
    }

    pub fn bytes(&self) -> &[u8; LONGEST] {
        &self.0
    }

    /// `None` for the answer to something else.
    pub fn answer(&self, heard: &[u8]) -> Option<Heard> {
        let heard = heard.get(..LONGEST)?;
        let ours = matches!(heard[0], REPORT | REPLY) && heard[1] == self.0[1];
        let about_memory = matches!(self.0[1], command::READ | command::WRITE);
        if !ours || (about_memory && heard[3..5] != self.0[3..5]) {
            return None;
        }
        Some(if heard[2] == 0 {
            Heard::Yes(heard.to_vec())
        } else {
            Heard::No
        })
    }
}

/// The parts of the memory that were read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory(BTreeMap<u16, u8>);

impl Memory {
    /// Keeps what `asked` was answered.
    pub fn keep(&mut self, asked: &Packet, reply: &[u8]) {
        let start = u16::from_be_bytes([asked.0[3], asked.0[4]]);
        let len = usize::from(asked.0[5]);
        let bytes = reply.get(6..6 + len).unwrap_or_default();
        self.0.extend((start..).zip(bytes.iter().copied()));
    }

    fn row(&self, at: u16, len: u16) -> Option<Vec<u8>> {
        (at..at + len).map(|at| self.0.get(&at).copied()).collect()
    }

    /// A value, if the byte after it says it is whole.
    fn value(&self, at: u16) -> Option<u8> {
        let row = self.row(at, 2)?;
        (rest(&row[..1]) == row[1]).then_some(row[0])
    }
}

const DEBOUNCES: [u16; 6] = [1, 2, 4, 8, 12, 15];
const SLEEPS: [u16; 7] = [30, 60, 120, 180, 300, 1200, 1800];

impl Mouse {
    /// Tells it that the app starts asking, or stops. `None` for one that
    /// doesn't want to know.
    pub fn take(&self, starts: bool) -> Option<Packet> {
        let take = Packet::new(command::TAKE, 0, &[starts.into()], Some(0));
        self.has.taken.then_some(take)
    }

    /// The mouse, and not its receiver, answered to `take`.
    pub fn is_awake(reply: &[u8]) -> bool {
        reply.get(6) == Some(&1)
    }

    pub fn ask_power(&self) -> Packet {
        Packet::new(command::POWER, 0, &[], None)
    }

    pub fn battery(&self, reply: &[u8]) -> Option<Battery> {
        let [percent, charging, ..] = *reply.get(6..)? else {
            return None;
        };
        (1..=100).contains(&percent).then_some(Battery {
            percent,
            charging: charging == 1,
        })
    }

    /// Everything to read, a piece at a time.
    pub fn asks(&self) -> Vec<Packet> {
        let (at, wide) = self.stage_at(0);
        let last = at + u16::from(self.has.stages) * wide;
        [(0, 12), (at, last), (place::DEBOUNCE, place::AWAKE + 2)]
            .into_iter()
            .flat_map(|(from, to)| {
                // Whole rows only.
                let step = if wide == 6 { 6 } else { 8 };
                let pieces = (from..to).step_by(step);
                pieces.map(move |at| {
                    let len = (to - at).min(step as u16) as u8;
                    Packet::new(command::READ, at, &[], Some(len))
                })
            })
            .collect()
    }

    fn stage_at(&self, stage: u16) -> (u16, u16) {
        match self.has.scale.is_wide() {
            true => (place::WIDE_DPI + stage * 6, 6),
            false => (place::DPI + stage * 4, 4),
        }
    }

    /// The steps, only when every one of them can be read.
    fn stages(&self, memory: &Memory) -> Option<Vec<[u16; 2]>> {
        let count = memory.value(place::COUNT)?;
        if !(1..=self.has.stages).contains(&count) {
            return None;
        }
        (0..count.into())
            .map(|stage| {
                let (at, len) = self.stage_at(stage);
                self.has.scale.unpack(&memory.row(at, len)?)
            })
            .collect()
    }

    fn rates(&self) -> Vec<u16> {
        let all = RATES.into_iter();
        all.filter(|rate| *rate <= self.fastest).collect()
    }

    /// Where a switch or a plain number is.
    fn plain(&self, dial: Dial) -> Option<u16> {
        let has = self.has;
        let (there, at) = match dial {
            Dial::Debounce => (has.debounce, place::DEBOUNCE),
            Dial::MotionSync => (has.motion, place::MOTION),
            Dial::AngleSnap => (has.snap, place::SNAP),
            Dial::Ripple => (has.ripple, place::RIPPLE),
            _ => return None,
        };
        there.then_some(at)
    }

    /// Everything it said, as the app shows it.
    pub fn state(&self, memory: &Memory, power: Option<&[u8]>) -> State {
        let has = self.has;
        let stages = self.stages(memory).unwrap_or_default();
        let mut dials = BTreeMap::new();
        if has.rate {
            let rate = memory.value(place::RATE).and_then(told_rate);
            dials.extend(rate.map(|rate| (Dial::Rate, rate)));
        }
        let stage = memory.value(place::STAGE).map(|one| u16::from(one) + 1);
        let stage = stage.filter(|stage| usize::from(*stage) <= stages.len());
        dials.extend(stage.map(|stage| (Dial::Stage, stage)));
        let lift = memory.value(place::LIFT);
        let lift = has.lifts.iter().find(|(code, _)| Some(*code) == lift);
        dials.extend(lift.map(|(_, height)| (Dial::LiftOff, *height)));
        for dial in [
            Dial::Debounce,
            Dial::MotionSync,
            Dial::AngleSnap,
            Dial::Ripple,
        ] {
            let most = if dial == Dial::Debounce { 30 } else { 1 };
            let value = self.plain(dial).and_then(|at| memory.value(at));
            let value = value.filter(|value| *value <= most);
            dials.extend(value.map(|value| (dial, value.into())));
        }
        if has.sleep != Sleep::None {
            let tens = memory.value(place::SLEEP).filter(|tens| *tens > 0);
            dials.extend(tens.map(|tens| (Dial::Sleep, u16::from(tens) * 10)));
        }
        let (least, most, step) = has.scale.range();
        let lifts = has.lifts.iter().map(|(_, height)| *height).collect();
        State {
            name: format!("{} {}", self.maker, self.name).trim().into(),
            on_cable: self.on_cable,
            battery: power.and_then(|power| self.battery(power)),
            profile: 1,
            dials,
            choices: [
                (Dial::Rate, self.rates()),
                (Dial::LiftOff, lifts),
                (Dial::Debounce, DEBOUNCES.to_vec()),
                (Dial::Sleep, SLEEPS.to_vec()),
            ]
            .into(),
            dpi: (least, most),
            dpi_step: step,
            most_stages: stages.len(),
            same_stages: true,
            stages,
            ..Default::default()
        }
    }

    /// What tells a change, in turn, from what the mouse has now. `None` for
    /// a value it doesn't have.
    pub fn tell(&self, change: &Change, now: &State) -> Option<Vec<Packet>> {
        let write = |at: u16, row: &[u8]| Packet::new(command::WRITE, at, row, None);
        let one = |at: u16, value: u8| write(at, &[value, rest(&[value])]);
        match change {
            Change::Dial(dial, _) if !now.dials.contains_key(dial) => None,
            Change::Dial(..) if !now.takes(change) => None,
            Change::Dial(Dial::Rate, rate) => Some(vec![one(place::RATE, rate_code(*rate)?)]),
            Change::Dial(Dial::Stage, stage) => {
                let there = (1..=now.stages.len() as u16).contains(stage);
                there.then(|| vec![one(place::STAGE, *stage as u8 - 1)])
            }
            Change::Dial(Dial::LiftOff, height) => {
                let mut lifts = self.has.lifts.iter();
                let (code, _) = lifts.find(|(_, one)| one == height)?;
                Some(vec![one(place::LIFT, *code)])
            }
            Change::Dial(Dial::Sleep, seconds) => {
                let tens = (seconds / 10) as u8;
                let mut all = vec![one(place::SLEEP, tens)];
                if self.has.sleep == Sleep::Both {
                    all.push(one(place::AWAKE, tens));
                }
                Some(all)
            }
            Change::Dial(dial, value) => Some(vec![one(self.plain(*dial)?, *value as u8)]),
            Change::Stages(stages) => {
                if stages.len() != now.stages.len() || stages.is_empty() {
                    return None;
                }
                (stages.iter().zip(&now.stages).zip(0..))
                    .filter(|((wanted, has), _)| wanted != has)
                    .map(|((wanted, _), stage)| {
                        let (at, _) = self.stage_at(stage);
                        Some(write(at, &self.has.scale.pack(*wanted)?))
                    })
                    .collect()
            }
            Change::Colors(_) => None,
        }
    }
}

/// Parts of 1000 up to 1000, then of 2000 in the high half.
fn told_rate(code: u8) -> Option<u16> {
    match code {
        1 | 2 | 4 | 8 => Some(1000 / u16::from(code)),
        0x10 | 0x20 | 0x40 => Some(u16::from(code >> 4) * 2000),
        _ => None,
    }
}

fn rate_code(rate: u16) -> Option<u8> {
    let codes = [1, 2, 4, 8, 0x10, 0x20, 0x40];
    codes
        .into_iter()
        .find(|code| told_rate(*code) == Some(rate))
}

#[cfg(test)]
mod tests;
