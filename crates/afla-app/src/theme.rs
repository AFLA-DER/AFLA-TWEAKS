//! AFLA TWEAKS colors and fonts, applied both to our views and to gpui-kit components.
//!
//! Layers, from back to front:
//! - `background`: the window itself, behind everything;
//! - `surface`: panels (side menu, cards), each with a thin border and a light top edge;
//! - `raised`: controls, tracks and hovered rows inside a panel;
//! - `selected`: the chosen item (menu entry, option), lifted with a light top edge.
//!
//! The name "AFLA TWEAKS" is always drawn in brand red #FF0033.
//! Every text color keeps at least 4.5:1 contrast on every background it can sit
//! on, hover states included; the tests at the bottom check it. Full rules: `DESIGN.md` in the private docs vault.

use afla_core::look::Rgb;
use afla_core::settings::{Accent, AnimationLevel, Settings, ThemeChoice};
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, BoxShadow, Global, Hsla, point, px, rgb};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub is_dark: bool,
    pub background: Hsla,
    pub surface: Hsla,
    pub raised: Hsla,
    pub selected: Hsla,
    /// Empty part of bars, rings and gauges.
    pub track: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    /// The thin light line along the top edge of panels and selected items.
    pub rim: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub dim: Hsla,
    /// Brand red #FF0033, whatever the accent: the name and its picture.
    pub brand: Hsla,
    /// The app's color (Settings › Appearance), brand red unless the user
    /// picks another: icons, edges, what is chosen, the glow under the mouse.
    pub accent: Hsla,
    /// The accent for small text, readable on this theme's panels.
    pub accent_text: Hsla,
    /// Fill of the main button: with the red a slightly deeper one, so its
    /// white text reads at 4.77:1.
    pub accent_fill: Hsla,
    /// Fill of the main button under the mouse: with the red as bright as
    /// white text allows (4.63:1). The glow around it is the accent.
    pub accent_hover: Hsla,
    /// Text and icons on `accent_fill`: white, or black on a bright accent.
    pub on_accent: Hsla,
    /// How much of the accent goes into a fill under some text, 0 to 1: a
    /// bright accent lights the fill more than the red, so it needs less.
    pub wash: f32,
    /// Red, whatever the accent: errors and warnings.
    pub danger: Hsla,
    /// The same for small text.
    pub danger_text: Hsla,
    /// Green: live data, "all good". A softer take on the
    /// brand #00FF77 on dark themes, so it doesn't glare next to the red.
    pub green: Hsla,
    pub green_text: Hsla,
    /// Color of each risk level (safe, low, medium, high): the dot next to the
    /// level's name, at least 3:1 on the panel. The level's name is plain text.
    pub risk: [Hsla; 4],
    /// The same levels as lights: the glow in a tweak card's corner, its ring
    /// and its edge under the mouse. On Light these stay as bright as on the
    /// dark themes: a dark amber thinned over white turned brown (the
    /// author's report, 1/12/2026). Only the high level keeps its deeper red,
    /// because a bright red thinned over white turns pink.
    pub risk_glow: [Hsla; 4],
    /// The colors of the chart series (see [`Series`]).
    pub series: Series,
    /// The reds of the optimizations counter's flame bar: deep, the brand's,
    /// and a hot tip.
    pub flame: [Hsla; 3],
    /// The reds the flame's number flickers between, readable on the panels
    /// of each theme (the brand red itself is a little too dark on a dark panel).
    pub flame_text: [Hsla; 2],
    /// Shadow under the white knob of the on/off switch.
    pub knob_shadow: Hsla,
    /// Shadow under a panel that floats over the page (Programs bar panels).
    pub float_shadow: Hsla,
    /// Shadow under a bar pinned over scrolling content.
    pub bar_shadow: Hsla,
    /// Shadow along the top inside edge of an element held down.
    pub press_shadow: Hsla,
    /// Rows closer together (Settings › Appearance).
    pub compact: bool,
    /// Strength of every glow (Settings › Appearance): 1 is the base
    /// (100%), 0 none, up to 2 (200%).
    pub glow_factor: f32,
    shadow: Hsla,
}

