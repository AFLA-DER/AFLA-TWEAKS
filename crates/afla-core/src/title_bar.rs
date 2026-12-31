//! The title bar's own buttons: which ones show and in what order. The window
//! buttons (minimize, maximize, close) are not part of it: they always stay at the
//! right edge, where Windows puts them.
//!
//! Besides the buttons there are up to four spaces the user can add, to move
//! buttons away from each other or from the search box.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleItem {
    /// Switches the menu style (full, icons, floating).
    Menu,
    /// Previous page.
    Back,
    /// Next page.
    Forward,
    /// The version badge.
    Version,
    Search,
    /// The time left to midnight, while the New Year theme is on.
    Countdown,
    Notifications,
    Downloads,
    /// The profile, with its menu: edit profile, backup, downloads.
    Profile,
    /// Opens the Settings page (since 0.3.0; without it, the profile's menu does).
    Settings,
    /// Empty spaces, shown only when the user adds them.
    Space1,
    Space2,
    Space3,
    Space4,
}

/// How many entries the bar has, spaces included.
/// (A Home button existed until 26/11/2026; saved "home" entries are dropped.)
pub const TITLE_ITEMS: usize = 14;

impl TitleItem {
    pub const ALL: [TitleItem; TITLE_ITEMS] = [
        TitleItem::Menu,
        TitleItem::Back,
        TitleItem::Forward,
        TitleItem::Version,
        TitleItem::Search,
        TitleItem::Countdown,
        TitleItem::Notifications,
        TitleItem::Downloads,
        TitleItem::Profile,
        TitleItem::Settings,
        TitleItem::Space1,
        TitleItem::Space2,
        TitleItem::Space3,
        TitleItem::Space4,
    ];

    /// The profile can't be hidden: its menu is the way to the settings, and so
    /// to this very choice.
    pub fn can_hide(self) -> bool {
        self != TitleItem::Profile
    }

    pub fn is_space(self) -> bool {
        matches!(
            self,
            TitleItem::Space1 | TitleItem::Space2 | TitleItem::Space3 | TitleItem::Space4
        )
    }

    /// Spaces start hidden; every button starts visible.
    fn visible_by_default(self) -> bool {
        !self.is_space()
    }

    /// The name used in settings.json.
    pub fn name(self) -> &'static str {
        match self {
            TitleItem::Menu => "menu",
            TitleItem::Back => "back",
            TitleItem::Forward => "forward",
            TitleItem::Version => "version",
            TitleItem::Search => "search",
            TitleItem::Countdown => "countdown",
            TitleItem::Notifications => "notifications",
            TitleItem::Downloads => "downloads",
            TitleItem::Profile => "profile",
            TitleItem::Settings => "settings",
            TitleItem::Space1 => "space1",
            TitleItem::Space2 => "space2",
            TitleItem::Space3 => "space3",
            TitleItem::Space4 => "space4",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitleSlot {
    pub item: TitleItem,
    pub visible: bool,
}

/// One entry as saved in settings.json.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TitleSlotJson {
    pub item: String,
    #[serde(default = "visible_by_default")]
    pub visible: bool,
}

fn visible_by_default() -> bool {
    true
}

/// Order and visibility of the title bar's buttons. The buttons before the
/// search box sit on the left, the ones after it on the right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<TitleSlotJson>", into = "Vec<TitleSlotJson>")]
pub struct TitleBarLayout {
    slots: [TitleSlot; TITLE_ITEMS],
}

impl Default for TitleBarLayout {
    fn default() -> Self {
        Self {
            slots: TitleItem::ALL.map(|item| TitleSlot {
                item,
                visible: item.visible_by_default(),
            }),
        }
    }
}

/// Repairs what was edited by hand or saved by another version: unknown and
/// repeated entries are dropped, missing ones come back near their usual place
/// (Settings right after the profile, wherever that is, and the countdown at the
/// start of the right side, where it stood before it could move), and the
/// profile is always visible.
impl From<Vec<TitleSlotJson>> for TitleBarLayout {
    fn from(list: Vec<TitleSlotJson>) -> Self {
        let mut slots: Vec<TitleSlot> = Vec::new();
        for entry in list {
            if let Some(item) = TitleItem::from_name(&entry.item)
                && !slots.iter().any(|slot| slot.item == item)
            {
                slots.push(TitleSlot {
                    item,
                    visible: entry.visible || !item.can_hide(),
                });
            }
        }
        for (index, item) in TitleItem::ALL.into_iter().enumerate() {
            if !slots.iter().any(|slot| slot.item == item) {
                let after = match item {
                    TitleItem::Settings => Some(TitleItem::Profile),
                    TitleItem::Countdown => Some(TitleItem::Search),
                    _ => None,
                };
                let place = slots.iter().position(|slot| Some(slot.item) == after);
                slots.insert(
                    place.map_or(index.min(slots.len()), |place| place + 1),
                    TitleSlot {
                        item,
                        visible: item.visible_by_default(),
                    },
                );
            }
        }
        let mut layout = Self::default();
        layout.slots.copy_from_slice(&slots);
        layout
    }
}

impl From<TitleBarLayout> for Vec<TitleSlotJson> {
    fn from(layout: TitleBarLayout) -> Self {
        layout
            .slots
            .iter()
            .map(|slot| TitleSlotJson {
                item: slot.item.name().to_string(),
                visible: slot.visible,
            })
            .collect()
    }
}

impl TitleBarLayout {
    pub fn slots(&self) -> &[TitleSlot; TITLE_ITEMS] {
        &self.slots
    }

