//! What an uninstalled program leaves behind (the user's request, 28/11/2026):
//! which folders and shortcuts look like its own. Pure rules, with tests; the
//! search on disk is in `afla_system::leftovers`.
//!
//! A folder counts when its name is the program's whole name ("7-Zip" for
//! 7-Zip), or starts with the program's first word, long and uncommon enough
//! ("notion-updater", "BraveSoftware"), as long as no other installed program
//! could own it too ("Notion Calendar" while uninstalling Notion). The
//! publisher's folder ("JetBrains") is only looked into, never proposed
//! whole: it may hold the publisher's other programs.

/// Words too common to tell a program by.
const COMMON: &[&str] = &[
    "microsoft",
    "windows",
    "google",
    "apple",
    "adobe",
    "intel",
    "nvidia",
    "mozilla",
    "common",
    "program",
    "programs",
    "package",
    "packages",
    "apps",
    "data",
    "cache",
    "temp",
    "system",
    "user",
    "users",
    "local",
    "roaming",
    "update",
    "updates",
    "updater",
    "setup",
    "installer",
    "install",
    "software",
    "corporation",
    "corp",
    "open",
    "free",
    "team",
    "project",
    "group",
    "tools",
    "games",
    "game",
    "studio",
    "desktop",
    "client",
    "launcher",
    "service",
    "services",
    "driver",
    "drivers",
    "runtime",
    "redistributable",
    "visual",
    "edition",
    "version",
    "files",
    "file",
    "help",
    "power",
    "smart",
    "easy",
    "super",
    "auto",
    "media",
    "video",
    "audio",
    "music",
    "photo",
    "image",
    "cloud",
    "online",
    "office",
    "player",
    "browser",
    "manager",
    "center",
    "control",
    "share",
    "sync",
    "backup",
    "mail",
    "chat",
    "code",
    "note",
    "notes",
    "start",
    "menu",
];

/// The words of a name, lowercase: split at anything not a letter or digit
/// and where a lowercase letter meets an uppercase one ("BraveSoftware" →
/// "brave", "software"). Numbers after the first word ("7.44.1") are
/// versions and are left out; a first one stays ("7-Zip").
pub fn words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            words.push(std::mem::take(&mut current));
            previous_lower = false;
            continue;
        }
        if c.is_uppercase() && previous_lower {
            words.push(std::mem::take(&mut current));
        }
        previous_lower = c.is_lowercase();
        current.extend(c.to_lowercase());
    }
    words.push(current);
    let mut kept: Vec<String> = Vec::new();
    for word in words.into_iter().filter(|word| !word.is_empty()) {
        if kept.is_empty() || !word.chars().all(|c| c.is_ascii_digit()) {
            kept.push(word);
        }
    }
    kept
}

/// Letters and digits only, lowercase.
pub fn squeeze(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// How a program's folders are recognized.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    /// The whole name without version: "notion", "7zip".
    pub full: String,
    /// The name's first word, when it alone tells the program (four letters
    /// or more, not a common word): "notion", "brave", "intellij".
    pub first: Option<String>,
    /// The same for the publisher: "jetbrains".
    pub publisher: Option<String>,
    /// The words of the name and of the publisher (three letters or more):
    /// what may follow the first word in one of its folders ("IntelliJIdea").
    pub own_words: Vec<String>,
}

/// Words that follow a program's name in its companions' folders:
/// "notion-updater", "BraveSoftware", "Brave-Browser", "Spotify-x64".
const COMPANION: &[&str] = &[
    "updater",
    "update",
    "updates",
    "data",
    "userdata",
    "cache",
    "caches",
    "software",
    "browser",
    "launcher",
    "installer",
    "setup",
    "crashpad",
    "crashreports",
    "crash",
    "helper",
    "service",
    "services",
    "desktop",
    "app",
    "apps",
    "client",
    "user",
    "logs",
    "log",
    "temp",
    "tmp",
    "x64",
    "x86",
    "bin",
    "beta",
    "dev",
    "nightly",
    "canary",
    "stable",
    "inc",
    "llc",
    "ltd",
    "gmbh",
    "labs",
    "settings",
    "config",
    "profiles",
    "profile",
    "local",
    "roaming",
    "storage",
];

