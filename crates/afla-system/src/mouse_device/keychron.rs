//! Keychron's mice, on a cable or on their receiver.

use std::time::Duration;

use afla_core::keychron::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Open, Part, Talk, Trouble};

/// The "1k" packets are settings of the device, the "4k" ones reports.
enum Wire {
    One(Open),
    Four(Talk),
}

pub struct Link {
    wire: Wire,
    mouse: Mouse,
    name: String,
}

/// The one on its cable before the others.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| part.vendor == VENDOR)
        .filter_map(|part| Some((part, kind(parts, part)?)))
        .collect();
    known.sort_by_key(|(part, _)| is_receiver(part.product));
    let mut trouble = None;
    for (part, kind) in known {
        match meet(part, kind) {
            Ok(Some(link)) => return Some(Ok(link)),
            Ok(None) => {}
            Err(other) => trouble = trouble.or(Some(other)),
        }
    }
    trouble.map(Err)
}

/// The protocol of a part, where the number of the device is one we know.
fn kind(parts: &[Part], part: &Part) -> Option<Kind> {
    let lengths = part.lengths;
    let kind = if part.usage == ONE_USAGE && usize::from(lengths.feature) == ONE {
        Kind::One
    } else if part.usage == FOUR_USAGE
        && usize::from(lengths.output) == FOUR
        && usize::from(lengths.input) == FOUR
    {
        Kind::Four
    } else {
        return None;
    };
    let other = (parts.iter()).any(|one| {
        (one.vendor, one.product) == (VENDOR, part.product) && one.usage.0 == OTHER_PAGE
    });
    let ours = is_receiver(part.product) || model(kind, part.product).is_some();
    (ours && !other).then_some(kind)
}

fn say(wire: &Wire, packet: &Packet) -> Result<Body, Trouble> {
    const TRIES: usize = 3;
    let ask = || match wire {
        Wire::One(open) => {
            let report = packet.bytes().first_chunk().ok_or(Trouble::Refused)?;
            let heard = open.ask::<ONE>(report, |heard| packet.check(heard))?;
            packet.answer(&heard).ok_or(Trouble::Refused)
        }
        Wire::Four(talk) => {
            const WITHIN: Duration = Duration::from_millis(500);
            talk.ask(packet.bytes(), WITHIN, |heard| packet.answer(heard))
        }
    };
    let mut heard = ask();
    for _ in 1..TRIES {
        if heard.is_ok() {
            break;
        }
        heard = ask();
    }
    heard
}

/// `None` for a device that has no mouse the app knows. Only reads are sent.
fn meet(part: &Part, kind: Kind) -> Result<Option<Link>, Trouble> {
    let receiver = is_receiver(part.product);
    let (wire, found, link) = match kind {
        Kind::One => {
            let wire = Wire::One(part.open()?);
            let (product, link) = match say(&wire, &ask_identity()) {
                Ok(body) => told_identity(&body),
                Err(_) => return Ok(None),
            };
            let mut found = model(kind, part.product).or_else(|| model(kind, product));
            if found.is_none() && receiver {
                let list = say(&wire, &ask_list()).ok();
                found = (list.and_then(|body| told_list(&body))).and_then(|one| model(kind, one));
            }
            (wire, found, link)
        }
        Kind::Four => {
            let wire = Wire::Four(part.talk()?);
            let Ok(hello) = say(&wire, &ask_hello(false)) else {
                return Ok(None);
            };
            if is_other(&hello) {
                return Ok(None);
            }
            let found = match model(kind, part.product) {
                Some(found) => Some(found),
                None => match say(&wire, &ask_version(true)) {
                    Ok(body) => told_version(&body),
                    // The receiver answered and its mouse didn't.
                    Err(Trouble::Asleep) => return Err(Trouble::Asleep),
                    Err(_) => None,
                },
            };
            (wire, found, u8::from(receiver))
        }
    };
    Ok(found.map(|model| {
        let mouse = Mouse { model, link };
        let name = mouse.name();
        Link { wire, mouse, name }
    }))
}

impl Link {
    fn say(&self, packet: &Packet) -> Result<Body, Trouble> {
        say(&self.wire, packet)
    }

    fn settings(&self) -> Result<Body, Trouble> {
        let settings = self.say(&self.mouse.ask_settings())?;
        if self.mouse.fits(&settings) {
            Ok(settings)
        } else {
            Err(Trouble::Asleep)
        }
    }

    fn heard(&self) -> Result<(Body, State), Trouble> {
        let power = self.say(&self.mouse.ask_power())?;
        let settings = self.settings()?;
        let state = self.mouse.state(&settings, Some(&power));
        Ok((settings, state))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let power = self.say(&self.mouse.ask_power())?;
        Ok(self.mouse.battery(&power))
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.heard()?.1)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let (settings, now) = self.heard()?;
        if now.profile != profile {
            return Err(Trouble::Refused);
        }
        let packets = self.mouse.tell(change, &settings).ok_or(Trouble::Refused)?;
        for packet in packets {
            match &self.wire {
                Wire::One(open) => open.tell(packet.bytes())?,
                Wire::Four(_) => {
                    self.say(&packet)?;
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }
}
