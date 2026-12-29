//! How ASUS's ROG, TUF and ProArt mice are asked about their settings, and what
//! each model has. Nobody has tried one with this app yet.
//!
//! Left out on purpose: the lift-off, because telling it also forgets the
//! calibration of the surface, and every way to reset, pair or update.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Color, Dial, NEVER, RATES, State};

pub const VENDOR: u16 = 0x0b05;
/// The longest packet, the number of the report first.
pub const LONGEST: usize = 65;
/// The part of a mouse that takes these packets.
pub const PAGE: u16 = 0xff01;
/// The receiver of more than one device, and the part that says which.
pub const OMNI: u16 = 0x1ace;
pub const OMNI_PAGE: u16 = 0xff02;
/// The receiver sold with the Harpe II Ace.
pub const HARPE_II: u16 = 0x1ad0;

/// How a mouse says its charge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Power {
    None,
    Percent,
    /// From 0 to 4.
    Quarters,
    /// The Strix Carry: quarters, each byte in a place of its own.
    Carry,
}

/// A mouse this app knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    cable: &'static [u16],
    receiver: &'static [u16],
    /// Its numbers behind the shared receiver.
    omni: &'static [u16],
    pub stages: usize,
    /// The lowest, the highest, and what each one is a multiple of.
    dpi: (u16, u16, u16),
    power: Power,
    /// Its DPI is said across and up.
    two_ways: bool,
    /// A color for each DPI step.
    colors: bool,
    debounce: bool,
    /// It is sure where its rate, debounce and angle snapping are.
    sure: bool,
    /// The least times a second, the most on the cable and in the air.
    rates: (u16, u16, u16),
    /// Its DPI steps are counted from 0 and not from 1.
    from_zero: bool,
}

/// The mice of today.
const NOW: Model = Model {
    name: "",
    cable: &[],
    receiver: &[],
    omni: &[],
    stages: 4,
    dpi: (100, 36_000, 50),
    power: Power::Percent,
    two_ways: true,
    colors: true,
    debounce: true,
    sure: true,
    rates: (125, 1000, 1000),
    from_zero: false,
};
/// The newest: no debounce to choose.
const LAST: Model = Model {
    dpi: (100, 42_000, 50),
    debounce: false,
    ..NOW
};
/// Before them: one DPI for both ways, no colors.
const BEFORE: Model = Model {
    two_ways: false,
    colors: false,
    ..NOW
};
/// The first without a cable.
const QUARTERS: Model = Model {
    dpi: (100, 16_000, 100),
    power: Power::Quarters,
    ..BEFORE
};
const WIRED: Model = Model {
    power: Power::None,
    ..BEFORE
};
/// The first of all: two DPI steps.
const FIRST: Model = Model {
    stages: 2,
    dpi: (100, 12_000, 100),
    ..WIRED
};

const fn of(
    like: Model,
    name: &'static str,
    cable: &'static [u16],
    receiver: &'static [u16],
    omni: &'static [u16],
) -> Model {
    Model {
        name,
        cable,
        receiver,
        omni,
        ..like
    }
}

const fn dpi(like: Model, least: u16, most: u16, step: u16) -> Model {
    Model {
        dpi: (least, most, step),
        ..like
    }
}

