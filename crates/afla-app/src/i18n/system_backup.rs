//! Backup page: the restore point, the copy of the drivers and the way back,
//! one change at a time.

use super::Both;

pub const NEEDS_PRO: Both = [
    "Serve la modalità Pro: Windows lo permette solo all'amministratore.",
    "Needs Pro mode: Windows allows it only to the administrator.",
];
pub const WORKING: Both = [
    "In corso: possono volerci alcuni minuti.",
    "Working: it can take some minutes.",
];
pub const CONFIRM: Both = ["Conferma", "Confirm"];

pub const POINT: Both = ["Punto di ripristino di Windows", "Windows restore point"];
pub const POINT_TEXT: Both = [
    "Una foto dei file di sistema e delle impostazioni: se qualcosa va storto, Windows torna a quel momento. I tuoi documenti non cambiano.",
    "A picture of system files and settings: if something goes wrong, Windows goes back to that moment. Your documents don't change.",
];
pub const POINT_LAST: Both = ["L'ultimo: {name}, {date}", "The latest: {name}, {date}"];
pub const POINT_NONE: Both = [
    "Non c'è nessun punto di ripristino.",
    "There is no restore point.",
];
pub const POINT_MAKE: Both = ["Creane uno adesso", "Make one now"];
pub const POINT_NAME: Both = ["fatto a mano", "made by hand"];
pub const POINT_MADE: Both = ["Punto di ripristino creato", "Restore point made"];
pub const POINT_RECENT: Both = [
    "Windows ne ha già uno delle ultime 24 ore e non ne ha fatto un altro",
    "Windows already has one from the last 24 hours and made no other",
];
pub const POINT_OFF: Both = [
    "Protezione sistema è spenta: accendila da Windows per avere i punti di ripristino",
    "System Protection is off: turn it on in Windows to have restore points",
];
pub const POINT_OPEN: Both = ["Apri Ripristino di Windows", "Open System Restore"];
pub const POINT_SETTINGS: Both = ["Protezione sistema", "System Protection"];
pub const FIRST: Both = [
    "Punto di ripristino prima di ogni tweak",
    "Restore point before every tweak",
];
pub const FIRST_TEXT: Both = [
    "Uno al giorno, prima del primo tweak acceso, anche per quelli senza amministratore. Il primo aspetta fino a un minuto. Funziona in modalità Pro.",
    "One a day, before the first tweak turned on, for those without the administrator too. The first one waits up to a minute. Works in Pro mode.",
];
pub const FIRST_WORKING: Both = [
    "Creo il punto di ripristino, poi applico il tweak…",
    "Making the restore point, then applying the tweak…",
];
pub const FIRST_OFF: Both = [
    "Protezione sistema è spenta: tweak applicato senza punto di ripristino",
    "System Protection is off: tweak applied without a restore point",
];
pub const FIRST_FAILED: Both = [
    "Punto di ripristino non riuscito, tweak non applicato: {error}",
    "The restore point failed, tweak not applied: {error}",
];

pub const COMPLETE: Both = ["Backup completo", "Complete backup"];
pub const COMPLETE_MADE: Both = ["Backup completo fatto", "Complete backup made"];
pub const BACKUP_POINT_NAME: Both = ["insieme a un backup", "with a backup"];
pub const DOING_POINT: Both = [
    "Creo il punto di ripristino di Windows: fino a un minuto…",
    "Making the Windows restore point: up to a minute…",
];
pub const DOING_DRIVERS: Both = [
    "Copio i driver: possono volerci alcuni minuti…",
    "Copying the drivers: it can take some minutes…",
];
pub const WITHOUT_PRO: Both = [
    "senza punto di ripristino e driver: serve la modalità Pro",
    "without restore point and drivers: they need Pro mode",
];
pub const NOT_COMPLETE: Both = [
    "non è un backup completo: manca quello che non è riuscito",
    "not a complete backup: what failed is missing",
];
pub const NOT_APPLIED: Both = [
    "la modifica non è stata applicata: riprova",
    "the change was not applied: try again",
];
pub const HOLDS: Both = ["Cosa salvare", "What to save"];
pub const HOLDS_TEXT: Both = [
    "Impostazioni e preset ci sono sempre. Il primo backup è completo: salva tutto, qualunque sia la scelta qui.",
    "Settings and presets are always there. The first backup is complete: it saves everything, whatever you choose here.",
];
/// In the order of `backup_section`: title and text.
pub const PARTS: [[Both; 2]; 5] = [
    [
        ["Dati dell'app", "The app's data"],
        [
            "Nome e immagine del profilo, aggiornamenti e pulizia automatici, macro, tasti cambiati, profili del mouse e risoluzioni per gioco, immagini dell'icona della batteria.",
            "Profile name and picture, automatic updates and cleanup, macros, changed keys, mouse profiles and resolutions by game, pictures of the battery icon.",
        ],
    ],
    [
        ["Tweak e programmi all'avvio", "Tweaks and startup programs"],
        [
            "Quali sono accesi e quali spenti.",
            "Which ones are on and which are off.",
        ],
    ],
    [
        ["Valori di Windows", "Windows values"],
        [
            "Piani di alimentazione, aspetto, colori, sfondo, mouse e tastiera di Windows. Servizi, DNS e attività non ci sono: si annullano uno per uno nella pagina Backup.",
            "Power plans, look, colors, background, Windows' own mouse and keyboard. Services, DNS and tasks are not there: undo them one by one on the Backup page.",
        ],
    ],
    [
        ["Punto di ripristino di Windows", "Windows restore point"],
        [
            "Solo nei backup che fai tu, in modalità Pro. Windows ne crea al massimo uno al giorno.",
            "Only in the backups you make, in Pro mode. Windows makes one a day at most.",
        ],
    ],
    [
        ["Copia dei driver", "Copy of the drivers"],
        [
            "Solo nei backup che fai tu, in modalità Pro. Ne resta una sola, la più recente: può occupare alcuni GB.",
            "Only in the backups you make, in Pro mode. Only the latest one stays: it can take some GB.",
        ],
    ],
];

