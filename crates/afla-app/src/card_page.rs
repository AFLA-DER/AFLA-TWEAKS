//! "Your card": the profile and what the app did, on a laminated card of black
//! carbon fiber lit in the app's red, that leans under the mouse, moves a little while it is held and leaves the app
//! as a picture (the user's request, 24/12/2026).
//!
//! The drawing is one SVG. On the page `afla_core::card` tilts and lights it,
//! away from the window's thread, only while something moves; the picture to
//! share is the same drawing, flat.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use afla_core::card::{Face, Order, Pose, ROOM, paint};
use afla_core::log::LogTag;
use afla_core::monitor::Part;
use afla_core::settings::{Settings, UiMode};
use afla_core::tweaks::TweakCount;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::card as text;
use crate::motion::Motion;
use crate::pages::Page;
use crate::profile::{AvatarLook, lucide, profile};
use crate::settings_store::{self, notice, tweak_journal};
use crate::switch::switch;
use crate::widgets::*;

/// The card in the units of its drawing.
const WIDTH: f32 = 860.;
const HEIGHT: f32 = 540.;
/// The shared picture's pixels for each unit.
const SHARED: f32 = 2.;
/// The widest it shows on the page, and the room above and below it.
const SHOWN_MAX: f32 = 780.;
const STAGE_ROOM: f32 = 16.;
/// What stands above and under it in the window.
const AROUND: f32 = 250.;
/// How far it follows the mouse while it is held.
const HELD_MAX: f32 = 46.;
/// The light crosses it by itself: how long it takes, and how often.
const SWEEP: Duration = Duration::from_millis(1900);
const SWEEP_EVERY: Duration = Duration::from_secs(7);
/// The light on the right of the card, out of it.
const AWAY: f32 = 1.9;
/// Where the light rests, and where it lies on the shared picture.
const REST: Pose = Pose {
    yaw: 0.,
    pitch: 0.,
    light: -0.55,
};

/// Everything written on it.
#[derive(Clone, Debug, PartialEq)]
struct Facts {
    name: String,
    named: bool,
    avatar: AvatarLook,
    round: bool,
    /// The labels and values of the row at the bottom.
    numbers: Vec<(String, String)>,
    line: String,
    pc: Vec<String>,
}

#[derive(Default)]
pub struct CardState {
    /// Asked for the backups since the page opened.
    pub asked: bool,
    /// When each backup was made.
    backups: Vec<u64>,
    /// The names of the processor and of the graphics cards.
    pc: Vec<String>,
    /// They were read: the drawing is made once, with all of them.
    read: bool,
    /// What the drawing was made from, and its width in pixels.
    made: Option<(Facts, u32)>,
    face: Option<Arc<Face>>,
    /// The picture to share, once it is written.
    shared: Option<Arc<Shared>>,
    drawing: bool,
    /// What is on the page, and what the graphics card can forget.
    image: Option<Arc<RenderImage>>,
    old: Vec<Arc<RenderImage>>,
    painting: bool,
    pose: Pose,
    painted: Option<Pose>,
    /// Where the mouse is on the card, from -1 to 1; none: elsewhere.
    over: Option<(f32, f32)>,
    held: Option<Point<Pixels>>,
    offset: Point<Pixels>,
    /// Windows is dragging the picture: this window doesn't take it as a
    /// new profile picture.
    pub dragging: bool,
    stage: Rc<Cell<Bounds<Pixels>>>,
    last: Option<Instant>,
    sweep: Option<Instant>,
    sweep_waits: bool,
}

struct Shared {
    /// Its file, to drag; none when it could not be written.
    path: Option<PathBuf>,
    file_name: String,
    png: Vec<u8>,
    shadow: afla_system::drag::Shadow,
}

