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
    /// The restore point's name after "AFLA TWEAKS - ", in the app's language.
    point: String,
    /// `true`: the tweak is now applied.
    reply: futures::channel::oneshot::Sender<Result<bool, TweakError>>,
}

/// Asks the resident to read, apply or undo an administrator tweak.
pub fn tweak(
    cx: &App,
    id: afla_core::tweaks::TweakId,
    action: TweakAction,
) -> futures::channel::oneshot::Receiver<Result<bool, TweakError>> {
    let (reply, answer) = futures::channel::oneshot::channel();
    let tr = crate::i18n::tr(cx);
    let language = crate::settings_store::settings(cx).language;
    let request = TweakRequest {
        key: id.key(),
        action,
        point: format!(
            "{} {}",
            tr.restore_point_before,
            crate::optimize_page::tweak_text(id, language).0
        ),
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

/// The resident's request for a tweak.
fn tweak_request(request: &TweakRequest) -> (&'static str, serde_json::Value) {
    match request.action {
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
                "restore_point": request.point,
            }),
        ),
        TweakAction::Restore => (
            "restore_tweak",
            serde_json::json!({ "tweak_id": request.key }),
        ),
    }
}

/// The resident's answer to a tweak, as the page wants it.
fn tweak_result(answer: &serde_json::Value) -> Result<bool, TweakError> {
    if answer["ok"].as_bool() == Some(true) {
        Ok(answer["applied"].as_bool().unwrap_or(false))
    } else {
        match answer["err"].as_str().unwrap_or("no answer") {
            "protection_off" => Err(TweakError::ProtectionOff),
            other => Err(TweakError::Failed(other.to_string())),
        }
    }
}

/// A request that can take minutes: a cleanup or removing devices.
struct CleanupRequest {
    kind: &'static str,
    fields: serde_json::Value,
    reply: futures::channel::oneshot::Sender<Result<serde_json::Value, TweakError>>,
    /// The item the resident is on, from its beats.
    progress: async_mpsc::UnboundedSender<String>,
}

/// The answer to a long request, and the items the resident works on as it
/// goes (the stream ends with the request).
pub struct Long {
    pub answer: futures::channel::oneshot::Receiver<Result<serde_json::Value, TweakError>>,
    pub progress: async_mpsc::UnboundedReceiver<String>,
}

/// Asks the resident to measure (`run` false) or clean the items that need
/// the administrator. The answer is the resident's: `sweeps` or `report`.
pub fn cleanup(cx: &App, run: bool, items: &[afla_core::cleanup::CleanupItem]) -> Long {
    let keys: Vec<&str> = items.iter().map(|item| item.key()).collect();
    let kind = if run { "cleanup_run" } else { "cleanup_scan" };
    send_long(cx, kind, serde_json::json!({ "items": keys }))
}

/// Asks the resident to remove the phantom devices among `ids` (at most
/// `devices::AT_ONCE`). The answer is the resident's: `removed`, `failed`
/// and `restore_point`.
pub fn remove_devices(cx: &App, ids: Vec<String>) -> Long {
    let point = crate::i18n::tr(cx).restore_point_devices;
    send_long(
        cx,
        "devices_remove",
        serde_json::json!({ "ids": ids, "restore_point": point }),
    )
}

fn send_long(cx: &App, kind: &'static str, fields: serde_json::Value) -> Long {
    let (reply, answer) = futures::channel::oneshot::channel();
    let (progress, items) = async_mpsc::unbounded();
    let request = CleanupRequest {
        kind,
        fields,
        reply,
        progress,
    };
    let sent = match cx.try_global::<ResidentLink>() {
        Some(link) => link.commands.send(Command::Cleanup(request)),
        None => Err(mpsc::SendError(Command::Cleanup(request))),
    };
    if let Err(mpsc::SendError(Command::Cleanup(request))) = sent {
        let _ = request.reply.send(Err(TweakError::NoResident));
    }
    Long {
        answer,
        progress: items,
    }
}

/// Sends a tweak or a long request to the resident and waits while it shows
/// it works. `Err`: the resident is stuck or gone, and the command is given
/// back unanswered, so a new resident can do it.
fn send(client: &mut Client, command: Command) -> Result<(), (Command, String)> {
    match command {
        Command::Tweak(request) => {
            let (kind, mut fields) = tweak_request(&request);
            fields["from"] = session().into();
            match client.request_watching(kind, fields, |_| {}) {
                Ok(answer) => {
                    let _ = request.reply.send(tweak_result(&answer));
                    Ok(())
                }
                Err(error) => Err((Command::Tweak(request), error.to_string())),
            }
        }
        Command::Cleanup(request) => {
            let progress = request.progress.clone();
            let mut fields = request.fields.clone();
            fields["from"] = session().into();
            let answer = client.request_watching(request.kind, fields, |beat| {
                if let Some(item) = beat["item"].as_str() {
                    let _ = progress.unbounded_send(item.to_string());
                }
            });
            match answer {
                Ok(answer) => {
                    let result = if answer["ok"].as_bool() == Some(true) {
                        Ok(answer)
                    } else {
                        let error = answer["err"].as_str().unwrap_or("no answer");
                        Err(TweakError::Failed(error.to_string()))
                    };
                    let _ = request.reply.send(result);
                    Ok(())
                }
                Err(error) => Err((Command::Cleanup(request), error.to_string())),
            }
        }
        Command::Use(_) => Ok(()),
    }
}

