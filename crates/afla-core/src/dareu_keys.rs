//! Dareu's EK75 PRO, on its cable or its receiver. Nobody has tried one with
//! this app yet.

use crate::aula_keys::{Knobs, one_of, put};
use crate::keyboard::{Knob, Setting};
use crate::mouse::Answer;

pub const VENDOR: u16 = 0x260d;
pub const CABLE: u16 = 0x0046;
pub const RECEIVER: u16 = 0x0042;
pub const USAGE: (u16, u16) = (0x000c, 1);
pub const LENGTH: usize = 65;

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    [("Dareu", "EK75 PRO")].into_iter()
}

const DEVICE: u8 = 0;
const LIGHTING: u8 = 3;
const PROFILE: u8 = 5;
const POWER: u8 = 7;
/// Added to a command to read with it.
const GET: u8 = 0x80;
const VERSION: u8 = 0;
const RATE: u8 = 4;
const PAIRED: u8 = 32;
const ATTRIBUTES: u8 = 1;
const EFFECT: u8 = 2;
const BRIGHTNESS: u8 = 3;
const ACTIVE: u8 = 3;
const SLEEP: u8 = 2;
/// The main lights.
const REGION: u8 = 1;
/// The time between two reports for each rate.
const RATES: [(u8, u32); 4] = [(8, 125), (4, 250), (2, 500), (1, 1000)];
/// The five brightnesses it has.
const LEVELS: [u8; 5] = [0, 70, 120, 190, 255];

const EFFECTS: [(u8, &str); 27] = [
    (0, "Off"),
    (1, "Static"),
    (2, "Breathing"),
    (3, "Neon"),
    (4, "Reactive"),
    (5, "Wave"),
    (6, "Raindrop"),
    (7, "Gather"),
    (8, "Ripple"),
    (9, "Running Light"),
    (10, "Rotate"),
    (11, "Starlit"),
    (12, "Heatup"),
    (19, "Lap"),
    (20, "Rainbow Wave"),
    (21, "Light Wave"),
    (22, "Steady Stream"),
    (23, "Start Up"),
    (24, "Area Reactive"),
    (25, "Line Reactive"),
    (26, "Waterfall"),
    (27, "Scanning"),
    (28, "Heartbeat"),
    (29, "Fluxay"),
    (30, "Heart Breath"),
    (31, "Moon Breath"),
    (32, "Star Breath"),
];

pub fn effects() -> Vec<&'static str> {
    EFFECTS.iter().map(|(_, name)| *name).collect()
}

/// The number of the report, then: whom it is for, or how it went; how long
/// the data is; the kind of command; the command; the profile; a zero; data.
pub type Packet = [u8; LENGTH];

fn packet(target: u8, size: u8, class: u8, command: u8, profile: u8, data: &[u8]) -> Packet {
    let mut packet = [0; LENGTH];
    packet[1..6].copy_from_slice(&[target, size, class, command, profile]);
    for (slot, byte) in packet[7..].iter_mut().zip(data) {
        *slot = *byte;
    }
    packet
}

/// What the receiver is asked about itself.
pub fn ask_paired() -> Packet {
    packet(0, 7, DEVICE, PAIRED | GET, 0, &[])
}

/// Whom to speak to, if the keyboard is on the receiver that said this.
pub fn target(heard: &Packet) -> Option<u8> {
    let data = &heard[7..];
    let count = usize::from(data[0]).min(15);
    let [high, low] = CABLE.to_be_bytes();
    data[1..]
        .as_chunks::<3>()
        .0
        .iter()
        .take(count)
        .position(|slot| *slot == [1, high, low])
        .map(|at| (at as u8 + 1) << 4)
}

pub fn answer(sent: &Packet, heard: &Packet) -> Answer {
    let ours = heard[3] == sent[3] && heard[4] & !GET == sent[4] & !GET;
    // Lights are answered with the region asked for.
    let region = sent[3] != LIGHTING || sent[4] & GET == 0 || heard[7] == sent[7];
    match heard[1] & 0x0f {
        2 if ours && region => Answer::Yes,
        0..=2 => Answer::Other,
        _ if ours => Answer::No,
        _ => Answer::Other,
    }
}

