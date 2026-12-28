//! The settings inside the mouse: reading them and changing them, each one
//! read again to see that the mouse has kept it. Three families, each with
//! its own way to speak; `Link` hides which one it is.

mod logitech;
mod razer;

use std::time::Duration;

use afla_core::mouse::*;

use crate::hid::{self, Open, Trouble};

pub enum Link {
    Shark(Shark),
    Razer(razer::Link),
    Logitech(logitech::Link),
}

/// The mouse of this PC that the app knows, if there is one.
pub fn connect() -> Option<Result<Link, Trouble>> {
    let parts = hid::parts();
    if let Some(shark) = Shark::connect(&parts) {
        return Some(shark.map(Link::Shark));
    }
    if let Some(razer) = razer::connect(&parts) {
        return Some(razer.map(Link::Razer));
    }
    logitech::connect(&parts).map(|link| Ok(Link::Logitech(link)))
}

impl Link {
    pub fn name(&self) -> &str {
        match self {
            Link::Shark(link) => link.model.name,
            Link::Razer(link) => &link.name,
            Link::Logitech(link) => &link.name,
        }
    }

    pub fn battery(&self) -> Result<Option<Battery>, Trouble> {
        match self {
            Link::Shark(link) => link.battery(),
            Link::Razer(link) => link.battery(),
            Link::Logitech(link) => link.battery(),
        }
    }

    /// Everything the mouse says; what it refuses is left out.
    pub fn read(&self) -> Result<State, Trouble> {
        match self {
            Link::Shark(link) => link.read(),
            Link::Razer(link) => link.read(),
            Link::Logitech(link) => link.read(),
        }
    }

    /// Changes one thing in the set `profile` and looks whether it stayed.
    pub fn change(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        /// The mouse needs a moment to write it down.
        const WRITING: Duration = Duration::from_millis(30);
        let kept = match self {
            Link::Shark(link) => {
                let packet = change.packet(profile).ok_or(Trouble::Refused)?;
                link.say(&packet)?;
                std::thread::sleep(WRITING);
                change.is_kept(&link.say(&change.check(profile))?)
            }
            Link::Razer(link) => {
                link.tell(change)?;
                std::thread::sleep(WRITING);
                change.before(&link.read()?).as_ref() == Some(change)
            }
            Link::Logitech(link) => {
                link.tell(change)?;
                std::thread::sleep(WRITING);
                change.before(&link.read()?).as_ref() == Some(change)
            }
        };
        if kept {
            Ok(())
        } else {
            Err(Trouble::Failed("the mouse kept another value".into()))
        }
    }
}

/// `None` for what the mouse doesn't have.
fn maybe<T>(heard: Result<T, Trouble>) -> Result<Option<T>, Trouble> {
    match heard {
        Ok(reply) => Ok(Some(reply)),
        Err(Trouble::Refused) => Ok(None),
        Err(trouble) => Err(trouble),
    }
}

pub struct Shark {
    open: Open,
    model: Model,
    on_cable: bool,
}

impl Shark {
    /// The one on its cable before the others.
    fn connect(parts: &[hid::Part]) -> Option<Result<Shark, Trouble>> {
        let known = parts.iter().filter(|part| part.usage == USAGE);
        let (part, model, on_cable) = known
            .filter_map(|part| {
                let (model, on_cable) = Model::find(part.vendor, part.product)?;
                Some((part, model, on_cable))
            })
            .max_by_key(|(_, _, on_cable)| *on_cable)?;
        Some(part.open().map(|open| Shark {
            open,
            model,
            on_cable,
        }))
    }

    fn say(&self, packet: &Packet) -> Result<[u8; REPLY], Trouble> {
        const TRIES: usize = 3;
        let ask = || {
            self.open
                .ask(&packet.report(), |heard| packet.answer(heard))
        };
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

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let battery = told_battery(&self.say(&ask_battery())?);
        // The cable gives it power, whatever it says.
        Ok(battery.map(|battery| Battery {
            charging: battery.charging || self.on_cable,
            ..battery
        }))
    }

    fn read(&self) -> Result<State, Trouble> {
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
            name: self.model.name.into(),
            tried: self.model.tried,
            on_cable: self.on_cable,
            battery,
            profile,
            dials,
            stages: stages
                .and_then(|reply| told_stages(&reply))
                .unwrap_or_default(),
            colors: colors.map(|reply| told_colors(&reply)),
            rates: rates(self.on_cable).to_vec(),
            dpi: DPI,
            most_stages: MOST_STAGES,
            locked: false,
        })
    }
}

#[cfg(test)]
mod tests {
    /// `cargo test -p afla-system mouse_device:: -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's mouse"]
    fn what_the_mouse_says() {
        let heard = super::connect().map(|link| link.and_then(|link| link.read()));
        println!("{heard:#?}");
    }
}
