//! Redragon M690 PRO and M910-KS.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, State};
use afla_core::redragon_m690::*;

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

/// Between a command and the reading of its answer.
const ASKING: Duration = Duration::from_millis(60);
/// Between a read that failed and the next, or after a block is written.
const SETTLING: Duration = Duration::from_millis(200);
const TRIES: usize = 3;

pub struct Link {
    open: Open,
    model: Model,
    on_cable: bool,
}

/// The one on its cable before the receiver; only one that says who it is.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| {
            is_known(part.vendor, part.product)
                && part.usage == USAGE
                && usize::from(part.lengths.feature) == FRAME
        })
        .collect();
    known.sort_by_key(|part| part.product);
    known.into_iter().find_map(|part| {
        let open = part.open().ok()?;
        let model = told_identity(&short(&open, &ask_identity()).ok()?)?;
        let on_cable = part.product == CABLE;
        Some(Ok(Link {
            open,
            model,
            on_cable,
        }))
    })
}

fn short(open: &Open, command: &Frame) -> Result<[u8; COMMAND], Trouble> {
    open.tell(command)?;
    std::thread::sleep(ASKING);
    open.page(COMMAND_REPORT)
}

impl Link {
    /// Sends the command that readies a block until the block is that one.
    fn block<T>(
        &self,
        command: &Frame,
        told: fn(&Frame, &Frame) -> Option<T>,
    ) -> Result<T, Trouble> {
        for _ in 0..TRIES {
            self.open.tell(command)?;
            std::thread::sleep(ASKING);
            let heard = self.open.page(BLOCK_REPORT).ok();
            if let Some(block) = heard.and_then(|heard| told(command, &heard)) {
                return Ok(block);
            }
            std::thread::sleep(SETTLING);
        }
        Err(Trouble::Failed("no settings".into()))
    }

    fn settings(&self) -> Result<Settings, Trouble> {
        if !self.on_cable && told_link(&short(&self.open, &ask_link())?) != Some(true) {
            return Err(Trouble::Asleep);
        }
        self.block(&ask_settings(self.on_cable), told_settings)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        self.model.name()
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(told_battery(&short(&self.open, &ask_status())?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let settings = self.settings()?;
        let battery = self.battery()?;
        Ok(state(self.model, &settings, self.on_cable, battery))
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        let now = self.settings()?;
        let new = tell(self.model, change, &now).ok_or(Trouble::Refused)?;
        let buttons = self.block(&ask_buttons(self.on_cable), told_buttons)?;
        for frame in writes(self.model, &new, &buttons) {
            self.open.tell(&frame)?;
            std::thread::sleep(SETTLING);
        }
        Ok(())
    }
}
