//! The mice that speak the family of packets their maker's programs call "XVI":
//! Attack Shark, Lamzu, WLMouse and others. What to ask, what to tell and what
//! an answer means. The models and what each one has come; only the first was
//! tried.
//!
//! The packets hold only the settings listed here: nothing resets the mouse
//! or touches its firmware.

use std::collections::BTreeMap;

use crate::mouse::{Answer, Battery, Change, Color, Dial, NEVER, RATES};

/// What goes to the mouse, after the number of the report (always 0).
pub const PACKET: usize = 64;
/// What comes back, the number of the report first.
pub const REPLY: usize = PACKET + 1;
/// The part of the device that takes these packets, where it is known.
pub const USAGE: (u16, u16) = (0xffff, 0);

pub type Reply = [u8; REPLY];

/// Lamzu's first mice and those of the makers that share its factory.
const FACTORY: u16 = 0x373e;
const LAMZU: u16 = 0x37b0;
const WLMOUSE: u16 = 0x36a7;
const PWNAGE: u16 = 0x3662;
const HITSCAN: u16 = 0x3770;
const WOLVES: u16 = 0x33e4;

/// The ways of the same family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Usual,
    Pwnage,
    Hitscan,
    /// G-Wolves' newest mice.
    Wolves,
    /// The ones before: most settings have a packet of another shape.
    OldWolves,
}

impl Form {
    fn has_colors(self) -> bool {
        matches!(self, Form::Usual | Form::Hitscan)
    }
}

/// A mouse this app knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub maker: &'static str,
    pub name: &'static str,
    vendor: u16,
    /// 0 when it is only known behind its receiver.
    cable: u16,
    /// Each with the most times a second it speaks.
    receivers: &'static [(u16, u16)],
    form: Form,
    /// The lowest, the highest, and what each one is a multiple of.
    dpi: (u16, u16, u16),
    pub stages: usize,
    /// The least and the most times a second on the cable, then the least on
    /// a fast receiver.
    rates: (u16, u16, u16),
    /// Who answers on the cable.
    on_cable: u8,
    lifts: &'static [u16],
    /// Someone used this app with one: the others only share its packets.
    pub tried: bool,
}

/// Who a packet is for: behind a receiver, the mouse and not the receiver.
const MOUSE: u8 = 2;
/// The receiver, asked about its mouse.
const PAIRING: u8 = 1;

const ALL_LIFTS: &[u16] = &[7, 10, 20];
const TWO_LIFTS: &[u16] = &[10, 20];

const SHARK: Model = Model {
    maker: "Attack Shark",
    name: "",
    vendor: FACTORY,
    cable: 0,
    receivers: &[],
    form: Form::Usual,
    dpi: (100, 42_000, 1),
    stages: 6,
    rates: (125, 1000, 125),
    on_cable: MOUSE,
    lifts: ALL_LIFTS,
    tried: false,
};
const LAMZU_OLD: Model = Model {
    maker: "Lamzu",
    dpi: (50, 30_000, 50),
    rates: (125, 1000, 500),
    ..SHARK
};
const LAMZU_NEW: Model = Model {
    vendor: LAMZU,
    ..LAMZU_OLD
};
/// Lamzu's mice as fast on the cable as in the air.
const LAMZU_FAST: Model = Model {
    rates: (500, 8000, 500),
    ..LAMZU_NEW
};
const LAMZU_LAST: Model = Model {
    dpi: (50, 50_000, 50),
    ..LAMZU_FAST
};
const CRDRAKO: Model = Model {
    maker: "CRDRAKO",
    rates: (125, 8000, 125),
    on_cable: 0,
    ..LAMZU_OLD
};
const VANCER: Model = Model {
    maker: "Vancer",
    stages: 5,
    rates: (500, 1000, 500),
    ..LAMZU_OLD
};
const WL: Model = Model {
    maker: "WLMouse",
    vendor: WLMOUSE,
    rates: (125, 8000, 125),
    ..LAMZU_OLD
};
const STORMBREAKER: Model = Model {
    maker: "Pwnage",
    vendor: PWNAGE,
    form: Form::Pwnage,
    ..WL
};
const HYPERLIGHT: Model = Model {
    maker: "Hitscan",
    vendor: HITSCAN,
    form: Form::Hitscan,
    stages: 4,
    rates: (500, 8000, 500),
    ..WL
};
const WOLF: Model = Model {
    maker: "G-Wolves",
    vendor: WOLVES,
    form: Form::Wolves,
    stages: 7,
    ..WL
};
const OLD_WOLF: Model = Model {
    form: Form::OldWolves,
    dpi: (50, 26_000, 50),
    rates: (125, 1000, 125),
    lifts: TWO_LIFTS,
    ..WOLF
};
/// Those of them that lift off lower.
const LOW_WOLF: Model = Model {
    lifts: ALL_LIFTS,
    ..OLD_WOLF
};

const fn of(
    like: Model,
    name: &'static str,
    cable: u16,
    receivers: &'static [(u16, u16)],
) -> Model {
    Model {
        name,
        cable,
        receivers,
        ..like
    }
}