/// This window's code, sent with every request that changes the system: the
/// resident writes it in its log, and a line with another code is a change
/// this window did not ask for.
fn session() -> &'static str {
    static SESSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SESSION.get_or_init(resident::new_token)
}

/// Lines added to the administrator's log since `seen` (bytes) that another
/// window, or another program, asked for. Moves `seen` to the end.
fn changes_elsewhere(seen: &mut u64) -> Vec<serde_json::Value> {
    use std::io::{Read, Seek, SeekFrom};
    let path = afla_system::recovery::admin_log_path();
    let Ok(mut file) = std::fs::File::open(&path) else {
        return Vec::new();
    };
    let length = file.metadata().map_or(0, |meta| meta.len());
    if length < *seen {
        // A new log: read it all.
        *seen = 0;
    }
    if length == *seen || file.seek(SeekFrom::Start(*seen)).is_err() {
        return Vec::new();
    }
    let mut added = String::new();
    if file.read_to_string(&mut added).is_err() {
        return Vec::new();
    }
    // Only whole lines: one still being written is read next time.
    let whole = added.rfind('\n').map_or(0, |end| end + 1);
    *seen += whole as u64;
    foreign_lines(&added[..whole], session())
}

/// The log lines not asked for by the window with code `own`.
fn foreign_lines(text: &str, own: &str) -> Vec<serde_json::Value> {
    text.lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|entry| entry["from"].as_str() != Some(own))
        .collect()
}

/// Answers a command no resident with the administrator can do.
/// Remembers a resident found stuck. One with the administrator still to be
/// ended is never forgotten for one without, which can do no harm.
fn note_stuck(stuck: &mut Option<(u32, bool)>, lost: Option<(u32, bool)>) {
    if !stuck.is_some_and(|(_, admin)| admin) {
        *stuck = lost;
    }
}

/// Nobody waits for its answer any more (the page that asked is gone).
fn abandoned(command: &Command) -> bool {
    match command {
        Command::Tweak(request) => request.reply.is_canceled(),
        Command::Cleanup(request) => request.reply.is_canceled(),
        Command::Use(_) => false,
    }
}