pub const DRIVERS: Both = ["Copia dei driver", "Copy of the drivers"];
pub const DRIVERS_TEXT: Both = [
    "Tutti i driver installati in più rispetto a Windows, in una cartella. Dopo una reinstallazione li rimetti senza cercarli uno per uno: prima copia la cartella su una chiavetta.",
    "Every driver installed on top of Windows, in one folder. After a reinstall you put them back without looking for each one: copy the folder to a USB stick first.",
];
pub const DRIVERS_NONE: Both = ["Non c'è ancora una copia.", "There is no copy yet."];
pub const DRIVERS_THERE: Both = [
    "{count} driver, {size}, copiati il {date}",
    "{count} drivers, {size}, copied on {date}",
];
pub const DRIVERS_MAKE: Both = ["Copia i driver", "Copy the drivers"];
pub const DRIVERS_AGAIN: Both = ["Rifai la copia", "Copy again"];
pub const DRIVERS_OPEN: Both = ["Apri la cartella", "Open the folder"];
pub const DRIVERS_BACK: Both = ["Rimetti i driver", "Put the drivers back"];
pub const DRIVERS_REMOVE: Both = ["Elimina la copia", "Delete the copy"];
pub const DRIVERS_MADE: Both = ["Driver copiati", "Drivers copied"];
pub const DRIVERS_PUT: Both = [
    "Driver rimessi: Windows usa quelli della copia dove sono migliori",
    "Drivers put back: Windows uses the copied ones where they are better",
];
pub const DRIVERS_RESTART: Both = ["riavvia il PC per finire", "restart the PC to finish"];
pub const DRIVERS_REMOVED: Both = ["Copia dei driver eliminata", "Copy of the drivers deleted"];

pub const BACK: Both = [
    "Torna indietro, una modifica alla volta",
    "Go back, one change at a time",
];
pub const BACK_TEXT: Both = [
    "Le modifiche a Windows di cui l'app ha ancora il valore originale, dalla più recente. Se qualcosa non funziona più, annullale una per una e trova quale è stata.",
    "The changes to Windows the app still has the original value of, newest first. If something stopped working, undo them one by one and find which one it was.",
];
pub const BACK_NONE: Both = [
    "L'app non ha modifiche da annullare.",
    "The app has no changes to undo.",
];
pub const BACK_READING: Both = ["Leggo le modifiche…", "Reading the changes…"];
pub const BACK_START: Both = ["Trova quale è stata", "Find which one it was"];
pub const BACK_UNDO: Both = ["Annulla", "Undo"];
pub const BACK_MORE: Both = ["Mostra tutte ({count})", "Show all ({count})"];
pub const NO_DATE: Both = ["data non registrata", "date not recorded"];
pub const GUIDE_ASK: Both = ["Annullo questa?", "Undo this one?"];
pub const GUIDE_UNDO: Both = ["Annulla questa", "Undo this one"];
pub const GUIDE_SKIP: Both = ["Salta", "Skip"];
pub const GUIDE_STOP: Both = ["Esci", "Stop"];
pub const GUIDE_TRY: Both = [
    "Annullata: {name}. Prova il PC: il problema c'è ancora? Se il tweak chiede il riavvio, riavvia prima.",
    "Undone: {name}. Try the PC: is the problem still there? If the tweak asks for a restart, restart first.",
];
pub const GUIDE_FIXED: Both = ["È sparito, ho finito", "It is gone, done"];
pub const GUIDE_STILL: Both = ["C'è ancora, la prossima", "Still there, next one"];
pub const GUIDE_FIXED_DONE: Both = [
    "Trovata: la modifica era {name}. Resta annullata",
    "Found: the change was {name}. It stays undone",
];
pub const GUIDE_END: Both = [
    "Le modifiche sono finite. Se il problema resta, non viene da questa app: prova un punto di ripristino.",
    "There are no more changes. If the problem is still there, it doesn't come from this app: try a restore point.",
];

pub const IN_TWEAKS: Both = ["Tweak", "Tweaks"];
pub const IN_LOOK: Both = ["Personalizzazione", "Personalization"];
pub const IN_POWER: Both = ["Energia", "Power"];
pub const IN_SERVICES: Both = ["Servizi", "Services"];
pub const IN_TASKS: Both = ["Attività pianificate", "Scheduled tasks"];
pub const IN_LOGS: Both = ["Registri eventi", "Event logs"];
pub const IN_NETWORK: Both = ["Rete", "Network"];
pub const DNS: Both = ["Server DNS", "DNS servers"];
pub const SUPPLY: [Both; 2] = [["alimentatore", "plugged in"], ["batteria", "battery"]];

/// Another window of the app, or another program, asked the resident.
pub const ELSEWHERE_POINT: Both = ["punto di ripristino", "restore point"];
pub const ELSEWHERE_DRIVERS: Both = ["copia dei driver", "copy of the drivers"];
