//! The user's profile: a name and a picture. It stays on this PC and is never sent
//! anywhere.

use serde::{Deserialize, Serialize};

/// Longest name, in characters (21 since 27/11/2026, the user's choice; 20
/// before, so the home page's greeting stayed on one line from 1366 x 768 up).
pub const NAME_MAX_CHARS: usize = 21;

/// Picture files the profile accepts.
pub const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

/// Largest picture file accepted, in bytes.
pub const IMAGE_MAX_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvatarIcon {
    /// The app's logo (wings and "A"): the picture of a new profile.
    #[default]
    Logo,
    User,
    Flame,
    Gamepad,
    Rocket,
    Zap,
    Crown,
    Ghost,
    Skull,
    Cat,
    Bot,
    Star,
    Heart,
    Spade,
    Club,
    Diamond,
    Dog,
    ChristmasTree,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Avatar {
    Icon {
        /// An icon this version no longer has (the drawn wolf, Saturn,
        /// pumpkin, snowman and firework, offered for a few hours on 27/11/2026)
        /// reads as the logo, so the profile and its name are kept.
        #[serde(deserialize_with = "icon_or_logo")]
        icon: AvatarIcon,
    },
    /// A picture copied into the app's folder; `file` is its name there.
    Image { file: String },
}

fn icon_or_logo<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<AvatarIcon, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or(AvatarIcon::Logo))
}

impl Default for Avatar {
    fn default() -> Self {
        Avatar::Icon {
            icon: AvatarIcon::default(),
        }
    }
}

/// The outline of the profile picture everywhere in the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvatarShape {
    #[default]
    Circle,
    /// A square with rounded corners, like the app's icons.
    Rounded,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub avatar: Avatar,
    pub shape: AvatarShape,
}

/// Where to cut the square profile picture out of an image `width` x `height`:
/// at zoom 1 the largest square that fits; `center_x`/`center_y` in image pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub zoom: f32,
    pub center_x: f32,
    pub center_y: f32,
}

impl Crop {
    /// Three times: the zoom bar goes from 0 (whole) to 200 (+200%), the
    /// user's choice of 28/11/2026 (it was 4x before).
    pub const MAX_ZOOM: f32 = 3.0;

    /// The whole middle of the image.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            zoom: 1.0,
            center_x: width as f32 / 2.0,
            center_y: height as f32 / 2.0,
        }
    }

    /// Side of the square, in image pixels.
    pub fn side(&self, width: u32, height: u32) -> f32 {
        width.min(height) as f32 / self.zoom
    }

    /// The same cut, with the zoom allowed and the square inside the image.
    pub fn clamped(self, width: u32, height: u32) -> Self {
        let zoom = self.zoom.clamp(1.0, Self::MAX_ZOOM);
        let half = width.min(height) as f32 / zoom / 2.0;
        Self {
            zoom,
            center_x: self.center_x.clamp(half, width as f32 - half),
            center_y: self.center_y.clamp(half, height as f32 - half),
        }
    }

    /// The square in whole pixels: left, top and side.
    pub fn rect(&self, width: u32, height: u32) -> (u32, u32, u32) {
        let cut = self.clamped(width, height);
        let side = (cut.side(width, height).round() as u32).clamp(1, width.min(height).max(1));
        let left = ((cut.center_x - side as f32 / 2.0).round().max(0.0) as u32).min(width - side);
        let top = ((cut.center_y - side as f32 / 2.0).round().max(0.0) as u32).min(height - side);
        (left, top, side)
    }
}

