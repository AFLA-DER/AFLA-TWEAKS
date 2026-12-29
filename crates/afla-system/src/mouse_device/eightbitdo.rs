//! 8BitDo's Retro R8 mouse.

use std::time::Duration;

use afla_core::eightbitdo::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(600);

pub struct Link {
    talk: Talk,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == size_of::<Packet>();
    let part = parts.iter().find(|part| {
        (part.vendor, part.product, part.usage) == (VENDOR, PRODUCT, USAGE)
            && long(part.lengths.input)
            && long(part.lengths.output)
    })?;
    Some(part.talk().map(|talk| Link { talk }))
}

impl Link {
    fn say(&self, packet: &Packet) -> Result<Vec<u8>, Trouble> {
        (self.talk).ask(packet, WITHIN, |heard| answer(packet, heard))
    }

    fn memory(&self) -> Result<Memory, Trouble> {
        // The receiver answers this one itself, also with the mouse asleep.
        if self.say(&ask_link())?.first() != Some(&1) {
            return Err(Trouble::Asleep);
        }
        let x = table(0, &self.say(&ask_table(0))?);
        let y = table(1, &self.say(&ask_table(1))?);
        let active = slot(&self.say(&ask_active())?);
        let rates = rates(&self.say(&ask_rate())?);
        match (x, y, active, rates) {
            (Some(x), Some(y), Some(slot), Some(rates)) => Ok(Memory { x, y, slot, rates }),
            _ => Err(Trouble::Refused),
        }
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        NAME
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(None)
    }

    fn read(&self) -> Result<State, Trouble> {
        state(&self.memory()?).ok_or(Trouble::Refused)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if state(&memory).is_none_or(|now| now.profile != profile) {
            return Err(Trouble::Refused);
        }
        for packet in tell(change, &memory).ok_or(Trouble::Refused)? {
            self.say(&packet)?;
        }
        Ok(())
    }
}
