//! Xiaomi's Mi Gaming Mouse on its cable. Nobody has tried one with this app
//! yet.
//!
//! Left out on purpose: the same mouse without its cable, whose settings are
//! not known to work.

use crate::mouse::{Battery, Change, Dial, State};

/// A packet, the number of the report first.
pub type Packet = [u8; 32];
pub const VENDOR: u16 = 0x2717;
pub const PRODUCT: u16 = 0x5009;
pub const USAGE: (u16, u16) = (0xff00, 2);
pub const NAME: &str = "Xiaomi Mi Gaming Mouse";
const HEADER: u8 = 0x4d;

pub const BATTERY_READ: u8 = 0x90;
pub const DPI_READ: u8 = 0xc2;
pub const RATE_READ: u8 = 0xc4;
const DPI_WRITE: u8 = 0xc1;
const RATE_WRITE: u8 = 0xc3;

const LEVELS: usize = 5;
const DPI: (u16, u16, u16) = (50, 7_200, 50);
/// Each rate and the byte that says it.
const RATES: [(u16, u8); 4] = [(125, 8), (250, 4), (500, 2), (1000, 1)];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("Xiaomi", "Mi Gaming Mouse"))
}

fn packet(bytes: &[u8]) -> Packet {
    let mut packet = [0; 32];
    packet[0] = HEADER;
    for (to, byte) in packet[1..].iter_mut().zip(bytes) {
        *to = *byte;
    }
    packet
}

pub fn ask(what: u8) -> Packet {
    packet(&[what])
}

/// The whole answer to `ask(what)`.
pub fn answer(what: u8, heard: &[u8]) -> Option<Vec<u8>> {
    let ours = heard.len() == 32 && heard[..2] == [HEADER, what];
    ours.then(|| heard.to_vec())
}

pub fn battery(heard: &[u8]) -> Option<Battery> {
    let percent = *heard.get(3)?;
    (percent <= 100).then_some(Battery {
        percent,
        charging: true,
    })
}

/// The five levels and the one in use, from 0.
fn levels(heard: &[u8]) -> Option<([u8; LEVELS], u8)> {
    let levels: [u8; LEVELS] = *heard.get(3..)?.first_chunk()?;
    let active = *heard.get(8)?;
    let top = (DPI.1 / DPI.2) as u8;
    let fine = usize::from(active) < LEVELS && levels.iter().all(|one| (1..=top).contains(one));
    fine.then_some((levels, active))
}

/// `None` when the answers make no sense.
pub fn state(dpi: &[u8], rate: &[u8], battery: Option<Battery>) -> Option<State> {
    let (levels, active) = levels(dpi)?;
    let mut state = State {
        name: NAME.into(),
        on_cable: true,
        battery,
        stages: levels.map(|one| [u16::from(one) * DPI.2; 2]).to_vec(),
        dials: [(Dial::Stage, u16::from(active) + 1)].into(),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        most_stages: LEVELS,
        same_stages: true,
        ..Default::default()
    };
    let byte = rate.get(3)?;
    if let Some((hz, _)) = RATES.iter().find(|(_, one)| one == byte) {
        state.dials.insert(Dial::Rate, *hz);
        let all = RATES.iter().map(|(hz, _)| *hz).collect();
        state.choices.insert(Dial::Rate, all);
    }
    Some(state)
}

fn write_levels(levels: [u8; LEVELS], active: u8) -> Packet {
    let [a, b, c, d, e] = levels;
    // The last two are what the maker's program always sends.
    packet(&[DPI_WRITE, a, b, c, d, e, active, 0, 5])
}

/// The packet that makes the change, from the DPI the mouse has now.
pub fn tell(change: &Change, dpi: &[u8]) -> Option<Packet> {
    let (mut levels, mut active) = levels(dpi)?;
    match change {
        Change::Dial(Dial::Rate, hz) => {
            let byte = RATES.iter().find(|(one, _)| one == hz)?.1;
            return Some(packet(&[RATE_WRITE, byte]));
        }
        Change::Dial(Dial::Stage, step) if (1..=LEVELS as u16).contains(step) => {
            active = (*step - 1) as u8;
        }
        Change::Stages(stages) => {
            let fits = |&[x, y]: &[u16; 2]| {
                x == y && (DPI.0..=DPI.1).contains(&x) && x.is_multiple_of(DPI.2)
            };
            if stages.len() != LEVELS || !stages.iter().all(fits) {
                return None;
            }
            for (level, [dpi, _]) in levels.iter_mut().zip(stages) {
                *level = (dpi / DPI.2) as u8;
            }
        }
        _ => return None,
    }
    Some(write_levels(levels, active))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// The answers for 100, 800, 1600, 2400 and 4800, on the
    /// second.
    fn heard() -> (Vec<u8>, Vec<u8>) {
        let dpi = packet(&[DPI_READ, 0, 2, 16, 32, 48, 96, 1]);
        (dpi.to_vec(), packet(&[RATE_READ, 0, 1]).to_vec())
    }

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        let (dpi, rate) = heard();
        let now = state(&dpi, &rate, None).unwrap();
        assert_eq!(now.stages[..3], [[100; 2], [800; 2], [1600; 2]]);
        let mut wanted: Vec<Change> = RATES.map(|(hz, _)| Change::Dial(Dial::Rate, hz)).to_vec();
        wanted.extend((1..=5).map(|step| Change::Dial(Dial::Stage, step)));
        wanted.push(Change::Stages(vec![[50; 2]; 5]));
        wanted.push(Change::Stages(vec![[7200; 2]; 5]));
        for change in wanted {
            let told = tell(&change, &dpi).unwrap();
            let (mut dpi, mut rate) = heard();
            match told[1] {
                DPI_WRITE => dpi[3..9].copy_from_slice(&told[2..8]),
                RATE_WRITE => rate[3] = told[2],
                _ => panic!("{told:x?}"),
            }
            let then = state(&dpi, &rate, None).unwrap();
            assert_eq!(change.before(&then), Some(change));
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let dpi = heard().0;
        let values = (0..=700).chain([1000, 2000, 4000, 8000, NEVER]);
        for change in values.flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value))) {
            if let Some(told) = tell(&change, &dpi) {
                assert_eq!(told[0], HEADER);
                assert!(matches!(told[1], DPI_WRITE | RATE_WRITE));
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        let dpi = heard().0;
        for change in [
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Stage, 6),
            Change::Dial(Dial::Debounce, 1),
            Change::Stages(vec![[7250; 2]; 5]),
            Change::Stages(vec![[825; 2]; 5]),
            Change::Stages(vec![[800; 2]; 4]),
        ] {
            assert_eq!(tell(&change, &dpi), None, "{change:?}");
        }
    }

    #[test]
    fn answers_are_checked() {
        let (dpi, rate) = heard();
        assert!(answer(DPI_READ, &dpi).is_some());
        assert_eq!(answer(RATE_READ, &dpi), None);
        assert_eq!(answer(DPI_READ, &dpi[..10]), None);
        assert_eq!(state(&dpi[..6], &rate, None), None);
        assert_eq!(state(&[0; 32], &rate, None), None);
        assert_eq!(state(&dpi, &[], None), None);
        assert_eq!(
            battery(&[HEADER, BATTERY_READ, 0x90, 87]).unwrap().percent,
            87
        );
        assert_eq!(battery(&[HEADER]), None);
    }
}
