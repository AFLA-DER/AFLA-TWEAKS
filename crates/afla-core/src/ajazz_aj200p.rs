//! AJAZZ's AJ200 and AJ200P. Nobody has tried one with this app yet.
//!
//! Left out: the lift-off distance, said only as low, medium and high.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, State};

pub const VENDOR: u16 = 0x363c;
pub const USAGE: (u16, u16) = (0xffa0, 2);
/// Every packet, the number of the report first.
pub const FRAME: usize = 128;
pub type Frame = [u8; FRAME];

const REPORT: u8 = 0x0b;
const REPLY: u8 = 0x0a;
const INFO: u8 = 0x13;
const SETTINGS: u8 = 0x17;
const PUT_SETTINGS: u8 = 0x18;
const DPI: u8 = 0x19;
const PUT_DPI: u8 = 0x1a;

const RATES: [(u16, u8); 7] = [
    (125, 8),
    (250, 4),
    (500, 2),
    (1000, 1),
    (2000, 16),
    (4000, 32),
    (8000, 64),
];
const SLEEPS: [u16; 8] = [10, 30, 60, 120, 180, 300, 900, 1800];
const MOST_DEBOUNCE: u8 = 20;
const STAGES: u8 = 8;
/// Where the switches are in the settings.
const SWITCHES: [(Dial, usize); 2] = [(Dial::MotionSync, 8), (Dial::AngleSnap, 10)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensor {
    Paw3311,
    Paw3395,
    Paw3950,
    Paw3955,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    sensor: Sensor,
    most: u16,
    cable: u16,
    receivers: &'static [u16],
    wheel: bool,
}

const fn model(
    name: &'static str,
    sensor: Sensor,
    most: u16,
    cable: u16,
    receivers: &'static [u16],
) -> Model {
    Model {
        name,
        sensor,
        most,
        cable,
        receivers,
        wheel: false,
    }
}

use Sensor::{Paw3311, Paw3395, Paw3950, Paw3955};

/// The top DPI of the 3955 is past what a step can say here: 65,000 is kept.
const MODELS: [Model; 9] = [
    model("AJ200 NL AI MC", Paw3311, 24_000, 0xed03, &[0xed05]),
    model("AJ200P NL AI MC", Paw3311, 26_000, 0xed06, &[0xed00]),
    model(
        "AJ200 NL AI PRO+",
        Paw3395,
        32_000,
        0xed07,
        &[0xed08, 0xfc08],
    ),
    model(
        "AJ200P NL AI ULTRA",
        Paw3950,
        42_000,
        0xed09,
        &[0xed0a, 0xfc0a],
    ),
    Model {
        wheel: true,
        ..model(
            "AJ200P NL AI ULTRA+",
            Paw3950,
            42_000,
            0xed0b,
            &[0xed0c, 0xfc0c],
        )
    },
    model(
        "AJ200P NL AI ULTRA-3955",
        Paw3955,
        65_000,
        0xed1d,
        &[0xed1e],
    ),
    model("AJ200P NL AI ULTRA nano", Paw3955, 65_000, 0, &[0xfc1e]),
    Model {
        wheel: true,
        ..model(
            "AJ200P AI MASTER",
            Paw3955,
            65_000,
            0xed1b,
            &[0xed1c, 0xfc1c],
        )
    },
    model(
        "AJ200P NL AI S ULTRA",
        Paw3955,
        65_000,
        0xed25,
        &[0xed26, 0xfc26],
    ),
];

impl Model {
    /// The length of its settings.
    fn settings(self) -> usize {
        30 + usize::from(self.sensor != Paw3311) + 8 * usize::from(self.wheel)
    }

    fn table(self) -> usize {
        if self.sensor == Paw3955 { 64 } else { 48 }
    }

    fn step(self) -> u16 {
        if self.sensor == Paw3955 { 1 } else { 50 }
    }

    fn fastest(self, on_cable: bool) -> u16 {
        match (self.sensor, on_cable) {
            (Paw3311, _) => 1_000,
            (_, true) => 8_000,
            _ if [
                "AJ200P NL AI ULTRA+",
                "AJ200P NL AI ULTRA nano",
                "AJ200P AI MASTER",
            ]
            .contains(&self.name)
                || self.name == "AJ200P NL AI S ULTRA" =>
            {
                8_000
            }
            _ => 4_000,
        }
    }

    fn rates(self, on_cable: bool) -> Vec<u16> {
        let fastest = self.fastest(on_cable);
        (RATES.map(|(hz, _)| hz).into_iter())
            .filter(|hz| *hz <= fastest)
            .collect()
    }
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.iter().map(|model| ("AJAZZ", model.name))
}

/// The mouse with this number, and whether it is the cable's.
pub fn find(vendor: u16, product: u16) -> Option<(Model, bool)> {
    if vendor != VENDOR || product == 0 {
        return None;
    }
    let model = *MODELS
        .iter()
        .find(|model| model.cable == product || model.receivers.contains(&product))?;
    Some((model, model.cable == product))
}

fn packet(command: u8, payload: &[u8]) -> Frame {
    let mut frame = [0; FRAME];
    frame[..3].copy_from_slice(&[REPORT, command, payload.len() as u8]);
    frame[3..3 + payload.len()].copy_from_slice(payload);
    frame
}

pub fn ask_info() -> Frame {
    packet(INFO, &[])
}

pub fn ask_settings() -> Frame {
    packet(SETTINGS, &[])
}

pub fn ask_dpi() -> Frame {
    packet(DPI, &[])
}

/// What an answer to `asked` carries; `Some(None)` when it says it failed.
pub fn answer(asked: &Frame, heard: &[u8]) -> Option<Option<Vec<u8>>> {
    let [report, command, len, status, ..] = *heard else {
        return None;
    };
    if ![REPLY, REPORT].contains(&report) || command != asked[1] {
        return None;
    }
    if status != 0 {
        return Some(None);
    }
    // Only the table of the DPI leaves the status out of its length.
    let len = usize::from(len).checked_sub(usize::from(command != DPI))?;
    Some(heard.get(4..4 + len).map(<[u8]>::to_vec))
}

/// The set in use, from 1, and the battery.
pub fn told_info(data: &[u8]) -> Option<(u8, Battery)> {
    let info: &[u8; 54] = data.try_into().ok()?;
    let (percent, profile) = (info[14], info[17]);
    let battery = Battery {
        percent,
        charging: info[16] != 1 && info[13] == 1 && percent < 100,
    };
    (profile <= 4 && percent <= 100).then_some((profile + 1, battery))
}

/// The settings and the table of the DPI, as long as the model has them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub settings: Vec<u8>,
    pub table: Vec<u8>,
}

