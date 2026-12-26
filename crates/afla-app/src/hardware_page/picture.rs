//! The picture to set a screen's colors by (the user's request, 25/12/2026):
//! small beside the bars, and in a window of its own to put on the screen being
//! set. Drawn here, so it is nobody else's, and never changed by the bars: the
//! screen itself changes under it.

use std::sync::{Arc, LazyLock};

use gpui_kit::assets::IconName;
use gpui_kit::component::{TitleBar, h_flex, v_flex};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::graphics as text;
use crate::personalize_page::window::{save, saved};
use crate::theme::Palette;
use crate::widgets::{ButtonKind, R_CONTROL, Ui, size_px, small_button};

/// Where the window was, for the next time.
const PLACE: &str = "picture-window.json";

static SMALL: LazyLock<Arc<RenderImage>> = LazyLock::new(|| drawn(720, 405));
static LARGE: LazyLock<Arc<RenderImage>> = LazyLock::new(|| drawn(1920, 1080));

type Color = [f32; 3];

fn mix(from: Color, to: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|one| from[one] + (to[one] - from[one]) * t)
}

const fn color(number: u32) -> Color {
    [
        (number >> 16 & 0xFF) as f32 / 255.,
        (number >> 8 & 0xFF) as f32 / 255.,
        (number & 0xFF) as f32 / 255.,
    ]
}

/// Pure colors, then those of a blue sky, of leaves and of four skins: the eye
/// knows how these should be.
const PATCHES: [Color; 12] = [
    color(0xE5212B),
    color(0xF58220),
    color(0xFFD400),
    color(0x1FA84A),
    color(0x00A9C7),
    color(0x1F4FD8),
    color(0x8E2FC4),
    color(0x5C8A3A),
    color(0xF6D3BD),
    color(0xD9A07A),
    color(0x9C6440),
    color(0x5A3524),
];

/// The far, the middle and the near hills at `x`: once for a whole column.
fn hills(x: f32) -> [f32; 3] {
    [
        ridge(x, 0.7, 0.66, 0.05),
        ridge(x, 2.9, 0.76, 0.05),
        ridge(x, 5.2, 0.88, 0.035),
    ]
}

/// The line of a mountain or of a hill at `x`, between 0 and 1 of the picture.
fn ridge(x: f32, seed: f32, base: f32, rough: f32) -> f32 {
    let waves = [
        (2.3, 1.),
        (5.1, 0.45),
        (11.7, 0.2),
        (23.9, 0.09),
        (51., 0.04),
    ];
    let sum: f32 = (waves.iter())
        .map(|(often, high)| ((x * often + seed) * std::f32::consts::TAU * 0.5).sin() * high)
        .sum();
    base - sum * rough
}

/// A sunset over hills: soft passages from light to dark and from one color to
/// another. `y`: 0 at the top, 1 at the bottom.
fn landscape(x: f32, y: f32, ratio: f32, hills: [f32; 3]) -> Color {
    let sky = [
        (0., color(0x16316E)),
        (0.35, color(0x4E6FB8)),
        (0.56, color(0xE58C8A)),
        (0.7, color(0xFFC36B)),
        (1., color(0xFFE3A0)),
    ];
    let at = (sky.iter().rposition(|(from, _)| y >= *from)).unwrap_or(0);
    let mut seen = match sky.get(at + 1) {
        Some(next) => mix(sky[at].1, next.1, (y - sky[at].0) / (next.0 - sky[at].0)),
        None => sky[at].1,
    };
    let (dx, dy) = ((x - 0.68) * ratio, y - 0.55);
    let away = (dx * dx + dy * dy).sqrt();
    seen = mix(
        seen,
        color(0xFFE9B8),
        0.55 * (1. - away / 0.42).max(0.).powi(2),
    );
    seen = mix(seen, color(0xFFF8E6), 1. - (away - 0.075) / 0.006);
    let paints = [
        (color(0x9A7FB5), color(0xD9A3A8)),
        (color(0x4C4A86), color(0x8A6F9E)),
        (color(0x2F7D3B), color(0x0F3D22)),
    ];
    for (line, (top, bottom)) in hills.into_iter().zip(paints) {
        let inside = (y - line) / 0.003;
        if inside > 0. {
            seen = mix(seen, mix(top, bottom, (y - line) / 0.16), inside);
        }
    }
    seen
}

