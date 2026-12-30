//! The window's link to its resident (TRD §3, block 3 of the 0.2 plan).
//!
//! A thread of its own starts the resident in the chosen mode (as administrator
//! in Pro: Windows asks), holds the pipe, and starts a new resident when the
//! mode changes, without closing the window. Every 5 seconds it checks that
//! the resident still answers; a lost one is started again in Base, while in
//! Pro the user is asked, since starting it means a new request from Windows.
//! The resident outlives the window, with its icon by the clock: the window
//! never ends it, except with "Esci", and follows the clicks it pushes.
//! When Pro can't start, a notice over the app says why (PRD §6.1).

use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use afla_core::log::LogTag;
use afla_core::repairs::Repair;
use afla_core::services::StartKind;
use afla_core::settings::{Language, UiMode};
use afla_core::tray::Push;
use afla_system::resident::{self, Client, StartError, serde_json};
use futures::StreamExt;
use futures::channel::mpsc as async_mpsc;
use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::pages::Page;
use crate::settings_store::{self, AdminSwitch, AppSettings, settings};
use crate::tray_requests::{self, Ask};
use crate::widgets::*;

/// How often the thread checks that the resident still answers.
const PING_EVERY: Duration = Duration::from_secs(5);
/// How long "Esci" waits for the resident on the window's thread.
const EXIT_WITHIN: Duration = Duration::from_secs(1);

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
    /// The settings the icon follows changed.
    Icon(IconSettings),
    /// The events connection `generation` ended; `exit`: after the
    /// resident's exit, which ends the window too.
    EventsEnded {
        generation: u64,
        exit: bool,
    },
}

/// What the link's threads tell the window.
enum Report {
    /// What the thread found for a mode.
    Status(UiMode, Status),
    /// Whether the window holds a connection to a resident, of any mode.
    Connected(bool),
    /// A push from the resident: the menu, the window, the end.
    Push(Push),
}

/// What to do with a tweak that needs the administrator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TweakAction {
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
    /// A repair is running: the resident does one thing at a time, and this
    /// one can take most of an hour.
    Busy,
    Failed(String),
}

/// A repair is running (see `Occupied`).
static OCCUPIED: AtomicBool = AtomicBool::new(false);

/// Held by a repair's request until it is answered or lost: meanwhile every
/// other request is answered `Busy` at once instead of waiting behind it.
struct Occupied;

impl Occupied {
    fn take() -> Self {
        OCCUPIED.store(true, Ordering::SeqCst);
        Self
    }
}

impl Drop for Occupied {
    fn drop(&mut self) {
        OCCUPIED.store(false, Ordering::SeqCst);
    }
}

fn occupied() -> bool {
    OCCUPIED.load(Ordering::SeqCst)
}

/// The error as the user reads it.
pub fn error_text(cx: &App, error: TweakError) -> String {
    let tr = crate::i18n::tr(cx);
    match error {
        TweakError::NoResident => tr.opt_needs_admin.to_string(),
        TweakError::ProtectionOff => tr.protection_title.to_string(),
        TweakError::Busy => tr.resident_busy.to_string(),
        TweakError::Failed(text) => text,
    }
}

struct TweakRequest {
    key: &'static str,
    action: TweakAction,
    /// The restore point's name after "AFLA TWEAKS - ", in the app's language.
    point: String,
    /// `true`: the tweak is now applied.
    reply: futures::channel::oneshot::Sender<Result<bool, TweakError>>,
}

/// Asks the resident to apply or undo an administrator tweak.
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
    if occupied() {
        let _ = request.reply.send(Err(TweakError::Busy));
        return answer;
    }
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

/// A request that can take minutes: a cleanup, removing devices, a repair.
struct CleanupRequest {
    kind: &'static str,
    fields: serde_json::Value,
    reply: futures::channel::oneshot::Sender<Result<serde_json::Value, TweakError>>,
    /// The item the resident is on, from its beats.
    progress: async_mpsc::UnboundedSender<String>,
    /// A repair: it may take longer, and one that a lost resident never
    /// answered is not done again by itself.
    repair: Option<Occupied>,
}

/// The answer to a long request, and the items the resident works on as it
/// goes (the stream ends with the request).
pub struct Long {
    pub answer: futures::channel::oneshot::Receiver<Result<serde_json::Value, TweakError>>,
    pub progress: async_mpsc::UnboundedReceiver<String>,
}

