//! The window's link to its resident (TRD §3, block 3 of the 0.2 plan).
//!
//! A thread of its own starts the resident in the chosen mode (as administrator
//! in Pro: Windows asks), holds the pipe, and starts a new resident when the
//! mode changes, without closing the window. Every 5 seconds it checks that
//! the resident still answers; a lost one is started again in Base, while in
//! Pro the user is asked, since starting it means a new request from Windows.
//! The resident exits by itself when the window's connection closes.
//! When Pro can't start, a notice over the app says why (PRD §6.1).

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use afla_core::log::LogTag;
use afla_core::settings::UiMode;
use afla_system::resident::{self, Client, StartError, serde_json};
use futures::StreamExt;
use futures::channel::mpsc as async_mpsc;
use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::settings_store::{self, AdminSwitch, AppSettings, settings};
use crate::widgets::*;

/// How often the thread checks that the resident still answers.
const PING_EVERY: Duration = Duration::from_secs(5);

/// Why Pro can't run (PRD §6.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// The account is not an administrator of this PC.
    StandardAccount,
    /// The user answered "No" to Windows.
    Cancelled,
    /// Windows gave the rights to another account (TRD §4.2).
    OtherAccount,
    /// The resident with the administrator didn't start or went away.
    Lost(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Starting,
    Ready,
    /// Pro was chosen but can't run: the notice is shown.
    ProBlocked(Blocked),
    /// Base: the resident didn't start (nothing depends on it yet).
    Failed(String),
}

enum Command {
    Use(UiMode),
    Tweak(TweakRequest),
    Cleanup(CleanupRequest),
}

/// What to do with a tweak that needs the administrator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TweakAction {
    State,
    Apply(Protection),
    Restore,
}

/// What to do when System Protection is off (PRD §6.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    /// Stop and ask the user.
    Ask,
    /// "Turn it on and continue".
    Enable,
    /// "Continue without".
    Skip,
}

/// Why the resident did not change a tweak.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TweakError {
    /// No resident with the administrator (Base, or Pro blocked).
    NoResident,
    /// System Protection is off: ask the user before going on.
    ProtectionOff,
    Failed(String),
}

struct TweakRequest {
    key: &'static str,
    action: TweakAction,
    /// `true`: the tweak is now applied.
    reply: futures::channel::oneshot::Sender<Result<bool, TweakError>>,
}

/// A tweak can wait for a restore point first.
const TWEAK_WITHIN: Duration = Duration::from_secs(180);

/// Asks the resident to read, apply or undo an administrator tweak.
pub fn tweak(
    cx: &App,
    id: afla_core::tweaks::TweakId,
    action: TweakAction,
) -> futures::channel::oneshot::Receiver<Result<bool, TweakError>> {
    let (reply, answer) = futures::channel::oneshot::channel();
    let request = TweakRequest {
        key: id.key(),
        action,
        reply,
    };
    let sent = match cx.try_global::<ResidentLink>() {
        Some(link) => link.commands.send(Command::Tweak(request)),
        None => Err(mpsc::SendError(Command::Tweak(request))),
    };
    if let Err(mpsc::SendError(Command::Tweak(request))) = sent {
        let _ = request.reply.send(Err(TweakError::NoResident));
    }
    answer
}

/// Runs one tweak request on the link's thread. `false`: the pipe broke.
fn run_tweak(client: Option<&mut Client>, request: TweakRequest) -> bool {
    let Some(client) = client else {
        let _ = request.reply.send(Err(TweakError::NoResident));
        return true;
    };
    let (kind, fields) = match request.action {
        TweakAction::State => (
            "tweak_state",
            serde_json::json!({ "tweak_id": request.key }),
        ),
        TweakAction::Apply(protection) => (
            "apply_tweak",
            serde_json::json!({
                "tweak_id": request.key,
                "without_restore_point": protection == Protection::Skip,
                "enable_protection": protection == Protection::Enable,
            }),
        ),
        TweakAction::Restore => (
            "restore_tweak",
            serde_json::json!({ "tweak_id": request.key }),
        ),
    };
    match client.request_within(kind, fields, TWEAK_WITHIN) {
        Ok(answer) => {
            let result = if answer["ok"].as_bool() == Some(true) {
                Ok(answer["applied"].as_bool().unwrap_or(false))
            } else {
                match answer["err"].as_str().unwrap_or("no answer") {
                    "protection_off" => Err(TweakError::ProtectionOff),
                    other => Err(TweakError::Failed(other.to_string())),
                }
            };
            let _ = request.reply.send(result);
            true
        }
        Err(error) => {
            let _ = request
                .reply
                .send(Err(TweakError::Failed(error.to_string())));
            false
        }
    }
}

