//! Logitech's keyboards, on a cable or behind a receiver.

use std::time::Duration;

use afla_core::keyboard::{Knob, State};
use afla_core::logitech::{
    DIRECT, MESSAGE, NAME, ONBOARD, RATE, RATE_NEW, Told, VENDOR, answer, message,
};
use afla_core::logitech_keys::*;

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

/// The parts that take these messages: of a receiver, or of a keyboard alone.
const PAGES: [u16; 2] = [0xff00, 0xff43];

struct Link {
    talk: Talk,
    device: u8,
    /// The number of its model, and its name.
    model: (u16, &'static str),
}

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let ours = parts.iter().filter(|part| {
        part.vendor == VENDOR
            && PAGES.contains(&part.usage.0)
            && usize::from(part.lengths.input) == MESSAGE
            && usize::from(part.lengths.output) == MESSAGE
    });
    for part in ours {
        let devices: &[u8] = if model(part.product).is_some() {
            &[DIRECT]
        } else if RECEIVERS.contains(&part.product) {
            &[1, 2, 3, 4, 5, 6]
        } else {
            continue;
        };
        for device in devices {
            let Ok(talk) = part.talk() else { break };
            if let Some(link) = Link::new(talk, *device, part.product) {
                return Some(Ok(Box::new(link)));
            }
        }
    }
    None
}

impl Link {
    fn new(talk: Talk, device: u8, product: u16) -> Option<Link> {
        let mut link = Link {
            talk,
            device,
            model: (0, ""),
        };
        let name = link.place(NAME).ok()??;
        if link.say(name, 2, &[]).ok()?[0] != KEYBOARD {
            return None;
        }
        link.model = if device == DIRECT {
            (product, model(product)?)
        } else {
            let information = link.place(INFORMATION).ok()??;
            told_model(&link.say(information, 0, &[]).ok()?)?
        };
        Some(link)
    }

    fn say(&self, place: u8, function: u8, rest: &[u8]) -> Result<Told, Trouble> {
        const WITHIN: Duration = Duration::from_millis(300);
        let sent = message(self.device, place, function, rest);
        self.talk
            .ask(&sent, WITHIN, |heard| answer(&sent, heard))?
            .map_err(|_| Trouble::Refused)
    }

    /// Where the keyboard keeps an ability.
    fn place(&self, ability: u16) -> Result<Option<u8>, Trouble> {
        let told = self.say(0, 0, &ability.to_be_bytes())?;
        Ok(Some(told[0]).filter(|place| *place != 0))
    }

    /// The older way to say the rate is refused while the keyboard follows the
    /// profiles it keeps inside.
    fn follows_profiles(&self) -> Result<bool, Trouble> {
        const ONBOARD_MODE: u8 = 1;
        let Some(place) = self.place(ONBOARD)? else {
            return Ok(false);
        };
        Ok(self.say(place, 2, &[])?[0] == ONBOARD_MODE)
    }

    fn said(&self) -> Result<Said, Trouble> {
        let mut said = Said::default();
        if let Some(place) = self.place(BRIGHTNESS)? {
            let light = Light::told(&self.say(place, 0, &[])?, self.model.0);
            let now = self.say(place, 1, &[])?;
            said.light = light.map(|light| (light, u16::from_be_bytes([now[0], now[1]])));
        }
        let mut which = RATE_NEW;
        let mut place = self.place(RATE_NEW)?;
        if place.is_none() && !self.follows_profiles()? {
            which = RATE;
            place = self.place(RATE)?;
        }
        if let Some(place) = place {
            let [list, now] = rate_functions(which);
            said.rate = Some((
                which,
                self.say(place, list, &[])?,
                self.say(place, now, &[])?,
            ));
        }
        Ok(said)
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        Ok(self.said()?.state(self.model.1))
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let told = self.said()?.tell(knob, value);
        let (ability, function, args) = told.ok_or(Trouble::Refused)?;
        let place = self.place(ability)?.ok_or(Trouble::Refused)?;
        self.say(place, function, &args)?;
        Ok(())
    }
}