/// The chart series, the same in every chart, gauge and bar of usage (the
/// author's choice of 1/12/2026: CPU red, memory blue, graphics card green,
/// disk yellow, network violet). Shown in the design catalog; no page draws
/// charts yet. The hues keep away from the risk colors where they can: the
/// blue is deeper than the Low sky blue, the yellow brighter than the Medium
/// amber; the green stays close to the Safe green (DESIGN-SYSTEM.md §3.2).
#[derive(Clone, Copy, Debug)]
pub struct Series {
    pub cpu: Hsla,
    pub memory: Hsla,
    pub gpu: Hsla,
    pub disk: Hsla,
    pub network: Hsla,
}

impl Series {
    /// In the order the charts use: CPU, memory, graphics card, disk, network.
    pub fn all(&self) -> [Hsla; 5] {
        [self.cpu, self.memory, self.gpu, self.disk, self.network]
    }
}

impl Global for Palette {}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// The colors that differ between the two dark themes.
struct DarkLayers {
    background: u32,
    surface: u32,
    raised: u32,
    selected: u32,
    track: u32,
    border: u32,
    border_strong: u32,
    rim: f32,
    shadow: f32,
}

/// A color as the settings and the color picker write it.
pub fn from_rgb(color: Rgb) -> Hsla {
    rgb(color.number()).into()
}

pub fn to_rgb(color: Hsla) -> Rgb {
    let c = gpui_kit::Rgba::from(color);
    Rgb([c.r, c.g, c.b].map(|part| (part.clamp(0., 1.) * 255.).round() as u8))
}

/// The green offered next to the red: the app's own on the dark themes, a
/// deeper one that reads on white.
fn green_accent(dark: bool) -> Hsla {
    color(if dark { 0x00E070 } else { 0x008A43 })
}

/// The two ready accents, red and green, as this theme shows them.
pub fn ready_accents(choice: ThemeChoice) -> [(Accent, Hsla); 2] {
    let p = Palette::new(choice);
    [
        (Accent::Red, p.accent),
        (Accent::Green, green_accent(p.is_dark)),
    ]
}

/// Whether the user's own color does not read on `choice`, which then shows
/// the red.
pub fn accent_refused(choice: ThemeChoice, accent: Accent) -> bool {
    matches!(accent, Accent::Custom(color)
        if Palette::new(choice).accent_contrast(from_rgb(color)) < GRAPHICS)
}

impl Palette {
    /// The theme with the accent the user chose. A color that does not read on
    /// this theme (the picker refuses it, but the theme can change later)
    /// gives way to the red: see [`accent_refused`].
    pub fn with_accent(choice: ThemeChoice, accent: Accent) -> Self {
        let p = Self::new(choice);
        let color = match accent {
            Accent::Red => return p,
            Accent::Green => green_accent(p.is_dark),
            Accent::Custom(color) => from_rgb(color),
        };
        if p.accent_contrast(color) < GRAPHICS {
            return p;
        }
        p.painted(color)
    }

    /// The least contrast of `color` with what is behind the app's icons and
    /// edges: it must reach [`GRAPHICS`].
    pub fn accent_contrast(&self, color: Hsla) -> f32 {
        [self.background, self.surface, self.raised, self.selected]
            .into_iter()
            .map(|bg| contrast(color, bg))
            .fold(f32::INFINITY, f32::min)
    }

    /// `color` itself when it reads as accent on this theme; otherwise the
    /// same hue, lighter on the dark themes and darker on the light one.
    pub fn nearest_readable(&self, mut color: Hsla) -> Hsla {
        color.a = 1.;
        while self.accent_contrast(color) < GRAPHICS && (0.0..=1.0).contains(&color.l) {
            color.l += self.away();
        }
        color.l = color.l.clamp(0., 1.);
        color
    }

    /// A small step of lightness away from this theme's panels.
    fn away(&self) -> f32 {
        if self.is_dark { 0.005 } else { -0.005 }
    }

