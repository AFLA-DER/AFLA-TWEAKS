//! The clean installation of a graphics driver (PRD §6.2), NVIDIA's or AMD's:
//! the package is downloaded, opened and checked first, Windows starts once in
//! safe mode, the old driver goes away there, and at the next normal start the
//! app asks which parts to install and installs them.
//!
//! The PC can't stay in safe mode: it starts there through a copy of the boot
//! entry used for one start only (`bcdedit /bootsequence`), never by changing
//! the entry Windows always uses. A crash, a power cut or an account that
//! can't sign in only needs one more restart.
//!
//! In safe mode there are only a console and message boxes. In normal Windows
//! the question is a window of its own, in a second process: the screen may
//! go black under it while the driver changes, and the installation goes on
//! here even if the window doesn't survive. The two talk through the window's
//! input and output, a line each time.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

use afla_core::driver_choices::{Picked, Wish};
use afla_core::drivers::{Device, Vendor};
use serde::{Deserialize, Serialize};

use crate::drivers::folder;

/// The argument Windows starts the protected copy with, after a restart.
pub const ARG: &str = "--clean-driver";
/// The argument of the window that asks what to install; the maker follows.
pub const WINDOW_ARG: &str = "--choose-driver";
/// Whether Windows looks for drivers by itself.
const SEARCHING: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\DriverSearching";
const SEARCHING_VALUE: &str = "SearchOrderConfig";
const RUN_ONCE: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce";
/// The asterisk makes Windows run it in safe mode too.
const RUN_ONCE_VALUE: &str = "*AflaTweaksDriver";
/// What is removed of NVIDIA's: the graphics driver and the parts its
/// installer puts back. Its platform controllers on laptops are not among them.
const CLASSES: [&str; 4] = ["Display", "MEDIA", "Extension", "SoftwareComponent"];
/// What is removed of AMD's besides the graphics driver: the files that come
/// with it. AMD also makes the drivers of the processor's chipset and of
/// laptops' microphones, which stay.
const AMD_FILES: [&str; 10] = [
    "amdafd",
    "amdfdans",
    "amdfendr",
    "amdocl",
    "amdogl",
    "amdpcibridgeextension",
    "amdvlk",
    "amdwin",
    "amdxe",
    "atihdwt6",
];
/// The package, closed and opened, the old driver's copy and the installation
/// need room.
const FREE_BYTES: u64 = 15_000_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    /// Everything is ready, nothing changed.
    #[default]
    Ready,
    /// The next start is in safe mode.
    Armed,
    /// The old driver is gone, the new one is not there yet.
    Removed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    phase: Phase,
    vendor: Maker,
    /// The hardware IDs of the card, which stay the same without a driver.
    card: Vec<String>,
    /// The maker's packages in Windows' driver store (`oem15.inf`).
    packages: Vec<String>,
    /// The copied boot entry, while it exists.
    entry: Option<String>,
    /// BitLocker protects the Windows drive.
    bitlocker: bool,
    /// Windows' own search of drivers was turned off, so that it doesn't put
    /// one on before the user chooses: what its value was.
    searching: Option<u32>,
    /// The installation started, with these parts.
    picked: Option<Picked>,
    /// The new driver is on: its package is no longer needed.
    #[serde(skip)]
    installed: bool,
}

/// The makers with a clean installation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Maker {
    #[default]
    Nvidia,
    Amd,
}

impl Maker {
    fn vendor(self) -> Vendor {
        match self {
            Self::Nvidia => Vendor::Nvidia,
            Self::Amd => Vendor::Amd,
        }
    }
}

/// What the window asks for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Install(Picked),
    /// Open the maker's own installer.
    MakersInstaller,
    /// Leave Windows with its basic driver, and don't ask again.
    GiveUp,
    Restart,
}

/// How the installation went: the parts that did not go on, or why it failed.
pub type Outcome = Result<Vec<String>, String>;

/// What the window did.
#[derive(Debug, PartialEq)]
enum Asked {
    For(Choice),
    Closed,
    /// It could not open, or crashed.
    Broken,
}

/// What the user reads in the steps outside the app; "{maker}" is its name.
pub struct Texts {
    pub remove: &'static str,
    pub removing: &'static str,
    pub caches: &'static str,
    pub not_removed: &'static str,
    pub unchanged: &'static str,
    pub restart: &'static str,
    pub still_safe: &'static str,
    pub no_safe_mode: &'static str,
    /// The window didn't open: only the driver, or nothing.
    pub no_window: &'static str,
    pub done: &'static str,
    pub missed: &'static str,
    pub not_installed: &'static str,
    /// Before the folder with the old driver's copy.
    pub backup: &'static str,
}

/// Everything that touches the PC, so the steps can be tested without one.
trait World {
    /// Runs a program of System32: its exit code and what it wrote.
    fn run(&mut self, program: &str, args: &[&str]) -> Result<(i32, String), String>;
    /// `None`: forgets it.
    fn save(&mut self, state: Option<&State>) -> Result<(), String>;
    /// The protected copy of this program.
    fn program(&self) -> String;
    fn safe_mode(&self) -> bool;
    fn ask(&mut self, text: &str) -> bool;
    fn tell(&mut self, text: &str);
    /// A line in the console.
    fn say(&mut self, text: &str);
    fn clean_caches(&mut self);
    /// Waits for what the window asks, opening it the first time.
    fn asked(&mut self, vendor: Vendor) -> Asked;
    /// Shows the outcome in the window; false when it is gone.
    fn answer(&mut self, outcome: &Outcome) -> bool;
    /// The parts picked when nothing is.
    fn first(&self, vendor: Vendor) -> Picked;
    fn install(&mut self, vendor: Vendor, card: &[String], picked: &Picked) -> Outcome;
    /// Opens the maker's own installer and waits for it.
    fn makers_installer(&mut self, vendor: Vendor, card: &[String]) -> Outcome;
}