fn facts(app: &AflaApp, s: Settings, cx: &App) -> Facts {
    let at = s.language as usize;
    let profile = profile(cx);
    let journal = tweak_journal(cx);
    let visible: Vec<_> = app
        .tweaks
        .iter()
        .filter(|(id, _)| s.mode == UiMode::Pro || !id.pro_only())
        .cloned()
        .collect();
    let tweaks = TweakCount::of(&visible, &journal);
    let backups = &app.card.backups;
    let since = backups.iter().copied().min();
    let mode = match s.mode {
        UiMode::Base => "Base",
        UiMode::Pro => "Pro",
    };
    let mut numbers = vec![
        (
            text::TWEAKS[at].to_string(),
            format!("{}/{}", tweaks.on, tweaks.total),
        ),
        (text::BACKUPS[at].to_string(), backups.len().to_string()),
        (text::MODE[at].to_string(), mode.to_string()),
    ];
    if let Some(since) = since {
        let day = settings_store::format_time(since);
        let day = day.split(' ').next().unwrap_or_default().to_string();
        numbers.push((text::SINCE[at].to_string(), day));
    }
    let pc = if s.card_pc {
        app.card.pc.clone()
    } else {
        Vec::new()
    };
    let name = profile.display_name().map(str::to_string);
    Facts {
        named: name.is_some(),
        name: name.unwrap_or_else(|| text::NO_NAME[at].to_string()),
        avatar: AvatarLook::of(&profile.avatar),
        round: profile.shape == afla_core::profile::AvatarShape::Circle,
        numbers,
        line: format!("AFLA TWEAKS {}", env!("CARGO_PKG_VERSION")),
        pc,
    }
}

/// The page opened: reads again what is written on the card.
fn opened(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let list = cx.background_executor().spawn(async {
        let backups = settings_store::list_backups();
        let backups: Vec<u64> = backups.iter().map(|one| one.created_unix).collect();
        (backups, pc_names())
    });
    cx.spawn(async move |this, cx| {
        let (backups, pc) = list.await;
        let _ = this.update(cx, |this, cx| {
            this.card.backups = backups;
            this.card.pc = pc;
            this.card.read = true;
            cx.notify();
        });
    })
    .detach();
    app.card.sweep = None;
    app.card.last = None;
}

fn pc_names() -> Vec<String> {
    let parts = afla_system::sensors::Sensors::open().map(|sensors| sensors.parts());
    let parts = parts.unwrap_or_default();
    let cards = (0..4).map(Part::Gpu);
    std::iter::once(Part::Cpu)
        .chain(cards)
        .filter_map(|part| parts.names.get(&part).cloned())
        .filter(|name| !name.is_empty())
        .take(3)
        .collect()
}

// ------------------------------------------------------------- The drawing

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The app's wings and "A" from the home page's logo, its red, without the glow
/// and the name under them: that picture is the largest there is of them.
static EMBLEM: LazyLock<String> = LazyLock::new(|| {
    let logo = image::load_from_memory(include_bytes!("../../../assets/home-logo.png"));
    let Ok(logo) = logo else { return String::new() };
    let mut wings = logo.crop_imm(200, 90, 800, 424).to_rgba8();
    for pixel in wings.pixels_mut() {
        // The glow is see-through, the lines aren't.
        let solid = (f32::from(pixel.0[3]) - GLOW) / (255. - GLOW);
        pixel.0 = [255, 0, 51, (solid.max(0.) * 255.) as u8];
    }
    let mut png = std::io::Cursor::new(Vec::new());
    let _ = wings.write_to(&mut png, image::ImageFormat::Png);
    BASE64.encode(png.into_inner())
});
/// The app's own red, whatever accent the user chose.
const RED: &str = "#FF0033";
/// How solid the logo's glow is at most.
const GLOW: f32 = 170.;

/// The wings, `size` units wide around `x`, `y`.
fn emblem(x: f32, y: f32, size: f32, opacity: f32) -> String {
    let high = size * 0.53;
    format!(
        r#"<image x="{}" y="{}" width="{size}" height="{high}" opacity="{opacity}" href="data:image/png;base64,{}"/>"#,
        x - size / 2.,
        y - high / 2.,
        *EMBLEM
    )
}