    /// The same theme with `accent` in place of the red, and every variant of
    /// it worked out so that the texts keep their contrast.
    fn painted(self, accent: Hsla) -> Self {
        let mut painted = self.filled(accent);
        // Less of the accent in the fills, then lighter (or darker) words,
        // until every text on them reads.
        painted.accent_text = accent;
        while painted.wash > 0.1 && !painted.texts_read(false) {
            painted.wash -= 0.05;
        }
        while (0.02..=0.98).contains(&painted.accent_text.l) && !painted.texts_read(true) {
            painted.accent_text.l += painted.away();
        }
        painted
    }

    /// The same theme with its main button in `accent`, and the text that
    /// reads on it.
    fn filled(mut self, accent: Hsla) -> Self {
        self.accent = accent;
        // The fill keeps the color and takes the text that reads best on it;
        // then it moves away from the text until that reads when held down too.
        let (black, white) = (gpui_kit::black(), color(0xFFFFFF));
        let dark_text = contrast(accent, black) > contrast(accent, white);
        self.on_accent = if dark_text { black } else { white };
        let step = if dark_text { 0.005 } else { -0.005 };
        self.accent_fill = accent;
        loop {
            let fill = self.accent_fill;
            self.accent_hover = Hsla {
                l: (fill.l + 6. * step).clamp(0., 1.),
                ..fill
            };
            let reads = [fill, self.accent_hover]
                .into_iter()
                .flat_map(|bg| [bg, crate::widgets::pressed(bg, &self)])
                .all(|bg| contrast(self.on_accent, bg) >= TEXT);
            if reads || !(0.0..=1.0).contains(&(fill.l + step)) {
                break;
            }
            self.accent_fill.l += step;
        }
        self
    }

    /// The same theme with its main button in the color of a risk level. The
    /// high one takes the brand's red button, with its white text.
    pub fn risk_button(self, level: usize) -> Self {
        if level < 3 {
            return self.filled(self.risk[level]);
        }
        Self {
            accent: self.danger,
            accent_fill: color(0xE6002E),
            accent_hover: color(0xEA002F),
            on_accent: color(0xFFFFFF),
            ..self
        }
    }

    /// Whether every text reads: the ones in the accent, or all the others.
    fn texts_read(&self, accent: bool) -> bool {
        pairs(self)
            .into_iter()
            .filter(|(_, fg, _)| (*fg == self.accent_text) == accent)
            .all(|(_, fg, bg)| contrast(fg, bg) >= TEXT)
    }

    /// A fill of the accent under some text.
    pub fn accent_wash(&self, amount: f32) -> Hsla {
        self.accent.opacity(amount * self.wash)
    }