impl Profile {
    /// The name as typed, tidied: no control characters, single spaces, at most
    /// `NAME_MAX_CHARS` characters.
    pub fn clean_name(raw: &str) -> String {
        let words: String = raw
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        words
            .chars()
            .take(NAME_MAX_CHARS)
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    /// The name to greet the user with, when there is one.
    pub fn display_name(&self) -> Option<&str> {
        (!self.name.is_empty()).then_some(self.name.as_str())
    }

    /// Reads a profile, falling back to an empty one; a picture name that isn't a
    /// plain file name of an accepted type goes back to the default icon.
    pub fn from_json(text: &str) -> Self {
        let mut profile: Profile = serde_json::from_str(text).unwrap_or_default();
        profile.name = Self::clean_name(&profile.name);
        if let Avatar::Image { file } = &profile.avatar
            && !is_safe_image_name(file)
        {
            profile.avatar = Avatar::default();
        }
        profile
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

/// The lowercase extension when it is an accepted picture type.
pub fn image_extension(file: &str) -> Option<String> {
    let extension = file.rsplit_once('.')?.1.to_ascii_lowercase();
    IMAGE_EXTENSIONS
        .contains(&extension.as_str())
        .then_some(extension)
}

/// A bare file name (no folders, no "..") of an accepted picture type.
pub fn is_safe_image_name(file: &str) -> bool {
    !file.is_empty()
        && !file.contains(['/', '\\', ':'])
        && !file.starts_with('.')
        && image_extension(file).is_some()
}

#[cfg(test)]
mod crop_tests {
    use super::*;

    #[test]
    fn the_cut_stays_inside_the_picture() {
        // A wide picture: at zoom 1 the square is as tall as the picture.
        assert_eq!(Crop::new(400, 200).rect(400, 200), (100, 0, 200));
        // Moved too far left and zoomed too much: brought back.
        let cut = Crop {
            zoom: 9.0,
            center_x: -50.0,
            center_y: 100.0,
        };
        assert_eq!(cut.clamped(400, 200).zoom, Crop::MAX_ZOOM);
        // At the most zoom (3x) the side is a third of the height, 67 px.
        assert_eq!(cut.rect(400, 200), (0, 67, 67));
        // Zoomed in on the bottom-right corner.
        let corner = Crop {
            zoom: 2.0,
            center_x: 1000.0,
            center_y: 1000.0,
        };
        assert_eq!(corner.rect(400, 200), (300, 100, 100));
    }

    #[test]
    fn the_shape_is_kept_and_defaults_to_a_circle() {
        let profile = Profile::from_json(r#"{"name":"A","shape":"rounded"}"#);
        assert_eq!(profile.shape, AvatarShape::Rounded);
        assert_eq!(Profile::from_json("{}").shape, AvatarShape::Circle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_profiles_show_the_logo_and_old_icons_still_load() {
        assert_eq!(
            Avatar::default(),
            Avatar::Icon {
                icon: AvatarIcon::Logo
            }
        );
        let old: Avatar = serde_json::from_str(r#"{ "type": "icon", "icon": "user" }"#).unwrap();
        assert_eq!(
            old,
            Avatar::Icon {
                icon: AvatarIcon::User
            }
        );
        // An icon that no longer exists turns into the logo; the name stays.
        let gone = Profile::from_json(
            r#"{ "name": "Afla", "avatar": { "type": "icon", "icon": "wolf" }, "shape": "circle" }"#,
        );
        assert_eq!(gone.name, "Afla");
        assert_eq!(
            gone.avatar,
            Avatar::Icon {
                icon: AvatarIcon::Logo
            }
        );
    }

    #[test]
    fn names_are_tidied() {
        assert_eq!(Profile::clean_name("  Mario   Rossi \n"), "Mario Rossi");
        assert_eq!(Profile::clean_name("a\u{7}b"), "ab");
        let long = "x".repeat(40);
        assert_eq!(Profile::clean_name(&long).chars().count(), NAME_MAX_CHARS);
        assert_eq!(Profile::clean_name("   "), "");
    }

    #[test]
    fn an_empty_name_greets_no_one() {
        assert_eq!(Profile::default().display_name(), None);
        let profile = Profile {
            name: "Luca".into(),
            ..Profile::default()
        };
        assert_eq!(profile.display_name(), Some("Luca"));
    }

    #[test]
    fn only_plain_picture_names_are_trusted() {
        assert!(is_safe_image_name("avatar-123.png"));
        assert!(is_safe_image_name("avatar.JPEG"));
        assert!(!is_safe_image_name("..\\secret.png"));
        assert!(!is_safe_image_name("C:/Windows/x.png"));
        assert!(!is_safe_image_name("avatar.exe"));
        let json = r#"{"name":"Ada","avatar":{"type":"image","file":"../../x.png"}}"#;
        assert_eq!(Profile::from_json(json).avatar, Avatar::default());
    }

    #[test]
    fn round_trips_through_json() {
        let profile = Profile {
            name: "Ada".into(),
            avatar: Avatar::Icon {
                icon: AvatarIcon::Rocket,
            },
            shape: AvatarShape::Rounded,
        };
        assert_eq!(Profile::from_json(&profile.to_json()), profile);
        assert_eq!(Profile::from_json("{"), Profile::default());
    }
}
