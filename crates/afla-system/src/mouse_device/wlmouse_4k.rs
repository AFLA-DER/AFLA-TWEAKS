//! WLMouse's Beast X 4K, on its receiver.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, State};
use afla_core::wlmouse_4k::*;

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

pub struct Link {
    talk: Talk,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == LENGTH;
    let part = (parts.iter())
        .filter(|part| (part.vendor, part.product) == (VENDOR, PRODUCT))
        .filter(|part| part.usage.0 >= 0xff00)
        .find(|part| long(part.lengths.output) && long(part.lengths.input))?;
    Some(part.talk().map(|talk| Link { talk }))
}

impl Link {
    fn say(&self, packet: &Packet) -> Result<Vec<u8>, Trouble> {
        const WITHIN: Duration = Duration::from_millis(500);
        let heard = (self.talk).ask(&packet.report, WITHIN, |heard| packet.answer(heard))?;
        heard.map(Vec::from).map_err(|()| Trouble::Refused)
    }

    /// The set in use and its settings.
    fn block(&self) -> Result<(u8, Block), Trouble> {
        let profile = self.say(&ask_profile())?.first().copied();
        let profile = profile.filter(|one| *one < 8).ok_or(Trouble::Refused)?;
        let mut all = Vec::new();
        for packet in ask_block(profile) {
            all.extend(self.say(&packet)?);
        }
        let block = all.first_chunk::<BLOCK>().copied();
        let block = block.filter(fits).ok_or(Trouble::Asleep)?;
        Ok((profile, block))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        "WLMouse Beast X 4K"
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(None)
    }

    fn read(&self) -> Result<State, Trouble> {
        let (profile, block) = self.block()?;
        Ok(state(profile, &block))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let (now, block) = self.block()?;
        if now + 1 != profile {
            return Err(Trouble::Refused);
        }
        let mut packets = tell(change, now, &block).ok_or(Trouble::Refused)?;
        // The end is said even when something in the middle failed.
        let end = packets.pop().ok_or(Trouble::Refused)?;
        let done = packets.iter().try_for_each(|one| self.say(one).map(drop));
        let ended = self.say(&end);
        done?;
        ended.map(drop)
    }
}
