//! Razer's mice.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, DPI, Dial, State};
use afla_core::razer::*;

use super::{Speaks, maybe};
use crate::hid::{Open, Part, Trouble};

pub struct Link {
    open: Open,
    id: u8,
    name: String,
    has_battery: bool,
}

/// The first Razer device that says its DPI: a keyboard has none.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut asleep = false;
    let known = (parts.iter())
        .filter(|part| part.vendor == VENDOR && usize::from(part.lengths.feature) == REPORT);
    for part in known {
        // Windows keeps a mouse for itself, but lets these packets through.
        let Ok(open) = part.open_shared() else {
            continue;
        };
        for id in IDS {
            let sent = ask_dpi(id);
            match open.ask(&sent, |heard| answer(&sent, heard)) {
                Ok(_) => {
                    let mut link = Link {
                        name: open.names().0,
                        open,
                        id,
                        has_battery: false,
                    };
                    // One without a battery either refuses or says zero.
                    link.has_battery = (link.say(ask_battery(id)))
                        .is_ok_and(|heard| told_battery(&heard, None).percent > 0);
                    return Some(Ok(link));
                }
                Err(Trouble::Asleep) => asleep = true,
                Err(_) => {}
            }
        }
    }
    asleep.then_some(Err(Trouble::Asleep))
}

impl Link {
    fn say(&self, sent: Report) -> Result<Report, Trouble> {
        self.open.ask(&sent, |heard| answer(&sent, heard))
    }

    /// The polling rate and the way this mouse says it.
    fn rate(&self) -> Result<Option<(Rates, u16)>, Trouble> {
        for way in [Rates::Fast, Rates::Usual] {
            let heard = maybe(self.say(way.ask(self.id)))?;
            if let Some(rate) = heard.and_then(|heard| way.told(&heard)) {
                return Ok(Some((way, rate)));
            }
        }
        Ok(None)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        if !self.has_battery {
            return Ok(None);
        }
        let charging = maybe(self.say(ask_charging(self.id)))?;
        let level = maybe(self.say(ask_battery(self.id)))?;
        Ok(level.map(|level| told_battery(&level, charging.as_ref())))
    }

    fn read(&self) -> Result<State, Trouble> {
        let battery = self.battery()?;
        let dpi = told_dpi(&self.say(ask_dpi(self.id))?);
        let rate = self.rate()?;
        let stage = dpi.map(|_| (Dial::Stage, 1));
        let dials = rate.map(|(_, rate)| (Dial::Rate, rate));
        Ok(State {
            name: self.name.clone(),
            on_cable: battery.is_none(),
            battery,
            profile: 1,
            dials: stage.into_iter().chain(dials).collect(),
            stages: dpi.into_iter().collect(),
            choices: rate
                .map(|(way, _)| (Dial::Rate, way.all()))
                .into_iter()
                .collect(),
            dpi: DPI,
            most_stages: 1,
            ..Default::default()
        })
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        match change {
            Change::Dial(Dial::Rate, rate) => {
                let (way, _) = self.rate()?.ok_or(Trouble::Refused)?;
                let all = way.tell(self.id, *rate).ok_or(Trouble::Refused)?;
                for (turn, sent) in all.into_iter().enumerate() {
                    let heard = self.say(sent);
                    // Not every mouse wants the second one.
                    if turn == 0 {
                        heard?;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Ok(())
            }
            Change::Stages(stages) => match stages[..] {
                [dpi] => self.say(tell_dpi(self.id, dpi)).map(|_| ()),
                _ => Err(Trouble::Refused),
            },
            _ => Err(Trouble::Refused),
        }
    }
}