    /// The entries the customizer lists: every button, and the spaces in use.
    /// `party`: the New Year theme is on, and the countdown with it.
    pub fn listed(&self, party: bool) -> Vec<TitleSlot> {
        self.slots
            .iter()
            .copied()
            .filter(|slot| !slot.item.is_space() || slot.visible)
            .filter(|slot| slot.item != TitleItem::Countdown || party)
            .collect()
    }

    pub fn is_visible(&self, item: TitleItem) -> bool {
        self.slots
            .iter()
            .any(|slot| slot.item == item && slot.visible)
    }

    fn index_of(&self, item: TitleItem) -> Option<usize> {
        self.slots.iter().position(|slot| slot.item == item)
    }

    fn search_index(&self) -> usize {
        self.index_of(TitleItem::Search).unwrap_or(0)
    }

    /// Visible buttons and spaces left of the search box, in order.
    pub fn left(&self) -> Vec<TitleItem> {
        self.slots[..self.search_index()]
            .iter()
            .filter(|slot| slot.visible)
            .map(|slot| slot.item)
            .collect()
    }

    /// Visible buttons and spaces right of the search box, in order.
    pub fn right(&self) -> Vec<TitleItem> {
        self.slots[self.search_index() + 1..]
            .iter()
            .filter(|slot| slot.visible)
            .map(|slot| slot.item)
            .collect()
    }

    /// Shows or hides a button. The profile always stays.
    pub fn set_visible(&mut self, item: TitleItem, visible: bool) {
        if let Some(slot) = self.slots.iter_mut().find(|slot| slot.item == item) {
            slot.visible = visible || !item.can_hide();
        }
    }

    /// Moves an entry one listed place left (`-1`) or right (`1`), skipping the
    /// spaces not in use. Returns false at the ends.
    pub fn move_by(&mut self, item: TitleItem, delta: isize, party: bool) -> bool {
        let listed = self.listed(party);
        let Some(position) = listed.iter().position(|slot| slot.item == item) else {
            return false;
        };
        let target = position as isize + delta;
        if target < 0 || target >= listed.len() as isize {
            return false;
        }
        let (Some(from), Some(to)) = (
            self.index_of(item),
            self.index_of(listed[target as usize].item),
        ) else {
            return false;
        };
        self.slots.swap(from, to);
        true
    }

