//! PROTOTYPE (block 3 of the 0.2 plan): the resident process of TRD §3 and its pipe (TRD §5).
//!
//! The resident has no window and no GPUI: it waits on a named pipe and answers one
//! JSON line per request. The pipe's DACL lets in only the user's SID and SYSTEM, and
//! the resident hangs up on any client whose program is not its own file.
//! Only the commands needed to measure the cost of the split exist: `hello`, `ping`,
//! `stats` and `quit`.
//!
//! Until the notification area icon exists (block 8), the resident serves one
//! window and exits when that window's connection closes: so a closed or crashed
//! window never leaves an invisible resident behind, elevated in Pro.

use crate::admin_tweaks::{AdminError, AdminTweaks, admin_tweak};
use afla_core::cleanup::{CleanupItem, CleanupReport};
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

pub use serde_json;

/// Exit code when the SID given with `--user-sid` is not the resident's own (TRD §4.2).
pub const WRONG_USER: i32 = 3;

/// The copy started by `open_window_test`: writes [`report_path`] and exits.
pub const REPORT_ARG: &str = "--elevation-report";

/// Where that copy writes "admin=<bool> sid=<sid> pid=<pid>".
pub fn report_path() -> std::path::PathBuf {
    std::env::temp_dir().join("afla-elevation-report.txt")
}

/// Writes this process's rights to [`report_path`].
pub fn write_report() -> i32 {
    let text = format!(
        "admin={} sid={} pid={}",
        imp::is_elevated(),
        imp::current_sid().unwrap_or_default(),
        std::process::id()
    );
    i32::from(std::fs::write(report_path(), text).is_err())
}

/// The pipe of one resident of one user.
pub fn pipe_name(sid: &str, token: &str) -> String {
    format!(r"\\.\pipe\AFLA-TWEAKS-{sid}-{token}")
}

/// One answer to one request, as the line the resident writes.
fn answer(id: u64, request: &str, admin: &mut AdminTweaks) -> (String, bool) {
    let request = serde_json::from_str::<serde_json::Value>(request).unwrap_or_default();
    let kind = request.get("kind").and_then(|k| k.as_str());
    // Only ids of the common catalog that need the administrator: never a key
    // or value from the message (TRD §5.2). The one free text taken is the
    // restore point's name below, a label and nothing else.
    let tweak = request
        .get("tweak_id")
        .and_then(|t| t.as_str())
        .unwrap_or_default();
    // The restore point's name after "AFLA TWEAKS - ", in the window's
    // language: plain text only, never used for anything else.
    let point = |fallback: &str| {
        let text: String = request
            .get("restore_point")
            .and_then(|p| p.as_str())
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect();
        if text.trim().is_empty() {
            fallback.to_string()
        } else {
            text
        }
    };
    let (body, quit) = match kind {
        Some(kind @ ("tweak_state" | "apply_tweak" | "restore_tweak")) => {
            let result = match kind {
                "apply_tweak" => {
                    let point = point(&format!("prima di {tweak}"));
                    let flag =
                        |name: &str| request.get(name).and_then(|w| w.as_bool()).unwrap_or(false);
                    // The user chose "Turn it on and continue" (PRD §6.6).
                    if flag("enable_protection") && admin_tweak(tweak).is_some() {
                        crate::recovery::enable_system_protection()
                            .map_err(AdminError::Failed)
                            .and_then(|()| match admin.apply(tweak, &point, false) {
                                // Still off after turning it on: no second notice.
                                Err(AdminError::ProtectionOff) => Err(AdminError::Failed(
                                    "System Protection could not be turned on".into(),
                                )),
                                other => other,
                            })
                    } else {
                        admin.apply(tweak, &point, flag("without_restore_point"))
                    }
                }
                "restore_tweak" => admin.restore(tweak),
                _ => Ok(()),
            };
            match result.and_then(|()| admin.state(tweak)) {
                Ok(applied) => (serde_json::json!({ "ok": true, "applied": applied }), false),
                Err(error) => (
                    serde_json::json!({ "ok": false, "err": error.code() }),
                    false,
                ),
            }
        }
        // Only names of the items that need the administrator: never a path
        // (TRD §5.2).
        Some(kind @ ("cleanup_scan" | "cleanup_run")) => {
            let items: Vec<CleanupItem> = request
                .get("items")
                .and_then(|items| items.as_array())
                .into_iter()
                .flatten()
                .filter_map(|key| CleanupItem::from_key(key.as_str()?))
                .filter(|item| item.needs_admin())
                .collect();
            let body = if kind == "cleanup_scan" {
                let sweeps: serde_json::Map<String, serde_json::Value> = items
                    .iter()
                    .map(|item| {
                        working_on(Some(item.key()));
                        let sweep = crate::cleanup::scan(*item);
                        (item.key().to_string(), serde_json::json!(sweep))
                    })
                    .collect();
                serde_json::json!({ "ok": true, "sweeps": sweeps })
            } else {
                let mut report = CleanupReport::default();
                for item in items {
                    working_on(Some(item.key()));
                    crate::cleanup::run(item, &mut report);
                }
                serde_json::json!({ "ok": true, "report": report })
            };
            working_on(None);
            (body, false)
        }
        // Only instance IDs, and only those that are phantoms when it runs
        // (`devices::remove` lists them again); at most `AT_ONCE`.
        Some("devices_remove") => {
            let ids: Vec<String> = request
                .get("ids")
                .and_then(|ids| ids.as_array())
                .into_iter()
                .flatten()
                .filter_map(|id| id.as_str().map(str::to_string))
                .take(crate::devices::AT_ONCE)
                .collect();
            working_on(Some("devices"));
            // A removal can't be undone but by a restore point: the day's,
            // made now if there is none. With System Protection off the
            // removal goes on without (the author's rule of 9/12/2026).
            let body =
                match admin.restore_point_if_on(&point("prima della rimozione dei dispositivi")) {
                    Ok(point) => {
                        let (removed, failed) = crate::devices::remove(&ids);
                        serde_json::json!({
                            "ok": true,
                            "removed": removed,
                            "failed": failed,
                            "restore_point": point,
                        })
                    }
                    Err(error) => serde_json::json!({ "ok": false, "err": error.code() }),
                };
            working_on(None);
            (body, false)
        }
        Some("hello") => (
            serde_json::json!({
                "ok": true,
                "version": env!("CARGO_PKG_VERSION"),
                "sid": imp::current_sid().unwrap_or_default(),
                "admin": imp::is_elevated(),
                "pid": std::process::id(),
            }),
            false,
        ),
        Some("ping") => (serde_json::json!({ "ok": true }), false),
        Some("stats") => (imp::stats(), false),
        // Starts this program without the administrator, through the desktop shell
        // (TRD §3.3); the copy writes its own rights to a file and exits.
        Some("open_window_test") => (
            match imp::launch_unelevated(REPORT_ARG) {
                Ok(()) => serde_json::json!({ "ok": true }),
                Err(error) => serde_json::json!({ "ok": false, "err": error }),
            },
            false,
        ),
        Some("quit") => (serde_json::json!({ "ok": true }), true),
        _ => (
            serde_json::json!({ "ok": false, "err": "unknown_command" }),
            false,
        ),
    };
    (finish(body, id), quit)
}

