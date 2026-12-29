//! HyperX's first Pulsefire Haste mice.

use std::time::Duration;

use afla_core::hyperx::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(500);

pub struct Link {
    talk: Talk,
    model: &'static Model,
}

/// The one on its cable before the others.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == size_of::<Packet>();
    let (part, model) = (parts.iter())
        .filter(|part| part.usage == USAGE)
        .filter(|part| long(part.lengths.input) && long(part.lengths.output))
        .filter_map(|part| Some((part, find(part.vendor, part.product)?)))
        .min_by_key(|(_, model)| !model.on_cable)?;
    Some(part.talk().map(|talk| Link { talk, model }))
}

impl Link {
    fn say(&self, what: u8) -> Result<Vec<u8>, Trouble> {
        (self.talk).ask(&ask(what), WITHIN, |heard| answer(what, heard))
    }

    fn state(&self, dpi: &[u8], charge: Option<Battery>) -> Result<State, Trouble> {
        state(self.model, dpi, charge)
            .ok_or_else(|| Trouble::Failed("the mouse says settings that make no sense".into()))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        self.model.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(battery(&self.say(BATTERY_READ)?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let dpi = self.say(DPI_READ)?;
        self.state(&dpi, self.battery()?)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let dpi = self.say(DPI_READ)?;
        if self.state(&dpi, None)?.profile != profile {
            return Err(Trouble::Refused);
        }
        for packet in tell(change, &dpi).ok_or(Trouble::Refused)? {
            self.talk.tell(&packet, WITHIN)?;
            // These packets have no answer.
            std::thread::sleep(Duration::from_millis(60));
        }
        Ok(())
    }
}
