//! PROTOTYPE (block 3 of the 0.2 plan): measures what the resident costs.
//!
//! `afla-tweaks.exe --resident-probe [--admin] [--hold <seconds>]` starts a resident
//! (as administrator with `--admin`: Windows asks), times the first answer and 1000
//! round trips, reads the resident's own weight every 5 seconds while it idles,
//! then sends `quit`. Everything is printed on standard output.

use std::time::{Duration, Instant};

use afla_system::resident::{self, Client, serde_json};

pub const ARG: &str = "--resident-probe";

pub fn run(args: &[String]) -> i32 {
    let admin = args.iter().any(|arg| arg == "--admin");
    let hold: u64 = args
        .iter()
        .position(|arg| arg == "--hold")
        .and_then(|at| args.get(at + 1)?.parse().ok())
        .unwrap_or(30);
    let Ok(sid) = resident::current_sid() else {
        println!("no SID");
        return 1;
    };
    let started = Instant::now();
    let pid = match resident::launch(&format!("--resident --user-sid {sid}"), admin) {
        Ok(pid) => pid,
        Err(error) => {
            println!("launch failed: {error}");
            return 1;
        }
    };
    let launched = started.elapsed();
    let mut client = loop {
        match Client::connect(&sid) {
            Ok(client) => break client,
            Err(_) if started.elapsed() < Duration::from_secs(30) => {
                std::thread::sleep(Duration::from_millis(2))
            }
            Err(error) => {
                println!("no pipe after 30 s: {error}");
                return 1;
            }
        }
    };
    let hello = client.request("hello");
    println!(
        "resident pid {pid}; launch call {} ms; first answer at {} ms",
        launched.as_millis(),
        started.elapsed().as_millis()
    );
    println!("hello: {}", hello.map(|value| value.to_string()).unwrap_or_else(|e| e.to_string()));

    let rounds = 1000;
    let timer = Instant::now();
    for _ in 0..rounds {
        if client.request("ping").is_err() {
            println!("ping failed");
            return 1;
        }
    }
    println!(
        "{rounds} round trips: {:.1} us each",
        timer.elapsed().as_secs_f64() * 1e6 / rounds as f64
    );

    // The resident starts a copy of the app without the administrator (TRD §3.3).
    let report = resident::report_path();
    let _ = std::fs::remove_file(&report);
    let timer = Instant::now();
    match client.request("open_window_test") {
        Ok(reply) => println!("open_window_test: {reply}"),
        Err(error) => println!("open_window_test failed: {error}"),
    }
    let mut seen = None;
    while timer.elapsed() < Duration::from_secs(10) {
        if let Ok(text) = std::fs::read_to_string(&report)
            && !text.is_empty()
        {
            seen = Some(text);
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    match seen {
        Some(text) => println!(
            "started copy reports \"{text}\" after {} ms",
            timer.elapsed().as_millis()
        ),
        None => println!("no report from the started copy in 10 s"),
    }

    let mut last_cpu = None;
    for second in (0..=hold).step_by(5) {
        if let Ok(stats) = client.request("stats") {
            let cpu = stats["cpu_ms"].as_u64().unwrap_or(0);
            println!(
                "t={second:>3}s private {:.2} MB, working set {:.2} MB, handles {}, CPU time {} ms (+{} ms)",
                stats["private_bytes"].as_f64().unwrap_or(0.) / 1048576.,
                stats["working_set_bytes"].as_f64().unwrap_or(0.) / 1048576.,
                stats["handles"],
                cpu,
                last_cpu.map_or(0, |last| cpu - last),
            );
            last_cpu = Some(cpu);
        }
        if second < hold {
            std::thread::sleep(Duration::from_secs(5));
        }
    }
    let quit = client.request("quit").is_ok();
    println!("quit sent: {quit}");
    0
}

pub const SWITCH_ARG: &str = "--switch-probe";

/// Starts a resident (as administrator if asked) and waits for its `hello`.
fn start(sid: &str, admin: bool) -> Result<(Client, u32, u128), String> {
    let started = Instant::now();
    let pid = resident::launch(&format!("--resident --user-sid {sid}"), admin)?;
    loop {
        match Client::connect(sid) {
            Ok(mut client) => {
                let hello = client.request("hello").map_err(|e| e.to_string())?;
                // Only the resident just started counts (not one still closing).
                if hello["pid"].as_u64() == Some(u64::from(pid)) {
                    return Ok((client, pid, started.elapsed().as_millis()));
                }
            }
            Err(_) if started.elapsed() < Duration::from_secs(30) => {}
            Err(error) => return Err(format!("no pipe after 30 s: {error}")),
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// `--switch-probe`: this process stands for the window and stays open while the
/// resident goes Base > Pro > Base, then is killed and started again (TRD §3.5).
pub fn switch(_args: &[String]) -> i32 {
    let Ok(sid) = resident::current_sid() else {
        println!("no SID");
        return 1;
    };
    println!("window pid {} (stays the same)", std::process::id());
    let mut client: Option<Client> = None;
    let mut pid = 0;
    for (step, admin) in [("Base", false), ("Pro", true), ("Base", false)] {
        let timer = Instant::now();
        if let Some(mut old) = client.take() {
            let _ = old.request("quit");
        }
        match start(&sid, admin) {
            Ok((mut new, new_pid, start_ms)) => {
                let hello = new.request("hello").map(|v| v["admin"].clone());
                println!(
                    "{step}: resident pid {new_pid}, admin {}, switch {} ms (start {start_ms} ms)",
                    hello.map(|v| v.to_string()).unwrap_or_else(|e| e.to_string()),
                    timer.elapsed().as_millis()
                );
                client = Some(new);
                pid = new_pid;
            }
            Err(error) => {
                println!("{step}: failed: {error}");
                return 1;
            }
        }
    }
    // The resident dies without `quit`: the window notices and starts it again.
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .output();
    let broken = client.as_mut().map(|c| c.request("ping").is_err());
    println!("after kill, ping fails: {broken:?}");
    let timer = Instant::now();
    match start(&sid, false) {
        Ok((mut again, new_pid, _)) => {
            println!(
                "restarted resident pid {new_pid} in {} ms",
                timer.elapsed().as_millis()
            );
            let _ = again.request("quit");
        }
        Err(error) => println!("restart failed: {error}"),
    }
    println!("window pid {} at the end", std::process::id());
    0
}
pub const TWEAK_ARG: &str = "--tweak-probe";

/// `--tweak-probe`: a resident without the administrator must fail to change the
/// machine; one with it puts the entry back to Windows' default, then applies it again.
pub fn tweak(_args: &[String]) -> i32 {
    let Ok(sid) = resident::current_sid() else {
        println!("no SID");
        return 1;
    };
    let id = serde_json::json!({ "tweak_id": "consumer_features" });
    for admin in [false, true] {
        let (mut client, pid, _) = match start(&sid, admin) {
            Ok(started) => started,
            Err(error) => {
                println!("start failed: {error}");
                return 1;
            }
        };
        println!("resident pid {pid}, admin {admin}");
        let steps: &[(&str, serde_json::Value)] = if admin {
            &[
                ("tweak_state", id.clone()),
                ("restore_tweak", id.clone()),
                ("tweak_state", id.clone()),
                ("apply_tweak", id.clone()),
                ("tweak_state", id.clone()),
                ("apply_tweak", serde_json::json!({ "tweak_id": "not_in_catalog" })),
            ]
        } else {
            &[("tweak_state", id.clone()), ("restore_tweak", id.clone())]
        };
        for (kind, fields) in steps {
            let timer = Instant::now();
            let reply = client.request_with(kind, fields.clone());
            println!(
                "  {kind}: {} ({} us)",
                reply.map(|v| v.to_string()).unwrap_or_else(|e| e.to_string()),
                timer.elapsed().as_micros()
            );
        }
        let _ = client.request("quit");
    }
    0
}