pub const MODELS: &[Model] = &[
    Model {
        tried: true,
        ..of(SHARK, "R5 Ultra", 0x0046, &[(0x0047, 8000)])
    },
    of(SHARK, "M5 Ultra", 0x0051, &[(0x0050, 8000)]),
    of(SHARK, "R6", 0x0021, &[(0x0022, 8000)]),
    of(SHARK, "R8", 0x003a, &[(0x003b, 8000)]),
    of(
        LAMZU_OLD,
        "Maya X",
        0x001c,
        &[(0x001d, 1000), (0x001e, 8000)],
    ),
    of(LAMZU_OLD, "Maya X V2", 0, &[(0x0016, 8000)]),
    of(LAMZU_NEW, "Maya X V2", 0x001f, &[]),
    of(
        LAMZU_NEW,
        "Tachi",
        0x0005,
        &[(0x000b, 1000), (0x000c, 8000)],
    ),
    of(
        LAMZU_NEW,
        "Paro Aurora",
        0x0007,
        &[(0x000d, 1000), (0x000e, 8000)],
    ),
    of(
        LAMZU_NEW,
        "Inca 8K",
        0x0009,
        &[(0x000f, 1000), (0x0010, 8000)],
    ),
    of(LAMZU_NEW, "Maya", 0x0011, &[(0x0013, 1000), (0x0015, 8000)]),
    of(
        LAMZU_NEW,
        "Thorn",
        0x0017,
        &[(0x0019, 1000), (0x001b, 8000)],
    ),
    of(LAMZU_NEW, "Tachi Lite", 0x001c, &[(0x001e, 8000)]),
    of(LAMZU_NEW, "Thorn V2", 0x0021, &[(0x0023, 8000)]),
    of(LAMZU_NEW, "Atlantis OG Champion", 0x0025, &[(0x0027, 8000)]),
    of(
        LAMZU_NEW,
        "Atlantis Mini",
        0x0028,
        &[(0x002b, 1000), (0x002a, 8000)],
    ),
    of(LAMZU_FAST, "Maya M", 0x002c, &[]),
    of(LAMZU_LAST, "Thorn V2", 0x0030, &[(0x0032, 8000)]),
    of(LAMZU_LAST, "Thorn V2", 0x0040, &[]),
    of(LAMZU_FAST, "DM198", 0x0034, &[]),
    of(LAMZU_FAST, "DM198 OP", 0x0038, &[]),
    of(LAMZU_FAST, "Maya X", 0x003a, &[(0x003b, 8000)]),
    of(LAMZU_FAST, "Maya", 0x003c, &[]),
    of(LAMZU_FAST, "Atlantis Mini", 0x003e, &[(0x003f, 8000)]),
    of(LAMZU_LAST, "Orcus", 0x0042, &[]),
    of(LAMZU_LAST, "Maya X", 0x0044, &[]),
    of(LAMZU_LAST, "Atlantis Mini", 0x0046, &[(0x0054, 8000)]),
    of(LAMZU_LAST, "Maya", 0x0050, &[]),
    of(LAMZU_LAST, "Maya M", 0x0052, &[]),
    of(LAMZU_LAST, "Orcus V2", 0x0056, &[]),
    of(LAMZU_LAST, "LX11", 0x0058, &[]),
    of(LAMZU_LAST, "Inca V2", 0x005a, &[]),
    of(CRDRAKO, "KO-ONE", 0x006a, &[(0x006b, 8000)]),
    Model {
        maker: "LunaFury",
        rates: (125, 1000, 125),
        ..of(CRDRAKO, "LUNA33", 0x0032, &[(0x0033, 8000)])
    },
    Model {
        maker: "LunaFury",
        stages: 5,
        ..of(CRDRAKO, "TYPE33", 0x0054, &[(0x0084, 8000)])
    },
    of(VANCER, "Akitsu Medium 3950", 0x0066, &[(0x0067, 8000)]),
    Model {
        dpi: (50, 26_000, 50),
        lifts: TWO_LIFTS,
        ..of(VANCER, "Akitsu 3395", 0x0009, &[(0x000a, 8000)])
    },
    Model {
        maker: "Unius",
        dpi: (50, 26_000, 50),
        ..of(VANCER, "Black Lotus", 0x003c, &[(0x003d, 8000)])
    },
    Model {
        maker: "RAWM",
        dpi: (50, 45_000, 50),
        on_cable: MOUSE,
        ..of(CRDRAKO, "Leviathan V4 GT", 0x0098, &[(0x0099, 8000)])
    },
    Model {
        dpi: (50, 50_000, 1),
        ..of(WL, "Beast X V2", 0xa857, &[(0xa856, 8000)])
    },
    of(WL, "Beast G", 0xa861, &[(0xa860, 8000)]),
    of(WL, "Huan", 0xa864, &[(0xa863, 8000)]),
    of(WL, "Beast Miao", 0xa867, &[(0xa866, 8000)]),
    of(WL, "Beast Mini Pro", 0xa869, &[(0xa868, 8000)]),
    of(WL, "Beast X Pro", 0xa871, &[(0xa870, 8000)]),
    of(WL, "Strider", 0xa873, &[(0xa872, 8000)]),
    of(WL, "Ying", 0xa875, &[(0xa874, 8000)]),
    of(WL, "Sword X", 0xa879, &[(0xa878, 8000)]),
    of(WL, "Beast Max", 0xa881, &[(0xa880, 8000)]),
    of(WL, "Beast X", 0xa884, &[(0xa883, 8000)]),
    of(WL, "Beast Mini", 0xa886, &[(0xa885, 8000)]),
    of(STORMBREAKER, "StormBreaker V2", 0x2001, &[(0x2002, 8000)]),
    of(
        STORMBREAKER,
        "StormBreaker Max CF",
        0x2003,
        &[(0x2004, 8000)],
    ),
    of(STORMBREAKER, "Trinity CF", 0x2005, &[(0x2006, 8000)]),
    of(HYPERLIGHT, "Hyperlight X", 0x0136, &[]),
    of(HYPERLIGHT, "Hyperlight N", 0x0194, &[]),
    of(WOLF, "HTM Plus", 0x3808, &[(0x3817, 8000)]),
    of(WOLF, "HSK Pro 2.0", 0x6808, &[(0x6817, 8000)]),
    of(WOLF, "HTX Ultra", 0x5608, &[(0x5617, 8000)]),
    of(WOLF, "Fenrir Pro", 0x3608, &[(0x3617, 8000)]),
    of(LOW_WOLF, "VUK", 0x3908, &[(0x3917, 8000)]),
    of(LOW_WOLF, "Fenrir Max", 0x3708, &[(0x3717, 8000)]),
    of(LOW_WOLF, "HTS Ultra", 0x5308, &[(0x5317, 8000)]),
    of(LOW_WOLF, "Fenrir", 0x3508, &[(0x3517, 8000)]),
    of(LOW_WOLF, "HT-S2 Pro", 0x7908, &[(0x7917, 8000)]),
    of(OLD_WOLF, "HT-S2", 0x7904, &[(0x7913, 8000)]),
    of(OLD_WOLF, "HTR", 0x7704, &[(0x7713, 8000)]),
    of(OLD_WOLF, "HTR Pro", 0x7708, &[(0x7717, 8000)]),
    of(OLD_WOLF, "HTX Mini", 0x2708, &[(0x2717, 8000)]),
    of(OLD_WOLF, "HSK Lite", 0x7204, &[(0x7203, 1000)]),
    of(
        OLD_WOLF,
        "HSK Pro",
        0x5808,
        &[(0x5807, 4000), (0x5817, 8000)],
    ),
    of(
        OLD_WOLF,
        "HTS Plus",
        0x5408,
        &[(0x5407, 4000), (0x5417, 8000)],
    ),
    of(OLD_WOLF, "HTX", 0x5708, &[(0x5707, 4000), (0x5717, 8000)]),
    of(
        OLD_WOLF,
        "HSK Plus",
        0x5908,
        &[(0x5907, 4000), (0x5917, 8000)],
    ),
    of(OLD_WOLF, "HSK Pro ACE", 0x5804, &[(0x5803, 1000)]),
    of(OLD_WOLF, "HTS Plus ACE", 0x5404, &[(0x5403, 1000)]),
    of(OLD_WOLF, "HTX ACE", 0x5704, &[(0x5703, 1000)]),
    of(OLD_WOLF, "HSK Plus ACE", 0x5904, &[(0x5903, 1000)]),
    of(OLD_WOLF, "HT-S ACE", 0x001a, &[(0x00aa, 1000)]),
];

