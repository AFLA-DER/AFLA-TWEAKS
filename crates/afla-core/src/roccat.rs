//! ROCCAT's Kone Pro Air. Nobody has tried one with this app yet.
//!
//! Left out on purpose: the lift-off, whose two values have no known
//! millimeters and which a calibration overrides.

use crate::mouse::{Battery, Change, Dial, State};

/// A packet, the number of the report first: the mouse has none, so 0.
pub type Packet = [u8; 65];
pub const VENDOR: u16 = 0x1e7d;
const NAME: &str = "ROCCAT Kone Pro Air";

const READ: u8 = 0x90;
const WRITE: u8 = 0x10;
const INFO: u8 = 0x00;
const BATTERY: u8 = 0x0a;
const TABLE: u8 = 0x11;
const BLOCK: u8 = 0x50;

/// The settings block and its offsets.
const SENSOR: usize = 20;
const RATE: usize = 1;
const SNAP: usize = 2;
const STAGE: usize = 3;
const STAGES: usize = 4;
/// Its meaning is unknown: ROCCAT's program clears the top bit as it writes.
const FLAGS: usize = 16;
const DEBOUNCE: usize = 19;

const LEVELS: usize = 5;
const DPI: (u16, u16, u16) = (50, 19_000, 50);
/// Each rate and the byte that says it.
const RATES: [(u16, u8); 4] = [(125, 3), (250, 2), (500, 1), (1000, 0)];
const DEBOUNCES: std::ops::RangeInclusive<u16> = 0..=10;

/// A way the mouse is connected.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    pub product: u16,
    pub page: u16,
    pub on_cable: bool,
}

const MODELS: [Model; 2] = [
    Model {
        product: 0x2c92,
        page: 0xff13,
        on_cable: true,
    },
    Model {
        product: 0x2c8e,
        page: 0xff00,
        on_cable: false,
    },
];
pub const USAGE: u16 = 1;

pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    (MODELS.iter()).find(|model| vendor == VENDOR && model.product == product)
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("ROCCAT", "Kone Pro Air"))
}

fn packet(bytes: &[u8]) -> Packet {
    let mut packet = [0; 65];
    for (to, byte) in packet[1..].iter_mut().zip(bytes) {
        *to = *byte;
    }
    packet
}

pub fn ask_info() -> Packet {
    packet(&[READ, INFO, 4, 0, 0x18, 0x25, 0x51, 0x32])
}

pub fn ask_table() -> Packet {
    packet(&[READ, TABLE])
}

pub fn ask_battery() -> Packet {
    packet(&[READ, BATTERY])
}

/// What an answer says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// The answer, without the number of the report.
    Yes(Vec<u8>),
    Asleep,
    No,
}

/// What `heard` says of `asked`; `None` for another report.
pub fn answer(asked: &Packet, heard: &[u8]) -> Option<Heard> {
    if heard.len() != 65 || heard[0] != 0 || heard[1..3] != asked[1..3] {
        return None;
    }
    let heard = &heard[1..];
    if heard[2..5] == [3, 0, 0xec] {
        return Some(match heard[5..7] {
            // Left over from the question that opens the talk.
            [0xfa, 0x03] => return None,
            [0xfa, 0x0d] => Heard::Asleep,
            [0xac, _] if asked[1] == WRITE => Heard::Yes(heard.to_vec()),
            _ => Heard::No,
        });
    }
    // The receiver answers this for a mouse that isn't there.
    if asked[1..3] == [READ, INFO] && heard[2..4] == [0x39, 0] {
        return Some(Heard::Asleep);
    }
    (asked[1] == READ).then(|| Heard::Yes(heard.to_vec()))
}

/// The settings block of the set in use, from the answer to `ask_info`.
fn block(info: &[u8]) -> Option<[u8; SENSOR]> {
    if info.get(2..4) != Some(&[0x26, 0]) {
        return None;
    }
    let mut block = [0; SENSOR];
    block.copy_from_slice(info.get(10..10 + SENSOR)?);
    block[DEBOUNCE] = *info.get(41)?;
    (1..=5).contains(&block[0]).then_some(block)
}

fn dpi_of(block: &[u8; SENSOR], level: usize) -> u16 {
    let at = STAGES + 2 * level;
    u16::from_le_bytes([block[at], block[at + 1]]).saturating_mul(DPI.2)
}

