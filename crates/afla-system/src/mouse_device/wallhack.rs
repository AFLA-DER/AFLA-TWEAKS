//! WALLHACK's M-001.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, State};
use afla_core::wallhack::*;

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(1000);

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

impl Speaks for Link {
    fn name(&self) -> &str {
        NAME
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(None)
    }

    fn read(&self) -> Result<State, Trouble> {
        let mut bytes = [None; KEPT.len()];
        for (byte, (_, at, _)) in bytes.iter_mut().zip(KEPT) {
            *byte = Some((self.talk).ask(&ask(at), WITHIN, |heard| answer(at, heard))?);
        }
        Ok(state(bytes))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let now = self.read()?;
        // Only what the mouse says it has.
        let has = matches!(change, Change::Dial(dial, _) if now.dials.contains_key(dial));
        if now.profile != profile || !has {
            return Err(Trouble::Refused);
        }
        let packet = tell(change).ok_or(Trouble::Refused)?;
        self.talk.tell(&packet, WITHIN)
    }
}
