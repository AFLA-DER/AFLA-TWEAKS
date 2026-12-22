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
/// Closes the open programs and stays on the question.
pub const CLOSE_NOW: Both = ["Chiudi ora", "Close now"];
pub const CLOSE_AND_GO: Both = ["Chiudi e disinstalla", "Close and uninstall"];
pub const CLOSING: Both = ["Chiusura in corso…", "Closing…"];
