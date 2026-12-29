//! ROCCAT's Kone XP on its cable.

use std::time::Duration;

use afla_core::kone_xp::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

pub struct Link {
    open: Open,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let part = parts.iter().find(|part| {
        (part.vendor, part.product, part.usage) == (VENDOR, PRODUCT, USAGE)
            && usize::from(part.lengths.feature) == LONGEST
    })?;
    Some(part.open().map(|open| Link { open }))
}

impl Link {
    fn hear(&self, number: u8) -> Result<[u8; LONGEST], Trouble> {
        let mut report = [0; LONGEST];
        report[0] = number;
        self.open.get(&mut report)?;
        Ok(report)
    }

    /// Windows wants a packet as long as the longest report.
    fn send(&self, packet: &[u8]) -> Result<(), Trouble> {
        let mut report = [0; LONGEST];
        report[..packet.len()].copy_from_slice(packet);
        self.open.tell(&report)
    }

    /// The mouse answers `select` and each write when it is ready.
    fn wait(&self) -> Result<(), Trouble> {
        const TRIES: u32 = 20;
        for _ in 0..TRIES {
            std::thread::sleep(Duration::from_millis(150));
            match selected(&self.hear(SELECT)?) {
                Some(true) => return Ok(()),
                Some(false) => {}
                None => return Err(Trouble::Refused),
            }
        }
        Err(Trouble::Failed("no answer".into()))
    }

    fn settings(&self) -> Result<Settings, Trouble> {
        let failed = || Trouble::Failed("the mouse says settings that make no sense".into());
        let profile = profile(&self.hear(PROFILE)?).ok_or_else(failed)?;
        self.send(&select(profile))?;
        self.wait()?;
        settings(profile, &self.hear(SETTINGS)?).ok_or_else(failed)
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
        state(&self.settings()?).ok_or(Trouble::Refused)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let now = self.settings()?;
        if now[2] != profile {
            return Err(Trouble::Refused);
        }
        let report = tell(change, &now).ok_or(Trouble::Refused)?;
        self.send(&report)?;
        self.wait()
    }
}
