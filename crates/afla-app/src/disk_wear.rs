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

use crate::i18n::disk_wear as text;
use crate::resident_link;
use crate::theme::Palette;
use crate::widgets::*;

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

/// One drive under `title`: how it is, and all it says about itself.
/// `degrees`: its temperature is not already beside it.
fn row(disk: &DiskWear, title: String, degrees: bool, s: Settings, p: &Palette) -> AnyElement {
    let at = s.language as usize;
    let verdict = disk.verdict();
    let facts = [
        (text::SPARE, disk.spare.map(|spare| format!("{spare}%"))),
        (text::HOURS, disk.hours.map(count)),
        (
            text::DEGREES,
            disk.degrees.filter(|_| degrees).map(temperature),
        ),
        (text::WRITTEN, disk.written.map(bytes)),
        (text::READ, disk.read.map(bytes)),
        (text::STARTS, disk.starts.map(count)),
        (text::CUT_OFF, disk.cut_off.map(count)),
        (text::ERRORS, disk.errors.map(count)),
    ];
    let facts = facts.into_iter().filter_map(|(name, value)| {
        Some(
            v_flex()
                .min_w(size_px(110.))
                .child(div().text_xs().text_color(p.dim).child(name[at]))
                .child(div().font_family(MONO).text_sm().child(value?)),
        )
    });
    let facts: Vec<Div> = facts.collect();
    let used = disk.used.map(|used| {
        let full = if used >= WORN { p.risk[2] } else { p.accent };
        h_flex()
            .gap_3()
            .items_center()
            .text_sm()
            .child(text::USED[at])
            .child(
                div()
                    .flex_1()
                    .child(usage_bar(f32::from(used.min(100)), full, 5., p)),
            )
            .child(div().font_family(MONO).child(format!("{used}%")))
    });
    let only_pro = disk.used.is_none() && s.mode != UiMode::Pro;
    let said = [
        Some(text::MEANINGS[verdict as usize][at]),
        only_pro.then(|| text::PRO[at]),
    ];
    v_flex()
        .pt_3()
        .gap_3()
        .border_t_1()
        .border_color(p.border)
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(row_text(title, kind(disk, at), p))
                .child(badge(
                    text::VERDICTS[verdict as usize][at],
                    match verdict {
                        Verdict::Good => Tone::Success,
                        Verdict::Unknown => Tone::Neutral,
                        Verdict::Failing | Verdict::Worn => Tone::Accent,
                    },
                    p,
                )),
        )
        .children(used)
        .when(!facts.is_empty(), |row| {
            row.child(h_flex().flex_wrap().gap_x_5().gap_y_2().children(facts))
        })
        .children(
            said.into_iter()
                .flatten()
                .map(|words| div().text_xs().text_color(p.muted).child(words)),
        )
        .into_any_element()
}

/// The line in the card of `part`, when it is a drive Windows tells about.
pub fn line(
    app: &AflaApp,
    part: Part,
    degrees: bool,
    s: Settings,
    p: &Palette,
) -> Option<AnyElement> {
    let Part::Disk(number) = part else {
        return None;
    };
    let disks = app.wear.disks.as_ref()?.as_ref().ok()?;
    let disk = disks.iter().find(|disk| disk.number == number)?;
    let title = text::TITLE[s.language as usize].to_string();
    Some(row(disk, title, degrees, s, p))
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
            .map(|disk| row(disk, disk.name.clone(), true, s, p))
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