/// A request that can take minutes: a cleanup or removing devices.
struct CleanupRequest {
    kind: &'static str,
    fields: serde_json::Value,
    reply: futures::channel::oneshot::Sender<Result<serde_json::Value, TweakError>>,
}

/// Stopping Windows Update and emptying its downloads can take minutes.
const CLEANUP_WITHIN: Duration = Duration::from_secs(600);

/// Asks the resident to measure (`run` false) or clean the items that need
/// the administrator. The answer is the resident's: `sweeps` or `report`.
pub fn cleanup(
    cx: &App,
    run: bool,
    items: &[afla_core::cleanup::CleanupItem],
) -> futures::channel::oneshot::Receiver<Result<serde_json::Value, TweakError>> {
    let keys: Vec<&str> = items.iter().map(|item| item.key()).collect();
    let kind = if run { "cleanup_run" } else { "cleanup_scan" };
    send_long(cx, kind, serde_json::json!({ "items": keys }))
}

/// Asks the resident to remove the phantom devices among `ids`. The answer is
/// the resident's: `removed` and `failed`.
pub fn remove_devices(
    cx: &App,
    ids: Vec<String>,
) -> futures::channel::oneshot::Receiver<Result<serde_json::Value, TweakError>> {
    send_long(cx, "devices_remove", serde_json::json!({ "ids": ids }))
}

fn send_long(
    cx: &App,
    kind: &'static str,
    fields: serde_json::Value,
) -> futures::channel::oneshot::Receiver<Result<serde_json::Value, TweakError>> {
    let (reply, answer) = futures::channel::oneshot::channel();
    let request = CleanupRequest {
        kind,
        fields,
        reply,
    };
    let sent = match cx.try_global::<ResidentLink>() {
        Some(link) => link.commands.send(Command::Cleanup(request)),
        None => Err(mpsc::SendError(Command::Cleanup(request))),
    };
    if let Err(mpsc::SendError(Command::Cleanup(request))) = sent {
        let _ = request.reply.send(Err(TweakError::NoResident));
    }
    answer
}

/// Runs one cleanup request on the link's thread. `false`: the pipe broke.
fn run_cleanup(client: Option<&mut Client>, request: CleanupRequest) -> bool {
    let Some(client) = client else {
        let _ = request.reply.send(Err(TweakError::NoResident));
        return true;
    };
    match client.request_within(request.kind, request.fields, CLEANUP_WITHIN) {
        Ok(answer) => {
            let result = if answer["ok"].as_bool() == Some(true) {
                Ok(answer)
            } else {
                let error = answer["err"].as_str().unwrap_or("no answer");
                Err(TweakError::Failed(error.to_string()))
            };
            let _ = request.reply.send(result);
            true
        }
        Err(error) => {
            let _ = request
                .reply
                .send(Err(TweakError::Failed(error.to_string())));
            false
        }
    }
}

pub struct ResidentLink {
    pub status: Status,
    /// The mode the thread was last asked for.
    mode: UiMode,
    commands: mpsc::Sender<Command>,
}
impl Global for ResidentLink {}