/// Gladius II Core is not here: it isn't sure how many DPI steps it has, and
/// with the wrong number every other value would be read wrong.
pub const MODELS: &[Model] = &[
    of(QUARTERS, "ROG Chakram", &[0x18e3], &[0x18e5], &[]),
    Model {
        debounce: false,
        ..of(
            dpi(WIRED, 100, 16_000, 100),
            "ROG Chakram Core",
            &[0x1958],
            &[],
            &[],
        )
    },
    Model {
        rates: (250, 8000, 1000),
        ..of(NOW, "ROG Chakram X", &[0x1a18], &[0x1a1a], &[])
    },
    of(
        FIRST,
        "ROG Gladius II",
        &[0x1845, 0x1877, 0x18cd, 0x18b1],
        &[],
        &[],
    ),
    Model {
        stages: 2,
        ..of(QUARTERS, "ROG Gladius II Wireless", &[], &[0x18a0], &[])
    },
    of(
        dpi(WIRED, 100, 26_000, 50),
        "ROG Gladius III",
        &[0x197b],
        &[],
        &[],
    ),
    of(
        dpi(BEFORE, 100, 26_000, 50),
        "ROG Gladius III Wireless",
        &[0x197d],
        &[0x197f],
        &[],
    ),
    of(
        NOW,
        "ROG Gladius III Wireless AimPoint",
        &[0x1a70, 0x1b0a],
        &[0x1a72, 0x1b0c],
        &[0x1a72],
    ),
    of(
        dpi(NOW, 50, 36_000, 50),
        "ROG Harpe Ace Aim Lab Edition",
        &[0x1a92],
        &[0x1a94],
        &[0x1a94],
    ),
    of(
        dpi(NOW, 50, 42_000, 50),
        "ROG Harpe Ace Extreme",
        &[0x1b67],
        &[],
        &[0x1b68, 0x1b69],
    ),
    of(LAST, "ROG Harpe Ace Mini", &[0x1b63], &[], &[0x1b65]),
    Model {
        power: Power::None,
        two_ways: false,
        ..of(
            dpi(LAST, 100, 12_000, 50),
            "ROG Harpe Mini Core",
            &[0x1c8f],
            &[],
            &[],
        )
    },
    Model {
        rates: (125, 8000, 8000),
        ..of(LAST, "ROG Harpe II Ace", &[0x1c69], &[HARPE_II], &[])
    },
    Model {
        rates: (125, 8000, 8000),
        ..of(dpi(LAST, 100, 65_000, 1), EDITION_20, &[], &[], &[])
    },
    of(LAST, "ROG Keris II Ace", &[0x1b16], &[], &[0x1b18, 0x1b1a]),
    of(
        LAST,
        "ROG Keris II Origin",
        &[0x1c0c, 0x1d4c],
        &[],
        &[0x1c0e, 0x1d4e],
    ),
    of(
        dpi(WIRED, 100, 16_000, 100),
        "ROG Keris",
        &[0x195c],
        &[],
        &[],
    ),
    of(
        QUARTERS,
        "ROG Keris Wireless",
        &[0x195e, 0x1a57],
        &[0x1960, 0x1a59],
        &[],
    ),
    of(
        NOW,
        "ROG Keris Wireless AimPoint",
        &[0x1a66],
        &[0x1a68],
        &[0x1a68, 0x1a6a],
    ),
    Model {
        sure: false,
        ..of(dpi(FIRST, 50, 7_200, 50), "ROG Pugio", &[0x1846], &[], &[])
    },
    of(QUARTERS, "ROG Pugio II", &[0x1906], &[0x1908], &[]),
    Model {
        colors: true,
        debounce: false,
        rates: (250, 1000, 1000),
        ..of(
            dpi(BEFORE, 100, 19_000, 50),
            "ROG Spatha X",
            &[0x1977],
            &[0x1979],
            &[],
        )
    },
    Model {
        power: Power::Carry,
        ..of(
            dpi(FIRST, 50, 7_200, 50),
            "ROG Strix Carry",
            &[],
            &[0x18b4],
            &[],
        )
    },
    Model {
        sure: false,
        ..of(
            dpi(FIRST, 100, 7_200, 100),
            "ROG Strix Evolve",
            &[0x185b],
            &[],
            &[],
        )
    },
    of(
        dpi(FIRST, 100, 5_000, 50),
        "ROG Strix Impact",
        &[0x1847],
        &[],
        &[],
    ),
    of(
        dpi(WIRED, 100, 6_200, 100),
        "ROG Strix Impact II",
        &[0x18e1, 0x1956, 0x19d2],
        &[],
        &[],
    ),
    of(
        QUARTERS,
        "ROG Strix Impact II Wireless",
        &[0x1947],
        &[0x1949],
        &[],
    ),
    Model {
        debounce: false,
        ..of(
            dpi(WIRED, 100, 12_000, 50),
            "ROG Strix Impact III",
            &[0x1a88],
            &[],
            &[],
        )
    },
    Model {
        debounce: false,
        ..of(NOW, "ROG Strix Impact III Wireless", &[], &[], &[0x1ad7])
    },
    of(
        dpi(WIRED, 100, 7_000, 100),
        "TUF Gaming M3",
        &[0x1910],
        &[],
        &[],
    ),
    Model {
        colors: true,
        from_zero: true,
        ..of(
            dpi(WIRED, 100, 8_000, 50),
            "TUF Gaming M3 Gen II",
            &[0x1a9b],
            &[],
            &[],
        )
    },
    Model {
        debounce: false,
        ..of(
            dpi(WIRED, 100, 16_000, 100),
            "TUF Gaming M4 Air",
            &[0x1a03],
            &[],
            &[],
        )
    },
    of(
        dpi(BEFORE, 100, 12_000, 100),
        "TUF Gaming M4 Wireless",
        &[],
        &[0x19f4],
        &[],
    ),
    of(
        dpi(BEFORE, 100, 12_000, 100),
        "TX Gaming Mouse",
        &[],
        &[0x1a8d],
        &[],
    ),
    Model {
        two_ways: true,
        ..of(
            dpi(BEFORE, 100, 12_000, 50),
            "TX Gaming Mouse Mini",
            &[0x1af3],
            &[0x1af5],
            &[],
        )
    },
    Model {
        two_ways: true,
        ..of(
            dpi(BEFORE, 100, 12_000, 50),
            "TUF Gaming Mini Miku",
            &[0x1c56],
            &[0x1c57],
            &[],
        )
    },
    of(
        dpi(FIRST, 100, 6_200, 100),
        "TUF Gaming M5",
        &[0x1898],
        &[],
        &[],
    ),
    Model {
        power: Power::Percent,
        sure: false,
        ..of(
            dpi(FIRST, 100, 4_200, 50),
            "ASUS MD200",
            &[],
            &[0x1a24],
            &[],
        )
    },
    Model {
        stages: 3,
        power: Power::Percent,
        sure: false,
        ..of(
            dpi(FIRST, 100, 8_000, 50),
            "ProArt Mouse MD301",
            &[0x1cd5],
            &[0x1cd3],
            &[],
        )
    },
];

