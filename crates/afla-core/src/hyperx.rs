//! HyperX's first Pulsefire Haste mice. Nobody has tried one with this app yet.
//!
//! Left out on purpose: the polling rate, which can be told but not asked, and
//! the colors of the DPI steps, which can be asked but not told.

use crate::mouse::{Battery, Change, Dial, State};

/// A packet, the number of the report first.
pub type Packet = [u8; 65];
/// The part of a mouse that takes these packets.
pub const USAGE: (u16, u16) = (0xff00, 1);

pub const DPI_READ: u8 = 0x53;
pub const BATTERY_READ: u8 = 0x51;
const DPI_WRITE: u8 = 0xd3;
const SAVE: u8 = 0xde;
/// Saves the DPI settings and nothing else.
const SAVE_DPI: u8 = 0x03;
const LEVELS: usize = 5;
const DPI: (u16, u16, u16) = (200, 16_000, 100);

/// A mouse this app knows.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    pub vendor: u16,
    pub product: u16,
    pub name: &'static str,
    pub on_cable: bool,
}

const fn model(vendor: u16, product: u16, name: &'static str, on_cable: bool) -> Model {
    Model {
        vendor,
        product,
        name,
        on_cable,
    }
}

const HASTE: &str = "HyperX Pulsefire Haste";

const MODELS: [Model; 4] = [
    model(0x0951, 0x1727, HASTE, true),
    model(0x03f0, 0x0f8f, HASTE, true),
    model(0x03f0, 0x048e, HASTE, true),
    model(0x03f0, 0x028e, HASTE, false),
];

pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|model| (model.vendor, model.product) == (vendor, product))
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("HyperX", "Pulsefire Haste"))
}

fn packet(bytes: &[u8]) -> Packet {
    let mut packet = [0; 65];
    for (to, byte) in packet[1..].iter_mut().zip(bytes) {
        *to = *byte;
    }
    packet
}

pub fn ask(what: u8) -> Packet {
    packet(&[what])
}

/// The answer to `ask(what)`, without the number of the report.
pub fn answer(what: u8, heard: &[u8]) -> Option<Vec<u8>> {
    let whole = heard.len() == 65 && heard[..2] == [0, what];
    whole.then(|| heard[1..].to_vec())
}

pub fn battery(heard: &[u8]) -> Option<Battery> {
    let [percent, state] = *heard.get(4..)?.first_chunk()?;
    (1..=100).contains(&percent).then_some(Battery {
        percent,
        charging: state == 1,
    })
}

/// The DPI settings as the mouse says them.
struct Table {
    /// The levels it goes through, among its five.
    on: Vec<usize>,
    active: usize,
    dpi: [u16; LEVELS],
    lift_off: u8,
}

fn table(heard: &[u8]) -> Option<Table> {
    let heard: &[u8; 38] = heard.first_chunk()?;
    let dpi = std::array::from_fn(|level| {
        let at = 12 + 2 * level;
        u16::from_le_bytes([heard[at], heard[at + 1]]).saturating_mul(DPI.2)
    });
    let on: Vec<usize> = (0..LEVELS).filter(|one| heard[5] >> one & 1 == 1).collect();
    let fine = !on.is_empty() && on.iter().all(|level| is_dpi(dpi[*level]));
    fine.then_some(Table {
        on,
        active: heard[4].into(),
        dpi,
        lift_off: heard[37],
    })
}

fn is_dpi(dpi: u16) -> bool {
    (DPI.0..=DPI.1).contains(&dpi) && dpi.is_multiple_of(DPI.2)
}

/// `None` when the answer makes no sense.
pub fn state(model: &Model, heard: &[u8], battery: Option<Battery>) -> Option<State> {
    let table = table(heard)?;
    let mut state = State {
        name: model.name.into(),
        on_cable: model.on_cable,
        battery,
        stages: table.on.iter().map(|at| [table.dpi[*at]; 2]).collect(),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        most_stages: table.on.len(),
        same_stages: true,
        ..Default::default()
    };
    if let Some(at) = table.on.iter().position(|level| *level == table.active) {
        state.dials.insert(Dial::Stage, at as u16 + 1);
    }
    // In millimeters.
    if let 1 | 2 = table.lift_off {
        let tenths = u16::from(table.lift_off) * 10;
        state.dials.insert(Dial::LiftOff, tenths);
        state.choices.insert(Dial::LiftOff, vec![10, 20]);
    }
    Some(state)
}

