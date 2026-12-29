//! Noir's M2-NEX and AJAZZ's AJ139 V2 MC.

use std::time::Duration;

use afla_core::ksnake::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(1000);

pub struct Link {
    talk: Talk,
    name: String,
    on_cable: bool,
}

/// The one on its cable before the receiver; only one with a known name.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == size_of::<Frame>();
    let mut own: Vec<_> = (parts.iter())
        .filter(|part| {
            [CABLE, RECEIVER].contains(&part.vendor)
                && (part.product, part.usage) == (PRODUCT, USAGE)
                && long(part.lengths.input)
                && long(part.lengths.output)
        })
        .collect();
    own.sort_by_key(|part| part.vendor != CABLE);
    let (part, name) = (own.into_iter()).find_map(|part| Some((part, known(&part.says())?)))?;
    Some(part.talk().map(|talk| Link {
        talk,
        name,
        on_cable: part.vendor == CABLE,
    }))
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        self.talk.ask(&ask(), WITHIN, answer)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        (self.talk.ask(&ask_battery(), WITHIN, told_battery)).map(Some)
    }

    fn read(&self) -> Result<State, Trouble> {
        let battery = self.battery().unwrap_or(None);
        Ok((self.memory()?).state(&self.name, self.on_cable, battery))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if memory.state("", self.on_cable, None).profile != profile {
            return Err(Trouble::Refused);
        }
        let frame = memory.tell(change).ok_or(Trouble::Refused)?;
        self.talk.tell(&frame, WITHIN)
    }
}