/// It has the numbers of the Harpe II Ace: only its name tells them apart.
const EDITION_20: &str = "ROG Harpe II Ace Extreme Edition 20";

/// A mouse and how it is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub model: &'static Model,
    pub on_cable: bool,
    /// The shared receiver lets it speak faster.
    pub boosted: bool,
    /// The number of its reports.
    id: u8,
}

/// The mouse with this number of its own. `says`: the name the device gives.
pub fn find(product: u16, says: &str) -> Option<Mouse> {
    let on_cable = MODELS.iter().find(|model| model.cable.contains(&product));
    let in_the_air = || {
        MODELS
            .iter()
            .find(|model| model.receiver.contains(&product))
    };
    let mut model = on_cable.or_else(in_the_air)?;
    if says.to_uppercase().contains("EXTREME") && model.name == "ROG Harpe II Ace" {
        model = MODELS.iter().find(|model| model.name == EDITION_20)?;
    }
    Some(Mouse {
        model,
        on_cable: on_cable.is_some(),
        boosted: false,
        id: if product == HARPE_II { 3 } else { 0 },
    })
}

/// A device behind the shared receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paired {
    pub product: u16,
    /// The number of its reports.
    pub id: u8,
}

/// Asks the shared receiver for its devices.
pub const ASK_PAIRED: Packet = short(&[1, 0xa0, 0, 0]);
/// Asks it whether its mouse may speak faster.
pub const ASK_BOOST: Packet = short(&[3, 0x7d, 0x20, 0x02]);

pub fn told_paired(reply: &[u8]) -> Vec<Paired> {
    let (all, _) = reply.get(5..).unwrap_or_default().as_chunks();
    all.iter()
        .map(|[low, high, id, _]| Paired {
            product: u16::from_le_bytes([*low, *high]),
            id: *id,
        })
        .take_while(|one| one.product != 0)
        .collect()
}

pub fn told_boost(reply: &[u8]) -> bool {
    reply.get(5) == Some(&1)
}

/// The first mouse the app knows among those devices.
pub fn behind_omni(all: &[Paired], boosted: bool) -> Option<Mouse> {
    all.iter().find_map(|one| {
        let model = MODELS
            .iter()
            .find(|model| model.omni.contains(&one.product))?;
        Some(Mouse {
            model,
            on_cable: false,
            boosted,
            id: one.id,
        })
    })
}

/// A packet, as long as the device wants it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    bytes: [u8; LONGEST],
    len: usize,
}