    /// Drag and drop: puts `item` where `target` is, shifting the others.
    /// Returns false when nothing changes.
    pub fn move_to(&mut self, item: TitleItem, target: TitleItem) -> bool {
        let (Some(from), Some(to)) = (self.index_of(item), self.index_of(target)) else {
            return false;
        };
        if from == to {
            return false;
        }
        let slot = self.slots[from];
        if from < to {
            self.slots.copy_within(from + 1..=to, from);
        } else {
            self.slots.copy_within(to..from, to + 1);
        }
        self.slots[to] = slot;
        true
    }

    /// Puts `item` just before the search box, or just after it (`right`).
    /// Returns false when it is there already.
    pub fn move_beside_search(&mut self, item: TitleItem, right: bool) -> bool {
        let (Some(from), search) = (self.index_of(item), self.search_index()) else {
            return false;
        };
        // Leaving its place shifts what is between by one.
        let to = match (from < search, right) {
            (true, false) => search - 1,
            (false, true) => search + 1,
            _ => search,
        };
        (self.slots.get(to).map(|slot| slot.item)).is_some_and(|target| self.move_to(item, target))
    }

    /// Adds a space just before the search box. Returns false when all four are in use.
    pub fn add_space(&mut self) -> bool {
        let Some(space) = self
            .slots
            .iter()
            .find(|slot| slot.item.is_space() && !slot.visible)
            .map(|slot| slot.item)
        else {
            return false;
        };
        self.set_visible(space, true);
        self.move_beside_search(space, false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_default_everything_shows_around_the_search() {
        let layout = TitleBarLayout::default();
        assert_eq!(
            layout.left(),
            vec![
                TitleItem::Menu,
                TitleItem::Back,
                TitleItem::Forward,
                TitleItem::Version
            ]
        );
        assert_eq!(
            layout.right(),
            vec![
                TitleItem::Countdown,
                TitleItem::Notifications,
                TitleItem::Downloads,
                TitleItem::Profile,
                TitleItem::Settings
            ]
        );
    }

    /// A bar saved before the countdown could move: it stays where it stood.
    #[test]
    fn the_countdown_arrives_after_the_search_and_goes_anywhere() {
        let saved = ["menu", "profile", "search", "downloads", "notifications"];
        let saved = saved.map(|item| TitleSlotJson {
            item: item.into(),
            visible: true,
        });
        let mut layout = TitleBarLayout::from(saved.to_vec());
        assert_eq!(layout.right()[0], TitleItem::Countdown);
        assert!(layout.move_to(TitleItem::Countdown, TitleItem::Menu));
        let json = serde_json::to_string(&layout).unwrap();
        let again: TitleBarLayout = serde_json::from_str(&json).unwrap();
        assert_eq!(again.left()[..2], [TitleItem::Countdown, TitleItem::Menu]);
        // Without the theme it is not in the list, nor in the way.
        assert!(
            again
                .listed(false)
                .iter()
                .all(|slot| slot.item != TitleItem::Countdown)
        );
        assert!(!again.clone().move_by(TitleItem::Menu, -1, false));
    }

    /// A bar saved before 0.3.0, with the profile first and a space in use.
    #[test]
    fn the_settings_button_arrives_right_after_the_profile() {
        let names = [
            "profile",
            "menu",
            "back",
            "forward",
            "version",
            "space1",
            "search",
            "notifications",
            "downloads",
            "space2",
            "space3",
            "space4",
        ];
        let saved = names.map(|item| TitleSlotJson {
            item: item.into(),
            visible: !["version", "space2", "space3", "space4"].contains(&item),
        });
        let layout = TitleBarLayout::from(saved.to_vec());
        assert_eq!(
            layout.left(),
            [
                TitleItem::Profile,
                TitleItem::Settings,
                TitleItem::Menu,
                TitleItem::Back,
                TitleItem::Forward,
                TitleItem::Space1,
            ]
        );
        assert_eq!(
            layout.right(),
            [
                TitleItem::Countdown,
                TitleItem::Notifications,
                TitleItem::Downloads
            ]
        );
    }

    #[test]
    fn round_trips_through_json() {
        let mut layout = TitleBarLayout::default();
        layout.set_visible(TitleItem::Version, false);
        layout.move_by(TitleItem::Profile, -4, true);
        layout.add_space();
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(
            serde_json::from_str::<TitleBarLayout>(&json).unwrap(),
            layout
        );
    }

    #[test]
    fn broken_and_old_lists_are_repaired() {
        let json = r#"[{"item":"profile","visible":false},{"item":"rocket"},{"item":"menu"},{"item":"menu"}]"#;
        let layout: TitleBarLayout = serde_json::from_str(json).unwrap();
        for item in TitleItem::ALL {
            assert_eq!(
                layout
                    .slots()
                    .iter()
                    .filter(|slot| slot.item == item)
                    .count(),
                1
            );
        }
        assert!(layout.is_visible(TitleItem::Profile));
        assert_eq!(layout.slots()[0].item, TitleItem::Profile);
        // The new buttons arrive visible, the spaces hidden.
        assert!(layout.is_visible(TitleItem::Back));
        assert!(!layout.is_visible(TitleItem::Space1));
    }

    #[test]
    fn the_profile_cannot_be_hidden() {
        let mut layout = TitleBarLayout::default();
        layout.set_visible(TitleItem::Profile, false);
        assert!(layout.is_visible(TitleItem::Profile));
        layout.set_visible(TitleItem::Downloads, false);
        assert!(!layout.is_visible(TitleItem::Downloads));
    }

    #[test]
    fn moving_stops_at_the_ends_and_skips_unused_spaces() {
        let mut layout = TitleBarLayout::default();
        assert!(!layout.move_by(TitleItem::Menu, -1, false));
        // Settings is the last listed entry: the hidden spaces after it don't count.
        assert!(!layout.move_by(TitleItem::Settings, 1, false));
        assert!(layout.move_by(TitleItem::Settings, -1, false));
        assert_eq!(layout.right().last(), Some(&TitleItem::Profile));
        // Moving a button across the search box sends it to the other side.
        assert!(layout.move_by(TitleItem::Notifications, -1, false));
        assert!(layout.left().contains(&TitleItem::Notifications));
    }

    #[test]
    fn drag_and_drop_puts_a_button_in_place_of_another() {
        let mut layout = TitleBarLayout::default();
        assert!(layout.move_to(TitleItem::Profile, TitleItem::Menu));
        assert_eq!(layout.left()[0], TitleItem::Profile);
        assert_eq!(layout.left()[1], TitleItem::Menu);
        assert!(layout.move_to(TitleItem::Menu, TitleItem::Downloads));
        assert_eq!(
            layout.right(),
            vec![
                TitleItem::Countdown,
                TitleItem::Notifications,
                TitleItem::Downloads,
                TitleItem::Menu,
                TitleItem::Settings
            ]
        );
        assert!(!layout.move_to(TitleItem::Version, TitleItem::Version));
    }

    #[test]
    fn dropped_on_the_empty_bar_a_button_goes_beside_the_search() {
        let mut layout = TitleBarLayout::default();
        for item in [TitleItem::Countdown, TitleItem::Menu, TitleItem::Settings] {
            layout.move_beside_search(item, false);
            assert_eq!(layout.left().last(), Some(&item));
            assert!(!layout.move_beside_search(item, false));
            assert!(layout.move_beside_search(item, true));
            assert_eq!(layout.right().first(), Some(&item));
        }
    }

    #[test]
    fn spaces_are_added_next_to_the_search_up_to_four() {
        let mut layout = TitleBarLayout::default();
        assert!(layout.add_space());
        assert_eq!(layout.left().last(), Some(&TitleItem::Space1));
        assert!(layout.add_space());
        assert!(layout.add_space());
        assert!(layout.add_space());
        assert!(!layout.add_space());
        assert_eq!(layout.listed(true).len(), TITLE_ITEMS);
        layout.set_visible(TitleItem::Space2, false);
        assert_eq!(layout.listed(true).len(), TITLE_ITEMS - 1);
    }
}
