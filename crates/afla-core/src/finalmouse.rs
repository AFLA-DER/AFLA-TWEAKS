//! Finalmouse's Ultralight X. Nobody has tried one with this app yet.
//!
//! It says each setting by itself, and only when all of them are asked for.

use crate::mouse::{Battery, Change, Dial, State};

pub const VENDOR: u16 = 0x361d;
pub const RECEIVER: u16 = 0x0100;
pub const CABLE: u16 = 0x0102;
pub const USAGE: (u16, u16) = (0xff00, 1);
pub const NAME: &str = "Finalmouse Ultralight X";

/// The numbers of the reports, to the mouse and from it.
const TO: u8 = 4;
const FROM: u8 = 5;

/// What is told, and what the mouse calls the same thing when it answers.
const SET_DPI: u8 = 16;
const SET_RATE: u8 = 17;
const MOTION: u8 = 18;
const LIFT_OFF: u8 = 21;
const EVERYTHING: u8 = 96;
const SAYS_DPI: u8 = 3;
const SAYS_RATE: u8 = 4;
const SAYS_CHARGING: u8 = 37;
const SAYS_BATTERY: u8 = 38;

const RATES: [u16; 5] = [500, 1000, 2000, 4000, 8000];
const LOWEST: u16 = 50;
const HIGHEST: u16 = 26_000;
const LIFT_OFFS: [u16; 2] = [10, 20];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("Finalmouse", "Ultralight X"))
}

fn packet(command: u8, data: &[u8], length: usize) -> Vec<u8> {
    let size = data.len() as u8;
    let mut packet = vec![TO, 2 + size, 0x80 | command, size];
    packet.extend(data);
    packet.resize(length, 0);
    packet
}

/// A setting the mouse can say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Said {
    Dpi,
    Rate,
    LiftOff,
    Motion,
    Charging,
    Battery,
}

impl Said {
    fn number(self) -> u8 {
        match self {
            Said::Dpi => SAYS_DPI,
            Said::Rate => SAYS_RATE,
            Said::LiftOff => LIFT_OFF,
            Said::Motion => MOTION,
            Said::Charging => SAYS_CHARGING,
            Said::Battery => SAYS_BATTERY,
        }
    }

    /// What makes the mouse say it, `length` bytes long.
    pub fn ask(self, length: usize) -> Vec<u8> {
        let command = match self {
            Said::LiftOff => LIFT_OFF,
            _ => EVERYTHING,
        };
        packet(command, &[], length)
    }

    /// Its number, if this is what the mouse is saying.
    pub fn heard(self, heard: &[u8]) -> Option<u16> {
        let [FROM, size, number, length, data @ ..] = heard else {
            return None;
        };
        let wide = matches!(self, Said::Dpi | Said::Rate);
        let ours = *number == self.number() && *length > u8::from(wide) && *size >= 2 + *length;
        match data {
            [low, high, ..] if ours && wide => Some(u16::from_le_bytes([*low, *high])),
            [only, ..] if ours && !wide => Some((*only).into()),
            _ => None,
        }
    }
}

pub fn battery(percent: Option<u16>, charging: Option<u16>) -> Option<Battery> {
    Some(Battery {
        percent: percent.filter(|one| *one <= 100)? as u8,
        charging: charging == Some(1),
    })
}

/// `None`: a DPI or a rate this mouse cannot have.
pub fn state(
    dpi: u16,
    rate: u16,
    lift_off: Option<u16>,
    motion: Option<u16>,
    battery: Option<Battery>,
    on_cable: bool,
) -> Option<State> {
    let fine = (LOWEST..=HIGHEST).contains(&dpi) && RATES.contains(&rate);
    let mut state = State {
        name: NAME.into(),
        on_cable,
        battery,
        dials: [(Dial::Rate, rate), (Dial::Stage, 1)].into(),
        choices: [
            (Dial::Rate, RATES.to_vec()),
            (Dial::LiftOff, LIFT_OFFS.to_vec()),
        ]
        .into(),
        stages: vec![[dpi; 2]],
        dpi: (LOWEST, HIGHEST),
        dpi_step: LOWEST,
        most_stages: 1,
        same_stages: true,
        ..Default::default()
    };
    if let Some(height) = lift_off.filter(|one| (1..=2).contains(one)) {
        state.dials.insert(Dial::LiftOff, height * 10);
    }
    if let Some(on) = motion.filter(|one| *one <= 1) {
        state.dials.insert(Dial::MotionSync, on);
    }
    fine.then_some(state)
}