/// One for the shared receiver, or for what is behind it.
const fn short(rest: &[u8]) -> Packet {
    let mut bytes = [0; LONGEST];
    let mut at = 0;
    while at < rest.len() {
        bytes[at] = rest[at];
        at += 1;
    }
    Packet { bytes, len: 64 }
}

/// What an answer to a packet is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Yes(Vec<u8>),
    /// This device doesn't have it.
    No,
    /// The mouse sleeps or is off.
    Asleep,
}

impl Packet {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    /// `None` for the answer to something else.
    pub fn answer(&self, heard: &[u8]) -> Option<Heard> {
        let [id, a, b, c, ..] = *heard else {
            return None;
        };
        let sent = &self.bytes;
        if id != sent[0] {
            return None;
        }
        // Where one question has more than one part, the part comes back too.
        let has_part = matches!(sent[1..3], [0x12, 0x00 | 0x04]);
        match [a, b] {
            [0xff, 0xaa] => Some(Heard::No),
            [0, 0] if c == 0 => Some(Heard::Asleep),
            two if two == sent[1..3] && (!has_part || c == sent[3]) => {
                Some(Heard::Yes(heard.to_vec()))
            }
            _ => None,
        }
    }
}

/// What the mouse says of itself, one answer for each question it has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answers {
    pub power: Option<Vec<u8>>,
    pub profile: Option<Vec<u8>>,
    pub settings: Option<Vec<u8>>,
    pub two_ways: Option<Vec<u8>>,
    pub colors: Option<Vec<u8>>,
}

const DEBOUNCES: [u16; 6] = [12, 16, 20, 24, 28, 32];
/// The seconds of each number the mouse says.
const SLEEPS: [u16; 5] = [60, 120, 180, 300, 600];

impl Mouse {
    fn packet(&self, rest: &[u8]) -> Packet {
        let mut all = vec![self.id];
        all.extend(rest);
        let mut packet = short(&all);
        packet.len = if self.id == 0 { 65 } else { 64 };
        packet
    }

    /// `None` for a mouse without a battery.
    pub fn ask_power(&self) -> Option<Packet> {
        (self.model.power != Power::None).then(|| self.packet(&[0x12, 0x07]))
    }

    pub fn ask_profile(&self) -> Packet {
        self.packet(&[0x12, 0x00, 0x00])
    }

    pub fn ask_settings(&self) -> Packet {
        self.packet(&[0x12, 0x04, 0x00])
    }

    pub fn ask_two_ways(&self) -> Option<Packet> {
        (self.model.two_ways).then(|| self.packet(&[0x12, 0x04, 0x02]))
    }

    pub fn ask_colors(&self) -> Option<Packet> {
        (self.model.colors).then(|| self.packet(&[0x12, 0x04, 0x03]))
    }

    /// `None` too when the mouse is asleep: then it says zero.
    pub fn battery(&self, power: &[u8]) -> Option<Battery> {
        let (at, times) = match self.model.power {
            Power::None => return None,
            Power::Percent => (5, 1),
            Power::Quarters => (5, 25),
            Power::Carry => (7, 25),
        };
        let percent = power.get(at)?.checked_mul(times)?;
        (1..=100).contains(&percent).then_some(Battery {
            percent,
            charging: power.get(10).is_some_and(|one| *one > 0) || self.on_cable,
        })
    }

    fn sleep(&self, power: &[u8]) -> Option<u16> {
        if !matches!(self.model.power, Power::Percent | Power::Quarters) {
            return None;
        }
        match *power.get(6)? {
            0xff => Some(NEVER),
            code => SLEEPS.get(usize::from(code)).copied(),
        }
    }

    /// Which of its sets of settings the mouse uses, from 1.
    pub fn profile(&self, answers: &Answers) -> u8 {
        let at = if self.model.power == Power::Carry {
            10
        } else {
            11
        };
        let one = answers.profile.as_ref().and_then(|heard| heard.get(at));
        one.map_or(1, |one| one.saturating_add(1))
    }

    fn rates(&self) -> Vec<u16> {
        let (least, on_cable, in_the_air) = self.model.rates;
        let most = match self.on_cable {
            _ if self.boosted => 8000,
            true => on_cable,
            false => in_the_air,
        };
        let all = RATES.into_iter();
        all.filter(|rate| (least..=most).contains(rate)).collect()
    }

