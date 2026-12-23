//! The clean installation of NVIDIA's driver (PRD §6.2): the package is
//! downloaded and checked first, Windows starts once in safe mode, the old
//! driver goes away there, and NVIDIA's installer opens at the next normal
//! start.
//!
//! The PC can't stay in safe mode: it starts there through a copy of the boot
//! entry used for one start only (`bcdedit /bootsequence`), never by changing
//! the entry Windows always uses. A crash, a power cut or an account that
//! can't sign in only needs one more restart.
//!
//! The two steps after a restart run without the app's window, which may not
//! draw with Windows' basic graphics driver: a console and message boxes.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The argument Windows starts the protected copy with, after a restart.
pub const ARG: &str = "--clean-driver";
const RUN_ONCE: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce";
/// The asterisk makes Windows run it in safe mode too.
const RUN_ONCE_VALUE: &str = "*AflaTweaksDriver";
/// What is removed: the graphics driver and the parts NVIDIA's installer puts
/// back. Its platform controllers on laptops are not among them.
const CLASSES: [&str; 4] = ["Display", "MEDIA", "Extension", "SoftwareComponent"];
/// The package, the old driver's copy and the installation need room.
const FREE_BYTES: u64 = 10_000_000_000;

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
struct State {
    phase: Phase,
    /// NVIDIA's packages in Windows' driver store (`oem15.inf`).
    packages: Vec<String>,
    /// The copied boot entry, while it exists.
    entry: Option<String>,
    /// BitLocker protects the Windows drive.
    bitlocker: bool,
}

/// What the user reads in the two steps outside the app.
pub struct Texts {
    pub remove: &'static str,
    pub removing: &'static str,
    pub caches: &'static str,
    pub not_removed: &'static str,
    pub unchanged: &'static str,
    pub restart: &'static str,
    pub still_safe: &'static str,
    pub no_safe_mode: &'static str,
    pub installing: &'static str,
    pub done: &'static str,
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
    /// Checks NVIDIA's package again and runs its installer.
    fn install(&mut self) -> Result<(), String>;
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
    if state.bitlocker {
        // For the safe mode start and the one after it; then it is back by
        // itself.
        let args = ["-protectors", "-disable", drive, "-RebootCount", "2"];
        must(world, "manage-bde.exe", &args)?;
    }
    must(world, "bcdedit.exe", &["/bootsequence", &entry])?;
    must(world, "shutdown.exe", &["/r", "/t", "5"]).map(|_| ())
}

/// Puts everything `arm` changed back.
fn disarm(world: &mut impl World, state: &mut State, drive: &str) {
    drop_entry(world, state);
    let _ = world.run("reg.exe", &["delete", RUN_ONCE, "/v", RUN_ONCE_VALUE, "/f"]);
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

/// It is over: nothing to remember, but a boot entry still to delete.
/// Windows may refuse while it runs from that entry; `tidy` tries again.
fn over(world: &mut impl World, state: &mut State) {
    state.phase = Phase::Ready;
    let left = state.entry.is_some().then_some(&*state);
    let _ = world.save(left);
}

fn restart(world: &mut impl World, text: &str) {
    if world.ask(text) {
        let _ = world.run("shutdown.exe", &["/r", "/t", "0"]);
    }
}

/// What the protected copy does after a restart.
fn go_on(world: &mut impl World, state: &mut State, texts: &Texts) {
    // First of all, so the starts after this one are normal whatever happens.
    drop_entry(world, state);
    match (state.phase, world.safe_mode()) {
        (Phase::Armed, true) => remove(world, state, texts),
        // Safe mode didn't start: the old driver is still there.
        (Phase::Armed, false) => {
            over(world, state);
            world.tell(texts.no_safe_mode);
        }
        (Phase::Removed, false) => {
            world.say(texts.installing);
            let text = match world.install() {
                Ok(()) => texts.done.to_string(),
                Err(error) => format!("{}\n\n{error}", texts.not_installed),
            };
            over(world, state);
            world.tell(&format!("{text}\n\n{}", texts.backup));
        }
        (Phase::Removed, true) => {
            let _ = run_at_next_start(world);
            restart(world, texts.still_safe);
        }
        (Phase::Ready, _) => {}
    }
}

fn remove(world: &mut impl World, state: &mut State, texts: &Texts) {
    if !world.ask(texts.remove) {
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
        world.tell(&format!("{}\n\n{error}", texts.not_installed));
    }
    restart(world, texts.restart);
}

/// NVIDIA's packages among those `pnputil` lists.
fn packages_in(xml: &str) -> Vec<String> {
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
            (provider == "NVIDIA"
                && CLASSES.contains(&class.as_str())
                && number.chars().all(|c| c.is_ascii_digit()))
            .then_some(name)
        })
        .collect()
}

