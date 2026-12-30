//! "Download and reinstall" (Settings, by the updates; the user's request of
//! 30/12/2026): for a trial build, or an app that doesn't work well. Unlike
//! an update it takes the latest public version whatever the one in use is,
//! same or older, and lets the installer put it there.
//!
//! The installer is downloaded in a folder of its own and checked against
//! GitHub's SHA-256: until it opens, the app in use is never touched.

use std::cmp::Ordering;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as Order};
use std::time::Duration;

use afla_core::updates::{LatestRelease, UpdateFile, parse_version};
use afla_system::install;
use afla_system::updates::{self as files, GetError};
use futures::future::{Either, select};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};
use crate::i18n::reinstall as words;
use crate::updates::{current_version, latest, percent};
use crate::widgets::{
    ButtonKind, Ui, attention, body_text, button, card, icon_badge, section_title, size_px,
    usage_bar,
};

/// How far it is, while its window is open.
#[derive(Clone, Debug)]
enum Stage {
    /// GitHub is being asked for the latest version.
    Asking,
    /// It waits for the user's yes.
    Found(Found),
    /// Bytes arrived so far.
    Getting(Found, u64),
    /// The installer opens, the app closes.
    Leaving(Found),
    Failed(Problem),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Problem {
    NoAnswer,
    /// The latest version has no file with a SHA-256 to check.
    NoFile,
    Download,
    Damaged,
    /// The installer didn't start.
    NotStarted,
}

/// The latest public version, next to the one in use.
#[derive(Clone, Debug)]
struct Found {
    version: String,
    file: UpdateFile,
    /// Against the version in use.
    order: Ordering,
    /// The program in use is that very file.
    identical: bool,
}

impl Found {
    fn of(release: LatestRelease, current: &str, sha256: Option<&str>) -> Option<Self> {
        let file = release.file?;
        Some(Self {
            order: parse_version(&release.tag)?.cmp(&parse_version(current)?),
            version: release.tag.trim_start_matches(['v', 'V']).to_string(),
            identical: sha256 == Some(file.sha256.as_str()),
            file,
        })
    }
}

/// The window's state; `None`: closed.
#[derive(Default)]
pub struct Reinstall {
    stage: Option<Stage>,
    /// Ends the download in progress.
    stop: Arc<AtomicBool>,
}

impl Reinstall {
    pub fn is_open(&self) -> bool {
        self.stage.is_some()
    }

