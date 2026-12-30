//! Programs › Startup: what the best-known programs are for, and whether it
//! makes sense to let them start with Windows. Only programs known for certain
//! are listed; for the others the page shows what the maker wrote in the file.

use afla_core::startup::StartupFacts;

use super::Both;

/// Whether to leave it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advice {
    /// Protects the PC or makes a part of it work.
    Keep,
    /// Off, something it does by itself stops.
    Choose,
    /// Off, nothing is lost: it opens when it is needed.
    Free,
}

pub const ADVICE: [Both; 3] = [
    ["Meglio lasciarlo acceso", "Better left on"],
    ["Dipende da come lo usi", "Depends on how you use it"],
    ["Puoi spegnerlo", "You can turn it off"],
];

pub const WEIGHT: Both = ["PESO", "WEIGHT"];
pub const WEIGHT_NOW: Both = ["Peso ora", "Weight now"];
/// The processor each program used while Windows was starting.
pub const BOOT: Both = ["AVVIO", "STARTUP"];
pub const BOOT_FACT: Both = ["All'ultimo avvio", "At the last start"];
/// "{when}": a date; "{time}" and "{size}": its work.
pub const BOOT_WORK: Both = [
    "{time} di processore, {size} di disco (misura del {when})",
    "{time} of processor, {size} of disk (measured on {when})",
];
pub const BOOT_NOTHING: Both = [
    "non è partito (misura del {when})",
    "didn't start (measured on {when})",
];
/// No measure yet: AFLA TWEAKS starts with Windows, or it doesn't.
pub const BOOT_NEXT: Both = [
    "si misura alla prossima accensione",
    "measured the next time the PC starts",
];
pub const BOOT_OFF: Both = [
    "per misurarlo, accendi AFLA TWEAKS in questo elenco e riavvia",
    "to measure it, turn on AFLA TWEAKS in this list and restart",
];
pub const BOOT_NOTE: Both = [
    "Avvio: quanto processore ha usato ogni programma nel minuto e mezzo dopo l'accesso, all'ultima accensione. Il ritardo vero può essere più corto, perché i programmi partono insieme.",
    "Startup: how much processor each program used in the minute and a half after signing in, the last time. The real delay can be shorter, because programs start together.",
];
pub const FILE: Both = ["File", "File"];
pub const WHOSE: Both = ["Parte per", "Starts for"];
pub const COMMAND: Both = ["Comando", "Command"];
pub const CHECK_IT: Both = ["Da controllare", "Check it"];
pub const NOT_RUNNING: Both = ["ora non è aperto", "not open now"];
pub const MEMORY: Both = ["{size} di memoria ora", "{size} of memory now"];
pub const CPU: Both = [
    "{time} di processore da quando è aperto",
    "{time} of processor since it opened",
];
pub const SHORT: Both = ["meno di un minuto", "less than a minute"];
pub const SCRIPT: Both = [
    "Avvia uno script o un comando con {program}. Cosa fa lo sa chi lo ha scritto.",
    "Runs a script or a command with {program}. What it does is up to who wrote it.",
];
pub const SCRIPT_WEIGHT: Both = [
    "peso non distinguibile da altri script",
    "weight can't be told from other scripts",
];
pub const FILE_SAYS: Both = ["Dal file: {text}", "From the file: {text}"];
pub const UNKNOWN: Both = [
    "Il file non dice a cosa serve.",
    "The file doesn't say what it is for.",
];
pub const SIGNED: Both = ["firmato da {name}", "signed by {name}"];
pub const NOT_SIGNED: Both = ["file non firmato", "file not signed"];
pub const PACKAGED: Both = [
    "app installata come pacchetto: la firma la controlla Windows",
    "app installed as a package: Windows checks its signature",
];
/// Under the list, in Base.
pub const LEFT_OUT: Both = [
    "Voci non mostrate, di Windows o di tutti gli account: {count}. Le vedi in modalità Pro.",
    "Entries not shown, of Windows or of every account: {count}. You see them in Pro mode.",
];
/// A known name on a file nobody signed can be another program.
pub const NAME_ONLY: Both = [
    "Riconosciuto solo dal nome: il file non è firmato, controlla che sia quello vero.",
    "Recognized by its name alone: the file is not signed, check that it is the real one.",
];

