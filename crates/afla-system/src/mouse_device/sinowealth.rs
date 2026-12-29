//! AULA SC380 Pro, LEOBOG GM3 and Royal Kludge M30.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, State};
use afla_core::sinowealth::*;

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

/// The mouse needs this long to keep a whole block.
const KEEPING: Duration = Duration::from_millis(250);

pub struct Link {
    open: Open,
    mouse: Mouse,
}

/// The one on its cable before the receiver; only one that says who it is.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| {
            part.vendor == VENDOR
                && [CABLE, RECEIVER].contains(&part.product)
                && part.usage == USAGE
                && usize::from(part.lengths.feature) == FRAME
        })
        .collect();
    known.sort_by_key(|part| part.product);
    known.into_iter().find_map(|part| {
        let open = part.open().ok()?;
        let asked = ask_signature();
        let heard = say(&open, &asked).ok()?;
        let mouse = told_signature(part.product, &heard)?;
        Some(Ok(Link { open, mouse }))
    })
}

fn say(open: &Open, asked: &Frame) -> Result<Frame, Trouble> {
    open.ask(asked, |heard| answer(asked, heard))
}

impl Link {
    fn block(&self) -> Result<Block, Trouble> {
        let receiver = !self.mouse.on_cable;
        // Only the two with a battery say whether they are awake.
        if receiver && self.mouse.model.battery && !told_link(&say(&self.open, &ask_link())?) {
            return Err(Trouble::Asleep);
        }
        let heard = say(&self.open, &ask_block()).ok();
        heard
            .and_then(|reply| self.mouse.told_block(&reply))
            .ok_or(if receiver {
                Trouble::Asleep
            } else {
                Trouble::Failed("no settings".into())
            })
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        self.mouse.model.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        if !self.mouse.model.battery {
            return Ok(None);
        }
        Ok(told_battery(&say(&self.open, &ask_battery())?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let block = self.block()?;
        Ok(self.mouse.state(&block, self.battery()?))
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        let block = self.block()?;
        let new = self.mouse.tell(change, &block).ok_or(Trouble::Refused)?;
        self.open.tell(&write_block(&new))?;
        std::thread::sleep(KEEPING);
        Ok(())
    }
}
