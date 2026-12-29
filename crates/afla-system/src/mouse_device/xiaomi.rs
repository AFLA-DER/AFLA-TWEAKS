//! Xiaomi's Mi Gaming Mouse.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, State};
use afla_core::xiaomi::*;

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(500);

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
    fn say(&self, what: u8) -> Result<Vec<u8>, Trouble> {
        (self.talk).ask(&ask(what), WITHIN, |heard| answer(what, heard))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        NAME
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(battery(&self.say(BATTERY_READ)?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let dpi = self.say(DPI_READ)?;
        state(&dpi, &self.say(RATE_READ)?, self.battery()?).ok_or(Trouble::Refused)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        if self.read()?.profile != profile {
            return Err(Trouble::Refused);
        }
        let packet = tell(change, &self.say(DPI_READ)?).ok_or(Trouble::Refused)?;
        self.talk.tell(&packet, WITHIN)
    }
}