/// Starts the link in the saved mode and follows every later change of mode.
pub fn init(cx: &mut App) {
    let (commands, inbox) = mpsc::channel();
    let (report, mut reports) = async_mpsc::unbounded();
    let started = std::thread::Builder::new()
        .name("resident-link".into())
        .spawn(move || run(&inbox, &report));
    if started.is_err() {
        return;
    }
    let mode = settings(cx).mode;
    let _ = commands.send(Command::Use(mode));
    cx.set_global(ResidentLink {
        status: Status::Starting,
        mode,
        commands,
    });
    cx.observe_global::<AppSettings>(|cx| {
        let mode = settings(cx).mode;
        if mode != cx.global::<ResidentLink>().mode {
            ask(cx, mode);
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        while let Some((mode, status)) = reports.next().await {
            let _ = cx.update(|cx| show(cx, mode, status));
        }
    })
    .detach();
}

fn ask(cx: &mut App, mode: UiMode) {
    let link = cx.global_mut::<ResidentLink>();
    link.mode = mode;
    link.status = Status::Starting;
    let _ = link.commands.send(Command::Use(mode));
    cx.refresh_windows();
}

/// Shows what the thread found for `mode`; a status for a mode the user has
/// already left (a slow answer to Windows' request) is dropped.
fn show(cx: &mut App, mode: UiMode, status: Status) {
    if mode != cx.global::<ResidentLink>().mode {
        return;
    }
    let detail = match &status {
        Status::ProBlocked(Blocked::Lost(detail)) | Status::Failed(detail) => Some(detail.clone()),
        _ => None,
    };
    if let Some(detail) = detail {
        crate::logs::error(cx, LogTag::App, format!("Resident: {detail}"));
    }
    cx.global_mut::<ResidentLink>().status = status;
    cx.refresh_windows();
}

/// The link's thread: owns the pipe, so no request ever waits on the UI thread.
fn run(inbox: &mpsc::Receiver<Command>, report: &async_mpsc::UnboundedSender<(UiMode, Status)>) {
    let sid = match resident::current_sid() {
        Ok(sid) => sid,
        Err(error) => {
            let lost = Status::ProBlocked(Blocked::Lost(error.clone()));
            let _ = report.unbounded_send((UiMode::Base, Status::Failed(error)));
            let _ = report.unbounded_send((UiMode::Pro, lost));
            return;
        }
    };
    let mut client: Option<Client> = None;
    let mut mode = UiMode::Base;
    loop {
        match inbox.recv_timeout(PING_EVERY) {
            Ok(Command::Use(wanted)) => {
                // Only the latest choice counts when several arrived together;
                // tweaks asked meanwhile were meant for the mode being left.
                mode = wanted;
                for command in inbox.try_iter() {
                    match command {
                        Command::Use(latest) => mode = latest,
                        Command::Tweak(request) => {
                            let _ = request.reply.send(Err(TweakError::NoResident));
                        }
                        Command::Cleanup(request) => {
                            let _ = request.reply.send(Err(TweakError::NoResident));
                        }
                    }
                }
            }
            Ok(Command::Tweak(request)) => {
                // Only a resident with the administrator changes the system.
                let admin = client.as_mut().filter(|_| mode == UiMode::Pro);
                if run_tweak(admin, request) {
                    continue;
                }
                // A broken pipe mid-request: a late answer would be read as the
                // next one's, so the resident is treated as lost.
                client = None;
                if mode == UiMode::Pro {
                    let lost = Blocked::Lost("the resident stopped answering".into());
                    let _ = report.unbounded_send((mode, Status::ProBlocked(lost)));
                    continue;
                }
            }
            Ok(Command::Cleanup(request)) => {
                let admin = client.as_mut().filter(|_| mode == UiMode::Pro);
                if run_cleanup(admin, request) {
                    continue;
                }
                client = None;
                if mode == UiMode::Pro {
                    let lost = Blocked::Lost("the resident stopped answering".into());
                    let _ = report.unbounded_send((mode, Status::ProBlocked(lost)));
                    continue;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let Some(alive) = client.as_mut() else {
                    continue;
                };
                if alive.request("ping").is_ok() {
                    continue;
                }
                client = None;
                if mode == UiMode::Pro {
                    let lost = Blocked::Lost("the resident stopped answering".into());
                    let _ = report.unbounded_send((mode, Status::ProBlocked(lost)));
                    continue;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if let Some(mut old) = client.take() {
            let _ = old.request("quit");
        }
        let _ = report.unbounded_send((mode, Status::Starting));
        let status = connect(&sid, mode, &mut client);
        let _ = report.unbounded_send((mode, status));
    }
    if let Some(mut last) = client {
        let _ = last.request("quit");
    }
}

/// Starts a resident for `mode` and keeps its pipe in `client`.
fn connect(sid: &str, mode: UiMode, client: &mut Option<Client>) -> Status {
    let pro = mode == UiMode::Pro;
    if pro && !resident::is_admin_account() {
        return Status::ProBlocked(Blocked::StandardAccount);
    }
    let failed = |detail: String| {
        if pro {
            Status::ProBlocked(Blocked::Lost(detail))
        } else {
            Status::Failed(detail)
        }
    };
    match resident::start(sid, pro) {
        Ok(started) if started.admin == pro => {
            *client = Some(started.client);
            Status::Ready
        }
        Ok(mut started) => {
            let _ = started.client.request("quit");
            failed(format!("resident started with admin = {}", started.admin))
        }
        Err(StartError::Cancelled) => Status::ProBlocked(Blocked::Cancelled),
        Err(StartError::WrongUser) => Status::ProBlocked(Blocked::OtherAccount),
        Err(StartError::Failed(detail)) => failed(detail),
    }
}

/// Whether a notice is over the app (the app's keys wait for a choice).
pub fn notice_open(cx: &App) -> bool {
    blocked(cx).is_some() || protection_asked(cx).is_some()
}

/// The tweaks stopped because System Protection is off, oldest first: the
/// notice asks about one at a time (a backup restore can stop several).
#[derive(Default)]
struct ProtectionAsk(Vec<AdminSwitch>);
impl Global for ProtectionAsk {}

/// Queues a tweak for the System Protection notice.
pub fn ask_protection(cx: &mut App, switch: AdminSwitch) {
    if cx.try_global::<ProtectionAsk>().is_none() {
        cx.set_global(ProtectionAsk::default());
    }
    cx.global_mut::<ProtectionAsk>().0.push(switch);
}

fn protection_asked(cx: &App) -> Option<AdminSwitch> {
    cx.try_global::<ProtectionAsk>()?.0.first().copied()
}

/// System Protection is off: "Turn it on and continue", "Continue without" or
/// "Cancel" (PRD §6.6). Esc and a click outside do nothing, like the other
/// notices; the safe choice sits on the right.
pub fn protection_dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    if app.legal_pending || blocked(cx).is_some() {
        return None;
    }
    let switch = protection_asked(cx)?;
    let p = ui.p;
    let title = crate::optimize_page::tweak_text(switch.id, settings(cx).language).0;
    let choose = move |protection: Option<Protection>| {
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            cx.global_mut::<ProtectionAsk>().0.remove(0);
            if let Some(protection) = protection {
                settings_store::switch_admin(cx, switch, protection);
            }
            cx.refresh_windows();
        }
    };
    let panel = card(&p)
        .id("protection-notice")
        .w(size_px(480.))
        .max_w(relative(0.92))
        .max_h(relative(0.86))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(
                    IconName::ShieldAlert,
                    p.risk[afla_core::tweaks::Risk::High.index()],
                    40.,
                    &p,
                ))
                .child(section_title(tr.protection_title)),
        )
        .child(
            div()
                .id("protection-notice-text")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    body_text(format!("{} {}", tr.protection_text, title), &p).text_color(p.text),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .justify_end()
                .flex_shrink_0()
                .child(button(
                    "protection-cancel",
                    tr.protection_cancel,
                    None,
                    ButtonKind::Secondary,
                    choose(None),
                    ui,
                    cx,
                ))
                .child(button(
                    "protection-skip",
                    tr.protection_skip,
                    None,
                    ButtonKind::Secondary,
                    choose(Some(Protection::Skip)),
                    ui,
                    cx,
                ))
                .child(button(
                    "protection-enable",
                    tr.protection_enable,
                    Some(IconName::ShieldCheck),
                    ButtonKind::Primary,
                    choose(Some(Protection::Enable)),
                    ui,
                    cx,
                )),
        );
    // One id per question: when a second one waits in line it fades in as
    // a new notice, instead of its text taking the place of the first.
    Some(
        div()
            .id(ElementId::Name(
                format!("protection-{}", switch.id.key()).into(),
            ))
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(crate::app::modal(
                "protection-backdrop",
                panel,
                |_, _, _| {},
            ))
            .into_any_element(),
    )
}

fn blocked(cx: &App) -> Option<Blocked> {
    match &cx.try_global::<ResidentLink>()?.status {
        Status::ProBlocked(why) if settings(cx).mode == UiMode::Pro => Some(why.clone()),
        _ => None,
    }
}

/// The notice when Pro can't run. Like the legal notice it needs a choice: a
/// click outside or Esc does nothing. The choice most people want sits on the
/// right: Try again after a "No" or a lost resident, Use Base otherwise.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    if app.legal_pending {
        return None;
    }
    let why = blocked(cx)?;
    let p = ui.p;
    let text = match &why {
        Blocked::StandardAccount => tr.pro_admin_standard.to_string(),
        Blocked::Cancelled => tr.pro_admin_cancelled.to_string(),
        Blocked::OtherAccount => tr.pro_admin_other_account.to_string(),
        // Pro mode: the technical message too.
        Blocked::Lost(detail) => format!("{} ({detail})", tr.pro_admin_lost),
    };
    let can_retry = matches!(why, Blocked::Cancelled | Blocked::Lost(_));
    let account = matches!(why, Blocked::StandardAccount | Blocked::OtherAccount);
    let use_base = button(
        "pro-admin-base",
        tr.pro_admin_use_base,
        None,
        if can_retry {
            ButtonKind::Secondary
        } else {
            ButtonKind::Primary
        },
        |_: &ClickEvent, _, cx: &mut App| {
            settings_store::update(cx, |s| s.mode = UiMode::Base);
        },
        ui,
        cx,
    );
    let panel = card(&p)
        .id("pro-admin-notice")
        .w(size_px(480.))
        .max_w(relative(0.92))
        .max_h(relative(0.86))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Lock, p.red, 40., &p))
                .child(section_title(tr.pro_admin_title)),
        )
        .child(
            div()
                .id("pro-admin-notice-text")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body_text(text, &p).text_color(p.text)),
        )
        // Same link style as the installer's license link.
        .when(account && crate::links::ACCOUNT_TYPE.is_some(), |panel| {
            panel.child(
                div()
                    .id("pro-admin-guide")
                    .cursor_pointer()
                    .underline()
                    .text_xs()
                    .text_color(p.text)
                    .on_click(|_, _, cx| {
                        if let Some(url) = crate::links::ACCOUNT_TYPE {
                            cx.open_url(url);
                        }
                    })
                    .child(tr.pro_admin_guide),
            )
        })
        .child(
            h_flex()
                .gap_2()
                .justify_end()
                .flex_shrink_0()
                .child(button(
                    "pro-admin-quit",
                    tr.legal_quit,
                    None,
                    ButtonKind::Secondary,
                    |_: &ClickEvent, _, cx: &mut App| cx.quit(),
                    ui,
                    cx,
                ))
                .child(use_base)
                .when(can_retry, |row| {
                    row.child(button(
                        "pro-admin-retry",
                        tr.pro_admin_retry,
                        Some(IconName::RotateCcw),
                        ButtonKind::Primary,
                        |_: &ClickEvent, _, cx: &mut App| ask(cx, UiMode::Pro),
                        ui,
                        cx,
                    ))
                }),
        );
    Some(crate::app::modal("pro-admin-backdrop", panel, |_, _, _| {}))
}

/// A resident is connected for the current mode.
pub fn ready(cx: &App) -> bool {
    cx.try_global::<ResidentLink>()
        .is_some_and(|link| link.status == Status::Ready)
}
