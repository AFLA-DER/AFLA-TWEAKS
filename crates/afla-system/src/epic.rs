//! The games installed with the Epic Games launcher. Read-only: the account's
//! files (its `auth` folder) are never opened.

use std::path::{Path, PathBuf};

use afla_core::epic::{Game, installations, manifest, title};

use crate::installed::InstalledApp;

/// How the ids of these games start in the list of the installed programs.
pub const ID: &str = r"EPIC\";
/// Opens the launcher.
pub const OPEN: &str = "com.epicgames.launcher://";

/// Each game as an installed program, with its version.
pub fn games() -> Vec<(InstalledApp, String)> {
    let folder = |name| std::env::var_os(name).map(PathBuf::from);
    let new = folder("LOCALAPPDATA").map(|dir| dir.join("com.epicgames.eglv2"));
    let old = folder("ProgramData").map(|dir| dir.join(r"Epic\EpicGamesLauncher\Data\Manifests"));
    games_in(new.as_deref(), old.as_deref())
}

fn games_in(new: Option<&Path>, old: Option<&Path>) -> Vec<(InstalledApp, String)> {
    let mut games = Vec::new();
    if let Some(new) = new
        && let Ok(lines) = std::fs::read_to_string(new.join("installations.jsonl"))
    {
        games = installations(&lines);
        if !games.is_empty()
            && let Ok(file) = std::fs::read_to_string(new.join(r"cache\prod\catalog-cache.json"))
            && let Ok(catalog) = serde_json::from_str(&file)
        {
            for game in &mut games {
                game.name = title(&catalog, &game.id).unwrap_or_default();
            }
        }
    }
    let files = old.and_then(|old| std::fs::read_dir(old).ok());
    games.extend(
        files
            .into_iter()
            .flatten()
            .flatten()
            .map(|file| file.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "item"))
            .filter_map(|path| manifest(&std::fs::read_to_string(path).ok()?)),
    );
    let mut found: Vec<(InstalledApp, String)> = Vec::new();
    for game in games {
        // The launcher can still name a game whose files are gone, and both
        // launchers can name the same one.
        let there = game.folder.is_absolute() && game.folder.is_dir();
        if there && !found.iter().any(|(app, _)| same(app, &game)) {
            found.push((
                InstalledApp {
                    arp_id: format!("{ID}{}", game.id),
                    name: name(&game),
                    icon: game.exe.map(|exe| (game.folder.join(exe), 0)),
                    location: Some(game.folder),
                    ..InstalledApp::default()
                },
                game.version,
            ));
        }
    }
    found
}

fn same(app: &InstalledApp, game: &Game) -> bool {
    app.arp_id[ID.len()..] == game.id || app.location.as_ref() == Some(&game.folder)
}

/// Its name, else its program's ("PlateUp.exe"), else its folder's.
fn name(game: &Game) -> String {
    if !game.name.is_empty() {
        return game.name.clone();
    }
    let program = game.exe.as_ref().and_then(|exe| exe.file_stem());
    program
        .or(game.folder.file_name())
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_launchers_games_are_found_once() {
        let root = std::env::temp_dir().join(format!("afla-epic-{}", std::process::id()));
        let (new, old) = (root.join("new"), root.join("old"));
        std::fs::create_dir_all(new.join(r"cache\prod")).unwrap();
        std::fs::create_dir_all(&old).unwrap();
        for game in ["One", "Two", "Three"] {
            std::fs::create_dir_all(root.join(game)).unwrap();
        }
        let dir = |name: &str| serde_json::Value::from(root.join(name).to_str().unwrap());
        let line = |id: &str, folder: &str| {
            format!(
                r#"{{"installationId":"{id}","dir":{},"itemId":"{id}","version":"1","launchExecutable":"Bin/{folder}Game.exe"}}"#,
                dir(folder)
            )
        };
        let lines = [line("1", "One"), line("2", "Two"), line("9", "Gone")].join("\n");
        std::fs::write(new.join("installations.jsonl"), lines).unwrap();
        std::fs::write(
            new.join(r"cache\prod\catalog-cache.json"),
            r#"{"items":{"1":{"item":{"title":"Game One"}}}}"#,
        )
        .unwrap();
        for (id, folder) in [("2", "Two"), ("3", "Three")] {
            let text = format!(
                r#"{{"CatalogItemId":"{id}","DisplayName":"Old {folder}","InstallLocation":{}}}"#,
                dir(folder)
            );
            std::fs::write(old.join(format!("{id}.item")), text).unwrap();
        }
        let found = games_in(Some(&new), Some(&old));
        let _ = std::fs::remove_dir_all(&root);
        let names: Vec<(&str, &str)> = found
            .iter()
            .map(|(app, _)| (app.arp_id.as_str(), app.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                (r"EPIC\1", "Game One"),
                (r"EPIC\2", "TwoGame"),
                (r"EPIC\3", "Old Three")
            ]
        );
        assert!(games_in(None, None).is_empty());
    }
}