/// Whether the mice of a maker show a color at every DPI step.
pub fn has_colors(maker: &str) -> bool {
    let first = MODELS.iter().find(|model| model.maker == maker);
    first.is_some_and(|model| model.form.has_colors())
}

/// The receivers sold for more than one mouse, with the most times a second:
/// `ask_paired` says which mouse is there.
const SHARED: [(u16, u16, u16); 7] = [
    (LAMZU, 0x0001, 8000),
    (LAMZU, 0x0003, 1000),
    (LAMZU, 0x002e, 8000),
    (LAMZU, 0x0036, 8000),
    (LAMZU, 0x0048, 8000),
    (WLMOUSE, 0xa882, 1000),
    (HITSCAN, 0x0300, 8000),
];

/// A mouse and how it is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub model: &'static Model,
    pub on_cable: bool,
    /// The most times a second it speaks.
    fastest: u16,
}

/// What a device with these numbers is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Mouse(Mouse),
    /// The receiver of more than one mouse, and how fast it is.
    Shared(u16),
}

pub fn find(vendor: u16, product: u16) -> Option<Found> {
    let shared = (SHARED.into_iter()).find(|one| (one.0, one.1) == (vendor, product));
    if let Some((.., fastest)) = shared {
        return Some(Found::Shared(fastest));
    }
    (MODELS.iter().filter(|model| model.vendor == vendor)).find_map(|model| {
        let (on_cable, fastest) = if product == model.cable && product != 0 {
            (true, model.rates.1)
        } else {
            let one = model.receivers.iter().find(|one| one.0 == product)?;
            (false, one.1)
        };
        Some(Found::Mouse(Mouse {
            model,
            on_cable,
            fastest,
        }))
    })
}

/// Asks a shared receiver for the numbers of its mouse.
pub fn ask_paired() -> Packet {
    let mut asked = page(PAIRING, [6, 0, 0x0b | READ], &[MOUSE]);
    asked.at = 9;
    asked
}

/// The mouse behind a shared receiver of `vendor`, if the app knows it.
pub fn told_paired(vendor: u16, fastest: u16, asked: &Packet, reply: &Reply) -> Option<Mouse> {
    let [a, b, c, d, ..] = *asked.value(reply) else {
        return None;
    };
    let (named, product) = (u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d]));
    let found = find(named, product).or_else(|| find(vendor, product))?;
    match found {
        Found::Mouse(mouse) => Some(Mouse {
            on_cable: false,
            fastest,
            ..mouse
        }),
        Found::Shared(_) => None,
    }
}

/// A packet for the mouse. Only this module makes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    bytes: [u8; PACKET],
    /// Where the value starts in an answer.
    at: usize,
}

