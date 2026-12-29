//! Darmoshark's newer mice, on a cable or on their receiver. Nobody has tried
//! one with this app yet.
//!
//! Left out on purpose: the lift-off, whose millimeters are not known, and the
//! modes the maker names in its own way. They stay as they are.

use std::collections::BTreeMap;

use crate::mouse::{Battery, Change, Dial, State};

/// A report, after the number Windows wants first, which is always 0.
pub type Packet = [u8; 65];
pub const VENDOR: u16 = 0x1915;
pub const USAGE: (u16, u16) = (0xff0a, 1);
const RECEIVERS: [u16; 2] = [0x0801, 0x0805];
/// Each mouse's number, name and highest DPI.
const MODELS: [(u16, &str, u16); 15] = [
    (0x0802, "M5 Air V2", 30_000),
    (0x0803, "M9", 30_000),
    (0x0806, "M2 SE", 30_000),
    (0x0807, "M3 Ultra", 30_000),
    (0x0808, "M5 V2", 30_000),
    (0x0809, "M3 Micro V2", 30_000),
    (0x080a, "M6", 30_000),
    (0x0811, "M4", 30_000),
    (0x0812, "M6 Ultra", 40_000),
    (0x0814, "AIR28", 40_000),
    (0x0815, "M5 V2S", 40_000),
    (0x0816, "M9 Pro", 40_000),
    (0x0817, "M5 Air V2S", 40_000),
    (0x0818, "M3 Micro V2S", 40_000),
    (0x0819, "M2 Ultra", 40_000),
];

/// Every report adds up to this.
const WHOLE: u8 = 0xa1;
/// On the first byte: the receiver passes the report on to the mouse.
const PASS_ON: u8 = 0x40;
/// The first, the third and the fourth byte of each command.
type Command = [u8; 3];
const STATUS: Command = [0x01, 0x81, 0x01];
const READ_SENSOR: Command = [0x04, 0x81, 0x01];
const WRITE_SENSOR: Command = [0x04, 0xbc, 0x02];
const READ_SYSTEM: Command = [0x04, 0x83, 0x03];
const WRITE_SYSTEM: Command = [0x04, 0x90, 0x04];
const SAVE: Command = [0x0a, 0x81, 0x01];

/// Where each value is in a report, and where what is written ends.
mod place {
    pub const SNAP: usize = 5;
    pub const RIPPLE: usize = 6;
    pub const MOTION: usize = 7;
    pub const STAGE: usize = 14;
    pub const STAGES_ON: usize = 15;
    pub const DPI: usize = 16;
    pub const SENSOR_END: usize = 59;

    pub const SLEEP: usize = 5;
    pub const RATE: usize = 9;
    pub const DEBOUNCE: usize = 10;
    pub const SYSTEM_END: usize = 21;
}

const LEAST: u16 = 50;
const STEP: u16 = 50;
const STAGES: usize = 5;
const MOST_DEBOUNCE: u16 = 20;
/// In the order the mouse says how many of them it has.
const RATES: [(u16, u8); 6] = [
    (125, 0),
    (500, 2),
    (1000, 3),
    (2000, 4),
    (4000, 5),
    (8000, 6),
];
const MINUTES: [u16; 13] = [1, 3, 5, 10, 15, 20, 25, 30, 35, 40, 60, 120, 240];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.into_iter().map(|(_, name, _)| ("Darmoshark", name))
}

/// Whether this product, on USB, is one of these mice or a receiver of theirs.
pub fn known(product: u16) -> bool {
    !on_cable(product) || MODELS.iter().any(|(one, ..)| *one == product)
}

pub fn on_cable(product: u16) -> bool {
    !RECEIVERS.contains(&product)
}

fn rest(bytes: &[u8]) -> u8 {
    let left = |left: u8, byte: &u8| left.wrapping_sub(*byte);
    bytes.iter().fold(WHOLE, left)
}

fn packet([family, length, what]: Command, data: &[u8], pass_on: bool) -> Packet {
    let mut packet = [0; 65];
    packet[1] = if pass_on { family | PASS_ON } else { family };
    packet[3..5].copy_from_slice(&[length, what]);
    packet[5..5 + data.len()].copy_from_slice(data);
    packet[64] = rest(&packet[1..64]);
    packet
}

