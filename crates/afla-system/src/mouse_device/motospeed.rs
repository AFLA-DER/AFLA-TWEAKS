//! MotoSpeed's X6.

use std::time::Duration;

use afla_core::motospeed::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(2000);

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
        .filter(|part| part.usage.0 == USAGE_PAGE)
        .filter(|part| part.lengths.output >= 21 && part.lengths.input >= 21)
        .max_by_key(|part| part.product == CABLE)?;
    Some(part.talk().map(|talk| Link {
        talk,
        on_cable: part.product == CABLE,
        length: part.lengths.output.into(),
    }))
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        self.talk.ask(&ask(self.length), WITHIN, answer)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        NAME
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(self.memory()?.battery(self.on_cable))
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.memory()?.state(self.on_cable))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if memory.state(self.on_cable).profile != profile {
            return Err(Trouble::Refused);
        }
        let packet = memory.tell(change, self.length).ok_or(Trouble::Refused)?;
        self.talk.tell(&packet, WITHIN)
    }
}
