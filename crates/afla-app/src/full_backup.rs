//! What a backup holds besides the settings, the presets, the optimizations
//! and the startup programs: the profile, the automatic jobs, the app's own
//! files, and the values of Windows the pages change (`afla_core::backup::Kept`).
//!
//! What needs the administrator (services, DNS, tasks) is not here: each has
//! its way back in the Backup page. Neither is the size of the screens, which
//! nobody should change without a question.

use std::collections::BTreeMap;
use std::path::Path;

use afla_core::backup::{BackupBundle, BackupOptions, Kept};
use afla_core::battery_icon::{PICTURE_BYTES, PICTURES, picture_file};
use afla_core::input::Setting;
use afla_core::macros::Macros;
use afla_core::mouse_profiles::Profiles;
use afla_core::originals::{Original, Originals};
use afla_core::remap::Remaps;
use afla_core::screen_rules::Rules;
use afla_system::resident::serde_json;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use gpui_kit::App;

use crate::app::AflaApp;
use crate::profile::AppProfile;
use crate::schedule::AppSchedule;
use crate::settings_store;
use crate::{input_page, personalize_page, power_page, transfer};

const MACROS: &str = "macros.json";
const ADVICE: &str = "ignored-advice.json";
/// The app's files a backup holds; the records of what was in Windows before a
/// change are never among them: an old one would lose the way back.
const FILES: [&str; 5] = [
    MACROS,
    afla_system::remap::FILE,
    afla_system::mouse_watch::PROFILES,
    afla_system::screen_watch::RULES,
    ADVICE,
];

/// What the user wants in it, as it is now. One that is made by itself, often
/// right before a change, reads only the power plan in use: all of them take
/// half a second.
pub fn collect(cx: &App, options: BackupOptions, auto: bool) -> Kept {
    let mut kept = Kept::default();
    if options.windows {
        (kept.windows, kept.power_plan) = on_its_own(|| windows(!auto)).unwrap_or_default();
    }
    if options.app_data {
        // The menu of the tray icon has neither.
        kept.account = (cx.has_global::<AppProfile>()).then(|| transfer::account(cx));
        kept.automatic = (cx.has_global::<AppSchedule>()).then(|| transfer::automatic(cx));
        kept.files = settings_store::data_dir().map_or_else(BTreeMap::new, |dir| files(&dir));
    }
    kept
}

fn files(dir: &Path) -> BTreeMap<String, String> {
    let texts = FILES.into_iter().filter_map(|name| {
        let text = std::fs::read_to_string(dir.join(name)).ok()?;
        Some((name.to_string(), text))
    });
    let pictures = (0..PICTURES).map(picture_file).filter_map(|name| {
        let bytes = std::fs::read(dir.join(&name)).ok()?;
        (bytes.len() == PICTURE_BYTES).then(|| (name, BASE64.encode(bytes)))
    });
    texts.chain(pictures).collect()
}

/// The values of Windows and the power plan in use. One that can't be read is
/// left out: "it was not there" is an answer of its own.
fn windows(every_plan: bool) -> (Originals, Option<String>) {
    let mut now = Originals::default();
    for setting in Setting::ALL {
        if let Ok(value) = afla_system::input::read(setting) {
            now.before(setting.key(), Some(Original::Number(value)));
        }
    }
    personalize_page::keep(&mut now);
    let plan = power_page::keep(&mut now, every_plan);
    (now, plan)
}

/// Windows is asked about the background with COM, never on the window's
/// thread: waiting there lets other messages in.
fn on_its_own<T: Send>(job: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|scope| scope.spawn(job).join().ok())
}

/// Gives back what is the app's. The pages read it again with `reread`. Says
/// what could not be saved.
pub fn give_back_app(kept: &Kept, cx: &mut App) -> Vec<String> {
    let mut errors = Vec::new();
    let at = crate::i18n::at(cx);
    let mut saved = |result: Result<(), String>| errors.extend(result.err());
    if let Some(account) = &kept.account
        && *account != transfer::account(cx)
    {
        let lost = crate::i18n::transfer::PICTURE_LOST[at];
        saved(transfer::take_account(account, cx).map_err(|_| lost.to_string()));
    }
    if let Some(automatic) = &kept.automatic {
        transfer::take_automatic(automatic.clone(), cx);
    }
    // Each file is read the way the app always does, which drops what makes no
    // sense. An empty one takes nothing away from what there is.
    let text = |name: &str| kept.files.get(name).map(String::as_str).unwrap_or_default();
    let macros = Macros::from_json(text(MACROS));
    if !macros.list.is_empty() {
        saved(settings_store::save_macros(&macros));
    }
    let remaps = Remaps::from_json(text(afla_system::remap::FILE));
    if !remaps.is_empty() {
        saved(settings_store::save_remaps(&remaps));
    }
    let profiles = Profiles::from_json(text(afla_system::mouse_watch::PROFILES));
    if !profiles.list.is_empty() {
        saved(settings_store::save_mouse_profiles(&profiles));
    }
    let rules = Rules::from_json(text(afla_system::screen_watch::RULES));
    if !rules.list.is_empty() {
        saved(settings_store::save_screen_rules(&rules));
    }
    if let Ok(ignored) = serde_json::from_str(text(ADVICE)) {
        saved(settings_store::save_ignored_advice(&ignored));
    }
    for name in (0..PICTURES).map(picture_file) {
        if let Ok(bytes) = BASE64.decode(text(&name))
            && bytes.len() == PICTURE_BYTES
            && let Some(dir) = settings_store::data_dir()
        {
            let written = afla_system::atomic_file::write(&dir.join(&name), &bytes);
            saved(written.map_err(|error| error.to_string()));
        }
    }
    errors
}

