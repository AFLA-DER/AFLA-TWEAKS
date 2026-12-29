//! 8BitDo's Retro R8 mouse on its receiver. Nobody has tried one with this app
//! yet.
//!
//! The receiver has other commands that erase or restart it: only the ones
//! here are ever sent. Left out on purpose: Bluetooth, and lift-off, which the
//! mouse gives as two levels without saying how high.

use crate::mouse::{Change, Dial, State};

/// A packet, the number of the report first: the mouse has none, so 0.
pub type Packet = [u8; 65];
pub const VENDOR: u16 = 0x2dc8;
pub const PRODUCT: u16 = 0x5206;
pub const USAGE: (u16, u16) = (0xff00, 1);
pub const NAME: &str = "8BitDo Retro R8";

const MOUSE: [u8; 2] = [1, 6];
const READ: u8 = 1;
const WRITE: u8 = 4;
const RATE: u8 = 0x0d;
const ACTIVE: u8 = 0x12;
const TABLE: u8 = 0x28;

const SLOTS: usize = 6;
const DPI: (u16, u16, u16) = (50, 26_000, 50);

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("8BitDo", "Retro R8"))
}

fn packet(bytes: &[u8]) -> Packet {
    let mut packet = [0; 65];
    for (to, byte) in packet[1..].iter_mut().zip(bytes) {
        *to = *byte;
    }
    packet
}

/// Asks the receiver whether the mouse is there.
pub fn ask_link() -> Packet {
    packet(&[6, 3, 0x0a, READ])
}

pub fn ask_rate() -> Packet {
    packet(&[MOUSE[0], MOUSE[1], RATE, READ])
}

pub fn ask_active() -> Packet {
    packet(&[MOUSE[0], MOUSE[1], ACTIVE, READ])
}

/// The DPI steps of one axis: 0 for X, 1 for Y.
pub fn ask_table(axis: u8) -> Packet {
    packet(&[MOUSE[0], MOUSE[1], TABLE, READ, axis])
}

/// What `heard` says after the answer to `asked`, `None` for another report.
pub fn answer(asked: &Packet, heard: &[u8]) -> Option<Vec<u8>> {
    if heard.len() != 65 {
        return None;
    }
    let first = if asked[1] == 6 { 0x26 } else { asked[1] };
    let ours = heard[1] == first && heard[2..4] == asked[2..4] && heard[4] & asked[4] != 0;
    ours.then(|| heard[5..].to_vec())
}

fn word(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*bytes.get(at..)?.first_chunk()?))
}

/// The steps of one axis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Table {
    axis: u8,
    /// A bit for each slot that is on.
    on: u8,
    dpi: [u16; SLOTS],
}

pub fn table(axis: u8, heard: &[u8]) -> Option<Table> {
    if *heard.first()? != axis {
        return None;
    }
    let mut dpi = [0; SLOTS];
    for (at, value) in dpi.iter_mut().enumerate() {
        *value = word(heard, 2 + at * 2)?;
    }
    Some(Table {
        axis,
        on: *heard.get(1)?,
        dpi,
    })
}

/// The rates the mouse offers and the one in use.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rates {
    count: u8,
    active: u8,
    slots: [u16; SLOTS],
}

pub fn rates(heard: &[u8]) -> Option<Rates> {
    let (count, active) = (*heard.first()?, *heard.get(1)?);
    let mut slots = [0; SLOTS];
    for (at, value) in slots.iter_mut().enumerate() {
        *value = word(heard, 4 + at * 2)?;
    }
    let used = slots.get(..usize::from(count))?;
    (active < count && !used.contains(&0)).then_some(Rates {
        count,
        active,
        slots,
    })
}

/// What the mouse keeps.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Memory {
    pub x: Table,
    pub y: Table,
    /// The slot in use, from 0.
    pub slot: u8,
    pub rates: Rates,
}

