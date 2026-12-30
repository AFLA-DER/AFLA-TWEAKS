//! Linux (Pro): Windows Subsystem for Linux with Microsoft's own commands.
//! What is missing, the distributions on this PC, how much of it they may use
//! and the ones to install. The PC restarts, every Linux closes and a
//! distribution goes away only after a question.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use afla_core::distributions::Family;
use afla_core::linux::{Distribution, Facts, Limit, Limits, Online, Stage};
use afla_core::log::LogTag;
use afla_core::services::StartKind;
use afla_core::settings::{InternetUse, Language, Settings};
use afla_system::linux::{self, Shut};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, Question, dev_env};
use crate::assets::distribution_logo;
use crate::i18n::{Tr, linux as text};
use crate::pages::Page;
use crate::programs_page::{ask_once, consent_card};
use crate::resident_link::{self, TweakError};
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::*;

pub mod setup;
mod sheet;
mod weight;

/// How often the page follows an installation.
const TICK: Duration = Duration::from_millis(250);

/// What an installation does, in this order.
#[derive(Clone, Default)]
struct Plan {
    install: bool,
    account: Option<Account>,
    desktop: bool,
}

/// The person's account in Linux: from here it only goes to Linux.
#[derive(Clone)]
struct Account {
    user: String,
    pass: String,
}

const ACCOUNT: u8 = 1;
const DESKTOP: u8 = 2;

/// How far an installation is.
struct Progress {
    /// 0: Linux itself.
    step: AtomicU8,
    /// Above 100: not known.
    percent: AtomicU8,
}

impl Progress {
    fn at(step: u8, percent: u8) -> Arc<Self> {
        Arc::new(Self {
            step: AtomicU8::new(step),
            percent: AtomicU8::new(percent),
        })
    }

    fn go(&self, step: u8) {
        self.percent.store(u8::MAX, Ordering::Relaxed);
        self.step.store(step, Ordering::Relaxed);
    }

    fn percent(&self) -> Option<u8> {
        Some(self.percent.load(Ordering::Relaxed)).filter(|done| *done <= 100)
    }

    fn step(&self) -> usize {
        usize::from(self.step.load(Ordering::Relaxed)).min(text::STEPS.len() - 1)
    }
}

/// How the desktop of a distribution opens.
#[derive(Clone)]
struct Opening {
    name: String,
    title: String,
    size: String,
    dpi: u32,
    layout: &'static str,
    locale: &'static str,
    dark: bool,
}

#[derive(Clone)]
enum Work {
    Enable,
    /// Turns its services on again.
    Services,
    Install {
        name: String,
        title: String,
        plan: Plan,
        progress: Arc<Progress>,
        stop: Arc<AtomicBool>,
        /// The desktop that opens when it is done.
        opens: Option<Box<Opening>>,
    },
    /// Opens its desktop.
    Open(String),
    /// Closes every Linux.
    Close,
    Remove(String),
}

impl Work {
    fn install(name: String, title: String, plan: Plan) -> Self {
        Work::Install {
            name,
            title,
            progress: Progress::at(if plan.install { 0 } else { DESKTOP }, u8::MAX),
            plan,
            stop: Default::default(),
            opens: None,
        }
    }
}

enum Ask {
    Restart,
    /// Whether to close every Linux, and what opens after.
    Close(Option<Opening>),
    /// Whether to add the desktop it is about to open.
    Desktop(Opening),
    /// Its name, and where the user types it.
    Remove(String, Entity<InputState>),
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct LinuxState {
    /// The state was read since the page opened.
    pub asked: bool,
    facts: Option<Facts>,
    list: Option<Result<Vec<Online>, String>>,
    list_asked: bool,
    /// The distribution whose sheet is open.
    open: Option<String>,
    /// The questions before an installation.
    setup: Option<setup::Setup>,
    work: Option<Work>,
    ask: Option<Ask>,
    /// The distributions the app put a desktop in.
    desktops: Vec<String>,
    /// How much each distribution may use, by its name.
    own: BTreeMap<String, Limits>,
    /// The one whose limits show in its row.
    tuned: Option<String>,
    follow: weight::Follow,
    /// The limits changed while something was open.
    limits_wait: bool,
    /// Windows was made ready in this run: the restart is still to do.
    restart: bool,
}

impl LinuxState {
    /// Closes the question or the sheet; false when none was open.
    pub fn close_dialog(&mut self) -> bool {
        self.ask.take().is_some() || self.setup.take().is_some() || self.open.take().is_some()
    }

    /// The page opens: its data is read again.
    pub fn opened(&mut self) {
        self.asked = false;
        (self.ask, self.setup, self.open) = (None, None, None);
    }

    fn listed(&self, name: &str) -> Option<&Online> {
        let mut list = self.list.as_ref()?.as_ref().ok()?.iter();
        list.find(|one| one.name == name)
    }

    /// Already on this PC.
    fn here(&self, name: &str) -> bool {
        let facts = self.facts.as_ref();
        facts.is_some_and(|facts| facts.distributions.iter().any(|one| one.name == name))
    }

