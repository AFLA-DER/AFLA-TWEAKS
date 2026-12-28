//! Texts of the Diagnostics page.

use super::Both;

pub const SUBTITLE: Both = [
    "Quanto è stabile il PC e cosa registra Windows: errori, avvisi e tutto il resto.",
    "How stable the PC is and what Windows records: errors, warnings and everything else.",
];
/// In the order of `DiagnosticsTab`.
pub const TABS: [Both; 3] = [
    ["Affidabilità", "Reliability"],
    ["Cosa è cambiato", "What changed"],
    ["Eventi", "Events"],
];
pub const REFRESH: Both = ["Aggiorna", "Refresh"];
pub const EXPORT: Both = ["Esporta", "Export"];
pub const EXPORTED: Both = ["Salvato in", "Saved to"];
pub const SEARCH_ONLINE: Both = ["Cerca online", "Search online"];
pub const COPY: Both = ["Copia", "Copy"];
pub const COPIED: Both = ["Copiato", "Copied"];

// Reliability.
pub const READING_HISTORY: Both = [
    "Leggo la cronologia di Windows: ci vogliono alcuni secondi…",
    "Reading Windows' history: it takes a few seconds…",
];
pub const NO_HISTORY: Both = [
    "Windows non ha ancora una cronologia di affidabilità.",
    "Windows has no reliability history yet.",
];
pub const INDEX: Both = ["Indice di stabilità", "Stability index"];
pub const INDEX_TEXT: Both = [
    "Da 1 a 10, calcolato da Windows. Scende a ogni errore e risale nei giorni senza problemi.",
    "From 1 to 10, calculated by Windows. It drops with each error and climbs on days without problems.",
];
pub const DAYS: Both = ["giorni", "days"];
pub const CHART_HINT: Both = [
    "Sotto ogni giorno, un punto rosso segna gli errori e uno giallo gli avvisi. Clicca su un giorno per vedere cosa è successo.",
    "Under each day, a red dot marks errors and a yellow one warnings. Click a day to see what happened.",
];
/// In the order of `Kind::ALL`.
pub const KINDS: [Both; 5] = [
    ["Errori dei programmi", "Program failures"],
    ["Errori di Windows", "Windows failures"],
    ["Altri errori", "Other failures"],
    ["Avvisi", "Warnings"],
    ["Informazioni", "Information"],
];
pub const WORST: Both = ["Si chiudono più spesso:", "Fail most often:"];
pub const WHOLE_PERIOD: Both = ["Tutto il periodo", "The whole period"];
pub const NOTHING: Both = [
    "Nessun problema e nessuna novità.",
    "No problems and nothing new.",
];
pub const HISTORY_SEARCH: Both = [
    "Cerca un programma o un errore",
    "Search for a program or an error",
];
pub const NOTHING_FILTERED: Both = [
    "Niente con questi filtri. Accendi altri tipi o cancella la ricerca.",
    "Nothing with these filters. Turn on other types or clear the search.",
];

// What changed.
pub const CHANGES_TEXT: Both = [
    "Programmi, driver e aggiornamenti giorno per giorno, accanto agli errori. Se un problema è nato in un certo giorno, guarda cosa è cambiato poco prima.",
    "Programs, drivers and updates day by day, next to the errors. If a problem started on a certain day, look at what changed just before.",
];
pub const NO_CHANGES: Both = [
    "Nessun cambiamento con queste scelte. Prova un periodo più lungo o accendi altri tipi.",
    "No changes with these choices. Try a longer period or turn on other types.",
];
/// In the order of `Change::group`.
pub const CHANGE_GROUPS: [Both; 4] = [
    ["Programmi", "Programs"],
    ["Aggiornamenti", "Updates"],
    ["Driver", "Drivers"],
    ["Errori", "Errors"],
];
/// In the order of `Change`.
pub const CHANGE_NAMES: [Both; 6] = [
    ["Installato", "Installed"],
    ["Rimosso", "Removed"],
    ["Aggiornato", "Updated"],
    ["Driver installato", "Driver installed"],
    ["Non riuscito", "Didn't work"],
    ["Errore", "Error"],
];
pub const CHANGE_COUNT: [Both; 2] = [["cambiamento", "change"], ["cambiamenti", "changes"]];
pub const ERROR_COUNT: [Both; 2] = [["errore", "error"], ["errori", "errors"]];
pub const TIMES: Both = ["{n} volte", "{n} times"];
pub const FROM_LIST: Both = [
    "Lo dice l'elenco dei programmi installati di Windows, che segna solo il giorno dell'ultima installazione o dell'ultimo aggiornamento.",
    "Windows' list of installed programs says it, and it only keeps the day of the last installation or update.",
];