/// The levels that are on.
fn levels(block: &[u8; SENSOR]) -> Vec<usize> {
    (0..LEVELS).filter(|one| dpi_of(block, *one) > 0).collect()
}

pub fn battery(heard: &[u8]) -> Option<Battery> {
    let percent = *heard.get(10)?;
    let charging = *heard.get(6)? == 1;
    (percent <= 100 && heard[2] == 4).then_some(Battery { percent, charging })
}

/// `None` when the answer makes no sense.
pub fn state(model: &Model, info: &[u8], battery: Option<Battery>) -> Option<State> {
    let block = block(info)?;
    let on = levels(&block);
    if on.is_empty() {
        return None;
    }
    let mut state = State {
        name: NAME.into(),
        on_cable: model.on_cable,
        battery,
        profile: block[0],
        stages: on.iter().map(|level| [dpi_of(&block, *level); 2]).collect(),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        most_stages: on.len(),
        same_stages: true,
        ..Default::default()
    };
    if let Some(at) = on
        .iter()
        .position(|level| *level == usize::from(block[STAGE]))
    {
        state.dials.insert(Dial::Stage, at as u16 + 1);
    }
    if let Some((rate, _)) = RATES.iter().find(|(_, byte)| *byte == block[RATE]) {
        state.dials.insert(Dial::Rate, *rate);
        let all = RATES.iter().map(|(rate, _)| *rate).collect();
        state.choices.insert(Dial::Rate, all);
    }
    if block[SNAP] < 2 {
        state.dials.insert(Dial::AngleSnap, block[SNAP].into());
    }
    let debounce = u16::from(block[DEBOUNCE]);
    if DEBOUNCES.contains(&debounce) {
        state.dials.insert(Dial::Debounce, debounce);
        state
            .choices
            .insert(Dial::Debounce, DEBOUNCES.collect::<Vec<_>>());
    }
    Some(state)
}

