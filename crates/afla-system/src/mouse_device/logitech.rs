//! Logitech's mice, on a cable or behind a receiver.

use std::time::Duration;

use afla_core::logitech::*;
use afla_core::mouse::{Battery, Change, Dial, State};

use super::{Speaks, maybe};
use crate::hid::{Part, Talk, Trouble};

/// The parts that take these messages: of a receiver, or of a mouse alone.
const PAGES: [u16; 2] = [0xff00, 0xff43];

pub struct Link {
    talk: Talk,
    device: u8,
    name: String,
    /// The places of the abilities this mouse has.
    battery: Option<(u16, u8)>,
    dpi: Option<(u16, u8)>,
    rate: Option<(u16, u8)>,
    onboard: Option<u8>,
}

/// The first Logitech mouse that answers.
pub fn connect(parts: &[Part]) -> Option<Link> {
    let known = parts.iter().filter(|part| {
        part.vendor == VENDOR
            && PAGES.contains(&part.usage.0)
            && usize::from(part.lengths.input) == MESSAGE
            && usize::from(part.lengths.output) == MESSAGE
    });
    known.into_iter().find_map(|part| {
        [DIRECT, 1, 2, 3, 4, 5, 6]
            .into_iter()
            .find_map(|device| Link::new(part.talk().ok()?, device))
    })
}

impl Link {
    fn new(talk: Talk, device: u8) -> Option<Link> {
        let mut link = Link {
            talk,
            device,
            name: String::new(),
            battery: None,
            dpi: None,
            rate: None,
            onboard: None,
        };
        let name = link.place(NAME).ok()??;
        if link.say(name, 2, &[]).ok()?[0] != MOUSE {
            return None;
        }
        let len = usize::from(link.say(name, 0, &[]).ok()?[0]);
        let mut letters = Vec::new();
        while letters.len() < len {
            letters.extend(link.say(name, 1, &[letters.len() as u8]).ok()?);
        }
        link.name = String::from_utf8_lossy(&letters[..len]).trim().to_string();
        let first = |all: [u16; 2]| {
            all.into_iter()
                .find_map(|one| Some((one, link.place(one).ok()??)))
        };
        let battery = first([BATTERY_NEW, BATTERY]);
        let dpi = first([DPI, DPI_NEW]);
        let rate = first([RATE_NEW, RATE]);
        let onboard = link.place(ONBOARD).ok()?;
        Some(Link {
            battery,
            dpi,
            rate,
            onboard,
            ..link
        })
    }

    fn say(&self, place: u8, function: u8, rest: &[u8]) -> Result<Told, Trouble> {
        const WITHIN: Duration = Duration::from_millis(250);
        let sent = message(self.device, place, function, rest);
        self.talk
            .ask(&sent, WITHIN, |heard| answer(&sent, heard))?
            .map_err(|_| Trouble::Refused)
    }

    /// Where the mouse keeps an ability.
    fn place(&self, ability: u16) -> Result<Option<u8>, Trouble> {
        let told = maybe(self.say(0, 0, &ability.to_be_bytes()))?;
        Ok(told.map(|told| told[0]).filter(|place| *place != 0))
    }

    /// The DPI in use, across and up, and the lift-off to say again with it.
    fn dpi(&self) -> Result<Option<([u16; 2], u8)>, Trouble> {
        let Some((which, place)) = self.dpi else {
            return Ok(None);
        };
        let new = which == DPI_NEW;
        let told = self.say(place, if new { 5 } else { 2 }, &[0])?;
        let number = |at: usize| u16::from_be_bytes([told[at], told[at + 1]]);
        // Zero stands for the usual value, which comes right after.
        let one = |at| {
            Some(number(at))
                .filter(|dpi| *dpi != 0)
                .unwrap_or(number(at + 2))
        };
        let x = one(1);
        let y = if new { one(5) } else { x };
        Ok((x != 0).then_some(([x, if y == 0 { x } else { y }], told[9])))
    }

    fn range(&self) -> Result<Option<(u16, u16)>, Trouble> {
        const PAGES: u8 = 8;
        let Some((which, place)) = self.dpi else {
            return Ok(None);
        };
        if which == DPI {
            return Ok(range(&numbers(&self.say(place, 1, &[0])?[1..])));
        }
        // A number can start on a page and end on the next.
        let mut list = Vec::new();
        for page in 0..PAGES {
            list.extend(&self.say(place, 2, &[0, 0, page])?[3..]);
            if list.ends_with(&[0, 0]) {
                break;
            }
        }
        Ok(range(&numbers(&list)))
    }

    /// The mouse follows the settings it keeps inside, and refuses others.
    fn is_locked(&self) -> Result<bool, Trouble> {
        const ONBOARD_MODE: u8 = 1;
        let Some(place) = self.onboard else {
            return Ok(false);
        };
        let told = maybe(self.say(place, 2, &[]))?;
        Ok(told.is_some_and(|told| told[0] == ONBOARD_MODE))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let Some((which, place)) = self.battery else {
            return Ok(None);
        };
        let function = u8::from(which == BATTERY_NEW);
        let told = maybe(self.say(place, function, &[]))?;
        Ok(told.and_then(|told| told_battery(which, &told)))
    }

    fn read(&self) -> Result<State, Trouble> {
        let mut dials = std::collections::BTreeMap::new();
        let mut all = Vec::new();
        if let Some((which, place)) = self.rate {
            let new = u8::from(which == RATE_NEW);
            all = rates(which, &self.say(place, new, &[])?);
            let now = told_rate(which, &self.say(place, 1 + new, &[])?);
            dials.extend(now.map(|rate| (Dial::Rate, rate)));
        }
        let dpi = self.dpi()?.map(|(dpi, _)| dpi);
        dials.extend(dpi.map(|_| (Dial::Stage, 1)));
        Ok(State {
            name: self.name.clone(),
            on_cable: self.device == DIRECT,
            battery: self.battery()?,
            profile: 1,
            dials,
            stages: dpi.into_iter().collect(),
            choices: [(Dial::Rate, all)].into(),
            dpi: self.range()?.unwrap_or(afla_core::mouse::DPI),
            most_stages: 1,
            locked: self.is_locked()?,
            ..Default::default()
        })
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        if self.is_locked()? {
            return Err(Trouble::Refused);
        }
        match (change, self.rate, self.dpi) {
            (Change::Dial(Dial::Rate, value), Some((which, place)), _) => {
                let byte = rate(which, *value).ok_or(Trouble::Refused)?;
                let function = if which == RATE_NEW { 3 } else { 2 };
                self.say(place, function, &[byte])?;
            }
            (Change::Stages(stages), _, Some((which, place))) => {
                let [[x, y]] = stages[..] else {
                    return Err(Trouble::Refused);
                };
                let ([a, b], [c, d]) = (x.to_be_bytes(), y.to_be_bytes());
                if which == DPI {
                    self.say(place, 3, &[0, a, b])?;
                } else {
                    let lift = self.dpi()?.map_or(0, |(_, lift)| lift);
                    self.say(place, 6, &[0, a, b, c, d, lift])?;
                }
            }
            _ => return Err(Trouble::Refused),
        }
        Ok(())
    }
}
