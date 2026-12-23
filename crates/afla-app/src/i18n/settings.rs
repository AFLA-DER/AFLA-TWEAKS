//! Texts of the parts of Settings added in 0.4.0.

use super::Both;

pub const TAB_MENU: Both = ["Menu e barra", "Menu and bar"];
pub const TAB_MENU_TEXT: Both = [
    "Dove sta il menu, com'è fatto e cosa mostra la barra in alto.",
    "Where the menu is, how it looks and what the bar at the top shows.",
];
pub const TAB_OPTIMIZE: Both = ["Tweak", "Tweaks"];
pub const TAB_OPTIMIZE_TEXT: Both = [
    "Come si vede l'elenco e il file con tutti i tweak attivi.",
    "How the list looks, and the file with every tweak that is on.",
];
pub const TAB_CLEANUP: Both = ["Pulizia", "Cleanup"];
pub const TAB_CLEANUP_TEXT: Both = [
    "La pulizia che parte da sola e le cartelle da non toccare mai.",
    "The cleanup that starts by itself and the folders never to touch.",
];
pub const TAB_MONITOR: Both = ["Monitoraggio", "Monitoring"];
pub const TAB_MONITOR_TEXT: Both = [
    "Ogni quanto leggere il PC, le unità di misura e i sensori in più.",
    "How often to read the PC, the units and the extra sensors.",
];
pub const TAB_NOTIFY: Both = ["Notifiche", "Notifications"];
pub const TAB_NOTIFY_TEXT: Both = [
    "Quali avvisi ricevere, e se mostrarli anche fuori dall'app.",
    "Which notices to get, and whether to show them outside the app too.",
];
pub const TAB_STARTUP: Both = ["Avvio e update", "Startup, updates"];
pub const TAB_STARTUP_TEXT: Both = [
    "Quando si apre e si chiude l'app, e come si aggiorna.",
    "When the app opens and closes, and how it updates.",
];
pub const TAB_DATA: Both = ["Dati e ripristino", "Data and recovery"];
pub const TAB_DATA_TEXT: Both = [
    "Salvare le impostazioni in un file, riportarle com'erano, cancellare i dati.",
    "Save the settings to a file, put them back as they were, delete the data.",
];

pub const LOOK: Both = ["Testo, spazio e luce", "Text, space and light"];
pub const ACCENT: Both = ["Colore dell'app", "App color"];
pub const ACCENT_TEXT: Both = [
    "Pulsanti, icone e luci. Il nome AFLA TWEAKS e gli errori restano rossi.",
    "Buttons, icons and lights. The AFLA TWEAKS name and errors stay red.",
];
pub const ACCENTS: [Both; 3] = [["Rosso", "Red"], ["Verde", "Green"], ["Altro", "Other"]];
pub const PICK_PARTS: [Both; 3] = [
    ["Tinta", "Hue"],
    ["Intensità", "Saturation"],
    ["Luminosità", "Lightness"],
];
pub const PICK_CODE: Both = ["Codice", "Code"];
/// "{ratio}" is the contrast, "{least}" what is needed.
pub const PICK_GOOD: Both = [
    "Contrasto {ratio}:1. Si vede bene su questo tema.",
    "Contrast {ratio}:1. It shows well on this theme.",
];
pub const PICK_BAD: Both = [
    "Contrasto {ratio}:1, ne serve almeno {least}:1. Con questo colore pulsanti e icone \
     si vedrebbero poco, quindi non si può usare.",
    "Contrast {ratio}:1, at least {least}:1 is needed. Buttons and icons would be hard to \
     see in this color, so it can't be used.",
];
pub const PICK_USE: Both = ["Usa questo colore", "Use this color"];
pub const PICK_NEAREST: Both = [
    "Usa il più simile che si vede",
    "Use the closest that shows",
];
pub const PICK_NOTE: Both = [
    "Se cambi tema e il colore non si vede più bene, l'app usa il rosso e ti avvisa. Il tuo colore resta salvato per gli altri temi.",
    "If you change theme and the color no longer shows well, the app uses red and tells you. Your color stays saved for the other themes.",
];
/// In the order of `ThemeChoice`.
pub const THEME_NAMES: [Both; 3] = [["Scuro", "Dark"], ["OLED", "OLED"], ["Chiaro", "Light"]];
pub const ACCENT_REFUSED: Both = ["Colore non adatto al tema", "Color not suited to the theme"];
pub const ACCENT_REFUSED_TEXT: Both = [
    "Sul tema {theme} il tuo colore non si vede abbastanza: qui l'app usa il rosso. Puoi sceglierne un altro in Impostazioni › Aspetto.",
    "On the {theme} theme your color doesn't show well enough: here the app uses red. You can pick another in Settings › Appearance.",
];
pub const DENSITY: Both = ["Righe compatte", "Compact rows"];
pub const DENSITY_TEXT: Both = [
    "Meno spazio tra le righe e nei riquadri: più cose sullo schermo.",
    "Less space between rows and inside panels: more things on screen.",
];