    /// Its name on Microsoft's list, or the one it has here.
    fn title(&self, name: &str) -> String {
        self.listed(name).map_or(name, |one| &one.title).to_string()
    }

    fn limits_of(&self, name: &str) -> Limits {
        self.own.get(name).copied().unwrap_or_default()
    }

    /// Windows has all it takes to install one.
    fn ready(&self) -> bool {
        matches!(self.stage(), Some(Stage::Ready | Stage::Hypervisor))
    }

    fn stage(&self) -> Option<Stage> {
        let stage = self.facts.as_ref()?.stage();
        // Windows shows its component only after the restart.
        Some(match stage {
            Stage::Install if self.restart => Stage::Restart,
            stage => stage,
        })
    }
}

pub(crate) fn open(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.linux.asked = true;
    let first = app.linux.list.is_none();
    let task = cx.background_executor().spawn(async move {
        let kept = first.then(settings_store::linux_list);
        let own = settings_store::linux_limits();
        (linux::facts(), kept, settings_store::linux_desktops(), own)
    });
    cx.spawn(async move |this, cx| {
        let (mut facts, kept, desktops, own) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.linux.desktops = desktops;
            this.linux.own = own;
            // Whatever starts now has the new limits.
            this.linux.limits_wait &= !facts.running.is_empty();
            // Development builds only: AFLA_DEV_LINUX=<stage>, installing or
            // removing shows the page in that state.
            if let Some(state) = dev_env("AFLA_DEV_LINUX") {
                made_up(&mut facts, &state);
                this.linux.desktops = vec!["Ubuntu".into()];
                this.linux.tuned = Some("Ubuntu".into());
                let half = Limits {
                    memory: Some(2048),
                    ..Default::default()
                };
                this.linux.own = [("Ubuntu".into(), half)].into();
                this.linux.follow.made_up();
                let working = |name: &str, title: &str, step, percent| Work::Install {
                    name: name.into(),
                    title: title.into(),
                    plan: Default::default(),
                    progress: Progress::at(step, percent),
                    stop: Default::default(),
                    opens: None,
                };
                this.linux.limits_wait = state == "limits";
                this.linux.work = match state.as_str() {
                    "installing" => Some(working("Debian", "Debian GNU/Linux", 0, 42)),
                    "adding" => Some(working(
                        "kali-linux",
                        "Kali Linux Rolling",
                        DESKTOP,
                        u8::MAX,
                    )),
                    "opening" => Some(Work::Open("Ubuntu".into())),
                    "enabling" => Some(Work::Enable),
                    "waking" => Some(Work::Services),
                    _ => None,
                };
            }
            this.linux.facts = Some(facts);
            // Last time's list, until Microsoft's arrives.
            if let Some(kept) = kept.flatten() {
                this.linux.list.get_or_insert(Ok(kept));
            }
            cx.notify();
        });
    })
    .detach();
}

/// Development builds only: what a PC in that state would say.
fn made_up(facts: &mut Facts, state: &str) {
    let have = |name: &str, bytes, default| Distribution {
        name: name.into(),
        version: 2,
        default,
        bytes: Some(bytes),
    };
    *facts = Facts {
        package: Some("2.7.14.0".into()),
        platform: true,
        virtualization: true,
        hypervisor: true,
        memory: facts.memory,
        processors: facts.processors,
        distributions: vec![
            have("AlmaLinux-9", 640_000_000, false),
            have("docker-desktop", 312_000_000, false),
            have("kali-linux", 910_000_000, false),
            have("Ubuntu", 3_420_000_000, true),
        ],
        running: vec!["docker-desktop".into(), "Ubuntu".into()],
        ..Default::default()
    };
    match state {
        "firmware" => facts.virtualization = false,
        "install" | "enabling" => (facts.package, facts.platform) = (None, false),
        "restart" => (facts.platform, facts.restart) = (false, true),
        "services" | "waking" => facts.disabled = vec!["hns".into(), "WSLService".into()],
        "hypervisor" => facts.hypervisor = false,
        "limits" => (facts.limits.processors, facts.limits.memory) = (Some(4), Some(1024)),
        _ => {}
    }
    if !facts.platform {
        facts.distributions.clear();
    }
}

