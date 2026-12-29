//! Cooler Master's MM712, on its cable or on its receiver.

use std::time::Duration;

use afla_core::mm712::*;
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
    let (part, model) = (parts.iter())
        .filter(|part| part.usage == USAGE)
        .filter_map(|part| Some((part, find(part.vendor, part.product)?)))
        .filter(|(part, model)| {
            let lengths = [part.lengths.input, part.lengths.output];
            lengths.map(usize::from) == [model.length; 2]
        })
        .min_by_key(|(_, model)| !model.on_cable)?;
    Some(part.talk().map(|talk| Link { talk, model }))
}

fn nonsense() -> Trouble {
    Trouble::Failed("the mouse says settings that make no sense".into())
}

impl Link {
    fn say(&self, packet: &[u8]) -> Result<Vec<u8>, Trouble> {
        (self.talk).ask(packet, WITHIN, |heard| self.model.answer(packet, heard))
    }

    fn profile(&self) -> Result<u8, Trouble> {
        profile(&self.say(&self.model.ask_profile())?).ok_or_else(nonsense)
    }

    /// The set in use, its block and what it says.
    fn heard(&self, charge: Option<Battery>) -> Result<(State, Block), Trouble> {
        let profile = self.profile()?;
        let pages: Result<Vec<_>, _> = (0..self.model.pages())
            .map(|page| self.say(&self.model.ask_page(page)))
            .collect();
        let block = self.model.block(&pages?).ok_or_else(nonsense)?;
        let debounce = debounce(&self.say(&self.model.ask_debounce())?).ok_or_else(nonsense)?;
        let state = state(self.model, profile, &block, debounce, charge).ok_or_else(nonsense)?;
        // A button on the mouse can change the set at any moment.
        if self.profile()? != profile {
            return Err(Trouble::Failed("the mouse changed its set".into()));
        }
        Ok((state, block))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        NAME
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(battery(&self.say(&self.model.ask_status())?))
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.heard(self.battery()?)?.0)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let (now, block) = self.heard(None)?;
        if now.profile != profile {
            return Err(Trouble::Refused);
        }
        for packet in tell(self.model, change, &now, &block).ok_or(Trouble::Refused)? {
            self.say(&packet)?;
        }
        Ok(())
    }
}