/// The whole answer to `sent`.
pub fn answer(sent: &Packet, heard: &[u8]) -> Option<Packet> {
    let heard: Packet = heard.try_into().ok()?;
    let ours = heard[1] & !PASS_ON == sent[1] & !PASS_ON && heard[4] == sent[4];
    (rest(&heard[1..64]) == heard[64] && (ours || asleep(sent, &heard))).then_some(heard)
}

/// How a receiver says that its mouse sleeps.
fn asleep(sent: &Packet, heard: &Packet) -> bool {
    sent[1] == STATUS[0] && [heard[1], heard[3], heard[4]] == [0x01, 0x87, 0x03]
}

/// Asked to the receiver, when there is one, and not to the mouse.
pub fn ask_status() -> Packet {
    packet(STATUS, &[], false)
}

/// What a mouse is and how it is connected.
#[derive(Debug, Clone, PartialEq)]
pub struct Mouse {
    name: &'static str,
    most: u16,
    on_cable: bool,
    /// How many of `RATES` it has.
    rates: usize,
    profile: u8,
}

/// Who answered `ask_status`: `Err(true)` when it sleeps, `Err(false)` when
/// it's not a known one.
pub fn who(product: u16, status: &Packet) -> Result<Mouse, bool> {
    let on_cable = on_cable(product);
    if asleep(&ask_status(), status) || (!on_cable && status[5] == 0) {
        return Err(true);
    }
    let two = |at| u16::from_le_bytes([status[at], status[at + 1]]);
    let number = if on_cable { product } else { two(9) };
    let model = MODELS.iter().find(|(one, ..)| *one == number);
    let (_, name, most) = model.filter(|_| two(7) == VENDOR).ok_or(false)?;
    Ok(Mouse {
        name,
        most: *most,
        on_cable,
        rates: usize::from(status[6]).min(RATES.len()),
        profile: status[13],
    })
}

impl Mouse {
    pub fn name(&self) -> String {
        format!("Darmoshark {}", self.name)
    }

    pub fn ask_battery(&self) -> Packet {
        packet(STATUS, &[], !self.on_cable)
    }

    /// The sensor's values, then the others.
    pub fn asks(&self) -> [Packet; 2] {
        [READ_SENSOR, READ_SYSTEM].map(|what| packet(what, &[], !self.on_cable))
    }

    /// Keeps what was written when the mouse is switched off.
    pub fn save(&self) -> Packet {
        packet(SAVE, &[], !self.on_cable)
    }

    fn stages(&self, sensor: &Packet) -> Option<Vec<[u16; 2]>> {
        let on = sensor[place::STAGES_ON];
        let count = on.count_ones() as usize;
        // Only the first ones can be on.
        if !(1..=STAGES).contains(&count) || u32::from(on) != (1 << count) - 1 {
            return None;
        }
        let (rows, _) = sensor[place::DPI..].as_chunks::<4>();
        let stages = rows[..count].iter();
        Some(
            stages
                .map(|[a, b, c, d]| [u16::from_le_bytes([*a, *b]), u16::from_le_bytes([*c, *d])])
                .collect(),
        )
    }

