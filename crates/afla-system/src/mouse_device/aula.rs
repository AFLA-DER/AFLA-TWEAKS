//! AULA SC590 Pro.

use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use afla_core::aula::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

/// The mouse needs this long to keep what it was told.
const KEEPING: Duration = Duration::from_millis(240);
/// Between one look for the answer and the next.
const THINKING: Duration = Duration::from_millis(30);

pub struct Link {
    open: Open,
    on_cable: bool,
    /// Each packet has a number, which comes back.
    number: AtomicU8,
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let part = (parts.iter())
        .filter(|part| {
            is_known(part.vendor, part.product)
                && part.usage == USAGE
                && usize::from(part.lengths.feature) == FRAME
        })
        .min_by_key(|part| part.product)?;
    let link = part.open().map(|open| Link {
        open,
        on_cable: part.product == CABLE,
        number: AtomicU8::new(0),
    });
    Some(link)
}

impl Link {
    fn say(&self, make: fn(u8) -> Frame) -> Result<Frame, Trouble> {
        let number = self.number.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let asked = make(number);
        // It takes up to a fifth of a second to have the answer ready.
        let heard = (self.open).ask_every(&asked, THINKING, |heard| answer(&asked, heard));
        heard.map_err(|trouble| match trouble {
            Trouble::Failed(_) if !self.on_cable => Trouble::Asleep,
            other => other,
        })
    }

    fn heard(&self) -> Result<Heard, Trouble> {
        Ok(Heard {
            status: self.say(ask_status)?,
            rate: self.say(ask_rate)?,
            dpi: self.say(ask_dpi)?,
        })
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        "SC590 Pro"
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(Heard::battery(&self.say(ask_status)?))
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.heard()?.state(self.on_cable))
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        let heard = self.heard()?;
        let number = self.number.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let packet = heard.tell(change, number).ok_or(Trouble::Refused)?;
        self.open.tell(&packet)?;
        std::thread::sleep(KEEPING);
        Ok(())
    }
}
