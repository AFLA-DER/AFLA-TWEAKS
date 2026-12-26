//! The pictures of Personalization bigger: over the page, or in a window of
//! their own to keep on another screen (the user's request, 24/12/2026). They
//! follow the page: its part, the mouse over a choice, every change.

use afla_core::look::LookTab;
use afla_core::settings::Settings;
use afla_core::window_state::WindowState;
use gpui_kit::assets::IconName;
use gpui_kit::component::{TitleBar, h_flex, v_flex};
use gpui_kit::*;

use super::screens::Spotted;
use super::{note, pictures};
use crate::app::AflaApp;
use crate::i18n::personalize as text;
use crate::motion::Motion;
use crate::theme::{Palette, REM_PX};
use crate::widgets::{
    ButtonKind, Ui, icon_button, page, section_title, size_px, small_button, with_rem,
};

/// The room the pictures of a part take at their own size.
fn natural(tab: LookTab) -> (f32, f32) {
    let height = match tab {
        LookTab::Background => 640.,
        LookTab::Taskbar => 500.,
        LookTab::Performance => 370.,
        _ => 260.,
    };
    (620., height)
}

/// How much bigger they can be in this room.
fn factor(tab: LookTab, (wide, high): (f32, f32)) -> f32 {
    let (width, height) = natural(tab);
    (wide / width).min(high / height).clamp(0.75, 3.)
}

/// Its place and size, kept for the next time.
const PLACE: &str = "preview-window.json";

fn saved_path(name: &str) -> Option<std::path::PathBuf> {
    crate::settings_store::data_dir().map(|dir| dir.join(name))
}

/// Where a window with a file of its own was, if that is still on a screen.
pub(crate) fn saved(name: &str, cx: &App) -> Option<Bounds<Pixels>> {
    let text = crate::settings_store::read(saved_path(name))?;
    let state = WindowState::from_json_any_size(&text)?;
    let screens: Vec<_> = cx
        .displays()
        .iter()
        .map(|display| {
            let area = display.bounds();
            (
                f32::from(area.origin.x),
                f32::from(area.origin.y),
                f32::from(area.size.width),
                f32::from(area.size.height),
            )
        })
        .collect();
    let sane = state.width >= 200. && state.height >= 200.;
    (sane && state.is_reachable(&screens)).then(|| {
        Bounds::new(
            point(px(state.x), px(state.y)),
            size(px(state.width), px(state.height)),
        )
    })
}

pub(crate) fn save(name: &str, window: &Window) {
    let bounds = window.window_bounds().get_bounds();
    let state = WindowState {
        x: f32::from(bounds.origin.x),
        y: f32::from(bounds.origin.y),
        width: f32::from(bounds.size.width),
        height: f32::from(bounds.size.height),
        maximized: false,
    };
    if let Some(path) = saved_path(name) {
        // Only where it opens next time: not worth a message.
        let _ = crate::settings_store::write(&path, &state.to_json());
    }
}

pub struct PreviewWindow {
    app: Entity<AflaApp>,
    scroll: ScrollHandle,
    _follows: Subscription,
}

/// Opens the window, or brings the open one to the front.
pub fn open(app: &mut AflaApp, window: &Window, cx: &mut Context<AflaApp>) {
    app.look.large = false;
    if let Some(open) = app.look.window
        && open
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    let at = crate::i18n::at(cx);
    let saved = saved(PLACE, cx);
    // Its own screen when it had one, else the app's.
    let screen = match saved {
        Some(bounds) => cx
            .displays()
            .into_iter()
            .find(|display| display.bounds().contains(&bounds.center())),
        None => window.display(cx),
    }
    .map(|display| display.id());
    let mut titlebar = TitleBar::title_bar_options();
    titlebar.title = Some(format!("{} · AFLA TWEAKS", text::PREVIEW[at]).into());
    let options = WindowOptions {
        window_bounds: Some(match saved {
            Some(bounds) => WindowBounds::Windowed(bounds),
            None => WindowBounds::centered(screen, size(px(820.), px(640.)), cx),
        }),
        display_id: screen,
        titlebar: Some(titlebar),
        window_min_size: Some(size(px(420.), px(320.))),
        ..Default::default()
    };
    let me = cx.entity();
    // After this turn: the new window draws the app, which is busy now.
    cx.defer(move |cx| {
        let shown = me.clone();
        let opened = crate::first_frame::open_window(options, false, cx, move |window, cx| {
            window.on_window_should_close(cx, |window, _| {
                save(PLACE, window);
                true
            });
            cx.new(|cx| PreviewWindow {
                _follows: cx.observe(&shown, |_, _, cx| cx.notify()),
                app: shown,
                scroll: ScrollHandle::new(),
            })
        });
        me.update(cx, |app, cx| {
            let Ok((window, view)) = opened else { return };
            app.look.window = Some(window);
            // However it closes, the pictures go back to the page.
            cx.observe_release(&view, |app, _, cx| {
                app.look.window = None;
                cx.notify();
            })
            .detach();
            cx.notify();
        });
    });
}