/// The program on the other side of the pipe, for the log.
struct Requester {
    pid: u32,
    image: String,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// The log line for a request that changes the system, `None` for one that
/// only reads. `from`: the code of the window that asked (its session),
/// so a window can tell the changes it did not ask for.
fn audit_line(request: &str, reply: &str, client: &Requester, unix_ms: u64) -> Option<String> {
    let request = serde_json::from_str::<serde_json::Value>(request).ok()?;
    let reply = serde_json::from_str::<serde_json::Value>(reply).unwrap_or_default();
    let kind = request.get("kind")?.as_str()?;
    let what: serde_json::Value = match kind {
        // Only ids of the catalog: anything else changed nothing.
        "apply_tweak" | "restore_tweak" => {
            let id = request.get("tweak_id")?.as_str()?;
            admin_tweak(id)?;
            id.into()
        }
        // Only the items the resident does, as in `answer`.
        "cleanup_run" => request
            .get("items")
            .and_then(|items| items.as_array())
            .into_iter()
            .flatten()
            .filter_map(|key| CleanupItem::from_key(key.as_str()?))
            .filter(|item| item.needs_admin())
            .map(|item| item.key())
            .collect::<Vec<_>>()
            .into(),
        "devices_remove" => request
            .get("ids")
            .and_then(|ids| ids.as_array())
            .map_or(0, Vec::len)
            .into(),
        _ => return None,
    };
    let text = |value: Option<&serde_json::Value>| {
        value
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect::<String>()
    };
    Some(
        serde_json::json!({
            "unix_ms": unix_ms,
            "kind": kind,
            "what": what,
            "ok": reply["ok"].as_bool() == Some(true),
            "err": reply.get("err"),
            "from": text(request.get("from")),
            "client_pid": client.pid,
            "client": client.image,
        })
        .to_string(),
    )
}

fn finish(mut body: serde_json::Value, id: u64) -> String {
    body["v"] = 1.into();
    body["id"] = id.into();
    body.to_string()
}

/// While a request runs, the resident writes a beat line this often: the
/// window knows it still works, and on what.
pub const BEAT: Duration = Duration::from_secs(10);

/// Beats missed in a row before the window counts the resident as stuck:
/// 30 seconds without a sign of life (the author's rule of 9/12/2026).
pub const MISSED_BEATS: u32 = 3;

/// The item the running request is on, for the beats.
static WORKING_ON: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);

fn working_on(item: Option<&'static str>) {
    if let Ok(mut now) = WORKING_ON.lock() {
        *now = item;
    }
}

/// The line that says "still working on request `id`".
fn beat(id: u64) -> String {
    let item = WORKING_ON.lock().ok().and_then(|now| *now);
    finish(serde_json::json!({ "working": true, "item": item }), id)
}