/// The pages that keep what they read look at the disk again.
pub fn reread(app: &mut AflaApp) {
    input_page::reread(app);
    app.hardware.custom.reread();
}

/// How the values of Windows went.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Back {
    pub changed: usize,
    pub errors: Vec<String>,
}

/// Puts back the values of Windows that are different now, each with what it
/// was among the originals, like a change made in its page. What this PC no
/// longer has (a power plan, a screen, a picture) is left alone. It takes a
/// moment: never on the window's thread.
pub fn give_back_windows(kept: &Kept, at: usize) -> Back {
    if kept.windows.is_empty() && kept.power_plan.is_none() {
        return Back::default();
    }
    let (now, plan) = windows(true);
    let mut back = Back::default();
    let mut look = false;
    for (key, before, value) in kept.windows.changed_in(&now) {
        let result = if key.starts_with("power/") {
            power_page::give_back(&key, before, value)
        } else if key.starts_with("look/") {
            if personalize_page::is_gone(&key, &value) {
                continue;
            }
            look = true;
            personalize_page::give_back(&key, before, value)
        } else {
            input_page::give_back(&key, before, value)
        };
        match result {
            Ok(()) => back.changed += 1,
            Err(error) => back.errors.push(format!("{}: {error}", title(&key, at))),
        }
    }
    if look {
        afla_system::look::refresh();
    }
    if let Some(wanted) = &kept.power_plan
        && plan.is_some_and(|plan| plan != *wanted)
        && power_page::is_there(wanted)
    {
        match afla_system::power::use_plan(wanted) {
            Ok(()) => back.changed += 1,
            Err(error) => {
                let name = crate::i18n::system_backup::IN_POWER[at];
                back.errors.push(format!("{name}: {error}"));
            }
        }
    }
    back
}

fn title(key: &str, at: usize) -> String {
    if let Some(rest) = key.strip_prefix("look/") {
        personalize_page::change_title(rest, at)
    } else if let Some(rest) = key.strip_prefix("power/") {
        power_page::ChangeNames::default().of(rest, at).0
    } else {
        match key.strip_prefix("input/") {
            Some(rest) => input_page::change_title("input/", rest, at).1,
            None => key.to_string(),
        }
    }
}

/// For the installer, which ends right after: all of it, now.
pub fn give_back_now(bundle: &BackupBundle, cx: &mut App) -> Back {
    // The installer has no use for these two until now.
    crate::profile::init(cx);
    crate::schedule::init(cx, false, false);
    let errors = give_back_app(&bundle.kept, cx);
    let at = crate::i18n::at(cx);
    let mut back = on_its_own(|| give_back_windows(&bundle.kept, at)).unwrap_or_default();
    back.errors.splice(0..0, errors);
    back
}

#[cfg(test)]
mod tests {
    use super::{FILES, PICTURE_BYTES, files, windows};

    use base64::Engine as _;

    #[test]
    fn only_the_apps_own_files_go_in_and_pictures_as_text() {
        let dir = std::env::temp_dir().join(format!("afla-full-backup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("macros.json"), "{}").unwrap();
        std::fs::write(dir.join("originali.json"), "{}").unwrap();
        std::fs::write(dir.join("battery-picture-1.rgba"), vec![7; PICTURE_BYTES]).unwrap();
        std::fs::write(dir.join("battery-picture-2.rgba"), [7; 3]).unwrap();
        let kept = files(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        let names: Vec<&str> = kept.keys().map(String::as_str).collect();
        assert_eq!(names, ["battery-picture-1.rgba", "macros.json"]);
        let picture = super::BASE64.decode(&kept["battery-picture-1.rgba"]);
        assert_eq!(picture.unwrap().len(), PICTURE_BYTES);
        for record in [
            "originali.json",
            "tweaks.json",
            "schedule.json",
            "piani.json",
        ] {
            assert!(!FILES.contains(&record));
        }
    }

    /// Only reads: `cargo test -p afla-app -- --ignored what_windows --nocapture`.
    #[test]
    #[ignore = "reads this PC"]
    fn what_windows_says_is_quick_to_read() {
        let start = std::time::Instant::now();
        let used = windows(false).0.under("power/").count();
        println!("the plan in use: {used} values in {:?}", start.elapsed());
        assert!(start.elapsed().as_millis() < 250, "it would hold a switch");
        let start = std::time::Instant::now();
        let (now, plan) = windows(true);
        let took = start.elapsed();
        for prefix in ["input/", "look/", "power/"] {
            println!("{prefix} {}", now.under(prefix).count());
        }
        println!("{plan:?} in {took:?}");

        assert!(!now.is_empty() && plan.is_some());
        assert!(now.changed_in(&windows(true).0).is_empty());
    }
}