/// Runs a program that must succeed.
fn must(world: &mut impl World, program: &str, args: &[&str]) -> Result<String, String> {
    match world.run(program, args)? {
        (0, text) => Ok(text),
        (code, text) => Err(format!(
            "{program} {}: {code} {}",
            args.first().unwrap_or(&""),
            text.lines()
                .rfind(|line| !line.trim().is_empty())
                .unwrap_or_default()
                .trim()
        )),
    }
}

/// The identifier in what `bcdedit /copy` answers, in any language.
fn guid_in(text: &str) -> Option<String> {
    let start = text.find('{')?;
    let guid = text.get(start..start + 38)?;
    let good = guid.char_indices().all(|(at, c)| match at {
        0 => c == '{',
        37 => c == '}',
        9 | 14 | 19 | 24 => c == '-',
        _ => c.is_ascii_hexdigit(),
    });
    good.then(|| guid.to_string())
}

fn run_at_next_start(world: &mut impl World) -> Result<(), String> {
    let command = format!("\"{}\" {ARG}", world.program());
    let args = [
        "add",
        RUN_ONCE,
        "/v",
        RUN_ONCE_VALUE,
        "/t",
        "REG_SZ",
        "/d",
        &command,
        "/f",
    ];
    must(world, "reg.exe", &args).map(|_| ())
}

/// Makes the next start, and only that one, a safe mode start.
fn arm(world: &mut impl World, state: &mut State, drive: &str) -> Result<(), String> {
    let armed = try_arm(world, state, drive);
    if armed.is_err() {
        disarm(world, state, drive);
    }
    armed
}

fn try_arm(world: &mut impl World, state: &mut State, drive: &str) -> Result<(), String> {
    let name = "AFLA TWEAKS - safe mode";
    let copied = must(world, "bcdedit.exe", &["/copy", "{current}", "/d", name])?;
    let entry = guid_in(&copied).ok_or("bcdedit /copy: no identifier")?;
    state.entry = Some(entry.clone());
    state.phase = Phase::Armed;
    // Written before anything else: whatever happens next, the entry is
    // known and can be deleted.
    world.save(Some(state))?;
    must(
        world,
        "bcdedit.exe",
        &["/set", &entry, "safeboot", "minimal"],
    )?;
    must(world, "bcdedit.exe", &["/displayorder", &entry, "/remove"])?;
    run_at_next_start(world)?;
    stop_searching(world, state)?;
    if state.bitlocker {
        // For the safe mode start and the one after it; then it is back by
        // itself.
        let args = ["-protectors", "-disable", drive, "-RebootCount", "2"];
        must(world, "manage-bde.exe", &args)?;
    }
    must(world, "bcdedit.exe", &["/bootsequence", &entry])?;
    must(world, "shutdown.exe", &["/r", "/t", "5"]).map(|_| ())
}

/// Keeps Windows from putting a driver on by itself meanwhile.
fn stop_searching(world: &mut impl World, state: &mut State) -> Result<(), String> {
    let asked = world.run("reg.exe", &["query", SEARCHING, "/v", SEARCHING_VALUE])?;
    // Not there is like on.
    let before = asked
        .1
        .lines()
        .find(|line| line.trim_start().starts_with(SEARCHING_VALUE))
        .and_then(|line| line.rsplit_once("0x"))
        .and_then(|(_, hex)| u32::from_str_radix(hex.trim(), 16).ok())
        .unwrap_or(1);
    if before == 0 {
        return Ok(());
    }
    state.searching = Some(before);
    world.save(Some(state))?;
    set_searching(world, 0)
}

fn set_searching(world: &mut impl World, value: u32) -> Result<(), String> {
    let value = value.to_string();
    let args = [
        "add",
        SEARCHING,
        "/v",
        SEARCHING_VALUE,
        "/t",
        "REG_DWORD",
        "/d",
        &value,
        "/f",
    ];
    must(world, "reg.exe", &args).map(|_| ())
}

fn search_again(world: &mut impl World, state: &mut State) {
    if let Some(before) = state.searching
        && set_searching(world, before).is_ok()
    {
        state.searching = None;
    }
}

/// Nothing runs at the next start.
fn dont_run_again(world: &mut impl World) {
    let _ = world.run("reg.exe", &["delete", RUN_ONCE, "/v", RUN_ONCE_VALUE, "/f"]);
}

/// Puts everything `arm` changed back.
fn disarm(world: &mut impl World, state: &mut State, drive: &str) {
    drop_entry(world, state);
    dont_run_again(world);
    search_again(world, state);
    if state.bitlocker {
        let _ = world.run("manage-bde.exe", &["-protectors", "-enable", drive]);
    }
    state.phase = Phase::Ready;
    let _ = world.save(Some(state));
}

/// Deletes the copied boot entry; Windows drops it from the next start too.
fn drop_entry(world: &mut impl World, state: &mut State) {
    if let Some(entry) = &state.entry
        && matches!(
            world.run("bcdedit.exe", &["/delete", entry, "/cleanup"]),
            Ok((0, _))
        )
    {
        state.entry = None;
        let _ = world.save(Some(state));
    }
}

/// It is over: nothing to remember, but a boot entry still to delete or a
/// value still to put back. Windows may refuse the first while it runs from
/// that entry; `tidy` tries again.
fn over(world: &mut impl World, state: &mut State) {
    search_again(world, state);
    state.phase = Phase::Ready;
    let left = (state.entry.is_some() || state.searching.is_some()).then_some(&*state);
    let _ = world.save(left);
}