    pub fn new(choice: ThemeChoice) -> Self {
        match choice {
            // Neutral charcoal: panels on a slightly deeper base, clearly lighter than OLED black.
            ThemeChoice::Dark => Self::dark(DarkLayers {
                background: 0x121213,
                surface: 0x19191B,
                raised: 0x212123,
                selected: 0x272729,
                track: 0x2C2C2F,
                border: 0x262628,
                border_strong: 0x353538,
                rim: 0.07,
                shadow: 0.38,
            }),
            ThemeChoice::Oled => Self::dark(DarkLayers {
                background: 0x000000,
                // Not darker: on panels below about #0E0E0E GPUI's renderer gets the
                // transparency of gradients and glows wrong, and the desktop shows
                // through (measured with PrintWindow; #0B0B0C left thousands of holes).
                surface: 0x0E0E0F,
                raised: 0x151516,
                selected: 0x1B1B1D,
                track: 0x202022,
                border: 0x1C1C1E,
                border_strong: 0x2B2B2E,
                rim: 0.06,
                shadow: 0.6,
            }),
            ThemeChoice::Light => Self {
                is_dark: false,
                background: color(0xF2F2F3),
                surface: color(0xFFFFFF),
                raised: color(0xF2F2F3),
                selected: color(0xE9E9EB),
                track: color(0xE5E5E8),
                border: color(0xE2E2E5),
                border_strong: color(0xD1D1D5),
                rim: gpui_kit::hsla(0.0, 0.0, 1.0, 0.9),
                text: color(0x161618),
                muted: color(0x545459),
                // 4.5:1 also on a chosen row under the mouse.
                dim: color(0x616167),
                brand: color(0xFF0033),
                accent: color(0xFF0033),
                on_accent: color(0xFFFFFF),
                wash: 1.0,
                danger: color(0xFF0033),
                compact: false,
                accent_text: color(0xB80025),
                danger_text: color(0xB80025),
                accent_fill: color(0xE6002E),
                accent_hover: color(0xEA002F),
                green: color(0x00A651),
                // 4.9:1 even on the green tint of a badge over a chosen card.
                green_text: color(0x006A33),
                // Medium: the brightest amber that still reads at 3:1 on white
                // (3.19:1); #C77A00 looked brown.
                risk: [
                    color(0x00A651),
                    color(0x0284C7),
                    color(0xD97706),
                    color(0xD0002A),
                ],
                risk_glow: [
                    color(0x00E070),
                    color(0x38BDF8),
                    color(0xFFB020),
                    color(0xD0002A),
                ],
                series: Series {
                    cpu: color(0xFF0033),
                    memory: color(0x2952E3),
                    gpu: color(0x047857),
                    // Gold rather than the olive #A08200: a yellow can't read at
                    // 3:1 on white, this is the lightest that does (3.03:1).
                    disk: color(0xC28A00),
                    network: color(0x7C3AED),
                },
                flame: [color(0xB80026), color(0xE6002E), color(0xFF3344)],
                flame_text: [color(0xC8002B), color(0xE0102F)],
                knob_shadow: gpui_kit::hsla(0.0, 0.0, 0.0, 0.35),
                float_shadow: gpui_kit::hsla(0.0, 0.0, 0.0, 0.45),
                bar_shadow: gpui_kit::hsla(0.0, 0.0, 0.0, 0.35),
                press_shadow: gpui_kit::hsla(0.0, 0.0, 0.0, 0.18),
                glow_factor: 1.0,
                shadow: gpui_kit::hsla(0.0, 0.0, 0.0, 0.07),
            },
        }
    }

    fn dark(layers: DarkLayers) -> Self {
        Self {
            is_dark: true,
            background: color(layers.background),
            surface: color(layers.surface),
            raised: color(layers.raised),
            selected: color(layers.selected),
            track: color(layers.track),
            border: color(layers.border),
            border_strong: color(layers.border_strong),
            rim: gpui_kit::hsla(0.0, 0.0, 1.0, layers.rim),
            text: color(0xEDEDEF),
            muted: color(0xADADB2),
            // 4.5:1 also on a chosen row under the mouse (red-tinted `selected`).
            dim: color(0x97979D),
            brand: color(0xFF0033),
            accent: color(0xFF0033),
            on_accent: color(0xFFFFFF),
            wash: 1.0,
            danger: color(0xFF0033),
            compact: false,
            // A true red, not pink (the user's choice), still 4.5:1 on the panels,
            // the red tints of badges and notices and hovered buttons.
            accent_text: color(0xFF3340),
            danger_text: color(0xFF3340),
            accent_fill: color(0xE6002E),
            accent_hover: color(0xEA002F),
            green: color(0x00E070),
            green_text: color(0x00E070),
            risk: [
                color(0x00E070),
                color(0x38BDF8),
                color(0xFFB020),
                color(0xFF3340),
            ],
            risk_glow: [
                color(0x00E070),
                color(0x38BDF8),
                color(0xFFB020),
                color(0xFF3340),
            ],
            series: Series {
                cpu: color(0xFF0033),
                memory: color(0x4F7BFF),
                gpu: color(0x34D399),
                disk: color(0xFACC15),
                network: color(0xA78BFA),
            },
            flame: [color(0xC80028), color(0xFF0033), color(0xFF4A3A)],
            flame_text: [color(0xFF3340), color(0xFF4545)],
            knob_shadow: gpui_kit::hsla(0.0, 0.0, 0.0, 0.35),
            float_shadow: gpui_kit::hsla(0.0, 0.0, 0.0, 0.45),
            bar_shadow: gpui_kit::hsla(0.0, 0.0, 0.0, 0.35),
            press_shadow: gpui_kit::hsla(0.0, 0.0, 0.0, 0.45),
            glow_factor: 1.0,
            shadow: gpui_kit::hsla(0.0, 0.0, 0.0, layers.shadow),
        }
    }

