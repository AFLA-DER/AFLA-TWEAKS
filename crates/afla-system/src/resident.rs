//! The resident process and its pipe. The resident has no window and no GPUI.
//!
//! [`serve_tray`] shows the icon by the clock and serves one pipe per user and
//! Windows session, in Base and Pro alike, with one JSON line per request. The
//! pipe's DACL lets in only the user's SID and SYSTEM, and the resident hangs up
//! on any client whose program is not its own file.
//! - Every connection has a thread of its own. Control requests (`hello`,
//!   `subscribe`, `exit` and the others of `is_control_kind`) are answered
//!   there at once; administrator work runs one job at a time on the worker
//!   thread, with beats while it runs.
//! - A window's events connection only gets pushes: the menu, the window, the end.
//! - The resident stays while its icon is shown, and ends with `exit`, `quit`
//!   or the end of the Windows session.
//!
//! The older resident of one window, with a pipe of its own per window
//! ([`serve`] and [`start`]), stays until every caller has moved to the new one.

use crate::admin_tweaks::{AdminError, AdminTweaks, admin_tweak};
use crate::processes::ProcessError;
use afla_core::cleanup::{CleanupItem, CleanupReport, CleanupRules};
use afla_core::driver_choices::{Picked, Wish};
use afla_core::drivers::{UpdateRef, Vendor};
use afla_core::events::LogChoice;
use afla_core::network::DnsChoice;
use afla_core::repairs::Repair;
use afla_core::services::StartKind;
use afla_core::settings::Language;
use afla_core::tray::{
    Clients, DEV_ENV_ARG, Found, HelloInfo, LANG_ARG, MENU_ARG, MOUSE_ARG, OPENED_ARG, OpenPage,
    Push, REPLACE_ARG, RESIDENT_SERVE_ARG, SIGNED_IN_ARG, SPARE_ARG, StartCtx, StartStep,
    TrayAction, TrayInput, TrayTexts, UPDATE_CHECK_ARG, USER_SID_ARG, decode_hello, decode_push,
    dev_env_value, encode_push, hello_matches, is_control_kind, now_us, start_plan, tooltip,
};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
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