/// The new driver is on, or the user doesn't want it.
fn close(world: &mut impl World, state: &mut State) {
    dont_run_again(world);
    over(world, state);
}

fn restart(world: &mut impl World, text: &str) {
    if world.ask(text) {
        let _ = world.run("shutdown.exe", &["/r", "/t", "0"]);
    }
}

/// What the protected copy does after a restart.
fn go_on(world: &mut impl World, state: &mut State, texts: &Texts) {
    let named = |text: &str| text.replace("{maker}", state.vendor.vendor().name());
    let (no_safe_mode, still_safe) = (named(texts.no_safe_mode), named(texts.still_safe));
    // First of all, so the starts after this one are normal whatever happens.
    drop_entry(world, state);
    match (state.phase, world.safe_mode()) {
        (Phase::Armed, true) => remove(world, state, texts),
        // Safe mode didn't start: the old driver is still there.
        (Phase::Armed, false) => {
            over(world, state);
            world.tell(&no_safe_mode);
        }
        (Phase::Removed, false) => choose(world, state, texts),
        (Phase::Removed, true) => {
            let _ = run_at_next_start(world);
            restart(world, &still_safe);
        }
        (Phase::Ready, _) => {}
    }
}

/// Asks which parts to install and installs them. Until that is done the
/// question comes back at every start.
fn choose(world: &mut impl World, state: &mut State, texts: &Texts) {
    let _ = run_at_next_start(world);
    let vendor = state.vendor.vendor();
    let mut installed = false;
    loop {
        let (outcome, window) = match world.asked(vendor) {
            Asked::Closed => return,
            Asked::For(Choice::Restart) => {
                let _ = world.run("shutdown.exe", &["/r", "/t", "0"]);
                return;
            }
            Asked::For(Choice::GiveUp) => {
                close(world, state);
                return;
            }
            Asked::For(Choice::Install(picked)) => {
                (install(world, state, picked.valid(vendor)), true)
            }
            Asked::For(Choice::MakersInstaller) => {
                (world.makers_installer(vendor, &state.card.clone()), true)
            }
            // It crashed after the driver was on: nothing left to ask.
            Asked::Broken if installed => return,
            Asked::Broken => {
                if !world.ask(&texts.no_window.replace("{maker}", vendor.name())) {
                    return;
                }
                let first = world.first(vendor);
                (install(world, state, first), false)
            }
        };
        if outcome.is_ok() {
            installed = true;
            state.installed = true;
            close(world, state);
        }
        if window && world.answer(&outcome) {
            continue;
        }
        let text = match &outcome {
            Ok(missed) if missed.is_empty() => texts.done.to_string(),
            Ok(missed) => format!("{}\n\n{} {}", texts.done, texts.missed, missed.join(", ")),
            Err(error) => format!("{}\n\n{error}\n\n{}", texts.not_installed, texts.backup),
        };
        world.tell(&text.replace("{maker}", vendor.name()));
        return;
    }
}

fn install(world: &mut impl World, state: &mut State, picked: Picked) -> Outcome {
    state.picked = Some(picked.clone());
    world.save(Some(state))?;
    world.install(state.vendor.vendor(), &state.card.clone(), &picked)
}

fn remove(world: &mut impl World, state: &mut State, texts: &Texts) {
    let vendor = state.vendor.vendor();
    if !world.ask(&texts.remove.replace("{maker}", vendor.name())) {
        over(world, state);
        restart(world, texts.unchanged);
        return;
    }
    let mut failed = Vec::new();
    for package in state.packages.clone() {
        world.say(&format!("{} {package}", texts.removing));
        let args = ["/delete-driver", &package, "/uninstall", "/force"];
        // 3010: gone, and Windows wants the restart that comes next anyway.
        if !matches!(world.run("pnputil.exe", &args), Ok((0 | 3010, _))) {
            failed.push(package);
        }
    }
    if failed.len() == state.packages.len() {
        over(world, state);
        restart(world, texts.not_removed);
        return;
    }
    world.say(texts.caches);
    world.clean_caches();
    state.phase = Phase::Removed;
    let ready = world
        .save(Some(state))
        .and_then(|()| run_at_next_start(world));
    if let Err(error) = ready {
        let text = texts.not_installed.replace("{maker}", vendor.name());
        world.tell(&format!("{text}\n\n{error}"));
    }
    restart(world, texts.restart);
}

/// The maker's packages among those `pnputil` lists.
fn packages_in(xml: &str, maker: Maker) -> Vec<String> {
    let field = |part: &str, open: &str, close: &str| -> Option<String> {
        let start = part.find(open)? + open.len();
        let end = part[start..].find(close)? + start;
        Some(part[start..end].to_string())
    };
    xml.split("<Driver ")
        .skip(1)
        .filter_map(|part| {
            let provider = field(part, "<ProviderName>", "</ProviderName>")?;
            let class = field(part, "<ClassName>", "</ClassName>")?;
            let name = field(part, "DriverName=\"", "\"")?;
            let number = name.strip_prefix("oem")?.strip_suffix(".inf")?;
            let ours = match maker {
                Maker::Nvidia => provider == "NVIDIA" && CLASSES.contains(&class.as_str()),
                Maker::Amd => {
                    let file = field(part, "<OriginalName>", "</OriginalName>")?.to_lowercase();
                    // "amdwin-u0206916.inf": the version is in the name.
                    let file = file.trim_end_matches(".inf");
                    let file = file.split_once("-u").map_or(file, |(file, _)| file);
                    provider.starts_with("Advanced Micro Devices")
                        && (class == "Display" || AMD_FILES.contains(&file))
                }
            };
            (ours && number.chars().all(|c| c.is_ascii_digit())).then_some(name)
        })
        .collect()
}

