//! The installer's and uninstaller's own words, besides the `inst_…` ones.

use super::Both;

/// Under the logo, while installing.
pub const PROMISES: [Both; 3] = [
    ["Gratis e open source", "Free and open source"],
    ["Nessun account, nessuna pubblicità", "No account, no ads"],
    [
        "Salva i valori originali prima di cambiarli",
        "Saves the original values before changing them",
    ],
];
pub const GOODBYE: Both = ["Grazie per averla provata.", "Thank you for trying it."];
pub const VERSION: Both = ["Versione {v}", "Version {v}"];
pub const DOCS_ROW: Both = [
    "Termini d'uso, avviso legale e licenza",
    "Terms of use, legal notice and license",
];
pub const DOCS_TO_READ: Both = [
    "Da leggere e accettare per continuare.",
    "To read and accept before going on.",
];
pub const DOCS_ACCEPTED: Both = ["Accettati.", "Accepted."];
pub const DOCS_READ: Both = ["Leggi", "Read"];
pub const NEXT: Both = ["Avanti", "Next"];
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
    "Se Windows non si avvia, il kit funziona anche da solo: le istruzioni sono nel file LEGGIMI.txt della cartella {folder}.",
    "If Windows doesn't start, the kit also works by itself: the instructions are in the file LEGGIMI.txt of the folder {folder}.",
];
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
