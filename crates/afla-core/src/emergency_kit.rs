//! Emergency kit (PRD §6.6, TRD §7.2): the original values of every system
//! change, and a `ripristina.cmd` that puts them back from the Command Prompt
//! of the Windows Recovery Environment, even when Windows does not start.
//!
//! This module only builds the texts; `afla_system::recovery` writes them to
//! `C:\AFLA TWEAKS Ripristino\` with a folder only administrators can change.

use serde::{Deserialize, Serialize};

/// Where a value lives, seen from a Windows that is not running.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "root", rename_all = "snake_case")]
pub enum KitRoot {
    /// `HKLM\SOFTWARE\…`, the `SOFTWARE` hive file.
    Software,
    /// `HKLM\SYSTEM\…`, the `SYSTEM` hive file. A path that starts with
    /// `CurrentControlSet\` goes to the control set Windows boots with.
    System,
    /// One account's `HKCU`, its `NTUSER.DAT`, found from the SID.
    User { sid: String },
}

/// The original data, put back with `reg add`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum KitData {
    Dword(u32),
    Str(String),
}

/// What the script does to go back to the original.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum KitAction {
    /// The value existed: write it back.
    Set { original: KitData },
    /// The value did not exist: delete it.
    DeleteValue,
    /// The key did not exist: delete it with everything below.
    DeleteKey,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitEntry {
    /// Catalog id of the tweak that changed the value.
    pub tweak: String,
    #[serde(flatten)]
    pub root: KitRoot,
    /// Key path below the root, without a leading backslash.
    pub path: String,
    /// Value name; empty means the key's default value (unused for `DeleteKey`).
    pub name: String,
    #[serde(flatten)]
    pub action: KitAction,
    pub changed_unix: u64,
}

impl KitEntry {
    /// Two entries for the same value (or the same key) undo the same thing.
    fn same_target(&self, other: &KitEntry) -> bool {
        let is_key = |entry: &KitEntry| matches!(entry.action, KitAction::DeleteKey);
        self.root == other.root
            && self.path.eq_ignore_ascii_case(&other.path)
            && is_key(self) == is_key(other)
            && (is_key(self) || self.name.eq_ignore_ascii_case(&other.name))
    }
}

/// Everything the kit must put back, in the order the changes were made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmergencyKit {
    pub entries: Vec<KitEntry>,
}

/// A text the script cannot carry safely.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsafeText(pub String);

impl std::fmt::Display for UnsafeText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "text not allowed in the emergency kit: {:?}", self.0)
    }
}

/// Printable ASCII without the characters that `cmd` reads as commands,
/// variables or quotes. The catalog never needs them, so they are refused
/// rather than escaped.
fn check(text: &str) -> Result<(), UnsafeText> {
    let bad = |c: char| !(' '..='~').contains(&c) || "%^&\"<>|!".contains(c);
    if text.chars().any(bad) {
        Err(UnsafeText(text.to_string()))
    } else {
        Ok(())
    }
}

fn check_sid(sid: &str) -> Result<(), UnsafeText> {
    let ok = sid.starts_with("S-1-")
        && sid.len() <= 184
        && sid
            .chars()
            .all(|c| c.is_ascii_digit() || c == '-' || c == 'S');
    if ok {
        Ok(())
    } else {
        Err(UnsafeText(sid.to_string()))
    }
}

/// Mount points of the offline hives while the script runs.
const SOFT: &str = r"HKLM\AFLA_SOFT";
const SYS: &str = r"HKLM\AFLA_SYS";
const USER: &str = r"HKLM\AFLA_USER";
const CONTROL_SET: &str = r"CurrentControlSet\";

impl EmergencyKit {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Adds the originals saved before a change. A value already in the kit
    /// keeps its first (true original) entry.
    pub fn record(&mut self, entries: Vec<KitEntry>) -> Result<(), UnsafeText> {
        for entry in &entries {
            Self::validate(entry)?;
        }
        for entry in entries {
            if !self.entries.iter().any(|old| old.same_target(&entry)) {
                self.entries.push(entry);
            }
        }
        Ok(())
    }

