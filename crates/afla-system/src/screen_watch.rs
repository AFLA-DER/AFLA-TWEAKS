//! While the app or its icon by the clock runs: gives a screen the resolution
//! chosen for the game that is open, and puts it back after it. Windows is
//! never told to save it, so a restart brings back the usual one too.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use afla_core::screen_rules::{Rule, Rules};
use windows::core::w;

use crate::display;
use crate::mouse_watch::{Programs, wait_for_turn};

pub const RULES: &str = "screen-rules.json";
/// What was given and not put back yet: another process of the app may have to.
const APPLIED: &str = "screen-before.json";
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// Starts to watch, on a thread that lasts as long as the program. The window
/// and the icon by the clock both call it: only one of them works at a time.
pub fn start(folder: PathBuf) {
    let _ = std::thread::Builder::new()
        .name("screen watch".into())
        .spawn(move || {
            wait_for_turn(w!(r"Local\AFLA TWEAKS screen"));
            let text = std::fs::read_to_string(folder.join(APPLIED)).unwrap_or_default();
            let mut watch = Watch {
                applied: Rules::from_json(&text).list,
                folder,
                ..Watch::default()
            };
            loop {
                watch.look();
                std::thread::sleep(LOOK_EVERY);
            }
        });
}

#[derive(Default)]
struct Watch {
    folder: PathBuf,
    rules: Rules,
    /// When the rules' file was last written.
    read_at: Option<SystemTime>,
    applied: Vec<Rule>,
    /// Refused by Windows: not asked again until the program closes.
    refused: Vec<Rule>,
    programs: Programs,
}

impl Watch {
    fn look(&mut self) {
        self.reload();
        if self.applied.is_empty() && self.rules.is_idle() {
            return;
        }
        self.programs.look();
        let wanted = self.rules.wanted(&self.programs.files());
        self.refused.retain(|rule| wanted.contains(rule));
        let (stay, over): (Vec<_>, Vec<_>) =
            (self.applied.drain(..)).partition(|rule| wanted.contains(rule));
        let changed = !over.is_empty();
        self.applied = stay;
        for rule in over {
            put_back(&rule);
        }
        if changed {
            self.keep();
        }
        for rule in wanted {
            if self.applied.contains(&rule) || self.refused.contains(&rule) {
                continue;
            }
            // Written before the screen changes: it can always go back.
            self.applied.push(rule.clone());
            self.keep();
            if !give(&rule) {
                self.applied.pop();
                self.keep();
                self.refused.push(rule);
            }
        }
    }

    fn reload(&mut self) {
        let path = self.folder.join(RULES);
        let written = std::fs::metadata(&path).and_then(|file| file.modified());
        let written = written.ok();
        if written != self.read_at {
            self.read_at = written;
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            self.rules = Rules::from_json(&text);
            self.refused.clear();
        }
    }

    fn keep(&self) {
        let path = self.folder.join(APPLIED);
        let list = Rules {
            list: self.applied.clone(),
        };
        if self.applied.is_empty() {
            let _ = std::fs::remove_file(&path);
        } else if let Ok(text) = serde_json::to_string(&list) {
            let _ = crate::atomic_file::write(&path, text.as_bytes());
        }
    }
}

fn device(rule: &Rule) -> Option<String> {
    let names = display::layout::names();
    let found = names.into_iter().find(|(id, _)| *id == rule.screen);
    found.map(|(_, device)| device)
}

fn give(rule: &Rule) -> bool {
    device(rule).is_some_and(|device| display::lend(&device, rule.width, rule.height).is_ok())
}

/// Not when somebody has chosen another resolution meanwhile.
fn put_back(rule: &Rule) {
    if let Some(device) = device(rule)
        && display::size(&device) == Some((rule.width, rule.height))
    {
        let _ = display::put_back(&device);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AFLA_TEST_SCREEN: a piece of the screen's path; its resolution changes
    /// while this very program counts as the game.
    #[test]
    #[ignore = "changes a real screen"]
    fn a_game_has_its_resolution_and_then_all_goes_back() {
        let piece = std::env::var("AFLA_TEST_SCREEN").unwrap();
        let names = display::layout::names();
        let (screen, device) = names.iter().find(|(id, _)| id.contains(&piece)).unwrap();
        let before = display::size(device).unwrap();
        let folder = std::env::temp_dir().join(format!("afla-screen-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let rule = Rule {
            file: std::env::current_exe().unwrap(),
            screen: screen.clone(),
            width: 1024,
            height: 768,
            ..Rule::default()
        };
        let write = |list: Vec<Rule>| {
            std::fs::write(
                folder.join(RULES),
                serde_json::to_string(&Rules { list }).unwrap(),
            )
            .unwrap();
        };
        write(vec![rule]);
        let mut watch = Watch {
            folder: folder.clone(),
            ..Watch::default()
        };
        watch.look();
        std::thread::sleep(Duration::from_secs(4));
        let during = display::size(device);
        let stretched = display::layout::stretched(device);
        println!("{before:?} -> {during:?}, stretched {stretched:?}");
        assert!(folder.join(APPLIED).exists());
        write(Vec::new());
        watch.look();
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(display::size(device), Some(before));
        assert_eq!(during, Some((1024, 768)));
        assert!(!folder.join(APPLIED).exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