/// The same command, to read.
const READ: u8 = 0x80;

/// A packet that says who it is for, how long it is, its group and command.
fn page(who: u8, [length, group, command]: [u8; 3], rest: &[u8]) -> Packet {
    let mut bytes = [0; PACKET];
    bytes[2..6].copy_from_slice(&[who, length, group, command]);
    bytes[6..6 + rest.len()].copy_from_slice(rest);
    Packet { bytes, at: 7 }
}

/// The other shape: a length, a command, whether it goes through the air.
fn old(length: u8, command: u8, on_cable: bool, rest: &[u8]) -> Packet {
    let mut bytes = [0; PACKET];
    bytes[1..4].copy_from_slice(&[length, command, u8::from(!on_cable)]);
    bytes[4..4 + rest.len()].copy_from_slice(rest);
    Packet { bytes, at: 5 }
}

impl Packet {
    fn is_old(&self) -> bool {
        self.bytes[1] != 0
    }

    /// As Windows wants it: the number of the report first.
    pub fn report(&self) -> Reply {
        let mut bytes = [0; REPLY];
        bytes[1..].copy_from_slice(&self.bytes);
        bytes
    }

    pub fn answer(&self, reply: &Reply) -> Answer {
        let same = if self.is_old() {
            reply[3] == self.bytes[2]
        } else {
            // Group and command come back as they went, and so does who it was
            // for, or zero.
            reply[5..7] == self.bytes[4..6] && [0, self.bytes[2]].contains(&reply[3])
        };
        match reply[1] {
            _ if !same => Answer::Other,
            0xa1 => Answer::Yes,
            0xa0 | 0x02 => Answer::Asleep,
            0xa2..=0xa4 => Answer::No,
            _ => Answer::Other,
        }
    }

    pub fn is_read(&self) -> bool {
        self.bytes[if self.is_old() { 2 } else { 5 }] & READ != 0
    }

    fn value<'a>(&self, reply: &'a Reply) -> &'a [u8] {
        &reply[self.at..]
    }
}

/// Where a setting is: length to ask and to tell, group, command.
enum Place {
    Page([u8; 2], u8, u8),
    Old(u8, u8),
}

impl Mouse {
    pub fn name(&self) -> String {
        format!("{} {}", self.model.maker, self.model.name)
    }

    fn who(&self) -> u8 {
        if self.on_cable {
            self.model.on_cable
        } else {
            MOUSE
        }
    }

    fn place(&self, dial: Dial) -> Option<Place> {
        let form = self.model.form;
        if form == Form::OldWolves {
            match dial {
                Dial::Rate => return Some(Place::Old(2, 0x02)),
                Dial::Debounce => return Some(Place::Old(5, 0x05)),
                Dial::LiftOff => return Some(Place::Old(1, 0x06)),
                Dial::AngleSnap => return Some(Place::Old(1, 0x07)),
                Dial::MotionSync => return Some(Place::Old(1, 0x11)),
                _ => {}
            }
        }
        let has = match form {
            Form::Usual => self.model.maker != "Unius" || dial != Dial::Hyper,
            Form::Pwnage => !matches!(dial, Dial::Performance | Dial::Hyper),
            Form::Hitscan => !matches!(dial, Dial::AngleSnap | Dial::Ripple),
            Form::Wolves | Form::OldWolves => {
                !matches!(dial, Dial::Ripple | Dial::Performance | Dial::Hyper)
            }
        };
        let page = |length, group, command| Some(Place::Page([length; 2], group, command));
        match dial {
            _ if !has => None,
            Dial::Rate => page(2, 1, 0x00),
            Dial::Stage => page(2, 1, 0x02),
            Dial::AngleSnap => page(2, 1, 0x04),
            Dial::LiftOff => page(2, 1, 0x08),
            Dial::MotionSync => page(2, 1, 0x09),
            Dial::Ripple => page(2, 1, 0x0a),
            Dial::Performance => page(2, 1, 0x13),
            Dial::Hyper => page(2, 1, 0x0b),
            Dial::Debounce => Some(Place::Page(
                match form {
                    Form::Pwnage => [2, 3],
                    Form::Hitscan => [6, 6],
                    Form::Wolves => [5, 5],
                    _ => [2, 2],
                },
                0,
                0x08,
            )),
            Dial::Sleep => page(3, 0, 0x07),
        }
    }

    /// Every page starts with the set of settings it is about, but not the
    /// sleep of G-Wolves' older mice.
    fn page(&self, dial: Dial, profile: u8, code: [u8; 3], rest: &[u8]) -> Packet {
        let old_sleep = self.model.form == Form::OldWolves && dial == Dial::Sleep;
        if old_sleep {
            return page(self.who(), code, rest);
        }
        let mut all = vec![profile];
        all.extend(rest);
        let mut packet = page(self.who(), code, &all);
        // The set of settings comes back before the value.
        packet.at = 8;
        packet
    }

    /// Asks for a setting; `None` for one this mouse doesn't have.
    pub fn ask(&self, dial: Dial, profile: u8) -> Option<Packet> {
        Some(match self.place(dial)? {
            Place::Page([length, _], group, command) => {
                self.page(dial, profile, [length, group, command | READ], &[])
            }
            Place::Old(length, command) => old(length, command | READ, self.on_cable, &[]),
        })
    }

