//! What a keyboard that keeps its settings inside can say and take, whoever
//! made it. Each maker's own way is in a module of its own.

use std::collections::BTreeMap;

use crate::mouse::Battery;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Knob {
    /// A percentage.
    Brightness,
    /// The place of the effect in `State::effects`.
    Effect,
    /// A percentage, the fastest being the highest.
    Speed,
    /// Red, green and blue, as 0xRRGGBB.
    Color,
    /// Times a second.
    Rate,
    /// Milliseconds.
    Debounce,
    /// Seconds without a key before it sleeps; 0 is never.
    Sleep,
    /// 0 or 1: the Windows key is off.
    NoWindowsKey,
    /// How deep a key acts, in hundredths of a millimeter: the same for every
    /// key.
    Depth,
    /// 0 or 1, for every key: a key acts again as soon as it goes back down.
    RapidTrigger,
    /// How far a key goes down, and then up, to act and to let go with
    /// `RapidTrigger`, in hundredths of a millimeter.
    Press,
    Release,
}

impl Knob {
    pub const ALL: [Knob; 12] = [
        Knob::Brightness,
        Knob::Effect,
        Knob::Speed,
        Knob::Color,
        Knob::Rate,
        Knob::Debounce,
        Knob::Sleep,
        Knob::NoWindowsKey,
        Knob::Depth,
        Knob::RapidTrigger,
        Knob::Press,
        Knob::Release,
    ];

    /// Its name in the list of original values.
    pub fn key(self) -> &'static str {
        match self {
            Knob::Brightness => "brightness",
            Knob::Effect => "effect",
            Knob::Speed => "speed",
            Knob::Color => "color",
            Knob::Rate => "rate",
            Knob::Debounce => "debounce",
            Knob::Sleep => "sleep",
            Knob::NoWindowsKey => "no-windows-key",
            Knob::Depth => "depth",
            Knob::RapidTrigger => "rapid-trigger",
            Knob::Press => "press",
            Knob::Release => "release",
        }
    }

    pub fn from_key(key: &str) -> Option<Knob> {
        Knob::ALL.into_iter().find(|knob| knob.key() == key)
    }

    pub fn is_light(self) -> bool {
        matches!(
            self,
            Knob::Brightness | Knob::Effect | Knob::Speed | Knob::Color
        )
    }

    pub fn is_switch(self) -> bool {
        matches!(self, Knob::NoWindowsKey | Knob::RapidTrigger)
    }
}

/// A value, and those it can become in rising order: none for a color, which
/// can be any.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Setting {
    pub now: u32,
    pub choices: Vec<u32>,
}

impl Setting {
    pub fn takes(&self, value: u32) -> bool {
        match self.choices.is_empty() {
            true => value <= 0xff_ffff,
            false => self.choices.contains(&value),
        }
    }
}

/// Everything a keyboard said. What it didn't say is not there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub name: String,
    pub battery: Option<Battery>,
    pub knobs: BTreeMap<Knob, Setting>,
    /// The names of its effects, in English.
    pub effects: Vec<&'static str>,
}

impl State {
    /// Whether it has this and can take the value.
    pub fn takes(&self, knob: Knob, value: u32) -> bool {
        (self.knobs.get(&knob)).is_some_and(|setting| setting.takes(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_knob_has_its_name() {
        for knob in Knob::ALL {
            assert_eq!(Knob::from_key(knob.key()), Some(knob));
        }
        assert_eq!(Knob::from_key("reset"), None);
    }

    #[test]
    fn only_a_value_it_offers_is_taken() {
        let rate = Setting {
            now: 1000,
            choices: vec![125, 1000],
        };
        let color = Setting::default();
        let knobs = [(Knob::Rate, rate), (Knob::Color, color)].into();
        let state = State {
            knobs,
            ..Default::default()
        };
        assert!(state.takes(Knob::Rate, 125) && state.takes(Knob::Color, 0xff_ffff));
        assert!(!state.takes(Knob::Rate, 8000) && !state.takes(Knob::Color, 0x100_0000));
        assert!(!state.takes(Knob::Depth, 100));
    }
}
