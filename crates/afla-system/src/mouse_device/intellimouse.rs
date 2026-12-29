//! Microsoft's Pro IntelliMouse.

use std::time::Duration;

use afla_core::intellimouse::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

pub struct Link {
    open: Open,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let part = parts.iter().find(|part| {
        (part.vendor, part.product, part.usage) == (VENDOR, PRODUCT, USAGE)
            && usize::from(part.lengths.feature) == LENGTH
    })?;
    Some(part.open().map(|open| Link { open }))
}

impl Link {
    fn say(&self, what: u8) -> Result<[u8; 2], Trouble> {
        const TRIES: u32 = 20;
        self.open.tell(&ask(what))?;
        let mut last = Trouble::Failed("no answer".into());
        for _ in 0..TRIES {
            std::thread::sleep(Duration::from_millis(50));
            let mut report = [0; LENGTH];
            report[0] = ANSWER;
            match self.open.get(&mut report) {
                Ok(()) => {
                    if let Some(value) = answer(what, &report) {
                        return Ok(value);
                    }
                }
                Err(trouble) => last = trouble,
            }
        }
        Err(last)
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
        let dpi = self.say(DPI_READ)?;
        state(dpi, self.say(RATE_READ)?[0], self.say(LIFT_READ)?[0]).ok_or(Trouble::Refused)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let now = self.read()?;
        if now.profile != profile {
            return Err(Trouble::Refused);
        }
        self.open
            .tell(&tell(change, &now).ok_or(Trouble::Refused)?)?;
        // The mouse takes a moment to save.
        std::thread::sleep(Duration::from_millis(250));
        Ok(())
    }
}