    fn rates(&self) -> &'static [(u16, u8)] {
        &RATES[..self.rates]
    }

    /// `None` when the answers make no sense.
    pub fn state(&self, [sensor, system]: &[Packet; 2]) -> Option<State> {
        let stages = self.stages(sensor)?;
        let mut dials = BTreeMap::new();
        let stage = sensor[place::STAGE];
        if usize::from(stage) < stages.len() {
            dials.insert(Dial::Stage, u16::from(stage) + 1);
        }
        for (dial, at) in SWITCHES {
            if sensor[at] <= 1 {
                dials.insert(dial, sensor[at].into());
            }
        }
        let mut choices = BTreeMap::new();
        let rate = system[place::RATE];
        if let Some((hz, _)) = self.rates().iter().find(|(_, code)| *code == rate) {
            dials.insert(Dial::Rate, *hz);
            let all = self.rates().iter().map(|(hz, _)| *hz).collect();
            choices.insert(Dial::Rate, all);
        }
        dials.insert(Dial::Debounce, system[place::DEBOUNCE].into());
        choices.insert(Dial::Debounce, (0..=MOST_DEBOUNCE).collect());
        let sleep = u16::from_le_bytes([system[place::SLEEP], system[place::SLEEP + 1]]);
        dials.insert(Dial::Sleep, sleep);
        choices.insert(Dial::Sleep, MINUTES.map(|one| one * 60).to_vec());
        Some(State {
            name: self.name(),
            on_cable: self.on_cable,
            profile: self.profile,
            dials,
            choices,
            dpi: (LEAST, self.most),
            dpi_step: STEP,
            most_stages: stages.len(),
            same_stages: true,
            stages,
            ..Default::default()
        })
    }

    /// The packet that makes the change: all the values of its kind as the
    /// mouse has them, but one.
    pub fn tell(&self, change: &Change, [sensor, system]: &[Packet; 2]) -> Option<Packet> {
        let (mut sensor, mut system) = (*sensor, *system);
        let stages = self.stages(&sensor)?;
        let mut of_system = false;
        match change {
            Change::Dial(Dial::Stage, step) => {
                let at = usize::from(*step).checked_sub(1)?;
                (at < stages.len()).then(|| sensor[place::STAGE] = at as u8)?;
            }
            Change::Dial(Dial::Rate, hz) => {
                let (_, code) = self.rates().iter().find(|(one, _)| one == hz)?;
                system[place::RATE] = *code;
                of_system = true;
            }
            Change::Dial(Dial::Debounce, wait @ 0..=MOST_DEBOUNCE) => {
                system[place::DEBOUNCE] = *wait as u8;
                of_system = true;
            }
            Change::Dial(Dial::Sleep, seconds)
                if MINUTES.iter().any(|one| one * 60 == *seconds) =>
            {
                system[place::SLEEP..][..2].copy_from_slice(&seconds.to_le_bytes());
                of_system = true;
            }
            Change::Dial(dial, on @ 0..=1) => {
                let (_, at) = SWITCHES.iter().find(|(one, _)| one == dial)?;
                sensor[*at] = *on as u8;
            }
            Change::Stages(wanted) if wanted.len() == stages.len() => {
                let fits =
                    |dpi: &u16| (LEAST..=self.most).contains(dpi) && dpi.is_multiple_of(STEP);
                for (at, (new, old)) in wanted.iter().zip(&stages).enumerate() {
                    if new != old && !new.iter().all(fits) {
                        return None;
                    }
                    let [[a, b], [c, d]] = new.map(u16::to_le_bytes);
                    sensor[place::DPI + 4 * at..][..4].copy_from_slice(&[a, b, c, d]);
                }
            }
            _ => return None,
        }
        Some(if of_system {
            packet(WRITE_SYSTEM, &system[5..place::SYSTEM_END], !self.on_cable)
        } else {
            packet(WRITE_SENSOR, &sensor[5..place::SENSOR_END], !self.on_cable)
        })
    }
}

const SWITCHES: [(Dial, usize); 3] = [
    (Dial::AngleSnap, place::SNAP),
    (Dial::Ripple, place::RIPPLE),
    (Dial::MotionSync, place::MOTION),
];

