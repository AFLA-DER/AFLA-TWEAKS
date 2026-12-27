//! Texts of the Downloads page and of its options.

use super::Both;

pub const SUBTITLE: Both = [
    "I programmi che l'app scarica, uno alla volta: ordine, velocità e pausa.",
    "The programs the app downloads, one at a time: order, speed and pause.",
];
pub const QUEUE: Both = ["Coda", "Queue"];
pub const QUEUE_TEXT: Both = [
    "WinGet installa un programma alla volta. Quelli in attesa partono dall'alto in basso.",
    "WinGet installs one program at a time. Those waiting start from top to bottom.",
];
pub const PAUSED: Both = ["In pausa", "Paused"];
pub const PAUSED_TEXT: Both = [
    "Quello già iniziato arriva in fondo, gli altri aspettano che tu riprenda.",
    "The one already started goes on to the end, the others wait until you resume.",
];
pub const PAUSE: Both = ["Metti in pausa", "Pause"];
pub const RESUME: Both = ["Riprendi", "Resume"];
pub const EMPTY: Both = ["Niente in coda", "Nothing in the queue"];
pub const EMPTY_TEXT: Both = [
    "I programmi che installi o aggiorni da Programmi compaiono qui.",
    "The programs you install or update from Programs show up here.",
];
pub const OPEN_PROGRAMS: Both = ["Apri Programmi", "Open Programs"];
pub const EARLIER: Both = ["Sposta prima", "Move up"];
pub const LATER: Both = ["Sposta dopo", "Move down"];
pub const REMOVE: Both = ["Togli dalla coda", "Remove from the queue"];
pub const CANCEL: Both = ["Annulla il download", "Cancel the download"];
pub const FINISHED: Both = ["Finiti", "Finished"];
pub const FINISHED_TEXT: Both = [
    "Da quando l'app è aperta. L'elenco completo resta nella pagina Log, che si vede in Pro.",
    "Since the app was opened. The full list stays in the Logs page, shown in Pro.",
];
pub const CLEAR: Both = ["Svuota l'elenco", "Clear the list"];
pub const RETRY: Both = ["Riprova", "Try again"];
pub const APPLY: Both = ["Applica", "Apply"];
pub const SPEED_SAVED: Both = [
    "Limite di velocità dei download aggiornato",
    "Download speed limit updated",
];
pub const SPEED_PRO: Both = [
    "Il limite di velocità cambia un'impostazione di Windows e chiede l'amministratore: è in modalità Pro.",
    "The speed limit changes a Windows setting and needs an administrator: it is in Pro mode.",
];
/// Done from another window of the app.
pub const UNINSTALLED: Both = ["Programma disinstallato", "Program uninstalled"];
/// Why a program did not go: Windows asked, the user said no.
pub const NOT_ALLOWED: Both = [
    "senza il permesso di amministratore non si può disinstallare",
    "it can't be uninstalled without the administrator's permission",
];
pub const CANCELLED: Both = ["{name}: download annullato", "{name}: download cancelled"];
pub const OPEN_PAGE: Both = ["Apri Download", "Open Downloads"];
pub const OPEN: Both = ["Apri", "Open"];

pub const KIND: [Both; 3] = [
    ["Installazione", "Install"],
    ["Aggiornamento", "Update"],
    ["Disinstallazione", "Uninstall"],
];

pub const UPDATES_ROW: Both = [
    "Aggiornamenti automatici dei programmi",
    "Automatic program updates",
];
pub const UPDATES_ROW_TEXT: Both = [
    "Quando cercarli, se installarli da soli e quali programmi lasciare fuori.",
    "When to check, whether to install them alone and which programs to leave out.",
];
pub const ICONS_ROW: Both = ["Icone dei programmi", "Program icons"];
pub const TERMS_ROW: Both = ["Condizioni di WinGet", "WinGet terms"];
pub const TERMS_ACCEPTED: Both = [
    "Le hai accettate: l'app non le chiede più prima di installare.",
    "You accepted them: the app no longer asks before installing.",
];
pub const TERMS_ASKED: Both = [
    "L'app le chiede prima della prima installazione.",
    "The app asks for them before the first installation.",
];
pub const TERMS_RESET: Both = ["Chiedi di nuovo", "Ask again"];