/// What a keyboard is asked, to whom and for which profile.
#[derive(Clone, Copy, Debug)]
pub struct To {
    pub target: u8,
    pub profile: u8,
}

impl To {
    fn get(self, size: u8, class: u8, command: u8, data: &[u8]) -> Packet {
        packet(self.target, size, class, command | GET, self.profile, data)
    }

    pub fn ask_version(self) -> Packet {
        packet(self.target, 3, DEVICE, VERSION | GET, 0, &[])
    }

    pub fn ask_profile(self) -> Packet {
        packet(self.target, 0, PROFILE, ACTIVE | GET, 0, &[])
    }

    /// Rate, sleep, effect, brightness and which effects there are.
    pub fn asks(self) -> [Packet; 5] {
        [
            self.get(2, DEVICE, RATE, &[]),
            self.get(3, POWER, SLEEP, &[]),
            self.get(1, LIGHTING, EFFECT, &[REGION]),
            self.get(2, LIGHTING, BRIGHTNESS, &[REGION]),
            packet(self.target, 1, LIGHTING, ATTRIBUTES | GET, 0, &[REGION]),
        ]
    }
}

/// The profile in use, said in the answer to `ask_profile`.
pub fn profile(heard: &Packet) -> Option<u8> {
    Some(heard[5]).filter(|profile| *profile > 0)
}

/// The data of the answers, in the order of `asks`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub rate: Vec<u8>,
    pub sleep: Vec<u8>,
    pub effect: Vec<u8>,
    pub brightness: Vec<u8>,
    pub attributes: Vec<u8>,
}

pub fn data(heard: &Packet) -> Vec<u8> {
    heard[7..].to_vec()
}

/// The places in `EFFECTS` of those the lights say they have.
fn there(attributes: &[u8]) -> Vec<u32> {
    let count = usize::from(attributes.get(5).copied().unwrap_or(0));
    let said = attributes.get(6..).unwrap_or_default();
    let said = &said[..count.min(said.len())];
    EFFECTS
        .iter()
        .zip(0..)
        .filter(|((number, _), _)| said.is_empty() || said.contains(number))
        .map(|(_, at)| at)
        .collect()
}

pub fn knobs(memory: &Memory) -> Knobs {
    let mut knobs = Knobs::new();
    if let Some(period) = memory.rate.get(1) {
        let rate = RATES.iter().find(|(code, _)| code == period);
        let rates = RATES.iter().map(|(_, rate)| *rate);
        put(
            &mut knobs,
            Knob::Rate,
            rate.and_then(|(_, now)| one_of(*now, rates)),
        );
    }
    if let [on, high, low, ..] = memory.sleep[..] {
        let seconds = u32::from(u16::from_be_bytes([high, low]));
        let now = if on == 0 { 0 } else { seconds };
        let mut choices = vec![0, 60, 180, 300, 600, 900, 1800, now];
        choices.sort_unstable();
        choices.dedup();
        put(&mut knobs, Knob::Sleep, Some(Setting { now, choices }));
    }
    if let [REGION, number, _, _, colors, ..] = memory.effect[..]
        && colors <= 17
        && let Some(at) = EFFECTS.iter().position(|(one, _)| *one == number)
    {
        let now = at as u32;
        let choices = there(&memory.attributes);
        put(&mut knobs, Knob::Effect, Some(Setting { now, choices }));
    }
    if let [REGION, level, ..] = memory.brightness[..]
        && let Some(at) = LEVELS.iter().position(|one| *one == level)
    {
        let now = at as u32 * 25;
        put(
            &mut knobs,
            Knob::Brightness,
            one_of(now, [0, 25, 50, 75, 100]),
        );
    }
    knobs
}

