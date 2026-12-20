//! The user's profile (name and picture). It lives in profile.json in the app's
//! folder, with the picture copied next to it, and never leaves this PC.

use std::path::{Path, PathBuf};

use afla_core::profile::{
    Avatar, AvatarIcon, AvatarShape, Crop, IMAGE_MAX_BYTES, Profile, image_extension,
    is_safe_image_name,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::*;

use crate::settings_store::{data_dir, now_unix, read, write};
use crate::theme::Palette;
use crate::widgets::size_px;

pub struct AppProfile(pub Profile);
impl Global for AppProfile {}

fn profile_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("profile.json"))
}

/// Reads the saved profile. Call once at startup.
pub fn init(cx: &mut App) {
    let profile = read(profile_path())
        .map(|text| Profile::from_json(&text))
        .unwrap_or_default();
    cx.set_global(AppProfile(profile));
}

pub fn profile(cx: &App) -> Profile {
    cx.global::<AppProfile>().0.clone()
}

/// What to draw for an avatar: one of the icons, or a picture file.
#[derive(Clone, Debug, PartialEq)]
pub enum AvatarLook {
    Icon(AvatarIcon),
    Image(PathBuf),
}

impl AvatarLook {
    pub fn of(avatar: &Avatar) -> Self {
        match avatar {
            Avatar::Icon { icon } => AvatarLook::Icon(*icon),
            Avatar::Image { file } => match data_dir() {
                Some(dir) => AvatarLook::Image(dir.join(file)),
                None => AvatarLook::Icon(AvatarIcon::Logo),
            },
        }
    }
}

/// The Lucide icon of a profile picture made before pictures were only the
/// logo or a photo (27/11/2026); `None` for the logo.
fn lucide(icon: AvatarIcon) -> Option<IconName> {
    let lucide = Some;
    match icon {
        AvatarIcon::Logo => None,
        AvatarIcon::User => lucide(IconName::User),
        AvatarIcon::Flame => lucide(IconName::Flame),
        AvatarIcon::Gamepad => lucide(IconName::Gamepad2),
        AvatarIcon::Rocket => lucide(IconName::Rocket),
        AvatarIcon::Zap => lucide(IconName::Zap),
        AvatarIcon::Crown => lucide(IconName::Crown),
        AvatarIcon::Ghost => lucide(IconName::Ghost),
        AvatarIcon::Skull => lucide(IconName::Skull),
        AvatarIcon::Cat => lucide(IconName::Cat),
        AvatarIcon::Bot => lucide(IconName::Bot),
        AvatarIcon::Star => lucide(IconName::Star),
        AvatarIcon::Heart => lucide(IconName::Heart),
        AvatarIcon::Spade => lucide(IconName::Spade),
        AvatarIcon::Club => lucide(IconName::Club),
        AvatarIcon::Diamond => lucide(IconName::Diamond),
        AvatarIcon::Dog => lucide(IconName::Dog),
        // Lucide's pine is the usual Christmas tree drawing.
        AvatarIcon::ChristmasTree => lucide(IconName::TreePine),
    }
}

/// The picture being cut in the profile editor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropDraft {
    pub crop: Crop,
    pub width: u32,
    pub height: u32,
    /// Moved, zoomed or a new picture: it is cut again when saving.
    pub changed: bool,
    /// Where the mouse went down and the cut then, while the picture is dragged.
    pub drag: Option<(Point<Pixels>, Crop)>,
}

impl CropDraft {
    pub fn of(path: &Path, changed: bool) -> Option<Self> {
        let (width, height) = image_size(path)?;
        Some(Self {
            crop: Crop::new(width, height),
            width,
            height,
            changed,
            drag: None,
        })
    }
}

/// Corner radius of a rounded-square avatar `size` wide, as the app's icon squares.
pub fn rounded_radius(size: f32) -> f32 {
    size * 0.3
}

pub(crate) fn avatar_radius(shape: AvatarShape, size: f32) -> Rems {
    match shape {
        AvatarShape::Circle => size_px(size / 2.),
        AvatarShape::Rounded => size_px(rounded_radius(size)),
    }
}

/// The outline an icon avatar sits in, `size` pixels wide.
fn icon_frame(shape: AvatarShape, size: f32) -> Div {
    div()
        .size(size_px(size))
        .flex_shrink_0()
        .rounded(avatar_radius(shape, size))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
}

/// An avatar `size` pixels wide (at 100% text), round or a rounded square.
pub fn avatar(look: &AvatarLook, shape: AvatarShape, size: f32, p: &Palette) -> AnyElement {
    let radius = avatar_radius(shape, size);
    match look {
        AvatarLook::Icon(icon) => {
            let frame = icon_frame(shape, size);
            match lucide(*icon) {
                Some(name) => frame
                    .bg(p.red.opacity(if p.is_dark { 0.16 } else { 0.10 }))
                    .border_color(p.red.opacity(0.35))
                    .child(Icon::new(name).size(size_px(size * 0.5)).text_color(p.red))
                    .into_any_element(),
                // The logo, large, its wings almost touching the outline (the
                // user's choice, 27/11/2026). Since 28/11/2026 (the user's request)
                // it stands out wherever the profile shows (title bar, profile
                // menu, editor, first-run setup, Settings): white on the app's red
                // (#FF0033) with the dark themes, black on it with the light one.
                // The square picture has the wings across its whole width, a
                // little under the middle of its height.
                None => frame
                    .bg(p.red)
                    .border_color(p.red)
                    .child(
                        img(crate::app::mono_emblem(p.is_dark, size))
                            .size(size_px(size * 0.88))
                            .object_fit(ObjectFit::Contain),
                    )
                    .into_any_element(),
            }
        }
        AvatarLook::Image(path) => img(path.clone())
            .size(size_px(size))
            .flex_shrink_0()
            .rounded(radius)
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
    }
}