/// The program's file or the folder it is in, in lower case; what it is for;
/// whether to leave it on.
type Known = (&'static [&'static str], Both, Advice);

const KNOWN: [Known; 40] = [
    (
        &["securityhealthsystray"],
        [
            "Icona di Sicurezza di Windows: avvisa se l'antivirus trova qualcosa.",
            "Windows Security icon: tells you when the antivirus finds something.",
        ],
        Advice::Keep,
    ),
    (
        &["rtkauduservice64", "rthdvcpl", "ravcpl64", "rtkngui64"],
        [
            "Pannello audio Realtek: riconosce cuffie e microfono quando li colleghi.",
            "Realtek audio panel: recognizes headphones and microphone when you plug them in.",
        ],
        Advice::Keep,
    ),
    (
        &["waasvc", "wavessvc64", "maxxaudiopro"],
        [
            "Effetti audio Waves MaxxAudio del produttore del PC.",
            "Waves MaxxAudio sound effects by the PC's maker.",
        ],
        Advice::Choose,
    ),
    (
        &["syntpenh", "etdctrl", "apoint"],
        [
            "Gesti e impostazioni del touchpad.",
            "Touchpad gestures and settings.",
        ],
        Advice::Keep,
    ),
    (
        &["onedrive"],
        [
            "Tiene i file di OneDrive uguali tra il PC e Internet. Spento, si aggiornano solo quando lo apri.",
            "Keeps OneDrive files the same on the PC and online. Off, they sync only when you open it.",
        ],
        Advice::Choose,
    ),
    (
        &["googledrivefs"],
        [
            "Tiene i file di Google Drive uguali tra il PC e Internet. Spento, il disco di Drive non compare finché non lo apri.",
            "Keeps Google Drive files the same on the PC and online. Off, the Drive disk isn't there until you open it.",
        ],
        Advice::Choose,
    ),
    (
        &["dropbox"],
        [
            "Tiene i file di Dropbox uguali tra il PC e Internet. Spento, si aggiornano solo quando lo apri.",
            "Keeps Dropbox files the same on the PC and online. Off, they sync only when you open it.",
        ],
        Advice::Choose,
    ),
    (
        &["ms-teams", "teams"],
        [
            "Chat e riunioni di Microsoft. Spento, non ricevi chiamate finché non lo apri.",
            "Microsoft chat and meetings. Off, you get no calls until you open it.",
        ],
        Advice::Choose,
    ),
    (
        &["msedge"],
        [
            "Browser Microsoft Edge: parte prima per aprirsi più in fretta.",
            "Microsoft Edge browser: starts early so it opens faster.",
        ],
        Advice::Free,
    ),
    (
        &["chrome"],
        [
            "Browser Google Chrome: resta aperto in background per notifiche ed estensioni.",
            "Google Chrome browser: stays in the background for notifications and extensions.",
        ],
        Advice::Free,
    ),
    (
        &["brave"],
        [
            "Browser Brave: resta aperto in background per notifiche ed estensioni.",
            "Brave browser: stays in the background for notifications and extensions.",
        ],
        Advice::Free,
    ),
    (
        &["opera", "opera_gx"],
        [
            "Browser Opera: si apre da solo con Windows.",
            "Opera browser: opens by itself with Windows.",
        ],
        Advice::Free,
    ),
    (
        &["firefox"],
        [
            "Browser Firefox: si apre da solo con Windows.",
            "Firefox browser: opens by itself with Windows.",
        ],
        Advice::Free,
    ),
    (
        &["steam"],
        [
            "Negozio e libreria di giochi. Spento, gli aggiornamenti dei giochi partono quando lo apri.",
            "Game store and library. Off, game updates start when you open it.",
        ],
        Advice::Free,
    ),
    (
        &["epicgameslauncher"],
        [
            "Negozio e libreria di giochi di Epic. Si apre da solo quando avvii un suo gioco.",
            "Epic's game store and library. Opens by itself when you start one of its games.",
        ],
        Advice::Free,
    ),
    (
        &["eadesktop", "ealauncher", "origin"],
        [
            "Negozio e libreria di giochi di EA. Si apre da solo quando avvii un suo gioco.",
            "EA's game store and library. Opens by itself when you start one of its games.",
        ],
        Advice::Free,
    ),
    (
        &["ubisoftconnect", "upc"],
        [
            "Negozio e libreria di giochi di Ubisoft. Si apre da solo quando avvii un suo gioco.",
            "Ubisoft's game store and library. Opens by itself when you start one of its games.",
        ],
        Advice::Free,
    ),
    (
        &["battle.net"],
        [
            "Negozio e libreria di giochi di Blizzard.",
            "Blizzard's game store and library.",
        ],
        Advice::Free,
    ),
    (
        &["galaxyclient"],
        [
            "GOG Galaxy: negozio e libreria di giochi.",
            "GOG Galaxy: game store and library.",
        ],
        Advice::Free,
    ),
    (
        &["riotclientservices"],
        [
            "Programma di avvio dei giochi Riot. Si apre da solo quando avvii un suo gioco.",
            "Launcher of Riot's games. Opens by itself when you start one of them.",
        ],
        Advice::Free,
    ),
    (
        &["vgtray"],
        [
            "Icona di Riot Vanguard, l'anti-cheat richiesto da Valorant.",
            "Icon of Riot Vanguard, the anti-cheat Valorant asks for.",
        ],
        Advice::Choose,
    ),
    (
        &["discord", "discordptb", "discordcanary"],
        [
            "Chat vocali e messaggi. Spento, non ricevi avvisi finché non lo apri.",
            "Voice chat and messages. Off, you get no notices until you open it.",
        ],
        Advice::Free,
    ),
    (
        &["telegram"],
        [
            "Messaggi Telegram. Spento, non ricevi avvisi sul PC finché non lo apri.",
            "Telegram messages. Off, you get no notices on the PC until you open it.",
        ],
        Advice::Free,
    ),
    (
        &["whatsapp"],
        [
            "Messaggi WhatsApp. Spento, non ricevi avvisi sul PC finché non lo apri.",
            "WhatsApp messages. Off, you get no notices on the PC until you open it.",
        ],
        Advice::Free,
    ),
    (
        &["skype"],
        ["Chiamate e messaggi Skype.", "Skype calls and messages."],
        Advice::Free,
    ),
    (
        &["zoom"],
        [
            "Riunioni video. Si apre da solo quando entri in una riunione.",
            "Video meetings. Opens by itself when you join one.",
        ],
        Advice::Free,
    ),
    (
        &["spotify"],
        [
            "Musica Spotify: si apre da solo con Windows.",
            "Spotify music: opens by itself with Windows.",
        ],
        Advice::Free,
    ),
    (
        &["lghub", "lghub_system_tray"],
        [
            "Mouse, tastiere e cuffie Logitech: tasti programmati, luci e sensibilità.",
            "Logitech mice, keyboards and headsets: programmed keys, lights and sensitivity.",
        ],
        Advice::Choose,
    ),
    (
        &["icue", "corsair.service"],
        [
            "Periferiche Corsair: luci, ventole e tasti programmati.",
            "Corsair devices: lights, fans and programmed keys.",
        ],
        Advice::Choose,
    ),
    (
        &["razer synapse 3", "razerappengine", "razer central"],
        [
            "Periferiche Razer: luci, sensibilità e tasti programmati.",
            "Razer devices: lights, sensitivity and programmed keys.",
        ],
        Advice::Choose,
    ),
    (
        &["steelseriesgg", "steelseriesengine"],
        [
            "Periferiche SteelSeries: luci, suono e tasti programmati.",
            "SteelSeries devices: lights, sound and programmed keys.",
        ],
        Advice::Choose,
    ),
    (
        &["msiafterburner"],
        [
            "Impostazioni della scheda grafica. Spento, le tue frequenze e ventole tornano quelle di fabbrica al riavvio.",
            "Graphics card settings. Off, your clocks and fans go back to the factory ones after a restart.",
        ],
        Advice::Choose,
    ),
    (
        &["nvidia app", "nvidia broadcast"],
        [
            "Programma NVIDIA per la scheda grafica. Il driver funziona anche senza.",
            "NVIDIA's program for the graphics card. The driver works without it too.",
        ],
        Advice::Free,
    ),
    (
        &["radeonsoftware", "cncmd"],
        [
            "Impostazioni della scheda grafica AMD. Il driver funziona anche senza.",
            "Settings of the AMD graphics card. The driver works without it too.",
        ],
        Advice::Choose,
    ),
    (
        &["ccleaner64", "ccleaner"],
        [
            "Pulizia del PC: controlla in background se c'è qualcosa da cancellare.",
            "PC cleaner: checks in the background whether there is something to delete.",
        ],
        Advice::Free,
    ),
    (
        &["adobearm", "acrotray", "adobegcinvoker-1.0"],
        [
            "Aggiornamenti e servizi dei programmi Adobe.",
            "Updates and services of Adobe's programs.",
        ],
        Advice::Free,
    ),
    (
        &["creative cloud"],
        [
            "Installa e aggiorna i programmi Adobe, e tiene uguali i file.",
            "Installs and updates Adobe's programs, and syncs files.",
        ],
        Advice::Choose,
    ),
    (
        &["jusched"],
        [
            "Controlla se c'è una versione nuova di Java.",
            "Checks for a new version of Java.",
        ],
        Advice::Choose,
    ),
    (
        &["ituneshelper"],
        [
            "Apre iTunes quando colleghi un iPhone o un iPad.",
            "Opens iTunes when you plug in an iPhone or iPad.",
        ],
        Advice::Free,
    ),
    (
        &["powertoys"],
        [
            "Strumenti Microsoft in più per Windows. Spento, le loro scorciatoie non funzionano.",
            "Extra Microsoft tools for Windows. Off, their shortcuts don't work.",
        ],
        Advice::Choose,
    ),
];