/// Where the old driver's copy stays.
pub fn backup() -> PathBuf {
    folder().join("backup")
}

fn state_file() -> PathBuf {
    folder().join("state.json")
}

fn load() -> Option<State> {
    serde_json::from_str(&std::fs::read_to_string(state_file()).ok()?).ok()
}

/// The drive Windows is on, as `C:`.
fn windows_drive() -> String {
    crate::processes::windows_dir()
        .to_string_lossy()
        .chars()
        .take(2)
        .collect()
}

/// The real PC, with the window that asks once it is open.
#[derive(Default)]
struct Pc {
    window: Option<Window>,
}

struct Window {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

fn open_window(vendor: Vendor) -> std::io::Result<Window> {
    let mut process = Command::new(std::env::current_exe()?)
        .args([WINDOW_ARG, vendor.name()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let missing = || std::io::Error::other("no pipe");
    Ok(Window {
        input: process.stdin.take().ok_or_else(missing)?,
        output: BufReader::new(process.stdout.take().ok_or_else(missing)?),
        process,
    })
}

/// For the window: sends what the user asked and waits for how it went.
/// `None`: the process that installs is gone.
pub fn send(choice: &Choice) -> Option<Outcome> {
    let line = serde_json::to_string(choice).ok()?;
    let mut out = std::io::stdout();
    writeln!(out, "{line}").and_then(|()| out.flush()).ok()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).ok()?;
    serde_json::from_str(&answer).ok()
}

impl World for Pc {
    fn run(&mut self, program: &str, args: &[&str]) -> Result<(i32, String), String> {
        let exe = crate::drivers::system32(program);
        let within = Duration::from_secs(10 * 60);
        let (code, out, error) = crate::cleanup::run_quietly(&exe, None, args, within)?;
        Ok((code, if out.trim().is_empty() { error } else { out }))
    }

    fn save(&mut self, state: Option<&State>) -> Result<(), String> {
        let file = state_file();
        match state {
            None => std::fs::remove_file(&file),
            Some(state) => serde_json::to_string(state)
                .map_err(std::io::Error::other)
                .and_then(|text| std::fs::write(&file, text)),
        }
        .map_err(|error| format!("{}: {error}", file.display()))
    }

    fn program(&self) -> String {
        program().to_string_lossy().into_owned()
    }

    fn safe_mode(&self) -> bool {
        safe_mode()
    }

    fn ask(&mut self, text: &str) -> bool {
        message(text, true)
    }

    fn tell(&mut self, text: &str) {
        message(text, false);
    }

    fn say(&mut self, text: &str) {
        println!("{text}");
    }

    fn clean_caches(&mut self) {
        let mut report = afla_core::cleanup::CleanupReport::default();
        crate::cleanup::run(
            afla_core::cleanup::CleanupItem::ShaderCache,
            &Default::default(),
            &mut report,
        );
    }

    fn asked(&mut self, vendor: Vendor) -> Asked {
        if self.window.is_none() {
            self.window = open_window(vendor).ok();
        }
        let Some(window) = &mut self.window else {
            return Asked::Broken;
        };
        loop {
            let mut line = String::new();
            match window.output.read_line(&mut line) {
                Ok(1..) => {}
                _ => break,
            }
            // Anything else the program writes is not for here.
            if let Ok(choice) = serde_json::from_str(&line) {
                return Asked::For(choice);
            }
        }
        let ended = window.process.wait();
        self.window = None;
        if ended.is_ok_and(|status| status.success()) {
            Asked::Closed
        } else {
            Asked::Broken
        }
    }

    fn answer(&mut self, outcome: &Outcome) -> bool {
        let Some(window) = &mut self.window else {
            return false;
        };
        serde_json::to_string(outcome).is_ok_and(|line| {
            matches!(window.process.try_wait(), Ok(None))
                && writeln!(window.input, "{line}")
                    .and_then(|()| window.input.flush())
                    .is_ok()
        })
    }

    fn first(&self, vendor: Vendor) -> Picked {
        Picked::first(vendor, crate::drivers::laptop())
    }

    fn install(&mut self, vendor: Vendor, card: &[String], picked: &Picked) -> Outcome {
        crate::driver_setup::install(vendor, card, picked, true)
    }

    fn makers_installer(&mut self, vendor: Vendor, card: &[String]) -> Outcome {
        crate::drivers::run_package(vendor)?;
        has_driver(card)
            .then(Vec::new)
            .ok_or_else(|| "Windows' basic driver is still in use".into())
    }
}

/// Whether the card has its maker's driver.
fn has_driver(card: &[String]) -> bool {
    card.first().is_some_and(|id| {
        crate::drivers::devices()
            .iter()
            .any(|device| device.ids.contains(id) && !device.basic())
    })
}

/// The copy of this program only administrators can change.
fn program() -> PathBuf {
    folder().join("afla-tweaks.exe")
}

fn safe_mode() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CLEANBOOT};
        // SAFETY: only reads a number.
        unsafe { GetSystemMetrics(SM_CLEANBOOT) != 0 }
    }
    #[cfg(not(windows))]
    false
}

/// A message box above the others; `true`: the user said yes.
fn message(text: &str, question: bool) -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            IDYES, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST,
            MB_YESNO, MessageBoxW,
        };
        use windows::core::{HSTRING, w};
        let kind = if question {
            MB_YESNO | MB_ICONWARNING
        } else {
            MB_OK | MB_ICONINFORMATION
        };
        // SAFETY: both texts live until the box closes.
        let answer = unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(text),
                w!("AFLA TWEAKS"),
                kind | MB_SETFOREGROUND | MB_TOPMOST,
            )
        };
        answer == IDYES
    }
    #[cfg(not(windows))]
    {
        let _ = (text, question);
        false
    }
}