pub const START_PAGE: Both = ["Pagina all'apertura", "Page when it opens"];
pub const START_PAGE_TEXT: Both = [
    "La pagina che vedi quando apri l'app.",
    "The page you see when you open the app.",
];
pub const START_PAGES: [Both; 2] = [["Home", "Home"], ["L'ultima usata", "The last used"]];
pub const CONFIRM_CLOSE: Both = [
    "Avvisa se c'è un lavoro in corso",
    "Warn when a job is running",
];
pub const CONFIRM_CLOSE_TEXT: Both = [
    "Se chiudi la finestra durante un'installazione, una pulizia o una riparazione, l'app chiede conferma.",
    "If you close the window during an installation, a cleanup or a repair, the app asks first.",
];
pub const CLOSE_TITLE: Both = ["C'è un lavoro in corso", "A job is running"];
pub const CLOSE_TEXT: Both = [
    "Se chiudi adesso, quello che l'app sta facendo si ferma a metà.",
    "If you close now, what the app is doing stops halfway.",
];
pub const CLOSE_YES: Both = ["Chiudi lo stesso", "Close anyway"];

pub const NOTIFY_WINDOWS: Both = ["Notifiche di Windows", "Windows notifications"];
pub const NOTIFY_WINDOWS_TEXT: Both = [
    "Gli avvisi arrivano anche quando l'app non è davanti. Spente, restano nella campanella.",
    "Notices also arrive when the app isn't in front. Turned off, they stay in the bell.",
];
pub const NOTIFY_SOUND: Both = ["Suono", "Sound"];
pub const NOTIFY_SOUND_TEXT: Both = [
    "Il suono di Windows insieme alla notifica.",
    "Windows' sound along with the notification.",
];
pub const NOTIFY_KINDS: Both = ["Cosa segnalare", "What to report"];
pub const NOTIFY_KINDS_TEXT: Both = [
    "I tweak non riusciti e le modifiche come amministratore si segnalano sempre.",
    "Tweaks that failed and administrator changes are always reported.",
];
pub const NOTIFY_ROWS: [[Both; 2]; 5] = [
    [
        [
            "Nuove versioni di AFLA TWEAKS",
            "New versions of AFLA TWEAKS",
        ],
        [
            "Quando il controllo automatico ne trova una.",
            "When the automatic check finds one.",
        ],
    ],
    [
        ["Programmi", "Programs"],
        [
            "Installazioni finite e aggiornamenti trovati.",
            "Finished installations and updates found.",
        ],
    ],
    [
        ["Poco spazio sul disco", "Low disk space"],
        [
            "Quando il disco di Windows si sta riempiendo.",
            "When the Windows drive is filling up.",
        ],
    ],
    [
        ["Backup da fare", "Backup due"],
        [
            "Quando manca un backup o l'ultimo è vecchio.",
            "When there is no backup or the last one is old.",
        ],
    ],
    [
        ["Pulizia programmata", "Scheduled cleanup"],
        [
            "Quando finisce, con lo spazio liberato.",
            "When it is over, with the space freed.",
        ],
    ],
];

pub const UNIT: Both = ["Temperature", "Temperatures"];
pub const UNIT_TEXT: Both = [
    "L'unità usata in tutta l'app. Nei file CSV restano gradi Celsius.",
    "The unit used all over the app. CSV files keep degrees Celsius.",
];

