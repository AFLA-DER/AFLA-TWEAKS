//! Logitech's gaming keyboards: the brightness of their lights and how often
//! they speak. Nobody has tried one with this app yet. They speak "HID++ 2.0"
//! as the mice do.

use crate::keyboard::{Knob, Setting, State};
use crate::logitech::{RATE, RATE_NEW, Told, rate, rates, told_rate};

/// The abilities the mice don't ask about.
pub const INFORMATION: u16 = 0x0003;
pub const BRIGHTNESS: u16 = 0x8040;
/// The type of device, a keyboard.
pub const KEYBOARD: u8 = 0;

pub const RECEIVERS: [u16; 12] = [
    0xc52b, 0xc532, 0xc539, 0xc53a, 0xc53d, 0xc53f, 0xc541, 0xc543, 0xc545, 0xc547, 0xc548, 0xc54d,
];

/// Its numbers on a cable, on Bluetooth and behind a receiver, and its name.
type Listed = (&'static [u16], &'static str);

const PRO_X_TKL: &[u16] = &[0xc352, 0xb382, 0x40b0];

const MODELS: [Listed; 15] = [
    (&[0xc351, 0xb37b, 0x40af], "PRO X 60"),
    (PRO_X_TKL, "PRO X TKL"),
    (&[0xc35b], "PRO X TKL RAPID"),
    (&[0xc366], "G316"),
    (&[0xc361], "G316 X"),
    (&[0xc355, 0xb389, 0x40b4], "G515 LIGHTSPEED TKL"),
    (&[0xc358], "G515 TKL"),
    (&[0xc363], "G515 RAPID TKL"),
    (&[0xc35a, 0xb390, 0x40b9], "G517 LIGHTSPEED TKL"),
    (&[0xc348], "G713"),
    (&[0xc347, 0xb368, 0x40a2], "G715"),
    (&[0xc33e, 0xb354, 0x407c], "G915"),
    (&[0xc359], "G915 X"),
    (&[0xc356, 0xb38a, 0x40b5], "G915 X LIGHTSPEED"),
    (&[0xc357, 0xb38b, 0x40b6], "G915 X LIGHTSPEED TKL"),
];

pub fn model(number: u16) -> Option<&'static str> {
    let found = MODELS.iter().find(|(numbers, _)| numbers.contains(&number));
    Some(found?.1)
}

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODELS.into_iter().map(|(_, name)| ("Logitech", name))
}

/// The model among the numbers a keyboard says of itself.
pub fn told_model(information: &Told) -> Option<(u16, &'static str)> {
    let (ids, _) = information.get(7..13)?.as_chunks::<2>();
    let mut ids = ids.iter().map(|pair| u16::from_be_bytes(*pair));
    ids.find_map(|id| Some((id, model(id)?)))
}

/// The lowest and the highest level of the lights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Light {
    min: u16,
    max: u16,
    /// Only these percentages stay as they are said.
    four: bool,
}

impl Light {
    pub fn told(information: &Told, model: u16) -> Option<Light> {
        let number = |at: usize| u16::from_be_bytes([information[at], information[at + 1]]);
        let (max, min) = (number(0), number(4));
        let four = max == 100 && PRO_X_TKL.contains(&model);
        (min < max).then_some(Light { min, max, four })
    }

    fn percent(self, level: u16) -> Option<u32> {
        let span = u32::from(self.max - self.min);
        let above = u32::from(level.checked_sub(self.min)?);
        (above <= span).then(|| (above * 100 + span / 2) / span)
    }

    fn level(self, percent: u32) -> u16 {
        let span = u32::from(self.max - self.min);
        self.min + ((percent * span + 50) / 100) as u16
    }

    fn choices(self) -> Vec<u32> {
        if self.four {
            return vec![0, 25, 50, 100];
        }
        if self.max - self.min >= 100 {
            return (0..=100).collect();
        }
        (self.min..=self.max)
            .filter_map(|level| self.percent(level))
            .collect()
    }
}

/// What the keyboard answered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// The levels, and the one in use.
    pub light: Option<(Light, u16)>,
    /// Which of the two abilities, its list and its rate in use.
    pub rate: Option<(u16, Told, Told)>,
}

