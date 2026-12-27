//! Icons the app draws: the full Lucide set from gpui-kit, plus the brand marks
//! of the community links (Discord) and of the Linux distributions, which
//! Lucide doesn't have.
//! See assets/icons/README.md for where they come from.
//!
//! It also makes, on request, the drawings in the corner of a tweak's card (the
//! light and the ring): GPUI can only clip to rectangles, so these drawings carry
//! the card's rounded corner themselves and nothing shows outside the card.

use std::borrow::Cow;

use afla_core::distributions::Family;
use afla_core::settings::Language;
use gpui_kit::assets::AllAssets;
use gpui_kit::{AssetSource, Result, SharedString};

pub const DISCORD_ICON: &str = "brand/discord.svg";
/// Lucide's star, full.
pub const STAR_ICON: &str = "brand/star.svg";

/// One of the marks in `assets/icons`, under the name the app draws it by.
macro_rules! brand {
    ($name:literal) => {
        (
            concat!("brand/", $name, ".svg"),
            include_bytes!(concat!("../../../assets/icons/", $name, ".svg")),
        )
    };
}

const BRAND_ICONS: [(&str, &[u8]); 10] = [
    brand!("discord"),
    brand!("star"),
    brand!("ubuntu"),
    brand!("debian"),
    brand!("kalilinux"),
    brand!("fedora"),
    brand!("almalinux"),
    brand!("opensuse"),
    brand!("suse"),
    brand!("archlinux"),
];

/// The mark of a distribution; only those with a `Family::color` have one.
pub fn distribution_icon(family: Family) -> &'static str {
    match family {
        Family::Ubuntu => "brand/ubuntu.svg",
        Family::Debian => "brand/debian.svg",
        Family::Kali => "brand/kalilinux.svg",
        Family::Fedora => "brand/fedora.svg",
        Family::Alma => "brand/almalinux.svg",
        Family::OpenSuse => "brand/opensuse.svg",
        Family::Suse => "brand/suse.svg",
        Family::Arch => "brand/archlinux.svg",
        Family::Rocky | Family::Elxr | Family::Azure => "",
    }
}

/// The same mark in the distribution's color, as a file for Linux itself.
pub fn distribution_logo(family: Family) -> String {
    let path = distribution_icon(family);
    let drawing = BRAND_ICONS.iter().find(|(name, _)| *name == path);
    let drawing = drawing.map_or("".into(), |(_, svg)| String::from_utf8_lossy(svg));
    let color = family.color().unwrap_or_default();
    drawing.replacen("<svg ", &format!("<svg fill=\"#{color:06x}\" "), 1)
}

/// Size of the corner drawings (px), anchored at the card's bottom-left corner.
pub const CORNER_SIZE: u32 = 220;
/// The card's inner corner: 12 px corners minus the 1 px border.
const CORNER_RADIUS: u32 = 11;

/// The soft light from the card's corner, `radius` px wide (rounded to 4 px, so
/// an animation reuses a few drawings).
pub fn halo_path(radius: f32) -> String {
    format!("shapes/halo-{}.svg", step(radius, 4))
}

/// The dark frame over the picture cutter, with a hole of the avatar's shape
/// (`rounded`: a rounded square), `size` px wide.
pub fn crop_mask_path(rounded: bool, size: u32) -> String {
    format!(
        "shapes/crop-{}-{size}.svg",
        if rounded { "rounded" } else { "circle" }
    )
}

fn crop_mask(path: &str) -> Option<String> {
    let rest = path
        .strip_prefix("shapes/crop-")
        .and_then(|rest| rest.strip_suffix(".svg"))?;
    let (kind, size) = rest.split_once('-')?;
    let s: f32 = size.parse().ok()?;
    let hole = match kind {
        "circle" => {
            let r = s / 2.;
            format!("M0 {r}A{r} {r} 0 1 0 {s} {r}A{r} {r} 0 1 0 0 {r}Z")
        }
        "rounded" => {
            let r = s * 0.3;
            let e = s - r;
            format!(
                "M{r} 0H{e}A{r} {r} 0 0 1 {s} {r}V{e}A{r} {r} 0 0 1 {e} {s}H{r}A{r} {r} 0 0 1 0 {e}V{r}A{r} {r} 0 0 1 {r} 0Z"
            )
        }
        _ => return None,
    };
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{s}\" height=\"{s}\" viewBox=\"0 0 {s} {s}\"><path fill-rule=\"evenodd\" fill=\"#fff\" d=\"M0 0H{s}V{s}H0Z{hole}\"/></svg>"
    ))
}

/// The flag of a language. Windows' own emoji font has no flags: it writes
/// the letters of the country instead.
pub fn flag_path(language: Language) -> &'static str {
    match language {
        Language::It => "flags/it.svg",
        Language::En => "flags/gb.svg",
    }
}