pub const SAVE_ALL: Both = ["Impostazioni in un file", "Settings in a file"];
pub const SAVE_ALL_TEXT: Both = [
    "Tutte le impostazioni, i preset e l'elenco dei tweak attivi, per un altro PC o dopo aver reinstallato Windows.",
    "Every setting, the presets and the list of tweaks that are on, for another PC or after reinstalling Windows.",
];
pub const LOG_KEEP: Both = ["Registro delle attività", "Activity log"];
pub const LOG_KEEP_TEXT: Both = [
    "Per quanto tenere l'elenco di ciò che ha fatto l'app. Le voci più vecchie si cancellano.",
    "How long to keep the list of what the app did. Older entries are deleted.",
];
/// "{days}" is the number.
pub const LOG_DAYS: Both = ["{days} giorni", "{days} days"];
pub const LOG_ALWAYS: Both = ["Sempre", "Always"];
pub const RESET_TEXT: Both = [
    "Riporta le impostazioni dell'app a quelle iniziali. Windows non cambia. Si annulla con Ctrl+Z.",
    "Puts the app's settings back to the initial ones. Windows doesn't change. Ctrl+Z undoes it.",
];
pub const RESET_BUTTON: Both = ["Ripristina", "Reset"];
pub const DELETE: Both = ["Cancella i dati dell'app", "Delete the app's data"];
pub const DELETE_TEXT: Both = [
    "Impostazioni, preset, profilo, notifiche e registro. I backup e i valori originali di Windows restano, per poter sempre tornare indietro.",
    "Settings, presets, profile, notifications and log. Backups and Windows' original values stay, so you can always go back.",
];
pub const DELETE_BUTTON: Both = ["Cancella", "Delete"];
pub const DELETE_ASK: Both = [
    "Non si può annullare: impostazioni, preset, profilo, notifiche e registro spariscono per sempre. L'app si chiude, e alla prossima apertura riparte come nuova. I tweak attivi su Windows restano attivi.",
    "This can't be undone: settings, presets, profile, notifications and log are gone for good. The app closes, and starts like new the next time. The tweaks that are on in Windows stay on.",
];
pub const DELETE_YES: Both = ["Cancella e chiudi", "Delete and close"];
/// "{files}" are the names.
pub const DELETE_FAILED: Both = [
    "Alcuni dati non si possono cancellare: {files}. Chiudi l'altra finestra dell'app e riprova.",
    "Some data can't be deleted: {files}. Close the app's other window and try again.",
];

pub const LAYOUT: Both = ["Elenco dei tweak", "List of tweaks"];
pub const LAYOUT_TEXT: Both = [
    "Lo stesso comando della pagina Tweak.",
    "The same control as on the Tweaks page.",
];
pub const LAYOUTS: [Both; 3] = [
    ["Elenco", "List"],
    ["Schede", "Cards"],
    ["Riquadri", "Tiles"],
];
pub const TWEAK_FILE: Both = ["Porta i tuoi tweak con te", "Take your tweaks with you"];
pub const TWEAK_FILE_TEXT: Both = [
    "Un file con l'elenco di tutti i tweak attivi su questo PC. Aprilo qui, o su un altro PC, e l'app li attiva tutti insieme dopo averti mostrato quali sono.",
    "A file with the list of every tweak that is on in this PC. Open it here, or on another PC, and the app turns them all on together after showing you which ones.",
];
pub const TWEAK_EXPORT: Both = ["Esporta tweak", "Export tweaks"];
pub const TWEAK_IMPORT: Both = ["Importa tweak", "Import tweaks"];
pub const TWEAK_NONE: Both = [
    "Nessun tweak è attivo: non c'è niente da esportare.",
    "No tweak is on: there is nothing to export.",
];
/// "{count}" and "{path}".
pub const TWEAK_EXPORTED: Both = [
    "Tweak salvati: {count}, in {path}",
    "Tweaks saved: {count}, in {path}",
];
pub const TWEAK_NOT_A_LIST: Both = [
    "Questo file non è un elenco di tweak di AFLA TWEAKS.",
    "This file is not an AFLA TWEAKS list of tweaks.",
];
pub const TWEAK_ALL_ON: Both = [
    "I tweak di questo file sono già tutti attivi.",
    "The tweaks in this file are all on already.",
];
pub const TWEAK_ASK: Both = ["Attivare questi tweak?", "Turn on these tweaks?"];
pub const TWEAK_ASK_TEXT: Both = [
    "Vengono dal file che hai scelto. Ognuno si può spegnere dopo, e torna il valore di prima.",
    "They come from the file you chose. Each can be turned off later, and the previous value comes back.",
];
/// "{names}".
pub const TWEAK_ASK_CAREFUL: Both = [
    "Guarda bene questi, che tolgono qualcosa e non vanno bene su ogni PC: {names}.",
    "Look closely at these, which take something away and don't suit every PC: {names}.",
];
/// "{count}".
pub const TWEAK_SKIP_ON: Both = ["Già attivi: {count}", "Already on: {count}"];
/// "{names}".
pub const TWEAK_SKIP_PRO: Both = ["Solo in modalità Pro: {names}", "Pro mode only: {names}"];
pub const TWEAK_SKIP_ABSENT: Both = [
    "Non servono su questo PC: {names}",
    "Not needed on this PC: {names}",
];
/// "{count}".
pub const TWEAK_SKIP_UNKNOWN: Both = [
    "Sconosciuti a questa versione dell'app: {count}",
    "Unknown to this version of the app: {count}",
];

