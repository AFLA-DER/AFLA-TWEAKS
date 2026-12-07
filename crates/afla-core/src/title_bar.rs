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
    Notifications,
    Downloads,
    /// The profile, with its menu: edit profile, backup, settings.
    Profile,
    /// Empty spaces, shown only when the user adds them.
    Space1,
    Space2,
    Space3,
    Space4,
}

/// How many entries the bar has, spaces included.
/// (A Home button existed until 26/11/2026; saved "home" entries are dropped.)
pub const TITLE_ITEMS: usize = 12;

impl TitleItem {
    pub const ALL: [TitleItem; TITLE_ITEMS] = [
        TitleItem::Menu,
        TitleItem::Back,
        TitleItem::Forward,
        TitleItem::Version,
        TitleItem::Search,
        TitleItem::Notifications,
        TitleItem::Downloads,
        TitleItem::Profile,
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
            TitleItem::Notifications => "notifications",
            TitleItem::Downloads => "downloads",
            TitleItem::Profile => "profile",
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
/// repeated entries are dropped (e.g. the old "settings" button), missing ones
/// come back near their usual place, and the profile is always visible.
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
                slots.insert(
                    index.min(slots.len()),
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
    pub fn listed(&self) -> Vec<TitleSlot> {
        self.slots
            .iter()
            .copied()
            .filter(|slot| !slot.item.is_space() || slot.visible)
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
    pub fn move_by(&mut self, item: TitleItem, delta: isize) -> bool {
        let listed = self.listed();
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
        if let (Some(from), Some(search)) = (self.index_of(space), self.index_of(TitleItem::Search))
        {
            // Just before the search box, wherever the space was waiting.
            let to = if from < search { search - 1 } else { search };
            let target = self.slots[to].item;
            self.move_to(space, target);
        }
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
                TitleItem::Notifications,
                TitleItem::Downloads,
                TitleItem::Profile
            ]
        );
    }

    #[test]
    fn round_trips_through_json() {
        let mut layout = TitleBarLayout::default();
        layout.set_visible(TitleItem::Version, false);
        layout.move_by(TitleItem::Profile, -4);
        layout.add_space();
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(
            serde_json::from_str::<TitleBarLayout>(&json).unwrap(),
            layout
        );
    }

    #[test]
    fn broken_and_old_lists_are_repaired() {
        // An older version saved a "settings" button: it is dropped.
        let json = r#"[{"item":"profile","visible":false},{"item":"settings"},{"item":"rocket"},{"item":"menu"},{"item":"menu"}]"#;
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
        assert!(!layout.move_by(TitleItem::Menu, -1));
        // The profile is the last listed entry: the hidden spaces after it don't count.
        assert!(!layout.move_by(TitleItem::Profile, 1));
        assert!(layout.move_by(TitleItem::Profile, -1));
        assert_eq!(layout.right().last(), Some(&TitleItem::Downloads));
        // Moving a button across the search box sends it to the other side.
        assert!(layout.move_by(TitleItem::Notifications, -1));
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
                TitleItem::Notifications,
                TitleItem::Downloads,
                TitleItem::Menu
            ]
        );
        assert!(!layout.move_to(TitleItem::Version, TitleItem::Version));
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
        assert_eq!(layout.listed().len(), TITLE_ITEMS);
        layout.set_visible(TitleItem::Space2, false);
        assert_eq!(layout.listed().len(), TITLE_ITEMS - 1);
    }
}
