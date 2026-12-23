//! Disk space: styles, what is shown and the preview.

use super::Both;

/// In the order of `StorageStyle`.
pub const STYLES: [Both; 4] = [
    ["Dettagli", "Details"],
    ["Icone", "Icons"],
    ["Icone grandi", "Large icons"],
    ["Mappa", "Map"],
];
pub const SHOW: Both = ["Mostra", "Show"];
/// Endings, hidden files, files of Windows.
pub const SHOWN: [Both; 3] = [
    ["Estensioni dei nomi", "File name extensions"],
    ["File nascosti", "Hidden files"],
    ["File di sistema protetti", "Protected system files"],
];
pub const VISIBLE: [Both; 2] = [["No", "No"], ["Sì", "Yes"]];
pub const PREVIEW: Both = ["Anteprima", "Preview"];
pub const FULL: Both = ["Vista piena (F11)", "Full view (F11)"];
pub const LEAVE_FULL: Both = ["Esci dalla vista piena (F11)", "Leave full view (F11)"];
/// "N hidden", in the line at the bottom.
pub const HIDDEN: Both = ["nascosti dalla vista", "hidden from view"];
/// "N more", the last block of the map.
pub const MORE: Both = ["Altri", "More:"];
pub const MAP_EMPTY: Both = [
    "Qui niente occupa spazio, o la misura non è ancora arrivata.",
    "Nothing takes space here, or the measure isn't there yet.",
];
pub const PICK_ONE: Both = [
    "Scegli un file per vederne l'anteprima.",
    "Choose a file to preview it.",
];
pub const NO_PREVIEW: Both = [
    "Per questo file non c'è un'anteprima.",
    "There is no preview for this file.",
];
pub const IN_CLOUD: Both = [
    "Il contenuto è solo nel cloud: l'app non lo scarica per l'anteprima.",
    "Its content is only in the cloud: the app doesn't download it for a preview.",
];
pub const LOADING: Both = ["Preparo l'anteprima...", "Preparing the preview..."];
