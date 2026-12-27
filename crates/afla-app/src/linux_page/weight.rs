//! How much of the PC Linux uses now: each distribution as it says itself,
//! and all of them as Windows sees them. Followed only while the page is open.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use afla_core::linux::{Reading, Weight};
use afla_system::linux;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};
use crate::i18n::linux as text;
use crate::pages::Page;
use crate::widgets::*;

const EVERY: Duration = Duration::from_secs(4);
/// How long one with nothing open is left alone: asking would keep it on.
const LEFT_ALONE: Duration = Duration::from_secs(30);

/// What is known of a distribution.
enum Said {
    Asked,
    Weight(Weight),
    /// Nothing is open in there.
    Quiet(Instant),
}

type All = Arc<Mutex<BTreeMap<String, Said>>>;

#[derive(Default)]
pub struct Follow {
    on: bool,
    said: All,
    stop: Arc<AtomicBool>,
    before: Option<Reading>,
    whole: Option<Weight>,
    /// Ours: minimized, nobody is looking.
    window: Option<isize>,
}

impl Follow {
    pub fn of(&self, name: &str) -> Option<Weight> {
        let said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        match said.get(name)? {
            Said::Weight(weight) => Some(*weight),
            _ => None,
        }
    }

    /// All of Linux; none while it is off.
    pub fn whole(&self) -> Option<Weight> {
        self.whole
    }

    /// Development builds only: what a made-up PC would say.
    pub fn made_up(&mut self) {
        let weight = |mb: u64, cpu| Weight {
            memory: mb << 20,
            cpu,
        };
        self.on = true;
        self.whole = Some(weight(760, 6.2));
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        said.insert("Ubuntu".into(), Said::Weight(weight(410, 4.1)));
    }
}

/// Begins to follow, once; it ends when the page is left.
pub fn follow(app: &mut AflaApp, window: &Window, cx: &mut Context<AflaApp>) {
    if app.linux.follow.on || !app.linux.ready() || dev_env("AFLA_DEV_LINUX").is_some() {
        return;
    }
    app.linux.follow = Follow {
        on: true,
        window: crate::tray_menu::hwnd(window),
        ..Default::default()
    };
    let window = app.linux.follow.window;
    cx.spawn(async move |this, cx| {
        loop {
            while window.is_some_and(afla_system::desktop::is_minimized) {
                cx.background_executor().timer(EVERY).await;
            }
            let seen = cx
                .background_executor()
                .spawn(async { (linux::running(), linux::whole()) });
            let (running, whole) = seen.await;
            let goes_on = this.update(cx, |this, cx| {
                if this.page != Page::Linux {
                    this.linux.follow.stop.store(true, Ordering::Relaxed);
                    this.linux.follow = Follow::default();
                    return false;
                }
                see(this, running, whole);
                cx.notify();
                true
            });
            if !goes_on.unwrap_or(false) {
                break;
            }
            cx.background_executor().timer(EVERY).await;
        }
    })
    .detach();
}

fn see(app: &mut AflaApp, running: Vec<String>, whole: Option<Reading>) {
    let Some(facts) = &mut app.linux.facts else {
        return;
    };
    let follow = &mut app.linux.follow;
    follow.whole = whole.map(|now| {
        let weight = (follow.before).and_then(|before| now.since(&before, facts.processors));
        weight.unwrap_or(Weight {
            memory: now.memory,
            cpu: 0.,
        })
    });
    follow.before = whole;
    facts.running = running;
    let mut said = follow.said.lock().unwrap_or_else(PoisonError::into_inner);
    said.retain(|name, _| facts.running.contains(name));
    let ours = (facts.distributions.iter())
        .filter(|one| one.version == 2 && !one.owned() && facts.running.contains(&one.name));
    for one in ours {
        let wait = match said.get(&one.name) {
            Some(Said::Quiet(since)) => since.elapsed() < LEFT_ALONE,
            known => known.is_some(),
        };
        if !wait {
            said.insert(one.name.clone(), Said::Asked);
            listen(
                one.name.clone(),
                facts.processors,
                &follow.said,
                &follow.stop,
            );
        }
    }
}

fn listen(name: String, processors: u32, said: &All, stop: &Arc<AtomicBool>) {
    let (all, stop) = (said.clone(), stop.clone());
    std::thread::spawn(move || {
        let tell = |said| {
            let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
            all.insert(name.clone(), said);
        };
        let mut before: Option<Reading> = None;
        linux::watch(&name, &stop, |now| {
            if let Some(weight) = before.and_then(|before| now.since(&before, processors)) {
                tell(Said::Weight(weight));
            }
            before = Some(now);
        });
        tell(Said::Quiet(Instant::now()));
    });
}

/// The memory, of the most it may use (in MB), and the processor.
pub fn meters(weight: Weight, most: u32, ui: &Ui, at: usize) -> Div {
    let p = ui.p;
    let most = u64::from(most) << 20;
    let memory = text::OF[at]
        .replace("{size}", &afla_core::format::bytes(weight.memory))
        .replace("{all}", &afla_core::format::bytes(most));
    let part = weight.memory as f32 / most.max(1) as f32 * 100.;
    let cpu = afla_core::format::percent(weight.cpu);
    let one = |name: &'static str, value: String, percent: f32| {
        v_flex()
            .flex_1()
            .min_w(size_px(190.))
            .gap_1p5()
            .child(
                h_flex()
                    .gap_2()
                    .justify_between()
                    .text_xs()
                    .child(div().text_color(p.muted).child(name))
                    .child(div().font_family(MONO).child(value)),
            )
            .child(usage_bar(percent, p.accent, 5., &p))
    };
    h_flex()
        .flex_wrap()
        .gap_x_6()
        .gap_y_2()
        .child(one(text::RAM_NOW[at], memory, part))
        .child(one(text::CPU_NOW[at], cpu, weight.cpu))
}