    /// Where a value is among the settings: after the DPI steps, two bytes
    /// each, as they are.
    fn field(&self, dial: Dial) -> Option<usize> {
        let after = match dial {
            Dial::Rate => 0,
            Dial::Debounce if self.model.debounce => 1,
            Dial::AngleSnap => 2,
            _ => return None,
        };
        (self.model.sure).then_some(self.model.stages + after)
    }

    /// Everything it said, as the app shows it.
    pub fn state(&self, answers: &Answers) -> State {
        let model = self.model;
        let mut dials = BTreeMap::new();
        if let Some(settings) = &answers.settings {
            let byte = |dial| {
                let field = self.field(dial)?;
                settings.get(5 + 2 * field).copied()
            };
            // Behind the shared receiver the faster rate is in the high half.
            let rate = byte(Dial::Rate).map(|raw| match raw >> 4 {
                fast @ 1.. if self.boosted => fast,
                _ => raw & 7,
            });
            let rate = rate.and_then(|code| RATES.get(usize::from(code)));
            dials.extend(rate.map(|rate| (Dial::Rate, *rate)));
            let debounce = byte(Dial::Debounce).filter(|raw| *raw <= 7);
            let time = |raw: u8| if raw == 0 { 0 } else { u16::from(raw) * 4 + 4 };
            dials.extend(debounce.map(|raw| (Dial::Debounce, time(raw))));
            let snap = byte(Dial::AngleSnap).filter(|raw| *raw < 2);
            dials.extend(snap.map(|raw| (Dial::AngleSnap, raw.into())));
        }
        let stages = self.stages(answers).unwrap_or_default();
        let at = if model.power == Power::Carry { 11 } else { 12 };
        let stage = answers.profile.as_ref().and_then(|heard| heard.get(at));
        let stage = stage.map(|stage| u16::from(*stage) + u16::from(model.from_zero));
        let stage = stage.filter(|stage| (1..=stages.len() as u16).contains(stage));
        dials.extend(stage.map(|stage| (Dial::Stage, stage)));
        let power = answers.power.as_deref();
        let sleep = power.and_then(|power| self.sleep(power));
        dials.extend(sleep.map(|sleep| (Dial::Sleep, sleep)));
        let sleeps = SLEEPS.into_iter().chain([NEVER]).collect();
        State {
            name: self.model.name.into(),
            on_cable: self.on_cable,
            battery: power.and_then(|power| self.battery(power)),
            profile: self.profile(answers),
            dials,
            stages,
            colors: (answers.colors.as_deref()).and_then(|heard| self.colors(heard)),
            choices: [
                (Dial::Rate, self.rates()),
                (Dial::Debounce, DEBOUNCES.to_vec()),
                (Dial::Sleep, sleeps),
            ]
            .into(),
            dpi: (model.dpi.0, model.dpi.1),
            dpi_step: model.dpi.2,
            most_stages: model.stages,
            same_stages: true,
            ..Default::default()
        }
    }

    fn stages(&self, answers: &Answers) -> Option<Vec<[u16; 2]>> {
        let (heard, wide) = match self.model.two_ways {
            true => (answers.two_ways.as_ref()?, 4),
            false => (answers.settings.as_ref()?, 2),
        };
        (0..self.model.stages)
            .map(|stage| {
                let at = 5 + stage * wide;
                let raw = u16::from_le_bytes([*heard.get(at)?, *heard.get(at + 1)?]);
                let dpi = raw.checked_add(1)?.checked_mul(self.model.dpi.2)?;
                Some([dpi; 2])
            })
            .collect()
    }

    fn colors(&self, heard: &[u8]) -> Option<Vec<Color>> {
        let (all, _) = heard.get(5..5 + 3 * self.model.stages)?.as_chunks();
        Some(all.to_vec())
    }