// Events.
/// In the order of `LogChoice::ALL`.
pub const LOGS: [Both; 5] = [
    ["Principali", "Main"],
    ["Sistema", "System"],
    ["Applicazioni", "Applications"],
    ["Installazione", "Setup"],
    ["Sicurezza", "Security"],
];
pub const OTHER_LOGS: Both = ["Altri registri", "Other logs"];
pub const OPEN_FILE: Both = ["Apri file .evtx", "Open .evtx file"];
pub const PROPERTIES: Both = ["Proprietà", "Properties"];
/// In the order of `LEVELS`.
pub const LEVELS: [Both; 5] = [
    ["Critico", "Critical"],
    ["Errore", "Error"],
    ["Avviso", "Warning"],
    ["Informazioni", "Information"],
    ["Dettagliato", "Verbose"],
];
/// In the order of `Period::ALL`.
pub const PERIODS: [Both; 5] = [
    ["1 ora", "1 hour"],
    ["24 ore", "24 hours"],
    ["7 giorni", "7 days"],
    ["30 giorni", "30 days"],
    ["Sempre", "Always"],
];
pub const SEARCH: Both = [
    "Cerca per origine, numero o testo",
    "Search by source, number or text",
];
pub const IDS: Both = [
    "Numeri: 41, 1000-1002, -7036",
    "Numbers: 41, 1000-1002, -7036",
];
pub const WRONG_IDS: Both = [
    "Scrivi i numeri separati da virgole, per esempio 41, 1000-1002. Con il meno davanti escludi un numero.",
    "Write numbers separated by commas, for example 41, 1000-1002. A minus in front leaves a number out.",
];
pub const GROUPED: Both = ["Raggruppa uguali", "Group identical"];
pub const SAVE_VIEW: Both = ["Salva vista", "Save view"];
pub const FORGET: Both = ["Togli questa vista", "Remove this view"];
pub const VIEW_NAME: Both = ["Nome della vista", "View name"];
pub const VIEW_TEXT: Both = [
    "Salva il registro, i livelli, il periodo e i numeri scelti adesso, per ritrovarli con un clic.",
    "Saves the log, levels, period and numbers chosen now, to find them again with a click.",
];
pub const SAVE: Both = ["Salva", "Save"];
pub const READING: Both = ["Leggo gli eventi…", "Reading the events…"];
pub const EMPTY: Both = [
    "Nessun evento con questi filtri. Se cerchi altro, allarga il periodo o i livelli.",
    "No events with these filters. If you are looking for more, widen the period or the levels.",
];
pub const SECURITY_PRO: Both = [
    "Il registro Sicurezza lo leggono solo gli amministratori: passa alla modalità Pro per vederlo.",
    "Only administrators can read the Security log: switch to Pro mode to see it.",
];
pub const EMPTY_SECURITY: Both = [
    "Nessun evento con questi filtri. In questo registro quasi tutto è di livello Informazioni: accendilo per vederlo.",
    "No events with these filters. In this log almost everything is at the Information level: turn it on to see it.",
];
pub const FOUND: Both = ["eventi", "events"];
pub const NEWEST: Both = [
    "Sono i più recenti: ce ne sono altri.",
    "These are the newest: there are more.",
];
pub const MORE: Both = ["Carica altri", "Load more"];
/// Level, event, number, date.
pub const COLUMNS: [Both; 4] = [
    ["Livello", "Level"],
    ["Evento", "Event"],
    ["Numero", "Number"],
    ["Data", "Date"],
];
pub const MEANING: Both = ["Cosa significa", "What it means"];
pub const DETAILS: Both = ["Dettagli", "Details"];
pub const XML: Both = ["XML", "XML"];
pub const PREVIOUS: Both = ["Evento più recente", "Newer event"];
pub const NEXT: Both = ["Evento più vecchio", "Older event"];
pub const NO_MESSAGE: Both = [
    "Il programma non ha lasciato un testo per questo evento.",
    "The program left no text for this event.",
];
pub const LOG: Both = ["Registro", "Log"];
pub const WHEN: Both = ["Data", "Date"];
pub const RECORD: Both = ["Posizione nel registro", "Record number"];
pub const USER: Both = ["Utente", "User"];
pub const COMPUTER: Both = ["Computer", "Computer"];
pub const TASK: Both = ["Categoria", "Task category"];
pub const OPCODE: Both = ["Codice operativo", "Opcode"];
pub const KEYWORDS: Both = ["Parole chiave", "Keywords"];
pub const PROCESS: Both = ["Processo e thread", "Process and thread"];

