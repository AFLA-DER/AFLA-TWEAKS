//! Redragon M719 Pro and M913, AQIRYS Polaris.

use std::time::Duration;

use afla_core::mouse::{Answer, Battery, Change, State};
use afla_core::redragon_compx::*;

use super::{Speaks, maybe};
use crate::hid::{Open, Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(900);
/// A mouse busy writing is asked again after this.
const BUSY: Duration = Duration::from_millis(30);
const TRIES: usize = 4;

pub struct Link {
    /// Packets go into one part and their answers come from another.
    out: Open,
    back: Talk,
    model: Model,
    on_cable: bool,
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let (out, back, model) = (parts.iter())
        .filter(|part| {
            part.vendor == VENDOR
                && part.usage.0 == OUT_PAGE
                && usize::from(part.lengths.feature) == FRAME
        })
        .filter_map(|part| {
            let model = find(part.vendor, part.product, &part.says())?;
            let back = parts.iter().find(|one| {
                (one.vendor, one.product) == (part.vendor, part.product)
                    && one.usage.0 == IN_PAGE
                    && usize::from(one.lengths.input) == FRAME
            })?;
            Some((part, back, model))
        })
        .max_by_key(|(part, ..)| on_cable(part.product))?;
    let on_cable = on_cable(out.product);
    let link = back.hear_only().and_then(|back| {
        Ok(Link {
            out: out.open()?,
            back,
            model,
            on_cable,
        })
    });
    Some(link)
}

impl Link {
    fn say(&self, asked: &Frame) -> Result<Frame, Trouble> {
        for _ in 0..TRIES {
            self.out.tell(asked)?;
            match self.back.hear(WITHIN, |heard| answer(asked, heard))? {
                (Answer::Yes, reply) => return Ok(reply),
                _ => std::thread::sleep(BUSY),
            }
        }
        Err(Trouble::Refused)
    }

    fn memory(&self) -> Result<Memory, Trouble> {
        if !self.on_cable && !told_link(&self.say(&ask_link())?) {
            return Err(Trouble::Asleep);
        }
        let mut memory = Memory::new();
        for asked in self.model.asks() {
            let reply = self.say(&asked)?;
            self.model.keep(&mut memory, &asked, &reply);
        }
        Ok(memory)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        self.model.name()
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(maybe(self.say(&ask_power()))?.and_then(|reply| told_battery(&reply)))
    }

    fn read(&self) -> Result<State, Trouble> {
        let memory = self.memory()?;
        Ok(self.model.state(&memory, self.on_cable, self.battery()?))
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        let packets = self.model.tell(change, &memory).ok_or(Trouble::Refused)?;
        for packet in packets {
            self.say(&packet)?;
        }
        Ok(())
    }
}