    /// The tweak was undone: its values no longer need the kit.
    pub fn forget(&mut self, tweak: &str) {
        self.entries.retain(|entry| entry.tweak != tweak);
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn validate(entry: &KitEntry) -> Result<(), UnsafeText> {
        check(&entry.path)?;
        check(&entry.name)?;
        if entry.path.is_empty() || entry.path.starts_with('\\') {
            return Err(UnsafeText(entry.path.clone()));
        }
        if let KitRoot::User { sid } = &entry.root {
            check_sid(sid)?;
        }
        if let KitAction::Set {
            original: KitData::Str(text),
        } = &entry.action
        {
            check(text)?;
        }
        Ok(())
    }

    /// Distinct accounts, in the order they appear: `AFLA_USER1`, `AFLA_USER2`…
    fn users(&self) -> Vec<&str> {
        let mut users: Vec<&str> = Vec::new();
        for entry in &self.entries {
            if let KitRoot::User { sid } = &entry.root
                && !users.contains(&sid.as_str())
            {
                users.push(sid);
            }
        }
        users
    }

    fn key_of(&self, entry: &KitEntry) -> String {
        match &entry.root {
            KitRoot::Software => format!(r"{SOFT}\{}", entry.path),
            KitRoot::System => match entry.path.get(..CONTROL_SET.len()) {
                Some(head) if head.eq_ignore_ascii_case(CONTROL_SET) => {
                    format!(r"{SYS}\%CSN%\{}", &entry.path[CONTROL_SET.len()..])
                }
                _ => format!(r"{SYS}\{}", entry.path),
            },
            KitRoot::User { sid } => {
                let index = self.users().iter().position(|s| s == sid).unwrap_or(0) + 1;
                format!(r"{USER}{index}\{}", entry.path)
            }
        }
    }

    fn command(&self, entry: &KitEntry) -> String {
        let key = self.key_of(entry);
        let value = if entry.name.is_empty() {
            "/ve".to_string()
        } else {
            format!("/v \"{}\"", entry.name)
        };
        match &entry.action {
            KitAction::Set {
                original: KitData::Dword(data),
            } => format!("call :set reg add \"{key}\" {value} /t REG_DWORD /d {data} /f"),
            KitAction::Set {
                original: KitData::Str(data),
            } => format!("call :set reg add \"{key}\" {value} /t REG_SZ /d \"{data}\" /f"),
            KitAction::DeleteValue => format!("call :del \"{key}\" {value}"),
            KitAction::DeleteKey => format!("call :del \"{key}\""),
        }
    }

    /// `ripristina.cmd`: ASCII only (cmd reads it in the OEM code page),
    /// CRLF line ends, every entry undone newest first.
    pub fn script(&self) -> Result<String, UnsafeText> {
        for entry in &self.entries {
            Self::validate(entry)?;
        }
        let needs_system = self.entries.iter().any(|e| e.root == KitRoot::System);
        let users = self.users();
        let mut s = String::new();
        let mut line = |text: &str| {
            s.push_str(text);
            s.push_str("\r\n");
        };
        line("@echo off");
        line("rem AFLA TWEAKS - emergency kit. Generated by the app: do not edit.");
        line("rem Run it from the Command Prompt of the Windows Recovery Environment.");
        line("setlocal EnableExtensions DisableDelayedExpansion");
        line("set \"LOG=%~dp0ripristina.log\"");
        line("set \"FAILED=0\"");
        line("set \"LOADED=\"");
        line(">>\"%LOG%\" echo.");
        line(">>\"%LOG%\" echo ==== AFLA TWEAKS ripristino %DATE% %TIME%");
        // 1. The Windows drive: the one the kit is on, else C: to Z: without X:
        //    (X: is the Recovery Environment's own Windows).
        line("set \"WIN=\"");
        line("if exist \"%~d0\\Windows\\System32\\config\\SOFTWARE\" set \"WIN=%~d0\"");
        line(
            "if not defined WIN for %%D in (C D E F G H I J K L M N O P Q R S T U V W Y Z) do if not defined WIN if exist \"%%D:\\Windows\\System32\\config\\SOFTWARE\" set \"WIN=%%D:\"",
        );
        line("if not defined WIN (");
        line("  call :say \"Windows non trovato. / Windows not found.\"");
        line("  goto :fail");
        line(")");
        line("call :say \"Windows: %WIN%\"");
        // 2. The hives of a Windows that is not running. If it is running,
        //    loading fails and nothing is changed.
        line("call :load AFLA_SOFT \"%WIN%\\Windows\\System32\\config\\SOFTWARE\" || goto :busy");
        if needs_system {
            line("call :load AFLA_SYS \"%WIN%\\Windows\\System32\\config\\SYSTEM\" || goto :busy");
            // 3. The control set Windows boots with.
            line("set \"CS=\"");
            line(
                "for /f \"tokens=1,3\" %%A in ('reg query \"HKLM\\AFLA_SYS\\Select\" /v Current 2^>nul') do if /i \"%%A\"==\"Current\" set /a CS=%%B",
            );
            line("if not defined CS (");
            line("  call :say \"Set di controllo non trovato. / Control set not found.\"");
            line("  goto :fail");
            line(")");
            line("set \"CSN=00%CS%\"");
            line("set \"CSN=ControlSet%CSN:~-3%\"");
            line("call :say \"Set di controllo / Control set: %CSN%\"");
        }
        for (index, sid) in users.iter().enumerate() {
            let n = index + 1;
            line("set \"PROF=\"");
            line(&format!(
                "for /f \"tokens=1,2,*\" %%A in ('reg query \"HKLM\\AFLA_SOFT\\Microsoft\\Windows NT\\CurrentVersion\\ProfileList\\{sid}\" /v ProfileImagePath 2^>nul') do if /i \"%%A\"==\"ProfileImagePath\" set \"PROF=%%C\""
            ));
            line("if not defined PROF (");
            line(&format!(
                "  call :say \"Profilo non trovato / Profile not found: {sid}\""
            ));
            line("  goto :fail");
            line(")");
            // The profile path names the drive of a running Windows: use WIN.
            line("set \"PROF=%WIN%%PROF:~2%\"");
            line(&format!(
                "call :load AFLA_USER{n} \"%PROF%\\NTUSER.DAT\" || goto :busy"
            ));
        }
        // 4. The values, newest change first.
        for entry in self.entries.iter().rev() {
            line(&format!("rem {}", entry.tweak));
            line(&self.command(entry));
        }
        line("call :unload");
        line("if \"%FAILED%\"==\"0\" (");
        line(
            "  call :say \"Fatto: valori originali rimessi. Riavvia il PC. / Done: original values restored. Restart the PC.\"",
        );
        line(") else (");
        line(
            "  call :say \"Finito con errori: leggi ripristina.log. / Finished with errors: read ripristina.log.\"",
        );
        line(")");
        line("goto :end");
        line("");
        line(":busy");
        line(
            "call :say \"Impossibile aprire il registro di Windows: Windows e' avviato o il disco e' bloccato. Nulla e' stato cambiato.\"",
        );
        line(
            "call :say \"Cannot open the Windows registry: Windows is running or the disk is locked. Nothing was changed.\"",
        );
        line(":fail");
        line("call :unload");
        line("call :say \"Nulla e' stato cambiato. / Nothing was changed.\"");
        line(":end");
        line("endlocal");
        line("exit /b");
        line("");
        line(":say");
        line("echo %~1");
        line(">>\"%LOG%\" echo %~1");
        line("exit /b 0");
        line("");
        line(":load");
        line(">>\"%LOG%\" echo reg load HKLM\\%1 %2");
        line("reg load HKLM\\%1 %2 >>\"%LOG%\" 2>&1");
        line("if errorlevel 1 exit /b 1");
        line("set \"LOADED=%1 %LOADED%\"");
        line("exit /b 0");
        line("");
        line(":unload");
        line("for %%H in (%LOADED%) do (");
        line(
            "  reg unload HKLM\\%%H >>\"%LOG%\" 2>&1 || (ping -n 3 127.0.0.1 >nul & reg unload HKLM\\%%H >>\"%LOG%\" 2>&1)",
        );
        line(")");
        line("set \"LOADED=\"");
        line("exit /b 0");
        line("");
        line(":set");
        line(">>\"%LOG%\" echo %*");
        line("%* >>\"%LOG%\" 2>&1");
        line("if errorlevel 1 (");
        line("  set \"FAILED=1\"");
        line("  >>\"%LOG%\" echo ERRORE / ERROR");
        line(")");
        line("exit /b 0");
        line("");
        // A value or key already gone is what the kit wants: not an error.
        line(":del");
        line("reg query %* >nul 2>&1 || exit /b 0");
        line(">>\"%LOG%\" echo reg delete %* /f");
        line("reg delete %* /f >>\"%LOG%\" 2>&1");
        line("if errorlevel 1 (");
        line("  set \"FAILED=1\"");
        line("  >>\"%LOG%\" echo ERRORE / ERROR");
        line(")");
        line("exit /b 0");
        Ok(s)
    }
}

/// `LEGGIMI.txt`, Italian then English. Saved as UTF-8 with BOM, so Notepad
/// shows the accents also in the Recovery Environment.
pub fn readme() -> String {
    let text = "\
AFLA TWEAKS - KIT D'EMERGENZA
=============================

Questa cartella contiene i valori originali delle modifiche di sistema fatte
da AFLA TWEAKS (valori.json) e uno script che li rimette (ripristina.cmd).
Serve se Windows non si avvia più dopo una modifica.

1. Accendi il PC. Se Windows non parte per due volte di fila, alla terza si apre
   da solo \"Ripristino automatico\". Altrimenti: tieni premuto Maiusc e scegli
   Riavvia dal menu di accensione.
2. Scegli Risoluzione dei problemi > Opzioni avanzate > Prompt dei comandi.
   Se il disco è protetto da BitLocker, Windows chiede la chiave di ripristino:
   la trovi su https://aka.ms/myrecoverykey da un altro dispositivo.
3. Nel Prompt dei comandi la lettera del disco può non essere C:. Prova:
       dir \"C:\\AFLA TWEAKS Ripristino\"
   e, se non c'è, D:, E: e così via.
4. Lancia lo script con la lettera trovata, per esempio:
       \"D:\\AFLA TWEAKS Ripristino\\ripristina.cmd\"
5. Lo script dice cosa ha fatto e lo scrive in ripristina.log. Chiudi il Prompt
   dei comandi e scegli Continua per avviare Windows.

Se non basta: Opzioni avanzate > Ripristino configurazione di sistema, e scegli
il punto \"AFLA TWEAKS - prima di ...\" (o \"AFLA TWEAKS - before ...\"
se l'app è in inglese). Ultima strada: Reimposta il PC
mantenendo i file personali.

Non modificare questi file: li scrive l'app. Solo gli amministratori possono
cambiarli.


AFLA TWEAKS - EMERGENCY KIT
===========================

This folder holds the original values of the system changes made by
AFLA TWEAKS (valori.json) and a script that puts them back (ripristina.cmd).
Use it if Windows no longer starts after a change.

1. Turn the PC on. If Windows fails to start twice in a row, \"Automatic Repair\"
   opens on the third start. Otherwise hold Shift and choose Restart from the
   power menu.
2. Choose Troubleshoot > Advanced options > Command Prompt.
   If the disk is protected by BitLocker, Windows asks for the recovery key:
   find it at https://aka.ms/myrecoverykey from another device.
3. In the Command Prompt the disk letter may not be C:. Try:
       dir \"C:\\AFLA TWEAKS Ripristino\"
   and, if it is not there, D:, E: and so on.
4. Run the script with the letter you found, for example:
       \"D:\\AFLA TWEAKS Ripristino\\ripristina.cmd\"
5. The script says what it did and writes it to ripristina.log. Close the
   Command Prompt and choose Continue to start Windows.

If that is not enough: Advanced options > System Restore, and pick the point
\"AFLA TWEAKS - before ...\" (or \"AFLA TWEAKS - prima di ...\" if the app is in
Italian). Last resort: Reset this PC keeping your files.

Do not edit these files: the app writes them. Only administrators can change
them.
";
    format!("\u{FEFF}{}", text.replace('\n', "\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(root: KitRoot, path: &str, name: &str, action: KitAction) -> KitEntry {
        KitEntry {
            tweak: "test_tweak".into(),
            root,
            path: path.into(),
            name: name.into(),
            action,
            changed_unix: 1,
        }
    }

    fn set_dword(value: u32) -> KitAction {
        KitAction::Set {
            original: KitData::Dword(value),
        }
    }

    const SID: &str = "S-1-5-21-1-2-3-1001";

    fn sample() -> EmergencyKit {
        let mut kit = EmergencyKit::default();
        kit.record(vec![
            entry(
                KitRoot::Software,
                r"Policies\Microsoft\Windows\System",
                "EnableActivityFeed",
                KitAction::DeleteValue,
            ),
            entry(
                KitRoot::System,
                r"CurrentControlSet\Control\FileSystem",
                "LongPathsEnabled",
                set_dword(0),
            ),
            entry(
                KitRoot::User { sid: SID.into() },
                r"Software\Policies\Microsoft\Windows\Explorer",
                "",
                KitAction::Set {
                    original: KitData::Str(String::new()),
                },
            ),
            entry(
                KitRoot::User { sid: SID.into() },
                r"Software\Policies\Microsoft\Windows\Explorer",
                "",
                KitAction::DeleteKey,
            ),
        ])
        .unwrap();
        kit
    }

    #[test]
    fn script_is_ascii_with_crlf_and_quoted_paths() {
        let script = sample().script().unwrap();
        assert!(script.is_ascii());
        assert!(!script.replace("\r\n", "").contains('\n'));
        assert!(script.contains(
            r#"call :del "HKLM\AFLA_SOFT\Policies\Microsoft\Windows\System" /v "EnableActivityFeed""#
        ));
        assert!(script.contains(
            r#"call :set reg add "HKLM\AFLA_SYS\%CSN%\Control\FileSystem" /v "LongPathsEnabled" /t REG_DWORD /d 0 /f"#
        ));
        assert!(script.contains(
            r#"call :set reg add "HKLM\AFLA_USER1\Software\Policies\Microsoft\Windows\Explorer" /ve /t REG_SZ /d "" /f"#
        ));
        assert!(script.contains(
            r#"call :del "HKLM\AFLA_USER1\Software\Policies\Microsoft\Windows\Explorer""#
        ));
        assert!(script.contains(&format!(r"ProfileList\{SID}")));
        // The drive search skips X:, the Recovery Environment's own Windows.
        assert!(script.contains("(C D E F G H I J K L M N O P Q R S T U V W Y Z)"));
    }

    #[test]
    fn newest_change_is_undone_first() {
        let script = sample().script().unwrap();
        let key_delete = script
            .find(r#"call :del "HKLM\AFLA_USER1\Software\Policies\Microsoft\Windows\Explorer""#)
            .unwrap();
        let first = script.find("EnableActivityFeed").unwrap();
        assert!(key_delete < first);
    }

    #[test]
    fn loads_only_the_hives_it_needs() {
        let mut kit = EmergencyKit::default();
        kit.record(vec![entry(
            KitRoot::Software,
            r"Policies\Microsoft\Windows\Windows Search",
            "AllowSearchToUseLocation",
            KitAction::DeleteValue,
        )])
        .unwrap();
        let script = kit.script().unwrap();
        assert!(script.contains("call :load AFLA_SOFT"));
        assert!(!script.contains("call :load AFLA_SYS"));
        assert!(!script.contains("call :load AFLA_USER"));
        // A path in a key with a space stays inside its quotes.
        assert!(script.contains(r#""HKLM\AFLA_SOFT\Policies\Microsoft\Windows\Windows Search""#));
    }

    #[test]
    fn keeps_the_first_original_and_forgets_undone_tweaks() {
        let mut kit = sample();
        let before = kit.entries.len();
        kit.record(vec![entry(
            KitRoot::System,
            r"currentcontrolset\control\filesystem",
            "longpathsenabled",
            set_dword(1),
        )])
        .unwrap();
        assert_eq!(kit.entries.len(), before);
        assert_eq!(kit.entries[1].action, set_dword(0));
        kit.forget("test_tweak");
        assert!(kit.is_empty());
    }

    #[test]
    fn refuses_text_cmd_would_read_as_commands() {
        for bad in [
            "a%PATH%", "a^b", "a&b", "a\"b", "a<b", "a>b", "a|b", "a!b", "è", "a\nb",
        ] {
            let mut kit = EmergencyKit::default();
            let result = kit.record(vec![entry(
                KitRoot::Software,
                r"Policies\X",
                "N",
                KitAction::Set {
                    original: KitData::Str(bad.into()),
                },
            )]);
            assert!(result.is_err(), "{bad:?}");
            assert!(kit.is_empty());
        }
        let mut kit = EmergencyKit::default();
        assert!(
            kit.record(vec![entry(
                KitRoot::Software,
                r"\Lead",
                "",
                KitAction::DeleteKey
            )])
            .is_err()
        );
        assert!(
            kit.record(vec![entry(
                KitRoot::User {
                    sid: "S-1-5 & del".into()
                },
                "Software",
                "",
                KitAction::DeleteKey
            )])
            .is_err()
        );
    }

    #[test]
    fn round_trips_through_json() {
        let kit = sample();
        let json = kit.to_json();
        assert!(json.contains("\"root\": \"user\""));
        assert!(json.contains("\"action\": \"delete_value\""));
        assert_eq!(EmergencyKit::from_json(&json), kit);
        assert_eq!(EmergencyKit::from_json("{"), EmergencyKit::default());
    }

    #[test]
    fn readme_has_bom_crlf_and_both_languages() {
        let text = readme();
        assert!(text.starts_with('\u{FEFF}'));
        assert!(!text.replace("\r\n", "").contains('\n'));
        assert!(text.contains("KIT D'EMERGENZA") && text.contains("EMERGENCY KIT"));
        assert!(text.contains("aka.ms/myrecoverykey"));
    }
}