/// Runs the resident until `quit` or until its window goes away. Returns the
/// process exit code. `replace`: the stuck resident this one takes over from
/// (the window's "Try again"); it is ended first.
pub fn serve(user_sid: &str, token: &str, parent: u32, replace: Option<u32>) -> i32 {
    let Ok(own) = imp::current_sid() else {
        return 1;
    };
    if !own.eq_ignore_ascii_case(user_sid) {
        return WRONG_USER;
    }
    if !valid_token(token) || !may_serve(token, imp::is_elevated()) {
        return 1;
    }
    // The window that started it goes away (even while Windows' request is
    // still open, before any connection): the resident goes too. One the
    // task started (0: no window behind it) serves one connection and ends
    // with it.
    if parent != 0 {
        imp::exit_with(parent);
    }
    // Only another copy of this program, never the window: the resident
    // can't be made to end anything else.
    if let Some(old) = replace
        && old != parent
        && old != std::process::id()
    {
        imp::end_resident(old, parent);
    }
    // Nobody connects in time: the window gave up on this resident.
    let connected = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = connected.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CLIENT_WITHIN);
        if !seen.load(std::sync::atomic::Ordering::Relaxed) {
            std::process::exit(0);
        }
    });
    let Ok((pipe, client_pid)) = imp::accept(&own, token) else {
        return 2;
    };
    connected.store(true, std::sync::atomic::Ordering::Relaxed);
    let client = Requester {
        pid: client_pid,
        image: imp::image_of(client_pid).unwrap_or_default(),
    };
    // The work runs on a thread of its own, so this one can write the beats.
    let (jobs, inbox) = std::sync::mpsc::channel::<(u64, String)>();
    let (done, answers) = std::sync::mpsc::channel::<(String, bool)>();
    let worker_sid = own.clone();
    std::thread::spawn(move || {
        let kit = crate::recovery::kit_dir();
        let admin_rights = imp::is_elevated();
        let mut recover = admin_rights;
        if recover {
            crate::services::keep_journal(&kit);
        }
        let mut admin = AdminTweaks::new(&worker_sid, kit);
        for (id, request) in inbox {
            // Services an earlier resident stopped and left stopped (it was
            // ended mid-cleanup) run again before any work, but after the
            // `hello` the window waits for when it starts this one.
            let kind = serde_json::from_str::<serde_json::Value>(&request)
                .ok()
                .and_then(|asked| asked["kind"].as_str().map(str::to_string));
            if recover && kind.as_deref() != Some("hello") {
                recover = false;
                working_on(Some("services"));
                // Those that fail stay in the journal for the next resident.
                let _ = crate::services::recover(crate::cleanup::stops_service);
                working_on(None);
            }
            let reply = answer(id, &request, &mut admin);
            // Every change made with the administrator goes in the log only
            // administrators write (afla_system::recovery::ADMIN_LOG).
            if admin_rights
                && let Some(line) = audit_line(&request, &reply.0, &client, now_ms())
            {
                let _ = crate::recovery::append_admin_log(&admin.kit_dir, &line);
            }
            if done.send(reply).is_err() {
                break;
            }
        }
    });
    let mut reader = BufReader::new(&pipe);
    let mut writer = &pipe;
    let mut line = String::new();
    let mut id = 0u64;
    while reader.read_line(&mut line).is_ok_and(|read| read > 0) {
        id += 1;
        if jobs.send((id, line.trim_end().to_string())).is_err() {
            return 1;
        }
        line.clear();
        let (reply, quit) = loop {
            match answers.recv_timeout(BEAT) {
                Ok(answer) => break answer,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    // The window went away: the work still ends properly
                    // (services started again) before the resident exits.
                    if writeln!(writer, "{}", beat(id)).is_err() {
                        let _ = answers.recv();
                        return 0;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return 1,
            }
        };
        if writeln!(writer, "{reply}").is_err() || quit {
            break;
        }
    }
    // `quit`, or the window went away (closed or crashed).
    0
}

/// Why a resident could not be started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartError {
    /// The user answered "No" to Windows' request for the administrator.
    Cancelled,
    /// The resident runs as another account than the window (TRD §4.2): a
    /// standard account where someone typed an administrator's password.
    WrongUser,
    /// Anything else, with the technical message.
    Failed(String),
}

/// A resident just started, connected and checked.
pub struct Started {
    pub client: Client,
    pub pid: u32,
    pub admin: bool,
}

/// How long a started resident has to answer, counted after Windows' request
/// for the administrator has been answered.
const ANSWER_WITHIN: Duration = Duration::from_secs(10);

/// A resident nobody connects to within this time exits by itself.
const FIRST_CLIENT_WITHIN: Duration = Duration::from_secs(30);

/// A new random part for a pipe's name: each resident gets its own pipe, so a
/// program that knows the user's SID can't create the pipe first and wait.
pub fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |time| time.as_nanos()),
        );
        hasher.finish()
    };
    format!("{:016x}{:016x}", part(), part())
}