/// The color at a point of the picture, both between 0 and 1.
fn at(x: f32, y: f32, ratio: f32, hills: [f32; 3]) -> Color {
    const PICTURE: f32 = 0.62;
    const PATCH: f32 = 0.79;
    const PASSAGES: f32 = 0.88;
    if y < PICTURE {
        return landscape(x, y / PICTURE, ratio / PICTURE, hills);
    }
    if y < PATCH {
        return PATCHES[((x * PATCHES.len() as f32) as usize).min(PATCHES.len() - 1)];
    }
    if y < PASSAGES {
        // Red, green and blue from none to all.
        let line = (((y - PATCH) / (PASSAGES - PATCH) * 3.) as usize).min(2);
        let mut seen = [0.; 3];
        seen[line] = x;
        return seen;
    }
    // Grays: even steps, then the darkest and the brightest close together,
    // each of them to be told from the next when the screen is well set.
    if y < 0.94 {
        return [(x * 16.).floor().min(15.) / 15.; 3];
    }
    let step = (x * 16.).floor().min(15.);
    if step < 8. {
        [step * 4. / 255.; 3]
    } else {
        [(255. - (15. - step) * 4.) / 255.; 3]
    }
}

fn drawn(width: u32, height: u32) -> Arc<RenderImage> {
    let ratio = width as f32 / height as f32;
    let place = |x: u32| (x as f32 + 0.5) / width as f32;
    let columns: Vec<_> = (0..width).map(|x| hills(place(x))).collect();
    let pixels = image::RgbaImage::from_fn(width, height, |x, y| {
        let seen = at(
            place(x),
            (y as f32 + 0.5) / height as f32,
            ratio,
            columns[x as usize],
        );
        let [red, green, blue] = seen.map(|one| (one.clamp(0., 1.) * 255.).round() as u8);
        // The graphics card's order.
        image::Rgba([blue, green, red, 255])
    });
    Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
}

/// Beside the bars, with the way to its window.
pub fn small(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    v_flex()
        .flex_1()
        .min_w(size_px(300.))
        .gap_3()
        .child(
            div()
                .w_full()
                .aspect_ratio(16. / 9.)
                .overflow_hidden()
                .rounded(px(R_CONTROL))
                .border_1()
                .border_color(p.border)
                .child(
                    img(SMALL.clone())
                        .size_full()
                        .rounded(px(R_CONTROL))
                        .object_fit(ObjectFit::Cover),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(text::PICTURE_TEXT[at]),
        )
        .child(h_flex().child(small_button(
            "hw-picture-open",
            text::PICTURE_OPEN[at],
            Some(IconName::PictureInPicture2),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, cx| open(this, cx)),
            ui,
            cx,
        )))
}

pub struct PictureWindow;

/// Whether a display of the app is this place of Windows' desktop: the app
/// counts in pixels already divided by the size of the text.
fn is_there(display: Bounds<Pixels>, (x, y, wide, high): (i32, i32, i32, i32)) -> bool {
    let scale = wide as f32 / f32::from(display.size.width).max(1.);
    let near = |app: Pixels, windows: i32| (f32::from(app) * scale - windows as f32).abs() < 3.;
    near(display.size.height, high) && near(display.origin.x, x) && near(display.origin.y, y)
}