    /// Closes the window; a download in progress ends and leaves nothing.
    pub fn close(&mut self) {
        self.stop.store(true, Order::Relaxed);
        self.stage = None;
    }
}

/// Where the installer is downloaded: never next to the program in use, and
/// not in its data, which a clean install deletes.
pub fn folder() -> PathBuf {
    std::env::temp_dir().join("AFLA-TWEAKS-setup")
}

/// Opens the window and asks GitHub: the click is the permission to.
/// Development builds: `AFLA_DEV_REINSTALL=0.4.1` makes up the answer, and no
/// installer is ever opened.
pub fn open(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let stop = Arc::new(AtomicBool::new(false));
    app.reinstall = Reinstall {
        stage: Some(Stage::Asking),
        stop: stop.clone(),
    };
    cx.notify();
    let asked = cx.background_executor().spawn(async {
        let release = match dev_env("AFLA_DEV_REINSTALL") {
            Some(version) => made_up(version),
            None => latest()?,
        };
        let exe = std::env::current_exe().ok();
        let own = exe.and_then(|exe| install::sha256_file(&exe));
        Ok::<_, String>(Found::of(release, &current_version(), own.as_deref()))
    });
    cx.spawn(async move |this, cx| {
        let asked = asked.await;
        let _ = this.update(cx, |this, cx| {
            if stop.load(Order::Relaxed) {
                return;
            }
            this.reinstall.stage = Some(match asked {
                Ok(Some(found)) => Stage::Found(found),
                Ok(None) => Stage::Failed(Problem::NoFile),
                Err(error) => {
                    log(&error, cx);
                    Stage::Failed(Problem::NoAnswer)
                }
            });
            cx.notify();
        });
    })
    .detach();
}

fn made_up(tag: String) -> LatestRelease {
    LatestRelease {
        tag,
        notes: String::new(),
        page: None,
        file: Some(UpdateFile {
            url: "https://127.0.0.1:9/none".into(),
            size: 52_815_360,
            sha256: String::new(),
        }),
    }
}

fn log(error: &str, cx: &mut App) {
    let text = words::LOG_FAILED[crate::i18n::at(cx)];
    crate::logs::error(cx, afla_core::log::LogTag::App, format!("{text}: {error}"));
}

/// "Download and reinstall": downloads, checks, then opens the installer.
fn go(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(Stage::Found(found)) = app.reinstall.stage.clone() else {
        return;
    };
    let stop = Arc::new(AtomicBool::new(false));
    app.reinstall.stop = stop.clone();
    app.reinstall.stage = Some(Stage::Getting(found.clone(), 0));
    cx.notify();
    let arrived = Arc::new(AtomicU64::new(0));
    let (count, ended, file) = (arrived.clone(), stop.clone(), found.file.clone());
    let mut getting = cx.background_executor().spawn(async move {
        let folder = folder();
        std::fs::create_dir_all(&folder).map_err(|error| GetError::Download(error.to_string()))?;
        let told = |bytes| count.store(bytes, Order::Relaxed);
        files::get(&file, &folder, told, &ended)
    });
    cx.spawn(async move |this, cx| {
        let done = loop {
            let tick = cx.background_executor().timer(Duration::from_millis(250));
            match select(getting, tick).await {
                Either::Left((done, _)) => break done,
                Either::Right((_, rest)) => {
                    getting = rest;
                    let bytes = arrived.load(Order::Relaxed);
                    let _ = this.update(cx, |this, cx| {
                        if let Some(Stage::Getting(_, shown)) = &mut this.reinstall.stage {
                            *shown = bytes;
                            cx.notify();
                        }
                    });
                }
            }
        };
        let _ = this.update(cx, |this, cx| {
            // Cancelled while the last bytes were checked: nothing opens.
            if stop.load(Order::Relaxed) {
                return;
            }
            match done {
                Ok(()) => leave(this, found, cx),
                Err(GetError::Stopped) => {}
                Err(GetError::Damaged) => fail(this, Problem::Damaged, "SHA-256", cx),
                Err(GetError::Download(error)) => fail(this, Problem::Download, &error, cx),
            }
            cx.notify();
        });
    })
    .detach();
}

fn fail(app: &mut AflaApp, why: Problem, error: &str, cx: &mut Context<AflaApp>) {
    log(error, cx);
    app.reinstall.stage = Some(Stage::Failed(why));
}

/// The installer is here and right: it opens and this app closes. With an
/// older version, which may not know every setting, a backup is made first.
fn leave(app: &mut AflaApp, found: Found, cx: &mut Context<AflaApp>) {
    let older = found.order == Ordering::Less;
    app.reinstall.stage = Some(Stage::Leaving(found));
    // Development builds: everything but the installer.
    if dev_env("AFLA_DEV_REINSTALL").is_some() {
        return;
    }
    if older {
        crate::settings_store::auto_backup(cx);
    }
    if let Err(error) = install::start(&folder().join(install::NEW_EXE_NAME)) {
        return fail(app, Problem::NotStarted, &error, cx);
    }
    // The icon near the clock runs the same program: it ends too.
    cx.background_executor()
        .spawn(async { crate::resident_link::exit_everything() })
        .detach();
    app.close_for_update(cx);
}

/// The window, over any page.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static crate::i18n::Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let stage = app.reinstall.stage.as_ref()?;
    let p = ui.p;
    let at = tr.at();
    let found = match stage {
        Stage::Found(found) | Stage::Getting(found, _) | Stage::Leaving(found) => Some(found),
        Stage::Asking | Stage::Failed(_) => None,
    };
    let line = |name: &str, value: String| {
        h_flex()
            .gap_4()
            .py_2()
            .text_sm()
            .border_t_1()
            .border_color(p.border)
            .child(
                div()
                    .w(size_px(170.))
                    .flex_shrink_0()
                    .text_color(p.dim)
                    .child(name.to_string()),
            )
            .child(div().flex_1().min_w_0().child(value))
    };
    let versions = found.map(|found| {
        let own = [words::DIFFERENT, words::IDENTICAL][usize::from(found.identical)][at];
        v_flex()
            .child(line(
                words::IN_USE[at],
                format!("{} · {own}", current_version()),
            ))
            .child(line(words::TO_INSTALL[at], found.version.clone()))
    });
    let older = found.is_some_and(|found| found.order == Ordering::Less);
    let busy = found.is_some() && crate::settings_sections::working(app, cx);
    let (status, color) = match stage {
        Stage::Asking => (words::ASKING[at].to_string(), p.muted),
        Stage::Found(_) => (words::HOW[at].to_string(), p.muted),
        Stage::Getting(found, done) => {
            let text = words::GETTING[at]
                .replace("{done}", &afla_core::format::bytes(*done))
                .replace("{size}", &afla_core::format::bytes(found.file.size));
            (text, p.muted)
        }
        Stage::Leaving(_) => (words::LEAVING[at].to_string(), p.muted),
        Stage::Failed(why) => (
            words::PROBLEMS[*why as usize][at].to_string(),
            p.danger_text,
        ),
    };
    let progress = match stage {
        Stage::Getting(found, done) => Some(percent(*done, found.file.size)),
        _ => None,
    };
    let close = |label: &'static str, cx: &mut Context<AflaApp>| {
        button(
            "reinstall-close",
            label,
            None,
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.reinstall.close();
                cx.notify();
            }),
            ui,
            cx,
        )
    };
    let buttons = match stage {
        Stage::Leaving(_) => Vec::new(),
        Stage::Asking => vec![close(tr.cancel, cx)],
        Stage::Getting(..) => vec![close(crate::i18n::updates::STOP[at], cx)],
        Stage::Found(_) => vec![
            close(tr.cancel, cx),
            button(
                "reinstall-go",
                words::GO[at],
                Some(IconName::Download),
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| go(this, cx)),
                ui,
                cx,
            ),
        ],
        Stage::Failed(_) => vec![
            close(crate::i18n::updates::CLOSE[at], cx),
            button(
                "reinstall-retry",
                crate::i18n::updates::RETRY[at],
                Some(IconName::RefreshCw),
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| open(this, cx)),
                ui,
                cx,
            ),
        ],
    };
    let panel = card(&p)
        .id("reinstall-dialog")
        .role(Role::Dialog)
        .w(size_px(520.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Download, p.accent, 40., &p))
                .child(section_title(words::GO[at])),
        )
        .children(versions)
        .when(older, |panel| panel.child(attention(words::OLDER[at], &p)))
        .when(busy, |panel| panel.child(attention(words::BUSY[at], &p)))
        .when_some(progress, |panel, percent| {
            panel.child(usage_bar(percent as f32, p.accent, 6., &p))
        })
        .child(
            div()
                .id("reinstall-status")
                .role(Role::Status)
                .text_sm()
                .text_color(color)
                .child(status),
        )
        .child(h_flex().flex_wrap().gap_2().justify_end().children(buttons));
    // A click outside doesn't end a download by mistake.
    let quiet = matches!(stage, Stage::Getting(..) | Stage::Leaving(_));
    Some(crate::app::modal(
        "reinstall-backdrop",
        panel,
        cx.listener(move |this, _: &ClickEvent, _, cx| {
            if !quiet {
                this.reinstall.close();
                cx.notify();
            }
        }),
    ))
}