/// `length` bytes that make the change.
pub fn tell(change: &Change, length: usize) -> Option<Vec<u8>> {
    let (command, data) = match change {
        Change::Stages(wanted) => {
            let [[x, y]] = wanted[..] else {
                return None;
            };
            let fits = (LOWEST..=HIGHEST).contains(&x) && x.is_multiple_of(LOWEST);
            (x == y && fits).then(|| (SET_DPI, x.to_le_bytes().to_vec()))?
        }
        Change::Dial(Dial::Rate, hz) if RATES.contains(hz) => (SET_RATE, hz.to_le_bytes().to_vec()),
        Change::Dial(Dial::LiftOff, height) if LIFT_OFFS.contains(height) => {
            (LIFT_OFF, vec![(height / 10) as u8])
        }
        Change::Dial(Dial::MotionSync, on @ 0..=1) => (MOTION, vec![*on as u8]),
        _ => return None,
    };
    Some(packet(command, &data, length))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mouse says the thing it was just told.
    fn says(said: Said, told: &[u8]) -> Vec<u8> {
        let mut heard = told.to_vec();
        heard[0] = FROM;
        heard[2] = said.number();
        heard
    }

    #[test]
    fn it_says_back_what_it_was_told() {
        let mut wanted = vec![
            (Said::Dpi, Change::Stages(vec![[50; 2]])),
            (Said::Dpi, Change::Stages(vec![[26_000; 2]])),
        ];
        wanted.extend(RATES.map(|hz| (Said::Rate, Change::Dial(Dial::Rate, hz))));
        wanted.extend(LIFT_OFFS.map(|one| (Said::LiftOff, Change::Dial(Dial::LiftOff, one))));
        wanted.extend([0, 1].map(|on| (Said::Motion, Change::Dial(Dial::MotionSync, on))));
        for (said, change) in wanted {
            let told = tell(&change, 64).unwrap();
            assert_eq!((told[0], told.len()), (TO, 64));
            // Only these four: some of the others restart the mouse.
            assert!([16, 17, 18, 21].contains(&(told[2] & 0x7f)));
            let heard = said.heard(&says(said, &told)).unwrap();
            let or = |one, other| if said == one { heard } else { other };
            let state = state(
                or(Said::Dpi, 800),
                or(Said::Rate, 1000),
                Some(or(Said::LiftOff, 1)),
                Some(or(Said::Motion, 1)),
                None,
                true,
            );
            assert_eq!(change.before(&state.unwrap()), Some(change));
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        for change in [
            Change::Dial(Dial::Rate, 125),
            Change::Dial(Dial::LiftOff, 7),
            Change::Dial(Dial::Stage, 1),
            Change::Stages(vec![[800; 2]; 2]),
            Change::Stages(vec![[800, 400]]),
            Change::Stages(vec![[26_050; 2]]),
        ] {
            assert_eq!(tell(&change, 64), None, "{change:?}");
        }
        assert_eq!(state(0, 1000, None, None, None, true), None);
        assert_eq!(state(800, 0, None, None, None, true), None);
    }

    #[test]
    fn it_hears_only_what_it_waits_for() {
        let heard = [FROM, 4, SAYS_DPI, 2, 0x20, 0x03, 0, 0];
        assert_eq!(Said::Dpi.heard(&heard), Some(800));
        assert_eq!(Said::Rate.heard(&heard), None);
        assert_eq!(Said::Dpi.heard(&heard[..5]), None);
        assert_eq!(Said::Dpi.heard(&[FROM, 3, SAYS_DPI, 1, 0x20, 0x03]), None);
        assert_eq!(Said::Dpi.heard(&[TO, 4, SAYS_DPI, 2, 0x20, 0x03]), None);
        let charge = Said::Battery.heard(&[FROM, 5, SAYS_BATTERY, 3, 64, 0, 16]);
        assert_eq!(battery(charge, Some(1)).unwrap().percent, 64);
        assert_eq!(battery(Some(101), None), None);
    }
}