impl Said {
    pub fn state(&self, name: &str) -> State {
        let brightness = self.light.and_then(|(light, level)| {
            let now = light.percent(level)?;
            let mut choices = light.choices();
            if let Err(at) = choices.binary_search(&now) {
                choices.insert(at, now);
            }
            Some((Knob::Brightness, Setting { now, choices }))
        });
        let rate = self.rate.and_then(|(which, list, now)| {
            let choices: Vec<u32> = rates(which, &list).into_iter().map(u32::from).collect();
            let now = u32::from(told_rate(which, &now)?);
            choices
                .contains(&now)
                .then_some((Knob::Rate, Setting { now, choices }))
        });
        State {
            name: format!("Logitech {name}"),
            knobs: brightness.into_iter().chain(rate).collect(),
            ..Default::default()
        }
    }

    /// The ability, its function and what to say to it.
    pub fn tell(&self, knob: Knob, value: u32) -> Option<(u16, u8, Vec<u8>)> {
        if !self.state("").takes(knob, value) {
            return None;
        }
        match knob {
            Knob::Brightness => {
                let [high, low] = self.light?.0.level(value).to_be_bytes();
                Some((BRIGHTNESS, 2, vec![high, low]))
            }
            Knob::Rate => {
                let which = self.rate?.0;
                let byte = rate(which, u16::try_from(value).ok()?)?;
                let function = if which == RATE_NEW { 3 } else { 2 };
                Some((which, function, vec![byte]))
            }
            _ => None,
        }
    }
}

/// Where the list of rates and the rate in use are asked.
pub fn rate_functions(which: u16) -> [u8; 2] {
    if which == RATE { [0, 1] } else { [1, 2] }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(bytes: &[u8]) -> Told {
        let mut told = [0; 16];
        told[..bytes.len()].copy_from_slice(bytes);
        told
    }

    fn said(max: u8, model: u16, which: u16) -> Said {
        let light = Light::told(&told(&[0, max]), model).unwrap();
        let list: &[u8] = if which == RATE { &[0x8b] } else { &[0, 0x7f] };
        let now: &[u8] = if which == RATE { &[1] } else { &[3] };
        Said {
            light: Some((light, 0)),
            rate: Some((which, told(list), told(now))),
        }
    }

    #[test]
    fn says_back_what_it_was_told() {
        for (max, model, which) in [
            (100, 0xc352, RATE),
            (8, 0xc33e, RATE_NEW),
            (200, 0xc33e, RATE),
        ] {
            let mut memory = said(max, model, which);
            for (knob, setting) in memory.state("x").knobs {
                for value in setting.choices {
                    let (ability, function, args) = memory.tell(knob, value).unwrap();
                    // Only these three writes.
                    assert!(matches!(
                        (ability, function),
                        (BRIGHTNESS, 2) | (RATE, 2) | (RATE_NEW, 3)
                    ));
                    if ability == BRIGHTNESS {
                        let level = u16::from_be_bytes([args[0], args[1]]);
                        memory.light = memory.light.map(|(light, _)| (light, level));
                    } else {
                        memory.rate =
                            (memory.rate).map(|(which, list, _)| (which, list, told(&args)));
                    }
                    assert_eq!(memory.state("x").knobs[&knob].now, value);
                }
            }
        }
    }

    #[test]
    fn impossible_values_make_nothing() {
        let said = said(100, 0xc352, RATE);
        assert_eq!(said.tell(Knob::Brightness, 30), None);
        assert_eq!(said.tell(Knob::Rate, 2000), None);
        assert_eq!(Said::default().tell(Knob::Rate, 1000), None);
        assert_eq!(Light::told(&told(&[0, 0]), 0xc33e), None);
    }

    #[test]
    fn a_model_is_found_among_its_numbers() {
        let mut information = [0; 16];
        information[7..11].copy_from_slice(&[0x12, 0x34, 0x40, 0x7c]);
        assert_eq!(told_model(&information), Some((0x407c, "G915")));
        assert_eq!(told_model(&[0; 16]), None);
    }

    #[test]
    fn product_ids_are_unique() {
        let all: Vec<u16> = MODELS
            .iter()
            .flat_map(|(ids, _)| ids.iter().copied())
            .collect();
        for (at, id) in all.iter().enumerate() {
            assert!(!all[at + 1..].contains(id) && !RECEIVERS.contains(id));
        }
    }
}