/// The packets that make the change: the entry of the set as it is, then its
/// whole block with only that changed.
pub fn tell(change: &Change, info: &[u8], table: &[u8]) -> Option<[Packet; 2]> {
    let mut block = block(info)?;
    let on = levels(&block);
    match change {
        Change::Dial(Dial::Rate, rate) => {
            block[RATE] = RATES.iter().find(|(one, _)| one == rate)?.1;
        }
        Change::Dial(Dial::Stage, step) => {
            block[STAGE] = *on.get(usize::from(*step).checked_sub(1)?)? as u8;
        }
        Change::Dial(Dial::AngleSnap, on @ (0 | 1)) if block[SNAP] < 2 => block[SNAP] = *on as u8,
        Change::Dial(Dial::Debounce, ms) if DEBOUNCES.contains(ms) => block[DEBOUNCE] = *ms as u8,
        Change::Stages(stages) => {
            let fits = |&[x, y]: &[u16; 2]| {
                x == y && (DPI.0..=DPI.1).contains(&x) && x.is_multiple_of(DPI.2)
            };
            if stages.len() != on.len() || !stages.iter().all(fits) {
                return None;
            }
            for (level, [dpi, _]) in on.iter().zip(stages) {
                block[STAGES + 2 * level..][..2].copy_from_slice(&(dpi / DPI.2).to_le_bytes());
            }
        }
        _ => return None,
    }
    block[FLAGS] &= 0x7f;

    // Five entries of five bytes; the first byte says whether it is in use.
    if table.get(2..4) != Some(&[25, 0]) {
        return None;
    }
    let profile = block[0];
    let entry = table
        .get(4 + 5 * usize::from(profile - 1)..)?
        .first_chunk::<5>()?;
    if entry[0] == 0 {
        return None;
    }
    let mut head = vec![WRITE, TABLE, 6, 0, profile];
    head.extend_from_slice(entry);
    let mut settings = vec![WRITE, BLOCK, SENSOR as u8, 0];
    settings.extend_from_slice(&block);
    Some([packet(&head), packet(&settings)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// Set 2, 1000 Hz, on the second of 400, 800 and 1600 DPI.
    fn memory() -> (Vec<u8>, Vec<u8>) {
        let mut info = vec![0; 64];
        info[..4].copy_from_slice(&[READ, INFO, 0x26, 0]);
        let block = [
            2, 0, 0, 1, 8, 0, 16, 0, 32, 0, 0, 0, 0, 0, 6, 0, 0x80, 5, 9, 0,
        ];
        info[10..29].copy_from_slice(&block[..19]);
        info[41] = 4;
        let mut table = vec![0; 64];
        table[..4].copy_from_slice(&[READ, TABLE, 25, 0]);
        table[9..14].copy_from_slice(&[1, 7, 8, 9, 10]);
        (info, table)
    }

    fn after(mut info: Vec<u8>, table: &[u8], packets: [Packet; 2]) -> Vec<u8> {
        let [head, settings] = packets;
        assert_eq!(head[1..6], [WRITE, TABLE, 6, 0, 2]);
        assert_eq!(head[6..11], table[9..14]);
        assert_eq!(settings[1..5], [WRITE, BLOCK, 20, 0]);
        info[10..29].copy_from_slice(&settings[5..24]);
        info[41] = settings[24];
        info
    }

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        let (info, table) = memory();
        for model in &MODELS {
            let now = state(model, &info, None).unwrap();
            assert_eq!(
                (now.profile, now.stage(), now.stages.len()),
                (2, Some(1), 3)
            );
            let mut wanted: Vec<Change> = Vec::new();
            for dial in now.dials.keys() {
                let values = match now.choices(*dial) {
                    _ if *dial == Dial::Stage => (1..=3).collect(),
                    [] => vec![0, 1],
                    all => all.to_vec(),
                };
                wanted.extend(values.into_iter().map(|value| Change::Dial(*dial, value)));
            }
            wanted.push(Change::Stages(vec![[50; 2]; 3]));
            wanted.push(Change::Stages(vec![[19_000; 2]; 3]));
            for change in wanted {
                let told = tell(&change, &info, &table).unwrap();
                let then = state(model, &after(info.clone(), &table, told), None).unwrap();
                assert_eq!(change.before(&then), Some(change));
            }
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let (info, table) = memory();
        let values = (0..=700).chain([1000, 2000, 4000, 8000, NEVER]);
        for change in values.flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value))) {
            for packet in tell(&change, &info, &table).into_iter().flatten() {
                assert!(
                    matches!(packet[1..3], [WRITE, TABLE | BLOCK]),
                    "{packet:x?}"
                );
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        let (info, table) = memory();
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 4),
            Change::Dial(Dial::Debounce, 11),
            Change::Dial(Dial::LiftOff, 10),
            Change::Stages(vec![[800; 2]; 4]),
            Change::Stages(vec![[825; 2]; 3]),
        ] {
            assert_eq!(tell(&change, &info, &table), None, "{change:?}");
        }
        // A set that isn't in use takes nothing.
        let empty = [&table[..9], &[0; 55]].concat();
        assert_eq!(tell(&Change::Dial(Dial::Rate, 500), &info, &empty), None);
    }

    #[test]
    fn answers_are_checked() {
        let heard = |bytes: &[u8]| packet(bytes).to_vec();
        let asked = ask_info();
        let asleep = heard(&[READ, INFO, 0x39, 0]);
        assert_eq!(answer(&asked, &asleep), Some(Heard::Asleep));
        assert_eq!(
            answer(&asked, &heard(&[READ, INFO, 3, 0, 0xec, 0xfa, 3])),
            None
        );
        assert_eq!(answer(&asked, &heard(&[READ, TABLE])), None);
        assert_eq!(answer(&asked, &asked[..30]), None);
        let write = packet(&[WRITE, BLOCK, 20]);
        let yes = heard(&[WRITE, BLOCK, 3, 0, 0xec, 0xac]);
        assert!(matches!(answer(&write, &yes), Some(Heard::Yes(_))));
        let no = heard(&[WRITE, BLOCK, 3, 0, 0xec, 0xfa, 1]);
        assert_eq!(answer(&write, &no), Some(Heard::No));
        assert_eq!(state(&MODELS[0], &[0; 64], None), None);
        assert_eq!(state(&MODELS[0], &memory().0[..20], None), None);
        assert_eq!(battery(&[0; 5]), None);
    }
}
