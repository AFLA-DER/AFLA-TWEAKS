//! HyperX's Pulsefire Haste 2 S and Haste 2 Wireless. Nobody has tried one with
//! this app yet.
//!
//! Both tables of settings are read whole and written back whole, with only
//! what was asked changed.

use crate::mouse::{Battery, Change, Color, Dial, State};

/// A packet, the number of the report first.
pub type Packet = [u8; 64];

/// What to ask: the number of the report and what of it.
pub type What = (u8, u8);
pub const TABLE_READ: What = (0x32, 2);
pub const SENSOR_READ: What = (0x36, 2);
pub const BATTERY_READ: What = (0x50, 2);
/// Whether the mouse is there, asked of a receiver.
pub const THERE_READ: What = (0x52, 1);
const TABLE_WRITE: What = (0x32, 1);
const SENSOR_WRITE: What = (0x36, 1);
/// Written here, a table is both in use and saved.
const SAVED: u8 = 1;

const LEVELS: usize = 5;
const DPI: (u16, u16, u16) = (50, 26_000, 50);
/// Each rate and the byte that says it.
const RATES: [(u16, u8); 4] = [(125, 0x40), (250, 0x20), (500, 0x10), (1000, 0x08)];
/// Lift-off in tenths of a millimeter and its byte.
const LIFT_OFF: [(u16, u8); 2] = [(10, 0), (20, 2)];

/// A mouse this app knows.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    pub product: u16,
    pub name: &'static str,
    pub usage: (u16, u16),
    pub on_cable: bool,
    motion_sync: bool,
}

pub const VENDOR: u16 = 0x03f0;
const HASTE_2_S: Model = Model {
    product: 0,
    name: "HyperX Pulsefire Haste 2 S",
    usage: (0xff90, 0xff00),
    on_cable: true,
    motion_sync: true,
};
const HASTE_2: Model = Model {
    name: "HyperX Pulsefire Haste 2 Wireless",
    usage: (0xff00, 1),
    motion_sync: false,
    ..HASTE_2_S
};

const MODELS: [Model; 4] = [
    Model {
        product: 0x0ab8,
        ..HASTE_2_S
    },
    Model {
        product: 0x0bb8,
        on_cable: false,
        ..HASTE_2_S
    },
    Model {
        product: 0x0d97,
        ..HASTE_2
    },
    Model {
        product: 0x0f98,
        on_cable: false,
        ..HASTE_2
    },
];

pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    (MODELS.iter()).find(|model| vendor == VENDOR && model.product == product)
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    ["Pulsefire Haste 2 S", "Pulsefire Haste 2 Wireless"]
        .into_iter()
        .map(|name| ("HyperX", name))
}

fn packet((report, sub): What, bytes: &[u8]) -> Packet {
    let mut packet = [0; 64];
    (packet[0], packet[1]) = (report, sub);
    for (to, byte) in packet[2..].iter_mut().zip(bytes) {
        *to = *byte;
    }
    packet
}

/// The set in use is number 0.
pub fn ask(what: What) -> Packet {
    packet(what, &[0])
}

/// The answer to `ask(what)`, without the number of the report, which is one
/// more than the question's.
pub fn answer((report, sub): What, heard: &[u8]) -> Option<Vec<u8>> {
    let whole = heard.len() == 64 && heard[..2] == [report + 1, sub];
    whole.then(|| heard[1..].to_vec())
}

pub fn is_there(heard: &[u8]) -> bool {
    heard.get(1) == Some(&1)
}

pub fn battery(heard: &[u8]) -> Option<Battery> {
    let [percent, state] = *heard.get(1..)?.first_chunk()?;
    (percent <= 100).then_some(Battery {
        percent,
        charging: state == 1,
    })
}

/// Rate, levels on, level in use, then five levels of DPI and color.
const TABLE: usize = 4 + 5 * LEVELS;
/// Angle snapping, angle, whether turned, lift-off, motion sync.
const SENSOR: usize = 6;

fn dpi_of(table: &[u8; TABLE], level: usize) -> u16 {
    let at = 4 + 5 * level;
    let code = u16::from_le_bytes([table[at], table[at + 1]]);
    code.saturating_add(1).saturating_mul(DPI.2)
}

fn levels(table: &[u8; TABLE]) -> Vec<usize> {
    (0..LEVELS).filter(|one| table[2] >> one & 1 == 1).collect()
}

fn is_dpi(dpi: u16) -> bool {
    (DPI.0..=DPI.1).contains(&dpi) && dpi.is_multiple_of(DPI.2)
}