fn read_list(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.linux.list_asked = true;
    if let Some(Err(_)) = app.linux.list {
        app.linux.list = None;
    }
    let task = cx.background_executor().spawn(async {
        let kept = settings_store::linux_list().unwrap_or_default();
        let list = linux::online(&kept);
        if let Ok(list) = &list
            && *list != kept
        {
            settings_store::save_linux_list(list);
        }
        list
    });
    cx.spawn(async move |this, cx| {
        let list = task.await;
        let _ = this.update(cx, |this, cx| {
            if let Err(error) = &list {
                crate::logs::error(cx, LogTag::Install, format!("WSL: {error}"));
            }
            // Without Internet the list of the last time stays.
            if list.is_ok() || !matches!(this.linux.list, Some(Ok(_))) {
                this.linux.list = Some(list);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Does one thing off the window's thread, says how it went and reads the
/// state again.
fn start(app: &mut AflaApp, work: Work, cx: &mut Context<AflaApp>) {
    if app.linux.work.is_some() {
        return;
    }
    app.linux.work = Some(work.clone());
    cx.notify();
    let language = settings_store::settings(cx).language;
    let job = std::thread::spawn({
        let work = work.clone();
        move || match work {
            Work::Enable => linux::enable(),
            // The resident does it: see `wake`. A desktop: see `show`.
            Work::Services | Work::Open(_) => Ok(()),
            Work::Close => linux::shutdown(),
            Work::Remove(name) => {
                linux::remove(&name)?;
                settings_store::keep_linux_desktop(&name, false);
                settings_store::keep_linux_limits(&name, Limits::default());
                Ok(())
            }
            Work::Install {
                name,
                plan,
                progress,
                stop,
                ..
            } => set_up(&name, plan, &progress, stop, language),
        }
    });
    cx.spawn(async move |this, cx| {
        while !job.is_finished() {
            cx.background_executor().timer(TICK).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }
        let result = job.join().unwrap_or_else(|_| Err("panic".into()));
        let _ = this.update(cx, |this, cx| {
            this.linux.work = None;
            let mut opens = None;
            let at = crate::i18n::at(cx);
            let named = |what: crate::i18n::Both, name: &str| what[at].replace("{name}", name);
            match (&work, result) {
                (
                    Work::Install {
                        stop,
                        title,
                        progress,
                        ..
                    },
                    Err(error),
                ) => {
                    let step = progress.step();
                    if stop.load(Ordering::Relaxed) && step != usize::from(ACCOUNT) {
                        let said = named(text::STOPPED[step], title);
                        settings_store::set_notice_in(cx, LogTag::Install, said, true);
                    } else {
                        let said = named(text::FAILED[step], title).replace("{error}", &error);
                        settings_store::set_failure_in(cx, LogTag::Install, said);
                    }
                }
                (_, Err(error)) => {
                    settings_store::set_failure_in(cx, LogTag::Install, format!("WSL: {error}"));
                }
                (work, Ok(())) => {
                    if let Work::Install {
                        opens: Some(what), ..
                    } = work
                    {
                        opens = Some(what.clone());
                    }
                    let said = match work {
                        Work::Enable => {
                            this.linux.restart = true;
                            text::ENABLED[at].to_string()
                        }
                        Work::Services | Work::Open(_) => return,
                        Work::Close => text::CLOSED[at].to_string(),
                        Work::Install { title, plan, .. } if plan.install => {
                            named(text::DONE, title)
                        }
                        Work::Install { title, .. } => named(text::ADDED, title),
                        Work::Remove(name) => named(text::REMOVED, name),
                    };
                    settings_store::set_notice_in(cx, LogTag::Install, said, true);
                }
            }
            open(this, cx);
            if let Some(what) = opens {
                show(this, *what, false, cx);
            }
        });
    })
    .detach();
}

/// Downloads, makes the account, adds the desktop. The step that failed stays
/// in `progress`: what was done before it is there to stay.
fn set_up(
    name: &str,
    plan: Plan,
    progress: &Progress,
    stop: Arc<AtomicBool>,
    language: Language,
) -> Result<(), String> {
    let percent = |done| progress.percent.store(done, Ordering::Relaxed);
    if plan.install {
        // One of the same name may have been here before.
        settings_store::keep_linux_desktop(name, false);
        linux::install(name, stop.clone(), percent)?;
    }
    if let Some(Account { user, pass }) = &plan.account {
        progress.go(ACCOUNT);
        linux::account(name, user, pass)?;
    }
    if !plan.desktop {
        return linux::rest(name);
    }
    progress.go(DESKTOP);
    let italian = language == Language::It;
    linux::desktop(name, italian, locale(language), &stop, percent)?;
    settings_store::keep_linux_desktop(name, true);
    Ok(())
}

fn locale(language: Language) -> &'static str {
    match language {
        Language::It => "it_IT.UTF-8",
        Language::En => "en_US.UTF-8",
    }
}

/// How the desktop opens from this window: most of its screen, with letters
/// as large as Windows' and Windows' keyboard.
fn opening(app: &AflaApp, name: &str, window: &Window, cx: &App) -> Opening {
    let scale = window.scale_factor();
    let screen = window.display(cx).map(|display| display.bounds().size);
    let screen = screen.unwrap_or_else(|| window.bounds().size);
    let [width, height] = [screen.width, screen.height].map(|length| f32::from(length) * scale);
    let (size, dpi) = afla_core::linux::screen(width, height, scale);
    Opening {
        name: name.to_string(),
        title: app.linux.title(name),
        size,
        dpi,
        layout: afla_core::linux::layout(afla_system::layouts::in_use()),
        locale: locale(settings_store::settings(cx).language),
        dark: cx.global::<Palette>().is_dark,
    }
}

/// Opens a distribution from its button: its desktop, put there first if it
/// isn't.
fn enter(app: &mut AflaApp, name: &str, window: &Window, cx: &mut Context<AflaApp>) {
    if app.linux.work.is_some() {
        return;
    }
    let what = opening(app, name, window, cx);
    if app.linux.desktops.iter().any(|one| one == name) {
        show(app, what, false, cx);
    } else {
        app.linux.ask = Some(Ask::Desktop(what));
        cx.notify();
    }
}

/// Opens a desktop; `close_all`: after closing every Linux, which the user
/// said yes to.
fn show(app: &mut AflaApp, what: Opening, close_all: bool, cx: &mut Context<AflaApp>) {
    if app.linux.work.is_some() {
        return;
    }
    app.linux.work = Some(Work::Open(what.name.clone()));
    cx.notify();
    // A thread of its own: it waits for a window.
    let (send, opened) = futures::channel::oneshot::channel();
    let one = what.clone();
    let limits = app.linux.own.get(&what.name).copied();
    let at = crate::i18n::at(cx);
    std::thread::spawn(move || {
        let family = Family::of(&one.name);
        let color = family.and_then(Family::color).unwrap_or_default();
        let look = linux::Look {
            title: &one.title,
            size: one.size,
            dpi: one.dpi,
            layout: one.layout,
            locale: one.locale,
            dark: one.dark,
            color: &format!("#{color:06x}"),
            logo: &family.map(distribution_logo).unwrap_or_default(),
            full: text::FULL_SCREEN[at],
            leave: text::LEAVE_FULL_SCREEN[at],
            keys: text::KEYBOARD[at],
            keys_leave: text::LEAVE_KEYBOARD[at],
            keys_alone: text::KEYBOARD_ALONE[at],
        };
        let _ = send.send(linux::open_desktop(&one.name, &look, limits, close_all));
    });
    cx.spawn(async move |this, cx| {
        let opened = opened.await.unwrap_or(Err(Shut::Failed("panic".into())));
        let _ = this.update(cx, |this, cx| {
            this.linux.work = None;
            let at = crate::i18n::at(cx);
            let failed = match opened {
                Ok(()) => None,
                Err(Shut::Stale) => {
                    this.linux.ask = Some(Ask::Close(Some(what)));
                    None
                }
                Err(Shut::Windowless) => Some(text::WINDOWLESS[at].to_string()),
                Err(Shut::Missing) => {
                    settings_store::keep_linux_desktop(&what.name, false);
                    this.linux.ask = Some(Ask::Desktop(what));
                    None
                }
                Err(Shut::Failed(error)) => {
                    let said = text::NOT_OPEN[at].replace("{name}", &what.title);
                    Some(said.replace("{error}", &error))
                }
            };
            if let Some(said) = failed {
                settings_store::set_failure_in(cx, LogTag::Install, said);
            }
            open(this, cx);
        });
    })
    .detach();
}

/// Puts the services Linux needs on Manual and starts them: nothing to
/// restart. How each one was stays in the kit, as from the Services page.
fn wake(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let names = match &app.linux.facts {
        Some(facts) if app.linux.work.is_none() => facts.disabled.clone(),
        _ => return,
    };
    if settings_store::settings(cx).backups.before_changes {
        settings_store::auto_backup(cx);
    }
    // Tailored services must not turn them off again.
    let mut plan = settings_store::service_plan();
    plan.uses
        .insert(afla_core::service_plan::Use::Virtual, true);
    settings_store::save_service_plan(&plan);
    app.linux.work = Some(Work::Services);
    cx.notify();
    cx.spawn(async move |this, cx| {
        let mut failed = None;
        for name in names {
            let set = this.update(cx, |_, cx| {
                let start = Some(StartKind::Manual);
                resident_link::service_start(cx, &name, &name, start)
            });
            let Ok(set) = set else { return };
            if let Err(error) = set.answer.await.unwrap_or(Err(TweakError::NoResident)) {
                failed = Some((text::NOT_ON_MANUAL, name, error));
                break;
            }
            crate::services_page::plan::forget(&name);
            let run = this.update(cx, |_, cx| resident_link::service_run(cx, &name, true));
            let Ok(run) = run else { return };
            if let Err(error) = run.answer.await.unwrap_or(Err(TweakError::NoResident)) {
                failed = Some((text::NOT_STARTED, name, error));
            }
        }
        let _ = this.update(cx, |this, cx| {
            this.linux.work = None;
            let at = crate::i18n::at(cx);
            match failed {
                None => {
                    let said = text::AWAKE[at].to_string();
                    settings_store::set_notice_in(cx, LogTag::Windows, said, true);
                }
                Some((what, name, error)) => {
                    let error = resident_link::error_text(cx, error);
                    let said = what[at].replace("{name}", &name).replace("{error}", &error);
                    settings_store::set_failure_in(cx, LogTag::Windows, said);
                }
            }
            open(this, cx);
        });
    })
    .detach();
}

fn name_input(window: &mut Window, cx: &mut Context<AflaApp>) -> Entity<InputState> {
    cx.new(|cx| {
        let input = InputState::new(window, cx);
        input.focus(window, cx);
        input
    })
}

/// The questions: the restart, what to close, a distribution's files; or the
/// questions before an installation, or a distribution's sheet.
pub fn dialog(
    app: &AflaApp,
    window: &mut Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    let close = |this: &mut AflaApp| {
        this.linux.close_dialog();
    };
    let Some(ask) = app.linux.ask.as_ref() else {
        if app.linux.setup.is_some() {
            return setup::dialog(app, ui, tr, at, window, cx);
        }
        let name = app.linux.open.clone()?;
        return Some(sheet::dialog(app, &name, ui, tr, at, cx));
    };
    Some(match ask {
        Ask::Restart => crate::app::ask(
            Question {
                id: "linux-restart-ask",
                icon: IconName::Power,
                title: text::RESTART_TITLE[at].into(),
                yes: text::RESTART_YES[at].into(),
                kind: ButtonKind::Danger,
            },
            body_text(text::RESTART_TEXT[at], &p),
            close,
            |this, cx| {
                this.linux.ask = None;
                settings_store::restart_pc(cx);
                cx.notify();
            },
            ui,
            tr,
            cx,
        ),
        Ask::Close(after) => {
            let running = (app.linux.facts.as_ref()).map(|facts| facts.running.join(", "));
            let why = after.as_ref().map(|one| {
                let said = text::CLOSE_WHY[at].replace("{name}", &one.title);
                body_text(said, &p)
            });
            let body = v_flex()
                .gap_3()
                .children(why)
                .child(body_text(text::CLOSE_TEXT[at], &p))
                .children(running.filter(|names| !names.is_empty()).map(|names| {
                    let said = text::RUNNING[at].replace("{names}", &names);
                    div().text_sm().child(said)
                }));
            crate::app::ask(
                Question {
                    id: "linux-close-ask",
                    icon: IconName::Power,
                    title: text::CLOSE_TITLE[at].into(),
                    yes: text::CLOSE_YES[at].into(),
                    kind: ButtonKind::Danger,
                },
                body,
                close,
                |this, cx| match this.linux.ask.take() {
                    Some(Ask::Close(Some(after))) => show(this, after, true, cx),
                    _ => start(this, Work::Close, cx),
                },
                ui,
                tr,
                cx,
            )
        }
        Ask::Desktop(what) => crate::app::ask(
            Question {
                id: "linux-desktop-ask",
                icon: IconName::Monitor,
                title: text::ADD_TITLE[at].replace("{name}", &what.title).into(),
                yes: text::ADD_YES[at].into(),
                kind: ButtonKind::Primary,
            },
            body_text(text::ADD_TEXT[at], &p),
            close,
            |this, cx| {
                if let Some(Ask::Desktop(what)) = this.linux.ask.take() {
                    let plan = Plan {
                        desktop: true,
                        ..Default::default()
                    };
                    let mut work = Work::install(what.name.clone(), what.title.clone(), plan);
                    if let Work::Install { opens, .. } = &mut work {
                        *opens = Some(Box::new(what));
                    }
                    start(this, work, cx);
                }
            },
            ui,
            tr,
            cx,
        ),
        Ask::Remove(name, input) => {
            let named = |what: crate::i18n::Both| what[at].replace("{name}", name);
            let body = v_flex()
                .gap_3()
                .child(attention(text::REMOVE_TEXT[at], &p))
                .child(div().text_sm().child(named(text::TYPE_NAME)))
                .child(Input::new(input));
            crate::app::ask(
                Question {
                    id: "linux-remove-ask",
                    icon: IconName::Trash,
                    title: named(text::REMOVE_TITLE).into(),
                    yes: text::REMOVE_YES[at].into(),
                    kind: ButtonKind::Danger,
                },
                body,
                close,
                |this, cx| {
                    let Some(Ask::Remove(name, input)) = this.linux.ask.take() else {
                        return;
                    };
                    if input.read(cx).value().trim() == name {
                        start(this, Work::Remove(name), cx);
                    } else {
                        let said = text::NOT_THE_NAME[crate::i18n::at(cx)];
                        settings_store::show_notice(cx, said.into(), false);
                        cx.notify();
                    }
                },
                ui,
                tr,
                cx,
            )
        }
    })
}

pub fn render(
    app: &mut AflaApp,
    window: &mut Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let at = s.language as usize;
    let info = Page::Linux.info(s.language, s.mode);
    if !app.linux.asked {
        open(app, cx);
    }
    // Development builds only: AFLA_DEV_LINUX=ask, restart-ask, close-ask,
    // desktop-ask or setup shows a question.
    if app.linux.facts.is_none() {
        let state = dev_env("AFLA_DEV_LINUX");
        if state.as_deref() == Some("setup") && app.linux.setup.is_none() {
            let name = dev_env("AFLA_DEV_DISTRIBUTION").unwrap_or("Debian".into());
            setup::begin(app, &name, "Debian GNU/Linux", window, cx);
        }
        app.linux.ask = match state.as_deref() {
            Some("restart-ask") => Some(Ask::Restart),
            Some("close-ask") => Some(Ask::Close(Some(opening(app, "Ubuntu", window, cx)))),
            Some("desktop-ask") => Some(Ask::Desktop(opening(app, "Ubuntu", window, cx))),
            Some("ask") => Some(Ask::Remove("Ubuntu".into(), name_input(window, cx))),
            _ => None,
        };
        // Development builds only: AFLA_DEV_DISTRIBUTION=<name> opens its sheet.
        app.linux.open = dev_env("AFLA_DEV_DISTRIBUTION");
    }
    weight::follow(app, window, cx);
    // The same makers and the same data as WinGet's: its permission.
    let allowed = s.internet.programs.allowed();
    if !allowed {
        ask_once(app, InternetUse::Programs, s, cx);
    } else if !app.linux.list_asked {
        read_list(app, cx);
    }
    let mut blocks = vec![
        page_header(info.title, s.explain.pick(text::SUBTITLE)[at], &p).into_any_element(),
        state_card(&app.linux, allowed, ui, at, cx).into_any_element(),
        mine(&app.linux, ui, at, window, cx).into_any_element(),
    ];
    let limits = setup::limits_card(&app.linux, ui, at, window, cx);
    blocks.extend(limits.map(IntoElement::into_any_element));
    if allowed {
        blocks.push(list(&app.linux, ui, at, cx).into_any_element());
    } else {
        blocks.extend(consent_card(app, InternetUse::Programs, ui, tr, s, cx));
    }
    page("linux", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// The parts Linux needs, and the one thing to do next.
fn state_card(
    state: &LinuxState,
    allowed: bool,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let head = headline(IconName::HeartPulse, text::STATE[at], "", &p).child(small_button(
        "linux-again",
        text::AGAIN[at],
        Some(IconName::RefreshCw),
        ButtonKind::Ghost,
        cx.listener(|this, _: &ClickEvent, _, cx| open(this, cx)),
        ui,
        cx,
    ));
    let Some((facts, stage)) = state.facts.as_ref().zip(state.stage()) else {
        return card(&p).child(head).child(status_line(
            IconName::HeartPulse,
            text::READING[at],
            &p,
        ));
    };
    let on = |on: bool| match on {
        true => (text::ON[at].to_string(), Tone::Success),
        false => (text::OFF[at].to_string(), Tone::Accent),
    };
    let package = match &facts.package {
        Some(version) => (format!("{} {version}", text::VERSION[at]), Tone::Success),
        None => (text::MISSING[at].to_string(), Tone::Accent),
    };
    let platform = match stage {
        Stage::Restart => (text::AFTER_RESTART[at].to_string(), Tone::Neutral),
        _ => on(facts.platform),
    };
    let parts = [package, platform, on(facts.virtualization)]
        .into_iter()
        .zip(text::PARTS)
        .map(|((value, tone), name)| {
            h_flex()
                .gap_3()
                .items_center()
                .child(div().flex_1().min_w_0().text_sm().child(name[at]))
                .child(badge(value, tone, &p))
        });
    let [title, about] = text::next(stage);
    let mut about = about[at].to_string();
    if stage == Stage::Services {
        about.push_str(&format!(" {}.", facts.disabled.join(", ")));
    }
    let working = match state.work {
        Some(Work::Enable) => Some(text::ENABLING[at]),
        Some(Work::Services) => Some(text::WAKING[at]),
        _ => None,
    };
    let action = match stage {
        _ if working.is_some() => None,
        Stage::Install if allowed => Some((
            text::ENABLE[at],
            IconName::Download,
            Box::new(|this: &mut AflaApp, cx: &mut Context<AflaApp>| start(this, Work::Enable, cx))
                as Box<dyn Fn(&mut AflaApp, &mut Context<AflaApp>)>,
        )),
        Stage::Restart => Some((
            text::RESTART[at],
            IconName::Power,
            Box::new(|this: &mut AflaApp, cx: &mut Context<AflaApp>| {
                this.linux.ask = Some(Ask::Restart);
                cx.notify();
            }) as _,
        )),
        Stage::Services => Some((text::SERVICES[at], IconName::Play, Box::new(wake) as _)),
        _ => None,
    };
    let (icon, color) = match stage {
        Stage::Ready => (IconName::CircleCheck, p.green),
        Stage::Restart => (IconName::Power, p.risk[2]),
        _ => (IconName::Info, p.accent),
    };
    card(&p)
        .child(head)
        .child(v_flex().gap_2().children(parts))
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .pt_4()
                .border_t_1()
                .border_color(p.border)
                .child(icon_badge(icon, color, 40., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(size_px(260.))
                        .gap_1()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title[at]))
                        .child(body_text(
                            working.map_or(about, |said| said.to_string()),
                            &p,
                        )),
                )
                .children(action.map(|(label, icon, act)| {
                    button(
                        "linux-next",
                        label,
                        Some(icon),
                        ButtonKind::Primary,
                        cx.listener(move |this, _: &ClickEvent, _, cx| act(this, cx)),
                        ui,
                        cx,
                    )
                })),
        )
}

/// The distributions on this PC, and the one on its way in.
fn mine(
    state: &LinuxState,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let mut panel =
        card(&p)
            .gap_3()
            .child(headline(IconName::SquareTerminal, text::MINE[at], "", &p));
    let Some(facts) = &state.facts else {
        return panel;
    };
    let arriving = match &state.work {
        Some(Work::Install { name, title, .. }) if !state.here(name) => Some((name, title)),
        _ => None,
    };
    if let Some((name, title)) = arriving {
        panel = panel.child(
            v_flex()
                .gap_3()
                .pt_3()
                .border_t_1()
                .border_color(p.border)
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_3()
                        .items_center()
                        .child(sheet::mark(name, title, 36., ui))
                        .child(row_text(title.clone(), doing(state, name, at), &p))
                        .children(following(&state.work, "new", ui, at, cx)),
                )
                .child(so_far(&state.work, "new", ui)),
        );
    } else if facts.distributions.is_empty() {
        return panel.child(status_line(IconName::SquareTerminal, text::NONE[at], &p));
    }
    for one in &facts.distributions {
        panel = panel.child(owned_row(state, facts, one, ui, at, window, cx));
    }
    panel.child(body_text(text::FIRST_TIME[at], &p).text_xs())
}

/// What is being done to a distribution; empty when nothing is.
fn doing(state: &LinuxState, name: &str, at: usize) -> String {
    let (said, title) = match &state.work {
        Some(Work::Remove(one)) if one == name => (text::REMOVING, name),
        Some(Work::Open(one)) if one == name => (text::OPENING, name),
        Some(Work::Install {
            name: one,
            title,
            progress,
            ..
        }) if one == name => (text::STEPS[progress.step()], title.as_str()),
        _ => return String::new(),
    };
    said[at].replace("{name}", title)
}

/// One of the distributions on this PC: what it is, what it weighs now and
/// what can be done with it.
fn owned_row(
    state: &LinuxState,
    facts: &Facts,
    one: &Distribution,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let mut about = vec![format!("WSL {}", one.version)];
    if let Some(bytes) = one.bytes {
        let size = afla_core::format::bytes(bytes);
        about.push(text::TAKES[at].replace("{size}", &size));
    }
    let can_have = one.version == 2
        && Family::of(&one.name).is_some_and(|family| family.desktop(false).is_some());
    if one.owned() {
        about.push(text::OWNED[at].to_string());
    } else if !can_have {
        about.push(text::HAS_TERMINAL[at].to_string());
    } else if state.desktops.contains(&one.name) {
        about.push(text::HAS_DESKTOP[at].to_string());
    }
    let running = facts.running.contains(&one.name);
    let mut badges = Vec::new();
    if one.default {
        badges.push(badge(text::DEFAULT[at], Tone::Neutral, &p));
    }
    if running {
        badges.push(badge(text::IS_OPEN[at], Tone::Success, &p));
    }
    let head = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(sheet::mark(&one.name, &one.name, 36., ui))
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(220.))
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(one.name.clone()),
                        )
                        .children(badges),
                )
                .child(div().text_xs().text_color(p.muted).child(about.join(" · "))),
        );
    let row = v_flex().gap_3().pt_3().border_t_1().border_color(p.border);
    let doing = doing(state, &one.name, at);
    if !doing.is_empty() {
        let head =
            (head.child(body_text(doing, &p))).children(following(&state.work, "mine", ui, at, cx));
        return row.child(head).child(so_far(&state.work, "mine", ui));
    }
    if one.owned() {
        return row.child(head);
    }
    let tuned = state.tuned.as_ref() == Some(&one.name);
    let own = state.limits_of(&one.name);
    let [entered, opened, chosen, removed] = [(); 4].map(|_| one.name.clone());
    let head = head
        .children(can_have.then(|| {
            small_button(
                format!("linux-open-{}", one.name),
                text::OPEN[at],
                Some(IconName::Monitor),
                ButtonKind::Primary,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    enter(this, &entered, window, cx);
                }),
                ui,
                cx,
            )
        }))
        .child(small_button(
            format!("linux-terminal-{}", one.name),
            text::TERMINAL[at],
            Some(IconName::Terminal),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                let limits = this.linux.own.get(&opened).copied();
                let name = opened.clone();
                let log = format!("WSL: {name}");
                let job = move || linux::open(&name, limits);
                crate::power_page::in_background(job, None, log, |_, _| {}, cx);
            }),
            ui,
            cx,
        ))
        .children((one.version == 2).then(|| {
            small_button(
                format!("linux-tune-{}", one.name),
                text::LIMITS[at],
                Some(IconName::Gauge),
                ButtonKind::Choice(tuned),
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let open = this.linux.tuned.as_ref() == Some(&chosen);
                    this.linux.tuned = (!open).then(|| chosen.clone());
                    cx.notify();
                }),
                ui,
                cx,
            )
        }))
        .child(small_button(
            format!("linux-remove-{}", one.name),
            text::REMOVE[at],
            Some(IconName::Trash),
            ButtonKind::Danger,
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                if this.linux.work.is_none() {
                    let input = name_input(window, cx);
                    this.linux.ask = Some(Ask::Remove(removed.clone(), input));
                    cx.notify();
                }
            }),
            ui,
            cx,
        ));
    // Under the name, past the logo.
    let under = || div().pl(size_px(48.));
    let now = state.follow.of(&one.name).filter(|_| running);
    row.child(head)
        .children(now.map(|now| {
            let most = facts.one_may_use(Limit::Memory, own);
            under().child(weight::meters(now, most, ui, at))
        }))
        .when(tuned, |row| {
            let limits = setup::limits(facts, Some((&one.name, own)), ui, at, window, cx);
            row.child(
                under().child(
                    v_flex()
                        .gap_3()
                        .children(limits)
                        .child(body_text(text::ONE_WHEN[at], &p).text_xs()),
                ),
            )
        })
}