    pub fn told(&self, dial: Dial, asked: &Packet, reply: &Reply) -> Option<u16> {
        let bytes = asked.value(reply);
        let one = u16::from(bytes[0]);
        Some(match dial {
            // G-Wolves' older mice say this on the cable.
            Dial::Rate if one == 64 && self.on_cable && asked.is_old() => 1000,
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
            Dial::LiftOff => match (self.model.form, one) {
                (Form::Pwnage, 0..=2) => [7, 10, 20][usize::from(one)],
                (Form::Pwnage, _) => return None,
                (Form::OldWolves, 7) => 7,
                (_, 0x80..) => one & 0x7f,
                _ => one * 10,
            },
            // The newest G-Wolves say first which of its ways they use.
            Dial::Debounce if self.model.form == Form::Wolves => bytes[1].into(),
            Dial::Sleep => match u16::from_be_bytes([bytes[0], bytes[1]]) {
                0 | 0xff00.. => NEVER,
                seconds => seconds,
            },
            _ => one,
        })
    }

    /// Whether the debounce is one time of a longer list, to tell whole.
    fn has_times(&self) -> bool {
        !matches!(self.model.form, Form::Usual | Form::Pwnage)
    }

    /// The bytes of a value; `None` for one the mouse doesn't have.
    fn bytes(&self, dial: Dial, value: u16, was: Option<&[u8]>) -> Option<Vec<u8>> {
        let choices = self.choices(dial);
        let one = match dial {
            Dial::Stage => (1..=self.model.stages as u16).contains(&value),
            // Some offer no "never" but can say it, and then it can come back.
            Dial::Sleep => value == NEVER || (choices[0]..=0xfeff).contains(&value),
            _ if choices.is_empty() => value < 2,
            _ => choices.contains(&value),
        }
        .then_some(value as u8)?;
        Some(match dial {
            Dial::Rate => vec![match value {
                125 => 8,
                250 => 4,
                500 => 2,
                1000 => 1,
                2000 => 32,
                4000 => 64,
                _ => 128,
            }],
            Dial::LiftOff => vec![match (self.model.form, value) {
                (Form::Pwnage, _) => value as u8 / 10,
                (Form::OldWolves, 7) => 7,
                (_, 7) => 0x87,
                _ => value as u8 / 10,
            }],
            Dial::Sleep => value.to_be_bytes().to_vec(),
            Dial::Debounce if self.has_times() => {
                let was = was?;
                match self.model.form {
                    Form::Wolves => vec![was[0], one, was[2], was[3]],
                    Form::Hitscan => vec![one, was[1], was[2], was[3], 3],
                    _ => vec![one, was[1], was[2], was[3]],
                }
            }
            _ => vec![one],
        })
    }

    /// The values to choose from; empty for a switch.
    pub fn choices(&self, dial: Dial) -> Vec<u16> {
        let form = self.model.form;
        match dial {
            Dial::Rate => {
                let (least, _, in_the_air) = self.model.rates;
                let least = match self.fastest {
                    _ if self.on_cable => least,
                    ..=1000 => 125,
                    _ => in_the_air,
                };
                let all = RATES.into_iter();
                all.filter(|rate| (least..=self.fastest).contains(rate))
                    .collect()
            }
            Dial::LiftOff => self.model.lifts.to_vec(),
            Dial::Debounce => {
                let most = match form {
                    Form::Usual => 15,
                    Form::Pwnage => 30,
                    Form::Hitscan | Form::Wolves => 50,
                    Form::OldWolves => 80,
                };
                let more = [20, 25, 30, 40, 50, 60, 80].into_iter();
                (0..=15).chain(more.filter(|ms| *ms <= most)).collect()
            }
            Dial::Sleep if matches!(form, Form::Usual | Form::Hitscan) => dial.choices().to_vec(),
            Dial::Sleep => vec![30, 60, 120, 180, 300, 600],
            _ => Vec::new(),
        }
    }

    /// What this mouse has that is not as in the others.
    pub fn all_choices(&self) -> BTreeMap<Dial, Vec<u16>> {
        [Dial::Rate, Dial::LiftOff, Dial::Debounce, Dial::Sleep]
            .map(|dial| (dial, self.choices(dial)))
            .into()
    }

    pub fn dpi(&self) -> (u16, u16) {
        (self.model.dpi.0, self.model.dpi.1)
    }

    pub fn dpi_step(&self) -> u16 {
        self.model.dpi.2
    }

    /// Which of its sets of settings the mouse uses.
    pub fn ask_profile(&self) -> Option<Packet> {
        matches!(self.model.form, Form::Usual | Form::Hitscan)
            .then(|| page(self.who(), [1, 0, 0x05 | READ], &[0]))
    }

    pub fn ask_battery(&self) -> Packet {
        match self.model.form {
            Form::OldWolves => old(2, 0x0f | READ, self.on_cable, &[]),
            _ => page(self.who(), [2, 0, 0x03 | READ], &[0]),
        }
    }

    pub fn told_battery(&self, reply: &Reply) -> Option<Battery> {
        let bytes = self.ask_battery().value(reply);
        (bytes[1] <= 100).then_some(Battery {
            percent: bytes[1],
            // The cable gives it power, whatever it says.
            charging: bytes[0] == 1 || self.on_cable,
        })
    }

    pub fn ask_stages(&self, profile: u8) -> Packet {
        let (length, most) = match self.model.form {
            Form::Pwnage => (2, vec![]),
            Form::Usual | Form::Hitscan => (10, vec![6]),
            Form::Wolves | Form::OldWolves => (10, vec![7]),
        };
        let code = [length, 1, 0x01 | READ];
        self.page(Dial::Stage, profile, code, &most)
    }