/// Closes the window: the pictures go back to the page.
fn put_back(app: &AflaApp, cx: &mut Context<AflaApp>) {
    let Some(open) = app.look.window else { return };
    // After this turn: the click can come from that very window.
    cx.defer(move |cx| {
        let _ = open.update(cx, |_, window, _| {
            save(PLACE, window);
            window.remove_window();
        });
    });
}

/// What the page shows in place of the pictures while they are in their window.
pub fn put_back_button(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    small_button(
        "look-put-back",
        text::PREVIEW_BACK[at],
        Some(IconName::PanelRight),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| put_back(this, cx)),
        ui,
        cx,
    )
}

impl Render for PreviewWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<Palette>();
        let at = crate::i18n::at(cx);
        let s = crate::settings_store::settings(cx);
        let tab = super::tab(s);
        let room = window.viewport_size();
        let factor = factor(
            tab,
            (f32::from(room.width) - 60., f32::from(room.height) - 90.),
        );
        let scroll = self.scroll.clone();
        let (shown, back) = self.app.update(cx, |app, cx| {
            let ui = Ui {
                p,
                m: Motion::of(cx),
                hover: app.hover.clone(),
                scroll: scroll.clone(),
            };
            let back = put_back_button(&ui, at, cx);
            (body(app, s, Spotted::Window, &ui, cx), back)
        });
        let title = format!("{}: {}", text::PREVIEW[at], text::TABS[tab as usize][at]);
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
                        .child(div().text_sm().child(title))
                        .child(div().ml_2().occlude().child(back)),
                ),
            )
            .child(div().flex_1().min_h_0().child(page(
                "look-window",
                None,
                vec![with_rem(REM_PX * factor, shown).into_any_element()],
                &self.scroll,
            )))
    }
}

/// The pictures of the open part, or that they are being read.
fn body(
    app: &AflaApp,
    s: Settings,
    place: Spotted,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let at = s.language as usize;
    match &app.look.read {
        Some(read) => pictures(app, read, super::tab(s), place, ui, at, cx),
        None => note(text::READING[at], &ui.p).into_any_element(),
    }
}

/// The pictures over the page, as big as the window allows.
pub fn large(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    if !app.look.large {
        return None;
    }
    let p = ui.p;
    let at = s.language as usize;
    let tab = super::tab(s);
    let room = window.viewport_size();
    let (wide, high) = (f32::from(room.width) * 0.86, f32::from(room.height) * 0.8);
    let factor = factor(tab, (wide - 60., high - 80.)).min(2.2);
    let close = |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
        this.look.large = false;
        cx.notify();
    };
    let shown = body(app, s, Spotted::Large, ui, cx);
    let panel = crate::widgets::card(&p)
        .id("look-large")
        .role(Role::Dialog)
        .aria_label(text::PREVIEW[at])
        .w(px(natural(tab).0 * factor + 60.))
        .occlude()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(section_title(text::PREVIEW[at]).flex_1())
                .child(window_button("look-large-window", ui, at, cx))
                .child(icon_button(
                    "look-large-close",
                    IconName::X,
                    crate::i18n::tr(cx).close,
                    32.,
                    p.surface,
                    Some(Box::new(cx.listener(close))),
                    ui,
                    cx,
                )),
        )
        .child(with_rem(REM_PX * factor, shown));
    Some(crate::app::modal(
        "look-large-backdrop",
        panel,
        cx.listener(close),
    ))
}

fn window_button(key: &'static str, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    icon_button(
        key,
        IconName::PictureInPicture2,
        text::PREVIEW_WINDOW[at],
        32.,
        ui.p.surface,
        Some(Box::new(cx.listener(|this, _: &ClickEvent, window, cx| {
            open(this, window, cx);
            cx.notify();
        }))),
        ui,
        cx,
    )
}

/// Bigger over the page, and in a window of its own.
pub fn buttons(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    h_flex()
        .gap_1()
        .child(icon_button(
            "look-enlarge",
            IconName::Maximize2,
            text::PREVIEW_LARGE[at],
            32.,
            ui.p.surface,
            Some(Box::new(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.look.large = true;
                cx.notify();
            }))),
            ui,
            cx,
        ))
        .child(window_button("look-window", ui, at, cx))
}

#[cfg(test)]
mod tests {
    use super::{LookTab, factor, natural};

    #[test]
    fn the_pictures_fill_the_room_they_get() {
        for tab in LookTab::ALL {
            let (wide, high) = natural(tab);
            assert_eq!(factor(tab, (wide * 2., high * 2.)), 2.);
            // The tighter side decides, and never too small to read.
            assert_eq!(factor(tab, (wide * 2., high)), 1.);
            assert_eq!(factor(tab, (100., 100.)), 0.75);
        }
    }
}