/// How much of the installation is done; without a number, that it goes on.
fn so_far(work: &Option<Work>, place: &'static str, ui: &Ui) -> AnyElement {
    let color = ui.p.accent;
    let done = match work {
        Some(Work::Install { progress, .. }) => progress.percent(),
        _ => None,
    };
    match done {
        Some(done) => usage_bar(f32::from(done), color, 5., &ui.p).into_any_element(),
        None => moving_bar(place, color, 5., ui),
    }
}

/// How far the installation is, and the button that stops it.
fn following(
    work: &Option<Work>,
    place: &str,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let Some(Work::Install { progress, stop, .. }) = work else {
        return Vec::new();
    };
    let done = progress.percent();
    let done = done.map(|done| badge(format!("{done}%"), Tone::Accent, &ui.p).into_any_element());
    // The account takes a moment and is not left halfway.
    let stop = (progress.step() != usize::from(ACCOUNT)).then(|| {
        let stop = stop.clone();
        small_button(
            format!("linux-stop-{place}"),
            text::STOP[at],
            Some(IconName::X),
            ButtonKind::Secondary,
            cx.listener(move |_, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                stop.store(true, Ordering::Relaxed);
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    done.into_iter().chain(stop).collect()
}

/// What can be done with a distribution of the list, in its row (`small`)
/// and in its sheet: install it, follow it, stop it.
fn actions(
    state: &LinuxState,
    one: &Online,
    small: bool,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let p = ui.p;
    let place = if small { "row" } else { "sheet" };
    match &state.work {
        Some(Work::Install { name, .. }) if *name == one.name => {
            following(&state.work, place, ui, at, cx)
        }
        _ if state.here(&one.name) => {
            vec![badge(text::INSTALLED[at], Tone::Success, &p).into_any_element()]
        }
        None if state.ready() => {
            let (name, title) = (one.name.clone(), one.title.clone());
            let install = cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                setup::begin(this, &name, &title, window, cx);
            });
            let (key, icon) = (
                format!("linux-install-{place}-{}", one.name),
                IconName::Download,
            );
            let label = text::INSTALL[at];
            vec![if small {
                small_button(
                    key,
                    label,
                    Some(icon),
                    ButtonKind::Secondary,
                    install,
                    ui,
                    cx,
                )
            } else {
                button(key, label, Some(icon), ButtonKind::Primary, install, ui, cx)
            }]
        }
        _ => Vec::new(),
    }
}

/// Microsoft's list.
fn list(state: &LinuxState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let panel = card(&p).gap_3().child(headline(
        IconName::Download,
        text::LIST[at],
        text::LIST_TEXT[at],
        &p,
    ));
    let list = match &state.list {
        None => return panel.child(status_line(IconName::Download, text::LIST_READING[at], &p)),
        Some(Err(_)) => {
            return panel.child(
                h_flex()
                    .flex_wrap()
                    .gap_3()
                    .items_center()
                    .child(body_text(text::LIST_FAILED[at], &p).flex_1())
                    .child(small_button(
                        "linux-list-again",
                        text::AGAIN[at],
                        Some(IconName::RefreshCw),
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            read_list(this, cx);
                            cx.notify();
                        }),
                        ui,
                        cx,
                    )),
            );
        }
        Some(Ok(list)) => list,
    };
    let mut grid = fitting_grid(
        "linux-list",
        2,
        340. * settings_store::settings(cx).text_factor(),
        cx,
    )
    .gap_x_6()
    .gap_y_1();
    for one in list {
        let opened = one.name.clone();
        let about: Vec<String> = match doing(state, &one.name, at) {
            said if said.is_empty() => {
                let weight = sheet::weight(one, at);
                [Some(one.name.clone()), weight]
                    .into_iter()
                    .flatten()
                    .collect()
            }
            said => vec![said],
        };
        grid = grid.child(
            h_flex()
                .id(ElementId::Name(format!("linux-row-{}", one.name).into()))
                .role(Role::Button)
                .aria_label(one.title.clone())
                .min_h(size_px(56.))
                .px_2()
                .gap_3()
                .items_center()
                .rounded(px(R_CONTROL))
                .cursor_pointer()
                .hover(|row| row.bg(p.raised))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.linux.open = Some(opened.clone());
                    cx.notify();
                }))
                .child(sheet::mark(&one.name, &one.title, 36., ui))
                .child(row_text(one.title.clone(), about.join(" · "), &p))
                .children(actions(state, one, true, ui, at, cx)),
        );
    }
    panel
        .children((!state.ready()).then(|| body_text(text::LIST_WAITS[at], &p)))
        .child(grid)
}