    fn has_dpi(&self, stages: &[[u16; 2]]) -> bool {
        let (least, most) = self.dpi();
        let fits = |dpi: &u16| (least..=most).contains(dpi);
        (1..=self.model.stages).contains(&stages.len()) && stages.iter().flatten().all(fits)
    }

    /// The DPI of every step, across and up.
    pub fn told_stages(&self, reply: &Reply) -> Option<Vec<[u16; 2]>> {
        let count = usize::from(reply[8]);
        if count > self.model.stages {
            return None;
        }
        let number = |at: usize| u16::from_be_bytes([reply[at], reply[at + 1]]);
        let stages: Vec<_> = (0..count)
            .map(|stage| [number(9 + stage * 4), number(11 + stage * 4)])
            .collect();
        self.has_dpi(&stages).then_some(stages)
    }

    /// Every step at once: the mouse has no way to change only one.
    fn tell_stages(&self, profile: u8, stages: &[[u16; 2]]) -> Option<Packet> {
        if !self.has_dpi(stages) {
            return None;
        }
        let mut rest = vec![stages.len() as u8];
        rest.extend(stages.iter().flatten().flat_map(|dpi| dpi.to_be_bytes()));
        let length = match self.model.form {
            Form::Usual | Form::Pwnage => 2 + 4 * stages.len() as u8,
            Form::Hitscan => 26,
            Form::Wolves | Form::OldWolves => 30,
        };
        Some(self.page(Dial::Stage, profile, [length, 1, 0x01], &rest))
    }

    /// `None` for a mouse that doesn't show a color at every step.
    pub fn ask_colors(&self, profile: u8) -> Option<Packet> {
        (self.model.form.has_colors())
            .then(|| self.page(Dial::Stage, profile, [0x13, 2, 0x01 | READ], &[]))
    }

    /// The color the mouse shows for a moment at every DPI step.
    pub fn told_colors(reply: &Reply) -> Vec<Color> {
        let (all, _) = reply[8..8 + COLORS * 3].as_chunks();
        all.to_vec()
    }

    /// What to read before telling a change: the list its value is in.
    pub fn before(&self, change: &Change, profile: u8) -> Option<Packet> {
        match change {
            Change::Dial(Dial::Debounce, _) if self.has_times() => {
                self.ask(Dial::Debounce, profile)
            }
            _ => None,
        }
    }

    /// `was`: the answer to `before`.
    pub fn tell(&self, change: &Change, profile: u8, was: Option<&Reply>) -> Option<Packet> {
        match change {
            Change::Dial(dial, value) => {
                let asked = self.ask(*dial, profile)?;
                let was = was.map(|was| asked.value(was));
                let rest = self.bytes(*dial, *value, was)?;
                Some(match self.place(*dial)? {
                    Place::Page([_, length], group, command) => {
                        self.page(*dial, profile, [length, group, command], &rest)
                    }
                    Place::Old(length, command) => old(length, command, self.on_cable, &rest),
                })
            }
            Change::Stages(stages) => self.tell_stages(profile, stages),
            Change::Colors(colors) => {
                self.ask_colors(profile)
                    .filter(|_| colors.len() == COLORS)?;
                let code = [0x13, 2, 0x01];
                Some(self.page(Dial::Stage, profile, code, colors.as_flattened()))
            }
        }
    }

    /// The packet that asks whether the mouse has kept it.
    pub fn check(&self, change: &Change, profile: u8) -> Option<Packet> {
        match change {
            Change::Dial(dial, _) => self.ask(*dial, profile),
            Change::Stages(_) => Some(self.ask_stages(profile)),
            Change::Colors(_) => self.ask_colors(profile),
        }
    }

    pub fn is_kept(&self, change: &Change, asked: &Packet, reply: &Reply) -> bool {
        match change {
            Change::Dial(dial, value) => self.told(*dial, asked, reply) == Some(*value),
            Change::Stages(stages) => self.told_stages(reply).as_ref() == Some(stages),
            Change::Colors(colors) => Self::told_colors(reply) == *colors,
        }
    }
}

/// There is always a color for each of these steps.
const COLORS: usize = 6;

