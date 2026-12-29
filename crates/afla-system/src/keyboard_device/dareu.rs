//! Dareu's EK75 PRO.

use std::time::Duration;

use afla_core::dareu_keys::*;
use afla_core::keyboard::{Knob, State};

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

struct Link {
    open: Open,
    /// Whom to speak to: the keyboard itself, or it behind its receiver.
    target: u8,
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let (part, product) = [CABLE, RECEIVER].into_iter().find_map(|product| {
        let part = parts.iter().find(|part| {
            (part.vendor, part.product, part.usage) == (VENDOR, product, USAGE)
                && usize::from(part.lengths.feature) == LENGTH
        })?;
        Some((part, product))
    })?;
    open(part, product).transpose()
}

fn open(part: &Part, product: u16) -> Result<Option<Box<dyn Speaks>>, Trouble> {
    let open = part.open()?;
    let mut link = Link { open, target: 0 };
    if product == RECEIVER {
        let Some(target) = target(&link.say(&ask_paired())?) else {
            return Ok(None);
        };
        link.target = target;
    }
    Ok(Some(Box::new(link)))
}

impl Link {
    /// A wireless one can take longer than one round of asking.
    fn say(&self, packet: &Packet) -> Result<Packet, Trouble> {
        let ask = || self.open.ask(packet, |heard| answer(packet, heard));
        let mut heard = ask();
        for _ in 0..3 {
            if matches!(heard, Ok(_) | Err(Trouble::Refused)) {
                break;
            }
            heard = ask();
        }
        heard
    }

    /// The profile in use and everything of it.
    fn memory(&self) -> Result<(To, Memory), Trouble> {
        let target = self.target;
        let mut to = To { target, profile: 0 };
        to.profile = profile(&self.say(&to.ask_profile())?).ok_or(Trouble::Refused)?;
        let [rate, sleep, effect, brightness, attributes] = to.asks();
        let heard = |packet: Packet| self.say(&packet).map(|heard| data(&heard));
        let memory = Memory {
            rate: heard(rate)?,
            sleep: heard(sleep)?,
            effect: heard(effect)?,
            brightness: heard(brightness)?,
            attributes: heard(attributes)?,
        };
        Ok((to, memory))
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        Ok(State {
            name: "Dareu EK75 PRO".into(),
            knobs: knobs(&self.memory()?.1),
            effects: effects(),
            ..Default::default()
        })
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let (to, memory) = self.memory()?;
        let packet = tell(&memory, to, knob, value).ok_or(Trouble::Refused)?;
        self.say(&packet)?;
        std::thread::sleep(Duration::from_millis(50));
        Ok(())
    }
}