fn flag(path: &str) -> Option<&'static [u8]> {
    match path {
        "flags/it.svg" => Some(
            br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 40" width="120" height="80"><path fill="#009246" d="M0 0h20v40H0z"/><path fill="#fff" d="M20 0h20v40H20z"/><path fill="#ce2b37" d="M40 0h20v40H40z"/></svg>"##,
        ),
        "flags/gb.svg" => Some(
            br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 40" width="120" height="80"><path fill="#012169" d="M0 0h60v40H0z"/><path stroke="#fff" stroke-width="8" d="M0 0l60 40M60 0L0 40"/><path stroke="#c8102e" stroke-width="3" d="M0 0l60 40M60 0L0 40"/><path fill="#fff" d="M23 0h14v40H23zM0 13h60v14H0z"/><path fill="#c8102e" d="M26 0h8v40h-8zM0 16h60v8H0z"/></svg>"##,
        ),
        _ => None,
    }
}

fn step(value: f32, by: u32) -> u32 {
    ((value.max(0.) / by as f32).round() as u32) * by
}

/// The outline of the drawing area: a square whose bottom-left corner is the card's.
fn corner_clip() -> String {
    let (s, r) = (CORNER_SIZE, CORNER_RADIUS);
    format!(
        "<clipPath id=\"card\"><path d=\"M0 0H{s}V{s}H{r}A{r} {r} 0 0 1 0 {}Z\"/></clipPath>",
        s - r
    )
}

/// Draws a corner shape named by `halo_path`.
fn corner_shape(path: &str) -> Option<String> {
    let s = CORNER_SIZE;
    let open = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{s}\" height=\"{s}\" viewBox=\"0 0 {s} {s}\"><defs>{}",
        corner_clip()
    );
    let radius = path
        .strip_prefix("shapes/halo-")
        .and_then(|rest| rest.strip_suffix(".svg"))?;
    let radius: u32 = radius.parse().ok()?;
    Some(format!(
        "{open}<radialGradient id=\"light\" gradientUnits=\"userSpaceOnUse\" cx=\"0\" cy=\"{s}\" r=\"{radius}\">\
             <stop offset=\"0\" stop-color=\"#fff\" stop-opacity=\"1\"/>\
             <stop offset=\"0.62\" stop-color=\"#fff\" stop-opacity=\"0.29\"/>\
             <stop offset=\"1\" stop-color=\"#fff\" stop-opacity=\"0\"/></radialGradient></defs>\
             <rect width=\"{s}\" height=\"{s}\" fill=\"url(#light)\" clip-path=\"url(#card)\"/></svg>"
    ))
}

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.starts_with("shapes/crop-") {
            return Ok(crop_mask(path).map(|svg| Cow::Owned(svg.into_bytes())));
        }
        if path.starts_with("shapes/") {
            return Ok(corner_shape(path).map(|svg| Cow::Owned(svg.into_bytes())));
        }
        if let Some(flag) = flag(path) {
            return Ok(Some(Cow::Borrowed(flag)));
        }
        match BRAND_ICONS.iter().find(|(name, _)| *name == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(*bytes))),
            None => AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names = AllAssets.list(path)?;
        names.extend(
            BRAND_ICONS
                .iter()
                .filter(|(name, _)| name.starts_with(path))
                .map(|(name, _)| SharedString::from(*name)),
        );
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::{AppAssets, DISCORD_ICON, crop_mask_path, flag_path, halo_path};
    use afla_core::settings::Language;
    use gpui_kit::AssetSource as _;

    #[test]
    fn every_distribution_with_a_color_has_its_mark() {
        for family in super::Family::ALL {
            let path = super::distribution_icon(family);
            assert_eq!(family.color().is_some(), !path.is_empty(), "{family:?}");
            if !path.is_empty() {
                assert!(AppAssets.load(path).unwrap().is_some(), "{path}");
            }
        }
    }

    #[test]
    fn brand_icons_lucide_icons_and_corner_shapes_load() {
        for path in [
            DISCORD_ICON.to_string(),
            "icons/search.svg".to_string(),
            halo_path(96.),
            crop_mask_path(true, 200),
            crop_mask_path(false, 200),
            flag_path(Language::It).to_string(),
            flag_path(Language::En).to_string(),
        ] {
            let bytes = AppAssets.load(&path).unwrap().unwrap();
            assert!(bytes.starts_with(b"<svg"), "{path} is not an SVG");
        }
        assert!(AppAssets.load("shapes/halo-x.svg").unwrap().is_none());
    }

    #[test]
    fn corner_shapes_are_reused_in_steps() {
        assert_eq!(halo_path(97.), halo_path(96.));
        assert_eq!(halo_path(168.), "shapes/halo-168.svg");
    }
}