fn folder() -> PathBuf {
    crate::recovery::kit_dir().join("Driver")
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

/// The real PC.
struct Pc;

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

    fn install(&mut self) -> Result<(), String> {
        crate::drivers::run_package(afla_core::drivers::Vendor::Nvidia)
    }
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

/// Downloads and checks the new driver, copies the old one aside: nothing in
/// Windows changes yet. Answers whether BitLocker is on.
pub fn prepare(step: impl Fn(&'static str)) -> Result<bool, String> {
    let drive = windows_drive();
    let free = crate::storage::drives()
        .into_iter()
        .find(|disk| disk.root.to_string_lossy().starts_with(&drive))
        .map_or(0, |disk| disk.free);
    if free < FREE_BYTES {
        return Err(format!(
            "{drive} {} / {}",
            afla_core::format::bytes(free),
            afla_core::format::bytes(FREE_BYTES)
        ));
    }
    let mut world = Pc;
    let bitlocker = bitlocker(&mut world, &drive)?;
    let listed = must(
        &mut world,
        "pnputil.exe",
        &["/enum-drivers", "/format", "xml"],
    )?;
    let packages = packages_in(&listed);
    if packages.is_empty() {
        return Err("no NVIDIA driver".into());
    }
    if let Some(mut old) = load() {
        drop_entry(&mut world, &mut old);
        if old.entry.is_some() {
            return Err("bcdedit /delete".into());
        }
    }
    step("driver_download");
    crate::drivers::get_package(afla_core::drivers::Vendor::Nvidia)?;
    step("driver_backup");
    let done = keep_old(&mut world, &packages).and_then(|()| {
        world.save(Some(&State {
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
    crate::drivers::check_package(afla_core::drivers::Vendor::Nvidia)?;
    arm(&mut Pc, &mut state, &windows_drive())
}

/// Throws away what `prepare` made, but the old driver's copy.
fn forget() {
    let _ = std::fs::remove_file(state_file());
    let _ = std::fs::remove_file(program());
    crate::drivers::discard_package(afla_core::drivers::Vendor::Nvidia);
}

/// When the resident starts: deletes a boot entry left behind and what an
/// installation that never went on, or is over, no longer needs.
pub fn tidy() {
    let mut state = load().unwrap_or_default();
    if !safe_mode() {
        drop_entry(&mut Pc, &mut state);
    }
    if state.phase == Phase::Ready && state.entry.is_none() && program().exists() {
        forget();
    }
}

/// Deletes everything, with the emergency kit.
pub(crate) fn remove_folder() {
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
    // SAFETY: a release build has no console of its own; one more is refused.
    unsafe {
        let _ = windows::Win32::System::Console::AllocConsole();
    }
    go_on(&mut Pc, &mut state, texts);
    if load().is_none() {
        crate::drivers::discard_package(afla_core::drivers::Vendor::Nvidia);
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
        installing: "installing",
        done: "done",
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
    }

    impl World for Fake {
        fn run(&mut self, program: &str, args: &[&str]) -> Result<(i32, String), String> {
            let line = format!("{program} {}", args.join(" "));
            let fails = !self.fails.is_empty() && line.starts_with(self.fails);
            self.ran.push(line);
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
        fn install(&mut self) -> Result<(), String> {
            self.ran.push("install".into());
            Ok(())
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
        }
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
        assert_eq!(pc.saved.unwrap().phase, Phase::Armed);
    }

    #[test]
    fn whatever_fails_before_the_restart_is_put_back() {
        for fails in [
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
            let saved = pc.saved.unwrap();
            assert_eq!((saved.phase, saved.entry), (Phase::Ready, None), "{fails}");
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
        assert!(!pc.did("pnputil.exe") && !pc.did("caches") && !pc.did("reg.exe add"));
        assert!(pc.did("bcdedit.exe /delete") && pc.did("shutdown.exe /r"));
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
    fn finds_this_pcs_nvidia_packages() {
        let listed = must(&mut Pc, "pnputil.exe", &["/enum-drivers", "/format", "xml"]).unwrap();
        let packages = packages_in(&listed);
        println!("{packages:?}");
        assert!(!packages.is_empty());
    }

    #[test]
    fn without_safe_mode_the_driver_is_never_touched() {
        let mut pc = Fake::default();
        go_on(&mut pc, &mut state(Phase::Armed), &TEXTS);
        assert!(!pc.did("pnputil.exe") && !pc.did("install"));
        assert_eq!(pc.told, ["no safe mode"]);
        assert_eq!(pc.saved, None);
    }

    #[test]
    fn a_driver_that_cannot_be_removed_stays() {
        let mut pc = Fake {
            safe: true,
            fails: "pnputil.exe",
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Armed), &TEXTS);
        assert!(!pc.did("caches") && !pc.did("reg.exe add"));
        assert_eq!(pc.told, ["remove?", "not removed"]);
        assert_eq!(pc.saved, None);
    }

    #[test]
    fn the_normal_start_opens_the_installer() {
        let mut pc = Fake::default();
        go_on(&mut pc, &mut state(Phase::Removed), &TEXTS);
        assert!(pc.did("install") && !pc.did("pnputil.exe"));
        assert_eq!(pc.told, ["done\n\nbackup"]);
        assert_eq!(pc.saved, None);
        // Still in safe mode: it waits for a normal start.
        let mut pc = Fake {
            safe: true,
            ..Fake::default()
        };
        go_on(&mut pc, &mut state(Phase::Removed), &TEXTS);
        assert!(!pc.did("install") && pc.did("reg.exe add"));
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
        assert_eq!(packages_in(&xml), ["oem15.inf", "oem19.inf"]);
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