/// Whether `rest` (letters only, lowercase) is made of `allowed` words, one
/// after the other: "updater", "idea", "softwareupdate".
fn made_of(rest: &str, allowed: &[&str]) -> bool {
    if rest.is_empty() {
        return true;
    }
    // Versions ("2024", "64") count as nothing.
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && made_of(&rest[digits..], allowed) {
        return true;
    }
    allowed.iter().any(|word| {
        !word.is_empty()
            && rest
                .strip_prefix(word)
                .is_some_and(|after| made_of(after, allowed))
    })
}

/// The first word of `name` as written ("IntelliJ IDEA" → "intellij"),
/// when it tells a program.
fn telling(name: &str) -> Option<String> {
    let word = squeeze(
        name.split(|c: char| !c.is_alphanumeric())
            .find(|w| !w.is_empty())?,
    );
    (word.chars().count() >= 4
        && !word.chars().all(|c| c.is_ascii_digit())
        && !COMMON.contains(&word.as_str()))
    .then_some(word)
}

/// Words of a name that tell the build, not the program.
const BUILD: &[&str] = &["x64", "x86", "arm64", "amd64", "win64", "win32", "bit"];

/// The keys of a program from its name and, when known, its publisher.
/// What is in brackets ("(x64)", "(Preview)") is left out.
pub fn keys(name: &str, publisher: Option<&str>) -> Keys {
    let name = name.split(['(', '[']).next().unwrap_or(name);
    Keys {
        full: words(name)
            .into_iter()
            .filter(|word| !BUILD.contains(&word.as_str()))
            .collect(),
        first: telling(name),
        publisher: publisher.and_then(telling),
        own_words: words(name)
            .into_iter()
            .chain(publisher.map(words).unwrap_or_default())
            .filter(|word| word.chars().count() >= 3)
            .collect(),
    }
}

/// Whether `folder` starts with `word` and the word ends there: at the end,
/// at a separator, at an uppercase letter or where letters meet digits
/// ("notion-updater", "BraveSoftware", "IntelliJIdea2024.1" for "intellij";
/// not "Notionary").
fn starts_with_word(folder: &str, word: &str) -> bool {
    let mut chars = folder.chars();
    let mut last = None;
    for want in word.chars() {
        // Separators before the word's letters are skipped.
        let c = loop {
            match chars.next() {
                Some(c) if c.is_alphanumeric() => break Some(c),
                Some(_) if last.is_none() => continue,
                _ => break None,
            }
        };
        match c {
            Some(c) if c.to_lowercase().eq(std::iter::once(want)) => last = Some(c),
            _ => return false,
        }
    }
    let (Some(last), next) = (last, chars.next()) else {
        return false;
    };
    match next {
        None => true,
        Some(next) if !next.is_alphanumeric() => true,
        Some(next) => next.is_uppercase() || (next.is_ascii_digit() != last.is_ascii_digit()),
    }
}

/// Whether `folder` names the program, by its whole name or its first word.
fn names(folder: &str, keys: &Keys) -> bool {
    if keys.full.len() >= 3 && squeeze(folder) == keys.full {
        return true;
    }
    let Some(first) = keys.first.as_ref() else {
        return false;
    };
    if !starts_with_word(folder, first) {
        return false;
    }
    // After the first word: a version, the program's or publisher's own
    // words, or a companion's ("updater"); anything else is another
    // program ("SpotifyWallpaperEngine", "Notion Calendar").
    let rest: String = squeeze(folder)
        .chars()
        .skip(first.chars().count())
        .collect();
    let allowed: Vec<&str> = keys
        .own_words
        .iter()
        .map(String::as_str)
        .chain(COMPANION.iter().copied())
        .collect();
    made_of(&rest, &allowed)
}