/// Whether BitLocker protects the Windows drive. An answer that can't be read
/// is an error: the user must know before a start in safe mode.
fn bitlocker(world: &mut impl World, drive: &str) -> Result<bool, String> {
    let args = ["-status", drive, "-ProtectionAsErrorLevel"];
    match world.run("manage-bde.exe", &args)? {
        (0, _) => Ok(true),
        (1, _) => Ok(false),
        (code, _) => Err(format!("BitLocker: {code}")),
    }
}

/// Downloads, opens and checks the new driver, copies the old one aside:
/// nothing in Windows changes yet. Answers whether BitLocker is on.
pub fn prepare(wish: &Wish, step: impl Fn(&'static str)) -> Result<bool, String> {
    let drive = windows_drive();
    let (card, vendor) = crate::drivers::wished_card(wish)?;
    let maker = match vendor {
        Vendor::Amd => Maker::Amd,
        _ => Maker::Nvidia,
    };
    crate::drivers::check_room(FREE_BYTES)?;
    let mut world = Pc::default();
    let bitlocker = bitlocker(&mut world, &drive)?;
    let listed = must(
        &mut world,
        "pnputil.exe",
        &["/enum-drivers", "/format", "xml"],
    )?;
    let packages = packages_in(&listed, maker);
    if packages.is_empty() {
        return Err(format!("no {} driver", vendor.name()));
    }
    if let Some(mut old) = load() {
        drop_entry(&mut world, &mut old);
        if old.entry.is_some() {
            return Err("bcdedit /delete".into());
        }
        // One that was never finished starts over.
        close(&mut world, &mut old);
    }
    step("driver_download");
    crate::drivers::get_package(wish)?;
    // All the maker's cards lose their driver: the package must have them all.
    let cards: Vec<Device> = crate::drivers::devices()
        .into_iter()
        .filter(|device| device.display && device.vendor() == Some(vendor) && !device.basic())
        .collect();
    step("driver_unpack");
    let done = crate::driver_setup::unpack(vendor)
        .and_then(|()| crate::driver_setup::check_cards(vendor, &cards))
        .and_then(|()| {
            step("driver_backup");
            keep_old(&mut world, &packages)
        })
        .and_then(|()| {
            world.save(Some(&State {
                vendor: maker,
                card: card.ids,
                packages,
                bitlocker,
                ..State::default()
            }))
        });
    if done.is_err() {
        forget();
    }
    done.map(|()| bitlocker)
}

/// Copies the old driver and this program where the next steps find them.
fn keep_old(world: &mut impl World, packages: &[String]) -> Result<(), String> {
    let text = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    let backup = backup();
    match std::fs::remove_dir_all(&backup) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(text(&backup, error));
        }
        _ => {}
    }
    for package in packages {
        let to = backup.join(package.trim_end_matches(".inf"));
        std::fs::create_dir_all(&to).map_err(|error| text(&to, error))?;
        let to = to.to_string_lossy();
        must(world, "pnputil.exe", &["/export-driver", package, &to])?;
    }
    let ours = std::env::current_exe().map_err(|error| error.to_string())?;
    let copy = program();
    std::fs::copy(&ours, &copy).map_err(|error| text(&copy, error))?;
    Ok(())
}

/// Restarts in safe mode, once, to remove the old driver.
pub fn restart_to_remove() -> Result<(), String> {
    let mut state = load()
        .filter(|state| state.phase == Phase::Ready)
        .ok_or("not prepared")?;
    crate::drivers::check_package(state.vendor.vendor())?;
    arm(&mut Pc::default(), &mut state, &windows_drive())
}

/// Throws away what `prepare` made, but the old driver's copy and the package,
/// which stays until its driver is on.
fn forget() {
    let _ = std::fs::remove_file(state_file());
    let _ = std::fs::remove_file(program());
    crate::driver_setup::discard();
}

/// Whether the old driver is being removed and this package comes next.
pub(crate) fn needs_package(vendor: Vendor) -> bool {
    load().is_some_and(|state| state.phase != Phase::Ready && state.vendor.vendor() == vendor)
}

/// A driver was installed another way: the question of an installation left
/// halfway doesn't come back.
pub(crate) fn no_longer_needed() {
    if let Some(mut state) = load().filter(|state| state.phase == Phase::Removed) {
        close(&mut Pc::default(), &mut state);
        forget();
    }
}

/// When the resident starts: deletes a boot entry left behind and what an
/// installation that never went on, or is over, no longer needs.
pub fn tidy() {
    let mut state = load().unwrap_or_default();
    let mut world = Pc::default();
    if !safe_mode() {
        drop_entry(&mut world, &mut state);
    }
    if state.phase == Phase::Ready && state.searching.is_some() {
        over(&mut world, &mut state);
    }
    // The user, or Windows, put a driver on without the question.
    if state.phase == Phase::Removed
        && state.picked.is_none()
        && !safe_mode()
        && has_driver(&state.card)
    {
        close(&mut world, &mut state);
    }
    if state.phase == Phase::Ready && state.entry.is_none() && program().exists() {
        forget();
    }
    if load().is_none() {
        crate::drivers::tidy_packages();
    }
}

/// Deletes everything, with the emergency kit.
pub(crate) fn remove_folder() {
    // One left halfway must not start a program that is gone.
    if let Some(mut state) = load() {
        let mut world = Pc::default();
        drop_entry(&mut world, &mut state);
        close(&mut world, &mut state);
    }
    // What they were is written in this folder.
    crate::driver_setup::undo_settings();
    let _ = std::fs::remove_dir_all(folder());
}