/// The picture as part of the drawing.
fn picture(facts: &Facts, assets: &Arc<dyn AssetSource>) -> String {
    let (x, y, size) = (56., 118., 176.);
    let radius = if facts.round {
        size / 2.
    } else {
        crate::profile::rounded_radius(size)
    };
    let middle = (x + size / 2., y + size / 2.);
    let within = |mime: &str, bytes: &[u8], share: f32| {
        let side = size * share;
        format!(
            r##"<image x="{}" y="{}" width="{side}" height="{side}" preserveAspectRatio="xMidYMid slice" clip-path="url(#avatar)" href="data:{mime};base64,{}"/>"##,
            middle.0 - side / 2.,
            middle.1 - side / 2.,
            BASE64.encode(bytes),
        )
    };
    let drawn = match &facts.avatar {
        // Through the same reader as the profile, whatever its format.
        AvatarLook::Image(path) => small_png(path).map(|png| within("image/png", &png, 1.)),
        AvatarLook::Icon(icon) => lucide(*icon).and_then(|icon| {
            let svg = assets.load(&icon.path()).ok()??;
            let svg = String::from_utf8_lossy(&svg).replace("currentColor", "#fff");
            Some(within("image/svg+xml", svg.as_bytes(), 0.5))
        }),
    }
    .unwrap_or_else(|| emblem(middle.0, middle.1, size * 0.84, 1.));
    format!(
        r##"<clipPath id="avatar"><rect x="{x}" y="{y}" width="{size}" height="{size}" rx="{radius}"/></clipPath>
<rect x="{x}" y="{y}" width="{size}" height="{size}" rx="{radius}" fill="#000"/>
{drawn}
<rect x="{x}" y="{y}" width="{size}" height="{size}" rx="{radius}" fill="none" stroke="{RED}" stroke-width="4"/>"##
    )
}

fn small_png(path: &Path) -> Option<Vec<u8>> {
    let picture = image::open(path).ok()?.thumbnail(512, 512);
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// The less important words.
const SOFT: &str = "#B4B4BC";

fn svg(facts: &Facts, assets: &Arc<dyn AssetSource>) -> String {
    let words = |x: f32, y: f32, size: f32, weight: u32, color: &str, words: &str| {
        format!(
            r##"<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" fill="{color}">{}</text>"##,
            escaped(words)
        )
    };
    // A long name gets smaller letters: the room is the same.
    let name_size = (WIDTH - 56. - 268.) / name_width(&facts.name).max(1.);
    let name_size = name_size.min(66.);
    let room = (WIDTH - 112.) / facts.numbers.len().max(1) as f32;
    let numbers: String = facts
        .numbers
        .iter()
        .enumerate()
        .map(|(n, (label, value))| {
            let x = 56. + room * n as f32;
            words(x, 428., 17., 500, SOFT, label) + &words(x, 470., 30., 800, "#fff", value)
        })
        .collect();
    let pc: String = facts
        .pc
        .iter()
        .enumerate()
        .map(|(n, name)| words(270., 262. + 26. * n as f32, 19., 500, SOFT, name))
        .collect();
    let name_y = if facts.pc.is_empty() { 224. } else { 200. };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" font-family="Archivo">
<filter id="halo" x="-10%" y="-10%" width="120%" height="120%"><feGaussianBlur in="SourceAlpha" stdDeviation="7"/><feComponentTransfer result="dark"><feFuncA type="linear" slope="2.2"/></feComponentTransfer><feMerge><feMergeNode in="dark"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
{big}<g filter="url(#halo)">{small}{brand}{picture}{name}{pc}
<path d="M56 384 H{line_end}" stroke="{RED}" stroke-opacity="0.7" stroke-width="1.5"/>
{numbers}{version}</g>
</svg>"##,
        big = emblem(610., 236., 760., 0.16),
        small = emblem(100., 62., 92., 1.),
        brand = words(160., 70., 22., 800, RED, "AFLA TWEAKS"),
        picture = picture(facts, assets),
        name = words(
            268.,
            name_y,
            name_size,
            800,
            if facts.named { "#fff" } else { SOFT },
            &facts.name
        ),
        line_end = WIDTH - 56.,
        version = format_args!(
            r##"<text x="{}" y="72" text-anchor="end" font-size="17" font-family="JetBrains Mono" font-weight="500" fill="{SOFT}">{}</text>"##,
            WIDTH - 56.,
            escaped(facts.line.trim_start_matches("AFLA TWEAKS "))
        ),
    )
}

/// The app's fonts, then Windows' for the names they can't write.
static FONTS: LazyLock<Arc<resvg::usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut fonts = resvg::usvg::fontdb::Database::new();
    fonts.load_system_fonts();
    for font in crate::FONTS {
        fonts.load_font_data(font.to_vec());
    }
    Arc::new(fonts)
});

/// How wide a name is, for each unit of its letters' size.
fn name_width(name: &str) -> f32 {
    let name = escaped(name);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9000 200" font-family="Archivo"><text y="100" font-size="100" font-weight="800">{name}</text></svg>"#
    );
    let tree = resvg::usvg::Tree::from_str(&svg, &options());
    tree.map_or(0., |tree| tree.root().bounding_box().right() / 100.)
}