// The shortcut on the desktop.
pub const DESKTOP_TICK: Both = [
    "Crea un collegamento sul desktop",
    "Create a desktop shortcut",
];

// Why "Apply" has nothing to do on the Optimization page.
pub const NOTHING_LEFT: Both = [
    "Fino a questo livello sono già attive.",
    "Up to this level they are already on.",
];
pub const NOTHING_BY_HAND: Both = [
    "Restano solo quelle che hai spento tu.",
    "Only those you turned off yourself are left.",
];

// The explanation level in the first-run setup.
pub const WELCOME_EXPLAIN: Both = [
    "Quanto vuoi che l'app ti spieghi? Cambi quando vuoi in Impostazioni › Accessibilità.",
    "How much should the app explain? Change it any time in Settings › Accessibility.",
];
/// In the order of `ExplainLevel::ALL`.
pub const EXPLAIN_LEVELS: [Both; 3] = [
    [
        "Parole facili, adatte a chi non è pratico di PC.",
        "Easy words, for those who are not used to PCs.",
    ],
    [
        "Cosa fa ogni cosa e cosa cambia per te.",
        "What each thing does and what changes for you.",
    ],
    [
        "Anche come funziona: chiavi del registro, servizi e comandi.",
        "How it works too: registry keys, services and commands.",
    ],
];

// The installer's legal notice, closed until asked for.
pub const LEGAL_READ: Both = ["Leggi l'avviso legale", "Read the legal notice"];
pub const LEGAL_HIDE: Both = ["Nascondi l'avviso legale", "Hide the legal notice"];

pub const DESKTOP_CREATE: Both = ["Crea collegamento sul desktop", "Create a desktop shortcut"];
pub const DESKTOP_LINK: Both = ["Collegamento sul desktop", "Desktop shortcut"];
pub const DESKTOP_LINK_TEXT: Both = [
    "Per aprire l'app dal desktop. Si crea anche da Start, sotto il nome dell'app.",
    "To open the app from the desktop. Start can create it too, under the app's name.",
];
pub const DESKTOP_BUTTON: Both = ["Crea", "Create"];
pub const DESKTOP_DONE: Both = [
    "Collegamento creato sul desktop.",
    "Shortcut created on the desktop.",
];
pub const DESKTOP_ALREADY: Both = [
    "Il collegamento è già sul desktop.",
    "The shortcut is on the desktop already.",
];
pub const DESKTOP_FAILED: Both = [
    "Collegamento non creato: {error}",
    "Shortcut not created: {error}",
];

