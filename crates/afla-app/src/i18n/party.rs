//! Texts of the New Year theme.

use super::Both;

pub const THEME: Both = ["Tema di Capodanno", "New Year theme"];
pub const THEME_TEXT: Both = [
    "Si aggiunge a Scuro, OLED e Chiaro: fuochi d'artificio, una città con una finestra accesa per ogni tweak attivo e il conto alla rovescia. Quando lo spegni, l'app torna com'era.",
    "Goes on top of Dark, OLED and Light: fireworks, a city with a lit window for each active tweak, and the countdown. Turn it off and the app is as it was.",
];
pub const FLASHES: Both = ["Lampi dei fuochi", "Firework flashes"];
pub const FLASHES_TEXT: Both = [
    "Lampi e luci che lampeggiano possono dare fastidio o causare crisi a chi è fotosensibile. Se li spegni restano le scintille.",
    "Flashes and flashing lights can cause discomfort or seizures in photosensitive people. Turn them off and the sparks stay.",
];
pub const WARN: Both = [
    "Il tema ha luci che lampeggiano",
    "The theme has flashing lights",
];
pub const WARN_TEXT: Both = [
    "I lampi dei fuochi possono dare fastidio o causare una crisi epilettica a chi è fotosensibile. L'app non ne mostra mai più di tre al secondo.",
    "The flashes of the fireworks can cause discomfort or an epileptic seizure in photosensitive people. The app never shows more than three a second.",
];
pub const WARN_LATER: Both = [
    "Puoi cambiare idea quando vuoi in Impostazioni › Aspetto. Per fermare ogni movimento, metti le Animazioni su Spente.",
    "You can change your mind at any time in Settings › Appearance. To stop all movement, set Animations to Off.",
];
pub const WITHOUT: Both = ["Senza lampi", "Without flashes"];
pub const TURN_ON: Both = ["Accendi il tema", "Turn the theme on"];

/// The offer on the Home, in the days around the new year.
pub const OFFER: Both = ["C'è il tema di Capodanno", "There is a New Year theme"];
pub const TRY: Both = ["Provalo", "Try it"];
pub const NO_THANKS: Both = ["Non mostrarlo più", "Don't show it again"];

/// Days, after their number.
pub const DAY: Both = ["g", "d"];
pub const OPEN_COUNTDOWN: Both = ["Apri il conto alla rovescia", "Open the countdown"];
/// The notice of the countdown.
pub const PRESS_ESC: Both = [
    "Premi Esc per tornare all'app",
    "Press Esc to go back to the app",
];
pub const GOES_ON: Both = [
    "Il conto continua, con tutte le animazioni, anche mentre usi un'altra finestra o un altro schermo.",
    "The countdown goes on, with all its animations, also while you use another window or another screen.",
];
/// Before the time left, on the Home.
pub const LEFT_FOR: Both = ["Al {year} mancano", "Left until {year}"];
pub const OPEN: Both = ["Apri", "Open"];
/// Of the city: "{n}".
pub const WINDOWS: Both = [
    "{n} finestre accese nella città: una per ogni tweak attivo",
    "{n} lit windows in the city: one for each active tweak",
];
pub const ONE_WINDOW: Both = [
    "1 finestra accesa nella città: una per ogni tweak attivo",
    "1 lit window in the city: one for each active tweak",
];
/// "{year}".
pub const HAPPY: Both = ["Buon {year}", "Happy {year}"];
pub const AGAIN: Both = ["Rivedi la mezzanotte", "See midnight again"];

/// Under the digits of the countdown: days, hours, minutes, seconds.
pub const UNITS: [Both; 4] = [
    ["GIORNI", "DAYS"],
    ["ORE", "HOURS"],
    ["MINUTI", "MINUTES"],
    ["SECONDI", "SECONDS"],
];
/// "{year}".
pub const LEFT_TO: Both = ["MANCANO AL {year}", "LEFT UNTIL {year}"];
/// Written by the fireworks at midnight, in two lines.
pub const WISH: Both = ["BUON ANNO", "HAPPY NEW YEAR"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_name_the_year() {
        for [it, en] in [LEFT_FOR, HAPPY, LEFT_TO] {
            assert!(it.contains("{year}") && en.contains("{year}"));
        }
    }

    #[test]
    fn the_fireworks_can_write_the_wish() {
        for wish in WISH {
            assert!(afla_core::party::letters::written(wish).is_some());
        }
    }
}
