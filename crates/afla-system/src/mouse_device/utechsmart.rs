//! UtechSmart Venus MMO.

use std::time::Duration;

use afla_core::mouse::{Answer, Battery, Change, State};
use afla_core::redragon::{FRAME, Frame};
use afla_core::utechsmart::*;

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

const BETWEEN: Duration = Duration::from_millis(10);
/// Around a session the mouse needs longer.
const SESSION: Duration = Duration::from_millis(100);

pub struct Link {
    open: Open,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let part = parts.iter().find(|part| {
        (part.vendor, part.product) == (VENDOR, PRODUCT)
            && part.usage == USAGE
            && usize::from(part.lengths.feature) == PART
    })?;
    Some(part.open().map(|open| Link { open }))
}

/// A packet as long as the part wants it.
fn padded(packet: &Frame) -> [u8; PART] {
    let mut all = [0; PART];
    all[..FRAME].copy_from_slice(packet);
    all
}

fn short(long: &[u8; PART]) -> Frame {
    let mut all = [0; FRAME];
    all.copy_from_slice(&long[..FRAME]);
    all
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        let say = |asked: &Frame| {
            let heard =
                (self.open).ask(&padded(asked), |heard| match answer(asked, &short(heard)) {
                    Answer::Yes => Answer::Yes,
                    _ => Answer::Other,
                });
            heard.map(|long| short(&long))
        };
        (memory(say)?).ok_or_else(|| Trouble::Failed("unknown profile".into()))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        "Venus MMO"
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(None)
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(state(&self.memory()?))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if memory.profile + 1 != profile {
            return Err(Trouble::Refused);
        }
        let packets = tell(change, &memory).ok_or(Trouble::Refused)?;
        // A session's last packet is sent even when one before it fails.
        let session = packets.len() > 1 && packets[0][1] == 0xf5;
        let (first, last) = packets.split_at(packets.len() - usize::from(session));
        let send = |packet: &Frame| {
            let sent = self.open.tell(&padded(packet));
            std::thread::sleep(if session { SESSION } else { BETWEEN });
            sent
        };
        let sent = first.iter().try_for_each(send);
        let closed = last.iter().try_for_each(send);
        sent.and(closed)
    }
}