// The cleanup that starts by itself.
pub const CLEAN_PLAN: Both = ["Programma…", "Schedule…"];
pub const CLEAN_AUTO: Both = ["Pulizia programmata", "Scheduled cleanup"];
pub const CLEAN_ON: Both = ["Pulizia automatica", "Automatic cleanup"];
pub const CLEAN_ON_TEXT: Both = [
    "Parte all'ora scelta anche con l'app chiusa. I file temporanei delle ultime 24 ore restano.",
    "Starts at the chosen time even with the app closed. Temporary files of the last 24 hours stay.",
];
pub const CLEAN_WHEN: Both = ["Ogni quanto", "How often"];
pub const CLEAN_EVERY: [Both; 2] = [
    ["Ogni settimana", "Every week"],
    ["Ogni mese", "Every month"],
];
pub const CLEAN_DAY: Both = ["Giorno", "Day"];
pub const CLEAN_DAY_STEPS: [Both; 2] =
    [["Giorno prima", "Day before"], ["Giorno dopo", "Day after"]];
pub const CLEAN_TIME: Both = ["Ora", "Time"];
pub const CLEAN_TIME_TEXT: Both = [
    "Se il PC è spento, parte appena possibile.",
    "If the PC is off, it starts as soon as possible.",
];
pub const CLEAN_WHAT: Both = ["Cosa pulire", "What to clean"];
pub const CLEAN_WHAT_TEXT: Both = [
    "Scelte a parte dalla pagina Pulizia. I file cancellati non si recuperano.",
    "Apart from the choices of the Cleanup page. Deleted files can't be recovered.",
];
pub const CLEAN_ADMIN_NOTE: Both = [
    "Le voci di Windows si puliscono solo se in quel momento c'è l'icona di AFLA TWEAKS vicino all'orologio, in modalità Pro.",
    "Windows' items are cleaned only if the AFLA TWEAKS icon is near the clock at that time, in Pro mode.",
];
pub const CLEAN_LAST: Both = ["Ultima volta,", "Last time,"];
pub const CLEAN_DONE: Both = ["Pulizia programmata finita", "Scheduled cleanup done"];
pub const CLEAN_FREED: Both = [
    "{size} liberati, {count} file.",
    "{size} freed, {count} files.",
];
pub const CLEAN_NO_ADMIN: Both = [
    "Le voci di Windows sono rimaste: l'icona vicino all'orologio non era attiva come amministratore.",
    "Windows' items stayed: the icon near the clock was not running as administrator.",
];
pub const KEEP: Both = ["Cartelle da non toccare", "Folders not to touch"];
pub const KEEP_TEXT: Both = [
    "Nessuna pulizia dell'app, a mano o programmata, cancella i file in queste cartelle.",
    "No cleanup of the app, by hand or scheduled, deletes the files in these folders.",
];
/// Before a cleanup, when the file with the list could not be read.
pub const KEEP_LOST: Both = [
    "L'elenco delle cartelle da non toccare non si legge più. Prima di pulire, controllalo in Impostazioni › Pulizia.",
    "The list of folders not to touch can't be read any more. Before cleaning, check it in Settings › Cleanup.",
];
pub const KEEP_ADD: Both = ["Aggiungi cartella", "Add folder"];
pub const KEEP_REMOVE: Both = ["Togli dall'elenco", "Remove from the list"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_keep_the_same_placeholders() {
        for ([it, en], name) in [
            (PICK_GOOD, "{ratio}"),
            (PICK_BAD, "{ratio}"),
            (PICK_BAD, "{least}"),
            (LOG_DAYS, "{days}"),
            (DELETE_FAILED, "{files}"),
            (TWEAK_EXPORTED, "{count}"),
            (TWEAK_EXPORTED, "{path}"),
            (CLEAN_FREED, "{size}"),
            (CLEAN_FREED, "{count}"),
            (TWEAK_ASK_CAREFUL, "{names}"),
            (TWEAK_SKIP_ON, "{count}"),
            (TWEAK_SKIP_PRO, "{names}"),
            (TWEAK_SKIP_ABSENT, "{names}"),
            (TWEAK_SKIP_UNKNOWN, "{count}"),
        ] {
            assert!(it.contains(name) && en.contains(name), "{it}");
        }
    }
}