/// The program Windows starts after each restart. Returns its exit code.
pub fn run(texts: &Texts) -> i32 {
    if !crate::resident::is_elevated() {
        // Windows asks, as for any program that needs the administrator.
        return i32::from(crate::resident::launch_as_admin(ARG).is_err());
    }
    let Some(mut state) = load() else {
        return 1;
    };
    #[cfg(windows)]
    if safe_mode() {
        // SAFETY: a release build has no console of its own; one more is
        // refused.
        unsafe {
            let _ = windows::Win32::System::Console::AllocConsole();
        }
    }
    let vendor = state.vendor.vendor();
    go_on(&mut Pc::default(), &mut state, texts);
    if state.installed {
        crate::drivers::package_done(vendor);
    } else if load().is_none() {
        crate::driver_setup::discard();
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = "{802d5e32-0784-11da-bd33-000476eba25f}";
    const TEXTS: Texts = Texts {
        remove: "remove?",
        removing: "removing",
        caches: "caches",
        not_removed: "not removed",
        unchanged: "unchanged",
        restart: "restart?",
        still_safe: "still safe",
        no_safe_mode: "no safe mode",
        no_window: "no window: {maker}?",
        done: "done",
        missed: "missed",
        not_installed: "not installed",
        backup: "backup",
    };

    #[derive(Default)]
    struct Fake {
        ran: Vec<String>,
        /// The command that fails, by its beginning.
        fails: &'static str,
        safe: bool,
        refuses: &'static str,
        saved: Option<State>,
        told: Vec<String>,
        /// What the window does, in order; then it is closed.
        window: Vec<Asked>,
        /// How each installation goes, in order; then all is well.
        outcomes: Vec<Outcome>,
        /// The window doesn't survive the installation.
        window_dies: bool,
        /// What Windows' search of drivers is set to.
        searching: &'static str,
    }

    impl World for Fake {
        fn run(&mut self, program: &str, args: &[&str]) -> Result<(i32, String), String> {
            let line = format!("{program} {}", args.join(" "));
            let fails = !self.fails.is_empty() && line.starts_with(self.fails);
            let query = line.starts_with("reg.exe query");
            self.ran.push(line);
            if query {
                return Ok((0, format!("    {SEARCHING_VALUE}    {}", self.searching)));
            }
            Ok((
                i32::from(fails),
                format!("La voce è stata copiata in {ENTRY}."),
            ))
        }
        fn save(&mut self, state: Option<&State>) -> Result<(), String> {
            self.saved = state.cloned();
            Ok(())
        }
        fn program(&self) -> String {
            r"C:\kit\afla-tweaks.exe".into()
        }
        fn safe_mode(&self) -> bool {
            self.safe
        }
        fn ask(&mut self, text: &str) -> bool {
            self.told.push(text.into());
            self.refuses.is_empty() || self.refuses != text
        }
        fn tell(&mut self, text: &str) {
            self.told.push(text.into());
        }
        fn say(&mut self, _: &str) {}
        fn clean_caches(&mut self) {
            self.ran.push("caches".into());
        }
        fn asked(&mut self, _: Vendor) -> Asked {
            if self.window.is_empty() {
                Asked::Closed
            } else {
                self.window.remove(0)
            }
        }
        fn answer(&mut self, outcome: &Outcome) -> bool {
            if !self.window_dies {
                self.told.push(format!("window {outcome:?}"));
            }
            !self.window_dies
        }
        fn first(&self, vendor: Vendor) -> Picked {
            Picked::first(vendor, true)
        }
        fn install(&mut self, vendor: Vendor, _: &[String], picked: &Picked) -> Outcome {
            let what = serde_json::to_string(picked).unwrap();
            self.ran.push(format!("install {} {what}", vendor.name()));
            if self.outcomes.is_empty() {
                Ok(Vec::new())
            } else {
                self.outcomes.remove(0)
            }
        }
        fn makers_installer(&mut self, vendor: Vendor, _: &[String]) -> Outcome {
            self.ran.push(format!("maker {}", vendor.name()));
            Ok(Vec::new())
        }
    }

    impl Fake {
        fn did(&self, start: &str) -> bool {
            self.ran.iter().any(|line| line.starts_with(start))
        }
    }

    fn state(phase: Phase) -> State {
        State {
            phase,
            packages: vec!["oem15.inf".into(), "oem16.inf".into()],
            entry: (phase == Phase::Armed).then(|| ENTRY.into()),
            bitlocker: true,
            // Turned off before the restart.
            searching: (phase != Phase::Ready).then_some(1),
            ..State::default()
        }
    }

    const SEARCH_ON: &str = "reg.exe add HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\DriverSearching /v SearchOrderConfig /t REG_DWORD /d 1";
    const SEARCH_OFF: &str = "reg.exe add HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\DriverSearching /v SearchOrderConfig /t REG_DWORD /d 0";

    fn picks(choices: &[afla_core::driver_choices::DriverChoice]) -> Picked {
        let mut picked = Picked::default();
        for choice in choices {
            picked.set(*choice, true);
        }
        picked
    }

    #[test]
    fn safe_mode_is_for_one_start_and_never_on_windows_own_entry() {
        let mut pc = Fake::default();
        let mut ready = state(Phase::Ready);
        arm(&mut pc, &mut ready, "C:").unwrap();
        assert!(pc.did(&format!("bcdedit.exe /set {ENTRY} safeboot minimal")));
        assert!(
            !pc.ran
                .iter()
                .any(|line| line.contains("safeboot") && !line.contains(ENTRY))
        );
        // The start changes only when all the rest is done.
        let last = &pc.ran[pc.ran.len() - 2..];
        assert_eq!(last[0], format!("bcdedit.exe /bootsequence {ENTRY}"));
        assert!(last[1].starts_with("shutdown.exe /r"));
        let saved = pc.saved.clone().unwrap();
        assert_eq!((saved.phase, saved.searching), (Phase::Armed, Some(1)));
        assert!(pc.did(SEARCH_OFF));
    }

    #[test]
    fn a_search_already_off_stays_off() {
        let mut pc = Fake {
            searching: "REG_DWORD    0x0",
            ..Fake::default()
        };
        let mut ready = state(Phase::Ready);
        arm(&mut pc, &mut ready, "C:").unwrap();
        disarm(&mut pc, &mut ready, "C:");
        assert!(!pc.did("reg.exe add HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\DriverS"));
    }

    #[test]
    fn whatever_fails_before_the_restart_is_put_back() {
        for fails in [
            SEARCH_OFF,
            "bcdedit.exe /set",
            "bcdedit.exe /displayorder",
            "reg.exe add",
            "manage-bde.exe -protectors -disable",
            "bcdedit.exe /bootsequence",
            "shutdown.exe",
        ] {
            let mut pc = Fake {
                fails,
                ..Fake::default()
            };
            let mut ready = state(Phase::Ready);
            assert!(arm(&mut pc, &mut ready, "C:").is_err(), "{fails}");
            assert!(pc.did(&format!("bcdedit.exe /delete {ENTRY}")), "{fails}");
            assert!(pc.did("reg.exe delete"), "{fails}");
            assert!(pc.did("manage-bde.exe -protectors -enable C:"), "{fails}");
            if pc.did(SEARCH_OFF) {
                assert!(pc.did(SEARCH_ON), "{fails}");
            }
            let saved = pc.saved.unwrap();
            assert_eq!((saved.phase, saved.entry), (Phase::Ready, None), "{fails}");
            assert_eq!(saved.searching, None, "{fails}");
        }
    }

    #[test]
    fn in_safe_mode_the_entry_goes_first_then_the_driver() {
        let mut pc = Fake {
            safe: true,
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Armed), &TEXTS);
        assert!(pc.ran[0].starts_with(&format!("bcdedit.exe /delete {ENTRY}")));
        assert!(pc.did("pnputil.exe /delete-driver oem15.inf /uninstall /force"));
        assert!(pc.did("pnputil.exe /delete-driver oem16.inf"));
        assert!(pc.did("caches") && pc.did("reg.exe add") && pc.did("shutdown.exe /r"));
        assert_eq!(pc.saved.unwrap().phase, Phase::Removed);
    }

    #[test]
    fn a_no_in_safe_mode_changes_nothing() {
        let mut pc = Fake {
            safe: true,
            refuses: "remove?",
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Armed), &TEXTS);
        assert!(
            !pc.did("pnputil.exe")
                && !pc.did("caches")
                && !pc
                    .did("reg.exe add HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce")
        );
        assert!(pc.did("bcdedit.exe /delete") && pc.did("shutdown.exe /r"));
        assert!(pc.did(SEARCH_ON));
        assert_eq!(pc.saved, None);
    }

    #[test]
    fn an_entry_windows_keeps_is_not_forgotten() {
        let mut pc = Fake {
            safe: true,
            refuses: "remove?",
            fails: "bcdedit.exe /delete",
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Armed), &TEXTS);
        assert!(!pc.did("pnputil.exe"));
        let saved = pc.saved.unwrap();
        assert_eq!(saved.phase, Phase::Ready);
        assert_eq!(saved.entry.as_deref(), Some(ENTRY));
    }

    /// Reads this PC's packages and changes nothing; it needs an NVIDIA card.
    #[test]
    #[ignore]
    fn finds_this_pcs_packages() {
        let args = ["/enum-drivers", "/format", "xml"];
        let listed = must(&mut Pc::default(), "pnputil.exe", &args).unwrap();
        println!("AMD {:?}", packages_in(&listed, Maker::Amd));
        let packages = packages_in(&listed, Maker::Nvidia);
        println!("NVIDIA {packages:?}");
        assert!(!packages.is_empty());
    }

    #[test]
    fn without_safe_mode_the_driver_is_never_touched() {
        let mut pc = Fake::default();
        go_on(&mut pc, &mut state(Phase::Armed), &TEXTS);
        assert!(!pc.did("pnputil.exe") && !pc.did("install"));
        assert_eq!(pc.told, ["no safe mode"]);
        assert_eq!(pc.saved, None);
        assert!(pc.did(SEARCH_ON));
    }

    #[test]
    fn a_driver_that_cannot_be_removed_stays() {
        let mut pc = Fake {
            safe: true,
            fails: "pnputil.exe",
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Armed), &TEXTS);
        assert!(!pc.did("caches") && pc.did(SEARCH_ON));
        assert_eq!(pc.told, ["remove?", "not removed"]);
        assert_eq!(pc.saved, None);
    }

    const ASK_AGAIN: &str =
        "reg.exe add HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce";

    #[test]
    fn the_normal_start_installs_what_the_window_asks() {
        use afla_core::driver_choices::DriverChoice::{HdmiAudio, NoUlps};
        let mut pc = Fake {
            // What another maker has is left out.
            window: vec![Asked::For(Choice::Install(picks(&[HdmiAudio, NoUlps])))],
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Removed), &TEXTS);
        // The question would come back if the PC stopped now.
        assert!(pc.ran[0].starts_with(ASK_AGAIN));
        assert!(pc.did(r#"install NVIDIA ["hdmi_audio"]"#));
        assert!(pc.did("reg.exe delete") && pc.did(SEARCH_ON));
        assert_eq!(pc.told, ["window Ok([])"]);
        assert_eq!(pc.saved, None);
        // Still in safe mode: it waits for a normal start.
        let mut pc = Fake {
            safe: true,
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Removed), &TEXTS);
        assert!(!pc.did("install") && pc.did(ASK_AGAIN));
    }

    #[test]
    fn a_window_closed_without_choosing_asks_again_at_the_next_start() {
        let mut pc = Fake::default();
        let mut removed = state(Phase::Removed);
        go_on(&mut pc, &mut removed, &TEXTS);
        assert!(pc.did(ASK_AGAIN));
        assert!(!pc.did("reg.exe delete") && !pc.did("install") && !pc.did(SEARCH_ON));
        assert_eq!(removed.phase, Phase::Removed);
    }

    #[test]
    fn giving_up_leaves_nothing_behind() {
        let mut pc = Fake {
            window: vec![Asked::For(Choice::GiveUp)],
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Removed), &TEXTS);
        assert!(pc.did("reg.exe delete") && pc.did(SEARCH_ON) && !pc.did("install"));
        assert_eq!(pc.saved, None);
    }

    #[test]
    fn after_a_failure_the_window_can_try_the_makers_installer() {
        let mut pc = Fake {
            window: vec![
                Asked::For(Choice::Install(picks(&[]))),
                Asked::For(Choice::MakersInstaller),
            ],
            outcomes: vec![Err("no".into())],
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Removed), &TEXTS);
        assert_eq!(pc.told, ["window Err(\"no\")", "window Ok([])"]);
        assert!(pc.did("maker NVIDIA"));
        assert_eq!(pc.saved, None);
        // Closed after a failure: the package and the question stay.
        let mut pc = Fake {
            window: vec![Asked::For(Choice::Install(picks(&[])))],
            outcomes: vec![Err("no".into())],
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Removed), &TEXTS);
        assert_eq!(pc.saved.clone().unwrap().phase, Phase::Removed);
        assert!(!pc.did("reg.exe delete"));
    }

    #[test]
    fn without_the_window_only_the_driver_goes_on() {
        let mut pc = Fake {
            window: vec![Asked::Broken],
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Removed), &TEXTS);
        assert!(pc.did(r#"install NVIDIA ["laptop_power"]"#));
        assert_eq!(pc.told, ["no window: NVIDIA?", "done"]);
        // It opened, then the screen took it away.
        let mut pc = Fake {
            window: vec![Asked::For(Choice::Install(picks(&[])))],
            window_dies: true,
            outcomes: vec![Ok(vec!["PhysX".into()])],
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Removed), &TEXTS);
        assert_eq!(pc.told, ["done\n\nmissed PhysX"]);
        assert_eq!(pc.saved, None);
    }

    #[test]
    fn a_state_from_before_amd_is_still_read() {
        let old = r#"{"phase":"Removed","packages":["oem1.inf"],"entry":null,"bitlocker":true}"#;
        let state: State = serde_json::from_str(old).unwrap();
        assert_eq!((state.phase, state.vendor), (Phase::Removed, Maker::Nvidia));
    }

    #[test]
    fn amds_chipset_and_sound_drivers_are_never_removed() {
        let driver = |name: &str, file: &str, class: &str| {
            format!(
                "<Driver DriverName=\"{name}\"><OriginalName>{file}</OriginalName><ProviderName>Advanced Micro Devices, Inc.</ProviderName><ClassName>{class}</ClassName></Driver>"
            )
        };
        let xml = [
            driver("oem1.inf", "amdgpio2.inf", "System"),
            driver("oem2.inf", "amdpsp.inf", "SecurityDevices"),
            driver("oem3.inf", "amdacpbus.inf", "MEDIA"),
            driver("oem4.inf", "u0206916.inf", "Display"),
            driver("oem5.inf", "amdwin-u0206916.inf", "Extension"),
            driver("oem6.inf", "AtihdWT6.inf", "MEDIA"),
            driver("oem7.inf", "AMDFDANS.inf", "SoftwareComponent"),
        ]
        .concat();
        assert_eq!(
            packages_in(&xml, Maker::Amd),
            ["oem4.inf", "oem5.inf", "oem6.inf", "oem7.inf"]
        );
        assert!(packages_in(&xml, Maker::Nvidia).is_empty());
    }

    #[test]
    fn only_nvidias_display_packages_are_removed() {
        let driver = |name: &str, provider: &str, class: &str| {
            format!(
                "<Driver DriverName=\"{name}\"><ProviderName>{provider}</ProviderName><ClassName>{class}</ClassName></Driver>"
            )
        };
        let xml = [
            driver("oem15.inf", "NVIDIA", "Display"),
            driver("oem16.inf", "NVIDIA Corporation", "Display"),
            driver("oem17.inf", "NVIDIA", "SoftwareDevice"),
            driver("oem18.inf", "Advanced Micro Devices, Inc.", "Display"),
            driver("oem19.inf", "NVIDIA", "MEDIA"),
            driver("oem2.inf /x", "NVIDIA", "Display"),
        ]
        .concat();
        assert_eq!(packages_in(&xml, Maker::Nvidia), ["oem15.inf", "oem19.inf"]);
    }

    #[test]
    fn the_new_entry_is_read_in_any_language() {
        assert_eq!(
            guid_in(&format!("copiata in {ENTRY}.")).as_deref(),
            Some(ENTRY)
        );
        assert_eq!(guid_in("The entry {current} was"), None);
        assert_eq!(guid_in("no"), None);
    }
}
