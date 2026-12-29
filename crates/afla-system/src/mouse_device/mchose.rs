//! MCHOSE's mice, on a cable or on their receiver.

use std::time::{Duration, Instant};

use afla_core::mchose::*;
use afla_core::mouse::{Battery, Change, State};

use super::{Speaks, maybe};
use crate::hid::{Open, Part, Trouble};

pub struct Link {
    open: Open,
    mouse: Mouse,
    name: String,
}

/// The one on its cable before the others.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| part.usage == USAGE && usize::from(part.lengths.feature) == LENGTH)
        .filter_map(|part| Some((part, find(part.vendor, part.product)?)))
        .collect();
    known.sort_by_key(|(_, found)| !matches!(found, Found::Mouse(_)));
    let mut asleep = None;
    for (part, found) in known {
        let open = match part.open() {
            Ok(open) => open,
            Err(trouble) => return Some(Err(trouble)),
        };
        let mouse = match found {
            Found::Mouse(mouse) => mouse,
            Found::Receiver { bluetooth } => match say(&open, &ask_battery()) {
                Ok(heard) => match behind(bluetooth, &heard) {
                    Some(mouse) => mouse,
                    None => continue,
                },
                Err(Trouble::Asleep) => {
                    asleep = Some(Err(Trouble::Asleep));
                    continue;
                }
                Err(_) => continue,
            },
        };
        let name = mouse.name();
        return Some(Ok(Link { open, mouse, name }));
    }
    asleep
}

/// The answer comes when the mouse has filled it in: asked until it does.
fn say(open: &Open, packet: &Packet) -> Result<Block, Trouble> {
    const TRIES: usize = 8;
    let ask = || open.ask(&packet.report, |heard| packet.answer(heard));
    let mut heard = ask();
    for _ in 1..TRIES {
        if heard.is_ok() {
            break;
        }
        heard = ask();
    }
    heard.map(|report| block(&report))
}

impl Link {
    /// The settings, once two reads agree.
    fn config(&self) -> Result<Block, Trouble> {
        const TRIES: usize = 4;
        let mut last = say(&self.open, &ask_config())?;
        for _ in 0..TRIES {
            let next = say(&self.open, &ask_config())?;
            if same(&last, &next) {
                return Ok(next);
            }
            last = next;
        }
        Err(Trouble::Failed("the mouse's answers don't agree".into()))
    }

    fn power(&self) -> Result<Option<Block>, Trouble> {
        let heard = maybe(say(&self.open, &ask_battery()))?;
        let gone = |heard: &Block| self.mouse.battery(heard).is_none();
        if heard.as_ref().is_some_and(gone) {
            return Err(Trouble::Asleep);
        }
        Ok(heard)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(self.power()?.and_then(|heard| self.mouse.battery(&heard)))
    }

    fn read(&self) -> Result<State, Trouble> {
        let power = self.power()?;
        Ok(self.mouse.state(&self.config()?, power.as_ref()))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let block = self.config()?;
        if self.mouse.state(&block, None).profile != profile {
            return Err(Trouble::Refused);
        }
        let packet = self.mouse.tell(change, &block).ok_or(Trouble::Refused)?;
        self.open.tell(&packet.report)
    }

    /// Some changes take seconds to show.
    fn has(&self, _profile: u8, change: &Change) -> Result<bool, Trouble> {
        const WITHIN: Duration = Duration::from_secs(5);
        let until = Instant::now() + WITHIN;
        loop {
            std::thread::sleep(Duration::from_millis(400));
            let kept = change.before(&self.read()?).as_ref() == Some(change);
            if kept || Instant::now() > until {
                return Ok(kept);
            }
        }
    }
}
