//! The resolution a screen takes while a game or a program is open.
//! `afla_system::screen_watch` looks at the programs and changes the screen.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::mouse_profiles::is_program;

pub const MOST_RULES: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub name: String,
    /// The program, or the folder of a game.
    pub file: PathBuf,
    pub folder: bool,
    pub off: bool,
    /// Windows' own path of the monitor.
    pub screen: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub list: Vec<Rule>,
}

impl Rules {
    pub fn from_json(text: &str) -> Self {
        let mut read: Self = serde_json::from_str(text).unwrap_or_default();
        read.list
            .retain(|rule| !rule.file.as_os_str().is_empty() && rule.width > 0 && rule.height > 0);
        read.list.truncate(MOST_RULES);
        read
    }

    pub fn is_idle(&self) -> bool {
        self.list.iter().all(|rule| rule.off)
    }

    /// What the open programs ask for: one rule for each screen, the first of
    /// the list.
    pub fn wanted(&self, running: &[PathBuf]) -> Vec<Rule> {
        let mut found: Vec<Rule> = Vec::new();
        for rule in self.list.iter().filter(|rule| !rule.off) {
            let open = (running.iter()).any(|one| is_program(one, &rule.file, rule.folder));
            if open && !found.iter().any(|one| one.screen == rule.screen) {
                found.push(rule.clone());
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(file: &str, screen: &str, width: u32) -> Rule {
        Rule {
            file: file.into(),
            screen: screen.into(),
            width,
            height: 1080,
            ..Rule::default()
        }
    }

    #[test]
    fn each_screen_follows_one_open_program() {
        let mut rules = Rules {
            list: vec![
                rule("a.exe", "1", 1440),
                rule("b.exe", "1", 1350),
                rule("b.exe", "2", 1080),
            ],
        };
        let widths = |rules: &Rules, open: &[&str]| -> Vec<u32> {
            let open: Vec<PathBuf> = open.iter().map(PathBuf::from).collect();
            rules.wanted(&open).iter().map(|rule| rule.width).collect()
        };
        assert!(widths(&rules, &["c.exe"]).is_empty());
        assert_eq!(widths(&rules, &["b.exe"]), [1350, 1080]);
        assert_eq!(widths(&rules, &["b.exe", "A.exe"]), [1440, 1080]);
        rules.list[0].off = true;
        assert_eq!(widths(&rules, &["b.exe", "A.exe"]), [1350, 1080]);
        assert!(!rules.is_idle());
    }

    #[test]
    fn a_broken_file_gives_no_rules() {
        assert!(Rules::from_json("{").list.is_empty());
        assert!(
            Rules::from_json(r#"{"list":[{"file":"a.exe"}]}"#)
                .list
                .is_empty()
        );
    }
}
