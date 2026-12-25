//! The installer's and uninstaller's own words, besides the `inst_…` ones.

use super::Both;

/// Under the logo, while installing.
pub const PROMISES: [Both; 5] = [
    ["Gratis e open source", "Free and open source"],
    ["Nessun account", "No account"],
    ["Nessuna pubblicità", "No ads"],
    ["Tu hai il pieno controllo", "You have full control"],
    ["Ogni tweak si può annullare", "Every tweak can be undone"],
];
pub const GOODBYE: Both = ["Grazie per averla provata.", "Thank you for trying it."];
pub const VERSION: Both = ["Versione {v}", "Version {v}"];
pub const DOCS_ROW: Both = [
    "Termini d'uso, avviso legale e licenza",
    "Terms of use, legal notice and license",
];
pub const DOCS_TO_READ: Both = [
    "Per continuare devi prima leggerli e accettarli.",
    "To go on, read and accept them first.",
];
pub const DOCS_ACCEPTED: Both = [
    "Accettati. Se cambi idea, togli la spunta.",
    "Accepted. If you change your mind, clear the box.",
];
/// The button that opens the texts, until they are accepted.
pub const DOCS_OPEN: Both = ["Leggi e accetta", "Read and accept"];
pub const DOCS_READ: Both = ["Leggi", "Read"];
pub const NEXT: Both = ["Avanti", "Next"];
/// Over an installed copy, unless the installation is clean.
pub const UPDATE: Both = ["Aggiorna", "Update"];
pub const UPDATE_TITLE: Both = ["Aggiorna AFLA TWEAKS", "Update AFLA TWEAKS"];
/// Clean install: a file of choices for the new app.
pub const IMPORT: Both = [
    "Importa un file nella nuova app",
    "Import a file in the new app",
];
pub const IMPORT_TEXT: Both = [
    "Un preset, un file esportato, un backup o una lista di tweak. Al primo avvio scegli tu cosa prendere.",
    "A preset, an exported file, a backup or a list of tweaks. At the first start you pick what to take.",
];
pub const IMPORT_CHOSEN: Both = [
    "{name}: al primo avvio scegli cosa prendere.",
    "{name}: at the first start you pick what to take.",
];
pub const IMPORT_PICK: Both = ["Scegli il file", "Choose the file"];
pub const IMPORT_REMOVE: Both = ["Togli", "Remove"];
/// A backup restored while the app is not installed.
pub const RESTORE: Both = ["Ripristina", "Restore"];
pub const RESTORE_SUBTITLE: Both = [
    "Rimette Windows com'era nel backup scelto, senza installare l'app.",
    "Puts Windows back as it was in the chosen backup, without installing the app.",
];
pub const RESTORED: Both = [
    "Fatto: i tweak e i programmi all'avvio sono tornati com'erano nel backup.",
    "Done: the tweaks and the startup programs are back as they were in the backup.",
];
pub const KIT: Both = ["Kit d'emergenza", "Emergency kit"];
pub const KIT_TITLE: Both = ["Usa il kit d'emergenza", "Use the emergency kit"];
pub const KIT_SUBTITLE: Both = [
    "Rimette le modifiche di sistema com'erano prima dell'app.",
    "Puts the system changes back to how they were before the app.",
];
pub const KIT_TEXT: Both = [
    "Il kit conserva {n} valori originali delle modifiche di sistema fatte con l'app. Usandolo, servizi, DNS, attività e impostazioni di Windows tornano com'erano prima. Windows chiederà l'amministratore una volta.",
    "The kit keeps {n} original values of the system changes made with the app. Using it, services, DNS, tasks and Windows settings go back to how they were. Windows will ask for the administrator once.",
];
pub const KIT_OFFLINE: Both = [
    "Se Windows non si avvia, il kit funziona anche da solo: le istruzioni sono nel file LEGGIMI.txt della cartella {folder}. Le trovi anche su GitHub, da un altro dispositivo.",
    "If Windows doesn't start, the kit also works by itself: the instructions are in the file LEGGIMI.txt of the folder {folder}. They are on GitHub too, from another device.",
];
pub const KIT_GITHUB: Both = ["Istruzioni su GitHub", "Instructions on GitHub"];
pub const KIT_USE: Both = ["Rimetti tutto com'era", "Put everything back"];
pub const KIT_DONE: Both = [
    "Fatto: le modifiche di sistema sono tornate com'erano. Riavvia il PC per completare.",
    "Done: the system changes are back to how they were. Restart the PC to finish.",
];
pub const KIT_PARTLY: Both = [
    "Alcune modifiche non sono tornate indietro e restano nel kit. Riavvia il PC e riprova.",
    "Some changes did not go back and stay in the kit. Restart the PC and try again.",
];
/// What the animation says while it works, one for each stage.
pub const INSTALLING: [Both; 4] = [
    ["Preparo la cartella…", "Preparing the folder…"],
    ["Copio l'app…", "Copying the app…"],
    ["La aggiungo a Windows…", "Adding it to Windows…"],
    ["Ultimi ritocchi…", "Finishing touches…"],
];
pub const REMOVING: [Both; 4] = [
    ["Chiudo l'app…", "Closing the app…"],
    ["La tolgo da Windows…", "Removing it from Windows…"],
    ["Cancello i file…", "Deleting the files…"],
    ["Ultimi ritocchi…", "Finishing touches…"],
];
pub const READY: Both = ["Tutto pronto", "All set"];
pub const OPENING: Both = ["Apro AFLA TWEAKS…", "Opening AFLA TWEAKS…"];
pub const REMOVED: Both = ["Disinstallata", "Uninstalled"];
pub const REMOVED_TEXT: Both = [
    "AFLA TWEAKS non è più su questo PC.",
    "AFLA TWEAKS is no longer on this PC.",
];
