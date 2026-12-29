//! HUAWEI's Wireless Mouse GT on its cable. Nobody has tried one with this app
//! yet.
//!
//! This mouse has commands that put it back as it was new: no packet here is
//! one of them. Left out on purpose: Bluetooth, and a model whose
//! writes are not known.

use crate::mouse::{Battery, Change, Dial, State};

/// A packet, the number of the report first: the mouse has none, so 0.
pub type Packet = [u8; 65];
pub const VENDOR: u16 = 0x12d1;
pub const PRODUCT: u16 = 0x10a8;
pub const USAGE: (u16, u16) = (0xff00, 1);
pub const NAME: &str = "HUAWEI Wireless Mouse GT";

const READ: u8 = 0xc0;
const WRITE: u8 = 0x40;
const INFO: u8 = 0x00;
const RATE: u8 = 0x04;
const DPI_TABLE: u8 = 0x06;
const BATTERY: u8 = 0x0a;
/// Saves what was told; without it the mouse forgets it.
const STORE: u8 = 0x60;

const LEVELS: usize = 5;
const DPI: (u16, u16, u16) = (100, 16_000, 100);
/// Each rate at the place of its number.
const RATES: [u16; 4] = [1000, 500, 250, 125];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("HUAWEI", "Wireless Mouse GT"))
}

fn packet(direction: u8, command: u8, payload: &[u8]) -> Packet {
    let mut packet = [0; 65];
    packet[1..4].copy_from_slice(&[direction, command, payload.len() as u8]);
    for (to, byte) in packet[5..].iter_mut().zip(payload) {
        *to = *byte;
    }
    packet
}

pub fn ask_info() -> Packet {
    packet(READ, INFO, &[0x27, 0x34, 0x42, 0x51])
}

pub fn ask_battery() -> Packet {
    packet(READ, BATTERY, &[])
}

/// What `heard` says of `asked`: `Err` when the mouse refuses, `None` for
/// another report.
pub fn answer(asked: &Packet, heard: &[u8]) -> Option<Result<Vec<u8>, ()>> {
    if heard.len() != 65 || heard[..3] != asked[..3] {
        return None;
    }
    let refused = if asked[1] == READ {
        heard[3..7] == [3, 0, 0xec, 0xfa]
    } else {
        heard[5..7] != [0xec, 0xac]
    };
    Some(if refused { Err(()) } else { Ok(heard.to_vec()) })
}

pub fn battery(heard: &[u8]) -> Option<Battery> {
    let percent = *heard.get(11)?;
    (percent <= 100).then_some(Battery {
        percent,
        charging: true,
    })
}

/// `None` when the answer makes no sense.
pub fn state(info: &[u8], battery: Option<Battery>) -> Option<State> {
    let active = usize::from(*info.get(14)?);
    let levels: [u8; LEVELS] = *info.get(15..)?.first_chunk()?;
    let top = (DPI.1 / DPI.2) as u8;
    if active >= LEVELS || !levels.iter().all(|one| (1..=top).contains(one)) {
        return None;
    }
    let mut state = State {
        name: NAME.into(),
        on_cable: true,
        battery,
        stages: levels.map(|one| [u16::from(one) * DPI.2; 2]).to_vec(),
        dials: [(Dial::Stage, active as u16 + 1)].into(),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        most_stages: LEVELS,
        same_stages: true,
        ..Default::default()
    };
    if let Some(hz) = RATES.get(usize::from(info[12])) {
        state.dials.insert(Dial::Rate, *hz);
        state.choices.insert(Dial::Rate, vec![125, 250, 500, 1000]);
    }
    Some(state)
}

fn store() -> Packet {
    let [low, high] = PRODUCT.to_le_bytes();
    // Only the settings, not the lights or the buttons.
    packet(WRITE, STORE, &[low, high, 1, 0, 0, 0, 0])
}