fn options() -> resvg::usvg::Options<'static> {
    resvg::usvg::Options {
        fontdb: FONTS.clone(),
        font_family: "Archivo".into(),
        ..Default::default()
    }
}

/// The drawing in pixels, `width` wide: only what is printed on the carbon.
fn draw(svg: &str, width: u32) -> Option<Face> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(svg, &options()).ok()?;
    let scale = width as f32 / WIDTH;
    let height = (HEIGHT * scale).round() as u32;
    let mut pixels = tiny_skia::Pixmap::new(width, height)?;
    let turn = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, turn, &mut pixels.as_mut());
    Some(Face {
        width,
        height,
        pixels: pixels.take(),
    })
}

/// The picture to share and its small copy for the mouse, written in `dir`.
fn share(svg: &str, name: &str, dir: Option<&Path>) -> Option<Shared> {
    let face = draw(svg, (WIDTH * SHARED) as u32)?;
    let size = (face.width, face.height);
    let flat = image::RgbaImage::from_raw(size.0, size.1, paint(&face, REST, size, Order::Rgba))?;
    let mut png = std::io::Cursor::new(Vec::new());
    flat.write_to(&mut png, image::ImageFormat::Png).ok()?;
    let png = png.into_inner();
    let small = image::imageops::thumbnail(&flat, 240, 151);
    let mut bgra = small.into_raw();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        let solid = u16::from(pixel[3]);
        let part = |color: u8| (u16::from(color) * solid / 255) as u8;
        (pixel[0], pixel[1], pixel[2]) = (part(pixel[2]), part(pixel[1]), part(pixel[0]));
    }
    let file_name = afla_core::card::file_name(name);
    // Only the last one stays: a new name leaves no old picture behind.
    let path = dir.and_then(|dir| {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).ok()?;
        let path = dir.join(&file_name);
        std::fs::write(&path, &png).ok()?;
        Some(path)
    });
    Some(Shared {
        path,
        file_name,
        png,
        shadow: afla_system::drag::Shadow {
            width: 240,
            height: 151,
            bgra,
        },
    })
}

/// Makes the drawing again when what is written on it changed, or its size.
fn redraw(app: &mut AflaApp, now: Facts, width: u32, cx: &mut Context<AflaApp>) {
    let wanted = (now, width);
    if !app.card.read || app.card.drawing || app.card.made.as_ref() == Some(&wanted) {
        return;
    }
    let same_facts = app
        .card
        .made
        .as_ref()
        .is_some_and(|made| made.0 == wanted.0);
    if !same_facts {
        app.card.shared = None;
    }
    let shared = app.card.shared.is_some();
    app.card.drawing = true;
    app.card.made = Some(wanted.clone());
    let assets = cx.asset_source().clone();
    let dir = settings_store::data_dir().map(|dir| dir.join("card"));
    let (facts, width) = wanted;
    let named = facts.clone();
    let job = cx.background_executor().spawn(async move {
        let svg = svg(&facts, &assets);
        (draw(&svg, width).map(Arc::new), svg)
    });
    cx.spawn(async move |this, cx| {
        let (face, svg) = job.await;
        let _ = this.update(cx, |this, cx| {
            this.card.face = face;
            this.card.painted = None;
            cx.notify();
        });
        // The large one to share takes longer: the card is there meanwhile.
        let job = cx.background_executor().spawn(async move {
            let name = if named.named { &named.name } else { "" };
            (!shared)
                .then(|| share(&svg, name, dir.as_deref()))
                .flatten()
                .map(Arc::new)
        });
        let picture = job.await;
        let _ = this.update(cx, |this, cx| {
            this.card.drawing = false;
            if picture.is_some() {
                this.card.shared = picture;
            }
            cx.notify();
        });
    })
    .detach();
}

// ------------------------------------------------------------ The movement

/// How it should be held now.
fn goal(card: &CardState, m: Motion) -> Pose {
    let mut goal = match card.over {
        Some((x, y)) if m.full() => Pose::towards(x, y),
        Some((x, y)) if !m.off() => Pose {
            light: Pose::towards(x, y).light,
            ..Pose::default()
        },
        _ => REST,
    };
    if let Some(started) = card.sweep.filter(|_| card.over.is_none()) {
        let done = started.elapsed().as_secs_f32() / SWEEP.as_secs_f32();
        // From where it rests, out of the card on the right.
        goal.light += (AWAY - REST.light) * crate::motion::ease(done.min(1.));
        goal.yaw = 0.05 * (done.min(1.) * std::f32::consts::TAU).sin();
    }
    goal
}

