//! The drives' wear, in the Live monitor.

use afla_core::disk_wear::{DiskWear, Verdict, WORN};
use afla_core::format::{bytes, count, temperature};
use afla_core::settings::{Settings, UiMode};
use afla_system::resident::serde_json;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::details::{self, Detail};
use crate::i18n::disk_wear as text;
use crate::resident_link;
use crate::theme::Palette;
use crate::widgets::*;

const BAR: f32 = 120.;

#[derive(Default)]
pub struct WearState {
    /// Read since the page opened.
    pub asked: bool,
    disks: Option<Result<Vec<DiskWear>, String>>,
}

pub fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.wear.asked = true;
    let task = cx
        .background_executor()
        .spawn(async { afla_system::disk_wear::read() });
    cx.spawn(async move |this, cx| {
        let mut disks = task.await;
        // The drives that say it only to the administrator.
        let silent = matches!(&disks, Ok(disks) if disks.iter().any(|disk| disk.used.is_none()));
        let job = cx.update(|cx| {
            (silent && resident_link::ready(cx)).then(|| resident_link::disk_wear(cx))
        });
        if let Some(job) = job
            && let Ok(Ok(answer)) = job.answer.await
            && let Ok(all) = serde_json::from_value(answer["found"].clone())
        {
            disks = Ok(all);
        }
        let _ = this.update(cx, |this, cx| {
            this.wear.disks = Some(disks);
            cx.notify();
        });
    })
    .detach();
}

fn kind(disk: &DiskWear, at: usize) -> &'static str {
    let name = match disk.ssd {
        Some(true) => text::SSD,
        Some(false) => text::DISK,
        None => text::DRIVE,
    };
    name[at]
}

fn about(disk: &DiskWear, at: usize) -> String {
    let hours = disk
        .hours
        .map(|hours| format!("{}: {}", text::HOURS[at], count(hours)));
    [
        Some(kind(disk, at).to_string()),
        hours,
        disk.degrees.map(temperature),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

fn detail(disk: &DiskWear, at: usize) -> Detail {
    let verdict = disk.verdict() as usize;
    let facts = [
        (
            IconName::Gauge,
            text::USED[at],
            disk.used.map(|used| format!("{used}%")),
        ),
        (
            IconName::Layers,
            text::SPARE[at],
            disk.spare.map(|spare| format!("{spare}%")),
        ),
        (IconName::Clock, text::HOURS[at], disk.hours.map(count)),
        (
            IconName::Thermometer,
            text::DEGREES[at],
            disk.degrees.map(temperature),
        ),
        (IconName::Upload, text::WRITTEN[at], disk.written.map(bytes)),
        (IconName::Download, text::READ[at], disk.read.map(bytes)),
        (IconName::Power, text::STARTS[at], disk.starts.map(count)),
        (IconName::Unplug, text::CUT_OFF[at], disk.cut_off.map(count)),
        (
            IconName::TriangleAlert,
            text::ERRORS[at],
            disk.errors.map(count),
        ),
    ];
    Detail {
        title: disk.name.clone().into(),
        short: format!("{} · {}", kind(disk, at), text::VERDICTS[verdict][at]).into(),
        more: text::MEANINGS[verdict][at].into(),
        facts: facts
            .into_iter()
            .filter_map(|(icon, name, value)| Some((icon, name, value?.into())))
            .collect(),
        writes: None,
    }
}

fn row(place: usize, disk: &DiskWear, at: usize, p: &Palette) -> Stateful<Div> {
    let verdict = disk.verdict();
    let (icon, color) = match verdict {
        Verdict::Failing => (IconName::CircleX, p.danger_text),
        Verdict::Worn => (IconName::TriangleAlert, p.risk[2]),
        Verdict::Good => (IconName::HeartPulse, p.green_text),
        Verdict::Unknown => (IconName::HardDrive, p.muted),
    };
    let opened = detail(disk, at);
    let raised = p.raised;
    h_flex()
        .id(("disk-wear", place))
        .role(Role::Button)
        .aria_label(disk.name.clone())
        .py_2()
        .gap_4()
        .items_center()
        .border_t_1()
        .border_color(p.border)
        .cursor_pointer()
        .hover(move |row| row.bg(raised))
        .on_click(move |_, _, cx| details::open(opened.clone(), cx))
        .child(icon_badge(icon, color, 32., p))
        .child(row_text(disk.name.clone(), about(disk, at), p))
        .children(disk.used.map(|used| {
            let full = if used >= WORN { p.risk[2] } else { p.accent };
            v_flex()
                .w(size_px(BAR))
                .flex_shrink_0()
                .gap_1()
                .text_sm()
                .child(format!("{} {used}%", text::USED[at]))
                .child(usage_bar(f32::from(used.min(100)), full, 5., p))
        }))
        .child(badge(
            text::VERDICTS[verdict as usize][at],
            match verdict {
                Verdict::Good => Tone::Success,
                Verdict::Unknown => Tone::Neutral,
                Verdict::Failing | Verdict::Worn => Tone::Accent,
            },
            p,
        ))
}

pub fn page_card(app: &mut AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    if !app.wear.asked {
        read(app, cx);
    }
    let line = |said: String| status_line(IconName::HardDrive, said, &p).into_any_element();
    let mut silent = false;
    let rows: Vec<AnyElement> = match &app.wear.disks {
        None => vec![line(text::READING[at].into())],
        Some(Err(error)) => vec![line(error.clone())],
        Some(Ok(disks)) if disks.is_empty() => vec![line(text::NONE[at].into())],
        Some(Ok(disks)) => {
            silent = disks.iter().any(|disk| disk.used.is_none());
            let rows = disks.iter().enumerate();
            rows.map(|(place, disk)| row(place, disk, at, &p).into_any_element())
                .collect()
        }
    };
    let pro = silent && s.mode != UiMode::Pro;
    card(&p)
        .child(
            headline(IconName::HeartPulse, text::TITLE[at], text::TEXT[at], &p).child(
                small_button(
                    "disk-wear-refresh",
                    text::REFRESH[at],
                    Some(IconName::RefreshCw),
                    ButtonKind::Ghost,
                    cx.listener(|this, _: &ClickEvent, _, cx| read(this, cx)),
                    ui,
                    cx,
                ),
            ),
        )
        .child(v_flex().children(rows))
        .children(pro.then(|| div().text_xs().text_color(p.muted).child(text::PRO[at])))
}