pub fn told_profile(reply: &Reply) -> Option<u8> {
    (1..=10).contains(&reply[7]).then_some(reply[7])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mice() -> impl Iterator<Item = Mouse> {
        MODELS.iter().flat_map(|model| {
            let cable = (model.cable != 0).then_some(model.cable);
            let all = model.receivers.iter().map(|one| one.0).chain(cable);
            all.map(|product| match find(model.vendor, product) {
                Some(Found::Mouse(mouse)) => mouse,
                other => panic!("{product:04x}: {other:?}"),
            })
        })
    }

    fn r5(on_cable: bool) -> Mouse {
        let product = if on_cable { 0x0046 } else { 0x0047 };
        match find(FACTORY, product) {
            Some(Found::Mouse(mouse)) => mouse,
            _ => unreachable!(),
        }
    }

    /// An answer that has the bytes of `told_it`, where `asked` looks for them.
    fn reply(asked: &Packet, status: u8, told_it: &Packet) -> Reply {
        let mut bytes = asked.report();
        bytes[1] = status;
        let from = if told_it.is_old() { 4 } else { told_it.at - 1 };
        let rest = &told_it.bytes[from..from + 30];
        bytes[asked.at..asked.at + 30].copy_from_slice(rest);
        bytes
    }

    /// What was tried on a real mouse must not change.
    #[test]
    fn the_packets_of_the_mouse_that_was_tried() {
        let mouse = r5(false);
        let tell = |dial, value| mouse.tell(&Change::Dial(dial, value), 1, None);
        let starts = |packet: Option<Packet>, bytes: &[u8]| {
            let packet = packet.unwrap();
            assert_eq!(packet.bytes[..bytes.len()], *bytes);
            assert!(packet.bytes[bytes.len()..].iter().all(|byte| *byte == 0));
        };
        starts(tell(Dial::Rate, 1000), &[0, 0, 2, 2, 1, 0, 1, 1]);
        starts(tell(Dial::Rate, 8000), &[0, 0, 2, 2, 1, 0, 1, 128]);
        starts(tell(Dial::Performance, 1), &[0, 0, 2, 2, 1, 0x13, 1, 1]);
        starts(tell(Dial::LiftOff, 7), &[0, 0, 2, 2, 1, 8, 1, 0x87]);
        starts(tell(Dial::Debounce, 4), &[0, 0, 2, 2, 0, 8, 1, 4]);
        starts(tell(Dial::Sleep, 600), &[0, 0, 2, 3, 0, 7, 1, 2, 88]);
        starts(mouse.ask(Dial::Rate, 1), &[0, 0, 2, 2, 1, 0x80, 1]);
        starts(Some(mouse.ask_battery()), &[0, 0, 2, 2, 0, 0x83]);
        starts(mouse.ask_profile(), &[0, 0, 2, 1, 0, 0x85]);
        starts(Some(mouse.ask_stages(1)), &[0, 0, 2, 10, 1, 0x81, 1, 6]);
        starts(mouse.ask_colors(1), &[0, 0, 2, 0x13, 2, 0x81, 1]);
        let stages = Change::Stages(vec![[1600, 1600]]);
        let bytes = [0, 0, 2, 6, 1, 1, 1, 1, 6, 0x40, 6, 0x40];
        starts(mouse.tell(&stages, 1, None), &bytes);

        // As the mouse itself said them.
        let mut heard = [0; REPLY];
        heard[1..13].copy_from_slice(&[0xa1, 0, 2, 6, 1, 0x81, 1, 1, 6, 0x40, 6, 0x40]);
        assert_eq!(mouse.ask_stages(1).answer(&heard), Answer::Yes);
        assert_eq!(mouse.told_stages(&heard), Some(vec![[1600, 1600]]));
        let mut heard = [0; REPLY];
        heard[1..10].copy_from_slice(&[0xa1, 0, 2, 2, 0, 0x83, 0, 67, 0]);
        let battery = mouse.told_battery(&heard).unwrap();
        assert_eq!((battery.percent, battery.charging), (67, false));
    }

    #[test]
    fn every_mouse_says_back_what_it_was_told() {
        for mouse in mice() {
            let name = mouse.name();
            for dial in Dial::ALL {
                let Some(asked) = mouse.ask(dial, 1) else {
                    assert!(mouse.tell(&Change::Dial(dial, 1), 1, None).is_none());
                    continue;
                };
                assert!(asked.is_read(), "{name} {dial:?}");
                let mut values = mouse.choices(dial);
                if dial == Dial::Stage {
                    values = vec![1, mouse.model.stages as u16];
                } else if values.is_empty() {
                    values = vec![0, 1];
                }
                let was = asked.report();
                for value in values {
                    let change = Change::Dial(dial, value);
                    let told_it = mouse.tell(&change, 1, Some(&was)).unwrap();
                    assert!(!told_it.is_read());
                    let back = reply(&asked, 0xa1, &told_it);
                    assert_eq!(asked.answer(&back), Answer::Yes);
                    assert!(mouse.is_kept(&change, &asked, &back), "{name} {change:?}");
                }
            }
            let (least, most) = mouse.dpi();
            let stages = Change::Stages(vec![[least, most]; mouse.model.stages]);
            let told_it = mouse.tell(&stages, 1, None).unwrap();
            let asked = mouse.check(&stages, 1).unwrap();
            assert!(mouse.is_kept(&stages, &asked, &reply(&asked, 0xa1, &told_it)));
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        let air = r5(false);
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
            assert_eq!(air.tell(&Change::Dial(dial, value), 1, None), None);
        }
        assert_eq!(
            r5(true).tell(&Change::Dial(Dial::Rate, 8000), 1, None),
            None
        );
        for stages in [vec![], vec![[50, 800]], vec![[800, 800]; 7]] {
            assert_eq!(air.tell(&Change::Stages(stages), 1, None), None);
        }
        assert_eq!(air.tell(&Change::Colors(vec![[1, 2, 3]]), 1, None), None);
    }

    /// Reset, pairing and the ways into the firmware have commands of their
    /// own.
    #[test]
    fn no_packet_can_reset_the_mouse_or_open_its_firmware() {
        for mouse in mice() {
            let was = [0; REPLY];
            let dials = Dial::ALL.into_iter().flat_map(|dial| {
                let values = (0..=300).chain((301..=u16::MAX).step_by(997));
                values.map(move |value| Change::Dial(dial, value))
            });
            let stages = Change::Stages(vec![[800, 800]; mouse.model.stages]);
            let more = [stages, Change::Colors(vec![[1, 2, 3]; 6])];
            for change in dials.chain(more) {
                let Some(told_it) = mouse.tell(&change, 1, Some(&was)) else {
                    continue;
                };
                let bytes = told_it.bytes;
                if told_it.is_old() {
                    assert!([0x02, 0x05, 0x06, 0x07, 0x11].contains(&bytes[2]));
                    continue;
                }
                let place = (bytes[4], bytes[5]);
                let known = [
                    (0, 0x07),
                    (0, 0x08),
                    (1, 0x00),
                    (1, 0x01),
                    (1, 0x02),
                    (1, 0x04),
                    (1, 0x08),
                    (1, 0x09),
                    (1, 0x0a),
                    (1, 0x0b),
                    (1, 0x13),
                    (2, 0x01),
                ];
                assert!(known.contains(&place), "{place:x?}");
                assert!([0, MOUSE].contains(&bytes[2]));
            }
        }
    }

    #[test]
    fn the_steps_and_their_colors() {
        let mouse = r5(false);
        let stages = Change::Stages(vec![[400, 400], [1600, 1650], [42_000, 100]]);
        let told_it = mouse.tell(&stages, 1, None).unwrap();
        assert_eq!(told_it.bytes[3], 14);
        let asked = mouse.ask_stages(1);
        assert!(mouse.is_kept(&stages, &asked, &reply(&asked, 0xa1, &told_it)));
        let mut wrong = reply(&asked, 0xa1, &told_it);
        wrong[8] = 9;
        assert_eq!(mouse.told_stages(&wrong), None);

        let colors = Change::Colors((0..6).map(|at| [at, 100, 200]).collect());
        let told_it = mouse.tell(&colors, 1, None).unwrap();
        let asked = mouse.check(&colors, 1).unwrap();
        assert!(mouse.is_kept(&colors, &asked, &reply(&asked, 0xa1, &told_it)));
    }

    #[test]
    fn an_answer_is_of_its_own_packet() {
        let mouse = r5(false);
        let [rate, ripple] = [Dial::Rate, Dial::Ripple].map(|dial| mouse.ask(dial, 1).unwrap());
        assert_eq!(rate.answer(&reply(&rate, 0xa0, &rate)), Answer::Asleep);
        assert_eq!(rate.answer(&reply(&rate, 0xa3, &rate)), Answer::No);
        let other = reply(&ripple, 0xa1, &ripple);
        assert_eq!(rate.answer(&other), Answer::Other);
        assert_eq!(rate.answer(&[0; REPLY]), Answer::Other);
    }

    /// The other times of a longer debounce stay as they were.
    #[test]
    fn a_debounce_among_others_keeps_the_others() {
        let Some(Found::Mouse(mouse)) = find(WOLVES, 0x3508) else {
            panic!();
        };
        let change = Change::Dial(Dial::Debounce, 8);
        assert_eq!(mouse.tell(&change, 1, None), None);
        let asked = mouse.before(&change, 1).unwrap();
        let mut was = asked.report();
        was[5..9].copy_from_slice(&[1, 2, 3, 4]);
        let told_it = mouse.tell(&change, 1, Some(&was)).unwrap();
        assert_eq!(told_it.bytes[..8], [0, 5, 0x05, 0, 8, 2, 3, 4]);
    }

    #[test]
    fn only_known_mice_are_spoken_to() {
        assert!(r5(false).model.tried && !r5(false).on_cable);
        assert_eq!(MODELS.iter().filter(|model| model.tried).count(), 1);
        assert_eq!(r5(false).name(), "Attack Shark R5 Ultra");
        assert_eq!(r5(true).choices(Dial::Rate), [125, 250, 500, 1000]);
        assert_eq!(r5(false).choices(Dial::Rate), RATES);
        assert_eq!(find(FACTORY, 0x9999), None);
        assert_eq!(find(FACTORY, 0), None);
        assert_eq!(find(0x046d, 0x0047), None);
        // The same number is another mouse for another maker, and the ones
        // that wait for a firmware are never spoken to.
        let Some(Found::Mouse(thorn)) = find(LAMZU, 0x0021) else {
            panic!();
        };
        assert_eq!(thorn.name(), "Lamzu Thorn V2");
        for update in [0xb032, 0xb033, 0xb054, 0xb084] {
            assert_eq!(find(FACTORY, update), None);
        }
        for update in [0x0002, 0x0004, 0x0008, 0x000a] {
            assert_eq!(find(LAMZU, update), None);
        }
        let mut all: Vec<_> = MODELS
            .iter()
            .flat_map(|model| {
                let ids = model.receivers.iter().map(|one| one.0).chain([model.cable]);
                ids.filter(|id| *id != 0).map(|id| (model.vendor, id))
            })
            .chain(SHARED.map(|one| (one.0, one.1)))
            .collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    #[test]
    fn a_shared_receiver_says_its_mouse() {
        assert_eq!(find(LAMZU, 0x0001), Some(Found::Shared(8000)));
        let asked = ask_paired();
        assert_eq!(asked.bytes[2..7], [1, 6, 0, 0x8b, 2]);
        let mut heard = asked.report();
        heard[1] = 0xa1;
        heard[9..13].copy_from_slice(&[0x37, 0xb0, 0x00, 0x07]);
        let mouse = told_paired(LAMZU, 8000, &asked, &heard).unwrap();
        assert_eq!(mouse.name(), "Lamzu Paro Aurora");
        assert!(!mouse.on_cable);
        assert_eq!(mouse.choices(Dial::Rate), [500, 1000, 2000, 4000, 8000]);
        heard[9..13].copy_from_slice(&[0, 0, 0x12, 0x34]);
        assert_eq!(told_paired(LAMZU, 8000, &asked, &heard), None);
    }
}