fn checked(heard: &[u8]) -> Option<&[u8; TABLE]> {
    let table: &[u8; TABLE] = heard.first_chunk()?;
    let on = levels(table);
    let fine = !on.is_empty() && on.iter().all(|level| is_dpi(dpi_of(table, *level)));
    fine.then_some(table)
}

/// `None` when the answers make no sense.
pub fn state(
    model: &Model,
    table: &[u8],
    sensor: &[u8],
    battery: Option<Battery>,
) -> Option<State> {
    let table = checked(table)?;
    let on = levels(table);
    let colors: Vec<Color> = (on.iter())
        .filter_map(|level| table[6 + 5 * level..].first_chunk().copied())
        .collect();
    let mut state = State {
        name: model.name.into(),
        on_cable: model.on_cable,
        battery,
        stages: on.iter().map(|level| [dpi_of(table, *level); 2]).collect(),
        colors: Some(colors),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        most_stages: on.len(),
        same_stages: true,
        ..Default::default()
    };
    if let Some(at) = on.iter().position(|level| *level == usize::from(table[3])) {
        state.dials.insert(Dial::Stage, at as u16 + 1);
    }
    if let Some((rate, _)) = RATES.iter().find(|(_, byte)| *byte == table[1]) {
        state.dials.insert(Dial::Rate, *rate);
        let all = RATES.iter().map(|(rate, _)| *rate).collect();
        state.choices.insert(Dial::Rate, all);
    }
    if let Some(sensor) = sensor.first_chunk::<SENSOR>() {
        if sensor[1] < 2 {
            state.dials.insert(Dial::AngleSnap, sensor[1].into());
        }
        if let Some((tenths, _)) = LIFT_OFF.iter().find(|(_, byte)| *byte == sensor[4]) {
            state.dials.insert(Dial::LiftOff, *tenths);
            let all = LIFT_OFF.iter().map(|(tenths, _)| *tenths).collect();
            state.choices.insert(Dial::LiftOff, all);
        }
        if model.motion_sync && sensor[5] < 2 {
            state.dials.insert(Dial::MotionSync, sensor[5].into());
        }
    }
    Some(state)
}

