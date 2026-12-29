//! Redgear's X13 Pro.

use afla_core::mouse::{Battery, Change, State};
use afla_core::redgear::*;

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

pub struct Link {
    open: Open,
}

pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let part = parts.iter().find(|part| {
        (part.vendor, part.product, part.usage) == (VENDOR, PRODUCT, USAGE)
            && usize::from(part.lengths.feature) == size_of::<Memory>()
    })?;
    Some(part.open().map(|open| Link { open }))
}

impl Speaks for Link {
    fn name(&self) -> &str {
        NAME
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(None)
    }

    fn read(&self) -> Result<State, Trouble> {
        state(&self.open.page(REPORT)?).ok_or(Trouble::Refused)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let now = self.open.page(REPORT)?;
        let state = state(&now).ok_or(Trouble::Refused)?;
        let after = tell(&now, change).ok_or(Trouble::Refused)?;
        if state.profile != profile {
            return Err(Trouble::Refused);
        }
        self.open.tell(&after)
    }
}