/// One frame: a step of the movement, painted away from here; the next one
/// starts when it is ready, and nothing runs once the card is still.
fn advance(app: &mut AflaApp, m: Motion, window: &mut Window, cx: &mut Context<AflaApp>) {
    for image in std::mem::take(&mut app.card.old) {
        cx.drop_image(image, Some(window));
    }
    if !m.full() || app.card.over.is_some() {
        app.card.sweep = None;
    } else if app.card.sweep.is_none() && !app.card.sweep_waits && app.card.face.is_some() {
        // The first time it opens, then every now and then in the window in use.
        let first = app.card.painted.is_none();
        if first {
            app.card.sweep = Some(Instant::now());
        } else {
            app.card.sweep_waits = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SWEEP_EVERY).await;
                let _ = this.update(cx, |this, cx| {
                    this.card.sweep_waits = false;
                    if this.page == Page::Card && cx.active_window().is_some() {
                        this.card.sweep = Some(Instant::now());
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }
    if app.card.painting {
        return;
    }
    let Some(face) = app.card.face.clone() else {
        return;
    };
    let now = Instant::now();
    let passed = app.card.last.replace(now).map_or(1. / 60., |last| {
        now.duration_since(last).as_secs_f32().min(0.05)
    });
    let goal = goal(&app.card, m);
    let sweeping = app.card.sweep.is_some();
    let pose = if m.off() || sweeping {
        goal
    } else {
        app.card.pose.near(goal, passed)
    };
    app.card.pose = pose;
    if app
        .card
        .sweep
        .is_some_and(|started| started.elapsed() >= SWEEP)
    {
        // Out on the right: it comes back to its place from the left.
        app.card.sweep = None;
        app.card.pose.light = -AWAY;
    }
    // Let go: back to its place.
    if app.card.held.is_none() && app.card.offset != Point::default() {
        let left = (-passed * 12.).exp();
        let offset = app.card.offset.map(|away| away * left);
        let near = f32::from(offset.x).abs() < 0.5 && f32::from(offset.y).abs() < 0.5;
        app.card.offset = if near || m.off() {
            Point::default()
        } else {
            offset
        };
        cx.notify();
        window.request_animation_frame();
    }
    if app.card.painted.is_some_and(|painted| painted.is_at(pose)) && pose.is_at(goal) {
        app.card.last = None;
        return;
    }
    app.card.painting = true;
    let size = (
        (face.width as f32 * ROOM) as u32,
        (face.height as f32 * ROOM) as u32,
    );
    let job = cx
        .background_executor()
        .spawn(async move { paint(&face, pose, size, Order::Bgra) });
    cx.spawn(async move |this, cx| {
        let pixels = job.await;
        let _ = this.update(cx, |this, cx| {
            this.card.painting = false;
            this.card.painted = Some(pose);
            if let Some(pixels) = image::RgbaImage::from_raw(size.0, size.1, pixels) {
                let image = Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
                this.card.old.extend(this.card.image.replace(image));
            }
            cx.notify();
        });
    })
    .detach();
}

/// The mouse moved, anywhere: `held` it can also be outside the window.
fn moved(app: &mut AflaApp, event: &MouseMoveEvent, window: &Window, cx: &mut Context<AflaApp>) {
    let stage = app.card.stage.get();
    let inside = stage.contains(&event.position);
    if let Some(from) = app.card.held {
        if event.pressed_button != Some(MouseButton::Left) {
            let_go(app, cx);
            return;
        }
        if !inside {
            drag_out(app, window, cx);
            return;
        }
        // It follows the mouse less and less, like something on a spring.
        let soft = |away: Pixels| {
            let away = f32::from(away);
            px(HELD_MAX * (away / (away.abs() + HELD_MAX * 2.)) * 1.6)
        };
        app.card.offset = (event.position - from).map(soft);
        cx.notify();
    }
    let middle = stage.center();
    let across = |away: Pixels, room: Pixels| f32::from(away) / (f32::from(room) / 2.).max(1.);
    let over = inside.then(|| {
        (
            across(event.position.x - middle.x, stage.size.width),
            across(event.position.y - middle.y, stage.size.height),
        )
    });
    if over != app.card.over {
        app.card.over = over;
        cx.notify();
    }
}

fn let_go(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.card.held.take().is_some() {
        cx.notify();
    }
}

/// Held out of its place: from here on Windows drags the picture.
fn drag_out(app: &mut AflaApp, _: &Window, cx: &mut Context<AflaApp>) {
    app.card.held = None;
    app.card.over = None;
    cx.notify();
    let Some(shared) = app.card.shared.clone() else {
        return;
    };
    let Some(path) = shared.path.clone() else {
        let at = crate::i18n::at(cx);
        settings_store::set_failure_in(cx, LogTag::App, text::NO_FILE[at].to_string());
        return;
    };
    if std::mem::replace(&mut app.card.dragging, true) {
        return;
    }
    // Outside of this event: Windows keeps the thread until the user lets go,
    // and the window goes on drawing meanwhile.
    cx.spawn(async move |this, cx| {
        let done = afla_system::drag::file(&path, Some(&shared.shadow));
        let _ = this.update(cx, |this, cx| {
            this.card.dragging = false;
            let at = crate::i18n::at(cx);
            match done {
                Ok(true) => settings_store::set_notice(cx, text::DROPPED[at], true),
                Ok(false) => {}
                Err(error) => settings_store::set_failure_in(cx, LogTag::App, error),
            }
            cx.notify();
        });
    })
    .detach();
}

fn save_as(app: &AflaApp, at: usize, cx: &mut Context<AflaApp>) {
    let Some(shared) = app.card.shared.clone() else {
        return;
    };
    let name = Some(shared.file_name.as_str());
    let receiver = cx.prompt_for_new_path(&settings_store::documents_dir(), name);
    cx.spawn(async move |_, cx| {
        let Ok(Ok(Some(path))) = receiver.await else {
            return;
        };
        let done = std::fs::write(&path, &shared.png);
        cx.update(|cx| match done {
            Ok(()) => {
                let said = text::SAVED[at].replace("{path}", &path.display().to_string());
                settings_store::set_notice(cx, said, true);
            }
            Err(error) => settings_store::set_failure_in(cx, LogTag::App, error),
        });
    })
    .detach();
}

// ---------------------------------------------------------------- The page

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    s: Settings,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if !std::mem::replace(&mut app.card.asked, true) {
        opened(app, cx);
        // Development builds only: AFLA_DEV_CARD=<x,y> puts the mouse there.
        if let Some((x, y)) = crate::app::dev_env("AFLA_DEV_CARD")
            .and_then(|at| at.split_once(',').map(|(x, y)| (x.parse(), y.parse())))
        {
            app.card.over = x.ok().zip(y.ok());
        }
    }
    let p = ui.p;
    let at = s.language as usize;
    let info = Page::Card.info(s.language, s.mode);
    let room = f32::from(app.card.stage.get().size.width);
    // Known from the second frame on.
    let wide = if room > 0. {
        // All of it in view, whatever the window.
        let high = f32::from(window.viewport_size().height) - AROUND;
        ((room - STAGE_ROOM * 2.) / ROOM)
            .min(high / ROOM * WIDTH / HEIGHT)
            .clamp(260., SHOWN_MAX)
    } else {
        SHOWN_MAX
    };
    if room > 0. {
        let pixels = (wide * window.scale_factor()).round() as u32;
        let facts = facts(app, s, cx);
        redraw(app, facts, pixels, cx);
    }
    advance(app, ui.m, window, cx);

    let me = cx.entity();
    let stage = app.card.stage.clone();
    let watch = canvas(
        move |area, window, _| {
            if stage.replace(area).size.width != area.size.width {
                window.refresh();
            }
        },
        move |_, _, window, _| {
            // The window's own moves: a held card is followed out of its place.
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    me.update(cx, |app, cx| moved(app, event, window, cx));
                }
            });
        },
    )
    .absolute()
    .size_full();
    let offset = app.card.offset;
    let shown = app.card.image.clone().map(|image| {
        img(image)
            .absolute()
            .left(px((room - wide * ROOM) / 2.) + offset.x)
            .top(px(STAGE_ROOM) + offset.y)
            .w(px(wide * ROOM))
            .h(px(wide * ROOM * HEIGHT / WIDTH))
    });
    let holding = app.card.held.is_some();
    let place = div()
        .id("card-stage")
        .role(Role::Image)
        .aria_label(info.title)
        .relative()
        .w_full()
        .h(px(wide * ROOM * HEIGHT / WIDTH + STAGE_ROOM * 2.))
        .overflow_hidden()
        .rounded(px(R_PANEL))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .cursor(if holding {
            CursorStyle::ClosedHand
        } else {
            CursorStyle::OpenHand
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.card.held = Some(event.position);
                cx.notify();
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| let_go(this, cx)),
        )
        .children(shown)
        .child(watch);
    let ready = app.card.shared.is_some();
    let actions = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(
            body_text(
                if ready {
                    text::HOW[at]
                } else {
                    text::MAKING[at]
                },
                &p,
            )
            .flex_1()
            .min_w(size_px(260.)),
        )
        .child(button(
            "card-copy",
            text::COPY[at],
            Some(IconName::Copy),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(shared) = &this.card.shared {
                    let picture = Image::from_bytes(ImageFormat::Png, shared.png.clone());
                    cx.write_to_clipboard(ClipboardItem::new_image(&picture));
                    settings_store::set_notice(cx, text::COPIED[at], true);
                }
            }),
            ui,
            cx,
        ))
        .child(button(
            "card-save",
            text::SAVE[at],
            Some(IconName::Download),
            ButtonKind::Primary,
            cx.listener(move |this, _: &ClickEvent, _, cx| save_as(this, at, cx)),
            ui,
            cx,
        ));
    let options = card(&p)
        .child(crate::settings_page::row(
            text::PC[at],
            text::PC_TEXT[at],
            switch(
                "card-pc",
                s.card_pc,
                |_, _, cx| settings_store::update(cx, |s| s.card_pc = !s.card_pc),
                ui,
                cx,
            ),
            &p,
        ))
        .child(crate::settings_page::row(
            text::PROFILE[at],
            text::PROFILE_TEXT[at],
            small_button(
                "card-profile",
                crate::i18n::tr(cx).edit_profile,
                Some(IconName::UserPen),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_profile_editor(window, cx)
                }),
                ui,
                cx,
            ),
            &p,
        ));
    let blocks = vec![
        page_header(info.title, text::SUBTITLE[at], &p).into_any_element(),
        v_flex()
            .gap_4()
            .child(place)
            .child(actions)
            .child(notice_banner(notice(cx), &p))
            .into_any_element(),
        options.into_any_element(),
    ];
    page("card", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll).into_any_element()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit::AssetSource;

    use super::{AvatarLook, Facts, draw, name_width, share, svg};

    fn facts(name: &str) -> Facts {
        Facts {
            name: name.into(),
            named: true,
            avatar: AvatarLook::Icon(afla_core::profile::AvatarIcon::Logo),
            round: true,
            numbers: vec![("Tweak".into(), "3/10".into())],
            line: "AFLA TWEAKS 1.2.3".into(),
            pc: vec!["A & B <GPU>".into()],
        }
    }

    /// The longest names stay on the card, whatever their letters.
    #[test]
    fn wide_names_get_smaller_letters() {
        let (narrow, wide) = (name_width(&"i".repeat(21)), name_width(&"W".repeat(21)));
        assert!(narrow > 3. && wide > narrow * 2.5, "{narrow} {wide}");
        assert!(name_width("日本語") > 1.5);
    }

    #[test]
    fn any_name_can_be_drawn_and_written() {
        let assets: Arc<dyn AssetSource> = Arc::new(crate::assets::AppAssets);
        let plain = draw(&svg(&facts(""), &assets), 430).unwrap();
        assert_eq!((plain.width, plain.height), (430, 270));
        for name in ["<Anna> & \"Co\"", "日本語の名前", "a/b"] {
            let svg = svg(&facts(name), &assets);
            let face = draw(&svg, 430).unwrap();
            // The name really is on it.
            assert_ne!(face.pixels, plain.pixels, "{name}");
        }
        let dir = std::env::temp_dir().join(format!("afla-card-{}", std::process::id()));
        let shared = share(&svg(&facts("Anna"), &assets), "Anna", Some(&dir)).unwrap();
        let path = shared.path.unwrap();
        assert!(path.ends_with("AFLA TWEAKS - Anna.png"));
        let size = image::image_dimensions(&path).unwrap();
        assert_eq!(size, (1720, 1080));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
