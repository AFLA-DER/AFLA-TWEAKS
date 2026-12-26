//! The settings inside the mouse: reading them and changing them, each one
//! read again to see that the mouse has kept it.

use std::time::Duration;

use afla_core::mouse::*;

use crate::hid::{self, Open, Trouble};

pub struct Link {
    open: Open,
    model: Model,
    on_cable: bool,
}

/// The mouse of this PC that the app knows, if there is one; the one on its
/// cable before the others.
pub fn connect() -> Option<Result<Link, Trouble>> {
    let known = hid::parts().into_iter().filter(|part| part.usage == USAGE);
    let (part, model, on_cable) = known
        .filter_map(|part| {
            let (model, on_cable) = Model::find(part.vendor, part.product)?;
            Some((part, model, on_cable))
        })
        .max_by_key(|(_, _, on_cable)| *on_cable)?;
    Some(part.open().map(|open| Link {
        open,
        model,
        on_cable,
    }))
}

impl Link {
    pub fn name(&self) -> &'static str {
        self.model.name
    }

    fn say(&self, packet: &Packet) -> Result<[u8; REPLY], Trouble> {
        const TRIES: usize = 3;
        let mut heard = self.open.say(packet);
        for _ in 1..TRIES {
            if heard != Err(Trouble::Asleep) {
                break;
            }
            std::thread::sleep(Duration::from_millis(60));
            heard = self.open.say(packet);
        }
        heard
    }

    pub fn battery(&self) -> Result<Option<Battery>, Trouble> {
        self.say(&ask_battery()).map(|reply| told_battery(&reply))
    }

    /// Everything the mouse says; what it refuses is left out.
    pub fn read(&self) -> Result<State, Trouble> {
        let maybe = |heard: Result<[u8; REPLY], Trouble>| match heard {
            Ok(reply) => Ok(Some(reply)),
            Err(Trouble::Refused) => Ok(None),
            Err(trouble) => Err(trouble),
        };
        let battery = self.battery()?;
        let profile = maybe(self.say(&ask_profile()))?
            .and_then(|reply| told_profile(&reply))
            .unwrap_or(1);
        let mut dials = std::collections::BTreeMap::new();
        for dial in Dial::ALL {
            let reply = maybe(self.say(&ask(dial, profile)))?;
            if let Some(value) = reply.and_then(|reply| told(dial, &reply)) {
                dials.insert(dial, value);
            }
        }
        let stages = maybe(self.say(&ask_stages(profile)))?;
        let colors = maybe(self.say(&ask_colors(profile)))?;
        Ok(State {
            name: self.model.name,
            tried: self.model.tried,
            on_cable: self.on_cable,
            battery,
            profile,
            dials,
            stages: stages
                .and_then(|reply| told_stages(&reply))
                .unwrap_or_default(),
            colors: colors.map(|reply| told_colors(&reply)),
        })
    }

    /// Changes one thing in the set `profile` and looks whether it stayed.
    pub fn change(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let packet = change.packet(profile).ok_or(Trouble::Refused)?;
        self.say(&packet)?;
        // The mouse needs a moment to write it down.
        std::thread::sleep(Duration::from_millis(30));
        let kept = self.say(&change.check(profile))?;
        if change.is_kept(&kept) {
            Ok(())
        } else {
            Err(Trouble::Failed("the mouse kept another value".into()))
        }
    }
}
