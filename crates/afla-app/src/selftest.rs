//! `--selftest-tweaks`: no window. For each tweak of the catalog it saves the
//! values, applies, checks, undoes and compares with the saved values, then
//! always puts the saved values back. Touches only the registry values and
//! the SystemParametersInfo settings listed in `afla_core::tweaks::CATALOG`.

use afla_core::tweaks::{TweakId, catalog};
use afla_system::tweaks::{apply, is_applied, restore, restore_exact, snapshot};

/// Runs the test of one tweak: `Ok` is a PASS note, `Err` the reason it failed.
fn check(id: TweakId) -> Result<&'static str, String> {
    let original = snapshot(id).map_err(|e| format!("snapshot: {e}"))?;
    let was_on = is_applied(id).map_err(|e| format!("is_applied before: {e}"))?;
    let outcome = (|| {
        apply(id).map_err(|e| format!("apply: {e}"))?;
        if is_applied(id) != Ok(true) {
            return Err("is_applied is not true after apply".to_string());
        }
        restore(id, Some(&original)).map_err(|e| format!("restore: {e}"))?;
        let after = snapshot(id).map_err(|e| format!("snapshot after: {e}"))?;
        if after == original {
            Ok("restored identical")
        } else if was_on && is_applied(id) == Ok(false) {
            // The tweak was already on: undo switches it off, as the switch asks.
            Ok("was already on, undo switched it off")
        } else {
            Err(format!("values differ: {original:?} then {after:?}"))
        }
    })();
    // Whatever happened, the PC ends as it was.
    let back = restore_exact(id, &original).map_err(|e| format!("put back: {e}"));
    let end = snapshot(id).map_err(|e| format!("snapshot at end: {e}"));
    match (outcome, back, end) {
        (_, Err(error), _) | (_, _, Err(error)) => Err(error),
        (_, Ok(()), Ok(end)) if end != original => Err("values not back at the end".to_string()),
        (outcome, _, _) => outcome,
    }
}

/// Returns the exit code: 0 only if every tweak passed.
pub fn run() -> i32 {
    let mut report = String::new();
    let mut failed = 0;
    for tweak in afla_core::tweaks::CATALOG.iter() {
        let id = tweak.id;
        debug_assert!(catalog(id).is_some());
        match check(id) {
            Ok(note) => report.push_str(&format!("PASS {}: {note}\n", id.key())),
            Err(reason) => {
                failed += 1;
                report.push_str(&format!("FAIL {}: {reason}\n", id.key()));
            }
        }
    }
    report.push_str(&format!(
        "{} of {} passed\n",
        afla_core::tweaks::CATALOG.len() - failed,
        afla_core::tweaks::CATALOG.len()
    ));
    print!("{report}");
    // Release builds have no console: the same text is also left in a file.
    let path = std::env::temp_dir().join("afla-selftest-tweaks.txt");
    if let Err(error) = std::fs::write(&path, &report) {
        eprintln!("Could not write {}: {error}", path.display());
    }
    i32::from(failed > 0)
}

/// `--selftest-kit <folder>`: no window, needs the administrator. Writes an
/// emergency kit with one entry of every kind to `<folder>`, as the real kit
/// is written (same permissions and checks). The test hives that the script
/// then restores are built by `target\afla-proof\kit\proof.ps1`.
pub fn write_test_kit(dir: &str) -> i32 {
    use afla_core::emergency_kit::{EmergencyKit, KitAction, KitData, KitEntry, KitRoot};
    let entry = |root: KitRoot, path: &str, name: &str, action: KitAction| KitEntry {
        tweak: "selftest".into(),
        root,
        path: path.into(),
        name: name.into(),
        action,
        changed_unix: 0,
    };
    let user = || KitRoot::User {
        sid: "S-1-5-21-1-2-3-1001".into(),
    };
    let mut kit = EmergencyKit::default();
    let recorded = kit.record(vec![
        entry(
            KitRoot::Software,
            r"Policies\Microsoft\Windows\System",
            "EnableActivityFeed",
            KitAction::DeleteValue,
        ),
        entry(
            KitRoot::Software,
            r"Policies\Microsoft\Windows\Windows Search",
            "AllowSearchToUseLocation",
            KitAction::Set {
                original: KitData::Dword(1),
            },
        ),
        entry(
            KitRoot::System,
            r"CurrentControlSet\Control\FileSystem",
            "LongPathsEnabled",
            KitAction::Set {
                original: KitData::Dword(0),
            },
        ),
        entry(
            user(),
            r"Software\AFLA Existing",
            "",
            KitAction::Set {
                original: KitData::Str(String::new()),
            },
        ),
        entry(
            user(),
            r"Software\Policies\AFLA Created",
            "",
            KitAction::DeleteKey,
        ),
        entry(
            user(),
            r"Software\Policies\AFLA Created",
            "NoBing",
            KitAction::DeleteValue,
        ),
    ]);
    let result = recorded
        .map_err(|error| error.to_string())
        .and_then(|()| afla_system::recovery::write_kit_to(std::path::Path::new(dir), &kit));
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            let _ = std::fs::write(std::env::temp_dir().join("afla-selftest-kit.txt"), error);
            1
        }
    }
}