/// Asks the resident to measure (`run` false) or clean the items that need
/// the administrator. The answer is the resident's: `sweeps` or `report`.
/// The folders the user keeps are left out of both.
pub fn cleanup(cx: &App, run: bool, items: &[afla_core::cleanup::CleanupItem]) -> Long {
    let rules = crate::cleanup_plan::rules(crate::schedule::file(cx), false);
    let keys: Vec<&str> = items.iter().map(|item| item.key()).collect();
    let kind = if run { "cleanup_run" } else { "cleanup_scan" };
    send_long(
        cx,
        kind,
        serde_json::json!({ "items": keys, "rules": rules }),
    )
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

/// Asks the resident to change how a service starts (`start`), or to put its
/// original back (`None`).
pub fn service_start(cx: &App, name: &str, title: &str, start: Option<StartKind>) -> Long {
    let point = format!("{} {title}", crate::i18n::tr(cx).restore_point_before);
    match start {
        Some(start) => send_long(
            cx,
            "service_set",
            serde_json::json!({ "name": name, "start": start.key(), "restore_point": point }),
        ),
        None => send_long(cx, "service_restore", serde_json::json!({ "name": name })),
    }
}

/// Asks the resident to start or stop a service now.
pub fn service_run(cx: &App, name: &str, run: bool) -> Long {
    let fields = serde_json::json!({ "name": name, "run": run });
    send_long(cx, "service_run", fields)
}

/// Asks the resident to turn on or off a program that starts for all the
/// users.
pub fn startup_set(cx: &App, entry: &afla_core::startup::StartupEntry, on: bool) -> Long {
    let fields = serde_json::json!({ "source": entry.source, "name": entry.name, "on": on });
    send_long(cx, "startup_set", fields)
}

/// Asks the resident for the priority of a process the window may not touch.
pub fn process_priority(
    cx: &App,
    process: &afla_core::ProcessInfo,
    priority: afla_core::processes::Priority,
) -> Long {
    let fields = serde_json::json!({
        "pid": process.pid,
        "path": process.exe_path,
        "priority": priority,
    });
    send_long(cx, "process_priority", fields)
}

/// What the resident can do with a scheduled task.
#[derive(Clone, Copy)]
pub enum TaskAction {
    /// Turns it on or off.
    Set(bool),
    /// As it was before the app changed it.
    Restore,
    /// Starts it or stops it.
    Run(bool),
}

pub fn task(cx: &App, path: &str, action: TaskAction) -> Long {
    let (kind, fields) = match action {
        TaskAction::Set(on) => ("task_set", serde_json::json!({ "path": path, "on": on })),
        TaskAction::Restore => ("task_restore", serde_json::json!({ "path": path })),
        TaskAction::Run(run) => ("task_run", serde_json::json!({ "path": path, "run": run })),
    };
    send_long(cx, kind, fields)
}

/// Asks the resident for the newest events of the security log.
pub fn security_events(
    cx: &App,
    levels: [bool; 5],
    period: afla_core::events::Period,
    ids: &str,
    count: usize,
) -> Long {
    let fields = serde_json::json!({
        "levels": levels,
        "period": period,
        "ids": ids,
        "count": count,
    });
    send_long(cx, "security_events", fields)
}

/// What only an open event of the security log shows.
pub fn security_event(cx: &App, record: u64, source: &str) -> Long {
    let fields = serde_json::json!({ "record": record, "source": source });
    send_long(cx, "security_event", fields)
}

/// What the resident can do with an event log.
#[derive(Clone, Copy)]
pub enum LogAction {
    /// Empties it, after a copy.
    Clear,
    /// Its settings as they were before the app.
    Restore,
    Set(bool),
    MaxBytes(u64),
}

pub fn event_log(cx: &App, log: &str, action: LogAction) -> Long {
    let (kind, fields) = match action {
        LogAction::Clear => ("log_clear", serde_json::json!({ "log": log })),
        LogAction::Restore => ("log_restore", serde_json::json!({ "log": log })),
        LogAction::Set(on) => ("log_set", serde_json::json!({ "log": log, "on": on })),
        LogAction::MaxBytes(max) => (
            "log_set",
            serde_json::json!({ "log": log, "max_bytes": max }),
        ),
    };
    send_long(cx, kind, fields)
}

/// Asks the resident for other DNS servers on the connection in use, or for
/// the ones from before (`None`).
pub fn dns(cx: &App, choice: Option<afla_core::network::DnsChoice>) -> Long {
    let point = format!("{} DNS", crate::i18n::tr(cx).restore_point_before);
    match choice {
        Some(choice) => send_long(
            cx,
            "dns_set",
            serde_json::json!({ "dns": choice.key(), "restore_point": point }),
        ),
        None => send_long(cx, "dns_restore", serde_json::json!({})),
    }
}

/// Asks the resident for a repair (`undo`: to put back what it replaced).
/// Until it ends the resident does nothing else (`TweakError::Busy`).
pub fn repair(cx: &App, repair: Repair, title: &str, undo: bool) -> Long {
    let point = format!("{} {title}", crate::i18n::tr(cx).restore_point_before);
    let fields = serde_json::json!({
        "repair": repair.key(),
        "undo": undo,
        "restore_point": point,
    });
    send_job(cx, "repair", fields, true)
}

/// Installs drivers of Windows Update.
pub fn install_drivers(cx: &App, updates: &[afla_core::drivers::UpdateRef], title: &str) -> Long {
    let point = format!("{} {title}", crate::i18n::tr(cx).restore_point_before);
    let fields = serde_json::json!({ "updates": updates, "restore_point": point });
    send_job(cx, "drivers_install", fields, true)
}

/// Downloads a driver from its maker and installs the parts picked.
pub fn install_maker(
    cx: &App,
    wish: &afla_core::driver_choices::Wish,
    picked: &afla_core::driver_choices::Picked,
) -> Long {
    let point = format!("{} driver", crate::i18n::tr(cx).restore_point_before);
    let fields = serde_json::json!({ "wish": wish, "picked": picked, "restore_point": point });
    send_job(cx, "maker_install", fields, true)
}

/// Puts the graphics driver's settings back as they were.
pub fn undo_driver_settings(cx: &App) -> Long {
    send_long(cx, "driver_settings_undo", serde_json::json!({}))
}

/// Removes a program Windows Installer put in for all the users.
pub fn uninstall(cx: &App, product: &afla_system::msi::Product) -> Long {
    let fields = serde_json::json!({ "code": product.code() });
    send_long(cx, "program_uninstall", fields)
}

/// Removes every account's shortcuts to a program that is gone.
pub fn remove_shortcuts(cx: &App, links: &[std::path::PathBuf]) -> Long {
    send_long(
        cx,
        "shortcuts_remove",
        serde_json::json!({ "links": links }),
    )
}

/// Turns on again a graphics card that is off (`Device::id`).
pub fn turn_card_on(cx: &App, card: &str) -> Long {
    send_long(cx, "card_turn_on", serde_json::json!({ "card": card }))
}

/// The keys and buttons that work in programs run as administrator too.
pub fn approve_keys(cx: &App, keys: &afla_core::remap::Remaps) -> Long {
    send_long(cx, "keys_approve", serde_json::json!({ "keys": keys }))
}

/// Deletes a maker's package that was downloaded and not installed.
pub fn remove_driver_package(cx: &App, vendor: afla_core::drivers::Vendor) -> Long {
    let fields = serde_json::json!({ "vendor": vendor });
    send_long(cx, "driver_package_remove", fields)
}

/// The temperatures of the processor's cores, now.
pub fn core_temps(cx: &App) -> Long {
    send_long(cx, "core_temps", serde_json::json!({}))
}

/// How worn the drives are, those that say it only to the administrator too.
pub fn disk_wear(cx: &App) -> Long {
    send_long(cx, "disk_wear", serde_json::json!({}))
}

/// How much every process moved on the network until now.
pub fn net_usage(cx: &App) -> Long {
    send_long(cx, "net_usage", serde_json::json!({}))
}

/// Gets PawnIO's modules, if they are not there yet.
pub fn core_temps_prepare(cx: &App) -> Long {
    send_long(cx, "core_temps_prepare", serde_json::json!({}))
}

/// The same, for the memory's chips.
pub fn ram_chip_prepare(cx: &App) -> Long {
    send_long(cx, "ram_chip_prepare", serde_json::json!({}))
}

/// Uninstalls PawnIO, and its modules with it.
pub fn pawnio_remove(cx: &App) -> Long {
    send_long(cx, "pawnio_remove", serde_json::json!({}))
}

/// The speeds the memory's chips declare.
pub fn ram_chip(cx: &App) -> Long {
    send_long(cx, "ram_chip", serde_json::json!({}))
}

/// Windows' restore points: the newest one ("last"), one made now ("make"),
/// or the day's, made only if there is none yet ("first").
pub fn restore_point(cx: &App, what: &'static str, name: &str) -> Long {
    let fields = serde_json::json!({ "what": what, "restore_point": name });
    send_long(cx, "restore_point", fields)
}

/// The copy of the installed drivers: "make", "put_back" or "remove".
pub fn driver_copy(cx: &App, what: &'static str) -> Long {
    let point = format!("{} driver", crate::i18n::tr(cx).restore_point_before);
    let fields = serde_json::json!({ "what": what, "restore_point": point });
    send_long(cx, "driver_copy", fields)
}

/// The clean installation of a graphics driver: gets this one ready.
pub fn prepare_clean_driver(cx: &App, wish: &afla_core::driver_choices::Wish) -> Long {
    let point = format!("{} driver", crate::i18n::tr(cx).restore_point_before);
    let fields = serde_json::json!({ "wish": wish, "restore_point": point });
    send_job(cx, "driver_clean_prepare", fields, true)
}

/// Restarts in safe mode, once it is ready.
pub fn restart_for_clean_driver(cx: &App) -> Long {
    send_job(cx, "driver_clean_restart", serde_json::json!({}), true)
}

fn send_long(cx: &App, kind: &'static str, fields: serde_json::Value) -> Long {
    send_job(cx, kind, fields, false)
}

fn send_job(cx: &App, kind: &'static str, fields: serde_json::Value, repair: bool) -> Long {
    let (reply, answer) = futures::channel::oneshot::channel();
    let (progress, items) = async_mpsc::unbounded();
    if occupied() {
        let _ = reply.send(Err(TweakError::Busy));
        return Long {
            answer,
            progress: items,
        };
    }
    let request = CleanupRequest {
        kind,
        fields,
        reply,
        progress,
        repair: repair.then(Occupied::take),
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
fn send(client: &mut Client, command: Command) -> Result<(), Box<(Command, String)>> {
    match command {
        Command::Tweak(request) => {
            let (kind, mut fields) = tweak_request(&request);
            fields["from"] = session().into();
            match client.request_watching(kind, fields, resident::WORK_WITHIN, |_| {}) {
                Ok(answer) => {
                    let _ = request.reply.send(tweak_result(&answer));
                    Ok(())
                }
                Err(error) => Err(Box::new((Command::Tweak(request), error.to_string()))),
            }
        }
        Command::Cleanup(request) => {
            let progress = request.progress.clone();
            let mut fields = request.fields.clone();
            fields["from"] = session().into();
            let within = match request.repair {
                Some(_) => resident::REPAIR_WITHIN,
                None => resident::WORK_WITHIN,
            };
            let answer = client.request_watching(request.kind, fields, within, |beat| {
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
                Err(error) => Err(Box::new((Command::Cleanup(request), error.to_string()))),
            }
        }
        Command::Use(_) | Command::Icon(_) | Command::EventsEnded { .. } => Ok(()),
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

/// The log lines not asked for by the window with code `own`. Only the
/// requests that went through: the resident logs the failed ones too, with
/// "ok" false, and those must not be told as done.
fn foreign_lines(text: &str, own: &str) -> Vec<serde_json::Value> {
    text.lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|entry| entry["from"].as_str() != Some(own))
        .filter(|entry| entry["ok"].as_bool() == Some(true))
        // The app's own repair: nobody asked for it.
        .filter(|entry| entry["kind"].as_str() != Some(resident::ARROW_RENEWED))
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
        Command::Use(_) | Command::Icon(_) | Command::EventsEnded { .. } => false,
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
        Command::Use(_) | Command::Icon(_) | Command::EventsEnded { .. } => {}
    }
}

pub struct ResidentLink {
    pub status: Status,
    /// The mode the thread was last asked for.
    mode: UiMode,
    /// The settings the thread was last told.
    icon: IconSettings,
    /// The window holds a connection to a resident, of any mode.
    connected: bool,
    commands: mpsc::Sender<Command>,
}
impl Global for ResidentLink {}

/// The settings the icon by the clock follows, sent to the resident with
/// `settings_changed`: its tooltip's language, whether one click opens the
/// app, the mouse's battery beside it and the effect drawn on the keyboard.
#[derive(Clone, Copy, PartialEq)]
pub struct IconSettings {
    language: Language,
    single_click: bool,
    battery: afla_core::battery_icon::Look,
    lights: afla_core::key_show::Show,
}

impl IconSettings {
    pub fn of(settings: &afla_core::settings::Settings) -> Self {
        Self {
            language: settings.language,
            single_click: settings.tray_single_click,
            battery: settings.battery_icon,
            lights: settings.key_show(),
        }
    }

    pub fn fields(self) -> serde_json::Value {
        serde_json::json!({
            "language": self.language,
            "single_click": self.single_click,
            "battery": self.battery,
            "lights": self.lights,
        })
    }
}

/// Starts the link in the saved mode and follows every later change of mode
/// and of the settings the icon follows.
pub fn init(cx: &mut App) {
    let (commands, inbox) = mpsc::channel();
    let (report, mut reports) = async_mpsc::unbounded();
    let (alert, mut alerts) = async_mpsc::unbounded();
    let saved = settings(cx);
    let (mode, icon) = (saved.mode, IconSettings::of(&saved));
    let own = commands.clone();
    let started = std::thread::Builder::new()
        .name("resident-link".into())
        .spawn(move || run(&inbox, &own, &report, &alert, icon));
    if started.is_err() {
        return;
    }
    afla_system::mouse_watch::read_battery_every(icon.battery.reads_every());
    let _ = commands.send(Command::Use(mode));
    cx.set_global(ResidentLink {
        status: Status::Starting,
        mode,
        icon,
        connected: false,
        commands,
    });
    cx.observe_global::<AppSettings>(|cx| {
        let now = settings(cx);
        if now.mode != cx.global::<ResidentLink>().mode {
            ask(cx, now.mode);
        }
        let link = cx.global_mut::<ResidentLink>();
        let icon = IconSettings::of(&now);
        if icon != link.icon {
            link.icon = icon;
            afla_system::mouse_watch::read_battery_every(icon.battery.reads_every());
            let _ = link.commands.send(Command::Icon(icon));
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        while let Some(report) = reports.next().await {
            cx.update(|cx| match report {
                Report::Status(mode, status) => show(cx, mode, status),
                Report::Connected(connected) => {
                    cx.global_mut::<ResidentLink>().connected = connected;
                }
                Report::Push(push) => on_push(cx, push),
            });
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        while let Some(entry) = alerts.next().await {
            cx.update(|cx| changed_elsewhere(cx, &entry));
        }
    })
    .detach();
}

/// A push from the resident, on the window's thread.
fn on_push(cx: &mut App, push: Push) {
    match push {
        Push::ShowMenu { x, y, at_us } => {
            crate::tray_menu::open(cx, (x, y), Some(at_us), menu_actions());
        }
        Push::ShowMouse { x, y, at_us } => {
            let page = Some(Page::Mouse);
            let open = Rc::new(move |cx: &mut App| tray_requests::ask(cx, Ask::Show { page }));
            crate::tray_menu::open_mouse(cx, (x, y), at_us, open);
        }
        Push::ShowWindow { page } => tray_requests::ask(
            cx,
            Ask::Show {
                page: tray_requests::page_of(page),
            },
        ),
        Push::Exit => tray_requests::ask(cx, Ask::Exit),
    }
}

/// The rows of the menu opened in the window's own process.
fn menu_actions() -> crate::tray_menu::MenuActions {
    let show = |page: Option<Page>| -> Rc<dyn Fn(&mut App)> {
        Rc::new(move |cx: &mut App| tray_requests::ask(cx, Ask::Show { page }))
    };
    crate::tray_menu::MenuActions {
        open: show(None),
        settings: show(Some(Page::Settings)),
        // The resident's exit ends the window too; without a resident the
        // window ends alone.
        exit: Rc::new(|cx: &mut App| {
            if !exit_everything() {
                tray_requests::ask(cx, Ask::Exit);
            }
        }),
    }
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
        "service_set" | "service_restore" | "service_run" => format!(
            "{}: {}",
            tr.admin_elsewhere_service,
            entry["what"].as_str().unwrap_or_default()
        ),
        "task_set" | "task_restore" | "task_run" => format!(
            "{}: {}",
            crate::i18n::tasks::ELSEWHERE[language as usize],
            entry["what"].as_str().unwrap_or_default()
        ),
        "log_clear" | "log_set" | "log_restore" => format!(
            "{}: {}",
            crate::i18n::diagnostics::ELSEWHERE[language as usize],
            entry["what"].as_str().unwrap_or_default()
        ),
        "dns_set" | "dns_restore" => crate::i18n::tools::tools(cx).network.elsewhere.to_string(),
        "repair" => {
            let key = entry["what"].as_str().unwrap_or_default();
            let texts = &crate::i18n::tools::tools(cx).repairs;
            let title = Repair::from_key(key).map_or(key, |repair| texts.of(repair).title);
            format!("{}: {title}", texts.elsewhere)
        }
        "drivers_install" | "maker_install" | "driver_clean_restart" | "driver_settings_undo" => {
            crate::i18n::tools::tools(cx).drivers.elsewhere.to_string()
        }
        "program_uninstall" => crate::i18n::downloads::UNINSTALLED[language as usize].to_string(),
        "card_turn_on" => crate::i18n::graphics::TURN_ON[language as usize].to_string(),
        "keys_approve" => crate::i18n::input::REMAPS_ELSEWHERE[language as usize].to_string(),
        "driver_package_remove" => {
            crate::i18n::graphics::KEPT_ELSEWHERE[language as usize].to_string()
        }
        "core_temps_prepare" | "ram_chip_prepare" => {
            crate::i18n::monitor::CORE_ELSEWHERE[language as usize].to_string()
        }
        "pawnio_remove" => crate::i18n::monitor::PAWNIO_REMOVED[language as usize].to_string(),
        "restore_point" => {
            crate::i18n::system_backup::ELSEWHERE_POINT[language as usize].to_string()
        }
        "driver_copy" => {
            crate::i18n::system_backup::ELSEWHERE_DRIVERS[language as usize].to_string()
        }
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

/// Closes every handle this window holds to its resident, the events
/// connection included, so its pipe name is free once it ends.
fn let_go(client: &mut Option<Client>, events: &mut Option<resident::Events>) {
    *client = None;
    if let Some(events) = events.take() {
        events.stop();
    }
}

/// Subscribes to the resident's pushes. A thread of its own hands them to
/// the window and, once the connection ends, tells the link.
fn follow_events(
    sid: &str,
    generation: u64,
    commands: &mpsc::Sender<Command>,
    report: &async_mpsc::UnboundedSender<Report>,
) -> Option<resident::Events> {
    let events = match resident::subscribe(sid) {
        Ok(events) => events,
        Err(error) => {
            eprintln!("Resident: no events connection: {error:?}");
            return None;
        }
    };
    let (pushes, commands, report) = (events.clone(), commands.clone(), report.clone());
    let started = std::thread::Builder::new()
        .name("resident-events".into())
        .spawn(move || {
            let mut exit = false;
            for push in pushes {
                exit |= push == Push::Exit;
                let _ = report.unbounded_send(Report::Push(push));
            }
            let _ = commands.send(Command::EventsEnded { generation, exit });
        });
    started.is_ok().then_some(events)
}

/// The link's thread: owns the pipe, so no request ever waits on the UI thread.
fn run(
    inbox: &mpsc::Receiver<Command>,
    commands: &mpsc::Sender<Command>,
    report: &async_mpsc::UnboundedSender<Report>,
    alerts: &async_mpsc::UnboundedSender<serde_json::Value>,
    mut icon: IconSettings,
) {
    let sid = match resident::current_sid() {
        Ok(sid) => sid,
        Err(error) => {
            let lost = Status::ProBlocked(Blocked::Lost(error.clone()));
            let _ = report.unbounded_send(Report::Status(UiMode::Base, Status::Failed(error)));
            let _ = report.unbounded_send(Report::Status(UiMode::Pro, lost));
            return;
        }
    };
    let mut client: Option<Client> = None;
    // The pushes of the resident behind `client`, read by a thread of their own.
    let mut events: Option<resident::Events> = None;
    // The current events connection: an older one that ends says nothing.
    let mut generation = 0_u64;
    let mut connected = false;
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
    let mut seen =
        std::fs::metadata(afla_system::recovery::admin_log_path()).map_or(0, |m| m.len());
    loop {
        if client.is_some() != connected {
            connected = client.is_some();
            let _ = report.unbounded_send(Report::Connected(connected));
        }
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
                        Command::Icon(latest) => icon = latest,
                        other => refuse(other),
                    }
                }
            }
            Ok(Command::Icon(wanted)) => {
                icon = wanted;
                if let Some(resident) = client.as_mut() {
                    // Only the icon: a resident that fails it shows at the ping.
                    let _ = resident.request_with("settings_changed", icon.fields());
                }
                continue;
            }
            Ok(Command::EventsEnded {
                generation: ended,
                exit,
            }) => {
                if ended != generation || client.is_none() {
                    continue;
                }
                // The resident ended, or was ended: every handle goes at
                // once, so its name is free for the next one.
                let_go(&mut client, &mut events);
                current = None;
                if exit {
                    // Its exit ends this window too.
                    break;
                }
                if mode == UiMode::Pro {
                    let lost = Blocked::Lost("the resident ended".into());
                    let _ = report.unbounded_send(Report::Status(mode, Status::ProBlocked(lost)));
                    continue;
                }
            }
            Ok(command) => {
                // Only a resident with the administrator changes the system.
                let admin = mode == UiMode::Pro && current.is_some_and(|(_, admin)| admin);
                let Some(resident) = client.as_mut().filter(|_| admin) else {
                    refuse(command);
                    continue;
                };
                let Err(lost) = send(resident, command) else {
                    continue;
                };
                let (command, error) = *lost;
                // Stuck or gone mid-request: a late answer would be read as
                // the next one's, so the resident is treated as lost.
                match command {
                    Command::Cleanup(request) if request.repair.is_some() => {
                        let _ = request.reply.send(Err(TweakError::Failed(error.clone())));
                    }
                    command => pending = Some(command),
                }
                note_stuck(&mut stuck, current.take());
                let_go(&mut client, &mut events);
                if mode == UiMode::Pro {
                    let lost = Blocked::Lost(error);
                    let _ = report.unbounded_send(Report::Status(mode, Status::ProBlocked(lost)));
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
                let_go(&mut client, &mut events);
                if mode == UiMode::Pro {
                    let lost = Blocked::Lost(error);
                    let _ = report.unbounded_send(Report::Status(mode, Status::ProBlocked(lost)));
                    continue;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
        // Every handle to the old resident goes before the new one is asked
        // for: in a switch of mode the new one takes the old one's name.
        let_go(&mut client, &mut events);
        let _ = report.unbounded_send(Report::Status(mode, Status::Starting));
        let replace = stuck.map(|(pid, _)| pid);
        let status = connect(
            &sid,
            mode,
            icon.language,
            &mut client,
            &mut current,
            replace,
        );
        if let Some(resident) = client.as_mut() {
            let _ = resident.request_with("settings_changed", icon.fields());
            generation += 1;
            events = follow_events(&sid, generation, commands, report);
        }
        // Ended only by a resident with at least its rights: one with the
        // administrator stays known until a Pro resident ends it, so two
        // never work at once.
        if let (Some((_, admin)), Some((_, was_admin))) = (current, stuck)
            && (admin || !was_admin)
        {
            stuck = None;
        }
        let _ = report.unbounded_send(Report::Status(mode, status));
    }
    if let Some(command) = pending {
        refuse(command);
    }
}

/// Gives the window the resident for `mode`, starting it if needed, and
/// keeps its pipe in `client`, its process in `current`. `replace`: a stuck
/// resident, which the new one ends first (from Base it can't end one with
/// the administrator).
fn connect(
    sid: &str,
    mode: UiMode,
    language: Language,
    client: &mut Option<Client>,
    current: &mut Option<(u32, bool)>,
    replace: Option<u32>,
) -> Status {
    // Development builds only: AFLA_DEV_NO_RESIDENT shows the window as if
    // the resident were there, without starting it: no request of Windows
    // and no console on the user's screen. A number over 1 is how many
    // seconds it takes to start.
    if let Some(wait) = crate::app::dev_env("AFLA_DEV_NO_RESIDENT") {
        let wait = wait.parse().unwrap_or(1).max(1) - 1;
        std::thread::sleep(Duration::from_secs(wait));
        return Status::Ready;
    }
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
    match resident::attach(sid, pro, replace, language) {
        Ok(started) => {
            let admin = started.admin;
            *client = Some(started.client);
            *current = Some((started.pid, admin));
            if admin == pro {
                Status::Ready
            } else {
                failed(format!("resident started with admin = {admin}"))
            }
        }
        Err(StartError::Cancelled) => {
            // "No" to Windows: the resident already running, and its icon, stay.
            if let Ok(Some((old, hello))) = resident::find(sid) {
                *client = Some(old);
                *current = Some((hello.pid, hello.admin));
            }
            Status::ProBlocked(Blocked::Cancelled)
        }
        Err(StartError::WrongUser) => Status::ProBlocked(Blocked::OtherAccount),
        Err(StartError::Failed(detail)) => failed(detail),
    }
}

/// Whether a notice is over the app (the app's keys wait for a choice).
pub fn notice_open(cx: &App) -> bool {
    blocked(cx).is_some() || protection_asked(cx).is_some()
}

/// The tweaks stopped because System Protection is off, oldest first: the
/// notice asks about one at a time (a backup restore can stop several), but
/// once for all the tweaks of one batch ("Apply in one go").
#[derive(Default)]
struct ProtectionAsk {
    queue: Vec<AdminSwitch>,
    /// The choice made for each batch, for its tweaks the resident answers
    /// only after it (each answer takes a while): sent again with this
    /// protection in this batch, or not at all (Cancel).
    chosen: std::collections::HashMap<u32, Option<(Protection, u32)>>,
    /// The tweaks of each batch sent to the resident and not answered yet, in
    /// the order sent: the choice covers them too, so the notice names them.
    waiting: std::collections::HashMap<u32, Vec<afla_core::tweaks::TweakId>>,
}
impl Global for ProtectionAsk {}

impl ProtectionAsk {
    /// The queued tweaks the next choice covers: the first and, when it is
    /// part of a batch, every other one of that batch.
    fn covered(&self) -> Vec<AdminSwitch> {
        match self.queue.first() {
            Some(first) if first.batch.is_some() => self
                .queue
                .iter()
                .filter(|switch| switch.batch == first.batch)
                .copied()
                .collect(),
            first => first.copied().into_iter().collect(),
        }
    }

    /// The tweaks the next choice covers, for the notice: those `covered`
    /// gives and the others of their batch the resident has not answered yet.
    fn named(&self) -> Vec<afla_core::tweaks::TweakId> {
        let mut named: Vec<_> = self.covered().iter().map(|switch| switch.id).collect();
        let first = self.queue.first().and_then(|switch| switch.batch);
        for &id in first
            .and_then(|batch| self.waiting.get(&batch))
            .into_iter()
            .flatten()
        {
            if !named.contains(&id) {
                named.push(id);
            }
        }
        named
    }

    /// A tweak of a batch sent to the resident: until it answers, the batch's
    /// choice covers it.
    fn sent(&mut self, switch: AdminSwitch) {
        if let Some(batch) = switch.batch {
            self.waiting.entry(batch).or_default().push(switch.id);
        }
    }

    /// The resident answered a tweak of a batch, whatever the answer.
    fn answered(&mut self, switch: AdminSwitch) {
        let Some(batch) = switch.batch else {
            return;
        };
        if let Some(waiting) = self.waiting.get_mut(&batch) {
            waiting.retain(|&id| id != switch.id);
            if waiting.is_empty() {
                self.waiting.remove(&batch);
            }
        }
    }

    /// The user's choice (`None`: Cancel) for the tweaks `covered` gives,
    /// which leave the queue: what to send, in order. "Turn it on and
    /// continue" goes with the first only: the resident works in order, so
    /// the others, sent with `Ask`, find the day's restore point made. They
    /// move to the batch `next`: if turning it on fails, they are asked about
    /// once more, together, instead of being sent again and again.
    fn choose(
        &mut self,
        protection: Option<Protection>,
        next: u32,
    ) -> Vec<(AdminSwitch, Protection)> {
        let Some(first) = self.queue.first().copied() else {
            return Vec::new();
        };
        let mut sent: Vec<_> = protection
            .map(|protection| (first, protection))
            .into_iter()
            .collect();
        let Some(batch) = first.batch else {
            self.queue.remove(0);
            return sent;
        };
        let others = protection.map(|protection| match protection {
            Protection::Enable => (Protection::Ask, next),
            other => (other, batch),
        });
        self.chosen.insert(batch, others);
        let (covered, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.queue)
            .into_iter()
            .partition(|switch| switch.batch == first.batch);
        self.queue = rest;
        sent.extend(
            covered
                .into_iter()
                .skip(1)
                .filter_map(|switch| self.stop(switch)),
        );
        sent
    }

    /// A tweak stopped because System Protection is off. When the user
    /// already chose for its batch, it goes on as the others did: returned to
    /// be sent (nothing after Cancel). Otherwise it waits in the queue.
    fn stop(&mut self, switch: AdminSwitch) -> Option<(AdminSwitch, Protection)> {
        match switch.batch.and_then(|batch| self.chosen.get(&batch)) {
            Some(chosen) => chosen.map(|(protection, batch)| {
                let switch = AdminSwitch {
                    batch: Some(batch),
                    ..switch
                };
                (switch, protection)
            }),
            None => {
                self.queue.push(switch);
                None
            }
        }
    }
}

/// A new batch for `AdminSwitch::batch`.
pub fn new_batch() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// A tweak sent to the resident (`settings_store::switch_admin`): one of a
/// batch is named by the notice until it answers.
pub fn batch_sent(cx: &mut App, switch: AdminSwitch) {
    cx.default_global::<ProtectionAsk>().sent(switch);
}

/// The resident answered a tweak, whatever the answer: called first, so one
/// stopped by System Protection is named once it waits in the queue.
pub fn batch_answered(cx: &mut App, switch: AdminSwitch) {
    cx.default_global::<ProtectionAsk>().answered(switch);
}

/// Queues a tweak for the System Protection notice, or sends it again as
/// already chosen for its batch.
pub fn ask_protection(cx: &mut App, switch: AdminSwitch) {
    if cx.try_global::<ProtectionAsk>().is_none() {
        cx.set_global(ProtectionAsk::default());
    }
    if let Some((switch, protection)) = cx.global_mut::<ProtectionAsk>().stop(switch) {
        settings_store::switch_admin(cx, switch, protection);
    }
}

fn protection_asked(cx: &App) -> Option<AdminSwitch> {
    cx.try_global::<ProtectionAsk>()?.queue.first().copied()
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
    let language = settings(cx).language;
    // Every tweak the choice covers, those the resident still has included.
    let named = cx.global::<ProtectionAsk>().named();
    let text = if named.len() > 1 {
        let names: Vec<_> = named
            .iter()
            .map(|&id| crate::optimize_page::tweak_text(id, language).0)
            .collect();
        format!("{} {}", tr.protection_text_many, names.join(", "))
    } else {
        let title = crate::optimize_page::tweak_text(switch.id, language).0;
        format!("{} {}", tr.protection_text, title)
    };
    let choose = move |protection: Option<Protection>| {
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let next = new_batch();
            let sent = cx.global_mut::<ProtectionAsk>().choose(protection, next);
            for (switch, protection) in sent {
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
        .child(crate::app::dialog_body(
            "protection-notice-text",
            body_text(text, &p).text_color(p.text),
        ))
        .child(
            h_flex()
                .flex_wrap()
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
                .child(icon_badge(IconName::Lock, p.accent, 40., &p))
                .child(section_title(tr.pro_admin_title)),
        )
        .child(crate::app::dialog_body(
            "pro-admin-notice-text",
            body_text(text, &p).text_color(p.text),
        ))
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
                .flex_wrap()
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

/// How the link to the resident is, for the current mode.
pub fn status(cx: &App) -> Option<&Status> {
    cx.try_global::<ResidentLink>().map(|link| &link.status)
}

/// A resident is connected for the current mode.
pub fn ready(cx: &App) -> bool {
    status(cx) == Some(&Status::Ready)
}

/// Whether the window holds a connection to its resident, of any mode: the
/// resident and its icon stay when the window closes.
pub fn resident_ready(cx: &App) -> bool {
    cx.try_global::<ResidentLink>()
        .is_some_and(|link| link.connected)
}

/// "Esci": the resident ends, with its icon and every window of the app,
/// this one included. False when no resident took it.
pub fn exit_everything() -> bool {
    resident::current_sid().is_ok_and(|sid| {
        resident::control(&sid, "exit", serde_json::json!({}), EXIT_WITHIN).is_ok()
    })
}

#[cfg(test)]
mod icon_tests {
    use super::IconSettings;
    use afla_core::settings::{Language, Settings};
    use afla_system::resident::serde_json;

    #[test]
    fn the_icon_follows_the_settings() {
        for (language, name) in [(Language::It, "it"), (Language::En, "en")] {
            for single_click in [false, true] {
                let settings = Settings {
                    language,
                    tray_single_click: single_click,
                    ..Settings::default()
                };
                assert_eq!(
                    IconSettings::of(&settings).fields(),
                    serde_json::json!({
                        "language": name,
                        "single_click": single_click,
                        "battery": {
                            "show": null,
                            "theme": "off",
                            "number": "off",
                            "sign": false,
                            "colors": true,
                            "pictures": [0, 0, 0],
                            "every": 30,
                            "tell_full": true,
                            "tell_low": true,
                        },
                        "lights": { "glow": null, "cores": false },
                    })
                );
            }
        }
    }
}

#[cfg(test)]
mod elsewhere_tests {
    use super::foreign_lines;

    #[test]
    fn only_lines_of_other_windows_are_told() {
        let log = concat!(
            r#"{"kind":"apply_tweak","what":"long_paths","ok":true,"from":"mine"}"#,
            "\n",
            r#"{"kind":"restore_tweak","what":"long_paths","ok":true,"from":"other"}"#,
            "\n",
            r#"{"kind":"cleanup_run","what":[],"ok":true,"from":""}"#,
            "\n",
            r#"{"kind":"arrow_renewed","what":"shortcut_arrow","ok":true,"err":null}"#,
            "\n",
            "not json\n",
        );
        let told = foreign_lines(log, "mine");
        assert_eq!(told.len(), 2);
        assert_eq!(told[0]["from"], "other");
        assert_eq!(told[1]["from"], "");
    }

    #[test]
    fn failed_requests_of_other_windows_are_not_told() {
        let log = concat!(
            r#"{"kind":"apply_tweak","what":"long_paths","ok":false,"err":"protection_off","from":"other"}"#,
            "\n",
            r#"{"kind":"devices_remove","what":2,"ok":false,"from":""}"#,
            "\n",
            r#"{"kind":"restore_tweak","what":"long_paths","from":"other"}"#,
            "\n",
            r#"{"kind":"cleanup_run","what":[],"ok":"true","from":"other"}"#,
            "\n",
            r#"{"kind":"apply_tweak","what":"long_paths","ok":true,"from":"other"}"#,
            "\n",
        );
        let told = foreign_lines(log, "mine");
        assert_eq!(told.len(), 1);
        assert_eq!(told[0]["kind"], "apply_tweak");
        assert_eq!(told[0]["ok"], true);
    }
}

#[cfg(test)]
mod request_tests {
    use super::{Protection, TweakAction, TweakRequest, tweak_request};

    fn request(action: TweakAction) -> TweakRequest {
        TweakRequest {
            key: "long_paths",
            action,
            point: "before".into(),
            reply: futures::channel::oneshot::channel().0,
        }
    }

    #[test]
    fn the_window_only_applies_or_restores() {
        let (kind, fields) = tweak_request(&request(TweakAction::Apply(Protection::Skip)));
        assert_eq!(kind, "apply_tweak");
        assert_eq!(fields["tweak_id"], "long_paths");
        assert_eq!(fields["without_restore_point"], true);
        assert_eq!(fields["enable_protection"], false);
        assert_eq!(fields["restore_point"], "before");
        let (kind, fields) = tweak_request(&request(TweakAction::Restore));
        assert_eq!(kind, "restore_tweak");
        assert_eq!(fields["tweak_id"], "long_paths");
    }
}

#[cfg(test)]
mod protection_tests {
    use super::{AdminSwitch, Protection, ProtectionAsk};
    use afla_core::tweaks::TweakId;

    fn switch(index: usize, batch: Option<u32>) -> AdminSwitch {
        AdminSwitch {
            id: TweakId::ALL[index],
            on: true,
            was_on: Some(false),
            remember: true,
            batch,
        }
    }

    fn ids(switches: &[AdminSwitch]) -> Vec<(TweakId, Option<u32>)> {
        switches
            .iter()
            .map(|switch| (switch.id, switch.batch))
            .collect()
    }

    fn sent(list: &[(AdminSwitch, Protection)]) -> Vec<(TweakId, Option<u32>, Protection)> {
        list.iter()
            .map(|(switch, protection)| (switch.id, switch.batch, *protection))
            .collect()
    }

    fn queued(switches: &[AdminSwitch]) -> ProtectionAsk {
        let mut ask = ProtectionAsk::default();
        for &switch in switches {
            assert!(ask.stop(switch).is_none());
        }
        ask
    }

    #[test]
    fn one_choice_covers_the_whole_batch() {
        let (a, alone, b) = (switch(0, Some(1)), switch(1, None), switch(2, Some(1)));
        let mut ask = queued(&[a, alone, b]);
        assert_eq!(ids(&ask.covered()), ids(&[a, b]));
        let list = ask.choose(Some(Protection::Skip), 9);
        assert_eq!(
            sent(&list),
            vec![
                (a.id, Some(1), Protection::Skip),
                (b.id, Some(1), Protection::Skip),
            ]
        );
        assert_eq!(ids(&ask.queue), ids(&[alone]));
        // A tweak of the batch the resident answers later goes on the same way.
        let late = ask.stop(switch(3, Some(1)));
        assert_eq!(
            sent(late.as_slice()),
            vec![(TweakId::ALL[3], Some(1), Protection::Skip)]
        );
        assert_eq!(ids(&ask.queue), ids(&[alone]));
    }

    #[test]
    fn turning_protection_on_goes_with_the_first_only() {
        let (a, b) = (switch(0, Some(1)), switch(1, Some(1)));
        let mut ask = queued(&[a, b]);
        let list = ask.choose(Some(Protection::Enable), 7);
        assert_eq!(
            sent(&list),
            vec![
                (a.id, Some(1), Protection::Enable),
                (b.id, Some(7), Protection::Ask),
            ]
        );
        assert!(ask.queue.is_empty());
        let late = ask.stop(switch(2, Some(1)));
        assert_eq!(
            sent(late.as_slice()),
            vec![(TweakId::ALL[2], Some(7), Protection::Ask)]
        );
        // Turning it on failed: those sent with Ask are asked about again,
        // once for all, never sent again on their own.
        assert!(ask.stop(switch(1, Some(7))).is_none());
        assert!(ask.stop(switch(2, Some(7))).is_none());
        assert_eq!(
            ids(&ask.covered()),
            ids(&[switch(1, Some(7)), switch(2, Some(7))])
        );
    }

    #[test]
    fn cancel_drops_the_whole_batch() {
        let (a, b, alone) = (switch(0, Some(1)), switch(1, Some(1)), switch(2, None));
        let mut ask = queued(&[a, b, alone]);
        assert!(ask.choose(None, 5).is_empty());
        assert_eq!(ids(&ask.queue), ids(&[alone]));
        assert!(ask.stop(switch(3, Some(1))).is_none());
        assert_eq!(ids(&ask.queue), ids(&[alone]));
    }

    #[test]
    fn tweaks_outside_a_batch_are_asked_about_one_at_a_time() {
        let (one, two, batched) = (switch(0, None), switch(1, None), switch(2, Some(4)));
        let mut ask = queued(&[one, two, batched]);
        assert_eq!(ids(&ask.covered()), ids(&[one]));
        let list = ask.choose(Some(Protection::Enable), 5);
        assert_eq!(sent(&list), vec![(one.id, None, Protection::Enable)]);
        assert_eq!(ids(&ask.queue), ids(&[two, batched]));
        assert!(ask.chosen.is_empty());
        assert!(ask.stop(switch(3, None)).is_none());
        assert_eq!(ask.queue.len(), 3);
        // A batch behind them keeps its own question.
        assert!(ask.choose(None, 6).is_empty());
        assert_eq!(ids(&ask.covered()), ids(&[batched]));
    }

    #[test]
    fn the_notice_names_the_tweaks_the_resident_still_has() {
        let (a, b, c) = (switch(0, Some(1)), switch(1, Some(1)), switch(2, Some(1)));
        let other = switch(3, Some(2));
        let mut ask = ProtectionAsk::default();
        for switch in [a, b, c, other] {
            ask.sent(switch);
        }
        // The first answer stops; the others are still at the resident, and
        // the choice will cover them too.
        ask.answered(a);
        assert!(ask.stop(a).is_none());
        assert_eq!(ask.named(), vec![a.id, b.id, c.id]);
        // One that answered otherwise (done or failed) is no longer covered.
        ask.answered(b);
        assert_eq!(ask.named(), vec![a.id, c.id]);
        // One that stopped too is named once.
        ask.answered(c);
        assert!(ask.stop(c).is_none());
        assert_eq!(ask.named(), vec![a.id, c.id]);
        let list = ask.choose(Some(Protection::Skip), 9);
        assert_eq!(
            sent(&list),
            vec![
                (a.id, Some(1), Protection::Skip),
                (c.id, Some(1), Protection::Skip)
            ]
        );
        // Another batch keeps its own question, with only its own tweaks.
        ask.answered(other);
        assert!(ask.stop(other).is_none());
        assert_eq!(ask.named(), vec![other.id]);
        assert!(ask.waiting.is_empty());
    }

    #[test]
    fn a_tweak_outside_a_batch_is_named_alone() {
        let (alone, batched) = (switch(0, None), switch(1, Some(3)));
        let mut ask = ProtectionAsk::default();
        ask.sent(alone);
        ask.sent(batched);
        ask.answered(alone);
        assert!(ask.stop(alone).is_none());
        assert_eq!(ask.named(), vec![alone.id]);
        assert_eq!(ask.waiting.get(&3), Some(&vec![batched.id]));
    }
}