/// The packets that make the change, from what the mouse says now.
pub fn tell(change: &Change, now: &State) -> Option<[Packet; 2]> {
    // Only what the mouse says can be told to it.
    change.before(now)?;
    let told = match change {
        Change::Dial(Dial::Rate, hz) => {
            let at = RATES.iter().position(|one| one == hz)?;
            packet(WRITE, RATE, &[at as u8])
        }
        Change::Dial(Dial::Stage, step) if (1..=LEVELS as u16).contains(step) => {
            packet(WRITE, DPI_TABLE, &[(*step - 1) as u8, 0, 0, 0, 0, 0, 0])
        }
        Change::Stages(stages) => {
            let fits = |&[x, y]: &[u16; 2]| {
                x == y && (DPI.0..=DPI.1).contains(&x) && x.is_multiple_of(DPI.2)
            };
            if stages.len() != LEVELS || !stages.iter().all(fits) {
                return None;
            }
            let mut payload = vec![now.stage()? as u8, 1];
            payload.extend(stages.iter().map(|[dpi, _]| (dpi / DPI.2) as u8));
            packet(WRITE, DPI_TABLE, &payload)
        }
        _ => return None,
    };
    Some([told, store()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// As the mouse is when new: 400 to 7600 DPI, on the third, 1000 Hz.
    fn heard() -> Vec<u8> {
        let mut info = ask_info().to_vec();
        info[14] = 2;
        info[15..20].copy_from_slice(&[4, 8, 16, 32, 76]);
        info
    }

    fn after(mut info: Vec<u8>, packets: [Packet; 2]) -> Vec<u8> {
        let [told, stored] = packets;
        assert_eq!(stored[1..3], [WRITE, STORE]);
        assert_eq!(stored[5..12], [0xa8, 0x10, 1, 0, 0, 0, 0]);
        match told[2..7] {
            [RATE, 1, 0, at, _] => info[12] = at,
            [DPI_TABLE, 7, 0, active, whole] => {
                info[14] = active;
                if whole == 1 {
                    info[15..20].copy_from_slice(&told[7..12]);
                }
            }
            _ => panic!("{told:x?}"),
        }
        info
    }

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        let now = state(&heard(), None).unwrap();
        assert_eq!((now.stage(), now.stages[4]), (Some(2), [7600; 2]));
        let mut wanted: Vec<Change> = RATES.map(|hz| Change::Dial(Dial::Rate, hz)).to_vec();
        wanted.extend((1..=5).map(|step| Change::Dial(Dial::Stage, step)));
        wanted.push(Change::Stages(vec![[100; 2]; 5]));
        wanted.push(Change::Stages(vec![[16_000; 2]; 5]));
        for change in wanted {
            let told = tell(&change, &now).unwrap();
            let then = state(&after(heard(), told), None).unwrap();
            assert_eq!(change.before(&then), Some(change));
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let now = state(&heard(), None).unwrap();
        let values = (0..=700).chain([1000, 2000, 4000, 8000, NEVER]);
        for change in values.flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value))) {
            for packet in tell(&change, &now).into_iter().flatten() {
                assert_eq!(packet[1], WRITE);
                assert!(matches!(packet[2], RATE | DPI_TABLE | STORE));
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        let now = state(&heard(), None).unwrap();
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 6),
            Change::Dial(Dial::Debounce, 1),
            Change::Stages(vec![[850; 2]; 5]),
            Change::Stages(vec![[800; 2]; 4]),
        ] {
            assert_eq!(tell(&change, &now), None, "{change:?}");
        }
    }

    #[test]
    fn answers_are_checked() {
        let asked = ask_info();
        assert_eq!(answer(&asked, &heard()), Some(Ok(heard())));
        assert_eq!(answer(&ask_battery(), &heard()), None);
        assert_eq!(answer(&asked, &heard()[..20]), None);
        let mut refused = heard();
        refused[3..7].copy_from_slice(&[3, 0, 0xec, 0xfa]);
        assert_eq!(answer(&asked, &refused), Some(Err(())));
        assert_eq!(state(&heard()[..16], None), None);
        assert_eq!(state(&asked, None), None);
        assert_eq!(battery(&asked[..5]), None);
    }
}