    /// The light line along the top inside edge.
    fn rim_line(&self) -> BoxShadow {
        BoxShadow {
            color: self.rim,
            offset: point(px(0.), px(1.)),
            blur_radius: px(1.),
            spread_radius: px(0.),
            inset: true,
        }
    }

    /// Panels and cards: top edge plus a soft drop shadow.
    pub fn card_shadow(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: self.shadow,
                offset: point(px(0.), px(8.)),
                blur_radius: px(24.),
                spread_radius: px(-6.),
                inset: false,
            },
            self.rim_line(),
        ]
    }

    /// Selected items: top edge plus a tight shadow, so they look lifted.
    pub fn selected_shadow(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: self.shadow,
                offset: point(px(0.), px(1.)),
                blur_radius: px(3.),
                spread_radius: px(0.),
                inset: false,
            },
            self.rim_line(),
        ]
    }

    /// Glow used behind highlighted elements.
    pub fn glow(&self, strength: f32) -> Vec<BoxShadow> {
        let alpha = if self.is_dark { 0.55 } else { 0.30 } * strength * self.glow_factor;
        vec![BoxShadow {
            color: self.accent.opacity(alpha),
            offset: point(px(0.), px(0.)),
            blur_radius: px(48.),
            spread_radius: px(0.),
            inset: false,
        }]
    }
}

/// Scrollbar thumb: clearly visible on the page and on panels (at least 3:1,
/// checked by the tests below), opaque so nothing shows through it.
pub fn scrollbar_thumb(p: &Palette) -> Hsla {
    p.background.blend(p.dim.opacity(0.8))
}

/// Strength of the glow around every floating panel (menus, panels under a
/// title-bar button, the welcome card): one value for all (DESIGN-SYSTEM.md §11).
pub const PANEL_GLOW: f32 = 0.30;

/// The layout unit (1 rem) at 100%, in pixels. Spacing steps are a quarter of it
/// (`p_1` = 4 px), and gpui-kit components are designed around it.
pub const REM_PX: f32 = 16.;
/// Normal interface text at 100%, in pixels (`text_sm` and unstyled text).
pub const TEXT_PX: f32 = 14.;