fn valid_token(token: &str) -> bool {
    token.len() == 32 && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The task's fixed pipe is served only with the administrator's rights: a
/// copy started without them can't take it first and keep the task's
/// resident out. Pipe names ignore case, so the token does too.
fn may_serve(token: &str, elevated: bool) -> bool {
    elevated || !token.eq_ignore_ascii_case(crate::protected::TASK_TOKEN)
}

/// Whether the resident that said `hello` runs as administrator. On the
/// task's pipe anything else is sent away, and Windows asks instead.
fn hello_is_admin(hello: &serde_json::Value) -> bool {
    hello["admin"].as_bool() == Some(true)
}

/// The arguments that start a resident for this window; `replace`: the
/// stuck resident it ends first.
pub fn resident_args(sid: &str, token: &str, replace: Option<u32>) -> String {
    let mut args = format!(
        "--resident --user-sid {sid} --pipe {token} --parent-pid {}",
        std::process::id()
    );
    if let Some(old) = replace {
        args.push_str(&format!(" --replace {old}"));
    }
    args
}

/// Starts a resident for this user (as administrator if asked: Windows asks
/// the user) and waits for its `hello`. Blocks: never call it on the UI thread.
/// `replace`: a stuck resident of this window, which the new one ends.
pub fn start(sid: &str, admin: bool, replace: Option<u32>) -> Result<Started, StartError> {
    // The protected copy, when the user turned it on: no request from
    // Windows. Anything wrong with it falls back on the request.
    if admin && replace.is_none() && crate::protected::task_exists() {
        match start_by_task(sid) {
            Ok(started) => return Ok(started),
            Err(StartError::Cancelled) => return Err(StartError::Cancelled),
            Err(_) => {}
        }
    }
    let token = new_token();
    let process = imp::launch(&resident_args(sid, &token, replace), admin)?;
    let pid = process.pid();
    let since = Instant::now();
    loop {
        if let Some(code) = process.exit_code() {
            return Err(if code == WRONG_USER as u32 {
                StartError::WrongUser
            } else {
                StartError::Failed(format!("resident exited with code {code}"))
            });
        }
        if let Ok(mut client) = Client::connect(sid, &token)
            && let Ok(hello) = client.request("hello")
            // Only the resident just started counts.
            && hello["pid"].as_u64() == Some(u64::from(pid))
        {
            if hello["version"].as_str() != Some(env!("CARGO_PKG_VERSION")) {
                let _ = client.request("quit");
                return Err(StartError::Failed("resident of another version".into()));
            }
            let admin = hello["admin"].as_bool() == Some(true);
            return Ok(Started { client, pid, admin });
        }
        if since.elapsed() > ANSWER_WITHIN {
            return Err(StartError::Failed(format!(
                "no answer in {} s",
                ANSWER_WITHIN.as_secs()
            )));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Starts the resident through the protected copy's task. After an update
/// the copy is no longer this program: it is copied again first, and that
/// is the one time Windows asks.
fn start_by_task(sid: &str) -> Result<Started, StartError> {
    if !crate::protected::copy_matches() {
        match crate::protected::run_elevated(true, sid) {
            Ok(true) => {}
            Ok(false) => return Err(StartError::Cancelled),
            Err(error) => return Err(StartError::Failed(error)),
        }
    }
    crate::protected::run_task().map_err(StartError::Failed)?;
    let since = Instant::now();
    let mut asked_again = false;
    loop {
        // The resident of the mode just left may still be ending: the Task
        // Scheduler drops a start while it runs, so it is asked once more.
        if !asked_again && since.elapsed() > Duration::from_millis(1500) {
            asked_again = true;
            let _ = crate::protected::run_task();
        }
        // `connect` hangs up on a pipe that is not served by this program.
        if let Ok(mut client) = Client::connect(sid, crate::protected::TASK_TOKEN)
            && let Ok(hello) = client.request("hello")
        {
            if hello["version"].as_str() != Some(env!("CARGO_PKG_VERSION")) {
                let _ = client.request("quit");
                return Err(StartError::Failed("resident of another version".into()));
            }
            // A copy without the administrator's rights on the task's pipe:
            // `start` falls back on Windows' request.
            if !hello_is_admin(&hello) {
                let _ = client.request("quit");
                return Err(StartError::Failed(
                    "the task's resident runs without the administrator".into(),
                ));
            }
            let pid = hello["pid"].as_u64().unwrap_or(0) as u32;
            return Ok(Started {
                client,
                pid,
                admin: true,
            });
        }
        if since.elapsed() > ANSWER_WITHIN {
            return Err(StartError::Failed(format!(
                "the task's resident gave no answer in {} s",
                ANSWER_WITHIN.as_secs()
            )));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The longest one request may run even with beats coming: the beats come
/// from the resident's main thread, so a call stuck inside Windows would beat
/// for ever. No cleanup or removal comes near it.
pub const WORK_WITHIN: Duration = Duration::from_secs(15 * 60);

/// The window's side of the pipe.
pub struct Client {
    pipe: std::fs::File,
    /// Bytes read past the end of the last answer.
    pending: Vec<u8>,
}

impl Client {
    /// Connects to the user's resident; fails at once if it is not there, or if
    /// the program on the other side is not this same file.
    pub fn connect(sid: &str, token: &str) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(pipe_name(sid, token))?;
        if !imp::server_is_us(&file) {
            return Err(std::io::Error::other("pipe served by another program"));
        }
        Ok(Self {
            pipe: file,
            pending: Vec::new(),
        })
    }

    /// Sends one request and waits for its answer (see `request_watching`).
    pub fn request(&mut self, kind: &str) -> std::io::Result<serde_json::Value> {
        self.request_with(kind, serde_json::json!({}))
    }

    /// Sends one request with extra fields (such as `tweak_id`) and waits for
    /// its answer (see `request_watching`).
    pub fn request_with(
        &mut self,
        kind: &str,
        fields: serde_json::Value,
    ) -> std::io::Result<serde_json::Value> {
        self.request_watching(kind, fields, |_| {})
    }

    /// Sends one request and waits for its answer as long as the resident
    /// shows it still works: each beat goes to `on_beat` (with the item it is
    /// on). `MISSED_BEATS` beats missed in a row, or a request longer than
    /// `WORK_WITHIN`, and it fails as `TimedOut`: the resident is stuck, and
    /// the connection must be dropped (a late answer would be read as the
    /// next request's).
    pub fn request_watching(
        &mut self,
        kind: &str,
        mut fields: serde_json::Value,
        mut on_beat: impl FnMut(&serde_json::Value),
    ) -> std::io::Result<serde_json::Value> {
        fields["v"] = 1.into();
        fields["kind"] = kind.into();
        let line = fields.to_string();
        writeln!(self.pipe, "{line}")?;
        self.await_answer(BEAT, &mut on_beat)
    }

    /// Reads beats until the answer comes (see `request_watching`).
    fn await_answer(
        &mut self,
        beat: Duration,
        on_beat: &mut impl FnMut(&serde_json::Value),
    ) -> std::io::Result<serde_json::Value> {
        let since = Instant::now();
        let mut missed = 0;
        loop {
            let reply = match self.read_reply(beat) {
                Ok(reply) => reply,
                Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
                    missed += 1;
                    if missed >= MISSED_BEATS {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::TimedOut,
                            format!(
                                "no sign of life within {} s",
                                (beat * MISSED_BEATS).as_secs()
                            ),
                        ));
                    }
                    continue;
                }
                Err(error) => return Err(error),
            };
            let reply: serde_json::Value =
                serde_json::from_slice(&reply).map_err(std::io::Error::other)?;
            if reply["working"].as_bool() != Some(true) {
                return Ok(reply);
            }
            missed = 0;
            on_beat(&reply);
            if since.elapsed() > WORK_WITHIN {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!("still working after {} minutes", WORK_WITHIN.as_secs() / 60),
                ));
            }
        }
    }

    /// Reads one line. A blocking read could wait forever on a stuck
    /// resident, so it reads only the bytes already there, checking every 2 ms.
    fn read_reply(&mut self, within: Duration) -> std::io::Result<Vec<u8>> {
        use std::io::Read;
        let since = Instant::now();
        loop {
            if let Some(end) = self.pending.iter().position(|&b| b == b'\n') {
                let rest = self.pending.split_off(end + 1);
                return Ok(std::mem::replace(&mut self.pending, rest));
            }
            let waiting = imp::bytes_waiting(&self.pipe)? as usize;
            if waiting > 0 {
                let start = self.pending.len();
                self.pending.resize(start + waiting, 0);
                let read = self.pipe.read(&mut self.pending[start..])?;
                self.pending.truncate(start + read);
                continue;
            }
            if since.elapsed() > within {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!("no answer within {} s", within.as_secs()),
                ));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

pub use imp::{current_sid, is_admin_account, is_elevated, launch};

#[cfg(windows)]
mod imp {
    use std::fs::File;
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::Foundation::{
        CloseHandle, ERROR_CANCELLED, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree, STILL_ACTIVE,
    };
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows::Win32::Security::{
        GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_ELEVATION,
        TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser,
    };
    use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId,
        GetNamedPipeServerProcessId, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
        PIPE_TYPE_BYTE, PIPE_WAIT, PeekNamedPipe,
    };
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetExitCodeProcess, GetProcessHandleCount, GetProcessId,
        GetProcessTimes, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    fn token_info<T>(
        class: windows::Win32::Security::TOKEN_INFORMATION_CLASS,
    ) -> Result<Vec<u8>, String> {
        // SAFETY: the token handle is closed below; the buffer is sized by the first call.
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
                .map_err(|error| error.to_string())?;
            let mut needed = 0u32;
            let _ = GetTokenInformation(token, class, None, 0, &mut needed);
            let mut buffer = vec![0u8; (needed as usize).max(std::mem::size_of::<T>())];
            let result = GetTokenInformation(
                token,
                class,
                Some(buffer.as_mut_ptr().cast()),
                buffer.len() as u32,
                &mut needed,
            );
            let _ = CloseHandle(token);
            result.map_err(|error| error.to_string())?;
            Ok(buffer)
        }
    }

    /// The SID of the account this process runs as, as text (S-1-5-21-...).
    pub fn current_sid() -> Result<String, String> {
        let buffer = token_info::<TOKEN_USER>(TokenUser)?;
        // SAFETY: the buffer holds a TOKEN_USER; the string is freed with LocalFree.
        unsafe {
            let user = &*(buffer.as_ptr() as *const TOKEN_USER);
            let mut text = PWSTR::null();
            ConvertSidToStringSidW(user.User.Sid, &mut text).map_err(|error| error.to_string())?;
            let sid = text.to_string().map_err(|error| error.to_string());
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            sid
        }
    }

    /// Whether this account can get the administrator's rights for itself (TRD
    /// §4.1): an administrator with UAC, or already elevated. A standard account
    /// would get them only with another account's password: never asked.
    pub fn is_admin_account() -> bool {
        use windows::Win32::Security::{
            CheckTokenMembership, CreateWellKnownSid, PSID, TOKEN_ELEVATION_TYPE,
            TokenElevationType, TokenElevationTypeDefault, WinBuiltinAdministratorsSid,
        };
        let kind = token_info::<TOKEN_ELEVATION_TYPE>(TokenElevationType)
            // SAFETY: the buffer holds a TOKEN_ELEVATION_TYPE.
            .map(|buffer| unsafe {
                std::ptr::read_unaligned(buffer.as_ptr() as *const TOKEN_ELEVATION_TYPE)
            });
        match kind {
            Ok(kind) if kind != TokenElevationTypeDefault => true,
            // No split token: UAC off, or the built-in Administrator. Membership decides.
            _ => {
                let mut sid = [0u8; 68];
                let mut size = sid.len() as u32;
                let psid = PSID(sid.as_mut_ptr().cast());
                let mut member = false.into();
                // SAFETY: the SID buffer is sized for any well-known SID.
                unsafe {
                    CreateWellKnownSid(WinBuiltinAdministratorsSid, None, Some(psid), &mut size)
                        .is_ok()
                        && CheckTokenMembership(None, psid, &mut member).is_ok()
                        && member.as_bool()
                }
            }
        }
    }

    /// Whether this process has the administrator's rights.
    pub fn is_elevated() -> bool {
        token_info::<TOKEN_ELEVATION>(TokenElevation)
            // SAFETY: the buffer holds a TOKEN_ELEVATION.
            .map(|buffer| unsafe {
                std::ptr::read_unaligned(buffer.as_ptr() as *const TOKEN_ELEVATION).TokenIsElevated
                    != 0
            })
            .unwrap_or(false)
    }

    pub fn image_of(pid: u32) -> Option<String> {
        // SAFETY: the process handle is closed before returning.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 1024];
            let mut size = buffer.len() as u32;
            let result = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut size,
            );
            let _ = CloseHandle(process);
            result.ok()?;
            Some(String::from_utf16_lossy(&buffer[..size as usize]))
        }
    }

    /// The server of a pipe the window opens: this same program file, or the
    /// protected copy in Program Files (only administrators write there) when
    /// its bytes are this program's. A byte-for-byte copy anywhere else could
    /// be run by any program next to a planted DLL, so it does not count.
    fn is_trusted_server(pid: u32) -> bool {
        image_of(pid).is_some_and(|image| {
            is_own_path(&image)
                || (is_protected_copy(&image)
                    && std::env::current_exe().is_ok_and(|own| {
                        crate::protected::same_file(&own, std::path::Path::new(&image))
                    }))
        })
    }

    /// A client of a resident's pipe: this same program file; for the
    /// protected copy's resident also the window, whose file in the user's
    /// folder has the same bytes (the risk the setting's text describes).
    fn is_trusted_client(pid: u32) -> bool {
        image_of(pid).is_some_and(|image| {
            is_own_path(&image)
                || std::env::current_exe().is_ok_and(|own| {
                    is_protected_copy(&own.to_string_lossy())
                        && crate::protected::same_file(&own, std::path::Path::new(&image))
                })
        })
    }

    fn is_own_path(image: &str) -> bool {
        std::env::current_exe().is_ok_and(|own| image.eq_ignore_ascii_case(&own.to_string_lossy()))
    }

    fn is_protected_copy(image: &str) -> bool {
        crate::protected::copy_path()
            .is_some_and(|copy| image.eq_ignore_ascii_case(&copy.to_string_lossy()))
    }

    /// The image of an open process.
    ///
    /// # Safety
    /// `process` is an open handle with query rights.
    unsafe fn image_of_handle(process: HANDLE) -> Option<String> {
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        // SAFETY: the buffer and size live until the call returns.
        unsafe {
            QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut size,
            )
        }
        .ok()?;
        Some(String::from_utf16_lossy(&buffer[..size as usize]))
    }

    /// The process that started `pid`, from a snapshot of the processes.
    fn parent_of(pid: u32) -> Option<u32> {
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };
        // SAFETY: the snapshot is closed before returning; the entry lives
        // for the calls.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut found = None;
            let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
            while more {
                if entry.th32ProcessID == pid {
                    found = Some(entry.th32ParentProcessID);
                    break;
                }
                more = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
            found
        }
    }

    /// Whether the process serving this pipe is this same program file.
    /// Bytes waiting to be read on the pipe, without waiting for any.
    pub fn bytes_waiting(pipe: &File) -> std::io::Result<u32> {
        use std::os::windows::io::AsRawHandle;
        let mut available = 0u32;
        // SAFETY: the handle belongs to `pipe`, alive for the call; no buffer is read.
        unsafe {
            PeekNamedPipe(
                HANDLE(pipe.as_raw_handle()),
                None,
                0,
                None,
                Some(&mut available),
                None,
            )
        }
        .map_err(std::io::Error::other)?;
        Ok(available)
    }

    pub fn server_is_us(pipe: &File) -> bool {
        use std::os::windows::io::AsRawHandle;
        let mut pid = 0u32;
        // SAFETY: the handle belongs to `pipe`, alive for the call.
        let known = unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut pid) };
        known.is_ok() && is_trusted_server(pid)
    }

    /// Waits for the next client on the user's pipe. Hangs up on any client whose
    /// program is not this same file, and waits again.
    /// Also gives the client's process id.
    pub fn accept(sid: &str, token: &str) -> Result<(File, u32), String> {
        use windows::Win32::Storage::FileSystem::FILE_FLAG_FIRST_PIPE_INSTANCE;
        // Full access for the user and SYSTEM only; P: no inherited entries.
        // Medium integrity label: an elevated resident's pipe would otherwise be
        // labeled High, and the window (medium) could not write to it.
        let sddl = HSTRING::from(format!("D:P(A;;GA;;;{sid})(A;;GA;;;SY)S:(ML;;NW;;;ME)"));
        loop {
            // SAFETY: the descriptor is freed with LocalFree; the pipe handle is
            // either given to a File (which closes it) or closed here.
            unsafe {
                let mut descriptor = PSECURITY_DESCRIPTOR::default();
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    &sddl,
                    SDDL_REVISION_1,
                    &mut descriptor,
                    None,
                )
                .map_err(|error| error.to_string())?;
                let attributes = SECURITY_ATTRIBUTES {
                    nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: descriptor.0,
                    bInheritHandle: false.into(),
                };
                let pipe = CreateNamedPipeW(
                    &HSTRING::from(super::pipe_name(sid, token)),
                    // Fails if anyone else already created this name.
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    1,
                    4096,
                    4096,
                    0,
                    Some(&attributes),
                );
                let _ = LocalFree(Some(HLOCAL(descriptor.0)));
                if pipe.is_invalid() {
                    return Err(windows::core::Error::from_thread().to_string());
                }
                if let Err(error) = ConnectNamedPipe(pipe, None)
                    && error.code() != ERROR_PIPE_CONNECTED.to_hresult()
                {
                    let _ = CloseHandle(pipe);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    continue;
                }
                let mut pid = 0u32;
                let same =
                    GetNamedPipeClientProcessId(pipe, &mut pid).is_ok() && is_trusted_client(pid);
                if !same {
                    let _ = CloseHandle(pipe);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    continue;
                }
                return Ok((File::from_raw_handle(pipe.0), pid));
            }
        }
    }

    /// Ends a stuck resident of this window and waits (at most 5 s) until it
    /// is gone. Only a copy of this same program file started by the same
    /// window (`parent`); anything else, or a process it has no rights on (an
    /// elevated resident, from Base), stays. The checks are made through the
    /// open handle: its number can't pass to another process meanwhile.
    pub fn end_resident(pid: u32, parent: u32) {
        use windows::Win32::System::Threading::{
            PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
        };
        let access = PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        // SAFETY: the handle is closed before returning.
        unsafe {
            let Ok(process) = OpenProcess(access, false, pid) else {
                return;
            };
            // The task's resident has the Task Scheduler as parent: the
            // protected copy is recognized by its path, which only
            // administrators can write.
            let ours = image_of_handle(process).is_some_and(|image| {
                (is_own_path(&image) && parent_of(pid) == Some(parent)) || is_protected_copy(&image)
            });
            if ours && TerminateProcess(process, 1).is_ok() {
                WaitForSingleObject(process, 5_000);
            }
            let _ = CloseHandle(process);
        }
    }

    /// Ends this process when the process `parent` ends (or at once if it
    /// can't be watched).
    pub fn exit_with(parent: u32) {
        use windows::Win32::System::Threading::{
            INFINITE, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };
        // SAFETY: the handle is only waited on, then the process exits.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, parent) };
        let Ok(handle) = handle else {
            std::process::exit(0);
        };
        let handle = handle.0 as usize;
        std::thread::spawn(move || {
            // SAFETY: the handle stays open for the life of the process.
            unsafe { WaitForSingleObject(HANDLE(handle as *mut _), INFINITE) };
            std::process::exit(0);
        });
    }

    /// The resident's own weight: memory, CPU time and handles.
    pub fn stats() -> serde_json::Value {
        // SAFETY: plain queries on the current process.
        unsafe {
            let process = GetCurrentProcess();
            let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
            let _ = GetProcessMemoryInfo(
                process,
                &mut memory as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            );
            let (mut created, mut exited, mut kernel, mut user) = Default::default();
            let _ = GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user);
            let ticks = |time: windows::Win32::Foundation::FILETIME| {
                ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
            };
            let mut handles = 0u32;
            let _ = GetProcessHandleCount(process, &mut handles);
            serde_json::json!({
                "ok": true,
                "private_bytes": memory.PrivateUsage,
                "working_set_bytes": memory.WorkingSetSize,
                "cpu_ms": (ticks(kernel) + ticks(user)) / 10_000,
                "handles": handles,
            })
        }
    }

    /// Starts this same program with `parameters` as the desktop shell's user,
    /// so without the administrator even from an elevated process: asks Explorer
    /// (`IShellWindows` > desktop view > `IShellDispatch2::ShellExecute`) to start it.
    pub fn launch_unelevated(parameters: &str) -> Result<(), String> {
        use std::mem::ManuallyDrop;
        use windows::Win32::System::Com::{
            CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            IDispatch, IServiceProvider,
        };
        use windows::Win32::System::Variant::{VARIANT, VT_BSTR, VariantClear};
        use windows::Win32::UI::Shell::{
            IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellWindows,
            SID_STopLevelBrowser, SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellWindows,
        };
        use windows::core::{BSTR, Interface};

        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let text = |error: windows::core::Error| error.to_string();
        // SAFETY: COM calls on this thread; the VARIANT holding a BSTR is cleared below.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let shell_windows: IShellWindows =
                CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).map_err(text)?;
            let empty = VARIANT::default();
            let mut hwnd = 0i32;
            let desktop = shell_windows
                .FindWindowSW(&empty, &empty, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)
                .map_err(text)?;
            let provider: IServiceProvider = desktop.cast().map_err(text)?;
            let browser: IShellBrowser =
                provider.QueryService(&SID_STopLevelBrowser).map_err(text)?;
            let view = browser.QueryActiveShellView().map_err(text)?;
            let background: IDispatch = view.GetItemObject(SVGIO_BACKGROUND).map_err(text)?;
            let folder_view: IShellFolderViewDual = background.cast().map_err(text)?;
            let shell: IShellDispatch2 = folder_view
                .Application()
                .map_err(text)?
                .cast()
                .map_err(text)?;
            let mut args = VARIANT::default();
            (*args.Anonymous.Anonymous).vt = VT_BSTR;
            (*args.Anonymous.Anonymous).Anonymous.bstrVal =
                ManuallyDrop::new(BSTR::from(parameters));
            let result = shell.ShellExecute(
                &BSTR::from(exe.to_string_lossy().as_ref()),
                &args,
                &empty,
                &empty,
                &empty,
            );
            let _ = VariantClear(&mut args);
            result.map_err(text)
        }
    }

    /// A started process; its handle is closed when this is dropped.
    pub struct Process(HANDLE);

    impl Process {
        pub fn pid(&self) -> u32 {
            // SAFETY: the handle is open until drop.
            unsafe { GetProcessId(self.0) }
        }

        /// The exit code once the process has ended, None while it runs.
        pub fn exit_code(&self) -> Option<u32> {
            let mut code = 0u32;
            // SAFETY: the handle is open until drop.
            unsafe { GetExitCodeProcess(self.0, &mut code) }.ok()?;
            (code != STILL_ACTIVE.0 as u32).then_some(code)
        }
    }

    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: the handle came from ShellExecuteExW and is closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// Starts this same program with `parameters`, as administrator if asked
    /// (Windows asks the user).
    pub fn launch(parameters: &str, admin: bool) -> Result<Process, super::StartError> {
        use super::StartError;
        let exe = std::env::current_exe().map_err(|error| StartError::Failed(error.to_string()))?;
        let file = HSTRING::from(exe.as_os_str());
        let parameters = HSTRING::from(parameters);
        let verb = HSTRING::from(if admin { "runas" } else { "open" });
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(parameters.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        // SAFETY: the strings outlive the call; the process handle goes to Process.
        unsafe { ShellExecuteExW(&mut info) }.map_err(|error| {
            if error.code() == ERROR_CANCELLED.to_hresult() {
                StartError::Cancelled
            } else {
                StartError::Failed(error.to_string())
            }
        })?;
        if info.hProcess.is_invalid() {
            return Err(StartError::Failed(
                "no handle to the started process".into(),
            ));
        }
        Ok(Process(info.hProcess))
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn current_sid() -> Result<String, String> {
        Err("Windows only".into())
    }
    pub fn is_elevated() -> bool {
        false
    }
    pub fn is_admin_account() -> bool {
        false
    }
    pub fn image_of(_pid: u32) -> Option<String> {
        None
    }
    pub fn accept(_sid: &str, _token: &str) -> Result<(std::fs::File, u32), String> {
        Err("Windows only".into())
    }
    pub fn exit_with(_parent: u32) {}
    pub fn end_resident(_pid: u32, _parent: u32) {}
    pub fn stats() -> serde_json::Value {
        serde_json::json!({ "ok": false })
    }
    pub struct Process;
    impl Process {
        pub fn pid(&self) -> u32 {
            0
        }
        pub fn exit_code(&self) -> Option<u32> {
            Some(1)
        }
    }
    pub fn server_is_us(_pipe: &std::fs::File) -> bool {
        false
    }
    pub fn bytes_waiting(_pipe: &std::fs::File) -> std::io::Result<u32> {
        Err(std::io::Error::other("Windows only"))
    }
    pub fn launch(_parameters: &str, _admin: bool) -> Result<Process, super::StartError> {
        Err(super::StartError::Failed("Windows only".into()))
    }
    pub fn launch_unelevated(_parameters: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
}

#[cfg(test)]
mod audit_tests {
    use super::{Requester, audit_line};

    fn line(request: &str, reply: &str) -> Option<serde_json::Value> {
        let client = Requester {
            pid: 7,
            image: r"C:\x\afla-tweaks.exe".into(),
        };
        audit_line(request, reply, &client, 1).map(|line| serde_json::from_str(&line).unwrap())
    }

    #[test]
    fn only_changes_are_logged() {
        assert!(line(r#"{"kind":"tweak_state","tweak_id":"long_paths"}"#, "{}").is_none());
        assert!(line(r#"{"kind":"cleanup_scan","items":[]}"#, "{}").is_none());
        assert!(line(r#"{"kind":"ping"}"#, "{}").is_none());
        // An id outside the catalog changed nothing.
        assert!(line(r#"{"kind":"apply_tweak","tweak_id":"nope"}"#, "{}").is_none());
    }

    #[test]
    fn a_change_keeps_who_asked_and_how_it_went() {
        let logged = line(
            r#"{"kind":"apply_tweak","tweak_id":"long_paths","from":"abc"}"#,
            r#"{"ok":true,"applied":true}"#,
        )
        .unwrap();
        assert_eq!(logged["what"], "long_paths");
        assert_eq!(logged["ok"], true);
        assert_eq!(logged["from"], "abc");
        assert_eq!(logged["client_pid"], 7);
        let cleanup = line(
            r#"{"kind":"cleanup_run","items":["dns_cache","bogus"]}"#,
            r#"{"ok":false,"err":"x"}"#,
        )
        .unwrap();
        assert_eq!(cleanup["ok"], false);
        assert_eq!(cleanup["from"], "");
        assert!(!cleanup["what"].to_string().contains("bogus"));
    }
}

#[cfg(test)]
mod task_tests {
    use super::{hello_is_admin, may_serve, new_token};
    use crate::protected::TASK_TOKEN;
    use serde_json::json;

    #[test]
    fn the_task_pipe_needs_the_administrator() {
        assert!(!may_serve(TASK_TOKEN, false));
        assert!(!may_serve(&TASK_TOKEN.to_uppercase(), false));
        assert!(may_serve(TASK_TOKEN, true));
        // A window's own resident, with or without the administrator.
        assert!(may_serve(&new_token(), false));
        assert!(may_serve(&new_token(), true));
    }

    #[test]
    fn only_an_elevated_hello_is_the_task() {
        assert!(hello_is_admin(&json!({ "admin": true, "pid": 7 })));
        assert!(!hello_is_admin(&json!({ "admin": false, "pid": 7 })));
        assert!(!hello_is_admin(&json!({ "pid": 7 })));
        assert!(!hello_is_admin(&json!({ "admin": "true" })));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::Client;
    use std::io::Write;
    use std::time::{Duration, Instant};

    fn client_and_writer() -> (Client, std::io::PipeWriter) {
        let (reader, writer) = std::io::pipe().unwrap();
        let pipe = std::fs::File::from(std::os::windows::io::OwnedHandle::from(reader));
        (
            Client {
                pipe,
                pending: Vec::new(),
            },
            writer,
        )
    }

    #[test]
    fn a_silent_resident_times_out() {
        let (mut client, mut writer) = client_and_writer();
        writer.write_all(b"{\"half\":").unwrap();
        let since = Instant::now();
        let error = client.read_reply(Duration::from_millis(100)).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        assert!(since.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn answers_are_read_one_line_at_a_time() {
        let (mut client, mut writer) = client_and_writer();
        writer.write_all(b"{\"a\":1}\n{\"b\":2}\n").unwrap();
        let within = Duration::from_secs(1);
        assert_eq!(client.read_reply(within).unwrap(), b"{\"a\":1}\n");
        assert_eq!(client.read_reply(within).unwrap(), b"{\"b\":2}\n");
    }

    #[test]
    fn beats_keep_a_working_resident_waited_for() {
        let (mut client, mut writer) = client_and_writer();
        let beat = Duration::from_millis(60);
        let writing = std::thread::spawn(move || {
            // Five beats, each closer than a beat apart: 300 ms in all, longer
            // than the three beats of silence that would mean stuck.
            for _ in 0..5 {
                std::thread::sleep(Duration::from_millis(40));
                writer
                    .write_all(b"{\"working\":true,\"item\":\"update_cache\"}\n")
                    .unwrap();
            }
            writer.write_all(b"{\"ok\":true}\n").unwrap();
            writer
        });
        let mut items = Vec::new();
        let answer = client
            .await_answer(beat, &mut |beat: &super::serde_json::Value| {
                items.push(beat["item"].as_str().unwrap_or_default().to_string());
            })
            .unwrap();
        drop(writing.join());
        assert_eq!(answer["ok"], true);
        assert_eq!(items, vec!["update_cache"; 5]);
    }

    #[test]
    fn a_resident_silent_for_three_beats_is_stuck() {
        let (mut client, _writer) = client_and_writer();
        let beat = Duration::from_millis(50);
        let since = Instant::now();
        let error = client.await_answer(beat, &mut |_| {}).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        // Not after one or two missed beats: after the third.
        assert!(since.elapsed() >= beat * super::MISSED_BEATS);
        assert!(since.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn only_a_copy_of_this_program_is_ended() {
        let mut other = std::process::Command::new("ping")
            .args(["-n", "5", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        super::imp::end_resident(other.id(), std::process::id());
        let still_running = other.try_wait().unwrap().is_none();
        let _ = other.kill();
        assert!(still_running);
    }
}