/// Whether a folder (or shortcut, without ".lnk") named `folder` is a
/// leftover of the program with `keys`, given the `others` still installed.
pub fn is_leftover(folder: &str, keys: &Keys, others: &[Keys]) -> bool {
    if keys.full.len() >= 3 && squeeze(folder) == keys.full {
        return true;
    }
    names(folder, keys)
        && !others
            .iter()
            .any(|other| other.full != keys.full && names(folder, other))
}

/// Whether `folder` is the publisher's, to look inside for the program's.
pub fn is_publisher(folder: &str, keys: &Keys) -> bool {
    keys.publisher
        .as_ref()
        .is_some_and(|publisher| starts_with_word(folder, publisher))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_split_names_and_drop_versions() {
        assert_eq!(words("BraveSoftware"), ["brave", "software"]);
        assert_eq!(words("notion-updater"), ["notion", "updater"]);
        assert_eq!(words("Notion 7.44.1"), ["notion"]);
        assert_eq!(words("7-Zip"), ["7", "zip"]);
        assert_eq!(words("OBS Studio"), ["obs", "studio"]);
    }

    #[test]
    fn the_program_s_folders_are_recognized() {
        let notion = keys("Notion", Some("Notion Labs, Inc"));
        for folder in ["Notion", "notion-updater", "NotionUpdater"] {
            assert!(is_leftover(folder, &notion, &[]), "{folder}");
        }
        assert!(!is_leftover("Notionary", &notion, &[]));
        let brave = keys("Brave", Some("Brave Software Inc"));
        assert!(is_leftover("BraveSoftware", &brave, &[]));
        assert!(is_leftover("Brave-Browser", &brave, &[]));
        let zip = keys("7-Zip 24.08 (x64)", Some("Igor Pavlov"));
        assert!(is_leftover("7-Zip", &zip, &[]));
        assert!(
            !is_leftover("Igor Pavlov", &zip, &[]),
            "a publisher's folder is never proposed whole"
        );
        assert!(is_publisher("Igor Pavlov", &zip));
        let idea = keys("IntelliJ IDEA Community Edition", Some("JetBrains s.r.o."));
        assert!(!is_leftover("JetBrains", &idea, &[]));
        assert!(is_publisher("JetBrains", &idea));
        assert!(is_leftover("IntelliJIdea2024.1", &idea, &[]));
    }

    #[test]
    fn other_programs_folders_are_left_alone() {
        // A short or common first word is not enough.
        let git = keys("Git", Some("The Git Development Community"));
        assert!(is_leftover("Git", &git, &[]));
        assert!(!is_leftover("GitHub Desktop", &git, &[]));
        let edge = keys("Microsoft Edge", Some("Microsoft Corporation"));
        assert!(!is_leftover("Microsoft", &edge, &[]));
        assert!(is_leftover("MicrosoftEdge", &edge, &[]));
        assert!(!is_publisher("Microsoft", &edge));
        let obs = keys("OBS Studio", Some("OBS Project"));
        assert!(!is_leftover("Studio One", &obs, &[]));
        assert!(is_leftover("obs-studio", &obs, &[]));
        let toys = keys("PowerToys (Preview)", Some("Microsoft Corporation"));
        assert!(!is_leftover("PowerShell", &toys, &[]));
        // A folder another installed program could own stays.
        let notion = keys("Notion", Some("Notion Labs, Inc"));
        // Another program's name after the first word: not this one's,
        // even when that program isn't installed.
        let spotify = keys("Spotify", Some("Spotify AB"));
        assert!(is_leftover("Spotify", &spotify, &[]));
        assert!(!is_leftover("SpotifyWallpaperEngine", &spotify, &[]));
        assert!(is_leftover("Spotify-x64-Updater", &spotify, &[]));
        assert!(!is_leftover("Notion Calendar", &notion, &[]));
        let calendar = keys("Notion Calendar", Some("Notion Labs, Inc"));
        let others = [calendar];
        assert!(is_leftover("Notion", &notion, &others));
        assert!(!is_leftover("Notion Calendar", &notion, &others));
        assert!(!is_leftover("notion-calendar-updater", &notion, &others));
    }
}
