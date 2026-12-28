//! The drives' wear, in each drive's card of the Live monitor.

use afla_core::disk_wear::{DiskWear, Verdict, WORN};
use afla_core::format::{bytes, count, temperature};
use afla_core::monitor::Part;
use afla_core::settings::{Settings, UiMode};
use afla_system::resident::serde_json;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::details::{self, Detail};
use crate::i18n::disk_wear as text;
use crate::resident_link;
use crate::theme::Palette;
use crate::widgets::*;

const BAR: f32 = 90.;

#[derive(Default)]
pub struct WearState {
    /// Read since the page opened.
    pub asked: bool,
    disks: Option<Result<Vec<DiskWear>, String>>,
}

/// Reads them once each time the page opens.
pub fn follow(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.wear.asked {
        return;
    }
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
    let kind = kind(disk, at);
    match disk.hours {
        Some(hours) => format!("{kind} · {}: {}", text::HOURS[at], count(hours)),
        None => kind.to_string(),
    }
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

/// One drive's wear under `title`: it opens like every other entry.
fn row(disk: &DiskWear, title: String, s: Settings, p: &Palette) -> AnyElement {
    let at = s.language as usize;
    let verdict = disk.verdict();
    let opened = detail(disk, at);
    let raised = p.raised;
    let line = h_flex()
        .id(("disk-wear", disk.number as usize))
        .role(Role::Button)
        .aria_label(title.clone())
        .flex_wrap()
        .pt_3()
        .gap_3()
        .items_center()
        .border_t_1()
        .border_color(p.border)
        .cursor_pointer()
        .hover(move |row| row.bg(raised))
        .on_click(move |_, _, cx| details::open(opened.clone(), cx))
        .child(row_text(title, about(disk, at), p).min_w(size_px(150.)))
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
        ));
    let only_pro = disk.used.is_none() && s.mode != UiMode::Pro;
    v_flex()
        .gap_1()
        .child(line)
        .when(only_pro, |row| {
            row.child(div().text_xs().text_color(p.muted).child(text::PRO[at]))
        })
        .into_any_element()
}

/// The line in the card of `part`, when it is a drive Windows tells about.
pub fn line(app: &AflaApp, part: Part, s: Settings, p: &Palette) -> Option<AnyElement> {
    let Part::Disk(number) = part else {
        return None;
    };
    let disks = app.wear.disks.as_ref()?.as_ref().ok()?;
    let disk = disks.iter().find(|disk| disk.number == number)?;
    let title = text::TITLE[s.language as usize].to_string();
    Some(row(disk, title, s, p))
}

/// The drives without a card among `shown`, or why none could be read.
pub fn others(app: &AflaApp, shown: &[Part], s: Settings, p: &Palette) -> Option<Div> {
    let at = s.language as usize;
    let rows: Vec<AnyElement> = match app.wear.disks.as_ref()? {
        Err(error) => {
            let line = status_line(IconName::HardDrive, error.clone(), p);
            vec![line.into_any_element()]
        }
        Ok(disks) => (disks.iter())
            .filter(|disk| !shown.contains(&Part::Disk(disk.number)))
            .map(|disk| row(disk, disk.name.clone(), s, p))
            .collect(),
    };
    let head = || {
        headline(
            IconName::HeartPulse,
            text::OTHERS[at],
            text::OTHERS_TEXT[at],
            p,
        )
    };
    (!rows.is_empty()).then(|| card(p).child(head()).children(rows))
}
