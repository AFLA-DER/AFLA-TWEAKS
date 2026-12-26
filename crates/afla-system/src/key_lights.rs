//! The lights of the keyboards: finding them, reading them where they can be
//! read, and changing them.

use std::collections::BTreeMap;
use std::time::Duration;

use afla_core::key_lights::*;

use crate::hid::{self, Part, Trouble};

const WITHIN: Duration = Duration::from_millis(250);
/// The page of the devices whose lights Windows itself manages.
const LAMPS: u16 = 0x59;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Via(Channel, BTreeMap<Value, u16>),
    /// Whether it takes effects and colors too, not only the brightness.
    Asus {
        effects: bool,
    },
    /// Windows' own settings have its lights.
    Windows,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Light {
    pub name: String,
    /// The maker's number and the model's.
    pub id: String,
    pub kind: Kind,
}

fn id(part: &Part) -> String {
    format!("{:04x}-{:04x}", part.vendor, part.product)
}

fn is_via(part: &Part) -> bool {
    part.usage == VIA_USAGE
        && usize::from(part.lengths.output) == VIA_REPORT
        && usize::from(part.lengths.input) == VIA_REPORT
}

fn is_asus(part: &Part) -> bool {
    part.vendor == ASUS
        && part.usage.0 == ASUS_PAGE
        && usize::from(part.lengths.feature) == ASUS_REPORT
        && part.has_feature(ASUS_ID)
}

/// The lights this app can change, and those Windows can.
pub fn lights() -> Vec<Light> {
    let mut lights: Vec<Light> = Vec::new();
    let parts = hid::parts();
    for part in &parts {
        let kind = if is_via(part) {
            via(part)
        } else if is_asus(part) {
            let effects = parts.iter().any(has_effects);
            Some(Kind::Asus { effects })
        } else if part.usage.0 == LAMPS {
            Some(Kind::Windows)
        } else {
            None
        };
        let id = id(part);
        if let Some(kind) = kind
            && !lights.iter().any(|light| light.id == id)
        {
            let name = part.open_shared().map(|open| open.names().0);
            lights.push(Light {
                name: name.unwrap_or_default(),
                id,
                kind,
            });
        }
    }
    lights
}

/// The first kind of lights the keyboard says it has.
fn via(part: &Part) -> Option<Kind> {
    let talk = part.talk().ok()?;
    let read = |channel, value| {
        let sent = ask(channel, value);
        talk.ask(&sent, WITHIN, |heard| answer(&sent, heard))
            .ok()?
            .ok()
    };
    Channel::ALL.into_iter().find_map(|channel| {
        let brightness = read(channel, Value::Brightness)?;
        let mut now = BTreeMap::from([(Value::Brightness, brightness)]);
        for value in [Value::Effect, Value::Speed, Value::Color] {
            now.extend(read(channel, value).map(|heard| (value, heard)));
        }
        Some(Kind::Via(channel, now))
    })
}

/// Changes one value of the VIA keyboard `id` and reads it again.
pub fn change(id: &str, value: Value, to: u16) -> Result<(), Trouble> {
    let part = (hid::parts().into_iter())
        .find(|part| is_via(part) && self::id(part) == id)
        .ok_or(Trouble::Asleep)?;
    let Some(Kind::Via(channel, _)) = via(&part) else {
        return Err(Trouble::Refused);
    };
    let talk = part.talk()?;
    let say = |sent: Report| {
        talk.ask(&sent, WITHIN, |heard| answer(&sent, heard))?
            .map_err(|()| Trouble::Refused)
    };
    say(tell(channel, value, to))?;
    if say(ask(channel, value))? != to {
        return Err(Trouble::Refused);
    }
    say(save(channel)).map(|_| ())
}

/// Changes the brightness of the ASUS keyboard.
pub fn asus(level: u8) -> Result<(), Trouble> {
    let part = (hid::parts().into_iter())
        .find(is_asus)
        .ok_or(Trouble::Asleep)?;
    part.open_shared()?.tell(&asus_brightness(level))
}

/// Whether it takes the effects too. It says so among the packets of settings,
/// but hears them as the ones without an answer.
fn has_effects(part: &Part) -> bool {
    part.vendor == ASUS
        && part.usage.0 == ASUS_PAGE
        && usize::from(part.lengths.output) == ASUS_REPORT
        && part.has_feature(ASUS_EFFECTS_ID)
}

/// Changes effect, color and speed of the ASUS keyboard.
pub fn asus_effect(glow: AsusGlow) -> Result<(), Trouble> {
    let part = (hid::parts().into_iter())
        .find(has_effects)
        .ok_or(Trouble::Refused)?;
    let talk = part.talk()?;
    (asus_glow(glow).iter()).try_for_each(|packet| talk.tell(packet, WITHIN))
}

#[cfg(test)]
mod tests {
    /// `cargo test -p afla-system key_lights:: -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's keyboards"]
    fn what_this_pc_has() {
        println!("{:#?}", super::lights());
    }
}