fn refuse(command: Command) {
    match command {
        Command::Tweak(request) => {
            let _ = request.reply.send(Err(TweakError::NoResident));
        }
        Command::Cleanup(request) => {
            let _ = request.reply.send(Err(TweakError::NoResident));
        }
        Command::Use(_) => {}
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
    let (alert, mut alerts) = async_mpsc::unbounded();
    let started = std::thread::Builder::new()
        .name("resident-link".into())
        .spawn(move || run(&inbox, &report, &alert));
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
    cx.spawn(async move |cx| {
        while let Some(entry) = alerts.next().await {
            let _ = cx.update(|cx| changed_elsewhere(cx, &entry));
        }
    })
    .detach();
}

/// A change with the administrator this window did not ask for: a
/// notification and a warning in the log, with what changed and the program
/// that asked.
fn changed_elsewhere(cx: &mut App, entry: &serde_json::Value) {
    let tr = crate::i18n::tr(cx);
    let language = settings(cx).language;
    let what = match entry["kind"].as_str().unwrap_or_default() {
        kind @ ("apply_tweak" | "restore_tweak") => {
            let key = entry["what"].as_str().unwrap_or_default();
            let name = afla_core::tweaks::TweakId::ALL
                .into_iter()
                .find(|id| id.key() == key)
                .map_or_else(
                    || key.to_string(),
                    |id| crate::optimize_page::tweak_text(id, language).0.to_string(),
                );
            let verb = if kind == "apply_tweak" {
                tr.notif_tweak_on
            } else {
                tr.notif_tweak_off
            };
            format!("{verb}: {name}")
        }
        "cleanup_run" => tr.admin_elsewhere_cleanup.to_string(),
        "devices_remove" => tr.admin_elsewhere_devices.to_string(),
        other => other.to_string(),
    };
    let program = entry["client"].as_str().unwrap_or_default().to_string();
    crate::logs::error(
        cx,
        LogTag::App,
        format!(
            "{}: {what} ({program}, pid {})",
            tr.admin_elsewhere,
            entry["client_pid"].as_u64().unwrap_or(0)
        ),
    );
    crate::notifications::report_admin_elsewhere(cx, what, program);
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
fn run(
    inbox: &mpsc::Receiver<Command>,
    report: &async_mpsc::UnboundedSender<(UiMode, Status)>,
    alerts: &async_mpsc::UnboundedSender<serde_json::Value>,
) {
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
    // The process behind `client`, and one found stuck: the next resident
    // ends it before taking over. Each with whether it has the administrator.
    let mut current: Option<(u32, bool)> = None;
    let mut stuck: Option<(u32, bool)> = None;
    // A request the stuck resident never answered: the next resident with
    // the administrator does it again (the parts already done cost nothing:
    // files already deleted, devices already gone, a tweak already applied).
    let mut pending: Option<Command> = None;
    let mut mode = UiMode::Base;
    // The administrator's log as it is now: only later changes are told.
    let mut seen = std::fs::metadata(afla_system::recovery::admin_log_path()).map_or(0, |m| m.len());
    loop {
        for entry in changes_elsewhere(&mut seen) {
            let _ = alerts.unbounded_send(entry);
        }
        let next = match pending.take() {
            Some(command) if abandoned(&command) => continue,
            Some(command) if client.is_some() || mode == UiMode::Base => Ok(command),
            held => {
                pending = held;
                inbox.recv_timeout(PING_EVERY)
            }
        };
        match next {
            Ok(Command::Use(wanted)) => {
                // Only the latest choice counts when several arrived together;
                // tweaks asked meanwhile were meant for the mode being left.
                mode = wanted;
                for command in inbox.try_iter() {
                    match command {
                        Command::Use(latest) => mode = latest,
                        other => refuse(other),
                    }
                }
            }
            Ok(command) => {
                // Only a resident with the administrator changes the system.
                let Some(admin) = client.as_mut().filter(|_| mode == UiMode::Pro) else {
                    refuse(command);
                    continue;
                };
                let Err((command, error)) = send(admin, command) else {
                    continue;
                };
                // Stuck or gone mid-request: a late answer would be read as
                // the next one's, so the resident is treated as lost.
                pending = Some(command);
                note_stuck(&mut stuck, current.take());
                client = None;
                if mode == UiMode::Pro {
                    let lost = Blocked::Lost(error);
                    let _ = report.unbounded_send((mode, Status::ProBlocked(lost)));
                    continue;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let Some(alive) = client.as_mut() else {
                    continue;
                };
                let error = match alive.request("ping") {
                    Ok(_) => continue,
                    Err(error) => error.to_string(),
                };
                note_stuck(&mut stuck, current.take());
                client = None;
                if mode == UiMode::Pro {
                    let lost = Blocked::Lost(error);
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
        let replace = stuck.map(|(pid, _)| pid);
        let status = connect(&sid, mode, &mut client, &mut current, replace);
        // Ended only by a resident with at least its rights: one with the
        // administrator stays known until a Pro resident ends it, so two
        // never work at once.
        if let (Some((_, admin)), Some((_, was_admin))) = (current, stuck)
            && (admin || !was_admin)
        {
            stuck = None;
        }
        let _ = report.unbounded_send((mode, status));
    }
    if let Some(command) = pending {
        refuse(command);
    }
    if let Some(mut last) = client {
        let _ = last.request("quit");
    }
}

/// Starts a resident for `mode` and keeps its pipe in `client`, its process
/// in `current`. `replace`: a stuck resident, which the new one ends first
/// (from Base it can't end one with the administrator).
fn connect(
    sid: &str,
    mode: UiMode,
    client: &mut Option<Client>,
    current: &mut Option<(u32, bool)>,
    replace: Option<u32>,
) -> Status {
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
    match resident::start(sid, pro, replace) {
        Ok(started) if started.admin == pro => {
            *client = Some(started.client);
            *current = Some((started.pid, started.admin));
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

#[cfg(test)]
mod elsewhere_tests {
    use super::foreign_lines;

    #[test]
    fn only_lines_of_other_windows_are_told() {
        let log = concat!(
            r#"{"kind":"apply_tweak","what":"long_paths","from":"mine"}"#,
            "\n",
            r#"{"kind":"restore_tweak","what":"long_paths","from":"other"}"#,
            "\n",
            r#"{"kind":"cleanup_run","what":[],"from":""}"#,
            "\n",
            "not json\n",
        );
        let told = foreign_lines(log, "mine");
        assert_eq!(told.len(), 2);
        assert_eq!(told[0]["from"], "other");
        assert_eq!(told[1]["from"], "");
    }
}