/// The slot in use, from what the mouse says about it.
pub fn slot(heard: &[u8]) -> Option<u8> {
    let at = *heard.get(1)?;
    (usize::from(*heard.first()?) == SLOTS && usize::from(at) < SLOTS).then_some(at)
}

/// The slots that are on, in order.
fn on(memory: &Memory) -> Vec<usize> {
    let table = &memory.x;
    (0..SLOTS)
        .filter(|at| table.on & (1 << at) != 0 && table.dpi[*at] > 0)
        .collect()
}

/// `None` when the answers make no sense.
pub fn state(memory: &Memory) -> Option<State> {
    let on = on(memory);
    let stages: Vec<[u16; 2]> = on
        .iter()
        .map(|&at| [memory.x.dpi[at], memory.y.dpi[at]])
        .collect();
    let in_range = |dpi: &u16| (DPI.0..=DPI.1).contains(dpi);
    if stages.is_empty() || !stages.iter().flatten().all(in_range) {
        return None;
    }
    let active = on.iter().position(|&at| at == usize::from(memory.slot))?;
    let rates = &memory.rates;
    let offered = rates.slots.get(..usize::from(rates.count))?;
    let hz = *offered.get(usize::from(rates.active))?;
    Some(State {
        name: NAME.into(),
        most_stages: stages.len(),
        stages,
        dials: [(Dial::Stage, active as u16 + 1), (Dial::Rate, hz)].into(),
        choices: [(Dial::Rate, offered.to_vec())].into(),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        same_stages: false,
        ..Default::default()
    })
}

fn write_table(table: &Table) -> Packet {
    let mut bytes = vec![
        MOUSE[0],
        MOUSE[1],
        TABLE,
        WRITE,
        table.axis,
        table.on & 0x3f,
    ];
    bytes.extend(table.dpi.iter().flat_map(|dpi| dpi.to_le_bytes()));
    packet(&bytes)
}

fn write_active(slot: usize, dpi: u16) -> Packet {
    let [low, high] = dpi.to_le_bytes();
    let bytes = [
        MOUSE[0],
        MOUSE[1],
        ACTIVE,
        WRITE,
        SLOTS as u8,
        slot as u8,
        low,
        high,
    ];
    packet(&bytes)
}