fn fits(model: Model, memory: &Memory) -> bool {
    let settings = &memory.settings;
    settings.len() == model.settings()
        && memory.table.len() == model.table()
        && (1..=STAGES).contains(&settings[2])
        && settings[3] < settings[2]
}

fn stages(model: Model, memory: &Memory) -> Vec<[u16; 2]> {
    let stride = model.table() / usize::from(STAGES);
    (memory.table.chunks(stride))
        .take(usize::from(memory.settings[2]))
        .map(|one| {
            if stride == 6 {
                let wide = |at: u8, shift: u8| {
                    let high = u16::from(one[2] >> shift & 3) << 8;
                    ((high | u16::from(one[usize::from(at)])) + 1) * 50
                };
                [wide(0, 6), wide(1, 2)]
            } else {
                // Past 65,535 a step is shown as that.
                let wide = |low: usize, high: u8| {
                    if high != 0 {
                        u16::MAX
                    } else {
                        u16::from_le_bytes([one[low], one[low + 1]])
                    }
                };
                [wide(1, one[0] & 15), wide(3, one[0] >> 4)]
            }
        })
        .collect()
}

pub fn state(model: Model, memory: &Memory, on_cable: bool, info: Option<(u8, Battery)>) -> State {
    let mut dials = BTreeMap::new();
    let mut choices = BTreeMap::new();
    let mut shown = Vec::new();
    if fits(model, memory) {
        let settings = &memory.settings;
        let code = settings[usize::from(on_cable)];
        if let Some((hz, _)) = RATES.iter().find(|(_, one)| *one == code) {
            dials.insert(Dial::Rate, *hz);
        }
        choices.insert(Dial::Rate, model.rates(on_cable));
        dials.insert(Dial::Stage, u16::from(settings[3]) + 1);
        if settings[7] <= MOST_DEBOUNCE {
            dials.insert(Dial::Debounce, settings[7].into());
            choices.insert(Dial::Debounce, (0..=MOST_DEBOUNCE.into()).collect());
        }
        for (dial, at) in SWITCHES {
            if settings[at] <= 1 {
                dials.insert(dial, settings[at].into());
            }
        }
        dials.insert(Dial::Sleep, u16::from(settings[25]) * 10);
        choices.insert(Dial::Sleep, SLEEPS.to_vec());
        shown = stages(model, memory);
    }
    State {
        name: format!("AJAZZ {}", model.name),
        on_cable,
        battery: info.map(|(_, battery)| battery),
        profile: info.map_or(1, |(profile, _)| profile),
        dials,
        choices,
        dpi: (model.step().max(50), model.most),
        dpi_step: model.step(),
        most_stages: shown.len(),
        same_stages: true,
        stages: shown,
        ..Default::default()
    }
}

