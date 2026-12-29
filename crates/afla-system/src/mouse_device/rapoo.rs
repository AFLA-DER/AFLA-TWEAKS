//! Rapoo's MT760. It takes a packet on one handle and gives its answer only
//! when asked for it, on another.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, State};
use afla_core::rapoo::*;

use super::Speaks;
use crate::hid::{Open, Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(500);
/// How long the answer takes: longer when asked again.
const WAITS: [u64; 3] = [100, 450, 450];

pub struct Link {
    talk: Talk,
    open: Open,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == size_of::<Packet>();
    let part = parts.iter().find(|part| {
        (part.vendor, part.product, part.usage) == (VENDOR, PRODUCT, USAGE)
            && long(part.lengths.input)
            && long(part.lengths.output)
    })?;
    Some((|| {
        Ok(Link {
            talk: part.talk()?,
            open: part.open()?,
        })
    })())
}

impl Link {
    /// There is one answer for each packet, and reading takes it: a mouse not
    /// ready yet is asked again.
    fn say<T>(&self, packet: &Packet, heard: impl Fn(&[u8]) -> Option<T>) -> Result<T, Trouble> {
        for wait in WAITS {
            self.talk.tell(packet, WITHIN)?;
            std::thread::sleep(Duration::from_millis(wait));
            let mut report = [0; size_of::<Packet>()];
            report[0] = REPORT;
            if self.open.input(&mut report).is_ok()
                && let Some(value) = heard(&report)
            {
                return Ok(value);
            }
        }
        Err(Trouble::Asleep)
    }

    fn blocks(&self) -> Result<Blocks, Trouble> {
        let blocks = Blocks {
            rate: self.say(&ask_block(RATE_AT), block)?,
            dpi: self.say(&ask_block(DPI_AT), block)?,
        };
        Ok(blocks)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        NAME
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(self.say(&ask_battery(), battery).ok())
    }

    fn read(&self) -> Result<State, Trouble> {
        let blocks = self.blocks()?;
        state(&blocks, self.battery()?).ok_or(Trouble::Refused)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        if self.read()?.profile != profile {
            return Err(Trouble::Refused);
        }
        let (packet, _) = tell(change, self.blocks()?).ok_or(Trouble::Refused)?;
        // Sent once: what the mouse says next shows whether it was taken.
        self.talk.tell(&packet, WITHIN)?;
        std::thread::sleep(Duration::from_millis(450));
        let mut report = [0; size_of::<Packet>()];
        report[0] = REPORT;
        self.open.input(&mut report)?;
        if taken(&report) {
            Ok(())
        } else {
            Err(Trouble::Refused)
        }
    }
}