/// The makers whose driver the app installs.
/// The driver asked for, only for a graphics card this PC has.
fn wish(request: &serde_json::Value) -> Option<Wish> {
    serde_json::from_value(request.get("wish")?.clone())
        .ok()
        .filter(|wish| crate::drivers::wished_card(wish).is_ok())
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
            // The user's folders are only compared with what is found: they
            // can make a cleanup smaller, never lead it elsewhere. A list
            // that can't be read stops it: it would clean what must stay.
            let rules = request
                .get("rules")
                .map_or(Ok(CleanupRules::default()), |rules| {
                    serde_json::from_value(rules.clone())
                });
            let body = if let Err(error) = &rules {
                let error = AdminError::Failed(error.to_string()).code();
                serde_json::json!({ "ok": false, "err": error })
            } else if kind == "cleanup_scan" {
                let rules = rules.unwrap_or_default();
                let sweeps: serde_json::Map<String, serde_json::Value> = items
                    .iter()
                    .map(|item| {
                        working_on(Some(item.key()));
                        let sweep = crate::cleanup::scan(*item, &rules);
                        (item.key().to_string(), serde_json::json!(sweep))
                    })
                    .collect();
                serde_json::json!({ "ok": true, "sweeps": sweeps })
            } else {
                let rules = rules.unwrap_or_default();
                let mut report = CleanupReport::default();
                for item in items {
                    working_on(Some(item.key()));
                    crate::cleanup::run(item, &rules, &mut report);
                }
                serde_json::json!({ "ok": true, "report": report })
            };
            working_on(None);
            (body, false)
        }
        // Only the name of a service this PC has (`services::known`), never a
        // driver's, and one of the four start types.
        Some(kind @ ("service_set" | "service_restore" | "service_run")) => {
            let text = |field: &str| request.get(field).and_then(|t| t.as_str());
            let name = text("name").unwrap_or_default();
            working_on(Some("service"));
            let result = match kind {
                "service_set" => match text("start").and_then(StartKind::from_key) {
                    Some(start) => admin
                        .service_set(name, start, &point(&format!("prima di {name}")))
                        .map(Some),
                    None => Err(AdminError::Failed("unknown start type".into())),
                },
                "service_restore" => admin.service_restore(name).map(|()| None),
                _ => crate::services::runnable(name)
                    .ok_or(AdminError::UnknownTweak)
                    .and_then(|name| {
                        match request.get("run").and_then(|run| run.as_bool()) {
                            Some(true) => crate::services::start(&name),
                            _ => crate::services::stop_all(&name),
                        }
                        .map_err(AdminError::Failed)
                    })
                    .map(|()| None),
            };
            working_on(None);
            let body = match result {
                Ok(point) => serde_json::json!({ "ok": true, "restore_point": point }),
                Err(error) => serde_json::json!({ "ok": false, "err": error.code() }),
            };
            (body, false)
        }
        // Only an entry Windows has: its place and its name are looked for in
        // the list read here.
        Some("startup_set") => {
            let source = request.get("source").cloned().unwrap_or_default();
            let source = serde_json::from_value(source).ok();
            let name = request.get("name").and_then(|name| name.as_str());
            let on = request.get("on").and_then(|on| on.as_bool());
            let entry = crate::startup::list()
                .into_iter()
                .find(|entry| Some(entry.source) == source && Some(entry.name.as_str()) == name);
            let result = match (entry, on) {
                (Some(entry), Some(on)) => {
                    crate::startup::set_enabled(entry.source, &entry.name, on)
                }
                _ => Err("unknown entry".into()),
            };
            let body = match result {
                Ok(()) => serde_json::json!({ "ok": true }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // A process this window may not touch, such as the app's own one with
        // the administrator: its number, the program it must still be and one
        // of the priorities the user can pick.
        Some("process_priority") => {
            let pid = request.get("pid").and_then(|pid| pid.as_u64());
            let path = request.get("path").and_then(|path| path.as_str());
            let priority = request.get("priority").cloned().unwrap_or_default();
            let result = match (
                pid.and_then(|pid| u32::try_from(pid).ok()),
                path,
                serde_json::from_value(priority),
            ) {
                (Some(pid), Some(path), Ok(priority)) => {
                    crate::processes::set_priority_of(pid, Path::new(path), priority)
                }
                _ => Err(ProcessError::Failed("incomplete request".into())),
            };
            let body = match result {
                Ok(()) => serde_json::json!({ "ok": true }),
                Err(error) => {
                    let error = match error {
                        ProcessError::Failed(error) => error,
                        ProcessError::Gone => crate::processes::GONE.into(),
                        _ => crate::processes::PROTECTED.into(),
                    };
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // The security log, which only administrators read: the question is
        // made here from its fields, never taken as a text.
        Some("security_events") => {
            let field = |name: &str| request.get(name).cloned().unwrap_or_default();
            let question = (|| {
                afla_core::events::query(
                    serde_json::from_value(field("levels")).ok()?,
                    serde_json::from_value(field("period")).ok()?,
                    field("ids").as_str()?,
                )
            })();
            let count = field("count").as_u64().unwrap_or(0).min(8_000) as usize;
            let log = LogChoice::Security.source();
            let result = question
                .ok_or_else(|| "incomplete request".to_string())
                .and_then(|question| crate::events::read(&log, &question, count));
            let body = match result {
                Ok(events) => serde_json::json!({ "ok": true, "events": events }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        Some("security_event") => {
            let event = afla_core::events::Event {
                record: request.get("record").and_then(|r| r.as_u64()).unwrap_or(0),
                source: (request.get("source").and_then(|s| s.as_str()))
                    .unwrap_or_default()
                    .to_string(),
                ..Default::default()
            };
            let body = match crate::events::detail(&LogChoice::Security.source(), &event) {
                Ok(detail) => serde_json::json!({ "ok": true, "detail": detail }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // Only a log this PC has, never the security one; the copy goes where
        // the app keeps them, not where the message says.
        Some(kind @ ("log_clear" | "log_set" | "log_restore")) => {
            let log = request.get("log").and_then(|log| log.as_str());
            let log = log.unwrap_or_default();
            let mut copy = None;
            let result = if kind == "log_clear" {
                let path = crate::events::copy_path(&admin.kit_dir, log, now_ms() / 1000);
                crate::recovery::secure_folder(&admin.kit_dir)
                    .and_then(|()| {
                        crate::recovery::secure_folder(&admin.kit_dir.join(crate::events::COPIES))
                    })
                    .and_then(|()| crate::events::clear(log, &path))
                    .inspect(|()| copy = Some(path.display().to_string()))
            } else if kind == "log_restore" {
                crate::events::restore_log(&admin.kit_dir, log)
            } else {
                let on = request.get("on").and_then(|on| on.as_bool());
                let max = request.get("max_bytes").and_then(|max| max.as_u64());
                crate::events::set_log(&admin.kit_dir, log, on, max)
            };
            let body = match result {
                Ok(()) => serde_json::json!({ "ok": true, "copy": copy }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // Only the path of a task Windows has: nothing else of the message
        // reaches Task Scheduler.
        Some(kind @ ("task_set" | "task_restore" | "task_run")) => {
            let path = request.get("path").and_then(|path| path.as_str());
            let path = path.unwrap_or_default();
            let flag = |name: &str| request.get(name).and_then(|flag| flag.as_bool());
            let result = match (kind, flag("on"), flag("run")) {
                ("task_set", Some(on), _) => {
                    crate::tasks::set_enabled(&admin.kit_dir, path, Some(on))
                }
                ("task_restore", ..) => crate::tasks::set_enabled(&admin.kit_dir, path, None),
                ("task_run", _, Some(true)) => crate::tasks::run(path),
                ("task_run", _, Some(false)) => crate::tasks::stop(path),
                _ => Err("incomplete request".into()),
            };
            let body = match result {
                Ok(()) => serde_json::json!({ "ok": true }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // Only the name of a DNS service the app knows, never an address: the
        // resident finds the network card by itself.
        Some(kind @ ("dns_set" | "dns_restore")) => {
            working_on(Some("dns"));
            let result = if kind == "dns_set" {
                let choice = request.get("dns").and_then(|dns| dns.as_str());
                admin
                    .dns_set(choice.unwrap_or_default(), &point("prima del DNS"))
                    .map(Some)
            } else {
                admin.dns_restore().map(|()| None)
            };
            working_on(None);
            let body = match result {
                Ok(point) => serde_json::json!({ "ok": true, "restore_point": point }),
                Err(error) => serde_json::json!({ "ok": false, "err": error.code() }),
            };
            (body, false)
        }
        // Only the key of a repair of the catalog.
        Some("repair") => {
            let key = request.get("repair").and_then(|key| key.as_str());
            let undo = request.get("undo").and_then(|undo| undo.as_bool()) == Some(true);
            let result = match key.and_then(Repair::from_key) {
                Some(repair) => {
                    working_on(Some(repair.key()));
                    let point = point(&format!("prima della riparazione {}", repair.key()));
                    crate::repairs::run(admin, repair, undo, &point)
                }
                None => Err(AdminError::UnknownTweak),
            };
            working_on(None);
            (crate::repairs::reply(result), false)
        }
        // Only which updates of Windows Update: `drivers::install` searches
        // for them again and leaves out what is not a driver.
        Some("drivers_install") => {
            let wanted: Vec<UpdateRef> = request
                .get("updates")
                .and_then(|updates| serde_json::from_value(updates.clone()).ok())
                .unwrap_or_default();
            working_on(Some("drivers"));
            let result = admin
                .restore_point_if_on(&point("prima dei driver"))
                .and_then(|_| crate::drivers::install(&wanted).map_err(AdminError::Failed));
            working_on(None);
            let body = match result {
                Ok(report) => serde_json::json!({ "ok": true, "report": report }),
                Err(error) => serde_json::json!({ "ok": false, "err": error.code() }),
            };
            (body, false)
        }
        // The newest restore point, which only administrators can read, or
        // one made now ("make") or once a day ("first").
        Some("restore_point") => {
            let wish = request.get("what").and_then(|what| what.as_str());
            working_on(Some("restore_point"));
            let made = match wish {
                Some("make") => crate::recovery::ensure_restore_point(&point("a mano"))
                    .map(|outcome| match outcome {
                        crate::recovery::RestorePointOutcome::Created(_) => (true, true),
                        crate::recovery::RestorePointOutcome::NotNeeded => (true, false),
                        crate::recovery::RestorePointOutcome::ProtectionOff => (false, false),
                    })
                    .map_err(AdminError::Failed),
                Some("first") => {
                    let had = admin.has_restore_point_of_today();
                    admin
                        .restore_point_if_on(&point("prima di una modifica"))
                        .map(|on| (on, on && !had))
                }
                _ => Ok((true, false)),
            };
            let result = made.and_then(|(on, made)| {
                let last = match wish {
                    Some("first") => None,
                    _ => crate::recovery::last_restore_point().map_err(AdminError::Failed)?,
                };
                Ok((on, made, last))
            });
            working_on(None);
            let body = match result {
                Ok((on, made, last)) => serde_json::json!({
                    "ok": true,
                    "restore_point": on,
                    "made": made,
                    "last": last.map(|point| serde_json::json!({
                        "name": point.description,
                        "created": point.created,
                    })),
                }),
                Err(error) => serde_json::json!({ "ok": false, "err": error.code() }),
            };
            (body, false)
        }
        // Only the wish: where the copy is and what is in it, the resident knows.
        Some("driver_copy") => {
            working_on(Some("driver_copy"));
            let result = match request.get("what").and_then(|what| what.as_str()) {
                Some("make") => crate::driver_copy::make(now_ms() / 1000).map(|_| false),
                Some("put_back") => admin
                    .restore_point_if_on(&point("prima dei driver"))
                    .map_err(|error| error.code())
                    .and_then(|_| crate::driver_copy::put_back()),
                Some("remove") => crate::driver_copy::remove().map(|()| false),
                _ => Err("unknown wish".into()),
            };
            working_on(None);
            let body = match result {
                Ok(restart) => serde_json::json!({ "ok": true, "restart": restart }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // How worn the drives are, and how much each process moves on the
        // network: numbers, read only.
        Some(kind @ ("disk_wear" | "net_usage")) => {
            let found = match kind {
                "disk_wear" => crate::disk_wear::read().map(|disks| serde_json::json!(disks)),
                _ => crate::net_usage::read().map(|reading| serde_json::json!(reading)),
            };
            let body = match found {
                Ok(found) => serde_json::json!({ "ok": true, "found": found }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // The cores' temperatures: degrees and nothing else.
        Some("core_temps") => {
            let body = match crate::core_temps::read() {
                Ok(temps) => serde_json::json!({ "ok": true, "temps": temps }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // The keys and buttons that work in programs run as administrator
        // too: numbers of keys and nothing else, read as the user's file is.
        Some("keys_approve") => {
            let keys = request.get("keys").filter(|keys| keys.is_object());
            let result = keys
                .ok_or_else(|| "no keys".to_string())
                .map(|keys| afla_core::remap::Remaps::from_json(&keys.to_string()))
                .and_then(|keys| crate::remap::approve(&keys));
            let body = match result {
                Ok(()) => serde_json::json!({ "ok": true }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // The memory's speeds, from its chips: nothing comes from the message.
        Some("ram_chip") => {
            let body = match crate::ram_chip::read() {
                Ok(chips) => serde_json::json!({ "ok": true, "chips": chips }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // PawnIO's modules, always the same file: the message only says whether
        // they are for the cores or for the memory.
        Some(kind @ ("core_temps_prepare" | "ram_chip_prepare")) => {
            let what = match kind {
                "ram_chip_prepare" => crate::core_temps::For::Memory,
                _ => crate::core_temps::For::Cores,
            };
            working_on(Some("core_temps"));
            let result = crate::core_temps::prepare(what);
            working_on(None);
            let body = match result {
                Ok(()) => serde_json::json!({ "ok": true }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // PawnIO goes, with its own uninstaller: nothing comes from the message.
        Some("pawnio_remove") => {
            working_on(Some("core_temps"));
            let result = crate::core_temps::uninstall();
            working_on(None);
            let body = match result {
                Ok(()) => serde_json::json!({ "ok": true }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // Only which card, which version and which parts: the resident looks
        // for the card and the address by itself.
        Some("maker_install") => {
            let picked = request
                .get("picked")
                .and_then(|picked| serde_json::from_value::<Picked>(picked.clone()).ok());
            let result = match wish(&request).zip(picked) {
                Some((wish, picked)) => admin
                    .restore_point_if_on(&point("prima del driver video"))
                    .and_then(|_| {
                        crate::drivers::maker_install(&wish, picked, |step| working_on(Some(step)))
                            .map_err(AdminError::Failed)
                    }),
                None => Err(AdminError::Failed("unknown wish".into())),
            };
            working_on(None);
            let body = match result {
                Ok(missed) => serde_json::json!({ "ok": true, "missed": missed }),
                Err(error) => serde_json::json!({ "ok": false, "err": error.code() }),
            };
            (body, false)
        }
        // Only a graphics card that is off when it runs.
        Some("card_turn_on") => {
            let card = request.get("card").and_then(|card| card.as_str());
            let body = match crate::drivers::turn_on(card.unwrap_or_default()) {
                Ok(restart) => serde_json::json!({ "ok": true, "restart": restart }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // A package the user no longer wants to install.
        Some("driver_package_remove") => {
            let vendor = request
                .get("vendor")
                .and_then(|vendor| serde_json::from_value::<Vendor>(vendor.clone()).ok());
            // A clean installation left halfway still needs its own.
            let body = match vendor {
                Some(vendor) if !crate::clean_driver::needs_package(vendor) => {
                    crate::drivers::discard_package(vendor);
                    serde_json::json!({ "ok": true })
                }
                _ => {
                    let error = "a clean installation still needs it".to_string();
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // The driver's settings the user picked, back as they were.
        Some("driver_settings_undo") => {
            crate::driver_setup::undo_settings();
            (serde_json::json!({ "ok": true }), false)
        }
        // The clean installation, up to the restart (`clean_driver`).
        Some(kind @ ("driver_clean_prepare" | "driver_clean_restart")) => {
            let result = if kind == "driver_clean_restart" {
                crate::clean_driver::restart_to_remove()
                    .map(|()| false)
                    .map_err(AdminError::Failed)
            } else {
                match wish(&request) {
                    Some(wish) => admin
                        .restore_point_if_on(&point("prima del driver video"))
                        .and_then(|_| {
                            crate::clean_driver::prepare(&wish, |step| working_on(Some(step)))
                                .map_err(AdminError::Failed)
                        }),
                    None => Err(AdminError::Failed("unknown wish".into())),
                }
            };
            working_on(None);
            let body = match result {
                Ok(bitlocker) => serde_json::json!({ "ok": true, "bitlocker": bitlocker }),
                Err(error) => serde_json::json!({ "ok": false, "err": error.code() }),
            };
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
        // Only the code of a program Windows Installer has for all the users.
        Some("program_uninstall") => {
            let code = request.get("code").and_then(|code| code.as_str());
            working_on(Some("program"));
            let result = crate::msi::Product::installed(code.unwrap_or_default())
                .ok_or_else(|| "unknown program".to_string())
                .and_then(|product| product.remove());
            working_on(None);
            let body = match result {
                Ok(()) => serde_json::json!({ "ok": true }),
                Err(error) => {
                    serde_json::json!({ "ok": false, "err": AdminError::Failed(error).code() })
                }
            };
            (body, false)
        }
        // Every account's shortcuts that open nothing any more: the resident
        // looks at each one itself.
        Some("shortcuts_remove") => {
            let links: Vec<PathBuf> = (request.get("links").and_then(|links| links.as_array()))
                .into_iter()
                .flatten()
                .filter_map(|link| Some(PathBuf::from(link.as_str()?)))
                .take(200)
                .collect();
            let left = crate::shortcuts::remove_shared(&links);
            (serde_json::json!({ "ok": left == 0 }), false)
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
#[derive(Clone)]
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
        "repair" => Repair::from_key(request.get("repair")?.as_str()?)?
            .key()
            .into(),
        "dns_set" => DnsChoice::from_key(request.get("dns")?.as_str()?)?
            .key()
            .into(),
        "dns_restore" => "restore".into(),
        "drivers_install" => request
            .get("updates")
            .and_then(|updates| updates.as_array())
            .map_or(0, Vec::len)
            .into(),
        "maker_install" => {
            let version = wish(&request)?.version;
            let plain = version.chars().all(|c| c.is_ascii_digit() || c == '.');
            plain
                .then(|| version.chars().take(20).collect::<String>())?
                .into()
        }
        "driver_clean_restart" => "clean".into(),
        "driver_settings_undo" => "settings".into(),
        "card_turn_on" => "graphics card".into(),
        "keys_approve" => "keys".into(),
        "driver_package_remove" => "driver file".into(),
        "program_uninstall" => "program".into(),
        "core_temps_prepare" | "ram_chip_prepare" | "pawnio_remove" => "PawnIO".into(),
        // Only when a point was really made: reading one changes nothing.
        "restore_point" => {
            (reply["made"].as_bool() == Some(true)).then(|| "restore point".into())?
        }
        "driver_copy" => match request.get("what")?.as_str()? {
            what @ ("make" | "put_back" | "remove") => what.into(),
            _ => return None,
        },
        "devices_remove" => request
            .get("ids")
            .and_then(|ids| ids.as_array())
            .map_or(0, Vec::len)
            .into(),
        "log_clear" | "log_set" | "log_restore" => {
            let log: String = request
                .get("log")?
                .as_str()?
                .chars()
                .filter(|c| !c.is_control())
                .take(256)
                .collect();
            let size = request.get("max_bytes").and_then(|max| max.as_u64());
            let change = match (kind, request.get("on").and_then(|on| on.as_bool()), size) {
                ("log_clear", ..) => "clear".to_string(),
                ("log_restore", ..) => "as before".to_string(),
                (_, Some(true), _) => "on".to_string(),
                (_, Some(false), _) => "off".to_string(),
                (_, _, size) => format!("{} bytes", size.unwrap_or(0)),
            };
            format!("{log} ({change})").into()
        }
        "task_set" | "task_restore" | "task_run" => {
            let path: String = request
                .get("path")?
                .as_str()?
                .chars()
                .filter(|c| !c.is_control())
                .take(256)
                .collect();
            let flag = |name: &str| request.get(name).and_then(|flag| flag.as_bool());
            let change = match (flag("on"), flag("run")) {
                (Some(true), _) => " (on)",
                (Some(false), _) => " (off)",
                (_, Some(true)) => " (start)",
                (_, Some(false)) => " (stop)",
                _ => "",
            };
            format!("{path}{change}").into()
        }
        "service_set" | "service_restore" | "service_run" => {
            let field = |name: &str| request.get(name)?.as_str().map(str::to_string);
            let change = match request.get("run").and_then(|run| run.as_bool()) {
                Some(true) => Some("start".to_string()),
                Some(false) => Some("stop".to_string()),
                None => field("start"),
            };
            // A name as Windows allows it: at most 256 characters.
            let name: String = field("name")?
                .chars()
                .filter(|c| !c.is_control())
                .take(256)
                .collect();
            match change {
                Some(change) => {
                    let change: String = change.chars().take(16).collect();
                    format!("{name} ({change})").into()
                }
                None => name.into(),
            }
        }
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

/// The longest one request may run even with beats coming: the beats come
/// from the resident's main thread, so a call stuck inside Windows would beat
/// for ever. No cleanup or removal comes near it.
pub const WORK_WITHIN: Duration = Duration::from_secs(15 * 60);

/// The same for a repair of Windows or a driver: a scan of Windows' files on
/// a slow disk, or a download from Windows Update, can take most of an hour.
pub const REPAIR_WITHIN: Duration = Duration::from_secs(2 * 60 * 60);

/// The window's side of the pipe.
pub struct Client {
    pipe: std::fs::File,
    /// Bytes read past the end of the last answer.
    pending: Vec<u8>,
}

impl Client {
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
        self.request_watching(kind, fields, WORK_WITHIN, |_| {})
    }

    /// Sends one request and waits for its answer as long as the resident
    /// shows it still works: each beat goes to `on_beat` (with the item it is
    /// on). `MISSED_BEATS` beats missed in a row, or a request longer than
    /// `within`, and it fails as `TimedOut`: the resident is stuck, and
    /// the connection must be dropped (a late answer would be read as the
    /// next request's).
    pub fn request_watching(
        &mut self,
        kind: &str,
        mut fields: serde_json::Value,
        within: Duration,
        mut on_beat: impl FnMut(&serde_json::Value),
    ) -> std::io::Result<serde_json::Value> {
        fields["v"] = 1.into();
        fields["kind"] = kind.into();
        let line = fields.to_string();
        writeln!(self.pipe, "{line}")?;
        self.await_answer(BEAT, within, &mut on_beat)
    }

    /// Reads beats until the answer comes (see `request_watching`).
    fn await_answer(
        &mut self,
        beat: Duration,
        within: Duration,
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
            if since.elapsed() > within {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!("still working after {} minutes", within.as_secs() / 60),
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

/// The pipe of the user's resident in one Windows session, in Base and Pro
/// alike. `suffix`: [`pipe_suffix`], or a test's own.
pub fn pipe_name_for(sid: &str, session: u32, suffix: &str) -> String {
    format!(r"\\.\pipe\AFLA-TWEAKS-{sid}-{session}{suffix}")
}

/// "" in release builds, "-dev" in builds with debug assertions: a
/// development copy, its protected copy included, never takes the installed
/// app's name.
pub fn pipe_suffix() -> &'static str {
    if cfg!(debug_assertions) { "-dev" } else { "" }
}

/// The Windows session this process runs in.
pub fn current_session() -> u32 {
    // It can't fail for the process itself.
    session_of(std::process::id()).unwrap_or(0)
}

/// The Windows session a process runs in: services have one of their own.
pub(crate) fn session_of(pid: u32) -> Option<u32> {
    imp::session_id(pid)
}

/// The resident's pipe for `sid` in this session.
fn pipe_for(sid: &str) -> String {
    pipe_name_for(sid, current_session(), pipe_suffix())
}

/// Whether anyone holds the resident's name in this session. It never
/// connects, so a program the resident does not trust may ask.
pub fn name_in_use(sid: &str) -> bool {
    imp::name_held(&pipe_for(sid))
}

/// This program's build, from its own PE header: "{link time stamp:08x}-
/// {image size:x}". A byte copy (the protected copy) has the same one;
/// every new link gives a new one.
pub fn build_id() -> String {
    let (stamp, size) = imp::image_stamp().unwrap_or_default();
    format!("{stamp:08x}-{size:x}")
}

/// How often taking the name, or a new instance of it, is tried again.
const NAME_RETRY: Duration = Duration::from_millis(100);

/// The resident's pipe name, held by its first instance.
struct Name {
    path: String,
    sid: String,
    /// The instance that waits for the first client.
    first: std::fs::File,
}

/// Takes the resident's pipe name for `sid` in this session, retried every
/// 100 ms until `within` has passed (zero: one try). Fails while another
/// server holds an instance of it; clients still connected to a server that
/// is gone don't count, as the test
/// `a_killed_servers_name_is_free_while_a_client_holds_it` shows.
fn acquire_name(sid: &str, suffix: &str, within: Duration) -> std::io::Result<Name> {
    let path = pipe_name_for(sid, current_session(), suffix);
    let since = Instant::now();
    loop {
        match imp::create_instance(&path, sid, true) {
            Ok(first) => {
                return Ok(Name {
                    path,
                    sid: sid.to_string(),
                    first,
                });
            }
            Err(error) if since.elapsed() >= within => return Err(error),
            Err(_) => std::thread::sleep(NAME_RETRY),
        }
    }
}

/// A client the listener let in.
struct Connection {
    /// Its place in `Clients`.
    id: u64,
    /// The server's end of the connection.
    pipe: std::fs::File,
    client: Requester,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Serves the held name for ever. A client this program trusts, while fewer
/// than MAX_CONNECTIONS are connected, gets a thread of its own that runs
/// `serve`; any other is hung up on, and its instance waits again. A new
/// instance waits before a connection is handed over, so the name is never
/// left without one.
///
/// Exactly one thread does I/O on each server handle: Windows serializes the
/// I/O on a handle opened for synchronous I/O, so a write would wait behind a
/// pending read. `serve` owns the connection, and its handle must be closed
/// when `serve` returns: only then is the connection's place given back.
fn listen(
    name: Name,
    clients: Arc<Mutex<Clients>>,
    serve: impl Fn(Connection) + Send + Sync + 'static,
) -> ! {
    let serve = Arc::new(serve);
    let mut waiting = name.first;
    loop {
        if imp::connect(&waiting).is_err() {
            // A client that came and went before it was seen.
            imp::disconnect(&waiting);
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let pid = imp::client_pid(&waiting).filter(|pid| imp::is_trusted_client(*pid));
        let place = pid.and_then(|_| lock(&clients).try_connect());
        let (Some(pid), Some(id)) = (pid, place) else {
            imp::disconnect(&waiting);
            continue;
        };
        let next = next_instance(&name.path, &name.sid);
        let connection = Connection {
            id,
            pipe: std::mem::replace(&mut waiting, next),
            client: Requester {
                pid,
                image: imp::image_of(pid).unwrap_or_default(),
            },
        };
        let (serve, done) = (serve.clone(), clients.clone());
        let spawned = std::thread::Builder::new().spawn(move || {
            serve(connection);
            lock(&done).disconnected(id);
        });
        // The connection, never served, was closed with the thread's closure.
        if spawned.is_err() {
            lock(&clients).disconnected(id);
        }
    }
}

/// The next instance of the name; never given up on, logged once.
fn next_instance(path: &str, sid: &str) -> std::fs::File {
    let mut logged = false;
    loop {
        match imp::create_instance(path, sid, false) {
            Ok(pipe) => return pipe,
            Err(error) => {
                if !logged {
                    eprintln!("Resident: no new instance of the pipe yet: {error}");
                    logged = true;
                }
                std::thread::sleep(NAME_RETRY);
            }
        }
    }
}

/// Why the resident's pipe could not be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Nobody holds the name.
    NotRunning,
    /// Another program holds it: it only denies service, since the window
    /// lets the server identify it but never act as it.
    Untrusted,
    Failed(String),
}

/// How long a control request (hello, subscribe, quit, exit) may wait for
/// its answer: the resident answers those at once, never behind
/// administrator work, and sends no beats for them.
const CONTROL_WITHIN: Duration = Duration::from_secs(3);

impl Client {
    /// Connects to the user's resident in this session. The resident may
    /// identify the window but never impersonate it.
    pub fn open(sid: &str) -> Result<Self, OpenError> {
        Self::open_at(&pipe_for(sid))
    }

    fn open_at(name: &str) -> Result<Self, OpenError> {
        let pipe = imp::open_client(name)?;
        // A server that already hung up (at its connection cap) is no squatter.
        let server =
            imp::server_pid(&pipe).map_err(|error| OpenError::Failed(error.to_string()))?;
        if !imp::is_trusted_server(server) {
            return Err(OpenError::Untrusted);
        }
        Ok(Self {
            pipe,
            pending: Vec::new(),
        })
    }

    /// Sends one control request and reads its answer line.
    fn ask(&mut self, kind: &str, within: Duration) -> std::io::Result<String> {
        writeln!(self.pipe, "{}", serde_json::json!({ "v": 1, "kind": kind }))?;
        let line = self.read_reply(within)?;
        Ok(String::from_utf8_lossy(&line).trim_end().to_string())
    }
}

/// The user's resident in this session, connected, with its `hello`; None
/// when nobody holds the name.
pub fn find(sid: &str) -> Result<Option<(Client, HelloInfo)>, OpenError> {
    find_at(&pipe_for(sid))
}

fn find_at(name: &str) -> Result<Option<(Client, HelloInfo)>, OpenError> {
    let mut client = match Client::open_at(name) {
        Ok(client) => client,
        Err(OpenError::NotRunning) => return Ok(None),
        Err(error) => return Err(error),
    };
    let line = client
        .ask("hello", CONTROL_WITHIN)
        .map_err(|error| OpenError::Failed(error.to_string()))?;
    // This program, but a build from before the build id, or a failed
    // answer: it holds the name, so it is never reported as nobody.
    let hello = decode_hello(&line)
        .ok_or_else(|| OpenError::Failed("no valid hello from the resident".into()))?;
    Ok(Some((client, hello)))
}

/// Sends one control request (`open_window`, `settings_changed`, `exit`...)
/// with `fields` to the user's resident in this session, on a connection of
/// its own, and returns its answer. It waits at most `within` for the
/// answer: the resident answers these at once, never behind other work.
pub fn control(
    sid: &str,
    kind: &str,
    mut fields: serde_json::Value,
    within: Duration,
) -> Result<serde_json::Value, OpenError> {
    let failed = |error: String| OpenError::Failed(error);
    let mut client = Client::open(sid)?;
    fields["v"] = 1.into();
    fields["kind"] = kind.into();
    writeln!(client.pipe, "{fields}").map_err(|error| failed(error.to_string()))?;
    let line = client
        .read_reply(within)
        .map_err(|error| failed(error.to_string()))?;
    serde_json::from_slice(&line).map_err(|error| failed(error.to_string()))
}

/// The pushes the resident sends a subscribed window. A thread of its own
/// reads them with a blocking read. Clones share the one connection, so one
/// clone can stop it while another waits in `next`.
#[derive(Clone)]
pub struct Events(Arc<Subscription>);

struct Subscription {
    pushes: Mutex<std::sync::mpsc::Receiver<Push>>,
    reader: Mutex<Option<std::thread::JoinHandle<()>>>,
    stopping: Arc<AtomicBool>,
}

/// The longest `Events::stop` waits for the reading thread.
const STOP_WITHIN: Duration = Duration::from_secs(1);

impl Events {
    /// Reads the pushes on `pipe`, after the bytes already read with the
    /// answer to `subscribe`.
    fn reading(pending: Vec<u8>, pipe: std::fs::File) -> Self {
        use std::io::Read as _;
        let (sent, pushes) = std::sync::mpsc::channel();
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        let reader = std::thread::spawn(move || {
            let mut lines = BufReader::new(std::io::Cursor::new(pending).chain(pipe));
            let mut line = Vec::new();
            while !stop.load(Ordering::SeqCst) {
                line.clear();
                // Any error ends it: `stop` cancelling the read is one.
                if !lines
                    .read_until(b'\n', &mut line)
                    .is_ok_and(|read| read > 0)
                {
                    break;
                }
                // A malformed line is skipped.
                let push = std::str::from_utf8(&line)
                    .ok()
                    .and_then(|line| decode_push(line.trim_end()));
                if let Some(push) = push
                    && sent.send(push).is_err()
                {
                    break;
                }
            }
        });
        Self(Arc::new(Subscription {
            pushes: Mutex::new(pushes),
            reader: Mutex::new(Some(reader)),
            stopping,
        }))
    }

    /// Ends the connection for every clone: the blocked read is cancelled
    /// and the handle closed before this returns (within a second), so this
    /// window no longer holds the resident's name.
    pub fn stop(self) {
        self.0.stop();
    }
}

impl Iterator for Events {
    type Item = Push;

    /// The next push; blocks until one comes. None once the resident closed
    /// the connection, or once it was stopped.
    fn next(&mut self) -> Option<Push> {
        lock(&self.0.pushes).recv().ok()
    }
}

impl Subscription {
    fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        let Some(reader) = lock(&self.reader).take() else {
            return;
        };
        let since = Instant::now();
        // A cancel reaches only a read already waiting, and the thread may
        // be just about to start one: cancelled again until it is out.
        while !reader.is_finished() && since.elapsed() < STOP_WITHIN {
            imp::cancel_io(&reader);
            std::thread::sleep(Duration::from_millis(5));
        }
        if reader.is_finished() {
            let _ = reader.join();
        } else {
            eprintln!("Resident: the events connection did not stop");
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Subscribes to the pushes of the user's resident in this session.
pub fn subscribe(sid: &str) -> Result<Events, OpenError> {
    subscribe_at(&pipe_for(sid))
}

fn subscribe_at(name: &str) -> Result<Events, OpenError> {
    subscribe_as(name, "subscribe")
}

/// Waits as the spare of the user's resident in this session: the first
/// push is the click that wakes it, or Exit.
pub fn wait_as_spare(sid: &str) -> Result<Events, OpenError> {
    subscribe_as(&pipe_for(sid), "spare")
}

fn subscribe_as(name: &str, kind: &str) -> Result<Events, OpenError> {
    let mut client = Client::open_at(name)?;
    let line = client
        .ask(kind, CONTROL_WITHIN)
        .map_err(|error| OpenError::Failed(error.to_string()))?;
    let reply = serde_json::from_str::<serde_json::Value>(&line).unwrap_or_default();
    if reply["ok"].as_bool() != Some(true) {
        return Err(OpenError::Failed(format!("{kind} refused: {line}")));
    }
    Ok(Events::reading(client.pending, client.pipe))
}

/// Asks the user's resident in this session to `exit` (the windows and the
/// icon end too) and waits for it to end. True when no resident is left.
pub fn exit_running(sid: &str, within: Duration) -> bool {
    end_running(&pipe_for(sid), "exit", within)
}

fn end_running(name: &str, kind: &str, within: Duration) -> bool {
    let since = Instant::now();
    match find_at(name) {
        Ok(None) => true,
        Ok(Some((mut client, hello))) => {
            // It may end before its answer is read: only its end counts.
            let _ = client.ask(kind, CONTROL_WITHIN.min(within));
            drop(client);
            wait_gone(hello.pid, within.saturating_sub(since.elapsed()))
        }
        Err(_) => false,
    }
}

/// Whether process `pid` has ended within `within`, or was already gone.
pub fn wait_gone(pid: u32, within: Duration) -> bool {
    imp::wait_process(pid, within)
}

/// The program file of process `pid`, when it can be read.
pub(crate) fn image_of(pid: u32) -> Option<String> {
    imp::image_of(pid)
}

/// How often `attach` asks for the new resident's `hello`: every ask takes
/// one of the resident's connections for a moment.
const HELLO_POLL: Duration = Duration::from_millis(50);

/// How long the old resident of a switch has to end.
const OLD_GONE_WITHIN: Duration = Duration::from_secs(10);

/// After this the task is started once more: the Task Scheduler drops a
/// start while the instance of the mode just left still runs.
const TASK_AGAIN_AFTER: Duration = Duration::from_millis(1500);

fn language_code(language: Language) -> &'static str {
    match language {
        Language::It => "it",
        Language::En => "en",
    }
}

/// The arguments that start a resident for a window. `--user-sid` only
/// across UAC, where the resident checks that it runs as the window's account.
pub fn resident_serve_args(
    sid: &str,
    replace: Option<u32>,
    language: Language,
    elevated: bool,
) -> String {
    let mut args = RESIDENT_SERVE_ARG.to_string();
    if elevated {
        args.push_str(&format!(" {USER_SID_ARG} {sid}"));
    }
    args.push_str(&format!(" {LANG_ARG} {}", language_code(language)));
    if let Some(old) = replace {
        args.push_str(&format!(" {REPLACE_ARG} {old}"));
    }
    args
}

/// One argument in quotes, as CommandLineToArgvW reads it back: backslashes
/// are doubled only before a quote, the closing one included.
fn quote_arg(text: &str) -> String {
    let mut quoted = String::from("\"");
    let mut backslashes = 0;
    for c in text.chars() {
        if c == '\\' {
            backslashes += 1;
            continue;
        }
        let count = if c == '"' {
            backslashes * 2 + 1
        } else {
            backslashes
        };
        quoted.push_str(&"\\".repeat(count));
        quoted.push(c);
        backslashes = 0;
    }
    quoted.push_str(&"\\".repeat(backslashes * 2));
    quoted.push('"');
    quoted
}

/// Development builds: ` --dev-env "<this process's AFLA_DEV_* values>"`, for
/// a program started across UAC or through Explorer, which don't pass them
/// on. Empty in release builds and when there are none.
fn dev_env_arg() -> String {
    if !cfg!(debug_assertions) {
        return String::new();
    }
    let pairs: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
        .filter(|(name, _)| name.starts_with("AFLA_DEV_"))
        .collect();
    let value = dev_env_value(&pairs);
    if value.is_empty() {
        String::new()
    } else {
        format!(" {DEV_ENV_ARG} {}", quote_arg(&value))
    }
}

/// The program a window or the menu starts from: a resident of the protected
/// copy (release builds) starts the installed app when there is one, since
/// the copy is the task's only.
fn window_exe_for(
    current: &Path,
    is_protected_copy: bool,
    installed: Option<&Path>,
    debug: bool,
) -> PathBuf {
    match installed {
        Some(installed) if is_protected_copy && !debug => installed.to_path_buf(),
        _ => current.to_path_buf(),
    }
}

fn window_exe() -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let is_copy = crate::protected::copy_path()
        .is_some_and(|copy| copy.as_os_str().eq_ignore_ascii_case(current.as_os_str()));
    let installed = crate::install::installed_exe().filter(|exe| exe.is_file());
    Some(window_exe_for(
        &current,
        is_copy,
        installed.as_deref(),
        cfg!(debug_assertions),
    ))
}

/// Starts this same program again as administrator: Windows asks the user.
pub(crate) fn launch_as_admin(parameters: &str) -> Result<(), StartError> {
    imp::launch(parameters, true).map(|_| ())
}

/// Opens a program or a shortcut through Explorer, so without this process's
/// administrator rights. On a short thread of its own, as below.
pub fn start_through_shell(file: &Path) -> Result<(), String> {
    let file = file.to_path_buf();
    std::thread::spawn(move || imp::launch_through_shell(&file, ""))
        .join()
        .map_err(|_| "the launching thread failed".to_string())?
}

/// Starts `exe` with `parameters` as the desktop shell's user, so never with
/// this process's administrator rights: as a child of this process, which
/// keeps the app's processes together in Task Manager, or, when Windows
/// refuses, through Explorer. That runs on a short thread of its own, which
/// COM needs as a single-threaded apartment.
pub fn launch_unelevated_at(exe: &Path, parameters: &str) -> Result<(), String> {
    let exe = exe.to_path_buf();
    let parameters = format!("{parameters}{}", dev_env_arg());
    match imp::launch_beneath(&exe, parameters.trim_start()) {
        Ok(pid) => {
            crate::tray::allow_foreground(pid);
            return Ok(());
        }
        Err(error) => eprintln!("Resident: started through Explorer: {error}"),
    }
    std::thread::spawn(move || imp::launch_through_shell(&exe, parameters.trim_start()))
        .join()
        .map_err(|_| "the launching thread failed".to_string())?
}

/// What `attach` acts on; the tests give a world of their own.
trait StartWorld {
    type Conn;
    fn find(&mut self) -> Result<Option<(Self::Conn, HelloInfo)>, OpenError>;
    /// The process serving the resident's name, when it can be told.
    fn server_pid(&mut self) -> Option<u32>;
    /// Starts `--resident-serve`; `elevated`: through Windows' request.
    fn launch(&mut self, elevated: bool, replace: Option<u32>) -> Result<(), StartError>;
    /// The exit code of the process `launch` started, once it has ended.
    fn launched_exit(&mut self) -> Option<u32>;
    /// Copies the program again for the task, ending its instance first:
    /// Ok(false) when the user said No.
    fn recopy(&mut self) -> Result<bool, String>;
    fn run_task(&mut self) -> Result<(), String>;
    fn quit(&mut self, old: Self::Conn);
    fn wait_gone(&mut self, pid: u32, within: Duration) -> bool;
    fn elapsed(&self) -> Duration;
    fn sleep(&mut self, pause: Duration);
}

/// Runs `start_plan` for what holds the name now. The old resident is quit
/// only after the new one was launched, wherever the plan allows it, so a No
/// to Windows' request leaves it as it was; a task that fails is replaced,
/// once, by Windows' request in the same place.
fn run_start<W: StartWorld>(
    world: &mut W,
    ctx: &StartCtx,
) -> Result<(W::Conn, HelloInfo), StartError> {
    use StartStep::*;
    let mut ctx = *ctx;
    let (found, mut old) = match world.find() {
        Ok(None) | Err(OpenError::NotRunning) => (Found::Nothing, None),
        Ok(Some((conn, hello))) => (Found::Trusted(hello.clone()), Some((conn, hello))),
        Err(OpenError::Untrusted) => (Found::Untrusted, None),
        // This program holds the name but gave no hello: stuck, or a build
        // from before the build id. The new resident replaces it.
        Err(OpenError::Failed(error)) => {
            if ctx.replace.is_none() {
                ctx.replace = Some(world.server_pid().ok_or(StartError::Failed(error))?);
            }
            (Found::Nothing, None)
        }
    };
    let mut steps: VecDeque<StartStep> = start_plan(&found, &ctx).into();
    if steps.is_empty() {
        return Err(StartError::Failed(
            "another program holds the resident's name".into(),
        ));
    }
    let old_pid = old.as_ref().map(|(_, hello)| hello.pid);
    let not_pid = old_pid.or(ctx.replace);
    if !steps.contains(&Use) && !steps.contains(&QuitOld) {
        old = None;
    }
    let mut via_task = false;
    let mut fell_back = false;
    while let Some(step) = steps.pop_front() {
        match step {
            Use => {
                return old.ok_or_else(|| StartError::Failed("no resident to use".into()));
            }
            LaunchPlain | LaunchElevated => {
                world.launch(step == LaunchElevated, ctx.replace)?;
                via_task = false;
            }
            RecopyAndEndTask | RunTask => {
                let done = if step == RunTask {
                    world.run_task()
                } else {
                    match world.recopy() {
                        Ok(true) => Ok(()),
                        Ok(false) => return Err(StartError::Cancelled),
                        Err(error) => Err(error),
                    }
                };
                match done {
                    Ok(()) => via_task |= step == RunTask,
                    Err(_) if !fell_back => {
                        fell_back = true;
                        steps.retain(|step| *step != RunTask);
                        steps.push_front(LaunchElevated);
                    }
                    Err(error) => return Err(StartError::Failed(error)),
                }
            }
            QuitOld => {
                if let Some((conn, _)) = old.take() {
                    world.quit(conn);
                }
            }
            WaitOldGone => {
                if let Some(pid) = old_pid {
                    world.wait_gone(pid, OLD_GONE_WITHIN);
                }
            }
            AwaitHello => match await_hello(world, &ctx, not_pid, via_task)? {
                Some(found) => return Ok(found),
                None if via_task && !fell_back => {
                    fell_back = true;
                    steps.push_front(AwaitHello);
                    steps.push_front(LaunchElevated);
                }
                None => {
                    return Err(StartError::Failed(format!(
                        "no answer in {} s",
                        ANSWER_WITHIN.as_secs()
                    )));
                }
            },
        }
    }
    Err(StartError::Failed("no resident started".into()))
}

/// Waits for the resident wanted, other than the old `not_pid`; None when
/// none answered within ANSWER_WITHIN.
fn await_hello<W: StartWorld>(
    world: &mut W,
    ctx: &StartCtx,
    not_pid: Option<u32>,
    via_task: bool,
) -> Result<Option<(W::Conn, HelloInfo)>, StartError> {
    let since = world.elapsed();
    let mut asked_again = false;
    loop {
        if let Ok(Some((conn, hello))) = world.find()
            && hello_matches(&hello, ctx.want_admin, ctx.version, ctx.build, not_pid)
        {
            return Ok(Some((conn, hello)));
        }
        match world.launched_exit() {
            None => {}
            Some(code) if code == WRONG_USER as u32 => return Err(StartError::WrongUser),
            // It lost the start to a twin, which may be the one wanted.
            Some(code) if code == ALREADY_RUNNING as u32 => {}
            Some(code) => {
                return Err(StartError::Failed(format!(
                    "resident exited with code {code}"
                )));
            }
        }
        let waited = world.elapsed().saturating_sub(since);
        if waited >= ANSWER_WITHIN {
            return Ok(None);
        }
        if via_task && !asked_again && waited >= TASK_AGAIN_AFTER {
            asked_again = true;
            let _ = world.run_task();
        }
        world.sleep(HELLO_POLL);
    }
}

/// The real world of `attach`.
struct RealStart<'a> {
    sid: &'a str,
    language: Language,
    since: Instant,
    process: Option<imp::Process>,
}

impl StartWorld for RealStart<'_> {
    type Conn = Client;

    fn find(&mut self) -> Result<Option<(Client, HelloInfo)>, OpenError> {
        find(self.sid)
    }

    fn server_pid(&mut self) -> Option<u32> {
        let pipe = imp::open_client(&pipe_for(self.sid)).ok()?;
        imp::server_pid(&pipe).ok()
    }

    fn launch(&mut self, elevated: bool, replace: Option<u32>) -> Result<(), StartError> {
        let mut parameters = resident_serve_args(self.sid, replace, self.language, elevated);
        if elevated {
            parameters.push_str(&dev_env_arg());
        }
        self.process = Some(imp::launch(&parameters, elevated)?);
        Ok(())
    }

    fn launched_exit(&mut self) -> Option<u32> {
        self.process.as_ref()?.exit_code()
    }

    fn recopy(&mut self) -> Result<bool, String> {
        crate::protected::run_elevated(true, self.sid)
    }

    fn run_task(&mut self) -> Result<(), String> {
        crate::protected::run_task()
    }

    fn quit(&mut self, mut old: Client) {
        // It may end before its answer is read.
        let _ = old.ask("quit", CONTROL_WITHIN);
    }

    fn wait_gone(&mut self, pid: u32, within: Duration) -> bool {
        wait_gone(pid, within)
    }

    fn elapsed(&self) -> Duration {
        self.since.elapsed()
    }

    fn sleep(&mut self, pause: Duration) {
        std::thread::sleep(pause);
    }
}

/// Gives the window the user's resident in this session, with the
/// administrator or without as `want_admin` says: the one running when it
/// fits, a new one otherwise. `replace`: "Riprova", the stuck resident the
/// new one ends. Blocks: never call it on the UI thread.
pub fn attach(
    sid: &str,
    want_admin: bool,
    replace: Option<u32>,
    language: Language,
) -> Result<Started, StartError> {
    let build = build_id();
    // Release builds only: a development build never runs as the task.
    let task_ready = want_admin
        && !cfg!(debug_assertions)
        && crate::protected::possible(false)
        && crate::protected::task_exists();
    let ctx = StartCtx {
        want_admin,
        version: env!("CARGO_PKG_VERSION"),
        build: &build,
        task_ready,
        copy_matches: task_ready && crate::protected::copy_matches(),
        replace,
    };
    let mut world = RealStart {
        sid,
        language,
        since: Instant::now(),
        process: None,
    };
    let (client, hello) = run_start(&mut world, &ctx)?;
    Ok(Started {
        client,
        pid: hello.pid,
        admin: hello.admin,
    })
}

/// Exit code of a resident that lost a start race to a twin (the same build
/// with the same rights), or that could not take the name within NAME_WITHIN.
pub const ALREADY_RUNNING: i32 = 4;

/// How long a new resident waits for the name: in a switch of mode the old
/// resident, with the other rights, ends first.
pub const NAME_WITHIN: Duration = Duration::from_secs(10);

/// How long `exit` waits for the windows to go before the icon goes.
const WINDOWS_WITHIN: Duration = Duration::from_secs(3);

/// How long the end of the Windows session waits for the running job.
const SESSION_END_WITHIN: Duration = Duration::from_secs(4);

/// How long a stuck resident being replaced has to be gone.
const REPLACED_WITHIN: Duration = Duration::from_secs(2);

/// The first background update check waits for the start of the PC to settle.
const UPDATE_CHECK_AFTER: Duration = Duration::from_secs(10 * 60);
/// How often the check is started: it leaves at once unless automatic updates
/// are on and a day has passed since the last one.
const UPDATE_CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Short sleeps, because a long one doesn't count the time the PC sleeps.
const UPDATE_CHECK_TICK: Duration = Duration::from_secs(60);

/// How a resident with the icon starts.
pub struct ServeConfig {
    /// The window's account, when a window asked for this resident: it must
    /// be this process's (WRONG_USER otherwise).
    pub user_sid: Option<String>,
    /// "Riprova": the stuck resident this one ends first.
    pub replace: Option<u32>,
    pub texts: TrayTexts,
    pub language: Language,
    /// One click on the icon opens the app, not only a double click.
    pub single_click: bool,
    /// The mouse's battery by the clock, and the folder where it is written.
    pub battery: afla_core::battery_icon::Look,
    /// The effect to draw on the keyboard, when the settings are known.
    pub lights: afla_core::key_show::Show,
    pub folder: Option<PathBuf>,
    pub battery_words: fn(Language) -> afla_core::battery_icon::Words,
    /// Shows a Windows notification: its title and its text.
    pub notify: fn(&str, &str),
    /// Starts the window as soon as the resident serves.
    pub open_window: bool,
    /// Debug builds: starts programs through Explorer even without the
    /// administrator, to time that hop.
    pub force_shell_launch: bool,
}

/// Development builds never touch the devices by themselves.
fn draw_on_keyboard(lights: afla_core::key_show::Show) {
    if !cfg!(debug_assertions) {
        crate::key_show::follow(lights);
    }
}

/// Runs the resident with the icon until `exit`, `quit` or the end of the
/// Windows session, and returns the process exit code: WRONG_USER for another
/// account, ALREADY_RUNNING when the name is not this resident's.
pub fn serve_tray(config: ServeConfig) -> i32 {
    let Ok(own) = imp::current_sid() else {
        return 1;
    };
    if let Some(sid) = &config.user_sid
        && !own.eq_ignore_ascii_case(sid)
    {
        return WRONG_USER;
    }
    let admin = imp::is_elevated();
    if let Some(old) = config.replace {
        replace_stuck(old, &pipe_for(&own));
    }
    let via_shell = config.force_shell_launch;
    // The window the launcher opens at sign-in says so, for the check that
    // runs at sign-in; later ones, opened by a click, don't.
    let signed_in = Arc::new(AtomicBool::new(config.open_window));
    let first = signed_in.clone();
    let setup = Setup {
        sid: own.clone(),
        suffix: pipe_suffix().to_string(),
        admin,
        debug: cfg!(debug_assertions),
        beat: BEAT,
        name_within: NAME_WITHIN,
        // The one that replaces a stuck resident never gives way.
        twin_wins: config.replace.is_none(),
        texts: config.texts,
        language: config.language,
        single_click: config.single_click,
        launch: Arc::new(move |action, at_us| {
            let first =
                matches!(action, TrayAction::LaunchWindow) && first.swap(false, Ordering::SeqCst);
            launch_for_click(action, at_us, admin, via_shell, first);
        }),
        signed_in,
        spare_every: Some(SPARE_TICK),
    };
    let worker = move |work: Arc<Work>, inbox| admin_work(&work, inbox, &own, admin);
    let Some(core) = start_core(setup, worker) else {
        return ALREADY_RUNNING;
    };
    if config.open_window {
        core.dispatch(TrayInput::Open, now_us(), None);
    }
    core.battery.set(config.battery);
    crate::mouse_watch::read_battery_every(config.battery.reads_every());
    draw_on_keyboard(config.lights);
    if let Some(folder) = config.folder {
        let showing = core.clone();
        std::thread::spawn(move || {
            let words = || (config.battery_words)(*lock(&showing.language));
            let clicks = |input, at_us| showing.click(input, at_us);
            crate::battery_icon::run(&folder, &showing.battery, words, config.notify, clicks);
        });
    }
    let checking = core.clone();
    std::thread::spawn(move || checking.keep_updates_checked(admin, via_shell));
    let (ready, clicks, ending) = (core.clone(), core.clone(), core.clone());
    let end = crate::tray::run(
        &core.tooltip(),
        move |control| ready.set_icon(Box::new(control)),
        move |input, at_us| clicks.click(input, at_us),
        move || ending.shutdown(Ending::SessionEnd),
    );
    if let crate::tray::TrayEnd::Failed(error) = end {
        // The windows still need it: it serves without an icon until `exit`
        // or `quit`. Ending here would only make a window start it again.
        eprintln!("Resident: no icon: {error}");
        core.wait_ended();
    } else {
        // Ended by the shutdown, or the icon's window was closed by another
        // program: the resident does not stay without its icon.
        core.shutdown(Ending::Quit);
    }
    0
}

/// The task's resident starts under the Task Scheduler. With a window of the
/// app already open it starts again as a child of that window, because Task
/// Manager shows together only processes that descend from one another. True
/// when the new one took over; false: this one serves, as with no window.
pub fn continue_beneath_window() -> bool {
    let window = crate::processes::window_pids().into_iter().find(|&pid| {
        pid != std::process::id()
            && imp::is_trusted_client(pid)
            && imp::session_id(pid) == imp::session_id(std::process::id())
    });
    let (Some(window), Ok(exe)) = (window, std::env::current_exe()) else {
        return false;
    };
    match imp::launch_as_child_of(window, &exe, RESIDENT_SERVE_ARG) {
        Ok(_) => true,
        Err(error) => {
            eprintln!("Resident: not moved beneath the window: {error}");
            false
        }
    }
}

/// Ends the stuck resident `old` this one replaces, if `may_end` allows it.
/// Its icon may stay until the pointer passes over it.
fn replace_stuck(old: u32, pipe: &str) {
    if old == 0 || old == std::process::id() {
        return;
    }
    let server = imp::open_client(pipe)
        .ok()
        .and_then(|client| imp::server_pid(&client).ok());
    imp::end_stuck(old, server, REPLACED_WITHIN);
}

/// Whether the resident to replace, `pid`, may be ended: a copy of this
/// program (its own file or the protected copy) and, when its pipe could be
/// opened, the one serving it (`server`). The window that asks can't make it
/// end anything else.
#[cfg_attr(not(windows), allow(dead_code))]
fn may_end(image_trusted: bool, server: Option<u32>, pid: u32) -> bool {
    image_trusted && server.is_none_or(|server| server == pid)
}

/// How often the resident asks whether a spare is due.
const SPARE_TICK: Duration = Duration::from_secs(1);

/// Starts a window, the menu's own process for a right click at `at_us`, or
/// the spare (see `start_window_exe`). `signed_in`: the window the launcher
/// opens at sign-in.
fn launch_for_click(
    action: TrayAction,
    at_us: u64,
    elevated: bool,
    via_shell: bool,
    signed_in: bool,
) {
    let Some(parameters) = click_parameters(action, at_us, signed_in) else {
        return;
    };
    if let Err(error) = start_window_exe(&parameters, elevated, via_shell) {
        eprintln!("Resident: could not start {action:?}: {error}");
    }
}

/// The arguments of the process a click starts; None when it starts none.
fn click_parameters(action: TrayAction, at_us: u64, signed_in: bool) -> Option<String> {
    match action {
        TrayAction::LaunchWindow if signed_in => Some(SIGNED_IN_ARG.to_string()),
        TrayAction::LaunchWindow => Some(OPENED_ARG.to_string()),
        TrayAction::LaunchMenu { x, y } => Some(format!("{MENU_ARG} {x} {y} {at_us}")),
        TrayAction::LaunchMouse { x, y } => Some(format!("{MOUSE_ARG} {x} {y} {at_us}")),
        TrayAction::LaunchSpare => Some(SPARE_ARG.to_string()),
        _ => None,
    }
}

/// Starts the app's program (`window_exe`) with `parameters`: through
/// Explorer when this process runs as administrator (or `via_shell`), so
/// never with its rights; otherwise directly, passing on the right to come
/// to the front.
fn start_window_exe(parameters: &str, elevated: bool, via_shell: bool) -> Result<(), String> {
    let exe = window_exe().ok_or("no program to start")?;
    if elevated || via_shell {
        // Never a direct start here, not even when Explorer fails: the
        // installed file is the user's to write, and it would run with this
        // process's rights.
        launch_unelevated_at(&exe, parameters)
    } else {
        imp::launch_plain(&exe, parameters).map(|pid| {
            crate::tray::allow_foreground(pid);
        })
    }
}

/// Starts the window with `parameters`, for the launcher at sign-in once
/// the protected task's resident runs.
pub fn launch_window(parameters: &str) -> Result<(), String> {
    start_window_exe(parameters, imp::is_elevated(), false)
}

/// Why the resident ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    /// Everything ends, the windows too.
    Exit,
    /// Only the resident ends: a switch of mode or an upgrade.
    Quit,
    /// Windows signs out or shuts down.
    SessionEnd,
}

/// One administrator request of one connection, for the worker.
struct Job {
    id: u64,
    line: String,
    client: Requester,
    reply: Sender<String>,
}

/// An input for the dispatcher: a click on the icon or a window's `open_window`.
#[derive(Clone, Copy, Debug)]
struct Dispatch {
    input: TrayInput,
    /// When it happened, in µs since the Unix epoch.
    at_us: u64,
    page: Option<OpenPage>,
    /// Already sent back once after a push that did not arrive.
    retried: bool,
}

/// What an events connection's thread gets.
enum Event {
    /// A line to write; `origin`: the input behind it, sent back once if the
    /// write fails.
    Push {
        line: String,
        origin: Option<Dispatch>,
    },
    /// The window's process ended.
    Gone,
}

/// The icon as the resident drives it.
trait Icon: Send {
    fn set_tooltip(&self, text: &str);
    fn close(&self);
}

impl Icon for crate::tray::TrayControl {
    fn set_tooltip(&self, text: &str) {
        crate::tray::TrayControl::set_tooltip(self, text);
    }

    fn close(&self) {
        crate::tray::TrayControl::close(self);
    }
}

/// Starts a window, the menu's process or the spare, with the click's time.
type Launch = Arc<dyn Fn(TrayAction, u64) + Send + Sync>;

/// What a resident's core starts with; a test gives its own.
struct Setup {
    sid: String,
    suffix: String,
    /// Whether the resident runs with the administrator's rights.
    admin: bool,
    /// Whether `dev_tray_click` is answered.
    debug: bool,
    beat: Duration,
    name_within: Duration,
    /// Whether it gives way to a twin that holds the name.
    twin_wins: bool,
    texts: TrayTexts,
    language: Language,
    single_click: bool,
    launch: Launch,
    /// The next window started is the launcher's at sign-in.
    signed_in: Arc<AtomicBool>,
    /// How often a spare is looked after; None: never one.
    spare_every: Option<Duration>,
}

/// What the worker shares with the shutdown.
#[derive(Default)]
struct Work {
    state: Mutex<WorkState>,
    idle: Condvar,
}

#[derive(Default)]
struct WorkState {
    running: bool,
    /// No new job is taken: the resident is ending.
    refused: bool,
}

impl Work {
    /// Marks a job as running; false once jobs are refused.
    fn begin(&self) -> bool {
        let mut state = lock(&self.state);
        state.running = !state.refused;
        state.running
    }

    fn end(&self) {
        lock(&self.state).running = false;
        self.idle.notify_all();
    }

    fn refuse(&self) {
        lock(&self.state).refused = true;
    }

    /// Waits up to `within` for the running job; true once none runs.
    fn wait_idle(&self, within: Duration) -> bool {
        let since = Instant::now();
        let mut state = lock(&self.state);
        while state.running {
            let Some(left) = within.checked_sub(since.elapsed()) else {
                return false;
            };
            state = self
                .idle
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }
}

/// The worker: `on_start` once, before any job, then one job at a time.
/// Jobs that come once the resident is ending get "exiting".
fn work_loop(
    work: &Work,
    inbox: Receiver<Job>,
    on_start: impl FnOnce(),
    mut handle: impl FnMut(&Job) -> String,
) {
    if work.begin() {
        on_start();
        work.end();
    }
    for job in inbox {
        let reply = if work.begin() {
            let reply = handle(&job);
            work.end();
            reply
        } else {
            finish(serde_json::json!({ "ok": false, "err": "exiting" }), job.id)
        };
        // A window that went away gets no answer; the worker goes on.
        let _ = job.reply.send(reply);
    }
}

/// The administrator's work: it owns AdminTweaks and writes the log only
/// administrators write. With the administrator's rights it first starts
/// again the services an earlier resident stopped and left stopped (it was
/// ended mid-cleanup); those that fail stay in the journal for the next one.
fn admin_work(work: &Work, inbox: Receiver<Job>, sid: &str, elevated: bool) {
    let kit = crate::recovery::kit_dir();
    let journal = kit.clone();
    let mut admin = AdminTweaks::new(sid, kit);
    work_loop(
        work,
        inbox,
        || {
            if elevated {
                crate::services::keep_journal(&journal);
                working_on(Some("services"));
                let _ = crate::services::recover(crate::cleanup::stops_service);
                crate::clean_driver::tidy();
                renew_arrow(&journal);
                working_on(None);
            }
        },
        |job| {
            let reply = answer(job.id, &job.line, &mut admin).0;
            // Every change made with the administrator goes in the log only
            // administrators write (afla_system::recovery::ADMIN_LOG).
            if elevated && let Some(line) = audit_line(&job.line, &reply, &job.client, now_ms()) {
                let _ = crate::recovery::append_admin_log(&admin.kit_dir, &line);
            }
            reply
        },
    );
}

/// The kind of the log line of [`renew_arrow`]. No request has it, so no
/// program can use it to keep a change of its own from being told.
pub const ARROW_RENEWED: &str = "arrow_renewed";

/// An arrow hidden by an earlier version gets the new empty icon.
fn renew_arrow(kit_dir: &Path) {
    let kit = crate::admin_tweaks::read_kit(kit_dir);
    let result = crate::shortcut_arrow::renew(kit_dir, &kit);
    if result == Ok(false) {
        return;
    }
    let line = serde_json::json!({
        "unix_ms": now_ms(),
        "kind": ARROW_RENEWED,
        "what": afla_core::tweaks::TweakId::ShortcutArrow.key(),
        "ok": result.is_ok(),
        "err": result.err(),
    });
    let _ = crate::recovery::append_admin_log(kit_dir, &line.to_string());
}

/// Takes the name like `acquire_name`, for up to `within`. `twin`: this
/// resident's admin flag when it gives way to a twin. A trusted holder of
/// this build with that flag means this one lost a start race: it gives up
/// at once. A holder with the other flag (a switch) is waited for.
fn take_name(sid: &str, suffix: &str, within: Duration, twin: Option<bool>) -> Option<Name> {
    let path = pipe_name_for(sid, current_session(), suffix);
    let since = Instant::now();
    loop {
        if let Ok(name) = acquire_name(sid, suffix, Duration::ZERO) {
            return Some(name);
        }
        if let Some(admin) = twin
            && let Ok(Some((_, hello))) = find_at(&path)
            && hello_matches(&hello, admin, env!("CARGO_PKG_VERSION"), &build_id(), None)
        {
            return None;
        }
        if since.elapsed() >= within {
            return None;
        }
        std::thread::sleep(NAME_RETRY);
    }
}

/// The resident without its icon: the name, the connections, the worker
/// and the dispatcher.
struct Core {
    sid: String,
    admin: bool,
    debug: bool,
    beat: Duration,
    build: String,
    texts: TrayTexts,
    language: Mutex<Language>,
    /// One click on the icon opens the app (`settings_changed`).
    single_click: AtomicBool,
    battery: crate::battery_icon::Control,
    signed_in: Arc<AtomicBool>,
    clients: Arc<Mutex<Clients>>,
    /// The events connections' inboxes. Locked after `clients`, never before.
    events: Mutex<HashMap<u64, Sender<Event>>>,
    jobs: Sender<Job>,
    dispatcher: Sender<Dispatch>,
    work: Arc<Work>,
    /// Locked before `language`, never after.
    icon: Mutex<IconSlot>,
    /// Told when the shutdown is over.
    ended: Condvar,
    closing: AtomicBool,
}

#[derive(Default)]
struct IconSlot {
    icon: Option<Box<dyn Icon>>,
    /// The shutdown is over: an icon given now is closed at once.
    closed: bool,
}

/// Takes the name (see `take_name`), then starts the worker, the dispatcher
/// and the listener. None: the name is not this resident's.
fn start_core(
    setup: Setup,
    worker: impl FnOnce(Arc<Work>, Receiver<Job>) + Send + 'static,
) -> Option<Arc<Core>> {
    let twin = setup.twin_wins.then_some(setup.admin);
    let name = take_name(&setup.sid, &setup.suffix, setup.name_within, twin)?;
    let (jobs, inbox) = std::sync::mpsc::channel();
    let work = Arc::new(Work::default());
    let working = work.clone();
    std::thread::spawn(move || worker(working, inbox));
    let (dispatcher, orders) = std::sync::mpsc::channel();
    let core = Arc::new(Core {
        sid: setup.sid,
        admin: setup.admin,
        debug: setup.debug,
        beat: setup.beat,
        build: build_id(),
        texts: setup.texts,
        language: Mutex::new(setup.language),
        single_click: AtomicBool::new(setup.single_click),
        battery: Default::default(),
        signed_in: setup.signed_in,
        clients: Arc::new(Mutex::new(Clients::new())),
        events: Mutex::new(HashMap::new()),
        jobs,
        dispatcher,
        work,
        icon: Mutex::new(IconSlot::default()),
        ended: Condvar::new(),
        closing: AtomicBool::new(false),
    });
    if let Some(every) = setup.spare_every {
        let (keeping, launch) = (core.clone(), setup.launch.clone());
        std::thread::spawn(move || keeping.keep_spare(every, &launch));
    }
    let (dispatching, launch) = (core.clone(), setup.launch);
    std::thread::spawn(move || dispatching.dispatch_all(orders, launch));
    let (serving, clients) = (core.clone(), core.clients.clone());
    std::thread::spawn(move || listen(name, clients, move |connection| serving.serve(connection)));
    Some(core)
}

impl Core {
    /// The tooltip for the language now set and the rights the resident
    /// really has, whatever the mode setting says.
    fn tooltip(&self) -> String {
        tooltip(&self.texts, *lock(&self.language), self.admin).to_string()
    }

    /// The icon's control, from the icon's thread once its window exists.
    fn set_icon(&self, icon: Box<dyn Icon>) {
        let mut slot = lock(&self.icon);
        // Read under the icon's lock: a language set meanwhile either is
        // read here or finds the icon in its place.
        icon.set_tooltip(&self.tooltip());
        // The resident ended before the icon's window existed.
        if slot.closed {
            icon.close();
        }
        slot.icon = Some(icon);
    }

    fn show_tooltip(&self) {
        let tip = self.tooltip();
        if let Some(icon) = &lock(&self.icon).icon {
            icon.set_tooltip(&tip);
        }
    }

    /// Waits until the shutdown is over.
    fn wait_ended(&self) {
        let mut slot = lock(&self.icon);
        while !slot.closed {
            slot = self
                .ended
                .wait(slot)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// A click on the icon, from the icon's thread.
    fn click(&self, input: TrayInput, at_us: u64) {
        if let Some(input) = input.asked(self.single_click.load(Ordering::SeqCst)) {
            self.dispatch(input, at_us, None);
        }
    }

    fn dispatch(&self, input: TrayInput, at_us: u64, page: Option<OpenPage>) {
        let _ = self.dispatcher.send(Dispatch {
            input,
            at_us,
            page,
            retried: false,
        });
    }

    /// The dispatcher: each input becomes a push to the window that gets the
    /// clicks, with the right to take the foreground, or a launch on a short
    /// thread of its own.
    fn dispatch_all(&self, orders: Receiver<Dispatch>, launch: Launch) {
        for order in orders {
            // An ending resident starts nothing.
            if self.closing.load(Ordering::SeqCst) {
                continue;
            }
            // Sent under the clients lock: once a connection has left, nothing
            // more reaches its inbox, so whatever is in it can be sent back.
            let mut clients = lock(&self.clients);
            let window = clients.window_conns().last().copied();
            let show = Push::ShowWindow { page: order.page };
            let at_us = order.at_us;
            let menu = |x, y| match order.input {
                TrayInput::Mouse { .. } => Push::ShowMouse { x, y, at_us },
                _ => Push::ShowMenu { x, y, at_us },
            };
            let (pid, conn, push) = match clients.on_input(order.input, order.at_us / 1000) {
                TrayAction::Nothing | TrayAction::LaunchSpare => continue,
                TrayAction::ShowWindow { pid } => (pid, window, show),
                TrayAction::ShowMenu { pid, x, y } => (pid, window, menu(x, y)),
                TrayAction::SpareWindow { conn, pid } => (pid, Some(conn), show),
                TrayAction::SpareMenu { conn, pid, x, y } => (pid, Some(conn), menu(x, y)),
                action @ (TrayAction::LaunchWindow
                | TrayAction::LaunchMenu { .. }
                | TrayAction::LaunchMouse { .. }) => {
                    let launch = launch.clone();
                    std::thread::spawn(move || launch(action, order.at_us));
                    continue;
                }
            };
            // A window already there: the next one is not the sign-in's.
            self.signed_in.store(false, Ordering::SeqCst);
            crate::tray::allow_foreground(pid);
            let inbox = conn.and_then(|conn| lock(&self.events).get(&conn).cloned());
            self.push(inbox, &push, order);
        }
    }

    /// Starts the spare whenever `Clients::spare_due` says so, asked `every`
    /// so often, until the resident ends.
    fn keep_spare(&self, every: Duration, launch: &Launch) {
        while !self.closing.load(Ordering::SeqCst) {
            std::thread::sleep(every);
            let due = lock(&self.clients).spare_due(now_us() / 1000);
            if due && !self.closing.load(Ordering::SeqCst) {
                launch(TrayAction::LaunchSpare, now_us());
            }
        }
    }

    /// Starts the background update check now and then. A process of its own,
    /// without this one's rights: the administrator part never connects.
    fn keep_updates_checked(&self, elevated: bool, via_shell: bool) {
        let mut since = Instant::now();
        let mut wait = UPDATE_CHECK_AFTER;
        while !self.closing.load(Ordering::SeqCst) {
            std::thread::sleep(UPDATE_CHECK_TICK);
            if since.elapsed() < wait || self.closing.load(Ordering::SeqCst) {
                continue;
            }
            since = Instant::now();
            wait = UPDATE_CHECK_EVERY;
            if let Err(error) = start_window_exe(UPDATE_CHECK_ARG, elevated, via_shell) {
                eprintln!("Resident: the update check did not start: {error}");
            }
        }
    }

    /// Hands `push` to the thread of the window's events connection; if that
    /// connection is already gone, the input goes back to the dispatcher.
    fn push(&self, inbox: Option<Sender<Event>>, push: &Push, origin: Dispatch) {
        let line = encode_push(push);
        let event = Event::Push {
            line,
            origin: Some(origin),
        };
        if !inbox.is_some_and(|inbox| inbox.send(event).is_ok()) {
            self.send_back(origin);
        }
    }

    /// An input whose push did not arrive goes back to the dispatcher, once.
    fn send_back(&self, origin: Dispatch) {
        if !origin.retried {
            let _ = self.dispatcher.send(Dispatch {
                retried: true,
                ..origin
            });
        }
    }

    /// One connection, on its own thread: control requests are answered at
    /// once, administrator requests wait for the worker with beats. After
    /// `subscribe` or `spare` the connection only gets pushes.
    fn serve(self: &Arc<Self>, connection: Connection) {
        let mut reader = BufReader::new(&connection.pipe);
        let mut line = String::new();
        let mut id = 0u64;
        while reader.read_line(&mut line).is_ok_and(|read| read > 0) {
            id += 1;
            let request = line.trim_end().to_string();
            line.clear();
            let value = serde_json::from_str::<serde_json::Value>(&request).unwrap_or_default();
            let kind = value["kind"].as_str().unwrap_or_default();
            if kind == "subscribe" || kind == "spare" {
                self.subscribe(&connection, id, kind == "spare");
                break;
            }
            let served = if is_control_kind(kind) {
                self.control(id, kind, &value, &connection)
            } else {
                self.run_job(id, request, &connection)
            };
            if !served {
                break;
            }
        }
        imp::disconnect(&connection.pipe);
    }

    /// Answers a control request. False once the window is gone.
    fn control(
        self: &Arc<Self>,
        id: u64,
        kind: &str,
        request: &serde_json::Value,
        connection: &Connection,
    ) -> bool {
        let (body, ending) = self.control_answer(kind, request);
        let written = writeln!(&connection.pipe, "{}", finish(body, id)).is_ok();
        if let Some(reason) = ending {
            // Answered first: the shutdown may wait for the running job.
            let core = self.clone();
            std::thread::spawn(move || core.shutdown(reason));
        }
        written
    }

    /// The answer to a control request, and the end it asks for.
    fn control_answer(
        &self,
        kind: &str,
        request: &serde_json::Value,
    ) -> (serde_json::Value, Option<Ending>) {
        let ok = || serde_json::json!({ "ok": true });
        let bad = || serde_json::json!({ "ok": false, "err": "bad_request" });
        let body = match kind {
            "hello" => {
                let clients = lock(&self.clients);
                serde_json::json!({
                    "ok": true,
                    "version": env!("CARGO_PKG_VERSION"),
                    "build": self.build,
                    "sid": self.sid,
                    "admin": self.admin,
                    "pid": std::process::id(),
                    "window_pid": clients.window_pid().unwrap_or(0),
                    "spare_pid": clients.spare_pid().unwrap_or(0),
                })
            }
            "ping" => ok(),
            "stats" => imp::stats(),
            // The same path as a click on the icon.
            "open_window" => match open_page(request) {
                Some(page) => {
                    // The launcher at sign-in, once this resident serves.
                    if request["signed_in"] == true {
                        self.signed_in.store(true, Ordering::SeqCst);
                    }
                    self.dispatch(TrayInput::Open, now_us(), page);
                    ok()
                }
                None => bad(),
            },
            "settings_changed" => {
                let language = serde_json::from_value::<Language>(request["language"].clone());
                // Optional: without it, the click stays as it is.
                let click = request.get("single_click");
                match (language, click.map(serde_json::Value::as_bool)) {
                    (Err(_), _) | (_, Some(None)) => bad(),
                    (Ok(language), click) => {
                        if let Some(single) = click.flatten() {
                            self.single_click.store(single, Ordering::SeqCst);
                        }
                        // Optional too.
                        let battery = serde_json::from_value(request["battery"].clone());
                        if let Ok::<afla_core::battery_icon::Look, _>(battery) = battery {
                            crate::mouse_watch::read_battery_every(battery.reads_every());
                            self.battery.set(battery);
                        }
                        // Optional too.
                        let lights = request.get("lights").cloned();
                        if let Some(Ok(lights)) = lights.map(serde_json::from_value) {
                            draw_on_keyboard(lights);
                        }
                        *lock(&self.language) = language;
                        afla_core::format::set_english(language == Language::En);
                        self.show_tooltip();
                        ok()
                    }
                }
            }
            "exit" => return (ok(), Some(Ending::Exit)),
            "quit" => return (ok(), Some(Ending::Quit)),
            "dev_tray_click" if self.debug => match dev_click(request) {
                Some(input) => {
                    self.dispatch(input, now_us(), None);
                    ok()
                }
                None => bad(),
            },
            _ => serde_json::json!({ "ok": false, "err": "unknown_command" }),
        };
        (body, None)
    }

    /// An administrator request: queued for the worker, with a beat line
    /// every `beat` until the answer comes. False once the window is gone.
    fn run_job(&self, id: u64, line: String, connection: &Connection) -> bool {
        let mut writer = &connection.pipe;
        let exiting = || finish(serde_json::json!({ "ok": false, "err": "exiting" }), id);
        let (reply, answered) = std::sync::mpsc::channel();
        let job = Job {
            id,
            line,
            client: connection.client.clone(),
            reply,
        };
        if self.jobs.send(job).is_err() {
            return writeln!(writer, "{}", exiting()).is_ok();
        }
        loop {
            match answered.recv_timeout(self.beat) {
                Ok(reply) => return writeln!(writer, "{reply}").is_ok(),
                Err(RecvTimeoutError::Timeout) => {
                    // The window went away: the job still ends properly in
                    // the worker, and its answer goes nowhere.
                    if writeln!(writer, "{}", beat(id)).is_err() {
                        return false;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return writeln!(writer, "{}", exiting()).is_ok();
                }
            }
        }
    }

    /// Makes `connection` the events connection of its window, or of the
    /// `spare`, and writes its pushes. After the answer this thread never
    /// reads it again: a push written behind a pending read would wait for
    /// it. It ends when the client's process ends or a push can't be written;
    /// the inputs whose pushes did not arrive go back to the dispatcher once.
    /// A second spare is refused.
    fn subscribe(&self, connection: &Connection, id: u64, spare: bool) {
        let (sender, inbox) = std::sync::mpsc::channel();
        lock(&self.events).insert(connection.id, sender.clone());
        // The pid Windows gives for the pipe's client, never one it claims.
        let pid = connection.client.pid;
        let taken = {
            let mut clients = lock(&self.clients);
            if spare {
                // An ending resident has told its spare already.
                !self.closing.load(Ordering::SeqCst) && clients.spare_ready(connection.id, pid)
            } else {
                clients.subscribed(connection.id, pid);
                true
            }
        };
        let answer = if taken {
            serde_json::json!({ "ok": true })
        } else {
            serde_json::json!({ "ok": false, "err": "spare_waiting" })
        };
        let mut writer = &connection.pipe;
        let mut failed = None;
        if writeln!(writer, "{}", finish(answer, id)).is_ok() && taken {
            let watch = imp::watch_process(connection.client.pid).map(Arc::new);
            if let Some(watch) = watch.clone() {
                std::thread::spawn(move || {
                    if watch.wait() {
                        let _ = sender.send(Event::Gone);
                    }
                });
            }
            while let Ok(Event::Push { line, origin }) = inbox.recv() {
                if writer.write_all(format!("{line}\n").as_bytes()).is_err() {
                    failed = origin;
                    break;
                }
            }
            if let Some(watch) = watch {
                watch.cancel();
            }
        }
        // Its place goes first, so an input sent back finds no window there.
        {
            let mut clients = lock(&self.clients);
            clients.disconnected(connection.id);
            lock(&self.events).remove(&connection.id);
        }
        let queued = inbox.try_iter().filter_map(|event| match event {
            Event::Push { origin, .. } => origin,
            Event::Gone => None,
        });
        for origin in failed.into_iter().chain(queued) {
            self.send_back(origin);
        }
    }

    /// Ends the resident, once whoever asks; nothing relies on Drop, which
    /// process::exit would skip.
    /// 1. No new job is taken.
    /// 2. On `exit` the windows are told, and given WINDOWS_WITHIN to go;
    ///    on `exit` and `quit` the spare too: it holds the program's file,
    ///    which an update or the uninstaller removes once the resident ends.
    /// 3. The running job may finish: WORK_WITHIN, or SESSION_END_WITHIN at
    ///    the end of the Windows session.
    /// 4. The icon goes, and with it `tray::run`.
    fn shutdown(&self, reason: Ending) {
        if self.closing.swap(true, Ordering::SeqCst) {
            return;
        }
        self.work.refuse();
        if reason != Ending::SessionEnd {
            let windows = reason == Ending::Exit;
            let line = encode_push(&Push::Exit);
            {
                let clients = lock(&self.clients);
                let events = lock(&self.events);
                let told = if windows {
                    clients.window_conns()
                } else {
                    Vec::new()
                };
                for conn in told.into_iter().chain(clients.spare_conn()) {
                    if let Some(inbox) = events.get(&conn) {
                        let line = line.clone();
                        let _ = inbox.send(Event::Push { line, origin: None });
                    }
                }
            }
            let since = Instant::now();
            let left = || {
                let clients = lock(&self.clients);
                clients.spare_conn().is_some() || windows && !clients.window_conns().is_empty()
            };
            while left() && since.elapsed() < WINDOWS_WITHIN {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let within = if reason == Ending::SessionEnd {
            SESSION_END_WITHIN
        } else {
            WORK_WITHIN
        };
        if !self.work.wait_idle(within) {
            eprintln!("Resident: ending while a job still runs");
        }
        self.battery.close();
        crate::key_show::close();
        let mut slot = lock(&self.icon);
        slot.closed = true;
        if let Some(icon) = &slot.icon {
            icon.close();
        }
        self.ended.notify_all();
    }
}

/// The page of `open_window`: Some(None) for none, None when it is no page.
fn open_page(request: &serde_json::Value) -> Option<Option<OpenPage>> {
    match request.get("page") {
        None | Some(serde_json::Value::Null) => Some(None),
        Some(page) => serde_json::from_value(page.clone()).ok().map(Some),
    }
}

/// The click a `dev_tray_click` stands for.
fn dev_click(request: &serde_json::Value) -> Option<TrayInput> {
    let at = |field: &str| i32::try_from(request.get(field)?.as_i64()?).ok();
    match request["input"].as_str()? {
        "open" => Some(TrayInput::Open),
        "menu" => Some(TrayInput::Menu {
            x: at("x")?,
            y: at("y")?,
        }),
        _ => None,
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
    use windows::core::{HSTRING, Owned, PCWSTR, PWSTR};

    fn token_info<T>(
        class: windows::Win32::Security::TOKEN_INFORMATION_CLASS,
    ) -> Result<Vec<u8>, String> {
        token_info_of::<T>(*own_token()?, class)
    }

    /// This process's token, to ask about it.
    fn own_token() -> Result<Owned<HANDLE>, String> {
        let mut token = HANDLE::default();
        // SAFETY: the handle it gives is closed once, by `Owned`.
        unsafe {
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
                .map_err(|error| error.to_string())?;
            Ok(Owned::new(token))
        }
    }

    fn token_info_of<T>(
        token: HANDLE,
        class: windows::Win32::Security::TOKEN_INFORMATION_CLASS,
    ) -> Result<Vec<u8>, String> {
        // SAFETY: the buffer is sized by the first call.
        unsafe {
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
            result.map_err(|error| error.to_string())?;
            Ok(buffer)
        }
    }

    /// The SID of the account this process runs as, as text (S-1-5-21-...).
    pub fn current_sid() -> Result<String, String> {
        user_sid(*own_token()?)
    }

    fn user_sid(token: HANDLE) -> Result<String, String> {
        let buffer = token_info_of::<TOKEN_USER>(token, TokenUser)?;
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
        own_token()
            .and_then(|token| elevated(*token))
            .unwrap_or(false)
    }

    fn elevated(token: HANDLE) -> Result<bool, String> {
        let buffer = token_info_of::<TOKEN_ELEVATION>(token, TokenElevation)?;
        // SAFETY: the buffer holds a TOKEN_ELEVATION.
        let elevation =
            unsafe { std::ptr::read_unaligned(buffer.as_ptr() as *const TOKEN_ELEVATION) };
        Ok(elevation.TokenIsElevated != 0)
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
    pub fn is_trusted_server(pid: u32) -> bool {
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
    pub fn is_trusted_client(pid: u32) -> bool {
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

    pub fn session_id(pid: u32) -> Option<u32> {
        use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
        let mut session = 0u32;
        // SAFETY: the out value lives for the call.
        unsafe { ProcessIdToSessionId(pid, &mut session) }.ok()?;
        Some(session)
    }

    /// Whether the pipe `name` exists, without connecting to it. Only "no
    /// such pipe" says it is free; an instance waiting, every instance busy
    /// or any other error count as held, the safe side for the installer.
    pub fn name_held(name: &str) -> bool {
        use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
        use windows::Win32::System::Pipes::WaitNamedPipeW;
        let name = HSTRING::from(name);
        // SAFETY: the name outlives the call.
        let waiting = unsafe { WaitNamedPipeW(&name, 1) }.as_bool();
        waiting || windows::core::Error::from_thread().code() != ERROR_FILE_NOT_FOUND.to_hresult()
    }

    /// The link time stamp and the image size of this program's PE header.
    pub fn image_stamp() -> Option<(u32, u32)> {
        use windows::Win32::System::Diagnostics::Debug::IMAGE_NT_HEADERS64;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::SystemServices::{
            IMAGE_DOS_HEADER, IMAGE_DOS_SIGNATURE, IMAGE_NT_SIGNATURE,
        };
        // SAFETY: the program's own image stays mapped while it runs; the
        // headers are read where its DOS header points, each signature
        // checked, without assuming any alignment.
        unsafe {
            let base = GetModuleHandleW(PCWSTR::null()).ok()?.0 as *const u8;
            let dos = std::ptr::read_unaligned(base.cast::<IMAGE_DOS_HEADER>());
            if dos.e_magic != IMAGE_DOS_SIGNATURE {
                return None;
            }
            let nt = std::ptr::read_unaligned(
                base.offset(dos.e_lfanew as isize)
                    .cast::<IMAGE_NT_HEADERS64>(),
            );
            (nt.Signature == IMAGE_NT_SIGNATURE)
                .then_some((nt.FileHeader.TimeDateStamp, nt.OptionalHeader.SizeOfImage))
        }
    }

    /// One instance of the resident's pipe `name`, for the user `sid` and
    /// SYSTEM only, as in `accept`. `first`: fails if anyone already holds
    /// the name. Every instance allows the same number of instances, as
    /// Windows requires.
    pub fn create_instance(name: &str, sid: &str, first: bool) -> std::io::Result<File> {
        use windows::Win32::Storage::FileSystem::FILE_FLAG_FIRST_PIPE_INSTANCE;
        let sddl = HSTRING::from(format!("D:P(A;;GA;;;{sid})(A;;GA;;;SY)S:(ML;;NW;;;ME)"));
        let open_mode = if first {
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            PIPE_ACCESS_DUPLEX
        };
        // SAFETY: the descriptor is freed with LocalFree; the pipe handle is
        // given to a File, which closes it.
        unsafe {
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &sddl,
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
            .map_err(std::io::Error::other)?;
            let attributes = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor.0,
                bInheritHandle: false.into(),
            };
            let pipe = CreateNamedPipeW(
                &HSTRING::from(name),
                open_mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                afla_core::tray::PIPE_INSTANCES,
                4096,
                4096,
                0,
                Some(&attributes),
            );
            // Taken before LocalFree can change it.
            let error = std::io::Error::last_os_error();
            let _ = LocalFree(Some(HLOCAL(descriptor.0)));
            if pipe.is_invalid() {
                return Err(error);
            }
            Ok(File::from_raw_handle(pipe.0))
        }
    }

    fn raw(pipe: &File) -> HANDLE {
        use std::os::windows::io::AsRawHandle;
        HANDLE(pipe.as_raw_handle())
    }

    /// Waits for a client on this instance; one that came first counts.
    pub fn connect(pipe: &File) -> std::io::Result<()> {
        // SAFETY: the handle belongs to `pipe`, alive for the call.
        match unsafe { ConnectNamedPipe(raw(pipe), None) } {
            Err(error) if error.code() != ERROR_PIPE_CONNECTED.to_hresult() => {
                Err(std::io::Error::other(error))
            }
            _ => Ok(()),
        }
    }

    /// Hangs up on this instance's client; the instance can wait again.
    pub fn disconnect(pipe: &File) {
        use windows::Win32::System::Pipes::DisconnectNamedPipe;
        // SAFETY: the handle belongs to `pipe`, alive for the call.
        let _ = unsafe { DisconnectNamedPipe(raw(pipe)) };
    }

    pub fn client_pid(pipe: &File) -> Option<u32> {
        let mut pid = 0u32;
        // SAFETY: the handle belongs to `pipe`, alive for the call.
        unsafe { GetNamedPipeClientProcessId(raw(pipe), &mut pid) }.ok()?;
        Some(pid)
    }

    pub fn server_pid(pipe: &File) -> std::io::Result<u32> {
        let mut pid = 0u32;
        // SAFETY: the handle belongs to `pipe`, alive for the call.
        unsafe { GetNamedPipeServerProcessId(raw(pipe), &mut pid) }
            .map_err(std::io::Error::other)?;
        Ok(pid)
    }

    /// Opens the pipe `name` as a client the server may identify but never
    /// impersonate: std asks for no quality of service by default, which
    /// would let a server act as this window.
    pub fn open_client(name: &str) -> Result<File, super::OpenError> {
        use super::OpenError;
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Foundation::{
            ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY,
        };
        use windows::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;
        use windows::Win32::System::Pipes::WaitNamedPipeW;
        let mut waits = 0;
        loop {
            let opened = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .security_qos_flags(SECURITY_IDENTIFICATION.0)
                .open(name);
            let error = match opened {
                Ok(pipe) => return Ok(pipe),
                Err(error) => error,
            };
            match error.raw_os_error().map(|code| code as u32) {
                Some(code) if code == ERROR_FILE_NOT_FOUND.0 => return Err(OpenError::NotRunning),
                // Someone else's pipe, closed to this user.
                Some(code) if code == ERROR_ACCESS_DENIED.0 => return Err(OpenError::Untrusted),
                // Every instance is taken for the moment.
                Some(code) if code == ERROR_PIPE_BUSY.0 && waits < 3 => {
                    waits += 1;
                    // SAFETY: the name outlives the call.
                    let _ = unsafe { WaitNamedPipeW(&HSTRING::from(name), 2_000) };
                }
                _ => return Err(OpenError::Failed(error.to_string())),
            }
        }
    }

    /// Cancels the read `thread` is waiting in, if any.
    pub fn cancel_io(thread: &std::thread::JoinHandle<()>) {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::System::IO::CancelSynchronousIo;
        // SAFETY: the handle belongs to `thread`, alive for the call; with
        // nothing to cancel the call fails, which is fine.
        let _ = unsafe { CancelSynchronousIo(HANDLE(thread.as_raw_handle())) };
    }

    /// Whether process `pid` ends within `within`, or is already gone.
    pub fn wait_process(pid: u32, within: std::time::Duration) -> bool {
        use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{PROCESS_SYNCHRONIZE, WaitForSingleObject};
        let millis = within.as_millis().min(u128::from(u32::MAX - 1)) as u32;
        // SAFETY: each handle is closed before returning.
        unsafe {
            match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                Ok(process) => {
                    let gone = WaitForSingleObject(process, millis) == WAIT_OBJECT_0;
                    let _ = CloseHandle(process);
                    gone
                }
                // To verify: an elevated resident may refuse to be waited on
                // by a window without the administrator. Its exit code can be
                // read: `is_trusted_server` already relies on that right.
                Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => {
                    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                    else {
                        return false;
                    };
                    let since = std::time::Instant::now();
                    let gone = loop {
                        let mut code = 0u32;
                        if GetExitCodeProcess(process, &mut code).is_ok()
                            && code != STILL_ACTIVE.0 as u32
                        {
                            break true;
                        }
                        if since.elapsed() >= within {
                            break false;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    };
                    let _ = CloseHandle(process);
                    gone
                }
                // No process has this id any more.
                Err(_) => true,
            }
        }
    }

    /// Ends the stuck resident `pid` if `may_end` allows it (`server`: its
    /// pipe's server, None when the pipe could not be opened), then waits up
    /// to `within` for it to be gone. The image is read through the open
    /// handle: its number can't pass to another process meanwhile.
    pub fn end_stuck(pid: u32, server: Option<u32>, within: std::time::Duration) {
        use windows::Win32::System::Threading::{
            PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
        };
        let access = PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        let millis = within.as_millis().min(u128::from(u32::MAX - 1)) as u32;
        // SAFETY: the handle is closed before returning.
        unsafe {
            let Ok(process) = OpenProcess(access, false, pid) else {
                return;
            };
            let trusted = image_of_handle(process)
                .is_some_and(|image| is_own_path(&image) || is_protected_copy(&image));
            if super::may_end(trusted, server, pid) && TerminateProcess(process, 1).is_ok() {
                WaitForSingleObject(process, millis);
            }
            let _ = CloseHandle(process);
        }
    }

    /// A wait for a process's end that another thread can call off.
    pub struct ProcessWatch {
        /// The handles as plain numbers, so the watch crosses threads.
        process: isize,
        cancel: isize,
    }

    /// Watches process `pid`; None if it can't be opened for that.
    pub fn watch_process(pid: u32) -> Option<ProcessWatch> {
        use windows::Win32::System::Threading::{CreateEventW, PROCESS_SYNCHRONIZE};
        // SAFETY: each handle goes to the watch, which closes it, or is
        // closed here.
        unsafe {
            let process = OpenProcess(PROCESS_SYNCHRONIZE, false, pid).ok()?;
            match CreateEventW(None, true, false, PCWSTR::null()) {
                Ok(cancel) => Some(ProcessWatch {
                    process: process.0 as isize,
                    cancel: cancel.0 as isize,
                }),
                Err(_) => {
                    let _ = CloseHandle(process);
                    None
                }
            }
        }
    }

    impl ProcessWatch {
        /// Blocks until the process ends (true) or the watch is called off.
        pub fn wait(&self) -> bool {
            use windows::Win32::Foundation::WAIT_OBJECT_0;
            use windows::Win32::System::Threading::{INFINITE, WaitForMultipleObjects};
            let handles = [
                HANDLE(self.process as *mut _),
                HANDLE(self.cancel as *mut _),
            ];
            // SAFETY: both handles stay open until the watch is dropped.
            unsafe { WaitForMultipleObjects(&handles, false, INFINITE) == WAIT_OBJECT_0 }
        }

        pub fn cancel(&self) {
            use windows::Win32::System::Threading::SetEvent;
            // SAFETY: the event stays open until the watch is dropped.
            let _ = unsafe { SetEvent(HANDLE(self.cancel as *mut _)) };
        }
    }

    impl Drop for ProcessWatch {
        fn drop(&mut self) {
            // SAFETY: both handles came from watch_process and are closed once.
            unsafe {
                let _ = CloseHandle(HANDLE(self.process as *mut _));
                let _ = CloseHandle(HANDLE(self.cancel as *mut _));
            }
        }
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
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        launch_through_shell(&exe, parameters)
    }

    /// Starts `exe` with `parameters` through Explorer, shown normally. COM
    /// is set up on the calling thread and taken down before returning.
    pub fn launch_through_shell(exe: &std::path::Path, parameters: &str) -> Result<(), String> {
        use windows::Win32::System::Com::{
            COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
        };
        // SAFETY: paired with CoUninitialize below, after every COM object
        // of the call is gone.
        let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let result = shell_execute(exe, parameters);
        if init.is_ok() {
            // SAFETY: this thread's own successful CoInitializeEx.
            unsafe { CoUninitialize() };
        }
        result
    }

    fn shell_execute(exe: &std::path::Path, parameters: &str) -> Result<(), String> {
        use std::mem::ManuallyDrop;
        use windows::Win32::System::Com::{
            CLSCTX_LOCAL_SERVER, CoCreateInstance, IDispatch, IServiceProvider,
        };
        use windows::Win32::System::Variant::{VARIANT, VT_BSTR, VT_I4, VariantClear};
        use windows::Win32::UI::Shell::{
            IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellWindows,
            SID_STopLevelBrowser, SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellWindows,
        };
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{BSTR, Interface};

        let text = |error: windows::core::Error| error.to_string();
        // SAFETY: COM calls on a thread the caller set up; the VARIANT
        // holding a BSTR is cleared below.
        unsafe {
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
            let mut show = VARIANT::default();
            (*show.Anonymous.Anonymous).vt = VT_I4;
            (*show.Anonymous.Anonymous).Anonymous.lVal = SW_SHOWNORMAL.0;
            let result = shell.ShellExecute(
                &BSTR::from(exe.to_string_lossy().as_ref()),
                &args,
                &empty,
                &empty,
                &show,
            );
            let _ = VariantClear(&mut args);
            result.map_err(text)
        }
    }

    /// Starts `exe` with `parameters` as a child of this elevated process but
    /// with the desktop shell's rights. Refused unless the shell runs as this
    /// same account and without the administrator. Returns its pid.
    pub fn launch_beneath(exe: &std::path::Path, parameters: &str) -> Result<u32, String> {
        use windows::Win32::Security::{
            DuplicateTokenEx, SecurityImpersonation, TOKEN_ADJUST_DEFAULT, TOKEN_ADJUST_SESSIONID,
            TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TokenPrimary,
        };
        use windows::Win32::System::Threading::{
            CREATE_PROCESS_LOGON_FLAGS, CreateProcessWithTokenW, PROCESS_INFORMATION, STARTUPINFOW,
        };
        use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
        let text = |error: windows::core::Error| error.to_string();
        // SAFETY: every handle opened here is owned by an `Owned` and closed
        // once; the strings and structures live until the calls return.
        unsafe {
            let mut shell_pid = 0u32;
            GetWindowThreadProcessId(GetShellWindow(), Some(&mut shell_pid));
            if shell_pid == 0 {
                return Err("no desktop shell".into());
            }
            let shell = Owned::new(
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, shell_pid).map_err(text)?,
            );
            let mut token = Owned::new(HANDLE::default());
            OpenProcessToken(*shell, TOKEN_DUPLICATE | TOKEN_QUERY, &mut *token).map_err(text)?;
            if elevated(*token)? || user_sid(*token)? != current_sid()? {
                return Err("the desktop shell has other rights".into());
            }
            let mut own = Owned::new(HANDLE::default());
            DuplicateTokenEx(
                *token,
                TOKEN_QUERY
                    | TOKEN_DUPLICATE
                    | TOKEN_ASSIGN_PRIMARY
                    | TOKEN_ADJUST_DEFAULT
                    | TOKEN_ADJUST_SESSIONID,
                None,
                SecurityImpersonation,
                TokenPrimary,
                &mut *own,
            )
            .map_err(text)?;
            let (application, mut command) = command_line(exe, parameters);
            let startup = STARTUPINFOW {
                cb: std::mem::size_of::<STARTUPINFOW>() as u32,
                ..Default::default()
            };
            let mut info = PROCESS_INFORMATION::default();
            CreateProcessWithTokenW(
                *own,
                CREATE_PROCESS_LOGON_FLAGS(0),
                PCWSTR(application.as_ptr()),
                Some(PWSTR(command.as_mut_ptr())),
                window_flags(),
                None,
                PCWSTR::null(),
                &startup,
                &mut info,
            )
            .map_err(text)?;
            drop((Owned::new(info.hThread), Owned::new(info.hProcess)));
            Ok(info.dwProcessId)
        }
    }

    /// Starts `exe` with `parameters` and this process's own rights, but as
    /// a child of `parent`, as Windows does for a program it starts as
    /// administrator. Refused unless `parent` runs as this same account.
    /// Returns its pid.
    pub fn launch_as_child_of(
        parent: u32,
        exe: &std::path::Path,
        parameters: &str,
    ) -> Result<u32, String> {
        use windows::Win32::Security::{TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE};
        use windows::Win32::System::Threading::{
            CreateProcessAsUserW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
            InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
            PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, PROCESS_CREATE_PROCESS, PROCESS_INFORMATION,
            STARTUPINFOEXW, STARTUPINFOW, UpdateProcThreadAttribute,
        };
        let text = |error: windows::core::Error| error.to_string();
        let folder = HSTRING::from(exe.parent().unwrap_or(exe).as_os_str());
        // SAFETY: every handle opened here is owned by an `Owned` and closed
        // once; the attribute list, the handle it points to, the strings and
        // the structures live until the calls return.
        unsafe {
            let process = Owned::new(
                OpenProcess(
                    PROCESS_CREATE_PROCESS | PROCESS_QUERY_LIMITED_INFORMATION,
                    false,
                    parent,
                )
                .map_err(text)?,
            );
            let mut theirs = Owned::new(HANDLE::default());
            OpenProcessToken(*process, TOKEN_QUERY, &mut *theirs).map_err(text)?;
            if user_sid(*theirs)? != current_sid()? {
                return Err("the window is another account's".into());
            }
            // Without a token of its own the child would get the parent's.
            let mut own = Owned::new(HANDLE::default());
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY,
                &mut *own,
            )
            .map_err(text)?;
            let mut size = 0usize;
            // Fails by design: it only says how much room the list needs.
            let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
            let mut room = vec![0u64; size.div_ceil(8)];
            let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr().cast());
            InitializeProcThreadAttributeList(Some(list), 1, None, &mut size).map_err(text)?;
            let parent_handle: HANDLE = *process;
            let (application, mut command) = command_line(exe, parameters);
            let mut info = PROCESS_INFORMATION::default();
            let started = UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                Some((&raw const parent_handle).cast()),
                std::mem::size_of::<HANDLE>(),
                None,
                None,
            )
            .and_then(|()| {
                let startup = STARTUPINFOEXW {
                    StartupInfo: STARTUPINFOW {
                        cb: std::mem::size_of::<STARTUPINFOEXW>() as u32,
                        ..Default::default()
                    },
                    lpAttributeList: list,
                };
                CreateProcessAsUserW(
                    Some(*own),
                    PCWSTR(application.as_ptr()),
                    Some(PWSTR(command.as_mut_ptr())),
                    None,
                    None,
                    false,
                    window_flags() | EXTENDED_STARTUPINFO_PRESENT,
                    None,
                    PCWSTR(folder.as_ptr()),
                    &startup.StartupInfo,
                    &mut info,
                )
            });
            DeleteProcThreadAttributeList(list);
            started.map_err(text)?;
            drop((Owned::new(info.hThread), Owned::new(info.hProcess)));
            Ok(info.dwProcessId)
        }
    }

    /// `exe` and the command line that starts it with `parameters`, both
    /// ended by a zero.
    fn command_line(exe: &std::path::Path, parameters: &str) -> (Vec<u16>, Vec<u16>) {
        use std::os::windows::ffi::OsStrExt;
        let application = exe.as_os_str().encode_wide().chain([0]).collect();
        let command = std::iter::once(u16::from(b'"'))
            .chain(exe.as_os_str().encode_wide())
            .chain(format!("\" {parameters}").encode_utf16())
            .chain([0])
            .collect();
        (application, command)
    }

    /// Development builds start without a console.
    fn window_flags() -> windows::Win32::System::Threading::PROCESS_CREATION_FLAGS {
        use windows::Win32::System::Threading::{CREATE_NO_WINDOW, PROCESS_CREATION_FLAGS};
        if cfg!(debug_assertions) {
            CREATE_NO_WINDOW
        } else {
            PROCESS_CREATION_FLAGS(0)
        }
    }

    /// Starts `exe` with `parameters` as a child of this process, shown
    /// normally (development builds: without a console). Returns its pid.
    pub fn launch_plain(exe: &std::path::Path, parameters: &str) -> Result<u32, String> {
        use windows::Win32::System::Threading::{
            CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW,
        };
        let (application, mut command) = command_line(exe, parameters);
        let startup = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut info = PROCESS_INFORMATION::default();
        // SAFETY: the strings and structures live until the call returns;
        // both handles it gives are closed here.
        unsafe {
            CreateProcessW(
                PCWSTR(application.as_ptr()),
                Some(PWSTR(command.as_mut_ptr())),
                None,
                None,
                false,
                window_flags(),
                None,
                PCWSTR::null(),
                &startup,
                &mut info,
            )
            .map_err(|error| error.to_string())?;
            let _ = CloseHandle(info.hThread);
            let _ = CloseHandle(info.hProcess);
        }
        Ok(info.dwProcessId)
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
    pub fn bytes_waiting(_pipe: &std::fs::File) -> std::io::Result<u32> {
        Err(std::io::Error::other("Windows only"))
    }
    pub fn launch(_parameters: &str, _admin: bool) -> Result<Process, super::StartError> {
        Err(super::StartError::Failed("Windows only".into()))
    }
    pub fn launch_through_shell(_exe: &std::path::Path, _parameters: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn launch_plain(_exe: &std::path::Path, _parameters: &str) -> Result<u32, String> {
        Err("Windows only".into())
    }
    pub fn launch_as_child_of(_: u32, _: &std::path::Path, _: &str) -> Result<u32, String> {
        Err("Windows only".into())
    }
    pub fn launch_beneath(_exe: &std::path::Path, _parameters: &str) -> Result<u32, String> {
        Err("Windows only".into())
    }
    pub fn launch_unelevated(_parameters: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn is_trusted_server(_pid: u32) -> bool {
        false
    }
    pub fn is_trusted_client(_pid: u32) -> bool {
        false
    }
    pub fn session_id(_pid: u32) -> Option<u32> {
        None
    }
    pub fn name_held(_name: &str) -> bool {
        false
    }
    pub fn image_stamp() -> Option<(u32, u32)> {
        None
    }
    pub fn create_instance(
        _name: &str,
        _sid: &str,
        _first: bool,
    ) -> std::io::Result<std::fs::File> {
        Err(std::io::Error::other("Windows only"))
    }
    pub fn connect(_pipe: &std::fs::File) -> std::io::Result<()> {
        Err(std::io::Error::other("Windows only"))
    }
    pub fn disconnect(_pipe: &std::fs::File) {}
    pub fn client_pid(_pipe: &std::fs::File) -> Option<u32> {
        None
    }
    pub fn server_pid(_pipe: &std::fs::File) -> std::io::Result<u32> {
        Err(std::io::Error::other("Windows only"))
    }
    pub fn open_client(_name: &str) -> Result<std::fs::File, super::OpenError> {
        Err(super::OpenError::Failed("Windows only".into()))
    }
    pub fn cancel_io(_thread: &std::thread::JoinHandle<()>) {}
    pub fn wait_process(_pid: u32, _within: std::time::Duration) -> bool {
        false
    }
    pub fn end_stuck(_pid: u32, _server: Option<u32>, _within: std::time::Duration) {}
    pub struct ProcessWatch;
    pub fn watch_process(_pid: u32) -> Option<ProcessWatch> {
        None
    }
    impl ProcessWatch {
        pub fn wait(&self) -> bool {
            false
        }
        pub fn cancel(&self) {}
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
    fn tasks_and_logs_say_what_changed() {
        let what = |request: &str| line(request, r#"{"ok":true}"#).unwrap()["what"].clone();
        assert_eq!(
            what(r#"{"kind":"task_set","path":"\\A","on":false}"#),
            r"\A (off)"
        );
        assert_eq!(
            what(r#"{"kind":"task_run","path":"\\A","run":true}"#),
            r"\A (start)"
        );
        assert_eq!(what(r#"{"kind":"task_restore","path":"\\A"}"#), r"\A");
        assert_eq!(
            what(r#"{"kind":"log_clear","log":"System"}"#),
            "System (clear)"
        );
        assert_eq!(what(r#"{"kind":"log_set","log":"X","on":true}"#), "X (on)");
        assert!(line(r#"{"kind":"security_events"}"#, "{}").is_none());
    }

    #[test]
    fn a_restore_point_is_logged_only_when_one_was_made() {
        let made = |what: &str, made: bool| {
            let request = format!(r#"{{"kind":"restore_point","what":"{what}"}}"#);
            line(&request, &format!(r#"{{"ok":true,"made":{made}}}"#))
        };
        assert!(made("last", false).is_none() && made("first", false).is_none());
        assert_eq!(made("first", true).unwrap()["what"], "restore point");
        let copy = |what: &str| {
            let request = format!(r#"{{"kind":"driver_copy","what":"{what}"}}"#);
            line(&request, r#"{"ok":true}"#)
        };
        assert_eq!(copy("put_back").unwrap()["what"], "put_back");
        assert!(copy(r"C:\\x").is_none());
    }

    /// Nothing changes: each is refused before Windows is asked, or for a
    /// name Windows doesn't have.
    #[test]
    fn incomplete_or_unknown_tasks_and_logs_are_refused() {
        let kit = std::env::temp_dir().join(format!("afla-refused-{}", std::process::id()));
        let mut admin = super::AdminTweaks::new("S-1-5-21-0", kit.clone());
        for request in [
            r#"{"kind":"task_set","path":"\\no such task"}"#,
            r#"{"kind":"task_set","path":"\\no such task","on":false}"#,
            r#"{"kind":"task_restore","path":"\\no such task"}"#,
            r#"{"kind":"task_run","path":"\\no such task","run":true}"#,
            r#"{"kind":"log_set","log":"no such log","on":true}"#,
            r#"{"kind":"log_set","log":"System"}"#,
            r#"{"kind":"log_set","log":"System","max_bytes":5}"#,
            r#"{"kind":"log_restore","log":"System"}"#,
            r#"{"kind":"log_restore","log":"Security"}"#,
            r#"{"kind":"log_set","log":"Security","max_bytes":1048576}"#,
            r#"{"kind":"security_events","ids":"1 or 1=1"}"#,
            r#"{"kind":"maker_install"}"#,
            r#"{"kind":"maker_install","wish":{"card":"none","version":"1","studio":false}}"#,
            r#"{"kind":"driver_clean_prepare"}"#,
            r#"{"kind":"keys_approve"}"#,
            r#"{"kind":"keys_approve","keys":"C:\\x"}"#,
            r#"{"kind":"card_turn_on"}"#,
            r#"{"kind":"card_turn_on","card":"none"}"#,
            r#"{"kind":"driver_package_remove","vendor":"C:\\x"}"#,
            // A list of kept folders it can't read never becomes an empty one.
            r#"{"kind":"cleanup_run","items":[],"rules":{"keep":7}}"#,
            r#"{"kind":"driver_copy"}"#,
            r#"{"kind":"driver_copy","what":"C:\\x"}"#,
        ] {
            let (reply, ending) = super::answer(1, request, &mut admin);
            let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
            assert_eq!(reply["ok"], false, "{request}");
            assert!(!ending);
        }
        assert!(!kit.exists());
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
        let drivers = line(
            r#"{"kind":"drivers_install","updates":[{"id":"x","revision":1}]}"#,
            r#"{"ok":true}"#,
        )
        .unwrap();
        assert_eq!(drivers["what"], 1);
        assert_eq!(cleanup["ok"], false);
        assert_eq!(cleanup["from"], "");
        assert!(!cleanup["what"].to_string().contains("bogus"));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::Client;
    use std::io::Write;
    use std::time::{Duration, Instant};

    /// The parent Windows records is the chosen process, not this one, and
    /// the child keeps this process's rights.
    #[test]
    #[cfg(windows)]
    fn a_program_can_be_started_as_the_child_of_another() {
        let ping = std::path::Path::new(r"C:\Windows\System32\PING.EXE");
        let mut chosen = std::process::Command::new(ping)
            .args(["-n", "20", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let child = super::imp::launch_as_child_of(chosen.id(), ping, "-n 20 127.0.0.1").unwrap();
        let mut system = sysinfo::System::new().unwrap();
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let process = system.process(sysinfo::Pid::from_u32(child)).unwrap();
        let parent = process.parent().map(sysinfo::Pid::as_u32);
        process.kill();
        let expected = chosen.id();
        chosen.kill().unwrap();
        chosen.wait().unwrap();
        assert_eq!(parent, Some(expected));
    }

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
            .await_answer(
                beat,
                super::WORK_WITHIN,
                &mut |beat: &super::serde_json::Value| {
                    items.push(beat["item"].as_str().unwrap_or_default().to_string());
                },
            )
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
        let error = client
            .await_answer(beat, super::WORK_WITHIN, &mut |_| {})
            .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        // Not after one or two missed beats: after the third.
        assert!(since.elapsed() >= beat * super::MISSED_BEATS);
        assert!(since.elapsed() < Duration::from_secs(2));
    }
}

#[cfg(test)]
mod name_tests {
    use super::{pipe_name_for, pipe_suffix};

    #[test]
    fn one_name_per_user_and_session() {
        assert_eq!(
            pipe_name_for("S-1-5-21-1-2-3-1001", 1, ""),
            r"\\.\pipe\AFLA-TWEAKS-S-1-5-21-1-2-3-1001-1"
        );
        assert_eq!(
            pipe_name_for("S-1-5-21-1-2-3-1001", 1, "-dev"),
            r"\\.\pipe\AFLA-TWEAKS-S-1-5-21-1-2-3-1001-1-dev"
        );
        assert_eq!(
            pipe_suffix(),
            if cfg!(debug_assertions) { "-dev" } else { "" }
        );
    }
}

/// Pipe tests: in this process only, on names of their own (the user's real
/// SID, whom alone the pipe's DACL lets in, and a `-test-<random>` suffix),
/// never on the app's names.
#[cfg(all(test, windows))]
mod pipe_tests {
    use super::{
        CONTROL_WITHIN, Client, Clients, Connection, Events, OpenError, Push, acquire_name,
        build_id, current_session, current_sid, decode_hello, end_running, find_at, finish, imp,
        listen, new_token, pipe_name_for, subscribe_at, wait_gone,
    };
    use afla_core::tray::{MAX_CONNECTIONS, encode_push, hello_matches};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn sid() -> String {
        current_sid().unwrap()
    }

    fn test_suffix() -> String {
        format!("-test-{}", new_token())
    }

    fn test_name() -> String {
        pipe_name_for(&sid(), current_session(), &test_suffix())
    }

    /// The name again with FIRST_PIPE_INSTANCE, tried for up to 100 ms.
    fn taken_within_100_ms(name: &str, sid: &str) -> bool {
        let since = Instant::now();
        loop {
            match imp::create_instance(name, sid, true) {
                Ok(_) => return true,
                Err(_) if since.elapsed() < Duration::from_millis(100) => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => return false,
            }
        }
    }

    /// Critique #14 of the plan, as observed on Windows 11 (10.0.26300):
    /// once the server's handles are closed, as when it is killed, its name
    /// can be taken again at once, even while a client still holds its end,
    /// with or without data it has not read. That client reads what was
    /// left, then the end; the new holder serves new clients.
    #[test]
    fn a_killed_servers_name_is_free_while_a_client_holds_it() {
        let sid = sid();
        for connected in [false, true] {
            let name = test_name();
            let server = imp::create_instance(&name, &sid, true).unwrap();
            let waiting = imp::create_instance(&name, &sid, false).unwrap();
            // The client gets in before the server waits for one.
            let mut client = imp::open_client(&name).unwrap();
            if connected {
                imp::connect(&server).unwrap();
                writeln!(&server, "{{}}").unwrap();
            }
            // The server is killed: its handles close, without a disconnect.
            drop((server, waiting));
            let again = imp::create_instance(&name, &sid, true).unwrap();
            let new_client = imp::open_client(&name).unwrap();
            imp::connect(&again).unwrap();
            let mut rest = String::new();
            client.read_to_string(&mut rest).unwrap();
            assert_eq!(rest, if connected { "{}\n" } else { "" });
            drop((again, new_client, client));
            assert!(taken_within_100_ms(&name, &sid));
        }
    }

    #[test]
    fn the_name_is_taken_once() {
        let (sid, suffix) = (sid(), test_suffix());
        let first = acquire_name(&sid, &suffix, Duration::ZERO).unwrap();
        let since = Instant::now();
        let second = acquire_name(&sid, &suffix, Duration::from_millis(250));
        assert!(since.elapsed() >= Duration::from_millis(250));
        // ERROR_ACCESS_DENIED.
        assert_eq!(second.err().and_then(|error| error.raw_os_error()), Some(5));
        drop(first);
        assert!(acquire_name(&sid, &suffix, Duration::ZERO).is_ok());
    }

    #[test]
    fn a_name_is_in_use_only_while_held() {
        let (sid, suffix) = (sid(), test_suffix());
        let name = pipe_name_for(&sid, current_session(), &suffix);
        assert!(!imp::name_held(&name));
        let held = acquire_name(&sid, &suffix, Duration::ZERO).unwrap();
        // An instance waiting.
        assert!(imp::name_held(&name));
        // Every instance busy: the wait times out.
        let client = imp::open_client(&name).unwrap();
        assert!(imp::name_held(&name));
        drop((held, client));
        assert!(!imp::name_held(&name));
    }

    #[test]
    fn nobody_serves_a_fresh_name() {
        let name = test_name();
        assert_eq!(Client::open_at(&name).err(), Some(OpenError::NotRunning));
        assert_eq!(find_at(&name).map(|found| found.is_none()), Ok(true));
        assert_eq!(subscribe_at(&name).err(), Some(OpenError::NotRunning));
        // Nothing to end.
        assert!(end_running(&name, "quit", Duration::from_millis(100)));
    }

    /// Answers `hello` as a resident of this build, and `subscribe` with two
    /// pushes before it hangs up.
    fn test_serve(connection: Connection) {
        let mut lines = BufReader::new(&connection.pipe);
        let mut writer = &connection.pipe;
        let mut line = String::new();
        let mut id = 0;
        while lines.read_line(&mut line).is_ok_and(|read| read > 0) {
            id += 1;
            let request = serde_json::from_str::<serde_json::Value>(&line).unwrap_or_default();
            line.clear();
            let kind = request["kind"].as_str().unwrap_or_default();
            let reply = match kind {
                "hello" => serde_json::json!({
                    "ok": true,
                    "version": env!("CARGO_PKG_VERSION"),
                    "build": build_id(),
                    "admin": false,
                    "pid": std::process::id(),
                    "window_pid": 0,
                }),
                "subscribe" => serde_json::json!({ "ok": true }),
                _ => serde_json::json!({ "ok": false, "err": "unknown_command" }),
            };
            if writeln!(writer, "{}", finish(reply, id)).is_err() {
                return;
            }
            if kind == "subscribe" {
                for push in [Push::ShowWindow { page: None }, Push::Exit] {
                    let _ = writeln!(writer, "{}", encode_push(&push));
                }
                return;
            }
        }
    }

    /// A listener on a fresh test name, serving with `test_serve`. Its
    /// threads last as long as the tests.
    fn test_listener() -> String {
        let name = acquire_name(&sid(), &test_suffix(), Duration::ZERO).unwrap();
        let path = name.path.clone();
        let clients = Arc::new(Mutex::new(Clients::new()));
        std::thread::spawn(move || listen(name, clients, test_serve));
        path
    }

    fn this_build(hello: &afla_core::tray::HelloInfo) -> bool {
        hello_matches(hello, false, env!("CARGO_PKG_VERSION"), &build_id(), None)
            && hello.pid == std::process::id()
    }

    #[test]
    fn three_clients_at_once_all_get_their_hello() {
        let name = test_listener();
        let mut clients: Vec<Client> = (0..3).map(|_| Client::open_at(&name).unwrap()).collect();
        for client in &mut clients {
            let hello = decode_hello(&client.ask("hello", CONTROL_WITHIN).unwrap()).unwrap();
            assert!(this_build(&hello));
        }
    }

    /// Whether a new client on `name` gets its hello.
    fn served(name: &str) -> bool {
        Client::open_at(name)
            .ok()
            .and_then(|mut client| client.ask("hello", CONTROL_WITHIN).ok())
            .is_some_and(|line| decode_hello(&line).is_some())
    }

    #[test]
    fn past_the_cap_a_client_is_hung_up_on_and_no_instance_is_lost() {
        let name = test_listener();
        let mut held: Vec<Client> = (0..MAX_CONNECTIONS)
            .map(|_| {
                let mut client = Client::open_at(&name).unwrap();
                client.ask("hello", CONTROL_WITHIN).unwrap();
                client
            })
            .collect();
        // The ninth gets in and is hung up on at once, maybe before it asked
        // who serves; not after waiting for a free instance.
        let since = Instant::now();
        match Client::open_at(&name) {
            Ok(mut ninth) => assert!(ninth.ask("hello", CONTROL_WITHIN).is_err()),
            Err(error) => assert!(matches!(error, OpenError::Failed(_))),
        }
        assert!(since.elapsed() < Duration::from_secs(1));
        // One leaves: a new client is served once its place is free.
        held.remove(0);
        let since = Instant::now();
        while !served(&name) {
            assert!(since.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn find_and_subscribe_on_a_test_listener() {
        let name = test_listener();
        let (_client, hello) = find_at(&name).unwrap().unwrap();
        assert!(this_build(&hello));
        let mut events = subscribe_at(&name).unwrap();
        assert_eq!(events.next(), Some(Push::ShowWindow { page: None }));
        assert_eq!(events.next(), Some(Push::Exit));
        assert_eq!(events.next(), None);
    }

    /// The impersonation level a server gets for the client `open` makes,
    /// after reading one line from it.
    fn impersonation_level(open: impl FnOnce(&str) -> std::fs::File) -> i32 {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Security::{
            GetTokenInformation, RevertToSelf, SECURITY_IMPERSONATION_LEVEL, TOKEN_QUERY,
            TokenImpersonationLevel,
        };
        use windows::Win32::System::Pipes::ImpersonateNamedPipeClient;
        use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};
        let sid = sid();
        let name = test_name();
        let server = imp::create_instance(&name, &sid, true).unwrap();
        let mut client = open(&name);
        writeln!(client, "{{}}").unwrap();
        // On a thread of its own: impersonating changes the thread's token.
        let level = std::thread::spawn(move || {
            imp::connect(&server).unwrap();
            // A server may impersonate only once it has read from the client.
            let mut line = [0u8; 3];
            (&server).read_exact(&mut line).unwrap();
            let mut level = SECURITY_IMPERSONATION_LEVEL::default();
            // SAFETY: the token is closed and the thread reverted before
            // anything is checked.
            let read = unsafe {
                ImpersonateNamedPipeClient(HANDLE(server.as_raw_handle())).and_then(|()| {
                    let mut token = HANDLE::default();
                    let read = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut token)
                        .and_then(|()| {
                            let mut size = 0u32;
                            GetTokenInformation(
                                token,
                                TokenImpersonationLevel,
                                Some((&mut level as *mut SECURITY_IMPERSONATION_LEVEL).cast()),
                                std::mem::size_of::<SECURITY_IMPERSONATION_LEVEL>() as u32,
                                &mut size,
                            )
                        });
                    if !token.is_invalid() {
                        let _ = CloseHandle(token);
                    }
                    let _ = RevertToSelf();
                    read
                })
            };
            read.unwrap();
            level.0
        })
        .join()
        .unwrap();
        drop(client);
        level
    }

    #[test]
    fn the_resident_may_identify_the_window_but_never_act_as_it() {
        use windows::Win32::Security::{SecurityIdentification, SecurityImpersonation};
        let level = impersonation_level(|name| Client::open_at(name).unwrap().pipe);
        assert_eq!(level, SecurityIdentification.0);
        // The control: std's default lets the server act as its client.
        let plain = impersonation_level(|name| {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(name)
                .unwrap()
        });
        assert_eq!(plain, SecurityImpersonation.0);
    }

    fn fake_events(pending: &str) -> (Events, std::io::PipeWriter) {
        let (reader, writer) = std::io::pipe().unwrap();
        let pipe = std::fs::File::from(std::os::windows::io::OwnedHandle::from(reader));
        (Events::reading(pending.as_bytes().to_vec(), pipe), writer)
    }

    #[test]
    fn pushes_are_read_in_order_and_malformed_lines_skipped() {
        let menu = Push::ShowMenu {
            x: 1800,
            y: 1060,
            at_us: 7,
        };
        // A push read together with the answer to subscribe comes first.
        let (mut events, mut writer) = fake_events(&format!("{}\n", encode_push(&menu)));
        writer
            .write_all(b"not json\n{\"v\":1,\"id\":0,\"kind\":\"bogus\"}\n")
            .unwrap();
        writeln!(writer, "{}", encode_push(&Push::Exit)).unwrap();
        drop(writer);
        assert_eq!(events.next(), Some(menu));
        assert_eq!(events.next(), Some(Push::Exit));
        assert_eq!(events.next(), None);
    }

    #[test]
    fn stop_ends_a_blocked_read_and_closes_the_handle() {
        let (events, mut writer) = fake_events("");
        let mut waiting = events.clone();
        let blocked = std::thread::spawn(move || waiting.next());
        std::thread::sleep(Duration::from_millis(100));
        let since = Instant::now();
        events.stop();
        assert!(since.elapsed() < Duration::from_secs(1));
        assert_eq!(blocked.join().unwrap(), None);
        // Nobody reads the other end any more.
        assert!(writer.write_all(b"{}\n").is_err());
    }

    #[test]
    fn wait_gone_follows_the_process() {
        let mut child = std::process::Command::new("ping")
            .args(["-n", "2", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert!(!wait_gone(std::process::id(), Duration::from_millis(50)));
        assert!(wait_gone(child.id(), Duration::from_secs(10)));
        let _ = child.wait();
    }

    #[test]
    fn only_a_copy_of_this_program_is_trusted_or_ended() {
        let mut other = std::process::Command::new("ping")
            .args(["-n", "5", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert!(super::imp::is_trusted_client(std::process::id()));
        assert!(!super::imp::is_trusted_client(other.id()));
        assert!(!super::imp::is_trusted_server(other.id()));
        // Even as the server of the pipe it was asked about.
        super::imp::end_stuck(other.id(), Some(other.id()), Duration::from_millis(200));
        let still_running = other.try_wait().unwrap().is_none();
        let _ = other.kill();
        assert!(still_running);
    }

    #[test]
    fn the_build_id_comes_from_this_programs_header() {
        let build = build_id();
        assert!(!build.is_empty() && build.len() <= 64);
        assert_eq!(build, build_id());
        // Read from the header, not the fallback.
        assert_ne!(build, "00000000-0");
        let hello =
            format!(r#"{{"ok":true,"version":"0.1.0","build":"{build}","admin":false,"pid":7}}"#);
        assert_eq!(decode_hello(&hello).map(|hello| hello.build), Some(build));
    }
}

#[cfg(test)]
mod serve_rule_tests {
    use super::{
        Job, OpenPage, Requester, TrayInput, Work, dev_click, finish, may_end, open_page, work_loop,
    };
    use serde_json::json;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    #[test]
    fn only_a_trusted_resident_serving_its_pipe_may_be_ended() {
        // (image trusted, pipe's server, pid) -> may end
        let cases = [
            (false, None, 7, false),
            (false, Some(7), 7, false),
            (true, Some(8), 7, false),
            (true, Some(7), 7, true),
            // Its pipe could not be opened: the image alone decides.
            (true, None, 7, true),
        ];
        for (trusted, server, pid, expected) in cases {
            assert_eq!(
                may_end(trusted, server, pid),
                expected,
                "{trusted} {server:?} {pid}"
            );
        }
    }

    #[test]
    fn open_window_takes_no_page_or_one_it_knows() {
        assert_eq!(open_page(&json!({ "kind": "open_window" })), Some(None));
        assert_eq!(open_page(&json!({ "page": null })), Some(None));
        assert_eq!(
            open_page(&json!({ "page": "settings" })),
            Some(Some(OpenPage::Settings))
        );
        assert_eq!(
            open_page(&json!({ "page": "mouse" })),
            Some(Some(OpenPage::Mouse))
        );
        assert_eq!(open_page(&json!({ "page": "x" })), None);
        assert_eq!(open_page(&json!({ "page": 3 })), None);
    }

    #[test]
    fn a_dev_click_is_an_open_or_a_menu_with_its_point() {
        assert_eq!(
            dev_click(&json!({ "input": "open" })),
            Some(TrayInput::Open)
        );
        assert_eq!(
            dev_click(&json!({ "input": "menu", "x": -5, "y": 1060 })),
            Some(TrayInput::Menu { x: -5, y: 1060 })
        );
        assert_eq!(dev_click(&json!({ "input": "menu", "x": 1 })), None);
        assert_eq!(
            dev_click(&json!({ "input": "menu", "x": 1, "y": 5_000_000_000i64 })),
            None
        );
        assert_eq!(
            dev_click(&json!({ "input": "hover", "x": 1, "y": 1 })),
            None
        );
        assert_eq!(dev_click(&json!({})), None);
    }

    fn job(id: u64, line: &str) -> (Job, std::sync::mpsc::Receiver<String>) {
        let (reply, answer) = std::sync::mpsc::channel();
        let client = Requester {
            pid: 7,
            image: String::new(),
        };
        let line = line.to_string();
        (
            Job {
                id,
                line,
                client,
                reply,
            },
            answer,
        )
    }

    #[test]
    fn the_worker_starts_once_before_the_first_job() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (jobs, inbox) = std::sync::mpsc::channel();
        let (first, first_answer) = job(1, "first");
        let (second, second_answer) = job(2, "second");
        jobs.send(first).unwrap();
        jobs.send(second).unwrap();
        drop(jobs);
        let work = Work::default();
        let (started, handled) = (log.clone(), log.clone());
        work_loop(
            &work,
            inbox,
            || started.lock().unwrap().push("start".to_string()),
            |job| {
                handled.lock().unwrap().push(job.line.clone());
                finish(json!({ "ok": true }), job.id)
            },
        );
        assert_eq!(*log.lock().unwrap(), ["start", "first", "second"]);
        for (answer, id) in [(first_answer, 1), (second_answer, 2)] {
            let reply: serde_json::Value = serde_json::from_str(&answer.recv().unwrap()).unwrap();
            assert_eq!(reply, json!({ "v": 1, "id": id, "ok": true }));
        }
    }

    #[test]
    fn once_jobs_are_refused_they_get_exiting() {
        let (jobs, inbox) = std::sync::mpsc::channel();
        let (late, answer) = job(3, "late");
        jobs.send(late).unwrap();
        drop(jobs);
        let work = Work::default();
        work.refuse();
        let mut handled = 0;
        work_loop(&work, inbox, || handled += 1, |_| unreachable!());
        assert_eq!(handled, 0);
        let reply: serde_json::Value = serde_json::from_str(&answer.recv().unwrap()).unwrap();
        assert_eq!(
            reply,
            json!({ "v": 1, "id": 3, "ok": false, "err": "exiting" })
        );
    }

    #[test]
    fn the_end_waits_for_the_running_job_only_so_long() {
        let work = Arc::new(Work::default());
        assert!(work.wait_idle(Duration::ZERO));
        assert!(work.begin());
        let running = work.clone();
        let ender = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            running.end();
        });
        let since = Instant::now();
        assert!(work.wait_idle(Duration::from_secs(5)));
        assert!(since.elapsed() >= Duration::from_millis(90));
        ender.join().unwrap();
        assert!(work.begin());
        assert!(!work.wait_idle(Duration::from_millis(50)));
        work.refuse();
        work.end();
        assert!(!work.begin());
    }
}

/// The resident's core on test names (the user's real SID and a
/// `-test-<random>` suffix): no icon, no worker of the app's, nothing started.
#[cfg(all(test, windows))]
mod serve_tests {
    use super::{
        CONTROL_WITHIN, Client, Core, Ending, Icon, Job, Push, Setup, TrayAction, TrayInput, Work,
        acquire_name, build_id, current_session, current_sid, finish, imp, lock, new_token,
        pipe_name_for, start_core, subscribe_as, subscribe_at, take_name, work_loop,
    };
    use afla_core::settings::Language;
    use afla_core::tray::{TooltipPair, TrayTexts, now_us};
    use serde_json::{Value, json};
    use std::io::{BufRead, BufReader, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::Receiver;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn sid() -> String {
        current_sid().unwrap()
    }

    fn test_suffix() -> String {
        format!("-test-{}", new_token())
    }

    fn texts() -> TrayTexts {
        let pair = |language: &str| TooltipPair {
            base: format!("{language} base"),
            pro: format!("{language} pro"),
        };
        TrayTexts {
            it: pair("it"),
            en: pair("en"),
        }
    }

    type Launches = Arc<Mutex<Vec<TrayAction>>>;

    fn setup(suffix: &str, admin: bool, debug: bool, launches: &Launches) -> Setup {
        let log = launches.clone();
        Setup {
            sid: sid(),
            suffix: suffix.to_string(),
            admin,
            debug,
            beat: Duration::from_millis(50),
            name_within: Duration::ZERO,
            twin_wins: true,
            texts: texts(),
            language: Language::It,
            single_click: false,
            launch: Arc::new(move |action, _| lock(&log).push(action)),
            signed_in: Arc::default(),
            spare_every: None,
        }
    }

    struct Served {
        core: Arc<Core>,
        name: String,
        launches: Launches,
    }

    fn serve(
        admin: bool,
        debug: bool,
        worker: impl FnOnce(Arc<Work>, Receiver<Job>) + Send + 'static,
    ) -> Served {
        let suffix = test_suffix();
        let launches = Launches::default();
        let core = start_core(setup(&suffix, admin, debug, &launches), worker).unwrap();
        let name = pipe_name_for(&sid(), current_session(), &suffix);
        Served {
            core,
            name,
            launches,
        }
    }

    /// Holds every job and never answers.
    fn hang(_work: Arc<Work>, inbox: Receiver<Job>) {
        let _held: Vec<Job> = inbox.iter().collect();
    }

    /// Answers every job with ok.
    fn answer_ok(work: Arc<Work>, inbox: Receiver<Job>) {
        work_loop(
            &work,
            inbox,
            || {},
            |job| finish(json!({ "ok": true }), job.id),
        );
    }

    fn connect(name: &str) -> Client {
        Client::open_at(name).unwrap()
    }

    fn send(client: &mut Client, request: Value) {
        writeln!(client.pipe, "{request}").unwrap();
    }

    fn read(client: &mut Client, within: Duration) -> Value {
        serde_json::from_slice(&client.read_reply(within).unwrap()).unwrap()
    }

    fn ask(client: &mut Client, request: Value) -> Value {
        send(client, request);
        read(client, CONTROL_WITHIN)
    }

    /// Whether `done` holds within `within`, checked every 5 ms.
    fn soon(within: Duration, done: impl Fn() -> bool) -> bool {
        let since = Instant::now();
        while !done() {
            if since.elapsed() > within {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        true
    }

    /// The pushes of `events`, read on a thread of their own.
    fn pushes(events: super::Events) -> Receiver<Push> {
        let (sent, pushes) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for push in events {
                if sent.send(push).is_err() {
                    break;
                }
            }
        });
        pushes
    }

    #[derive(Clone, Default)]
    struct FakeIcon {
        tips: Arc<Mutex<Vec<String>>>,
        closes: Arc<AtomicUsize>,
    }

    impl Icon for FakeIcon {
        fn set_tooltip(&self, text: &str) {
            lock(&self.tips).push(text.to_string());
        }

        fn close(&self) {
            self.closes.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn control_requests_are_answered_while_the_worker_hangs() {
        let served = serve(false, false, hang);
        let mut busy = connect(&served.name);
        send(
            &mut busy,
            json!({ "v": 1, "kind": "tweak_state", "tweak_id": "x" }),
        );
        let mut other = connect(&served.name);
        let since = Instant::now();
        let hello = ask(&mut other, json!({ "v": 1, "kind": "hello" }));
        assert_eq!(hello["ok"], true);
        assert_eq!(hello["id"], 1);
        assert_eq!(hello["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(hello["build"], build_id());
        assert_eq!(hello["sid"], sid());
        assert_eq!(hello["admin"], false);
        assert_eq!(hello["pid"], std::process::id());
        assert_eq!(hello["window_pid"], 0);
        assert_eq!(
            ask(&mut other, json!({ "v": 1, "kind": "ping" }))["ok"],
            true
        );
        assert_eq!(
            ask(&mut other, json!({ "v": 1, "kind": "stats" }))["ok"],
            true
        );
        assert!(since.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_queued_admin_request_gets_beats() {
        let served = serve(false, false, hang);
        let mut client = connect(&served.name);
        send(
            &mut client,
            json!({ "v": 1, "kind": "tweak_state", "tweak_id": "x" }),
        );
        for _ in 0..3 {
            let beat = read(&mut client, Duration::from_secs(1));
            assert_eq!(beat["working"], true);
            assert_eq!(beat["id"], 1);
        }
    }

    #[test]
    fn pushes_reach_the_window_at_once_and_in_order() {
        let served = serve(false, false, answer_ok);
        let pushes = pushes(subscribe_at(&served.name).unwrap());
        let at_us = now_us();
        served.core.click(TrayInput::Menu { x: 0, y: 0 }, at_us);
        let first = pushes.recv_timeout(Duration::from_millis(100)).unwrap();
        assert_eq!(first, Push::ShowMenu { x: 0, y: 0, at_us });
        served.core.click(TrayInput::Mouse { x: 4, y: 5 }, at_us);
        let mouse = Push::ShowMouse { x: 4, y: 5, at_us };
        let push = pushes.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(push, mouse);
        for x in 1..=20 {
            served.core.click(TrayInput::Menu { x, y: 0 }, at_us);
        }
        for x in 1..=20 {
            let push = pushes.recv_timeout(Duration::from_secs(1)).unwrap();
            assert_eq!(push, Push::ShowMenu { x, y: 0, at_us });
        }
        assert!(served.launches.lock().unwrap().is_empty());
    }

    #[test]
    fn a_push_to_a_window_that_hung_up_goes_back_once() {
        let served = serve(false, false, answer_ok);
        let events = subscribe_at(&served.name).unwrap();
        assert_eq!(
            lock(&served.core.clients).window_pid(),
            Some(std::process::id())
        );
        // The window closes its end; the resident learns it only by writing.
        events.stop();
        served.core.click(TrayInput::Open, now_us());
        let launches = served.launches.clone();
        assert!(soon(Duration::from_secs(2), || !lock(&launches).is_empty()));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(*lock(&served.launches), [TrayAction::LaunchWindow]);
        assert_eq!(lock(&served.core.clients).window_pid(), None);
        assert!(lock(&served.core.events).is_empty());
    }

    #[test]
    fn subscribe_records_the_pipes_client_pid_not_the_one_it_claims() {
        let served = serve(false, false, answer_ok);
        let mut window = connect(&served.name);
        let reply = ask(
            &mut window,
            json!({ "v": 1, "kind": "subscribe", "pid": 4242 }),
        );
        assert_eq!(reply["ok"], true);
        let own = std::process::id();
        assert_eq!(lock(&served.core.clients).window_pid(), Some(own));
        let mut other = connect(&served.name);
        let hello = ask(&mut other, json!({ "v": 1, "kind": "hello" }));
        assert_eq!(hello["window_pid"], own);
    }

    #[test]
    fn a_click_without_a_window_wakes_the_one_spare() {
        let served = serve(false, false, answer_ok);
        let spare = pushes(subscribe_as(&served.name, "spare").unwrap());
        assert!(subscribe_as(&served.name, "spare").is_err());
        let mut other = connect(&served.name);
        let hello = ask(&mut other, json!({ "v": 1, "kind": "hello" }));
        assert_eq!(hello["window_pid"], 0);
        assert_eq!(hello["spare_pid"], std::process::id());
        let at_us = now_us();
        served.core.click(TrayInput::Menu { x: 3, y: 4 }, at_us);
        let push = spare.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(push, Push::ShowMenu { x: 3, y: 4, at_us });
        assert!(lock(&served.launches).is_empty());
        assert_eq!(lock(&served.core.clients).spare_pid(), None);
    }

    #[test]
    fn a_push_to_a_spare_that_hung_up_starts_the_window() {
        let served = serve(false, false, answer_ok);
        let spare = subscribe_as(&served.name, "spare").unwrap();
        spare.stop();
        served.core.click(TrayInput::Open, now_us());
        let launches = served.launches.clone();
        assert!(soon(Duration::from_secs(2), || !lock(&launches).is_empty()));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(*lock(&served.launches), [TrayAction::LaunchWindow]);
    }

    #[test]
    fn quit_ends_the_spare_but_leaves_the_windows() {
        let served = serve(false, false, answer_ok);
        let spare = pushes(subscribe_as(&served.name, "spare").unwrap());
        let window = pushes(subscribe_at(&served.name).unwrap());
        let mut client = connect(&served.name);
        assert_eq!(
            ask(&mut client, json!({ "v": 1, "kind": "quit" }))["ok"],
            true
        );
        assert_eq!(
            spare.recv_timeout(Duration::from_secs(1)).unwrap(),
            Push::Exit
        );
        assert!(window.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn a_twin_holding_the_name_wins_at_once() {
        let suffix = test_suffix();
        let launches = Launches::default();
        let _twin = start_core(setup(&suffix, false, false, &launches), answer_ok).unwrap();
        let mut late = setup(&suffix, false, false, &launches);
        late.name_within = Duration::from_secs(10);
        let worked = Arc::new(AtomicUsize::new(0));
        let counted = worked.clone();
        let since = Instant::now();
        let core = start_core(late, move |_, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        assert!(core.is_none());
        assert!(since.elapsed() < Duration::from_millis(300));
        // The worker starts only once the name is taken.
        assert_eq!(worked.load(Ordering::SeqCst), 0);
    }

    /// Holds `suffix`'s name for `held`, answering every line with the
    /// `hello` of this build with `admin`, then lets it go once a client has
    /// come after `held`. Gives the number of hellos written.
    fn hold(suffix: &str, admin: bool, held: Duration) -> std::thread::JoinHandle<usize> {
        let name = acquire_name(&sid(), suffix, Duration::ZERO).unwrap();
        std::thread::spawn(move || {
            let since = Instant::now();
            let pipe = name.first;
            let mut hellos = 0;
            while since.elapsed() < held {
                if imp::connect(&pipe).is_ok() {
                    let mut lines = BufReader::new(&pipe);
                    let mut line = String::new();
                    while lines.read_line(&mut line).is_ok_and(|read| read > 0) {
                        line.clear();
                        let hello = json!({
                            "ok": true,
                            "version": env!("CARGO_PKG_VERSION"),
                            "build": build_id(),
                            "admin": admin,
                            "pid": std::process::id(),
                            "window_pid": 0,
                        });
                        if writeln!(&pipe, "{}", finish(hello, 1)).is_ok() {
                            hellos += 1;
                        }
                    }
                }
                // Only once the client has gone: a disconnect drops what it
                // has not read yet.
                imp::disconnect(&pipe);
            }
            hellos
        })
    }

    #[test]
    fn a_holder_with_the_other_rights_is_waited_for() {
        let (sid, suffix) = (sid(), test_suffix());
        let holder = hold(&suffix, true, Duration::from_millis(500));
        let since = Instant::now();
        let name = take_name(&sid, &suffix, Duration::from_secs(5), Some(false));
        assert!(name.is_some());
        assert!(since.elapsed() >= Duration::from_millis(400));
        // It asked who held the name, more than once, and waited all the same.
        assert!(holder.join().unwrap() >= 2);
    }

    #[test]
    fn a_holder_with_the_same_rights_makes_it_give_up() {
        let (sid, suffix) = (sid(), test_suffix());
        let _holder = hold(&suffix, true, Duration::from_millis(500));
        let since = Instant::now();
        assert!(take_name(&sid, &suffix, Duration::from_secs(5), Some(true)).is_none());
        assert!(since.elapsed() < Duration::from_millis(300));
    }

    #[test]
    fn the_worker_starts_before_the_first_job_and_never_sees_control() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let worker_log = log.clone();
        let served = serve(false, false, move |work: Arc<Work>, inbox| {
            let (started, handled) = (worker_log.clone(), worker_log);
            work_loop(
                &work,
                inbox,
                || lock(&started).push("recover".to_string()),
                |job| {
                    lock(&handled).push(job.line.clone());
                    finish(json!({ "ok": true }), job.id)
                },
            );
        });
        let mut client = connect(&served.name);
        assert_eq!(
            ask(&mut client, json!({ "v": 1, "kind": "hello" }))["ok"],
            true
        );
        assert_eq!(
            ask(&mut client, json!({ "v": 1, "kind": "ping" }))["ok"],
            true
        );
        let job = json!({ "v": 1, "kind": "tweak_state", "tweak_id": "x" });
        let reply = ask(&mut client, job.clone());
        assert_eq!(reply, json!({ "v": 1, "id": 3, "ok": true }));
        assert_eq!(*lock(&log), ["recover".to_string(), job.to_string()]);
    }

    #[test]
    fn bad_fields_get_bad_request_and_good_ones_take_effect() {
        let served = serve(true, false, answer_ok);
        let icon = FakeIcon::default();
        served.core.set_icon(Box::new(icon.clone()));
        let mut client = connect(&served.name);
        let bad = |reply: Value| reply["ok"] == false && reply["err"] == "bad_request";
        let german = json!({ "v": 1, "kind": "settings_changed", "language": "de" });
        assert!(bad(ask(&mut client, german)));
        let page = json!({ "v": 1, "kind": "open_window", "page": "x" });
        assert!(bad(ask(&mut client, page)));
        assert!(lock(&served.launches).is_empty());
        let english = json!({ "v": 1, "kind": "settings_changed", "language": "en" });
        assert_eq!(ask(&mut client, english)["ok"], true);
        // The resident really runs as administrator here: the Pro text.
        assert_eq!(*lock(&icon.tips), ["it pro", "en pro"]);
        let settings = json!({ "v": 1, "kind": "open_window", "page": "settings" });
        assert_eq!(ask(&mut client, settings)["ok"], true);
        let launches = served.launches.clone();
        assert!(soon(Duration::from_secs(1), || !lock(&launches).is_empty()));
        assert_eq!(*lock(&served.launches), [TrayAction::LaunchWindow]);
    }

    /// One click opens the app only from when the window says so.
    #[test]
    fn the_window_chooses_what_one_click_does() {
        let served = serve(false, false, answer_ok);
        let mut client = connect(&served.name);
        let mut tell = |single: Value| {
            let fields = json!({
                "v": 1, "kind": "settings_changed", "language": "it", "single_click": single
            });
            ask(&mut client, fields)["ok"] == true
        };
        let launches = served.launches.clone();
        served.core.click(TrayInput::Click, now_us());
        assert!(!tell(json!("yes")));
        served.core.click(TrayInput::Click, now_us());
        assert!(tell(json!(false)));
        served.core.click(TrayInput::Click, now_us());
        // The dispatcher answers in order: a menu after the clicks says that
        // none of them opened anything.
        served.core.click(TrayInput::Menu { x: 1, y: 1 }, now_us());
        assert!(soon(Duration::from_secs(1), || !lock(&launches).is_empty()));
        assert_eq!(*lock(&launches), [TrayAction::LaunchMenu { x: 1, y: 1 }]);
        assert!(tell(json!(true)));
        served.core.click(TrayInput::Click, now_us());
        assert!(soon(Duration::from_secs(1), || lock(&launches).len() == 2));
        assert_eq!(lock(&launches)[1], TrayAction::LaunchWindow);
    }

    #[test]
    fn dev_tray_click_is_for_debug_builds_only() {
        let click = json!({ "v": 1, "kind": "dev_tray_click", "input": "menu", "x": 3, "y": 4 });
        let release = serve(false, false, answer_ok);
        let reply = ask(&mut connect(&release.name), click.clone());
        assert_eq!(reply["err"], "unknown_command");
        let debug = serve(false, true, answer_ok);
        let mut client = connect(&debug.name);
        assert_eq!(ask(&mut client, click)["ok"], true);
        let hover = json!({ "v": 1, "kind": "dev_tray_click", "input": "hover", "x": 3, "y": 4 });
        assert_eq!(ask(&mut client, hover)["err"], "bad_request");
        let launches = debug.launches.clone();
        assert!(soon(Duration::from_secs(1), || !lock(&launches).is_empty()));
        assert_eq!(
            *lock(&debug.launches),
            [TrayAction::LaunchMenu { x: 3, y: 4 }]
        );
        assert!(lock(&release.launches).is_empty());
    }

    #[test]
    fn the_pointer_over_the_icon_changes_nothing() {
        let served = serve(false, false, answer_ok);
        served.core.click(TrayInput::Hover { x: 1, y: 1 }, now_us());
        served.core.click(TrayInput::Open, now_us());
        let launches = served.launches.clone();
        assert!(soon(Duration::from_secs(1), || !lock(&launches).is_empty()));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(*lock(&served.launches), [TrayAction::LaunchWindow]);
    }

    #[test]
    fn two_exits_close_the_icon_once_and_jobs_then_get_exiting() {
        let served = serve(false, false, answer_ok);
        let icon = FakeIcon::default();
        served.core.set_icon(Box::new(icon.clone()));
        let mut client = connect(&served.name);
        assert_eq!(
            ask(&mut client, json!({ "v": 1, "kind": "exit" }))["ok"],
            true
        );
        let closes = icon.closes.clone();
        assert!(soon(Duration::from_secs(2), || closes
            .load(Ordering::SeqCst)
            > 0));
        served.core.wait_ended();
        served.core.shutdown(Ending::Exit);
        assert_eq!(
            ask(&mut client, json!({ "v": 1, "kind": "quit" }))["ok"],
            true
        );
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(icon.closes.load(Ordering::SeqCst), 1);
        let job = json!({ "v": 1, "kind": "tweak_state", "tweak_id": "x" });
        assert_eq!(ask(&mut client, job)["err"], "exiting");
        // Nothing starts once it ends.
        served.core.click(TrayInput::Open, now_us());
        std::thread::sleep(Duration::from_millis(50));
        assert!(lock(&served.launches).is_empty());
    }

    #[test]
    fn exit_is_pushed_to_every_window() {
        let served = serve(false, false, answer_ok);
        let first = pushes(subscribe_at(&served.name).unwrap());
        let second = pushes(subscribe_at(&served.name).unwrap());
        let mut client = connect(&served.name);
        assert_eq!(
            ask(&mut client, json!({ "v": 1, "kind": "exit" }))["ok"],
            true
        );
        for window in [first, second] {
            assert_eq!(
                window.recv_timeout(Duration::from_secs(1)).unwrap(),
                Push::Exit
            );
        }
    }

    #[test]
    fn an_icon_given_after_the_end_is_closed_at_once() {
        let served = serve(false, false, answer_ok);
        served.core.shutdown(Ending::Quit);
        let icon = FakeIcon::default();
        served.core.set_icon(Box::new(icon.clone()));
        assert_eq!(icon.closes.load(Ordering::SeqCst), 1);
        assert_eq!(*lock(&icon.tips), ["it base"]);
    }
}

#[cfg(test)]
mod attach_tests {
    use super::{
        ALREADY_RUNNING, HelloInfo, Language, OpenError, StartCtx, StartError, StartWorld,
        WRONG_USER, click_parameters, quote_arg, resident_serve_args, run_start, window_exe_for,
    };
    use afla_core::tray::TrayAction;
    use std::collections::VecDeque;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    const BUILD: &str = "6560a1b2-1f4000";

    fn hello(pid: u32, admin: bool) -> HelloInfo {
        HelloInfo {
            version: env!("CARGO_PKG_VERSION").into(),
            build: BUILD.into(),
            admin,
            pid,
            window_pid: 0,
        }
    }

    fn ctx(want_admin: bool, task_ready: bool) -> StartCtx<'static> {
        StartCtx {
            want_admin,
            version: env!("CARGO_PKG_VERSION"),
            build: BUILD,
            task_ready,
            copy_matches: true,
            replace: None,
        }
    }

    /// A world on a clock of its own; `finds` answers in turn, the last for ever.
    #[derive(Default)]
    struct Fake {
        log: Vec<String>,
        finds: VecDeque<Result<Option<HelloInfo>, OpenError>>,
        server: Option<u32>,
        launch_error: Option<StartError>,
        exit: Option<u32>,
        task_error: Option<String>,
        clock: Duration,
    }

    impl Fake {
        fn finding(finds: Vec<Result<Option<HelloInfo>, OpenError>>) -> Self {
            Self {
                finds: finds.into(),
                ..Self::default()
            }
        }
    }

    impl StartWorld for Fake {
        type Conn = u32;

        fn find(&mut self) -> Result<Option<(u32, HelloInfo)>, OpenError> {
            let answer = if self.finds.len() > 1 {
                self.finds.pop_front().unwrap()
            } else {
                self.finds.front().cloned().unwrap_or(Ok(None))
            };
            answer.map(|found| found.map(|hello| (hello.pid, hello)))
        }

        fn server_pid(&mut self) -> Option<u32> {
            self.server
        }

        fn launch(&mut self, elevated: bool, replace: Option<u32>) -> Result<(), StartError> {
            self.log
                .push(format!("launch admin={elevated} replace={replace:?}"));
            self.launch_error.clone().map_or(Ok(()), Err)
        }

        fn launched_exit(&mut self) -> Option<u32> {
            self.exit
        }

        fn recopy(&mut self) -> Result<bool, String> {
            self.log.push("recopy".into());
            Ok(true)
        }

        fn run_task(&mut self) -> Result<(), String> {
            self.log.push("run_task".into());
            self.task_error.clone().map_or(Ok(()), Err)
        }

        fn quit(&mut self, old: u32) {
            self.log.push(format!("quit {old}"));
        }

        fn wait_gone(&mut self, pid: u32, _within: Duration) -> bool {
            self.log.push(format!("wait {pid}"));
            true
        }

        fn elapsed(&self) -> Duration {
            self.clock
        }

        fn sleep(&mut self, pause: Duration) {
            self.clock += pause;
        }
    }

    #[test]
    fn a_no_to_windows_leaves_the_old_resident_alone() {
        let mut world = Fake::finding(vec![Ok(Some(hello(1, false)))]);
        world.launch_error = Some(StartError::Cancelled);
        let result = run_start(&mut world, &ctx(true, false));
        assert!(matches!(result, Err(StartError::Cancelled)));
        assert_eq!(world.log, ["launch admin=true replace=None"]);
    }

    #[test]
    fn a_switch_quits_the_old_resident_after_the_launch() {
        let mut world = Fake::finding(vec![Ok(Some(hello(1, false))), Ok(Some(hello(2, true)))]);
        let (conn, found) = run_start(&mut world, &ctx(true, false)).unwrap();
        assert_eq!((conn, found.pid, found.admin), (2, 2, true));
        assert_eq!(
            world.log,
            ["launch admin=true replace=None", "quit 1", "wait 1"]
        );
    }

    #[test]
    fn the_running_resident_is_used_when_it_fits() {
        let mut world = Fake::finding(vec![Ok(Some(hello(1, false)))]);
        let (conn, _) = run_start(&mut world, &ctx(false, false)).unwrap();
        assert_eq!(conn, 1);
        assert!(world.log.is_empty());
    }

    #[test]
    fn a_launch_that_lost_to_a_twin_still_finds_the_twin() {
        let mut world = Fake::finding(vec![Ok(None), Ok(None), Ok(Some(hello(5, false)))]);
        world.exit = Some(ALREADY_RUNNING as u32);
        let (_, found) = run_start(&mut world, &ctx(false, false)).unwrap();
        assert_eq!(found.pid, 5);
    }

    #[test]
    fn a_resident_of_another_account_is_reported() {
        let mut world = Fake::finding(vec![Ok(None)]);
        world.exit = Some(WRONG_USER as u32);
        let result = run_start(&mut world, &ctx(true, false));
        assert!(matches!(result, Err(StartError::WrongUser)));
    }

    #[test]
    fn a_failed_task_falls_back_once_to_windows_in_its_place() {
        let mut world = Fake::finding(vec![Ok(Some(hello(1, false))), Ok(Some(hello(2, true)))]);
        world.task_error = Some("task missing".into());
        run_start(&mut world, &ctx(true, true)).unwrap();
        assert_eq!(
            world.log,
            [
                "run_task",
                "launch admin=true replace=None",
                "quit 1",
                "wait 1"
            ]
        );
    }

    #[test]
    fn a_task_that_never_answers_falls_back_to_windows() {
        let mut world = Fake::finding(vec![Ok(None)]);
        world.finds = vec![Ok(None); 400].into();
        world.finds.push_back(Ok(Some(hello(3, true))));
        run_start(&mut world, &ctx(true, true)).unwrap();
        // Asked once more after 1.5 s, then Windows' request after 10 s.
        assert_eq!(
            world.log,
            ["run_task", "run_task", "launch admin=true replace=None"]
        );
    }

    #[test]
    fn another_program_on_the_name_starts_nothing() {
        let mut world = Fake::finding(vec![Err(OpenError::Untrusted)]);
        assert!(matches!(
            run_start(&mut world, &ctx(false, false)),
            Err(StartError::Failed(_))
        ));
        assert!(world.log.is_empty());
    }

    #[test]
    fn a_stuck_resident_is_replaced_by_its_pid() {
        let mut world = Fake::finding(vec![
            Err(OpenError::Failed("no hello".into())),
            Ok(Some(hello(9, false))),
        ]);
        world.server = Some(4);
        run_start(&mut world, &ctx(false, false)).unwrap();
        assert_eq!(world.log, ["launch admin=false replace=Some(4)"]);
    }

    #[test]
    fn no_answer_in_time_fails() {
        let mut world = Fake::finding(vec![Ok(None)]);
        assert!(matches!(
            run_start(&mut world, &ctx(false, false)),
            Err(StartError::Failed(_))
        ));
    }

    #[test]
    fn serve_arguments_carry_the_sid_only_across_uac() {
        let sid = "S-1-5-21-1-2-3-1001";
        assert_eq!(
            resident_serve_args(sid, Some(77), Language::En, true),
            "--resident-serve --user-sid S-1-5-21-1-2-3-1001 --lang en --replace 77"
        );
        assert_eq!(
            resident_serve_args(sid, None, Language::It, false),
            "--resident-serve --lang it"
        );
    }

    #[test]
    fn arguments_are_quoted_as_windows_reads_them() {
        assert_eq!(
            quote_arg(r"AFLA_DEV_DATA_DIR=C:\Temp\afla test"),
            r#""AFLA_DEV_DATA_DIR=C:\Temp\afla test""#
        );
        assert_eq!(quote_arg(r"AFLA_DEV_X=C:\t\"), r#""AFLA_DEV_X=C:\t\\""#);
        assert_eq!(quote_arg(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quote_arg(r#"a\"b"#), r#""a\\\"b""#);
    }

    #[test]
    fn the_protected_copy_starts_the_installed_app() {
        let current = Path::new(r"C:\Program Files\AFLA TWEAKS\afla-tweaks.exe");
        let installed = Path::new(r"C:\Users\u\AppData\Local\Programs\AFLA TWEAKS\afla-tweaks.exe");
        assert_eq!(
            window_exe_for(current, true, Some(installed), false),
            PathBuf::from(installed)
        );
        // No installed app: the copy itself; development builds and any
        // other program: their own file.
        assert_eq!(
            window_exe_for(current, true, None, false),
            PathBuf::from(current)
        );
        assert_eq!(
            window_exe_for(current, true, Some(installed), true),
            PathBuf::from(current)
        );
        assert_eq!(
            window_exe_for(current, false, Some(installed), false),
            PathBuf::from(current)
        );
    }

    #[test]
    fn only_the_launchers_window_says_it_started_at_sign_in() {
        let window = TrayAction::LaunchWindow;
        assert_eq!(
            click_parameters(window, 7, true).as_deref(),
            Some("--signed-in")
        );
        assert_eq!(
            click_parameters(window, 7, false).as_deref(),
            Some("--opened")
        );
        let menu = TrayAction::LaunchMenu { x: -5, y: 9 };
        assert_eq!(
            click_parameters(menu, 7, true).as_deref(),
            Some("--menu -5 9 7")
        );
        let mouse = TrayAction::LaunchMouse { x: -5, y: 9 };
        assert_eq!(
            click_parameters(mouse, 7, true).as_deref(),
            Some("--mouse -5 9 7")
        );
        let spare = TrayAction::LaunchSpare;
        assert_eq!(click_parameters(spare, 7, true).as_deref(), Some("--spare"));
        assert_eq!(click_parameters(TrayAction::Nothing, 7, true), None);
    }
}