// The other logs and a log's properties.
pub const LOGS_SEARCH: Both = ["Cerca un registro", "Search for a log"];
pub const ONLY_FULL: Both = ["Solo quelli con eventi", "Only those with events"];
pub const READING_LOGS: Both = ["Leggo i registri…", "Reading the logs…"];
pub const OFF: Both = ["Spento", "Off"];
pub const LOG_ON: Both = ["Registro acceso", "Log on"];
pub const LOG_ON_TEXT: Both = [
    "Spento, Windows non ci scrive più nulla.",
    "Off, Windows writes nothing more in it.",
];
pub const LOG_STAYS: Both = [
    "È un registro principale di Windows: resta sempre acceso.",
    "It is one of Windows' main logs: it always stays on.",
];
pub const MAX_SIZE: Both = ["Dimensione massima", "Maximum size"];
pub const MAX_SIZE_TEXT: Both = [
    "Raggiunta questa, i nuovi eventi prendono il posto dei più vecchi.",
    "Once reached, new events take the place of the oldest.",
];
pub const SIZE_NOW: Both = ["Adesso", "Now"];
pub const CLEAR: Both = ["Svuota registro", "Clear log"];
pub const CLEAR_TITLE: Both = ["Svuotare questo registro?", "Clear this log?"];
pub const CLEAR_TEXT: Both = [
    "Tutti gli eventi di \"{name}\" spariscono da Windows. Prima l'app ne salva una copia, che puoi riaprire da qui con \"Apri file .evtx\". Gli eventi non tornano nel registro.",
    "Every event of \"{name}\" disappears from Windows. The app saves a copy first, which you can open here with \"Open .evtx file\". The events don't go back into the log.",
];
pub const RESTORE: Both = ["Rimetti com'era", "Put it back"];
pub const CLEARED: Both = [
    "Registro svuotato. La copia è in",
    "Log cleared. The copy is in",
];
pub const CHANGED: Both = ["Registro modificato", "Log changed"];
pub const PRO_ONLY: Both = [
    "Svuotare un registro e cambiarne le proprietà si fa in modalità Pro.",
    "Clearing a log and changing its properties is done in Pro mode.",
];
pub const ONLY_READ: Both = [
    "Il registro Sicurezza dice chi ha fatto cosa sul PC: l'app lo legge e basta.",
    "The Security log says who did what on the PC: the app only reads it.",
];
pub const ELSEWHERE: Both = ["Registro eventi modificato", "Event log changed"];

