//! What the small window of the mouse's battery says (`tray_menu` opens it):
//! the mouse, the profile a game gave it, how long the battery lasts and how
//! long it takes to fill. It reads what the watch wrote down (`mouse_watch`)
//! and never speaks to the mouse, so it opens at once and wakes nothing.

use afla_core::battery_icon::{EMPTY_ENOUGH, time};
use afla_core::mouse::{Battery, Charges};
use afla_core::mouse_profiles::Applied;
use afla_core::settings::Language;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::*;

use crate::i18n::{Both, input as text};
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::size_px;

/// The panel's width at 100% text size.
pub const WIDTH: f32 = 300.;
/// Heights at 100% text size: the window is sized before anything is drawn.
const HEAD: f32 = 64.;
const BAR: f32 = 14.;
const LINE: f32 = 28.;
const WHY: f32 = 40.;
/// Under the lines, up to the row that opens the page.
const END: f32 = 6.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    mouse: String,
    battery: Battery,
    profile: Option<String>,
    /// Minutes; `None` until enough was seen to say it.
    lasts: Option<u32>,
    fills: Option<u32>,
}

impl Facts {
    /// What the app wrote down last; `None` when it never read a battery.
    pub fn saved() -> Option<Self> {
        Self::new(
            &settings_store::mouse_charges(),
            settings_store::mouse_applied(),
        )
    }

    fn new(charges: &Charges, applied: Option<Applied>) -> Option<Self> {
        let battery = charges.now()?;
        let minutes = |percent, charging| charges.minutes(Battery { percent, charging });
        Some(Self {
            mouse: charges.mouse.clone(),
            battery,
            profile: applied
                .filter(|applied| applied.mouse == charges.mouse)
                .map(|applied| applied.profile.name),
            // On the cable what is left says nothing: a whole charge does.
            lasts: minutes(
                if battery.charging {
                    100
                } else {
                    battery.percent
                },
                false,
            ),
            fills: minutes(battery.percent, true),
        })
    }

    fn is_full(&self) -> bool {
        self.battery.percent >= 100
    }

    /// Why a time is not there yet.
    fn whys(&self) -> impl Iterator<Item = Both> {
        let lasts = self.lasts.is_none().then_some(text::CARD_LASTS_WHY);
        let fills = (self.fills.is_none() && !self.is_full()).then_some(text::CARD_FILLS_WHY);
        lasts.into_iter().chain(fills)
    }

    /// The height of `render` at 100% text size.
    pub fn height(&self) -> f32 {
        HEAD + BAR + 3. * LINE + self.whys().count() as f32 * WHY + END
    }

