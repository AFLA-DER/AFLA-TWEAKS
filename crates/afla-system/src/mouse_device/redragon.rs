//! Redragon's mice on Holtek's chip.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, State};
use afla_core::redragon::*;

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

/// The mouse loses packets that follow each other too closely.
const BETWEEN: Duration = Duration::from_millis(30);

pub struct Link {
    open: Open,
    model: &'static Model,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let (part, model) = parts.iter().find_map(|part| {
        let fits = part.usage == USAGE && usize::from(part.lengths.feature) == FRAME;
        Some((part, find(part.vendor, part.product).filter(|_| fits)?))
    })?;
    Some(part.open().map(|open| Link { open, model }))
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        let say = |asked: &Frame| (self.open).ask(asked, |heard| self.model.answer(asked, heard));
        (self.model.memory(say)?).ok_or_else(|| Trouble::Failed("unknown profile".into()))
    }

    fn send(&self, packet: &Frame) -> Result<(), Trouble> {
        let sent = self.open.tell(packet);
        std::thread::sleep(BETWEEN);
        sent
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        self.model.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(None)
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.model.state(&self.memory()?))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if memory.profile + 1 != profile {
            return Err(Trouble::Refused);
        }
        let writes = (self.model.tell(change, &memory)).ok_or(Trouble::Refused)?;
        if writes.is_empty() {
            return Ok(());
        }
        let packets = session(&writes);
        let sent = packets[..packets.len() - 1]
            .iter()
            .try_for_each(|packet| self.send(packet));
        // Closed whatever happened: a session left open hangs the mouse.
        let closed = self.send(&close());
        sent.and(closed)
    }
}
