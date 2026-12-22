//! The tasks of Windows' Task Scheduler: the list for the page, and what the
//! resident does with one (turn on, turn off, start, stop). A task's state
//! before the app's first change stays in [`ORIGINALS`], in the kit's folder,
//! until it is put back.

use std::path::Path;

use afla_core::tasks::TaskOriginals;

/// The file with the original states, in the kit's folder.
pub(crate) const ORIGINALS: &str = "attivita.json";

/// Whether the tasks the app changed were on before.
pub fn originals(dir: &Path) -> TaskOriginals {
    std::fs::read_to_string(dir.join(ORIGINALS))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Turns a task on or off (`None`: as it was before the app). The original is
/// on disk before the change, and leaves it when the task is as before.
/// `state` and `set` are Windows, or a test's stand-in.
fn change(
    dir: &Path,
    path: &str,
    on: Option<bool>,
    state: impl Fn() -> Result<bool, String>,
    set: impl Fn(bool) -> Result<(), String>,
) -> Result<(), String> {
    let mut kept = originals(dir);
    let write = |kept: &TaskOriginals| {
        crate::recovery::secure_folder(dir)?;
        let text = serde_json::to_string_pretty(kept).map_err(|error| error.to_string())?;
        crate::atomic_file::write(&dir.join(ORIGINALS), text.as_bytes())
            .map_err(|error| format!("{ORIGINALS}: {error}"))
    };
    let before = state()?;
    let on = match on {
        Some(on) => on,
        None => *kept
            .get(path)
            .ok_or_else(|| format!("{path}: no original"))?,
    };
    if !kept.contains_key(path) {
        kept.insert(path.to_string(), before);
        write(&kept)?;
    }
    let changed = set(on);
    let now = if changed.is_ok() { on } else { before };
    if kept.get(path) == Some(&now) {
        kept.remove(path);
        write(&kept)?;
    }
    changed
}

/// `change` on Windows' own Task Scheduler.
pub fn set_enabled(dir: &Path, path: &str, on: Option<bool>) -> Result<(), String> {
    change(
        dir,
        path,
        on,
        || enabled(path),
        |on| imp::set_enabled(path, on),
    )
}

pub use imp::{enabled, list, run, stop, xml};

#[cfg(not(windows))]
mod imp {
    use afla_core::tasks::Task;

    pub fn list() -> Result<Vec<Task>, String> {
        Ok(Vec::new())
    }
    pub fn enabled(_: &str) -> Result<bool, String> {
        Err("Windows only".into())
    }
    pub fn set_enabled(_: &str, _: bool) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn run(_: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn stop(_: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn xml(_: &str) -> Result<String, String> {
        Err("Windows only".into())
    }
}

#[cfg(windows)]
mod imp {
    use afla_core::tasks::{Task, Trigger, TriggerKind, interval};
    use windows::Win32::Foundation::{VARIANT_BOOL, VARIANT_TRUE};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::System::TaskScheduler::{
        IExecAction, IRegisteredTask, ITaskDefinition, ITaskFolder, ITaskService, TASK_ENUM_HIDDEN,
        TASK_RUNLEVEL_HIGHEST, TASK_STATE_RUNNING, TaskScheduler,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::SHLoadIndirectString;
    use windows::core::{BSTR, HRESULT, HSTRING, Interface, Result as WinResult};

    /// A path longer than this isn't one of Task Scheduler's.
    const LONGEST: usize = 1024;

    fn message(error: windows::core::Error) -> String {
        error.message().trim().to_string()
    }

    fn root() -> WinResult<ITaskFolder> {
        // SAFETY: COM calls on this thread; every interface is released on drop.
        unsafe {
            // Already set up another way: Task Scheduler works in both.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let service: ITaskService =
                CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let none = VARIANT::default();
            service.Connect(&none, &none, &none, &none)?;
            service.GetFolder(&BSTR::from("\\"))
        }
    }

    /// The task with this very path.
    fn find(path: &str) -> Result<IRegisteredTask, String> {
        if !path.starts_with('\\') || path.len() > LONGEST || path.chars().any(char::is_control) {
            return Err("not a task".into());
        }
        // SAFETY: as in `root`.
        unsafe { root().and_then(|root| root.GetTask(&BSTR::from(path))) }.map_err(message)
    }

    pub fn enabled(path: &str) -> Result<bool, String> {
        // SAFETY: as in `root`.
        unsafe { find(path)?.Enabled() }
            .map(VARIANT_BOOL::as_bool)
            .map_err(message)
    }

    pub fn set_enabled(path: &str, on: bool) -> Result<(), String> {
        // SAFETY: as in `root`.
        unsafe { find(path)?.SetEnabled(on.into()) }.map_err(message)
    }

    pub fn run(path: &str) -> Result<(), String> {
        // SAFETY: as in `root`.
        unsafe { find(path)?.Run(&VARIANT::default()) }
            .map(|_| ())
            .map_err(message)
    }

    pub fn stop(path: &str) -> Result<(), String> {
        // SAFETY: as in `root`.
        unsafe { find(path)?.Stop(0) }.map_err(message)
    }

    /// The task's whole definition, as Task Scheduler exports it.
    pub fn xml(path: &str) -> Result<String, String> {
        // SAFETY: as in `root`.
        unsafe { find(path)?.Xml() }
            .map(|text| text.to_string())
            .map_err(message)
    }

    /// Every task this account can see, hidden ones included.
    pub fn list() -> Result<Vec<Task>, String> {
        let mut tasks = Vec::new();
        let mut folders = vec![root().map_err(message)?];
        while let Some(folder) = folders.pop() {
            // SAFETY: as in `root`; the collections count from 1.
            unsafe {
                if let Ok(inside) = folder.GetFolders(0) {
                    let count = inside.Count().unwrap_or(0);
                    folders.extend((1..=count).filter_map(|at| inside.get_Item(&at.into()).ok()));
                }
                if let Ok(inside) = folder.GetTasks(TASK_ENUM_HIDDEN.0) {
                    let count = inside.Count().unwrap_or(0);
                    tasks.extend(
                        (1..=count)
                            .filter_map(|at| inside.get_Item(&at.into()).ok())
                            .filter_map(|task| read(&task).ok()),
                    );
                }
            }
        }
        Ok(tasks)
    }

    /// Text a property writes in `into`; empty when it has none.
    fn text(get: impl FnOnce(*mut BSTR) -> WinResult<()>) -> String {
        let mut value = BSTR::new();
        let _ = get(&mut value);
        value.to_string()
    }

    /// "$(@%SystemRoot%\system32\defragsvc.dll,-801)" is a text inside that
    /// file, in the language of Windows.
    fn localized(text: String) -> String {
        let Some(place) = text
            .strip_prefix("$(")
            .and_then(|text| text.strip_suffix(')'))
        else {
            return text.trim().to_string();
        };
        let mut found = [0u16; 2048];
        // SAFETY: the buffer's length goes with it; the reserved argument is none.
        let read = unsafe { SHLoadIndirectString(&HSTRING::from(place), &mut found, None) };
        if read.is_err() {
            return String::new();
        }
        let end = found.iter().position(|c| *c == 0).unwrap_or(found.len());
        String::from_utf16_lossy(&found[..end]).trim().to_string()
    }

    /// An OLE date (days since 30/12/1899, local) as seconds since 1970.
    /// Windows writes "never" as a date of the last century.
    pub(super) fn seconds(date: f64) -> Option<i64> {
        const YEAR_2000: f64 = 36_526.;
        (date >= YEAR_2000).then(|| ((date - 25_569.) * 86_400.).round() as i64)
    }

    unsafe fn read(task: &IRegisteredTask) -> WinResult<Task> {
        // SAFETY: as in `root`; the pointers written are locals of this call.
        unsafe {
            let last_result = task.LastTaskResult().unwrap_or(0);
            let mut read = Task {
                path: task.Path()?.to_string(),
                name: task.Name()?.to_string(),
                description: String::new(),
                author: String::new(),
                enabled: task.Enabled()?.as_bool(),
                running: task.State()? == TASK_STATE_RUNNING,
                hidden: false,
                last_run: task.LastRunTime().ok().and_then(seconds),
                next_run: task.NextRunTime().ok().and_then(seconds),
                last_result: last_result as u32,
                last_error: if last_result == 0 {
                    String::new()
                } else {
                    HRESULT(last_result).message().trim().to_string()
                },
                triggers: Vec::new(),
                actions: Vec::new(),
                account: String::new(),
                elevated: false,
            };
            if let Ok(definition) = task.Definition() {
                describe(&definition, &mut read);
            }
            Ok(read)
        }
    }

    /// What is missing stays empty: a task is shown all the same.
    unsafe fn describe(definition: &ITaskDefinition, task: &mut Task) {
        // SAFETY: as in `read`.
        unsafe {
            if let Ok(info) = definition.RegistrationInfo() {
                task.description = localized(text(|into| info.Description(into)));
                task.author = localized(text(|into| info.Author(into)));
            }
            if let Ok(principal) = definition.Principal() {
                task.account = text(|into| principal.UserId(into));
                if task.account.is_empty() {
                    task.account = text(|into| principal.GroupId(into));
                }
                let mut level = Default::default();
                let _ = principal.RunLevel(&mut level);
                task.elevated = level == TASK_RUNLEVEL_HIGHEST;
            }
            if let Ok(settings) = definition.Settings() {
                let mut hidden = VARIANT_BOOL::default();
                let _ = settings.Hidden(&mut hidden);
                task.hidden = hidden.as_bool();
            }
            if let Ok(triggers) = definition.Triggers() {
                let mut count = 0;
                let _ = triggers.Count(&mut count);
                for trigger in (1..=count).filter_map(|at| triggers.get_Item(at).ok()) {
                    let mut kind = Default::default();
                    let _ = trigger.Type(&mut kind);
                    let mut enabled = VARIANT_TRUE;
                    let _ = trigger.Enabled(&mut enabled);
                    task.triggers.push(Trigger {
                        kind: TriggerKind::from_number(kind.0),
                        start: text(|into| trigger.StartBoundary(into)),
                        every: trigger
                            .Repetition()
                            .ok()
                            .and_then(|repeat| interval(&text(|into| repeat.Interval(into)))),
                        enabled: enabled.as_bool(),
                    });
                }
            }
            if let Ok(actions) = definition.Actions() {
                let mut count = 0;
                let _ = actions.Count(&mut count);
                for action in (1..=count).filter_map(|at| actions.get_Item(at).ok()) {
                    // The others run code inside Windows, without a program.
                    if let Ok(program) = action.cast::<IExecAction>() {
                        let path = text(|into| program.Path(into));
                        let arguments = text(|into| program.Arguments(into));
                        task.actions
                            .push(format!("{path} {arguments}").trim().to_string());
                    }
                }
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::cell::Cell;

    use super::*;

    struct Folder(std::path::PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// `secure_folder` needs the administrator; without it nothing may change.
    #[test]
    fn without_a_saved_original_nothing_changes() {
        let dir = Folder(std::env::temp_dir().join(format!("afla-tasks-{}", std::process::id())));
        std::fs::create_dir_all(&dir.0).unwrap();
        let on = Cell::new(true);
        let set = |to| {
            on.set(to);
            Ok(())
        };
        let state = || Ok(on.get());
        if change(&dir.0, r"\a", Some(false), state, set).is_err() {
            assert!(on.get(), "changed without its original on disk");
            return;
        }
        assert_eq!(originals(&dir.0).get(r"\a"), Some(&true));
        assert!(!on.get());
        // A second change keeps the first original.
        change(&dir.0, r"\a", Some(false), state, set).unwrap();
        assert_eq!(originals(&dir.0).get(r"\a"), Some(&true));
        // Back as before: nothing left to put back.
        change(&dir.0, r"\a", None, state, set).unwrap();
        assert!(on.get() && originals(&dir.0).is_empty());
        assert!(change(&dir.0, r"\a", None, state, set).is_err());
        // A failed change leaves nothing to put back.
        let refused = |_| Err("refused".to_string());
        assert!(change(&dir.0, r"\a", Some(false), state, refused).is_err());
        assert!(originals(&dir.0).is_empty());
    }

    #[test]
    fn dates_of_the_last_century_mean_never() {
        assert_eq!(imp::seconds(0.), None);
        assert_eq!(imp::seconds(36_494.), None);
        // 1/1/2026 at noon.
        assert_eq!(imp::seconds(46_023.5), Some(1_767_268_800));
    }

    #[test]
    fn paths_that_arent_tasks_are_refused() {
        for path in ["", "Task", r"\No such task of AFLA", "\\a\n", r"\..\..\x"] {
            assert!(enabled(path).is_err(), "{path:?}");
        }
    }

    /// What this PC says; it only reads.
    #[test]
    #[ignore = "reads this PC's tasks"]
    fn what_this_pc_says() {
        let since = std::time::Instant::now();
        let tasks = list().unwrap();
        println!("{} tasks in {:?}", tasks.len(), since.elapsed());
        assert!(tasks.len() > 20);
        let count = |keep: fn(&afla_core::tasks::Task) -> bool| {
            tasks.iter().filter(|task| keep(task)).count()
        };
        println!(
            "described {} authors {} triggers {} programs {} ran {} next {} hidden {} raw {}",
            count(|t| !t.description.is_empty()),
            count(|t| !t.author.is_empty()),
            count(|t| !t.triggers.is_empty()),
            count(|t| !t.actions.is_empty()),
            count(|t| t.last_run.is_some()),
            count(|t| t.next_run.is_some()),
            count(|t| t.hidden),
            count(|t| t.description.contains("$(@") || t.author.contains("$(@")),
        );
        let defrag = tasks.iter().find(|task| task.name == "ScheduledDefrag");
        println!("{defrag:#?}");
        assert!(xml(&tasks[0].path).unwrap().contains("<Task"));
    }
}
