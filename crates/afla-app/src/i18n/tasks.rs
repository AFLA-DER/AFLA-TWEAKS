//! Texts of the Scheduled tasks page.

use super::Both;

pub const SUBTITLE: Both = [
    "Cosa parte da solo su questo PC, quando e com'è andata l'ultima volta. Clicca su un'attività per i dettagli.",
    "What runs by itself on this PC, when, and how it went the last time. Click a task for the details.",
];
pub const SEARCH: Both = [
    "Cerca per nome, cartella, autore o programma",
    "Search by name, folder, author or program",
];
pub const READING: Both = ["Leggo le attività…", "Reading the tasks…"];
pub const EMPTY: Both = [
    "Nessuna attività con questi filtri.",
    "No tasks with these filters.",
];
pub const OWNERS: [Both; 3] = [
    ["Tutte", "All"],
    ["Di Windows", "Windows"],
    ["Di altri programmi", "Other programs"],
];
/// In the order of `TaskFilter`.
pub const FILTERS: [Both; 6] = [
    ["Tutte", "All"],
    ["Attive", "On"],
    ["Disattivate", "Off"],
    ["In esecuzione", "Running"],
    ["Con errori", "With errors"],
    ["Modificate da te", "Changed by you"],
];
pub const HOW_MANY: Both = ["{on} attive su {all}", "{on} on of {all}"];
/// In the order of `TaskSort`.
pub const COLUMNS: [Both; 4] = [
    ["NOME", "NAME"],
    ["STATO", "STATE"],
    ["ULTIMA VOLTA", "LAST RUN"],
    ["PROSSIMA", "NEXT RUN"],
];
pub const ON: Both = ["Attiva", "On"];
pub const OFF: Both = ["Disattivata", "Off"];
pub const RUNNING: Both = ["In esecuzione", "Running"];
pub const CHANGED: Both = ["Modificata", "Changed"];
pub const HIDDEN: Both = ["Nascosta", "Hidden"];
pub const NEVER: Both = ["Mai", "Never"];
pub const NO_DESCRIPTION: Both = [
    "Windows non ha una descrizione per questa attività.",
    "Windows has no description for this task.",
];
pub const WHEN: Both = ["Quando parte", "When it starts"];
pub const ON_DEMAND: Both = [
    "Solo quando la avviano Windows, un programma o tu.",
    "Only when Windows, a program or you start it.",
];
/// In the order of `TriggerKind`.
pub const TRIGGERS: [Both; 11] = [
    [
        "Quando succede un evento di Windows",
        "When a Windows event happens",
    ],
    ["Una volta sola", "Once"],
    ["Ogni giorno", "Every day"],
    ["Ogni settimana", "Every week"],
    ["Ogni mese", "Every month"],
    ["Quando il PC è inattivo", "When the PC is idle"],
    [
        "Quando viene creata o cambiata",
        "When it is created or changed",
    ],
    ["All'avvio del PC", "When the PC starts"],
    ["All'accesso di un utente", "When a user signs in"],
    [
        "Quando blocchi, sblocchi o cambi sessione",
        "When you lock, unlock or switch session",
    ],
    ["Quando lo decide Windows", "When Windows decides"],
];
pub const AT: Both = ["alle", "at"];
pub const EVERY: Both = ["poi ogni", "then every"];
pub const TRIGGER_OFF: Both = ["spento", "off"];
pub const RUNS: Both = ["Cosa esegue", "What it runs"];
pub const INTERNAL: Both = [
    "Un componente interno di Windows o del programma, senza un file da mostrare.",
    "An internal component of Windows or of the program, with no file to show.",
];
pub const LAST: Both = ["Ultima esecuzione", "Last run"];
/// In the order of `LastResult`.
pub const RESULTS: [Both; 5] = [
    ["finita bene", "finished well"],
    ["ancora in corso", "still running"],
    ["non è mai partita", "it has never run"],
    ["fermata prima della fine", "stopped before the end"],
    ["finita con un errore", "finished with an error"],
];
pub const NEXT: Both = ["Prossima esecuzione", "Next run"];
pub const FOLDER: Both = ["Percorso", "Path"];
pub const AUTHOR: Both = ["Autore", "Author"];
pub const ACCOUNT: Both = ["Account", "Account"];
pub const ELEVATED: Both = [
    "con i permessi di amministratore",
    "with administrator rights",
];
pub const UNDO: Both = [
    "Disattivare un'attività non la cancella. L'app si segna com'era: la rimetti a posto da qui quando vuoi.",
    "Turning a task off doesn't delete it. The app remembers how it was: put it back from here whenever you want.",
];
pub const TURN_ON: Both = ["Attiva", "Turn on"];
pub const TURN_OFF: Both = ["Disattiva", "Turn off"];
pub const START: Both = ["Esegui ora", "Run now"];
pub const STOP: Both = ["Ferma", "Stop"];
pub const RESTORE: Both = ["Rimetti com'era", "Put it back"];
pub const COPY_XML: Both = ["Copia definizione (XML)", "Copy definition (XML)"];
pub const COPIED: Both = ["Definizione copiata", "Definition copied"];
pub const WARNING: Both = [
    "Questa attività fa parte di Windows. Se la disattivi, Windows può smettere di fare da solo una manutenzione, un aggiornamento o un controllo di sicurezza.",
    "This task is part of Windows. If you turn it off, Windows may stop doing a maintenance job, an update or a security check by itself.",
];
pub const WARNING_YES: Both = ["Ho capito, disattiva", "I understand, turn it off"];
pub const WORKING: Both = ["Lavoro in corso…", "Working…"];
pub const DONE_ON: Both = ["Attività attivata", "Task turned on"];
pub const DONE_OFF: Both = ["Attività disattivata", "Task turned off"];
pub const DONE_START: Both = ["Attività avviata", "Task started"];
pub const DONE_STOP: Both = ["Attività fermata", "Task stopped"];
pub const DONE_RESTORE: Both = ["Attività rimessa com'era", "Task put back as it was"];
pub const ELSEWHERE: Both = ["Attività pianificata", "Scheduled task"];
