//! AJAZZ NJ07 and NJ08.

use std::time::Duration;

use afla_core::ajazz::*;
use afla_core::mouse::{Battery, Change, State};

use super::{Speaks, maybe};
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(800);
/// The mouse keeps a write before it can be read back.
const SETTLING: Duration = Duration::from_millis(300);
const TRIES: usize = 2;

pub struct Link {
    talk: Talk,
    model: Model,
    on_cable: bool,
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let (part, model) = (parts.iter())
        .filter(|part| part.usage == USAGE && usize::from(part.lengths.output) == FRAME)
        .filter_map(|part| Some((part, find(part.vendor, part.product)?)))
        .min_by_key(|(part, _)| part.vendor)?;
    let on_cable = part.vendor == CABLE;
    Some(part.talk().map(|talk| Link {
        talk,
        model,
        on_cable,
    }))
}

impl Link {
    fn say(&self, asked: &Frame) -> Result<Frame, Trouble> {
        let mut last = Trouble::Asleep;
        for _ in 0..TRIES {
            match self.talk.ask(asked, WITHIN, |heard| answer(asked, heard)) {
                Err(Trouble::Asleep) => last = Trouble::Asleep,
                said => return said,
            }
        }
        Err(last)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        self.model.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(maybe(self.say(&ask_battery()))?.and_then(|reply| told_battery(&reply)))
    }

    fn read(&self) -> Result<State, Trouble> {
        let block = self.say(&ask_settings())?;
        let battery = self.battery()?;
        Ok(state(self.model, &block, self.on_cable, battery))
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        let block = self.say(&ask_settings())?;
        let packet = tell(self.model, change, &block).ok_or(Trouble::Refused)?;
        self.talk.tell(&packet, WITHIN)?;
        std::thread::sleep(SETTLING);
        Ok(())
    }
}
