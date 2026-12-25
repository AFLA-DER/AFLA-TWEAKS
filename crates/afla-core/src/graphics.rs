//! What the graphics card's driver lets the app set for each screen (Display
//! page): its colors, and NVIDIA's super resolution for videos.

use serde::{Deserialize, Serialize};

/// A color setting of a driver. NVIDIA has the first two; AMD all but the
/// vibrance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Vibrance,
    Hue,
    Saturation,
    Brightness,
    Contrast,
}

impl Part {
    pub const ALL: [Part; 5] = [
        Part::Vibrance,
        Part::Hue,
        Part::Saturation,
        Part::Brightness,
        Part::Contrast,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Part::Vibrance => "vibrance",
            Part::Hue => "hue",
            Part::Saturation => "saturation",
            Part::Brightness => "brightness",
            Part::Contrast => "contrast",
        }
    }

    pub fn of(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|part| part.name() == name)
    }
}

/// A color setting as the driver has it now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Level {
    pub part: Part,
    pub now: i32,
    pub min: i32,
    pub max: i32,
    pub default: i32,
    pub step: i32,
}

/// What the driver offers for one screen; no levels: its driver has none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenColors {
    /// Windows' own path of the monitor.
    pub id: String,
    /// Windows' short name, e.g. `\\.\DISPLAY1`: it may change at a restart.
    pub device: String,
    pub levels: Vec<Level>,
}

/// A color the user chose, kept to give it back to a driver that forgets it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub id: String,
    pub part: Part,
    pub value: i32,
}

/// `colori.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedColors {
    pub saved: Vec<Saved>,
    /// The sign-in (Unix seconds) they were last given back in, or chosen in.
    pub signin: u64,
}

impl SavedColors {
    /// Whether the drivers may have forgotten them: once for each sign-in, so
    /// a color put back to the driver's own elsewhere stays there.
    pub fn due(&self, signin: u64) -> bool {
        !self.saved.is_empty() && self.signin != signin
    }
}

/// Notes the value chosen; the driver's own needs no note.
pub fn note(saved: &mut Vec<Saved>, id: &str, level: &Level, value: i32) {
    saved.retain(|one| !(one.id == id && one.part == level.part));
    if value != level.default {
        saved.push(Saved {
            id: id.to_string(),
            part: level.part,
            value,
        });
    }
}

/// What a driver forgot, as (device, setting, value): only where it is back
/// at its own value. A color changed elsewhere since is the user's choice.
pub fn forgotten(saved: &[Saved], screens: &[ScreenColors]) -> Vec<(String, Part, i32)> {
    saved
        .iter()
        .filter_map(|one| {
            let screen = screens.iter().find(|screen| screen.id == one.id)?;
            let level = screen.levels.iter().find(|level| level.part == one.part)?;
            (level.now == level.default && (level.min..=level.max).contains(&one.value))
                .then(|| (screen.device.clone(), one.part, one.value))
        })
        .collect()
}

/// NVIDIA's super resolution for videos: 0 off, 1 to 4 its quality, 5 chosen
/// by the driver.
pub const VIDEO_LEVELS: [u32; 6] = [0, 5, 1, 2, 3, 4];

#[cfg(test)]
mod tests {
    use super::*;

    fn level(now: i32) -> Level {
        Level {
            part: Part::Vibrance,
            now,
            min: 0,
            max: 100,
            default: 50,
            step: 1,
        }
    }

    fn screen(now: i32) -> [ScreenColors; 1] {
        [ScreenColors {
            id: "a".into(),
            device: r"\\.\DISPLAY1".into(),
            levels: vec![level(now)],
        }]
    }

    #[test]
    fn the_last_color_chosen_is_kept_and_the_driver_s_own_is_not() {
        let mut saved = Vec::new();
        note(&mut saved, "a", &level(50), 70);
        note(&mut saved, "b", &level(50), 60);
        note(&mut saved, "a", &level(70), 80);
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[1].value, 80);
        note(&mut saved, "a", &level(80), 50);
        assert_eq!(saved.len(), 1);
    }

    #[test]
    fn only_a_forgotten_color_comes_back() {
        let mut saved = Vec::new();
        note(&mut saved, "a", &level(50), 80);
        let back = forgotten(&saved, &screen(50));
        assert_eq!(back, [(r"\\.\DISPLAY1".to_string(), Part::Vibrance, 80)]);
        assert!(forgotten(&saved, &screen(80)).is_empty());
        // Changed in the maker's own app.
        assert!(forgotten(&saved, &screen(65)).is_empty());
        assert!(forgotten(&saved, &[]).is_empty());
    }

    #[test]
    fn colors_come_back_once_for_each_sign_in() {
        let mut colors = SavedColors::default();
        assert!(!colors.due(7));
        note(&mut colors.saved, "a", &level(50), 80);
        colors.signin = 7;
        assert!(!colors.due(7));
        assert!(colors.due(8));
    }

    #[test]
    fn every_part_is_found_by_its_name() {
        for part in Part::ALL {
            assert_eq!(Part::of(part.name()), Some(part));
        }
    }
}
