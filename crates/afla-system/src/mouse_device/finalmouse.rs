//! Finalmouse's Ultralight X.

use std::time::Duration;

use afla_core::finalmouse::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(1000);

pub struct Link {
    talk: Talk,
    on_cable: bool,
    /// How long Windows wants every report to be.
    length: usize,
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let part = (parts.iter())
        .filter(|part| part.vendor == VENDOR && [CABLE, RECEIVER].contains(&part.product))
        .filter(|part| part.usage == USAGE)
        .filter(|part| part.lengths.output >= 8 && part.lengths.input >= 8)
        .max_by_key(|part| part.product == CABLE)?;
    Some(part.talk().map(|talk| Link {
        talk,
        on_cable: part.product == CABLE,
        length: part.lengths.output.into(),
    }))
}

impl Link {
    fn ask(&self, said: Said) -> Result<u16, Trouble> {
        (self.talk).ask(&said.ask(self.length), WITHIN, |heard| said.heard(heard))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        NAME
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let percent = self.ask(Said::Battery)?;
        Ok(battery(Some(percent), self.ask(Said::Charging).ok()))
    }

    fn read(&self) -> Result<State, Trouble> {
        let (dpi, rate) = (self.ask(Said::Dpi)?, self.ask(Said::Rate)?);
        let (lift_off, motion) = (self.ask(Said::LiftOff).ok(), self.ask(Said::Motion).ok());
        let battery = self.battery().unwrap_or(None);
        state(dpi, rate, lift_off, motion, battery, self.on_cable).ok_or(Trouble::Refused)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let now = self.read()?;
        // Only what the mouse says it has.
        let has = match change {
            Change::Dial(dial, _) => now.dials.contains_key(dial),
            _ => true,
        };
        if now.profile != profile || !has {
            return Err(Trouble::Refused);
        }
        let packet = tell(change, self.length).ok_or(Trouble::Refused)?;
        self.talk.tell(&packet, WITHIN)
    }
}