    /// What tells a change, in turn, from what the mouse has now. `None` for
    /// a value it doesn't have.
    pub fn tell(&self, change: &Change, now: &State, power: Option<&[u8]>) -> Option<Vec<Packet>> {
        let write = |field: usize, rest: &[u8]| {
            let mut all = vec![0x51, 0x31, field as u8, 0];
            all.extend(rest);
            self.packet(&all)
        };
        // One step has its DPI and its color together.
        let step = |stage: usize, dpi: u16, color: Option<&Color>| {
            let (least, most, by) = self.model.dpi;
            let fits = (least..=most).contains(&dpi) && dpi.is_multiple_of(by);
            let mut rest = fits.then(|| (dpi / by - 1).to_le_bytes().to_vec())?;
            rest.extend(color.into_iter().flatten());
            Some(write(stage, &rest))
        };
        let color = |all: &Option<Vec<Color>>, stage| {
            all.as_ref()
                .and_then(|all: &Vec<Color>| all.get(stage))
                .copied()
        };
        let mut all = match change {
            Change::Dial(..) if !now.takes(change) => return None,
            Change::Dial(Dial::Stage, stage) => {
                let there = (1..=self.model.stages as u16).contains(stage);
                there.then(|| vec![write(9, &[*stage as u8])])?
            }
            Change::Dial(Dial::Sleep, seconds) => {
                let code = match SLEEPS.iter().position(|one| one == seconds) {
                    Some(code) => code as u8,
                    None => 0xff,
                };
                // The warning goes with it: it stays as it was.
                self.sleep(power?)?;
                let warning = *power?.get(7)?;
                vec![self.packet(&[0x51, 0x37, 0, 0, code, 0, warning])]
            }
            Change::Dial(dial, value) => {
                let raw = match dial {
                    Dial::Rate => RATES.iter().position(|rate| rate == value)? as u8,
                    Dial::Debounce => (value / 4 - 1) as u8,
                    _ => *value as u8,
                };
                vec![write(self.field(*dial)?, &[raw])]
            }
            Change::Stages(stages) => {
                if stages.len() != now.stages.len() {
                    return None;
                }
                let changed = (stages.iter().zip(&now.stages).enumerate())
                    .filter(|(_, (wanted, has))| wanted != has);
                changed
                    .map(|(stage, ([dpi, _], _))| {
                        let color = color(&now.colors, stage);
                        step(stage, *dpi, color.as_ref())
                    })
                    .collect::<Option<_>>()?
            }
            Change::Colors(colors) => {
                let has = now.colors.as_ref()?;
                if colors.len() != has.len() || has.len() != now.stages.len() {
                    return None;
                }
                let changed =
                    (colors.iter().zip(has).enumerate()).filter(|(_, (wanted, has))| wanted != has);
                changed
                    .map(|(stage, (color, _))| step(stage, now.stages[stage][0], Some(color)))
                    .collect::<Option<_>>()?
            }
        };
        // Then the mouse writes it down.
        all.push(self.packet(&[0x50, 0x03]));
        Some(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mice() -> impl Iterator<Item = Mouse> {
        MODELS.iter().flat_map(|model| {
            [(true, 0), (false, 0), (false, 3)].map(|(on_cable, id)| Mouse {
                model,
                on_cable,
                boosted: id == 3,
                id,
            })
        })
    }

    /// A mouse of this kind that says something for everything.
    fn answers(mouse: &Mouse) -> Answers {
        let reply = |packet: Packet, rest: &[(usize, u8)]| {
            let mut heard = packet.bytes().to_vec();
            for (at, byte) in rest {
                heard[*at] = *byte;
            }
            heard
        };
        let fields = 5 + 2 * mouse.model.stages;
        let mut settings = vec![(fields, 3), (fields + 2, 2), (fields + 4, 0)];
        // 2000 everywhere.
        let [low, high] = (2000 / mouse.model.dpi.2 - 1).to_le_bytes();
        let dpi = |wide: usize| {
            let places = (0..mouse.model.stages).map(move |stage| 5 + stage * wide);
            places.flat_map(move |at| [(at, low), (at + 1, high)])
        };
        settings.extend(dpi(2));
        Answers {
            power: mouse
                .ask_power()
                .map(|ask| reply(ask, &[(5, 4), (6, 1), (7, 3)])),
            profile: Some(reply(mouse.ask_profile(), &[(11, 1), (12, 1)])),
            settings: Some(reply(mouse.ask_settings(), &settings)),
            two_ways: mouse
                .ask_two_ways()
                .map(|ask| reply(ask, &dpi(4).collect::<Vec<_>>())),
            colors: mouse.ask_colors().map(|ask| reply(ask, &[(5, 255)])),
        }
    }

    /// What the mouse would say after it was told.
    fn after(mouse: &Mouse, mut answers: Answers, told: &[Packet]) -> Answers {
        for packet in told {
            let sent = &packet.bytes()[1..];
            let wide = if mouse.model.two_ways { 4 } else { 2 };
            match sent[..2] {
                [0x51, 0x37] => {
                    let power = answers.power.as_mut().unwrap();
                    (power[6], power[7]) = (sent[4], sent[6]);
                }
                [0x51, 0x31] if sent[2] == 9 => {
                    let at = if mouse.model.power == Power::Carry {
                        11
                    } else {
                        12
                    };
                    let stage = sent[4] - u8::from(mouse.model.from_zero);
                    answers.profile.as_mut().unwrap()[at] = stage;
                }
                [0x51, 0x31] if usize::from(sent[2]) < mouse.model.stages => {
                    let stage = usize::from(sent[2]);
                    let heard = match mouse.model.two_ways {
                        true => answers.two_ways.as_mut(),
                        false => answers.settings.as_mut(),
                    };
                    let at = 5 + stage * wide;
                    heard.unwrap()[at..at + 2].copy_from_slice(&sent[4..6]);
                    if let Some(colors) = &mut answers.colors {
                        let at = 5 + stage * 3;
                        colors[at..at + 3].copy_from_slice(&sent[6..9]);
                    }
                }
                [0x51, 0x31] => {
                    let at = 5 + 2 * usize::from(sent[2]);
                    answers.settings.as_mut().unwrap()[at] = sent[4];
                }
                [0x50, 0x03] => {}
                _ => panic!("{sent:x?}"),
            }
        }
        answers
    }

    #[test]
    fn every_mouse_says_back_what_it_was_told() {
        for mouse in mice() {
            let heard = answers(&mouse);
            let now = mouse.state(&heard);
            let mut wanted: Vec<Change> = Vec::new();
            for dial in now.dials.keys() {
                let values = match now.choices(*dial) {
                    _ if *dial == Dial::Stage => (1..=now.stages.len() as u16).collect(),
                    [] => vec![0, 1],
                    all => all.to_vec(),
                };
                wanted.extend(values.into_iter().map(|value| Change::Dial(*dial, value)));
            }
            wanted.push(Change::Stages(now.with_dpi(1600).unwrap()));
            wanted.push(Change::Stages(vec![[now.dpi.1; 2]; now.stages.len()]));
            wanted.extend(now.colors.clone().map(|mut all| {
                all[1] = [1, 2, 3];
                Change::Colors(all)
            }));
            for change in wanted {
                let told = mouse.tell(&change, &now, heard.power.as_deref());
                let told = told.unwrap_or_else(|| panic!("{}: {change:?}", mouse.model.name));
                let then = mouse.state(&after(&mouse, heard.clone(), &told));
                let name = mouse.model.name;
                assert_eq!(change.before(&then), Some(change), "{name}");
                assert_eq!(then.dials.len(), now.dials.len());
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        let mouse = find(0x1b63, "").unwrap();
        let heard = answers(&mouse);
        let now = mouse.state(&heard);
        let tell = |change| mouse.tell(&change, &now, heard.power.as_deref());
        for (dial, value) in [
            (Dial::Rate, 8000),
            (Dial::Stage, 0),
            (Dial::Stage, 5),
            (Dial::AngleSnap, 2),
            (Dial::Sleep, 61),
            // It has none.
            (Dial::Debounce, 12),
            (Dial::LiftOff, 10),
        ] {
            assert_eq!(tell(Change::Dial(dial, value)), None, "{dial:?}");
        }
        for stages in [vec![[800; 2]; 3], vec![[825; 2]; 4], vec![[50; 2]; 4]] {
            assert_eq!(tell(Change::Stages(stages)), None);
        }
        // Without what it says of its power, the warning would be lost.
        assert_eq!(mouse.tell(&Change::Dial(Dial::Sleep, 60), &now, None), None);
    }

    /// Reset, calibration, pairing and firmware have commands of their own.
    #[test]
    fn no_packet_can_reset_the_mouse() {
        for mouse in mice() {
            let heard = answers(&mouse);
            let now = mouse.state(&heard);
            let values = (0..=700).chain([1000, 2000, 4000, 8000, NEVER]);
            let dials = values
                .flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value)))
                .chain([Change::Stages(vec![[1600; 2]; mouse.model.stages])]);
            for change in dials {
                let told = mouse.tell(&change, &now, heard.power.as_deref());
                for packet in told.into_iter().flatten() {
                    let sent = &packet.bytes()[1..];
                    let known = match sent[..2] {
                        [0x50, 0x03] | [0x51, 0x37] => true,
                        [0x51, 0x31] => sent[2] <= 6 || sent[2] == 9,
                        _ => false,
                    };
                    assert!(known, "{sent:x?}");
                    assert_eq!(packet.bytes().len(), 65 - usize::from(mouse.id != 0));
                }
            }
        }
    }

    #[test]
    fn an_answer_is_of_its_own_packet() {
        let mouse = find(0x1a92, "").unwrap();
        let asked = mouse.ask_two_ways().unwrap();
        let mut heard = asked.bytes().to_vec();
        assert_eq!(asked.answer(&heard), Some(Heard::Yes(heard.clone())));
        assert_eq!(mouse.ask_settings().answer(&heard), None);
        assert_eq!(asked.answer(&[0; 65]), Some(Heard::Asleep));
        heard[1..3].copy_from_slice(&[0xff, 0xaa]);
        assert_eq!(asked.answer(&heard), Some(Heard::No));
        assert_eq!(asked.answer(&[]), None);
        heard[0] = 3;
        assert_eq!(asked.answer(&heard), None);
    }

    #[test]
    fn what_a_mouse_says_is_read() {
        let mouse = find(0x18e5, "").unwrap();
        let state = mouse.state(&answers(&mouse));
        assert_eq!(
            (state.name.as_str(), state.on_cable),
            ("ROG Chakram", false)
        );
        assert_eq!(state.battery.unwrap().percent, 100);
        assert_eq!((state.profile, state.stage()), (2, Some(0)));
        assert_eq!(state.stages, vec![[2000; 2]; 4]);
        assert_eq!(state.dials[&Dial::Rate], 1000);
        assert_eq!(state.dials[&Dial::Debounce], 12);
        assert_eq!(state.dials[&Dial::Sleep], 120);
        // Where the places are not sure only the DPI is there.
        let mouse = find(0x1846, "").unwrap();
        let state = mouse.state(&answers(&mouse));
        assert_eq!(state.dials.keys().collect::<Vec<_>>(), [&Dial::Stage]);
        // Nothing heard, nothing made up.
        let state = mouse.state(&Answers::default());
        assert!(state.dials.is_empty() && state.stages.is_empty());
    }

    #[test]
    fn a_mouse_is_known_by_its_numbers() {
        let find_it = |product, says| find(product, says).map(|mouse| mouse.model.name);
        assert_eq!(
            find_it(HARPE_II, "ROG HARPE II ACE"),
            Some("ROG Harpe II Ace")
        );
        assert_eq!(find_it(HARPE_II, "ROG HARPE II EXTREME"), Some(EDITION_20));
        assert_eq!(find(HARPE_II, "").unwrap().id, 3);
        // Laptops, keyboards, docks and mouse mats of the same maker.
        for other in [0x19b6, 0x1a30, 0x1a83, 0x1c7f, 0x1891, 0x18dd, OMNI] {
            assert_eq!(find(other, ""), None);
        }
        let mut all: Vec<u16> = MODELS
            .iter()
            .flat_map(|model| [model.cable, model.receiver].concat())
            .collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    #[test]
    fn a_shared_receiver_says_its_devices() {
        let mut heard = [0; 64];
        heard[..13].copy_from_slice(&[1, 0xa0, 0, 0, 0, 0x85, 0x1a, 2, 4, 0x65, 0x1b, 3, 5]);
        let all = told_paired(&heard);
        assert_eq!(all.len(), 2);
        let mouse = behind_omni(&all, true).unwrap();
        assert_eq!(mouse.model.name, "ROG Harpe Ace Mini");
        assert_eq!((mouse.id, mouse.on_cable), (3, false));
        assert_eq!(mouse.rates().last(), Some(&8000));
        assert_eq!(behind_omni(&all[..1], true), None);
        assert!(told_paired(&[]).is_empty());
    }
}