/// The packets that make the change, from what the mouse keeps now.
pub fn tell(change: &Change, memory: &Memory) -> Option<Vec<Packet>> {
    // Only what the mouse says can be told to it.
    let now = state(memory)?;
    change.before(&now)?;
    let on = on(memory);
    match change {
        Change::Dial(Dial::Rate, hz) => {
            let offered = now.choices.get(&Dial::Rate)?;
            let at = offered.iter().position(|one| one == hz)?;
            let rates = &memory.rates;
            let mut bytes = vec![MOUSE[0], MOUSE[1], RATE, WRITE, rates.count, at as u8];
            bytes.extend([0; 4]);
            bytes.extend(rates.slots.iter().flat_map(|hz| hz.to_le_bytes()));
            Some(vec![packet(&bytes)])
        }
        Change::Dial(Dial::Stage, step) => {
            let at = *on.get(usize::from(*step).checked_sub(1)?)?;
            Some(vec![write_active(at, memory.x.dpi[at])])
        }
        Change::Stages(stages) => {
            let fits = |dpi: &u16| (DPI.0..=DPI.1).contains(dpi) && dpi.is_multiple_of(DPI.2);
            if stages.len() != on.len() || !stages.iter().flatten().all(fits) {
                return None;
            }
            let (mut x, mut y) = (memory.x, memory.y);
            for (&at, &[wide, high]) in on.iter().zip(stages) {
                (x.dpi[at], y.dpi[at]) = (wide, high);
            }
            let used = usize::from(memory.slot);
            // The mouse keeps the DPI in use apart from the table.
            Some(vec![
                write_table(&x),
                write_table(&y),
                write_active(used, x.dpi[used]),
            ])
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// A mouse with six steps, on the second, 500 Hz.
    fn memory() -> Memory {
        let steps = [800_u16, 1200, 1600, 2400, 3200, 6400];
        let one = |axis: u8| {
            let mut heard = vec![axis, 0x3f];
            heard.extend(steps.iter().flat_map(|dpi| dpi.to_le_bytes()));
            table(axis, &heard).unwrap()
        };
        let mut heard = vec![5, 1, 0, 0];
        let offered = [250_u16, 500, 1000, 2000, 4000, 0];
        heard.extend(offered.iter().flat_map(|hz| hz.to_le_bytes()));
        Memory {
            x: one(0),
            y: one(1),
            slot: slot(&[6, 1, 0xb0, 4]).unwrap(),
            rates: rates(&heard).unwrap(),
        }
    }

    fn after(mut memory: Memory, told: &[Packet]) -> Memory {
        for packet in told {
            assert_eq!([packet[1], packet[2], packet[4]], [1, 6, WRITE]);
            let body = &packet[5..];
            match packet[3] {
                TABLE if body[0] == 0 => memory.x = table(0, body).unwrap(),
                TABLE => memory.y = table(1, body).unwrap(),
                ACTIVE => memory.slot = slot(body).unwrap(),
                RATE => {
                    let mut read = body[..4].to_vec();
                    read.extend(&body[6..18]);
                    memory.rates = rates(&read).unwrap();
                }
                other => panic!("{other:x}"),
            }
        }
        memory
    }

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        let before = memory();
        let now = state(&before).unwrap();
        assert_eq!((now.stage(), now.stages[1]), (Some(1), [1200; 2]));
        let mut wanted: Vec<Change> = [250, 500, 1000, 2000, 4000]
            .map(|hz| Change::Dial(Dial::Rate, hz))
            .to_vec();
        wanted.extend((1..=6).map(|step| Change::Dial(Dial::Stage, step)));
        wanted.push(Change::Stages(vec![[50, 100]; 6]));
        wanted.push(Change::Stages(vec![[26_000; 2]; 6]));
        for change in wanted {
            let told = tell(&change, &before).unwrap();
            let then = state(&after(before.clone(), &told)).unwrap();
            assert_eq!(change.before(&then), Some(change));
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let before = memory();
        let values = (0..=700).chain([1000, 2000, 4000, 8000, NEVER]);
        for change in values.flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value))) {
            for packet in tell(&change, &before).into_iter().flatten() {
                assert_eq!([packet[1], packet[2], packet[4]], [1, 6, WRITE]);
                assert!(matches!(packet[3], RATE | ACTIVE | TABLE));
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        let before = memory();
        for change in [
            Change::Dial(Dial::Rate, 125),
            Change::Dial(Dial::Stage, 0),
            Change::Dial(Dial::Stage, 7),
            Change::Dial(Dial::LiftOff, 1),
            Change::Stages(vec![[26_050; 2]; 6]),
            Change::Stages(vec![[825; 2]; 6]),
            Change::Stages(vec![[800; 2]; 5]),
        ] {
            assert_eq!(tell(&change, &before), None, "{change:?}");
        }
    }

    #[test]
    fn answers_are_checked() {
        let asked = ask_active();
        let mut heard = [0; 65];
        heard[1..9].copy_from_slice(&[1, 6, ACTIVE, 0x11, 6, 1, 0xb0, 4]);
        assert_eq!(answer(&asked, &heard).and_then(|body| slot(&body)), Some(1));
        assert_eq!(answer(&ask_rate(), &heard), None);
        assert_eq!(answer(&asked, &heard[..8]), None);
        // The receiver saying it passed the question on is not the answer.
        heard[1] = 0x21;
        assert_eq!(answer(&asked, &heard), None);
        assert_eq!(table(1, &[0; 14]), None);
        assert_eq!(table(0, &[0; 8]), None);
        assert_eq!(rates(&[0; 16]), None);
        assert_eq!(slot(&[]), None);
    }
}
