//! Texts of the uninstall question about programs still open.

use super::Both;

pub const STILL_OPEN: Both = [
    "Ancora in esecuzione: {names}. Salva prima il tuo lavoro: quello che non si chiude da solo in 8 secondi viene terminato.",
    "Still running: {names}. Save your work first: whatever doesn't close by itself in 8 seconds is ended.",
];
pub const STUCK: Both = [
    "Non si chiude da qui: {names}. Chiudilo tu, anche dall'icona vicino all'orologio. Se disinstalli lo stesso, possono restare dei file.",
    "Can't be closed from here: {names}. Close it yourself, also from its icon near the clock. If you uninstall anyway, some files may stay behind.",
];
/// Windows doesn't say where they are.
pub const CANT_TELL: Both = [
    "Windows non dice dove si trova: {names}. Se è aperto, chiudilo tu prima di continuare.",
    "Windows doesn't say where it is: {names}. If it is open, close it yourself before going on.",
];
/// In the traces window, under a program that is gone.
pub const SHORTCUTS_GONE: Both = [
    "Collegamenti tolti da desktop, Start e barra delle applicazioni: {count}",
    "Shortcuts removed from the desktop, Start and the taskbar: {count}",
];
/// In the log.
pub const SHORTCUTS_LOG: Both = [
    "{name}: collegamenti tolti, {count}",
    "{name}: shortcuts removed, {count}",
];
pub const SHORTCUTS_KEPT_LOG: Both = [
    "{name}: non è stato possibile togliere questi collegamenti: {links}",
    "{name}: these shortcuts could not be removed: {links}",
];
/// Closes the open programs and stays on the question.
pub const CLOSE_NOW: Both = ["Chiudi ora", "Close now"];
pub const CLOSE_AND_GO: Both = ["Chiudi e disinstalla", "Close and uninstall"];
pub const CLOSING: Both = ["Chiusura in corso…", "Closing…"];
/// AFLA TWEAKS among the chosen programs.
pub const OWN_LAST: Both = [
    "AFLA TWEAKS va per ultima: finite le altre app e le loro tracce, si apre la sua finestra di disinstallazione.",
    "AFLA TWEAKS goes last: once the other apps and their traces are done, its own uninstall window opens.",
];
pub const LAST: Both = ["Per ultima, dopo le altre", "Last, after the others"];
pub const OWN_MISSING: Both = [
    "Non trovo il programma di disinstallazione di AFLA TWEAKS. Puoi toglierla da Impostazioni di Windows › App.",
    "Can't find AFLA TWEAKS' uninstaller. You can remove it from Windows Settings › Apps.",
];
pub const IN_STEAM: Both = [
    "Conferma nella finestra di Steam",
    "Confirm in Steam's window",
];
pub const SKIPPED: Both = ["Saltato", "Skipped"];
pub const SKIP: Both = ["Salta e continua", "Skip and go on"];
pub const SKIP_TIP: Both = [
    "Passa al programma dopo. La finestra di disinstallazione di questo, se è aperta, resta aperta.",
    "Goes on to the next program. This one's uninstall window, if open, stays open.",
];
pub const SKIPPED_LOG: Both = [
    "{name}: disinstallazione saltata",
    "{name}: uninstall skipped",
];
pub const STEAM_LATE: Both = [
    "Steam non l'ha tolto entro 5 minuti",
    "Steam did not remove it within 5 minutes",
];