/// The packets that make the change, from what the mouse says now.
pub fn tell(change: &Change, heard: &[u8]) -> Option<Vec<Packet>> {
    let table = table(heard)?;
    let save = packet(&[SAVE, SAVE_DPI]);
    match change {
        Change::Dial(Dial::Stage, step) => {
            let level = *table.on.get(usize::from(*step).checked_sub(1)?)?;
            Some(vec![packet(&[DPI_WRITE, 0, 0, 1, level as u8])])
        }
        Change::Dial(Dial::LiftOff, tenths @ (10 | 20)) if matches!(table.lift_off, 1 | 2) => {
            let mm = (tenths / 10) as u8;
            Some(vec![packet(&[DPI_WRITE, 5, 0, 1, mm, mm]), save])
        }
        Change::Stages(stages) => {
            let fits = |&[x, y]: &[u16; 2]| x == y && is_dpi(x);
            if stages.len() != table.on.len() || !stages.iter().all(fits) {
                return None;
            }
            let mut packets: Vec<Packet> = (table.on.iter().zip(stages))
                .filter(|(level, stage)| table.dpi[**level] != stage[0])
                .map(|(level, stage)| {
                    let [low, high] = (stage[0] / DPI.2).to_le_bytes();
                    packet(&[DPI_WRITE, 2, *level as u8, 2, low, high])
                })
                .collect();
            packets.push(save);
            Some(packets)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// Levels 400, 800, 1600, 3200 and 6400, the last one off, on the second.
    fn memory() -> Vec<u8> {
        let mut heard = vec![0; 64];
        heard[0] = DPI_READ;
        (heard[4], heard[5], heard[37]) = (1, 0b01111, 2);
        for (level, dpi) in [4u8, 8, 16, 32, 64].into_iter().enumerate() {
            heard[12 + 2 * level] = dpi;
        }
        heard
    }

    fn after(mut heard: Vec<u8>, packets: &[Packet]) -> Vec<u8> {
        for packet in packets {
            match packet[1..] {
                [DPI_WRITE, 0, _, 1, level, ..] => heard[4] = level,
                [DPI_WRITE, 5, _, 1, mm, ..] => heard[37] = mm,
                [DPI_WRITE, 2, level, 2, low, high, ..] => {
                    heard[12 + 2 * usize::from(level)..][..2].copy_from_slice(&[low, high]);
                }
                [SAVE, SAVE_DPI, ..] => {}
                _ => panic!("{packet:x?}"),
            }
        }
        heard
    }

    #[test]
    fn every_mouse_says_back_what_it_was_told() {
        for model in &MODELS {
            let now = state(model, &memory(), None).unwrap();
            let mut wanted: Vec<Change> = (1..=4).map(|v| Change::Dial(Dial::Stage, v)).collect();
            wanted.extend([10, 20].map(|v| Change::Dial(Dial::LiftOff, v)));
            wanted.push(Change::Stages(vec![[200; 2]; 4]));
            wanted.push(Change::Stages(vec![[16_000; 2]; 4]));
            wanted.push(Change::Stages(now.with_dpi(1200).unwrap()));
            for change in wanted {
                let told = tell(&change, &memory()).unwrap();
                let then = state(model, &after(memory(), &told), None).unwrap();
                assert_eq!(change.before(&then), Some(change));
            }
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let values = (0..=700).chain([1000, 2000, 4000, 8000, NEVER]);
        let changes = values
            .flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value)))
            .chain([Change::Stages(vec![[1600; 2]; 4])]);
        for change in changes {
            for packet in tell(&change, &memory()).into_iter().flatten() {
                assert!(
                    matches!(
                        packet[1..],
                        [DPI_WRITE, 0 | 2 | 5, ..] | [SAVE, SAVE_DPI, ..]
                    ),
                    "{packet:x?}"
                );
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        for change in [
            Change::Dial(Dial::Stage, 0),
            Change::Dial(Dial::Stage, 5),
            Change::Dial(Dial::LiftOff, 7),
            Change::Dial(Dial::Rate, 1000),
            Change::Stages(vec![[800; 2]; 3]),
            Change::Stages(vec![[850; 2]; 4]),
            Change::Stages(vec![[16_100; 2]; 4]),
            Change::Stages(vec![[800, 900]; 4]),
            Change::Colors(vec![[0; 3]; 4]),
        ] {
            assert_eq!(tell(&change, &memory()), None, "{change:?}");
        }
    }

    #[test]
    fn answers_are_checked() {
        let mut heard = [0; 65];
        heard[1] = DPI_READ;
        assert!(answer(DPI_READ, &heard).is_some());
        assert_eq!(answer(BATTERY_READ, &heard), None);
        assert_eq!(answer(DPI_READ, &heard[..10]), None);
        // Nothing but zeros is not a mouse's settings.
        assert_eq!(state(&MODELS[0], &heard[1..], None), None);
        assert_eq!(state(&MODELS[0], &memory()[..20], None), None);
        assert_eq!(
            battery(&[0x51, 0, 0, 0, 80, 1]).map(|b| b.percent),
            Some(80)
        );
        assert_eq!(battery(&[0x51]), None);
    }

    #[test]
    fn no_product_twice() {
        for (at, model) in MODELS.iter().enumerate() {
            assert_eq!(find(model.vendor, model.product), Some(&MODELS[at]));
        }
    }
}