/// The write of a change: a whole block as it was read but for the one thing.
pub fn tell(model: Model, change: &Change, memory: &Memory, on_cable: bool) -> Option<Frame> {
    if !fits(model, memory) {
        return None;
    }
    if let Change::Stages(wanted) = change {
        return table(model, wanted, memory);
    }
    let mut new = memory.settings.clone();
    match change {
        Change::Dial(Dial::Rate, value) if model.rates(on_cable).contains(value) => {
            new[usize::from(on_cable)] = RATES.iter().find(|(hz, _)| hz == value)?.1;
        }
        Change::Dial(Dial::Stage, value) => {
            if !(1..=u16::from(new[2])).contains(value) {
                return None;
            }
            new[3] = *value as u8 - 1;
        }
        Change::Dial(Dial::Debounce, value) if *value <= MOST_DEBOUNCE.into() => {
            new[7] = *value as u8;
        }
        Change::Dial(Dial::Sleep, value) if SLEEPS.contains(value) => {
            new[25] = (value / 10) as u8;
            // The deep sleep has to come later: as the maker's program
            // does, a minute after, when it wouldn't.
            if new[26] <= new[25] {
                new[26] = (value / 10 + 6) as u8;
            }
        }
        Change::Dial(dial, value @ 0..=1) => {
            let (_, at) = SWITCHES.iter().find(|(one, _)| one == dial)?;
            new[*at] = *value as u8;
        }
        _ => return None,
    }
    Some(packet(PUT_SETTINGS, &new))
}