pub fn battery(status: &Packet) -> Option<Battery> {
    (status[12] <= 100).then_some(Battery {
        percent: status[12],
        charging: matches!(status[11], 1 | 2),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::NEVER;

    fn status(number: u16, rates: u8) -> Packet {
        let ([a, b], [c, d]) = (VENDOR.to_le_bytes(), number.to_le_bytes());
        packet(STATUS, &[1, rates, a, b, c, d, 0, 80, 1], false)
    }

    /// Three steps on, on the second; every byte the app leaves alone is 7.
    fn heard() -> [Packet; 2] {
        let mut sensor = [7; 54];
        sensor[..3].copy_from_slice(&[0, 1, 0]);
        sensor[9..11].copy_from_slice(&[1, 0b111]);
        for (row, dpi) in sensor[11..].chunks_mut(4).zip([400u16, 800, 1650, 0, 0]) {
            let [low, high] = dpi.to_le_bytes();
            row.copy_from_slice(&[low, high, low, high]);
        }
        let mut system = [7; 16];
        system[..2].copy_from_slice(&600u16.to_le_bytes());
        system[4..6].copy_from_slice(&[3, 2]);
        [
            packet(READ_SENSOR, &sensor, true),
            packet(READ_SYSTEM, &system, true),
        ]
    }

    #[test]
    fn every_model_says_back_what_it_was_told() {
        for (number, ..) in MODELS {
            for product in [number, RECEIVERS[0]] {
                let mouse = who(product, &status(number, 6)).unwrap();
                let now = mouse.state(&heard()).unwrap();
                let most = mouse.most;
                let mut wanted = vec![Change::Stages(vec![[50; 2], [most; 2], [1650, 1700]])];
                for dial in now.dials.keys() {
                    let own = now.choices.get(dial).cloned();
                    let few = if *dial == Dial::Stage {
                        vec![1, 2, 3]
                    } else {
                        vec![0, 1]
                    };
                    let values = own.unwrap_or(few);
                    wanted.extend(values.into_iter().map(|value| Change::Dial(*dial, value)));
                }
                for change in wanted {
                    let told = mouse.tell(&change, &heard()).unwrap();
                    assert_eq!(told[1], if product == number { 0x04 } else { 0x44 });
                    let mut then = heard();
                    let (block, end) = match told[4] {
                        0x02 => (&mut then[0], place::SENSOR_END),
                        0x04 => (&mut then[1], place::SYSTEM_END),
                        _ => panic!("{told:x?}"),
                    };
                    // Nothing else changes.
                    let other = (5..end).filter(|at| block[*at] != told[*at]).count();
                    assert!(matches!(change, Change::Stages(_)) || other <= 2);
                    block[5..end].copy_from_slice(&told[5..end]);
                    assert!(told[end..64].iter().all(|byte| *byte == 0));
                    let then = mouse.state(&then).unwrap();
                    assert_eq!(change.before(&then), Some(change));
                }
            }
        }
    }

    #[test]
    fn what_it_cannot_have_makes_no_packet() {
        let mouse = who(0x0808, &status(0x0808, 3)).unwrap();
        for change in [
            Change::Dial(Dial::Stage, 0),
            Change::Dial(Dial::Stage, 4),
            Change::Dial(Dial::Rate, 2000),
            Change::Dial(Dial::Rate, 250),
            Change::Dial(Dial::Debounce, 21),
            Change::Dial(Dial::Sleep, NEVER),
            Change::Dial(Dial::LiftOff, 1),
            Change::Dial(Dial::Performance, 1),
            Change::Stages(vec![[425; 2], [800; 2], [1650; 2]]),
            Change::Stages(vec![[400; 2], [30_050; 2], [1650; 2]]),
            Change::Stages(vec![[400; 2]; 5]),
        ] {
            assert_eq!(mouse.tell(&change, &heard()), None, "{change:?}");
        }
    }

    #[test]
    fn only_a_known_mouse_that_is_awake_is_met() {
        assert_eq!(who(0x0801, &status(0x0804, 6)), Err(false));
        assert_eq!(who(0x0801, &packet([1, 0x87, 3], &[1], false)), Err(true));
        assert_eq!(who(0x0801, &packet(STATUS, &[0], false)), Err(true));
        assert!(known(0x0805) && known(0x0819) && !known(0x0804));
        let battery = battery(&status(0x0808, 6)).unwrap();
        assert_eq!((battery.percent, battery.charging), (80, false));
    }

    #[test]
    fn an_answer_belongs_to_its_own_packet() {
        let mouse = who(0x0801, &status(0x0808, 6)).unwrap();
        let ([sensor, system], [one, other]) = (mouse.asks(), heard());
        assert_eq!(answer(&sensor, &one), Some(one));
        assert_eq!(answer(&sensor, &other), None);
        assert_eq!(answer(&system, &one), None);
        let mut broken = one;
        broken[20] ^= 1;
        assert_eq!(answer(&sensor, &broken), None);
        assert_eq!(answer(&sensor, &one[..64]), None);
    }
}
