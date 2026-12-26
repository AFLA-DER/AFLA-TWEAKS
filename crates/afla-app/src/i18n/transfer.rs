//! Texts of "Export" and "Import" (Settings › Data and files), and of the
//! options that open from their own page.

use super::Both;

pub const EXPORT: Both = ["Esporta", "Export"];
pub const EXPORT_TEXT: Both = [
    "Scegli cosa mettere nel file. Il resto non ci finisce.",
    "Pick what goes in the file. The rest stays out.",
];
/// Name and content of each part, in the order of `Part::ALL`.
pub const PARTS: [[Both; 2]; 6] = [
    [
        ["Aspetto", "Appearance"],
        [
            "Tema, colore, menu, barra, testo, animazioni e Home.",
            "Theme, color, menu, bar, text, animations and Home.",
        ],
    ],
    [
        ["Impostazioni", "Settings"],
        [
            "Lingua, modalità, scorciatoie, notifiche e avvio. I permessi Internet restano fuori.",
            "Language, mode, shortcuts, notifications and startup. Internet permissions stay out.",
        ],
    ],
    [
        ["Account", "Account"],
        ["Nome e immagine del profilo.", "Profile name and picture."],
    ],
    [
        ["Tweak", "Tweaks"],
        [
            "L'elenco dei tweak attivi su questo PC.",
            "The list of the tweaks that are on in this PC.",
        ],
    ],
    [
        ["Programmi all'avvio", "Startup programs"],
        [
            "Quali partono con Windows e quali no.",
            "Which ones start with Windows and which don't.",
        ],
    ],
    [
        ["Automatismi", "Automatic jobs"],
        [
            "Aggiornamenti e pulizia automatici, con le cartelle da non toccare.",
            "Automatic updates and cleanup, with the folders to leave alone.",
        ],
    ],
];
pub const NAME: Both = ["Nome (facoltativo)", "Name (optional)"];
pub const WHERE: Both = ["Dove salvarlo", "Where to save it"];
pub const CHANGE: Both = ["Cambia…", "Change…"];
pub const IN_APP: Both = ["Salvalo anche nell'app", "Save it in the app too"];
pub const IN_APP_TEXT: Both = [
    "Lo ritrovi qui sotto, in Importa, anche se il file si perde.",
    "You find it below, under Import, even if the file gets lost.",
];
pub const CREATE: Both = ["Crea il file", "Create the file"];
/// "{path}" is the new file.
pub const CREATED: Both = ["File creato: {path}", "File created: {path}"];
/// What a copy without a name is called, before the date.
pub const NO_NAME: Both = ["Esportazione", "Export"];

pub const IMPORT: Both = ["Importa", "Import"];
pub const IMPORT_TEXT: Both = [
    "Apri un file o una copia salvata nell'app, poi scegli cosa prendere. Vanno bene anche i backup e i file dei tweak.",
    "Open a file or a copy saved in the app, then pick what to take. Backups and tweak files work too.",
];
pub const OPEN_FILE: Both = ["Apri un file…", "Open a file…"];
pub const SAVED: Both = ["Salvati nell'app", "Saved in the app"];
pub const SAVED_NONE: Both = [
    "Ancora nessuno. Le esportazioni salvate nell'app compaiono qui.",
    "None yet. Exports saved in the app show up here.",
];
/// "{name}" is the file or the copy that was opened.
pub const PICK: Both = [
    "Cosa vuoi prendere da \"{name}\"?",
    "What do you want to take from \"{name}\"?",
];
pub const PICK_TEXT: Both = [
    "Prima di cambiare qualcosa l'app fa un backup. Quello che non spunti resta com'è adesso.",
    "The app makes a backup before changing anything. What you don't tick stays as it is.",
];
/// Added to the account's line: it takes the place of the current one.
pub const ACCOUNT_REPLACES: Both = [
    "Prende il posto del nome e dell'immagine di adesso.",
    "Takes the place of the current name and picture.",
];
/// "{n}" is how many tweaks the file has.
pub const TWEAKS_IN: Both = [
    "Tweak nel file: {n}. Prima di attivarli vedi l'elenco e confermi.",
    "Tweaks in the file: {n}. You see the list and confirm before they turn on.",
];
/// "{parts}" are the names of the parts taken.
pub const IMPORTED: Both = ["Importato: {parts}", "Imported: {parts}"];
pub const PICTURE_LOST: Both = [
    "L'immagine del profilo nel file non si può leggere: il profilo resta com'era.",
    "The profile picture in the file can't be read: the profile stays as it was.",
];
pub const NOT_OURS: Both = [
    "Questo file non è di AFLA TWEAKS, oppure è rovinato.",
    "This file isn't from AFLA TWEAKS, or it is damaged.",
];

/// The button of a page that opens its own options, and their titles.
pub const OPTIONS: Both = ["Opzioni", "Options"];
pub const CLEANUP_OPTIONS: Both = ["Opzioni della Pulizia", "Cleanup options"];
pub const HOME_OPTIONS: Both = ["Cosa mostra la Home", "What Home shows"];
pub const CLOSE: Both = ["Chiudi", "Close"];

pub const TAB_GENERAL: Both = ["Generale", "General"];
pub const TAB_GENERAL_TEXT: Both = [
    "Lingua, spiegazioni, e cosa succede quando apri e chiudi l'app.",
    "Language, explanations, and what happens when you open and close the app.",
];
pub const TAB_DATA: Both = ["Esporta e importa", "Export and import"];
pub const TAB_DATA_TEXT: Both = [
    "Salvare e riprendere quello che vuoi, cancellare i dati, e cosa fare se Windows non si avvia.",
    "Save and take back what you want, delete the data, and what to do if Windows won't start.",
];
pub const APPEARANCE_TEXT: Both = [
    "Tema, colore, testo, menu, barra in alto e animazioni.",
    "Theme, color, text, menu, bar at the top and animations.",
];
pub const APP_DATA: Both = ["Dati dell'app", "App data"];
