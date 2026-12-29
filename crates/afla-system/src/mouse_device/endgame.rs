//! Endgame Gear's 8K mice, on their cable.

use std::time::Duration;

use afla_core::endgame::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

pub struct Link {
    open: Open,
    model: &'static Model,
    name: String,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let (part, model) = (parts.iter())
        .filter(|part| part.vendor == VENDOR && usize::from(part.lengths.feature) == LENGTH)
        .find_map(|part| Some((part, find(part.product)?)))?;
    let name = format!("Endgame Gear {}", model.name);
    Some(part.open().map(|open| Link { open, model, name }))
}

impl Link {
    /// The settings, once the mouse has them ready.
    fn block(&self) -> Result<Block, Trouble> {
        const TRIES: u32 = 8;
        self.open.tell(&load())?;
        let mut last = Trouble::Failed("no answer".into());
        for _ in 0..TRIES {
            std::thread::sleep(Duration::from_millis(80));
            let mut block = blank();
            match self.open.get(&mut block) {
                Ok(()) if self.model.fits(&block) => return Ok(block),
                Ok(()) => {}
                Err(trouble) => last = trouble,
            }
        }
        Err(last)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(None)
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.model.state(&self.block()?))
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        let block = self.block()?;
        let report = self.model.tell(change, &block).ok_or(Trouble::Refused)?;
        self.open.tell(&report)?;
        // It takes a moment to store the block.
        std::thread::sleep(Duration::from_millis(300));
        Ok(())
    }
}
