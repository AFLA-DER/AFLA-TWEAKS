//! Attack Shark, Lamzu, WLMouse and the others that speak as they do.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, Dial, State};
use afla_core::xvi::*;

use super::{Speaks, WRITING, maybe};
use crate::hid::{Open, Part, Trouble};

pub struct Link {
    open: Open,
    mouse: Mouse,
    name: String,
}

/// The one on its cable before the others.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| part.usage.0 >= 0xff00 && usize::from(part.lengths.feature) == REPLY)
        .filter_map(|part| Some((part, find(part.vendor, part.product)?)))
        .collect();
    known.sort_by_key(|(part, found)| {
        let on_cable = matches!(found, Found::Mouse(mouse) if mouse.on_cable);
        (!on_cable, part.usage != USAGE)
    });
    known.into_iter().find_map(|(part, found)| {
        let open = match part.open() {
            Ok(open) => open,
            Err(trouble) => return Some(Err(trouble)),
        };
        let mouse = match found {
            Found::Mouse(mouse) => mouse,
            Found::Shared(fastest) => {
                let asked = ask_paired();
                let heard = say(&open, &asked).ok()?;
                told_paired(part.vendor, fastest, &asked, &heard)?
            }
        };
        let name = mouse.name();
        Some(Ok(Link { open, mouse, name }))
    })
}

fn say(open: &Open, packet: &Packet) -> Result<Reply, Trouble> {
    const TRIES: usize = 3;
    let ask = || open.ask(&packet.report(), |heard| packet.answer(heard));
    let mut heard = ask();
    for _ in 1..TRIES {
        if heard != Err(Trouble::Asleep) {
            break;
        }
        std::thread::sleep(Duration::from_millis(60));
        heard = ask();
    }
    heard
}

impl Link {
    fn say(&self, packet: &Packet) -> Result<Reply, Trouble> {
        say(&self.open, packet)
    }

    /// `None` for what this mouse doesn't have.
    fn hear(&self, packet: Option<Packet>) -> Result<Option<(Packet, Reply)>, Trouble> {
        let Some(packet) = packet else {
            return Ok(None);
        };
        Ok(maybe(self.say(&packet))?.map(|reply| (packet, reply)))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let heard = self.say(&self.mouse.ask_battery())?;
        Ok(self.mouse.told_battery(&heard))
    }

    fn read(&self) -> Result<State, Trouble> {
        let mouse = &self.mouse;
        let battery = self.battery()?;
        let profile = self
            .hear(mouse.ask_profile())?
            .and_then(|(_, reply)| told_profile(&reply))
            .unwrap_or(1);
        let mut dials = std::collections::BTreeMap::new();
        for dial in Dial::ALL {
            let heard = self.hear(mouse.ask(dial, profile))?;
            if let Some(value) = heard.and_then(|(asked, reply)| mouse.told(dial, &asked, &reply)) {
                dials.insert(dial, value);
            }
        }
        let stages = maybe(self.say(&mouse.ask_stages(profile)))?;
        let colors = self.hear(mouse.ask_colors(profile))?;
        Ok(State {
            name: self.name.clone(),
            tried: mouse.model.tried,
            on_cable: mouse.on_cable,
            battery,
            profile,
            dials,
            stages: stages
                .and_then(|reply| mouse.told_stages(&reply))
                .unwrap_or_default(),
            colors: colors.map(|(_, reply)| Mouse::told_colors(&reply)),
            choices: mouse.all_choices(),
            dpi: mouse.dpi(),
            dpi_step: mouse.dpi_step(),
            most_stages: mouse.model.stages,
            ..Default::default()
        })
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let was = match self.mouse.before(change, profile) {
            Some(asked) => Some(self.say(&asked)?),
            None => None,
        };
        let packet = (self.mouse.tell(change, profile, was.as_ref())).ok_or(Trouble::Refused)?;
        self.say(&packet)?;
        Ok(())
    }

    /// Only what was changed is read again.
    fn has(&self, profile: u8, change: &Change) -> Result<bool, Trouble> {
        std::thread::sleep(WRITING);
        let asked = (self.mouse.check(change, profile)).ok_or(Trouble::Refused)?;
        Ok(self.mouse.is_kept(change, &asked, &self.say(&asked)?))
    }
}
