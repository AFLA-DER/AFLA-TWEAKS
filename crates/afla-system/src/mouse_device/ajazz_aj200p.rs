//! AJAZZ AJ200 and AJ200P.

use std::time::Duration;

use afla_core::ajazz_aj200p::*;
use afla_core::mouse::{Battery, Change, State};

use super::{Speaks, maybe};
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_secs(2);
/// The mouse keeps a write before it can be read back.
const SETTLING: Duration = Duration::from_millis(250);

pub struct Link {
    talk: Talk,
    model: Model,
    on_cable: bool,
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let (part, model, on_cable) = (parts.iter())
        .filter(|part| part.usage == USAGE && usize::from(part.lengths.output) == FRAME)
        .filter_map(|part| {
            let (model, on_cable) = find(part.vendor, part.product)?;
            Some((part, model, on_cable))
        })
        .max_by_key(|(.., on_cable)| *on_cable)?;
    Some(part.talk().map(|talk| Link {
        talk,
        model,
        on_cable,
    }))
}

impl Link {
    fn say(&self, asked: &Frame) -> Result<Vec<u8>, Trouble> {
        let said = self.talk.ask(asked, WITHIN, |heard| answer(asked, heard))?;
        said.ok_or(Trouble::Refused)
    }

    fn info(&self) -> Result<Option<(u8, Battery)>, Trouble> {
        Ok(maybe(self.say(&ask_info()))?.and_then(|data| told_info(&data)))
    }

    fn memory(&self) -> Result<Memory, Trouble> {
        Ok(Memory {
            settings: self.say(&ask_settings())?,
            table: self.say(&ask_dpi())?,
        })
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        self.model.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(self.info()?.map(|(_, battery)| battery))
    }

    fn read(&self) -> Result<State, Trouble> {
        let info = self.info()?;
        let memory = self.memory()?;
        Ok(state(self.model, &memory, self.on_cable, info))
    }

    /// Only for the set in use, looked at again right before the write.
    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        let packet = tell(self.model, change, &memory, self.on_cable).ok_or(Trouble::Refused)?;
        if self.info()?.map(|(now, _)| now) != Some(profile) {
            return Err(Trouble::Refused);
        }
        self.say(&packet)?;
        std::thread::sleep(SETTLING);
        Ok(())
    }
}