/// What is known about the program, by its file's name or, for one that starts
/// through its own "Update.exe", by its folder's. Whole names only.
pub fn known(facts: &StartupFacts) -> Option<(Both, Advice)> {
    let find = |name: &str| {
        KNOWN
            .iter()
            .find(|(names, ..)| names.contains(&name))
            .map(|(_, text, advice)| (*text, *advice))
    };
    find(&facts.program).or_else(|| {
        (facts.program == "update")
            .then(|| find(&facts.folder))
            .flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(program: &str, folder: &str) -> StartupFacts {
        StartupFacts {
            program: program.into(),
            folder: folder.into(),
            ..StartupFacts::default()
        }
    }

    #[test]
    fn programs_are_known_by_their_whole_name() {
        assert_eq!(known(&facts("steam", "steam")).unwrap().1, Advice::Free);
        // Discord starts through its own updater.
        assert!(known(&facts("update", "discord")).is_some());
        assert!(known(&facts("update", "someapp")).is_none());
        // A folder's name alone says nothing about another program in it.
        assert!(known(&facts("helper", "discord")).is_none());
        assert!(known(&facts("steamer", "")).is_none());
        assert!(known(&facts("", "")).is_none());
    }

    #[test]
    fn a_script_is_never_taken_for_the_program_that_runs_it() {
        assert!(facts("powershell", "v1.0").is_script());
        assert!(!facts("steam", "steam").is_script());
        assert!(known(&facts("powershell", "v1.0")).is_none());
    }

    #[test]
    fn every_name_is_lower_case_and_listed_once() {
        let mut seen = std::collections::HashSet::new();
        for (names, text, _) in KNOWN {
            assert!(text.iter().all(|text| text.ends_with('.')));
            for name in names {
                assert_eq!(*name, name.to_lowercase());
                assert!(seen.insert(*name), "{name} twice");
            }
        }
    }
}