/// The row under the updates in Settings.
pub fn row(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    h_flex()
        .flex_wrap()
        .gap_4()
        .justify_between()
        .items_center()
        .pt_4()
        .border_t_1()
        .border_color(p.border)
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(260.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(words::ROW[at]),
                )
                .child(body_text(words::ROW_TEXT[at], &p).text_xs()),
        )
        .child(button(
            "reinstall-open",
            words::GO[at],
            Some(IconName::Download),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, cx| open(this, cx)),
            ui,
            cx,
        ))
}

#[cfg(test)]
mod tests {
    use super::{Found, LatestRelease, Ordering, Problem, UpdateFile, folder, install, words};

    fn release(tag: &str, file: bool) -> LatestRelease {
        LatestRelease {
            tag: tag.into(),
            notes: String::new(),
            page: None,
            file: file.then(|| UpdateFile {
                url: String::new(),
                size: 1,
                sha256: "ab".into(),
            }),
        }
    }

    /// An update refuses the same version and an older one; here both are
    /// what the user asks for.
    #[test]
    fn the_same_version_and_an_older_one_are_offered() {
        let found = |tag, current, sha| Found::of(release(tag, true), current, sha).unwrap();
        let same = found("v0.5.0", "0.5.0", Some("cd"));
        assert_eq!((same.order, same.identical), (Ordering::Equal, false));
        assert_eq!(same.version, "0.5.0");
        assert!(found("v0.5.0", "0.5.0", Some("ab")).identical);
        assert_eq!(found("v0.5.0", "0.6.0", None).order, Ordering::Less);
        assert_eq!(found("v0.10.0", "0.9.0", None).order, Ordering::Greater);
    }

    #[test]
    fn a_version_without_a_file_to_check_is_not_installed() {
        assert!(Found::of(release("v0.5.0", false), "0.5.0", None).is_none());
    }

    #[test]
    fn the_installer_is_never_downloaded_over_the_app() {
        let folder = folder();
        let own = std::env::current_exe().unwrap();
        assert!(!own.starts_with(&folder));
        assert_ne!(install::installed_folder(), Some(folder.clone()));
        if let Some(data) = crate::settings_store::data_dir() {
            assert!(!folder.starts_with(data));
        }
    }

    #[test]
    fn each_problem_says_that_nothing_changed() {
        for why in [
            Problem::NoAnswer,
            Problem::NoFile,
            Problem::Download,
            Problem::Damaged,
            Problem::NotStarted,
        ] {
            let [it, en] = words::PROBLEMS[why as usize];
            assert!(it.contains("non è cambiata"), "{it}");
            assert!(en.contains("has not changed"), "{en}");
        }
    }
}