fn table(model: Model, wanted: &[[u16; 2]], memory: &Memory) -> Option<Frame> {
    let now = stages(model, memory);
    if wanted.len() != now.len() {
        return None;
    }
    let mut new = memory.table.clone();
    let stride = model.table() / usize::from(STAGES);
    for ((one, stage), old) in new.chunks_mut(stride).zip(wanted).zip(&now) {
        if stage == old {
            continue;
        }
        let [x, y] = *stage;
        let ok = |dpi: u16| dpi >= 50 && dpi <= model.most && dpi.is_multiple_of(model.step());
        if !ok(x) || !ok(y) {
            return None;
        }
        if stride == 6 {
            let (x, y) = (x / 50 - 1, y / 50 - 1);
            one[0] = x as u8;
            one[1] = y as u8;
            one[2] = one[2] & 0x33 | ((x >> 8) as u8) << 6 | ((y >> 8) as u8) << 2;
        } else {
            one[0] = 0;
            one[1..3].copy_from_slice(&x.to_le_bytes());
            one[3..5].copy_from_slice(&y.to_le_bytes());
        }
    }
    Some(packet(PUT_DPI, &new))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(model: Model) -> Memory {
        let mut settings = vec![0; model.settings()];
        settings[..4].copy_from_slice(&[1, 1, 8, 0]);
        settings[25..27].copy_from_slice(&[6, 90]);
        let mut table = vec![0; model.table()];
        for one in table.chunks_mut(model.table() / 8) {
            if one.len() == 6 {
                one.copy_from_slice(&[15, 15, 0x11, 7, 8, 9]);
            } else {
                one.copy_from_slice(&[0, 32, 3, 32, 3, 7, 8, 9]);
            }
        }
        Memory { settings, table }
    }

    fn change(model: Model, kept: &mut Memory, change: &Change, cable: bool) -> Option<()> {
        let sent = tell(model, change, kept, cable)?;
        let len = usize::from(sent[2]);
        let block = match sent[1] {
            PUT_SETTINGS => &mut kept.settings,
            PUT_DPI => &mut kept.table,
            other => panic!("{other:#x}"),
        };
        assert_eq!((sent[0], len), (REPORT, block.len()));
        block.copy_from_slice(&sent[3..3 + len]);
        Some(())
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for model in MODELS {
            for cable in [false, true] {
                let mut kept = memory(model);
                let state = |kept: &Memory| state(model, kept, cable, None);
                for (dial, values) in state(&kept).choices {
                    for value in values {
                        change(model, &mut kept, &Change::Dial(dial, value), cable).unwrap();
                        assert_eq!(state(&kept).dials[&dial], value);
                    }
                }
                for (dial, _) in SWITCHES {
                    for value in [1, 0] {
                        change(model, &mut kept, &Change::Dial(dial, value), cable).unwrap();
                        assert_eq!(state(&kept).dials[&dial], value);
                    }
                }
                for stage in 1..=8 {
                    let step = Change::Dial(Dial::Stage, stage);
                    change(model, &mut kept, &step, cable).unwrap();
                    assert_eq!(state(&kept).dials[&Dial::Stage], stage);
                }
                for dpi in [50, 800, 12_800, model.most] {
                    let mut all = state(&kept).stages;
                    all[7] = [dpi, 400];
                    change(model, &mut kept, &Change::Stages(all.clone()), cable).unwrap();
                    assert_eq!(state(&kept).stages, all);
                }
                assert_eq!(kept.table[model.table() - 3..], [7, 8, 9]);
            }
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let (model, _) = find(VENDOR, 0xed00).unwrap();
        for wrong in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 9),
            Change::Dial(Dial::Debounce, 21),
            Change::Dial(Dial::Sleep, 45),
            Change::Dial(Dial::LiftOff, 10),
            Change::Stages(vec![[825; 2]; 8]),
            Change::Stages(vec![[800; 2]]),
        ] {
            assert_eq!(
                tell(model, &wrong, &memory(model), false),
                None,
                "{wrong:?}"
            );
        }
        let mut short = memory(model);
        short.settings.pop();
        let rate = Change::Dial(Dial::Rate, 500);
        assert_eq!(tell(model, &rate, &short, false), None);
    }

    #[test]
    fn an_answer_belongs_to_its_own_packet() {
        let heard = [REPLY, SETTINGS, 3, 0, 5, 6, 0];
        assert_eq!(answer(&ask_settings(), &heard), Some(Some(vec![5, 6])));
        assert_eq!(answer(&ask_dpi(), &heard), None);
        assert_eq!(answer(&ask_settings(), &heard[..5]), Some(None));
        assert_eq!(answer(&ask_settings(), &heard[..3]), None);
        assert_eq!(
            answer(&ask_settings(), &[REPLY, SETTINGS, 3, 1]),
            Some(None)
        );
        assert_eq!(told_info(&[0; 53]), None);
    }

    #[test]
    fn no_number_is_another_familys() {
        let all: Vec<u16> = (MODELS.iter())
            .flat_map(|model| model.receivers.iter().chain([&model.cable]))
            .copied()
            .filter(|product| *product != 0)
            .collect();
        for (at, product) in all.iter().enumerate() {
            assert!(!all[at + 1..].contains(product));
            assert!(crate::xvi::find(VENDOR, *product).is_none());
            assert!(crate::compx::find(VENDOR, *product).is_none());
        }
    }
}
