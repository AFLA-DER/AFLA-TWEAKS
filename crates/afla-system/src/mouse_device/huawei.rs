//! HUAWEI's Wireless Mouse GT.

use std::time::Duration;

use afla_core::huawei::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(800);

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
        let heard = (self.talk).ask(packet, WITHIN, |heard| answer(packet, heard))?;
        heard.map_err(|()| Trouble::Refused)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        NAME
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(battery(&self.say(&ask_battery())?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let info = self.say(&ask_info())?;
        state(&info, self.battery()?).ok_or(Trouble::Refused)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let now = self.read()?;
        if now.profile != profile {
            return Err(Trouble::Refused);
        }
        for packet in tell(change, &now).ok_or(Trouble::Refused)? {
            self.say(&packet)?;
        }
        Ok(())
    }
}