/// The packet that makes the change, from what the mouse says now.
pub fn tell(model: &Model, change: &Change, table: &[u8], sensor: &[u8]) -> Option<Packet> {
    let now = state(model, table, sensor, None)?;
    // Only what the mouse says can be told to it.
    change.before(&now)?;
    let mut table = *checked(table)?;
    let on = levels(&table);
    let back = |what: What, told: &[u8]| {
        let mut bytes = vec![SAVED, 0];
        bytes.extend_from_slice(&told[1..]);
        packet(what, &bytes)
    };
    match change {
        Change::Dial(Dial::Rate, rate) => {
            table[1] = RATES.iter().find(|(one, _)| one == rate)?.1;
        }
        Change::Dial(Dial::Stage, step) => {
            table[3] = *on.get(usize::from(*step).checked_sub(1)?)? as u8;
        }
        Change::Stages(stages) => {
            let fits = |&[x, y]: &[u16; 2]| x == y && is_dpi(x);
            if stages.len() != on.len() || !stages.iter().all(fits) {
                return None;
            }
            for (level, [dpi, _]) in on.iter().zip(stages) {
                let code = (dpi / DPI.2 - 1).to_le_bytes();
                table[4 + 5 * level..][..2].copy_from_slice(&code);
            }
        }
        Change::Colors(colors) => {
            if colors.len() != on.len() {
                return None;
            }
            for (level, color) in on.iter().zip(colors) {
                table[6 + 5 * level..][..3].copy_from_slice(color);
            }
        }
        Change::Dial(dial, value) => {
            let mut sensor = *sensor.first_chunk::<SENSOR>()?;
            match dial {
                Dial::LiftOff => sensor[4] = LIFT_OFF.iter().find(|(one, _)| one == value)?.1,
                Dial::AngleSnap if *value < 2 => sensor[1] = *value as u8,
                Dial::MotionSync if *value < 2 => sensor[5] = *value as u8,
                _ => return None,
            }
            return Some(back(SENSOR_WRITE, &sensor));
        }
    }
    Some(back(TABLE_WRITE, &table))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// Its table with 400, 800, 1600 and 3200 on, 6400 off.
    const HEARD: [u8; TABLE] = [
        2, 0x08, 0x0f, 2, 7, 0, 255, 0, 0, 15, 0, 0, 0, 255, 31, 0, 255, 255, 0, 63, 0, 0, 255, 0,
        127, 0, 255, 0, 255,
    ];
    const SENSE: [u8; SENSOR] = [2, 1, 0xf6, 1, 2, 1];

    fn after(packet: &Packet, table: &mut [u8; TABLE], sensor: &mut [u8; SENSOR]) {
        assert_eq!(packet[2..4], [SAVED, 0]);
        match (packet[0], packet[1]) {
            TABLE_WRITE => table[1..].copy_from_slice(&packet[4..3 + TABLE]),
            SENSOR_WRITE => sensor[1..].copy_from_slice(&packet[4..3 + SENSOR]),
            _ => panic!("{packet:x?}"),
        }
    }

    #[test]
    fn a_known_table_is_read() {
        let now = state(&MODELS[0], &HEARD, &SENSE, None).unwrap();
        assert_eq!(
            now.stages,
            [400, 800, 1600, 3200].map(|dpi| [dpi; 2]).to_vec()
        );
        assert_eq!((now.stage(), now.dials[&Dial::Rate]), (Some(2), 1000));
        assert_eq!(now.dials[&Dial::LiftOff], 20);
        assert_eq!(now.colors.unwrap()[1], [0, 0, 255]);
        let battery = battery(&[2, 0x2f, 0, 0x1c, 0, 0xe8, 0x0e, 1, 1, 10]).unwrap();
        assert_eq!((battery.percent, battery.charging), (47, false));
    }

    #[test]
    fn every_mouse_says_back_what_it_was_told() {
        for model in &MODELS {
            let now = state(model, &HEARD, &SENSE, None).unwrap();
            let mut wanted: Vec<Change> = Vec::new();
            for dial in now.dials.keys() {
                let values = match now.choices(*dial) {
                    _ if *dial == Dial::Stage => (1..=4).collect(),
                    [] => vec![0, 1],
                    all => all.to_vec(),
                };
                wanted.extend(values.into_iter().map(|value| Change::Dial(*dial, value)));
            }
            wanted.push(Change::Stages(vec![[50; 2]; 4]));
            wanted.push(Change::Stages(vec![[26_000; 2]; 4]));
            wanted.push(Change::Colors(vec![[1, 2, 3]; 4]));
            for change in wanted {
                let (mut table, mut sensor) = (HEARD, SENSE);
                let told = tell(model, &change, &table, &sensor).unwrap();
                after(&told, &mut table, &mut sensor);
                let then = state(model, &table, &sensor, None).unwrap();
                assert_eq!(change.before(&then), Some(change), "{}", model.name);
                // The level that is off stays as it was, and so does the angle.
                assert_eq!(table[24..], HEARD[24..]);
                assert_eq!(sensor[2..4], SENSE[2..4]);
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
            if let Some(packet) = tell(&MODELS[0], &change, &HEARD, &SENSE) {
                assert!(matches!((packet[0], packet[1]), TABLE_WRITE | SENSOR_WRITE));
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        for (model, change) in [
            (0, Change::Dial(Dial::Rate, 2000)),
            (0, Change::Dial(Dial::Stage, 5)),
            (0, Change::Dial(Dial::LiftOff, 7)),
            (0, Change::Dial(Dial::Debounce, 1)),
            (2, Change::Dial(Dial::MotionSync, 0)),
            (0, Change::Stages(vec![[825; 2]; 4])),
            (0, Change::Stages(vec![[800; 2]; 5])),
            (0, Change::Colors(vec![[0; 3]; 5])),
        ] {
            assert_eq!(
                tell(&MODELS[model], &change, &HEARD, &SENSE),
                None,
                "{change:?}"
            );
        }
    }

    #[test]
    fn answers_are_checked() {
        let mut heard = [0; 64];
        (heard[0], heard[1]) = (0x33, 2);
        assert!(answer(TABLE_READ, &heard).is_some());
        assert_eq!(answer(SENSOR_READ, &heard), None);
        assert_eq!(answer(TABLE_READ, &heard[..20]), None);
        assert_eq!(state(&MODELS[0], &heard[1..], &SENSE, None), None);
        assert_eq!(state(&MODELS[0], &HEARD[..10], &SENSE, None), None);
        assert!(is_there(&[1, 1]) && !is_there(&[1, 0]) && !is_there(&[]));
    }

    #[test]
    fn no_product_twice() {
        for (at, model) in MODELS.iter().enumerate() {
            assert_eq!(find(VENDOR, model.product), Some(&MODELS[at]));
        }
    }
}
