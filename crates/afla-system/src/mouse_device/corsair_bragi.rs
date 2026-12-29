//! Corsair's Scimitar RGB Elite on its cable.

use std::time::Duration;

use afla_core::corsair_bragi::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(1000);

pub struct Link {
    talk: Talk,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == size_of::<Packet>();
    let part = parts.iter().find(|part| {
        (part.vendor, part.product, part.usage.0) == (VENDOR, PRODUCT, PAGE)
            && long(part.lengths.input)
            && long(part.lengths.output)
    })?;
    Some(part.talk().map(|talk| Link { talk }))
}

impl Link {
    fn snap(&self) -> Result<u16, Trouble> {
        let heard = self.talk.ask(&ask(), WITHIN, answer)?;
        heard.map_err(|()| Trouble::Refused)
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
        state(self.snap()?).ok_or(Trouble::Refused)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        if self.read()?.profile != profile {
            return Err(Trouble::Refused);
        }
        let packet = tell(change).ok_or(Trouble::Refused)?;
        let heard = self.talk.ask(&packet, WITHIN, kept)?;
        heard.map(drop).map_err(|()| Trouble::Refused)
    }
}