/// Applies the theme, fonts and motion preference to the whole app.
pub fn apply(settings: &Settings, cx: &mut App) {
    let mut p = Palette::with_accent(settings.theme, settings.accent);
    p.glow_factor = settings.glow_factor();
    p.compact = settings.compact_rows;
    cx.set_global(p);
    let level = settings
        .animations
        .resolve(crate::settings_store::windows_animations(cx));
    cx.set_reduce_motion(level == AnimationLevel::Off);

    Theme::change(
        if p.is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    Theme::update(cx, |theme| {
        theme.font_family = settings.font.family().into();
        theme.mono_font_family = "JetBrains Mono".into();
        // The root element uses this as its rem size, so all text and spacing follow it.
        theme.font_size = px(REM_PX * settings.text_factor());

        theme.background = p.background;
        theme.foreground = p.text;
        theme.border = p.border;
        theme.window_border = p.border;
        theme.input = p.border_strong;

        theme.muted = p.raised;
        theme.muted_foreground = p.muted;
        theme.accent = p.raised;
        theme.accent_foreground = p.text;
        theme.secondary = p.raised;
        theme.secondary_hover = p.selected;
        theme.secondary_active = p.selected;
        theme.popover = p.surface;
        theme.popover_foreground = p.text;

        theme.primary = p.accent_fill;
        theme.primary_hover = p.accent;
        theme.primary_active = p.accent;
        theme.primary_foreground = p.on_accent;
        theme.ring = p.accent;
        theme.slider_bar = p.accent;
        theme.slider_thumb = color(0xFFFFFF);
        theme.caret = p.accent;
        theme.selection = p.accent.opacity(0.3);
        theme.success = p.green;
        theme.danger = p.danger;

        theme.title_bar = p.background;
        theme.title_bar_border = p.background;

        theme.table = p.surface;
        theme.table_head = p.surface;
        theme.table_head_foreground = p.muted;
        theme.table_even = p.raised.opacity(0.45);
        theme.table_hover = p.selected;
        theme.table_active = p.accent_wash(0.14);
        theme.table_active_border = p.accent;
        theme.table_row_border = p.border;

        // `theme.list` is the list settings; the list color lives on `colors`.
        theme.colors.list = p.surface;
        theme.list_hover = p.selected;
        theme.list_active = p.accent_wash(0.14);
        theme.list_active_border = p.accent;

        // Scrollbars always visible, as in classic Windows apps.
        theme.scrollbar_mode = ScrollbarMode::Always;
        theme.scrollbar_thumb = scrollbar_thumb(&p);
        // Under the mouse and while dragged the thumb takes the accent.
        theme.scrollbar_thumb_hover = p.accent;
        theme.chart_grid = p.border;

        theme.radius = px(crate::widgets::R_CONTROL);
        theme.radius_lg = px(crate::widgets::R_PANEL);
    });
}

/// The least contrast of a text with its background (WCAG AA).
pub const TEXT: f32 = 4.5;
/// The least contrast of icons, edges, scrollbars and chart lines.
pub const GRAPHICS: f32 = 3.;

/// The WCAG contrast ratio of two colors (1 to 21). The tests below hold every
/// text color to it; the skills lab shows it next to each color.
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let luminance = |color: Hsla| {
        let c = gpui_kit::Rgba::from(color);
        let linear = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Every text and what is behind it: what it is, its color, the background.
/// All must read at [`TEXT`], the accent tints under the mouse included.
fn pairs(p: &Palette) -> Vec<(&'static str, Hsla, Hsla)> {
    use crate::widgets::{card_tint, hover_tint, pressed, tint};
    let accent = p.accent;
    let wash = |bg: Hsla, amount: f32| bg.blend(p.accent_wash(amount));
    let white = p.on_accent;
    let lit = |bg: Hsla| tint(bg, accent, hover_tint(p));
    let over = |bg: Hsla, color: Hsla, amount: f32| bg.blend(color.opacity(amount));
    let chosen_segment = if p.is_dark { p.selected } else { p.surface };
    let mut pairs = Vec::new();
    for (name, bg) in [
        ("background", p.background),
        ("surface", p.surface),
        ("raised", p.raised),
        ("selected", p.selected),
    ] {
        pairs.push((name, p.text, bg));
        pairs.push((name, p.muted, bg));
        pairs.push((name, p.dim, bg));
    }
    pairs.extend([
        ("accent text on surface", p.accent_text, p.surface),
        ("green text on surface", p.green_text, p.surface),
        (
            "accent badge on surface",
            p.accent_text,
            wash(p.surface, 0.12),
        ),
        (
            "accent badge on the page",
            p.accent_text,
            wash(p.background, 0.12),
        ),
        (
            "green badge on surface",
            p.green_text,
            over(p.surface, p.green, 0.12),
        ),
        (
            "green badge on a chosen card",
            p.green_text,
            over(p.selected, p.green, 0.12),
        ),
        (
            "green badge on a chosen card under the mouse",
            p.green_text,
            over(lit(p.selected), p.green, 0.12),
        ),
        ("grey badge", p.muted, p.raised),
        (
            "success notice",
            p.green_text,
            over(p.surface, p.green_text, 0.10),
        ),
        ("error text on surface", p.danger_text, p.surface),
        ("error text on the page", p.danger_text, p.background),
        ("error notice", p.text, over(p.surface, p.danger_text, 0.10)),
        ("main button", white, p.accent_fill),
        (
            "main button under the mouse",
            white,
            tint(p.accent_fill, p.accent_hover, 1.0),
        ),
        ("secondary button under the mouse", p.text, lit(p.raised)),
        ("danger button", p.text, wash(p.surface, 0.08)),
        (
            "danger button under the mouse",
            p.text,
            lit(wash(p.surface, 0.08)),
        ),
        ("ghost button under the mouse", p.text, lit(p.surface)),
        ("link button under the mouse", p.text, lit(p.background)),
        ("option under the mouse", p.muted, lit(p.background)),
        ("chosen option under the mouse", p.text, lit(chosen_segment)),
        ("row under the mouse", p.text, lit(p.surface)),
        ("row under the mouse, small text", p.dim, lit(p.surface)),
        // Held down: the fill under the mouse, a little deeper (glow()).
        (
            "main button held down",
            white,
            pressed(tint(p.accent_fill, p.accent_hover, 1.0), p),
        ),
        (
            "secondary button held down",
            p.text,
            pressed(lit(p.raised), p),
        ),
        (
            "danger button held down",
            p.text,
            pressed(lit(wash(p.surface, 0.08)), p),
        ),
        ("ghost button held down", p.text, pressed(lit(p.surface), p)),
        ("option held down", p.muted, pressed(lit(p.background), p)),
        (
            "row held down, small text",
            p.dim,
            pressed(lit(p.surface), p),
        ),
        ("chosen row under the mouse", p.text, lit(p.selected)),
        (
            "chosen row under the mouse, small text",
            p.dim,
            lit(p.selected),
        ),
        ("card under the mouse", p.muted, lit(p.surface)),
        ("chosen card under the mouse", p.muted, lit(p.selected)),
        (
            "dashboard tile under the mouse",
            p.muted,
            tint(p.surface, accent, card_tint(p)),
        ),
        (
            "link text on a dashboard tile under the mouse",
            p.accent_text,
            tint(p.surface, accent, card_tint(p)),
        ),
        (
            "green text on a clickable card under the mouse",
            p.green_text,
            tint(p.surface, accent, card_tint(p)),
        ),
        ("search box under the mouse", p.dim, lit(p.surface)),
        ("slider OFF word", p.muted, p.raised),
        ("slider OFF word under the mouse", p.muted, lit(p.raised)),
        ("slider ON word under the mouse", white, p.accent_hover),
        ("shortcut being recorded", p.text, wash(p.surface, 0.10)),
        (
            "shortcut being recorded, under the mouse",
            p.text,
            lit(wash(p.surface, 0.10)),
        ),
        ("search landing band", p.dim, wash(p.surface, 0.14)),
        (
            "dashboard hero corner",
            p.dim,
            wash(p.surface, if p.is_dark { 0.06 } else { 0.03 }),
        ),
        (
            "support box corner",
            p.muted,
            wash(p.surface, if p.is_dark { 0.16 } else { 0.08 }),
        ),
        ("selected table row", p.muted, wash(p.surface, 0.14)),
        (
            "striped table row",
            p.muted,
            over(p.surface, p.raised, 0.45),
        ),
    ]);
    // A tweak's card under the mouse, lit in the corner by its risk color: the
    // level's name sits where the light is at most 26%, the explanation 21%
    // (light strengths in optimize_page.rs, shapes in assets/shapes).
    let names = [
        (
            "risk name in the safe light",
            "explanation in the safe light",
        ),
        ("risk name in the low light", "explanation in the low light"),
        (
            "risk name in the medium light",
            "explanation in the medium light",
        ),
        (
            "risk name in the high light",
            "explanation in the high light",
        ),
    ];
    for (risk, (name, explanation)) in p.risk_glow.into_iter().zip(names) {
        let card = tint(p.surface, risk, card_tint(p));
        pairs.push((name, p.text, over(card, risk, 0.26)));
        pairs.push((explanation, p.muted, over(card, risk, 0.21)));
    }
    // The optimizations counter burning when all are on (home.rs).
    let [hot, hotter] = p.flame_text;
    for flame in [hot, hotter, hot.blend(hotter.opacity(0.5))] {
        pairs.push(("flame number on a panel", flame, p.surface));
    }
    pairs
}

#[cfg(test)]
mod contrast_tests {
    //! Every text color must read at 4.5:1 (WCAG AA) on every background it can
    //! sit on, in all three themes, including the red tints under the mouse.

    use super::*;

    const THEMES: [ThemeChoice; 3] = [ThemeChoice::Dark, ThemeChoice::Oled, ThemeChoice::Light];

    fn ratio(a: Hsla, b: Hsla) -> f32 {
        contrast(a, b)
    }

    #[test]
    fn the_button_of_each_risk_level_reads() {
        for choice in THEMES {
            for risk in 0..4 {
                let p = Palette::with_accent(choice, Accent::Green).risk_button(risk);
                for fill in [p.accent_fill, p.accent_hover] {
                    let held = crate::widgets::pressed(fill, &p);
                    assert!(ratio(p.on_accent, fill) >= TEXT, "{choice:?} {risk:?}");
                    assert!(ratio(p.on_accent, held) >= TEXT, "{choice:?} {risk:?}");
                }
            }
        }
    }

    #[test]
    fn every_text_color_reads_at_4_5_to_1() {
        // The presets, and every hue at several strengths: what the picker
        // refuses becomes its closest readable color.
        let mut accents = vec![Accent::Red, Accent::Green];
        for hue in 0..24 {
            for saturation in [0., 0.5, 1.] {
                for lightness in [0., 0.25, 0.5, 0.75, 1.] {
                    accents.push(Accent::Custom(to_rgb(gpui_kit::hsla(
                        hue as f32 / 24.,
                        saturation,
                        lightness,
                        1.,
                    ))));
                }
            }
        }
        let mut failures = Vec::new();
        for choice in THEMES {
            for accent in &accents {
                let p = Palette::with_accent(choice, *accent);
                for (what, fg, bg) in pairs(&p) {
                    let r = ratio(fg, bg);
                    if r < TEXT {
                        failures.push(format!("{choice:?}, {accent:?}: {what} = {r:.2}:1"));
                    }
                }
                let r = p.accent_contrast(p.accent);
                let red = *accent == Accent::Red || super::accent_refused(choice, *accent);
                if r < GRAPHICS && !red {
                    failures.push(format!("{choice:?}, {accent:?}: the accent = {r:.2}:1"));
                }
            }
        }
        // A color that does not read gives way to the red, only where it doesn't.
        let blue = Accent::Custom(to_rgb(super::color(0x1234AB)));
        assert!(super::accent_refused(ThemeChoice::Dark, blue));
        assert!(!super::accent_refused(ThemeChoice::Light, blue));
        let dark = Palette::with_accent(ThemeChoice::Dark, blue);
        assert_eq!(dark.accent, dark.brand);
        failures.truncate(40);
        assert!(
            failures.is_empty(),
            "Text below 4.5:1:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn scrollbars_stand_out_at_3_to_1() {
        for choice in THEMES {
            let p = Palette::new(choice);
            let thumb = scrollbar_thumb(&p);
            for (what, bg) in [("page", p.background), ("panel", p.surface)] {
                let r = ratio(thumb, bg);
                assert!(
                    r >= GRAPHICS,
                    "{choice:?}: scrollbar on the {what} = {r:.2}:1"
                );
            }
        }
    }

    #[test]
    fn chart_lines_stand_out_at_3_to_1() {
        for choice in THEMES {
            let p = Palette::new(choice);
            for (what, line) in ["CPU", "memory", "graphics card", "disk", "network"]
                .into_iter()
                .zip(p.series.all())
            {
                let r = ratio(line, p.surface);
                assert!(
                    r >= GRAPHICS,
                    "{choice:?}: {what} line on a panel = {r:.2}:1"
                );
            }
        }
    }

    #[test]
    fn contrast_formula_matches_known_values() {
        // Black on white is 21:1; brand red on white is 3.96:1.
        assert!((ratio(color(0x000000), color(0xFFFFFF)) - 21.0).abs() < 0.01);
        assert!((ratio(color(0xFF0033), color(0xFFFFFF)) - 3.96).abs() < 0.01);
    }
}
