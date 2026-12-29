//! Microsoft's Pro IntelliMouse. Nobody has tried one with this app yet.
//!
//! Left out on purpose: the Classic IntelliMouse, whose answers Windows does
//! not give to other programs, and the color of the tail light, which is not
//! one of DPI steps.

use crate::mouse::{Change, Dial, State};

pub const VENDOR: u16 = 0x045e;
pub const PRODUCT: u16 = 0x082a;
pub const USAGE: (u16, u16) = (0xff07, 0x0212);
pub const NAME: &str = "Microsoft Pro IntelliMouse";
/// The length of its reports, their number included.
pub const LENGTH: usize = 73;
pub const ANSWER: u8 = 0x27;
const ASK: u8 = 0x24;

/// What to ask about.
pub const DPI_READ: u8 = 0x97;
pub const RATE_READ: u8 = 0x84;
pub const LIFT_READ: u8 = 0xb6;
const DPI_WRITE: u8 = 0x96;
const RATE_WRITE: u8 = 0x83;
const LIFT_WRITE: u8 = 0xb8;

const DPI: (u16, u16, u16) = (200, 16_000, 50);
/// Each rate and the byte that says it.
const RATES: [(u16, u8); 3] = [(125, 2), (500, 1), (1000, 0)];
/// Lift-off in tenths of a millimeter and its byte.
const LIFT_OFF: [(u16, u8); 2] = [(20, 0), (30, 1)];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("Microsoft", "Pro IntelliMouse"))
}

fn report(bytes: &[u8]) -> [u8; LENGTH] {
    let mut report = [0; LENGTH];
    report[0] = ASK;
    for (to, byte) in report[1..].iter_mut().zip(bytes) {
        *to = *byte;
    }
    report
}

pub fn ask(what: u8) -> [u8; LENGTH] {
    report(&[what, 1])
}

/// The value in the answer to `ask(what)`.
pub fn answer(what: u8, heard: &[u8]) -> Option<[u8; 2]> {
    let [ANSWER, said, _, _, low, high] = *heard.first_chunk()? else {
        return None;
    };
    (said == what).then_some([low, high])
}

fn is_dpi(dpi: u16) -> bool {
    (DPI.0..=DPI.1).contains(&dpi) && dpi.is_multiple_of(DPI.2)
}

/// `None` when the DPI makes no sense. The other two are left out when the
/// mouse says something else, as a calibrated lift-off.
pub fn state(dpi: [u8; 2], rate: u8, lift_off: u8) -> Option<State> {
    let dpi = u16::from_le_bytes(dpi);
    if !is_dpi(dpi) {
        return None;
    }
    let mut state = State {
        name: NAME.into(),
        on_cable: true,
        stages: vec![[dpi; 2]],
        dials: [(Dial::Stage, 1)].into(),
        dpi: (DPI.0, DPI.1),
        dpi_step: DPI.2,
        most_stages: 1,
        same_stages: true,
        ..Default::default()
    };
    if let Some((hz, _)) = RATES.iter().find(|(_, byte)| *byte == rate) {
        state.dials.insert(Dial::Rate, *hz);
        let all = RATES.iter().map(|(hz, _)| *hz).collect();
        state.choices.insert(Dial::Rate, all);
    }
    if let Some((tenths, _)) = LIFT_OFF.iter().find(|(_, byte)| *byte == lift_off) {
        state.dials.insert(Dial::LiftOff, *tenths);
        let all = LIFT_OFF.iter().map(|(tenths, _)| *tenths).collect();
        state.choices.insert(Dial::LiftOff, all);
    }
    Some(state)
}

/// The report that makes the change.
pub fn tell(change: &Change, now: &State) -> Option<[u8; LENGTH]> {
    // Only what the mouse says can be told to it.
    change.before(now)?;
    match change {
        Change::Stages(stages) => {
            let [[x, y]] = stages[..] else {
                return None;
            };
            let [low, high] = x.to_le_bytes();
            (x == y && is_dpi(x)).then(|| report(&[DPI_WRITE, 2, low, high]))
        }
        Change::Dial(Dial::Rate, hz) => {
            let byte = RATES.iter().find(|(one, _)| one == hz)?.1;
            Some(report(&[RATE_WRITE, 1, byte]))
        }
        Change::Dial(Dial::LiftOff, tenths) => {
            let byte = LIFT_OFF.iter().find(|(one, _)| one == tenths)?.1;
            Some(report(&[LIFT_WRITE, 1, byte]))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    /// DPI, rate byte, lift-off byte.
    type Memory = ([u8; 2], u8, u8);
    const HEARD: Memory = ([0x40, 0x06], 0, 1);

    fn now((dpi, rate, lift_off): Memory) -> State {
        state(dpi, rate, lift_off).unwrap()
    }

    #[test]
    fn the_mouse_says_back_what_it_was_told() {
        let before = now(HEARD);
        assert_eq!(before.stages, vec![[1600; 2]]);
        let mut wanted: Vec<Change> = RATES.map(|(hz, _)| Change::Dial(Dial::Rate, hz)).to_vec();
        wanted.extend(LIFT_OFF.map(|(mm, _)| Change::Dial(Dial::LiftOff, mm)));
        wanted.extend([200, 850, 16_000].map(|dpi| Change::Stages(vec![[dpi; 2]])));
        for change in wanted {
            let told = tell(&change, &before).unwrap();
            let mut memory = HEARD;
            match told[..5] {
                [ASK, DPI_WRITE, 2, low, high] => memory.0 = [low, high],
                [ASK, RATE_WRITE, 1, byte, _] => memory.1 = byte,
                [ASK, LIFT_WRITE, 1, byte, _] => memory.2 = byte,
                _ => panic!("{told:x?}"),
            }
            assert_eq!(change.before(&now(memory)), Some(change));
        }
    }

    #[test]
    fn no_packet_can_reset_the_mouse() {
        let before = now(HEARD);
        let values = (0..=700).chain([1000, 2000, 4000, 8000, NEVER]);
        for change in values.flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value))) {
            if let Some(told) = tell(&change, &before) {
                assert!(matches!(told[1], DPI_WRITE | RATE_WRITE | LIFT_WRITE));
            }
        }
    }

    #[test]
    fn a_value_the_mouse_does_not_have_makes_no_packet() {
        let before = now(HEARD);
        for change in [
            Change::Dial(Dial::Rate, 250),
            Change::Dial(Dial::LiftOff, 10),
            Change::Dial(Dial::Debounce, 1),
            Change::Stages(vec![[825; 2]]),
            Change::Stages(vec![[800; 2]; 2]),
        ] {
            assert_eq!(tell(&change, &before), None, "{change:?}");
        }
        // Calibrated: not offered, so not told either.
        let calibrated = state(HEARD.0, 0, 4).unwrap();
        assert_eq!(tell(&Change::Dial(Dial::LiftOff, 20), &calibrated), None);
        assert_eq!(state([0, 0], 0, 0), None);
    }

    #[test]
    fn answers_are_checked() {
        let heard = [ANSWER, DPI_READ, 0, 2, 0x40, 0x06];
        assert_eq!(answer(DPI_READ, &heard), Some([0x40, 0x06]));
        assert_eq!(answer(RATE_READ, &heard), None);
        assert_eq!(answer(DPI_READ, &heard[..4]), None);
    }
}