    /// The names of the lines and what they say.
    fn lines(&self, language: Language) -> [(&'static str, String); 3] {
        let at = language as usize;
        let cable = usize::from(self.battery.charging);
        let words = text::battery_words(language);
        let about = |minutes: Option<u32>| match minutes {
            Some(minutes) => text::CARD_ABOUT[at].replace("{time}", &time(minutes, &words)),
            None => text::CARD_UNKNOWN[at].to_string(),
        };
        let profile = self.profile.clone();
        [
            (
                text::CARD_PROFILE[at],
                profile.unwrap_or_else(|| text::CARD_NO_PROFILE[at].into()),
            ),
            (text::CARD_LASTS[cable][at], about(self.lasts)),
            (
                text::CARD_FILLS[cable][at],
                match self.is_full() {
                    true => text::CARD_FULL[at].into(),
                    false => about(self.fills),
                },
            ),
        ]
    }

    /// `clock`: of the New Year theme, when it is on.
    pub fn render(&self, p: &Palette, language: Language, clock: Option<f32>) -> AnyElement {
        let at = language as usize;
        let Battery { percent, charging } = self.battery;
        let color = match percent <= EMPTY_ENOUGH && !charging {
            true => p.danger,
            false => p.green,
        };
        let state = match charging {
            true => text::CARD_CHARGING,
            false => text::CARD_IN_USE,
        };
        let head = h_flex()
            .h(size_px(HEAD))
            .flex_none()
            .gap_3()
            .items_center()
            .child(
                Icon::new(IconName::Mouse)
                    .size(size_px(24.))
                    .text_color(p.accent),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(self.mouse.clone())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .child(state[at].replace("{n}", &percent.to_string())),
                    ),
            );
        let bar = div().h(size_px(BAR)).flex_none().child(
            div()
                .h(size_px(6.))
                .rounded_full()
                .overflow_hidden()
                .bg(p.border)
                .child(
                    div()
                        .h_full()
                        .w(relative(f32::from(percent.min(100)) / 100.))
                        .rounded_full()
                        .bg(color)
                        .relative()
                        .children(clock.map(|clock| crate::party::small::bubbles(clock, p))),
                ),
        );
        let lines = self.lines(language).map(|(name, value)| {
            h_flex()
                .h(size_px(LINE))
                .flex_none()
                .gap_3()
                .items_center()
                .text_sm()
                .child(div().flex_none().text_color(p.muted).child(name))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_right()
                        .child(value),
                )
        });
        let whys = self.whys().map(|why| {
            div()
                .h(size_px(WHY))
                .flex_none()
                .pt_1()
                .overflow_hidden()
                .text_xs()
                .text_color(p.muted)
                .child(why[at])
        });
        v_flex()
            .h(size_px(self.height()))
            .flex_none()
            .px_3()
            .child(head)
            .child(bar)
            .children(lines)
            .children(whys)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Facts, WHY};
    use afla_core::mouse::{Charge, Charges};
    use afla_core::mouse_profiles::{Applied, Profile};
    use afla_core::settings::Language;

    /// Five hours of use from `most` down, 2% an hour; before it, if `cable`,
    /// an hour on the cable at 40% an hour.
    fn charges(most: u8, cable: bool, charging: bool) -> Charges {
        const HOUR: u64 = 3600;
        let one = |at, percent, charging| Charge {
            at,
            percent,
            charging,
        };
        let mut list = Vec::new();
        if cable {
            list.extend([one(HOUR, most - 40, true), one(2 * HOUR, most, true)]);
        }
        list.extend((0..=5).map(|hour| {
            let used = 2 * hour as u8;
            one((3 + hour) * HOUR, most - used, false)
        }));
        if charging {
            list.push(one(9 * HOUR, most - 10, true));
        }
        Charges {
            mouse: "Attack Shark R5 Ultra".into(),
            list,
        }
    }

    fn applied(mouse: &str) -> Option<Applied> {
        Some(Applied {
            profile: Profile {
                name: "Apex Legends".into(),
                ..Default::default()
            },
            mouse: mouse.into(),
            set: 1,
            changes: Vec::new(),
        })
    }

    #[test]
    fn it_says_how_long_the_battery_lasts_and_takes_to_fill() {
        let facts = Facts::new(&charges(80, true, false), applied("Attack Shark R5 Ultra"));
        let facts = facts.unwrap();
        // 70% at 2% an hour; 30% at 40% an hour.
        assert_eq!((facts.lasts, facts.fills), (Some(35 * 60), Some(45)));
        assert_eq!(
            facts.lines(Language::It),
            [
                ("Profilo attivo", "Apex Legends".into()),
                ("Dura ancora", "circa 35 h".into()),
                ("Carica completa in", "circa 45 min".into()),
            ]
        );
        assert_eq!(facts.whys().count(), 0);
    }

    #[test]
    fn on_the_cable_it_says_what_a_whole_charge_lasts() {
        let facts = Facts::new(&charges(80, true, true), None).unwrap();
        assert_eq!((facts.lasts, facts.fills), (Some(50 * 60), Some(45)));
        let lines = facts.lines(Language::En);
        assert_eq!(lines[0].1, "None");
        assert_eq!(lines[1], ("A full charge lasts", "about 2 days".into()));
        assert_eq!(lines[2], ("Full in", "about 45 min".into()));
    }

    #[test]
    fn what_is_not_known_is_not_made_up() {
        assert_eq!(Facts::new(&Charges::default(), None), None);
        let mut new = charges(80, false, false);
        let used = Facts::new(&new, applied("G502 X")).unwrap();
        // The profile is on another mouse, and no charge was ever seen.
        assert_eq!(used.profile, None);
        assert_eq!((used.lasts.is_some(), used.fills), (true, None));
        assert_eq!(used.lines(Language::It)[2].1, "Non si sa ancora");
        new.list.truncate(1);
        let first = Facts::new(&new, None).unwrap();
        assert_eq!(first.whys().count(), 2);
        // The window grows with what it has to explain.
        assert_eq!(first.height() - used.height(), WHY);
    }

    #[test]
    fn a_full_battery_has_nothing_to_wait_for() {
        let mut full = charges(80, true, false);
        full.list.truncate(1);
        full.list[0].percent = 100;
        let facts = Facts::new(&full, None).unwrap();
        assert_eq!(facts.lines(Language::It)[2].1, "È già piena");
        assert_eq!(facts.whys().count(), 1);
    }
}
