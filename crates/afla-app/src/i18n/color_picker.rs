//! The words of the color picker.

use super::Both;

pub const OTHER: Both = ["Scegli un altro colore", "Pick another color"];
pub const LIGHT: Both = ["Colore della luce", "Color of the light"];
pub const TABLE: Both = ["Tavola dei colori", "Table of the colors"];
/// In the order of the bars.
pub const PARTS: [Both; 3] = [
    ["Tinta", "Hue"],
    ["Intensità", "Saturation"],
    ["Luminosità", "Lightness"],
];
pub const READY: Both = ["Dell'app", "The app's"];
pub const SAVED: Both = ["I tuoi colori", "Your colors"];
pub const KEEP: Both = [
    "Salva: lo ritrovi in ogni selettore",
    "Save: you find it in every picker",
];
pub const DROP: Both = [
    "Togli questo colore dai tuoi",
    "Remove this color from yours",
];
pub const CODE: Both = ["Codice HEX", "HEX code"];
pub const CLOSE: Both = ["Chiudi", "Close"];
/// "{ratio}" is the contrast, "{least}" what is needed.
pub const GOOD: Both = [
    "Contrasto {ratio}:1. Si vede bene su questo tema.",
    "Contrast {ratio}:1. It shows well on this theme.",
];
pub const BAD: Both = [
    "Contrasto {ratio}:1, ne serve almeno {least}:1. Pulsanti e icone si vedrebbero poco: resta il colore di prima.",
    "Contrast {ratio}:1, at least {least}:1 is needed. Buttons and icons would be hard to see: the color stays as it was.",
];
pub const NEAREST: Both = [
    "Usa il più simile che si vede",
    "Use the closest that shows",
];
