//! The games installed with the Epic Games launcher, from the files it keeps.
//! Windows has no entry for them. Pure logic: files are read elsewhere.

use std::path::PathBuf;

use serde_json::Value;

/// A game of Epic's, whole on the disk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    /// Epic's id of it in the catalog.
    pub id: String,
    /// As the launcher calls it; empty when its files don't say.
    pub name: String,
    pub folder: PathBuf,
    /// The program that starts it, inside its folder.
    pub exe: Option<PathBuf>,
    pub version: String,
}

fn text(value: &Value, key: &str) -> Option<String> {
    let text = value.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The launcher's `installations.jsonl`: a line for every change, so the last
/// one of each installation counts. Only those that were whole at least once:
/// a first download has just a "pendingVersion".
pub fn installations(lines: &str) -> Vec<Game> {
    let mut last: Vec<(String, Option<Game>)> = Vec::new();
    for line in lines.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(installation) = text(&value, "installationId") else {
            continue;
        };
        last.retain(|(id, _)| *id != installation);
        let deleted = value.get("deleted").and_then(Value::as_bool) == Some(true);
        let game = (!deleted).then(|| {
            Some(Game {
                id: text(&value, "itemId")?,
                name: String::new(),
                folder: text(&value, "dir")?.into(),
                exe: text(&value, "launchExecutable").map(PathBuf::from),
                version: text(&value, "version")?,
            })
        });
        last.push((installation, game.flatten()));
    }
    last.into_iter().filter_map(|(_, game)| game).collect()
}

/// The name of the item `id` in the launcher's `catalog-cache.json`.
pub fn title(catalog: &Value, id: &str) -> Option<String> {
    text(catalog.get("items")?.get(id)?.get("item")?, "title")
}

/// One of the older launcher's `.item` files; `None` for a game not whole and
/// for the additions of another one.
pub fn manifest(file: &str) -> Option<Game> {
    let value: Value = serde_json::from_str(file.trim_start_matches('\u{feff}')).ok()?;
    if value.get("bIsIncompleteInstall").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let main = text(&value, "MainGameAppName");
    if main.is_some() && main != text(&value, "AppName") {
        return None;
    }
    Some(Game {
        id: text(&value, "CatalogItemId")?,
        name: text(&value, "DisplayName").unwrap_or_default(),
        folder: text(&value, "InstallLocation")?.into(),
        exe: text(&value, "LaunchExecutable").map(PathBuf::from),
        version: text(&value, "AppVersionString").unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = r#"{"version":1,"writtenAt":"2026-12-24T17:17:28Z","entries":4}"#;

    fn line(installation: &str, rest: &str) -> String {
        format!(
            r#"{{"installationId":"{installation}","dir":"C:\\Epic Games\\PlateUpmPLXq","itemId":"aa21",{rest}"launchExecutable":"PlateUp.exe"}}"#
        )
    }

    #[test]
    fn the_last_line_of_an_installation_counts() {
        let first = line("A", r#""complete":false,"pendingVersion":"1.6.1","#);
        let whole = line("A", r#""complete":true,"version":"1.6.1","#);
        let update = line(
            "A",
            r#""complete":false,"version":"1.6.1","pendingVersion":"1.7","#,
        );
        let gone = r#"{"installationId":"A","deleted":true}"#;
        let read = |lines: &[&str]| installations(&lines.join("\n"));

        assert!(read(&[HEADER, &first]).is_empty());
        let game = &read(&[HEADER, &first, &whole])[0];
        assert_eq!((game.id.as_str(), game.version.as_str()), ("aa21", "1.6.1"));
        assert_eq!(game.folder, PathBuf::from(r"C:\Epic Games\PlateUpmPLXq"));
        assert_eq!(game.exe, Some("PlateUp.exe".into()));
        // An update under way: the game is still there.
        assert_eq!(read(&[HEADER, &whole, &update]).len(), 1);
        assert!(read(&[HEADER, &whole, gone]).is_empty());
        // A line cut in half doesn't hide the others.
        assert_eq!(read(&[HEADER, "{\"installa", &whole]).len(), 1);
    }

    #[test]
    fn names_come_from_the_catalog() {
        let catalog: Value =
            serde_json::from_str(r#"{"items":{"aa21":{"item":{"title":"PlateUp!"}}}}"#).unwrap();
        assert_eq!(title(&catalog, "aa21").as_deref(), Some("PlateUp!"));
        assert_eq!(title(&catalog, "bb"), None);
    }

    #[test]
    fn the_older_launcher_has_a_file_each() {
        let file = |more: &str| {
            format!(
                r#"{{"CatalogItemId":"c1","AppName":"Game","DisplayName":"A Game","InstallLocation":"D:\\Games\\AGame","LaunchExecutable":"bin/game.exe","AppVersionString":"2.0",{more}"MainGameAppName":"Game"}}"#
            )
        };
        let game = manifest(&file("")).unwrap();
        assert_eq!(
            (game.name.as_str(), game.version.as_str()),
            ("A Game", "2.0")
        );
        assert_eq!(manifest(&file(r#""bIsIncompleteInstall":true,"#)), None);
        let addition = file("").replace(r#""AppName":"Game""#, r#""AppName":"Addition""#);
        assert_eq!(manifest(&addition), None);
        assert_eq!(manifest("not json"), None);
    }
}
