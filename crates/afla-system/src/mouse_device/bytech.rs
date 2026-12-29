//! IPI Float 88.

use std::time::Duration;

use afla_core::bytech::*;
use afla_core::mouse::{Battery, Change, State};

use super::{Speaks, maybe};
use crate::hid::{Open, Part, Trouble};

/// The mouse needs this long to keep what it was told.
const KEEPING: Duration = Duration::from_millis(100);
/// Between one look for the answer and the next.
const THINKING: Duration = Duration::from_millis(30);

pub struct Link {
    open: Open,
    on_cable: bool,
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let part = (parts.iter())
        .filter(|part| {
            is_known(part.vendor, part.product)
                && part.usage == USAGE
                && usize::from(part.lengths.feature) == FRAME
        })
        .max_by_key(|part| part.product)?;
    let on_cable = part.product == CABLE;
    Some(part.open().map(|open| Link { open, on_cable }))
}

impl Link {
    fn say(&self, asked: Frame) -> Result<Frame, Trouble> {
        let heard = (self.open).ask_every(&asked, THINKING, |heard| answer(&asked, heard));
        heard.map_err(|trouble| match trouble {
            Trouble::Failed(_) if !self.on_cable => Trouble::Asleep,
            other => other,
        })
    }

    fn settings(&self) -> Result<Settings, Trouble> {
        let reply = self.say(ask_settings())?;
        Settings::told(&reply).ok_or_else(|| Trouble::Failed("unreadable settings".into()))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        "IPI Float 88"
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(maybe(self.say(ask_battery()))?.and_then(|reply| told_battery(&reply)))
    }

    fn read(&self) -> Result<State, Trouble> {
        let settings = self.settings()?;
        Ok(settings.state(self.on_cable, self.battery()?))
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        let packet = self.settings()?.tell(change, self.on_cable);
        self.open.tell(&packet.ok_or(Trouble::Refused)?)?;
        std::thread::sleep(KEEPING);
        Ok(())
    }
}
