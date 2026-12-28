//! Downloads: the queue of programs WinGet installs, updates and uninstalls,
//! with its order, its pause and its speed; then those finished.

use afla_core::settings::Settings;
use afla_core::winget::InstallKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::downloads::{self, Download, DownloadState};
use crate::i18n::Tr;
use crate::i18n::downloads as text;
use crate::pages::Page;
use crate::widgets::*;

pub fn render(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let at = s.language as usize;
    let info = Page::Downloads.info(s.language, s.mode);
    let list = downloads::downloads(cx).to_vec();
    let (active, finished): (Vec<_>, Vec<_>) = list
        .into_iter()
        .enumerate()
        .partition(|(_, download)| download.active());
    let mut blocks = vec![
        crate::page_options::header(
            info.title,
            text::SUBTITLE[at],
            crate::page_options::PageOptions::Downloads,
            ui,
            tr,
            cx,
        )
        .into_any_element(),
        queue(app, active, ui, tr, at, cx).into_any_element(),
        crate::schedule::speed_card(app, ui, tr, s, cx).into_any_element(),
    ];
    if !finished.is_empty() {
        let mut done = card(&p).child(
            headline(
                IconName::CheckCheck,
                text::FINISHED[at],
                text::FINISHED_TEXT[at],
                &p,
            )
            .child(button(
                "downloads-clear",
                text::CLEAR[at],
                Some(IconName::Eraser),
                ButtonKind::Secondary,
                |_, _, cx| downloads::clear_finished(cx),
                ui,
                cx,
            )),
        );
        // The last one first.
        for (_, download) in finished.iter().rev() {
            let retry = (download.state == DownloadState::Failed).then(|| {
                let again = download.clone();
                small_button(
                    format!("download-retry-{}", download.id),
                    text::RETRY[at],
                    Some(IconName::RotateCcw),
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        downloads::remove(cx, &again.id);
                        let (id, name) = (again.id.clone(), again.name.clone());
                        let program = Download {
                            notify: true,
                            folder: again.folder.clone(),
                            ..Download::queued(id, name, again.kind, again.silent)
                        };
                        crate::programs_page::queue_downloads(this, vec![program], cx);
                    }),
                    ui,
                    cx,
                )
                .into_any_element()
            });
            done = done.child(row(app, download, retry, tr, at, &p));
        }
        blocks.push(done.into_any_element());
    }
    page("downloads", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// Those under way and waiting, in the order they start.
fn queue(
    app: &AflaApp,
    active: Vec<(usize, Download)>,
    ui: &Ui,
    tr: &'static Tr,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let paused = downloads::paused(cx);
    let hint = if paused {
        text::PAUSED_TEXT
    } else {
        text::QUEUE_TEXT
    };
    let toggle = (paused || !active.is_empty()).then(|| {
        let (label, icon) = if paused {
            (text::RESUME, IconName::Play)
        } else {
            (text::PAUSE, IconName::Pause)
        };
        button(
            "downloads-pause",
            label[at],
            Some(icon),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                downloads::set_paused(cx, !paused);
                if paused {
                    crate::programs_page::run_queue(this, cx);
                }
            }),
            ui,
            cx,
        )
    });
    let mut panel = card(&p).child(
        headline(IconName::Download, text::QUEUE[at], hint[at], &p)
            .when(paused, |head| {
                head.child(badge(text::PAUSED[at], Tone::Neutral, &p))
            })
            .children(toggle),
    );
    if active.is_empty() {
        return panel.child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(icon_badge(IconName::Download, p.dim, 40., &p))
                .child(row_text(text::EMPTY[at], text::EMPTY_TEXT[at], &p))
                .child(button(
                    "downloads-programs",
                    text::OPEN_PROGRAMS[at],
                    Some(IconName::Package),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.go_to(crate::search::Target::Page(Page::Programs), cx)
                    }),
                    ui,
                    cx,
                )),
        );
    }
    for (place, download) in &active {
        let mut actions = h_flex().gap_1().flex_shrink_0();
        let id = &download.id;
        let icon = |name: &str, icon, tip: &'static str, act: Option<ClickHandler>, cx: &mut _| {
            icon_button(
                format!("{name}-{id}"),
                icon,
                tip,
                30.,
                p.surface,
                act,
                ui,
                cx,
            )
        };
        match download.state {
            DownloadState::Waiting => {
                for (name, glyph, tip, up) in [
                    ("download-up", IconName::ArrowUp, text::EARLIER, true),
                    ("download-down", IconName::ArrowDown, text::LATER, false),
                ] {
                    let id = id.clone();
                    let act = downloads::can_move(cx, *place, up).then(|| {
                        Box::new(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                            downloads::move_waiting(cx, &id, up)
                        }) as ClickHandler
                    });
                    actions = actions.child(icon(name, glyph, tip[at], act, cx));
                }
                let id = id.clone();
                let act: ClickHandler = Box::new(move |_, _, cx| downloads::remove(cx, &id));
                actions = actions.child(icon(
                    "download-remove",
                    IconName::X,
                    text::REMOVE[at],
                    Some(act),
                    cx,
                ));
            }
            // The program's own uninstaller goes on, the queue too.
            DownloadState::Installing if download.kind == InstallKind::Uninstall => {
                let act: ClickHandler = Box::new(|_, _, cx| downloads::cancel(cx));
                actions = actions.child(icon(
                    "download-skip",
                    IconName::ArrowRight,
                    crate::i18n::uninstall::SKIP[at],
                    Some(act),
                    cx,
                ));
            }
            // An installer at work is never cut short.
            DownloadState::Preparing | DownloadState::Downloading => {
                let act: ClickHandler = Box::new(|_, _, cx| downloads::cancel(cx));
                actions = actions.child(icon(
                    "download-cancel",
                    IconName::X,
                    text::CANCEL[at],
                    Some(act),
                    cx,
                ));
            }
            _ => {}
        }
        panel = panel.child(row(
            app,
            download,
            Some(actions.into_any_element()),
            tr,
            at,
            &p,
        ));
    }
    panel
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

fn row(
    app: &AflaApp,
    download: &Download,
    actions: Option<AnyElement>,
    tr: &'static Tr,
    at: usize,
    p: &crate::theme::Palette,
) -> Div {
    let kind = text::KIND[match download.kind {
        InstallKind::Install => 0,
        InstallKind::Update => 1,
        InstallKind::Uninstall => 2,
    }][at];
    let color = match download.state {
        DownloadState::Done => p.green_text,
        DownloadState::Failed => p.danger_text,
        _ => p.muted,
    };
    let percent = download.progress.clamp(0., 1.) * 100.;
    let running = download.state == DownloadState::Downloading;
    list_row(p)
        .gap_4()
        .child(crate::programs_page::installed_icon(
            app,
            &download.id,
            &download.name,
            36.,
            p,
        ))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(download.name.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(color)
                        .child(format!("{kind} · {}", download.detail(tr))),
                )
                .when(running, |column| {
                    column.child(usage_bar(percent, p.accent, 5., p))
                }),
        )
        .when(running, |row| {
            row.child(
                div()
                    .font_family(MONO)
                    .text_sm()
                    .text_color(p.muted)
                    .child(format!("{percent:.0}%")),
            )
        })
        .children(actions)
}