/// Why a picture or the profile could not be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileError {
    TooBig,
    NotAPicture,
    NotSaved,
}

/// Checks a picture chosen by the user before showing it.
pub fn check_picture(path: &Path) -> Result<(), ProfileError> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    if image_extension(name).is_none() {
        return Err(ProfileError::NotAPicture);
    }
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() > IMAGE_MAX_BYTES => Err(ProfileError::TooBig),
        Ok(_) => Ok(()),
        Err(_) => Err(ProfileError::NotAPicture),
    }
}

/// Of the files dragged onto the profile picture, the one to use: the first
/// picture, or else the first file, so its error shows.
pub fn dropped_picture(paths: &[PathBuf]) -> Option<&Path> {
    let is_picture = |path: &&PathBuf| {
        path.file_name()
            .and_then(|name| name.to_str())
            .and_then(image_extension)
            .is_some()
    };
    paths
        .iter()
        .find(is_picture)
        .or(paths.first())
        .map(PathBuf::as_path)
}

/// Width and height of a picture, read from its header.
pub fn image_size(path: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(path).ok()
}

/// Cuts the square `crop` out of a picture and saves it, 512 px wide, as a new
/// PNG in the app's folder. Returns its file name.
fn save_cut(path: &Path, crop: Crop, dir: &Path) -> Result<String, ProfileError> {
    let picture = image::open(path).map_err(|_| ProfileError::NotAPicture)?;
    let (left, top, side) = crop.rect(picture.width(), picture.height());
    let square = picture.crop_imm(left, top, side, side).resize_exact(
        512,
        512,
        image::imageops::FilterType::Lanczos3,
    );
    let file = format!("avatar-{}.png", now_unix());
    std::fs::create_dir_all(dir).map_err(|_| ProfileError::NotSaved)?;
    square
        .save_with_format(dir.join(&file), image::ImageFormat::Png)
        .map_err(|_| ProfileError::NotSaved)?;
    Ok(file)
}

/// Saves the profile. A picture is cut to `crop` (when given) into a new file
/// in the app's folder, or copied there as it is when it comes from elsewhere;
/// pictures no longer used are removed from there.
pub fn save(
    cx: &mut App,
    name: &str,
    look: &AvatarLook,
    shape: AvatarShape,
    crop: Option<Crop>,
) -> Result<(), ProfileError> {
    let dir = data_dir().ok_or(ProfileError::NotSaved)?;
    let avatar = match look {
        AvatarLook::Icon(icon) => Avatar::Icon { icon: *icon },
        AvatarLook::Image(path) => {
            let current = path
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| path.parent() == Some(dir.as_path()) && is_safe_image_name(name));
            if let Some(crop) = crop {
                check_picture(path)?;
                let file = save_cut(path, crop, &dir)?;
                let profile = Profile {
                    name: Profile::clean_name(name),
                    avatar: Avatar::Image { file },
                    shape,
                };
                return store(cx, &dir, profile);
            }
            match current {
                Some(file) => Avatar::Image {
                    file: file.to_string(),
                },
                None => {
                    check_picture(path)?;
                    let name = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or_default();
                    let extension = image_extension(name).ok_or(ProfileError::NotAPicture)?;
                    let file = format!("avatar-{}.{extension}", now_unix());
                    std::fs::create_dir_all(&dir).map_err(|_| ProfileError::NotSaved)?;
                    std::fs::copy(path, dir.join(&file)).map_err(|_| ProfileError::NotSaved)?;
                    Avatar::Image { file }
                }
            }
        }
    };
    let profile = Profile {
        name: Profile::clean_name(name),
        avatar,
        shape,
    };
    store(cx, &dir, profile)
}

fn store(cx: &mut App, dir: &Path, profile: Profile) -> Result<(), ProfileError> {
    let path = profile_path().ok_or(ProfileError::NotSaved)?;
    write(&path, &profile.to_json()).map_err(|_| ProfileError::NotSaved)?;
    remove_unused_pictures(dir, &profile);
    cx.set_global(AppProfile(profile));
    cx.refresh_windows();
    Ok(())
}

/// Deletes the app's own avatar files that the profile no longer uses.
fn remove_unused_pictures(dir: &Path, profile: &Profile) {
    let keep = match &profile.avatar {
        Avatar::Image { file } => Some(file.as_str()),
        Avatar::Icon { .. } => None,
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with("avatar-") && is_safe_image_name(name) && Some(name) != keep {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dropped_picture;
    use std::path::{Path, PathBuf};

    #[test]
    fn of_the_dropped_files_the_first_picture_is_used() {
        let paths = [
            PathBuf::from(r"C:\x\notes.txt"),
            PathBuf::from(r"C:\x\me.PNG"),
            PathBuf::from(r"C:\x\other.jpg"),
        ];
        assert_eq!(dropped_picture(&paths), Some(Path::new(r"C:\x\me.PNG")));
        // No picture: the first file, so "not a picture" shows.
        let none = [PathBuf::from(r"C:\x\a.txt"), PathBuf::from(r"C:\x\b.zip")];
        assert_eq!(dropped_picture(&none), Some(Path::new(r"C:\x\a.txt")));
        assert_eq!(dropped_picture(&[]), None);
    }
}