pub fn tell(memory: &Memory, to: To, knob: Knob, value: u32) -> Option<Packet> {
    if !knobs(memory).get(&knob)?.takes(value) {
        return None;
    }
    let set = |size, class, command, data: &[u8]| {
        Some(packet(to.target, size, class, command, to.profile, data))
    };
    match knob {
        Knob::Rate => {
            let (period, _) = RATES.iter().find(|(_, rate)| *rate == value)?;
            set(2, DEVICE, RATE, &[0, *period])
        }
        Knob::Sleep => {
            // Off keeps the time it had.
            let [high, low] = match value {
                0 => [*memory.sleep.get(1)?, *memory.sleep.get(2)?],
                seconds => u16::try_from(seconds).ok()?.to_be_bytes(),
            };
            set(3, POWER, SLEEP, &[u8::from(value != 0), high, low])
        }
        Knob::Effect => {
            let colors = usize::from(*memory.effect.get(4)?);
            let mut data = memory.effect.get(..5 + 3 * colors)?.to_vec();
            data[1] = EFFECTS.get(value as usize)?.0;
            set(data.len() as u8, LIGHTING, EFFECT, &data)
        }
        Knob::Brightness => {
            let level = *LEVELS.get(value as usize / 25)?;
            set(2, LIGHTING, BRIGHTNESS, &[REGION, level])
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TO: To = To {
        target: 0,
        profile: 2,
    };

    fn memory() -> Memory {
        Memory {
            rate: vec![0, 1],
            sleep: vec![1, 1, 44],
            effect: vec![REGION, 2, 1, 3, 1, 9, 8, 7],
            brightness: vec![REGION, 120],
            attributes: vec![REGION, 0, 0, 0, 0, 3, 0, 1, 2],
        }
    }

    #[test]
    fn says_back_what_it_was_told() {
        let memory = memory();
        let now = knobs(&memory);
        assert_eq!(now.len(), 4);
        for (knob, setting) in &now {
            for value in &setting.choices {
                let sent = tell(&memory, TO, *knob, *value).unwrap();
                assert!(
                    [(0, 4), (7, 2), (3, 2), (3, 3)].contains(&(sent[3], sent[4])),
                    "only writes of settings"
                );
                assert_eq!(sent[5], 2, "the profile in use");
                let mut after = memory.clone();
                let data = sent[7..7 + usize::from(sent[2])].to_vec();
                match (sent[3], sent[4]) {
                    (DEVICE, _) => after.rate = data,
                    (POWER, _) => after.sleep = data,
                    (_, EFFECT) => {
                        assert_eq!(data[2..], memory.effect[2..], "the rest as it was");
                        after.effect = data;
                    }
                    _ => after.brightness = data,
                }
                assert_eq!(knobs(&after)[knob].now, *value, "{knob:?}");
            }
        }
        assert_eq!(tell(&memory, TO, Knob::Effect, 5), None);
        assert_eq!(tell(&memory, TO, Knob::Brightness, 10), None);
        assert_eq!(tell(&memory, TO, Knob::Speed, 1), None);
    }

    #[test]
    fn answers_belong_to_their_question() {
        let sent = TO.asks()[2];
        let mut heard = sent;
        heard[1] = 2;
        assert_eq!(answer(&sent, &heard), Answer::Yes);
        heard[7] = 4;
        assert_eq!(answer(&sent, &heard), Answer::Other);
        heard[1] = 3;
        assert_eq!(answer(&sent, &heard), Answer::No);
        heard[4] = 0x83;
        assert_eq!(answer(&sent, &heard), Answer::Other);
    }

    #[test]
    fn finds_the_keyboard_on_its_receiver() {
        let mut heard = [0; LENGTH];
        heard[7..14].copy_from_slice(&[2, 1, 0, 0x99, 1, 0, 0x46]);
        assert_eq!(target(&heard), Some(0x20));
        heard[11] = 0;
        assert_eq!(target(&heard), None);
    }
}