/// Opens the window on the chosen screen, or moves it there.
fn open(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    // Where the open one is now, before it goes to the chosen screen.
    if let Some(before) = &app.hardware.picture {
        let _ = before.update(cx, |_, window, _| save(PLACE, window));
    }
    let state = &app.hardware;
    let spot = (state.spots.iter()).find(|spot| Some(&spot.device) == state.chosen.as_ref());
    let screen = spot.and_then(|spot| {
        let now = &spot.now;
        (cx.displays().into_iter())
            .find(|display| is_there(display.bounds(), (now.x, now.y, now.width, now.height)))
    });
    let bounds = match &screen {
        Some(screen) => {
            let area = screen.bounds();
            // Where it was, when that is on this screen.
            match saved(PLACE, cx).filter(|bounds| area.contains(&bounds.center())) {
                Some(bounds) => WindowBounds::Windowed(bounds),
                None => WindowBounds::Windowed(Bounds::centered_at(
                    area.center(),
                    area.size.map(|side| side * 0.7),
                )),
            }
        }
        None => WindowBounds::centered(None, size(px(1100.), px(680.)), cx),
    };
    let at = crate::i18n::at(cx);
    let mut titlebar = TitleBar::title_bar_options();
    titlebar.title = Some(format!("{} · AFLA TWEAKS", text::PICTURE[at]).into());
    let options = WindowOptions {
        window_bounds: Some(bounds),
        display_id: screen.map(|screen| screen.id()),
        titlebar: Some(titlebar),
        window_min_size: Some(size(px(360.), px(260.))),
        ..Default::default()
    };
    let before = app.hardware.picture.take();
    // Drawn before the window shows, off its thread.
    let ready = cx.background_executor().spawn(async {
        LazyLock::force(&LARGE);
    });
    cx.spawn(async move |this, cx| {
        ready.await;
        let _ = this.update(cx, |app, cx| {
            if let Some(before) = before {
                let _ = before.update(cx, |_, window, _| window.remove_window());
            }
            let opened = crate::first_frame::open_window(options, false, cx, |window, cx| {
                window.on_window_should_close(cx, |window, _| {
                    save(PLACE, window);
                    true
                });
                let me = window.window_handle();
                cx.new(|cx: &mut Context<PictureWindow>| {
                    // It goes with the app, which can end before it is closed.
                    cx.on_app_quit(move |_, cx| {
                        let _ = me.update(cx, |_, window, _| save(PLACE, window));
                        async {}
                    })
                    .detach();
                    PictureWindow
                })
            });
            app.hardware.picture = opened.ok().map(|(window, _)| window);
        });
    })
    .detach();
}

impl Render for PictureWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<Palette>();
        let at = crate::i18n::at(cx);
        v_flex()
            .size_full()
            .bg(p.background)
            .text_color(p.text)
            .child(
                TitleBar::new().child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(img(crate::app::emblem()).size(size_px(24.)))
                        .child(div().text_sm().child(text::PICTURE[at])),
                ),
            )
            .child(
                div().flex_1().min_h_0().relative().overflow_hidden().child(
                    img(LARGE.clone())
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, point, px, size};

    use super::{at, hills, is_there};

    #[test]
    fn the_picture_has_grays_from_black_to_white_and_no_edges_out_of_range() {
        assert_eq!(at(0.01, 0.9, 1.8, hills(0.01)), [0.; 3]);
        assert_eq!(at(0.99, 0.9, 1.8, hills(0.99)), [1.; 3]);
        assert_eq!(at(0.99, 0.99, 1.8, hills(0.99)), [1.; 3]);
        for step in 0..400 {
            let (x, y) = ((step % 20) as f32 / 20., (step / 20) as f32 / 20.);
            assert!(
                at(x, y, 1.8, hills(x))
                    .iter()
                    .all(|one| (0. ..=1.).contains(one))
            );
        }
    }

    #[test]
    fn a_display_is_found_whatever_the_size_of_its_text() {
        let display = |x, y, wide, high| Bounds::new(point(px(x), px(y)), size(px(wide), px(high)));
        assert!(is_there(
            display(1536., 0., 1536., 864.),
            (1920, 0, 1920, 1080)
        ));
        assert!(!is_there(
            display(0., 0., 1536., 864.),
            (1920, 0, 1920, 1080)
        ));
        // In portrait.
        assert!(is_there(
            display(-1080., 5., 1080., 1920.),
            (-1080, 5, 1080, 1920)
        ));
    }
}