/// What the most common events mean and what to do, in plain words.
pub fn meaning(source: &str, id: u32) -> Option<Both> {
    Some(match (source, id) {
        ("Microsoft-Windows-Kernel-Power", 41) => [
            "Il PC si è riavviato senza spegnersi bene: blocco, corrente mancata o tasto di accensione tenuto premuto. Se capita spesso, controlla temperature, alimentatore e memoria.",
            "The PC restarted without shutting down properly: a freeze, a power cut or the power button held down. If it happens often, check temperatures, power supply and memory.",
        ],
        ("EventLog", 6008) => [
            "Lo spegnimento precedente non era previsto. Di solito va insieme a un evento Kernel-Power 41.",
            "The previous shutdown was unexpected. It usually comes with a Kernel-Power 41 event.",
        ],
        ("Microsoft-Windows-WER-SystemErrorReporting", 1001) => [
            "Schermata blu: Windows si è fermato per proteggersi. Il codice nel testo dice il motivo; spesso è un driver.",
            "Blue screen: Windows stopped to protect itself. The code in the text says why; it is often a driver.",
        ],
        ("Application Error", 1000) => [
            "Un programma si è chiuso per un errore. Se è sempre lo stesso, aggiornalo o reinstallalo.",
            "A program closed because of an error. If it is always the same one, update or reinstall it.",
        ],
        ("Application Hang", 1002) => [
            "Un programma non rispondeva più ed è stato chiuso.",
            "A program stopped responding and was closed.",
        ],
        ("Microsoft-Windows-DistributedCOM", 10016) => [
            "Un componente di Windows ha chiesto un permesso che non ha. È comune e innocuo: puoi ignorarlo.",
            "A Windows component asked for a permission it doesn't have. It is common and harmless: you can ignore it.",
        ],
        ("Service Control Manager", 7000 | 7009 | 7011) => [
            "Un servizio non è partito o non ha risposto in tempo. Conta solo se manca qualcosa che usi.",
            "A service didn't start or didn't answer in time. It matters only if something you use is missing.",
        ],
        ("Service Control Manager", 7031 | 7034) => [
            "Un servizio si è chiuso all'improvviso. Se è di un programma, prova ad aggiornarlo.",
            "A service closed unexpectedly. If it belongs to a program, try updating it.",
        ],
        ("disk", 7 | 51 | 153) | ("Ntfs" | "Microsoft-Windows-Ntfs", 55) => [
            "Windows ha avuto problemi a leggere o scrivere su un disco. Fai subito una copia dei file importanti e controlla il disco.",
            "Windows had trouble reading or writing a drive. Back up important files now and check the drive.",
        ],
        ("Display" | "nvlddmkm" | "amdkmdag", 4101 | 14 | 13 | 153) => [
            "Il driver della scheda video si è bloccato e si è ripreso. Se capita spesso, aggiorna il driver, togli l'overclock e controlla le temperature.",
            "The graphics driver stopped and recovered. If it happens often, update the driver, remove overclocks and check temperatures.",
        ],
        ("Microsoft-Windows-WHEA-Logger", 1 | 17 | 18 | 19 | 46 | 47) => [
            "Un componente ha segnalato un errore hardware. Se è raro ed è stato corretto non serve fare nulla; se si ripete, controlla temperature, overclock e memoria.",
            "A component reported a hardware error. If it is rare and was corrected there is nothing to do; if it repeats, check temperatures, overclocks and memory.",
        ],
        ("Microsoft-Windows-WindowsUpdateClient", 20) => [
            "Un aggiornamento non si è installato. Windows riprova da solo; se continua, prova le Riparazioni.",
            "An update didn't install. Windows tries again by itself; if it goes on, try Repairs.",
        ],
        ("Microsoft-Windows-DNS-Client", 1014) => [
            "Il server DNS non ha risposto in tempo. Se capita spesso, provane un altro dalla pagina Rete.",
            "The DNS server didn't answer in time. If it happens often, try another one from the Network page.",
        ],
        _ => return None,
    })
}
