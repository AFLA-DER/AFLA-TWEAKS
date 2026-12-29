//! The settings inside the mouse: reading them and changing them, each one
//! read again to see that the mouse has kept it. Every family has its own way
//! to speak and its own module; `Link` hides which one it is.

mod ajazz;
mod ajazz_aj200p;
mod asus;
mod atk_nearlink;
mod aula;
mod bytech;
mod compx;
mod corsair_bragi;
mod darmoshark;
mod eightbitdo;
mod endgame;
mod finalmouse;
mod gearhub;
mod gwolves;
mod huawei;
mod hyperx;
mod hyperx2;
mod incott;
mod intellimouse;
mod keychron;
mod kone_xp;
mod ksnake;
mod logitech;
mod mchose;
mod mm712;
mod motospeed;
mod ninjutso;
mod pulsar;
mod rapoo;
mod razer;
mod redgear;
mod redragon;
mod redragon_compx;
mod redragon_m690;
mod roccat;
mod sinowealth;
mod utechsmart;
mod vaxee;
mod wallhack;
mod wlmouse_4k;
mod xiaomi;
mod xvi;

use std::time::Duration;

use afla_core::mouse::*;

use crate::hid::{self, Part, Trouble};

/// The mouse needs a moment to write a value down.
const WRITING: Duration = Duration::from_millis(30);

/// A mouse of one of the families.
trait Speaks: Send {
    fn name(&self) -> &str;

    fn battery(&self) -> Result<Option<Battery>, Trouble>;

    /// Everything the mouse says; what it refuses is left out.
    fn read(&self) -> Result<State, Trouble>;

    /// Changes one thing in the set `profile`.
    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble>;

    /// Whether the change stayed.
    fn has(&self, _profile: u8, change: &Change) -> Result<bool, Trouble> {
        std::thread::sleep(WRITING);
        Ok(change.before(&self.read()?).as_ref() == Some(change))
    }
}

pub struct Link(Box<dyn Speaks>);

/// What a family says of the parts of this PC's devices.
type Connect = fn(&[Part]) -> Option<Result<Link, Trouble>>;

fn boxed<T: Speaks + 'static>(link: Result<T, Trouble>) -> Result<Link, Trouble> {
    link.map(|link| Link(Box::new(link)))
}

const FAMILIES: [Connect; 42] = [
    |parts| xvi::connect(parts).map(boxed),
    |parts| asus::connect(parts).map(boxed),
    |parts| mchose::connect(parts).map(boxed),
    |parts| keychron::connect(parts).map(boxed),
    |parts| pulsar::connect(parts).map(boxed),
    |parts| endgame::connect(parts).map(boxed),
    |parts| wlmouse_4k::connect(parts).map(boxed),
    |parts| gwolves::connect(parts).map(boxed),
    |parts| ninjutso::connect(parts).map(boxed),
    |parts| incott::connect(parts).map(boxed),
    |parts| compx::connect(parts).map(boxed),
    |parts| razer::connect(parts).map(boxed),
    |parts| logitech::connect(parts).map(|link| boxed(Ok(link))),
    |parts| hyperx::connect(parts).map(boxed),
    |parts| hyperx2::connect(parts).map(boxed),
    |parts| corsair_bragi::connect(parts).map(boxed),
    |parts| roccat::connect(parts).map(boxed),
    |parts| kone_xp::connect(parts).map(boxed),
    |parts| mm712::connect(parts).map(boxed),
    |parts| intellimouse::connect(parts).map(boxed),
    |parts| xiaomi::connect(parts).map(boxed),
    |parts| huawei::connect(parts).map(boxed),
    |parts| rapoo::connect(parts).map(boxed),
    |parts| darmoshark::connect(parts).map(boxed),
    |parts| eightbitdo::connect(parts).map(boxed),
    |parts| redragon::connect(parts).map(boxed),
    |parts| redragon_compx::connect(parts).map(boxed),
    |parts| redragon_m690::connect(parts).map(boxed),
    |parts| sinowealth::connect(parts).map(boxed),
    |parts| utechsmart::connect(parts).map(boxed),
    |parts| vaxee::connect(parts).map(boxed),
    |parts| finalmouse::connect(parts).map(boxed),
    |parts| ksnake::connect(parts).map(boxed),
    |parts| atk_nearlink::connect(parts).map(boxed),
    |parts| gearhub::connect(parts).map(boxed),
    |parts| redgear::connect(parts).map(boxed),
    |parts| motospeed::connect(parts).map(boxed),
    |parts| wallhack::connect(parts).map(boxed),
    |parts| ajazz::connect(parts).map(boxed),
    |parts| ajazz_aj200p::connect(parts).map(boxed),
    |parts| aula::connect(parts).map(boxed),
    |parts| bytech::connect(parts).map(boxed),
];

/// The mouse of this PC that the app knows, if there is one.
pub fn connect() -> Option<Result<Link, Trouble>> {
    let parts = hid::parts();
    first(FAMILIES.iter().filter_map(|connect| connect(&parts)))
}

/// The first that answers: one that is off doesn't hide the one in use. With
/// none, what went wrong with the first.
fn first<T>(mut found: impl Iterator<Item = Result<T, Trouble>>) -> Option<Result<T, Trouble>> {
    let trouble = match found.next()? {
        Ok(link) => return Some(Ok(link)),
        Err(trouble) => trouble,
    };
    Some(found.find_map(Result::ok).ok_or(trouble))
}

impl Link {
    pub fn name(&self) -> &str {
        self.0.name()
    }

    pub fn battery(&self) -> Result<Option<Battery>, Trouble> {
        self.0.battery()
    }

    pub fn read(&self) -> Result<State, Trouble> {
        self.0.read()
    }

    /// Changes one thing in the set `profile` and looks whether it stayed.
    pub fn change(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        self.0.tell(profile, change)?;
        if self.0.has(profile, change)? {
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

#[cfg(test)]
mod tests {
    use super::{Trouble, first};

    #[test]
    fn a_mouse_that_is_off_does_not_hide_the_one_in_use() {
        let off = || Err(Trouble::Asleep);
        assert_eq!(first([off(), Ok(1), Ok(2)].into_iter()), Some(Ok(1)));
        assert_eq!(first([Ok(1), off()].into_iter()), Some(Ok(1)));
        assert_eq!(
            first::<u8>([off(), Err(Trouble::Busy)].into_iter()),
            Some(off())
        );
        assert_eq!(first::<u8>([].into_iter()), None);
    }

    /// `cargo test -p afla-system mouse_device:: -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's mouse"]
    fn what_the_mouse_says() {
        let heard = super::connect().map(|link| link.and_then(|link| link.read()));
        println!("{heard:#?}");
    }
}
