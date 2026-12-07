//! Icons the app draws: the full Lucide set from gpui-kit, plus the brand marks
//! of the community links (Discord, TikTok), which Lucide doesn't have.
//! See assets/icons/README.md for where they come from.
//!
//! It also makes, on request, the drawings in the corner of a tweak's card (the
//! light and the ring): GPUI can only clip to rectangles, so these drawings carry
//! the card's rounded corner themselves and nothing shows outside the card.

use std::borrow::Cow;

use gpui_kit::assets::AllAssets;
use gpui_kit::{AssetSource, Result, SharedString};

pub const DISCORD_ICON: &str = "brand/discord.svg";
pub const TIKTOK_ICON: &str = "brand/tiktok.svg";

const BRAND_ICONS: [(&str, &[u8]); 2] = [
    (
        DISCORD_ICON,
        include_bytes!("../../../assets/icons/discord.svg"),
    ),
    (
        TIKTOK_ICON,
        include_bytes!("../../../assets/icons/tiktok.svg"),
    ),
];

/// Size of the corner drawings (px), anchored at the card's bottom-left corner.
pub const CORNER_SIZE: u32 = 220;
/// The card's inner corner: 12 px corners minus the 1 px border.
const CORNER_RADIUS: u32 = 11;

/// The soft light from the card's corner, `radius` px wide (rounded to 4 px, so
/// an animation reuses a few drawings).
pub fn halo_path(radius: f32) -> String {
    format!("shapes/halo-{}.svg", step(radius, 4))
}

/// A thin ring of `radius` px around (`x`, `y`) px from the card's bottom-left corner.
pub fn ring_path(x: f32, y: f32, radius: f32) -> String {
    format!(
        "shapes/ring-{}-{}-{}.svg",
        x.round() as u32,
        y.round() as u32,
        step(radius, 2)
    )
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

/// Draws a corner shape named by `halo_path` or `ring_path`.
fn corner_shape(path: &str) -> Option<String> {
    let s = CORNER_SIZE;
    let open = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{s}\" height=\"{s}\" viewBox=\"0 0 {s} {s}\"><defs>{}",
        corner_clip()
    );
    if let Some(radius) = path
        .strip_prefix("shapes/halo-")
        .and_then(|rest| rest.strip_suffix(".svg"))
    {
        let radius: u32 = radius.parse().ok()?;
        return Some(format!(
            "{open}<radialGradient id=\"light\" gradientUnits=\"userSpaceOnUse\" cx=\"0\" cy=\"{s}\" r=\"{radius}\">\
             <stop offset=\"0\" stop-color=\"#fff\" stop-opacity=\"1\"/>\
             <stop offset=\"0.62\" stop-color=\"#fff\" stop-opacity=\"0.29\"/>\
             <stop offset=\"1\" stop-color=\"#fff\" stop-opacity=\"0\"/></radialGradient></defs>\
             <rect width=\"{s}\" height=\"{s}\" fill=\"url(#light)\" clip-path=\"url(#card)\"/></svg>"
        ));
    }
    let rest = path
        .strip_prefix("shapes/ring-")
        .and_then(|rest| rest.strip_suffix(".svg"))?;
    let numbers: Vec<u32> = rest.split('-').filter_map(|n| n.parse().ok()).collect();
    let [x, y, radius] = numbers[..] else {
        return None;
    };
    Some(format!(
        "{open}</defs><circle cx=\"{x}\" cy=\"{}\" r=\"{radius}\" fill=\"none\" stroke=\"#fff\" stroke-width=\"1.5\" clip-path=\"url(#card)\"/></svg>",
        s.saturating_sub(y)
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
    use super::{AppAssets, DISCORD_ICON, TIKTOK_ICON, crop_mask_path, halo_path, ring_path};
    use gpui_kit::AssetSource as _;

    #[test]
    fn brand_icons_lucide_icons_and_corner_shapes_load() {
        for path in [
            DISCORD_ICON.to_string(),
            TIKTOK_ICON.to_string(),
            "icons/search.svg".to_string(),
            halo_path(96.),
            ring_path(20., 29., 57.),
            crop_mask_path(true, 200),
            crop_mask_path(false, 200),
        ] {
            let bytes = AppAssets.load(&path).unwrap().unwrap();
            assert!(bytes.starts_with(b"<svg"), "{path} is not an SVG");
        }
        assert!(AppAssets.load("shapes/ring-1-2.svg").unwrap().is_none());
    }

    #[test]
    fn corner_shapes_are_reused_in_steps() {
        assert_eq!(halo_path(97.), halo_path(96.));
        assert_eq!(halo_path(168.), "shapes/halo-168.svg");
        assert_eq!(ring_path(20.4, 28.6, 57.), "shapes/ring-20-29-58.svg");
    }
}
