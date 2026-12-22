//! Texts of the Personalization page.

use super::Both;

pub const SUBTITLE: Both = [
    "Lo sfondo, il rettangolo di selezione, i file e gli effetti di Windows. Ogni modifica si annulla da qui.",
    "The background, the selection rectangle, files and Windows' effects. Every change can be undone here.",
];
pub const READING: Both = ["Leggo l'aspetto di Windows…", "Reading Windows' looks…"];
pub const RESTORE: Both = ["Rimetti com'era", "Put it back"];
pub const RESTORED: Both = ["Rimesso com'era", "Put back as it was"];
pub const NOT_READ: Both = [
    "Windows non fa leggere questa voce",
    "Windows doesn't let this be read",
];

pub const BACKGROUND: Both = ["Sfondo del desktop", "Desktop background"];
pub const SCREEN: Both = ["Schermo", "Screen"];
pub const NO_PICTURE: Both = ["Solo il colore", "Only the color"];
pub const CHOOSE: Both = ["Scegli immagine", "Choose picture"];
pub const CHOOSE_ALL: Both = ["Immagine per tutti gli schermi", "Picture for every screen"];
pub const REMOVE: Both = ["Togli", "Remove"];
pub const FIT: Both = ["Adattamento", "Fit"];
/// In the order of `Fit::ALL`.
pub const FITS: [Both; 6] = [
    ["Riempi", "Fill"],
    ["Adatta", "Fit"],
    ["Estendi", "Stretch"],
    ["Affianca", "Tile"],
    ["Centra", "Center"],
    ["Su più schermi", "Span"],
];
pub const BEHIND: Both = [
    "Colore dietro l'immagine, o al suo posto",
    "Color behind the picture, or in its place",
];
pub const SLIDESHOW: Both = [
    "Adesso Windows cambia lo sfondo da solo. Se scegli un'immagine si ferma: per riaverlo lo riattivi dalle impostazioni di Windows.",
    "Windows changes the background by itself now. If you choose a picture it stops: turn it on again in Windows' settings.",
];
pub const LIVE: Both = [
    "Con un programma di sfondi animati aperto, lo sfondo che vedi è il suo.",
    "With a live wallpaper program open, the background you see is its own.",
];
pub const PICTURE_DONE: Both = ["Sfondo cambiato", "Background changed"];

pub const SELECTION: Both = ["Rettangolo di selezione", "Selection rectangle"];
pub const SELECTION_TEXT: Both = [
    "Quello che disegni trascinando il mouse sul desktop e nelle cartelle. Gli stessi colori valgono per il testo selezionato e per alcuni link. Alcuni programmi li vedono solo dopo un nuovo accesso a Windows.",
    "The one you draw by dragging the mouse on the desktop and in folders. The same colors apply to selected text and some links. Some programs see them only after you sign in again.",
];
/// In the order of `Part::BOTH`.
pub const PARTS: [Both; 2] = [
    [
        "Interno, per esempio #C8001E",
        "Inside, for example #C8001E",
    ],
    ["Bordo", "Border"],
];
pub const ENTER: Both = ["Premi Invio per applicarlo.", "Press Enter to apply it."];
pub const TOO_LIGHT: Both = [
    "Con un colore così chiaro il testo bianco selezionato si legge male.",
    "With such a light color, selected white text is hard to read.",
];
pub const SELECTION_DONE: Both = ["Rettangolo di selezione", "Selection rectangle"];
pub const SELECTION_WINDOWS: Both = ["Colori di Windows", "Windows' own colors"];

pub const WINDOWS: Both = ["Aspetto di Windows", "Windows' look"];
pub const FILES: Both = ["File ed Esplora file", "Files and File Explorer"];
pub const PERFORMANCE: Both = ["Opzioni prestazioni", "Performance options"];
pub const PERFORMANCE_TEXT: Both = [
    "Gli effetti grafici di Windows. Con quelli consigliati restano solo le anteprime, il contenuto delle finestre mentre le trascini, i caratteri smussati e il rettangolo di selezione trasparente.",
    "Windows' visual effects. With the suggested ones only thumbnails, window contents while dragging, smooth fonts and the translucent selection rectangle stay on.",
];
pub const SUGGESTED: Both = ["Usa i consigliati", "Use the suggested ones"];
pub const SUGGESTED_NOW: Both = ["Già come consigliato", "Already as suggested"];
pub const SUGGESTED_DONE: Both = ["Effetti consigliati applicati", "Suggested effects applied"];
pub const PRO_ONLY: Both = ["Si cambia in modalità Pro.", "Changed in Pro mode."];
pub const WINDOWS_SETTINGS: Both = [
    "Temi, colore principale e schermata di blocco si cambiano dalle impostazioni di Windows.",
    "Themes, the accent color and the lock screen are changed in Windows' settings.",
];
pub const OPEN_WINDOWS: Both = ["Apri le impostazioni", "Open settings"];

/// The title of a switch and what it does (empty: the title says it all).
pub fn switch(key: &str) -> [Both; 2] {
    match key {
        "dark_apps" => [["App scure", "Dark apps"], ["", ""]],
        "dark_windows" => [
            ["Windows scuro", "Dark Windows"],
            [
                "Barra delle applicazioni, Start e notifiche.",
                "Taskbar, Start and notifications.",
            ],
        ],
        "transparency" => [["Trasparenza", "Transparency"], ["", ""]],
        "accent_taskbar" => [
            [
                "Colore principale su Start e barra",
                "Accent color on Start and taskbar",
            ],
            ["Solo con Windows scuro.", "Only with dark Windows."],
        ],
        "accent_titles" => [
            [
                "Colore principale sulle finestre",
                "Accent color on windows",
            ],
            ["Barra del titolo e bordi.", "Title bar and borders."],
        ],
        "taskbar_center" => [
            ["Icone della barra al centro", "Taskbar icons in the center"],
            ["Spento: a sinistra.", "Off: on the left."],
        ],
        "task_view" => [
            ["Pulsante Visualizzazione attività", "Task view button"],
            ["", ""],
        ],
        "seconds" => [["Secondi nell'orologio", "Seconds in the clock"], ["", ""]],
        "extensions" => [
            ["Mostra le estensioni dei file", "Show file extensions"],
            [
                "Per esempio .exe e .pdf: riconosci meglio i file pericolosi.",
                "For example .exe and .pdf: dangerous files are easier to spot.",
            ],
        ],
        "hidden_files" => [["Mostra i file nascosti", "Show hidden files"], ["", ""]],
        "system_files" => [
            [
                "Mostra i file protetti di sistema",
                "Show protected system files",
            ],
            [
                "Meglio di no: cancellarne uno può bloccare Windows.",
                "Better not: deleting one can break Windows.",
            ],
        ],
        "check_boxes" => [
            [
                "Caselle per selezionare i file",
                "Check boxes to select files",
            ],
            ["", ""],
        ],
        "compact" => [
            ["Righe più vicine", "Rows closer together"],
            ["La visualizzazione compatta.", "The compact view."],
        ],
        "this_pc" => [
            [
                "Apri Esplora file su Questo PC",
                "Open File Explorer to This PC",
            ],
            ["Spento: sulla pagina Home.", "Off: to the Home page."],
        ],
        "status_bar" => [
            ["Barra di stato", "Status bar"],
            [
                "Quanti file ci sono e quanto pesano.",
                "How many files there are and their size.",
            ],
        ],
        "shortcut_arrow" => [
            ["Freccia sui collegamenti", "Arrow on shortcuts"],
            [
                "Meglio lasciarla: senza, un collegamento sembra il file vero.",
                "Better kept: without it, a shortcut looks like the real file.",
            ],
        ],
        "controls" => [
            [
                "Animazioni di controlli ed elementi nelle finestre",
                "Animate controls and elements inside windows",
            ],
            ["", ""],
        ],
        "minimize" => [
            [
                "Animazione delle finestre ridotte a icona e ingrandite",
                "Animate windows when minimizing and maximizing",
            ],
            ["", ""],
        ],
        "taskbar" => [
            [
                "Animazioni della barra delle applicazioni",
                "Animations in the taskbar",
            ],
            ["", ""],
        ],
        "peek" => [
            ["Anteprima del desktop (Peek)", "Desktop preview (Peek)"],
            ["", ""],
        ],
        "menus" => [
            ["Dissolvenza o scorrimento dei menu", "Fade or slide menus"],
            ["", ""],
        ],
        "tooltips" => [
            [
                "Dissolvenza o scorrimento dei suggerimenti",
                "Fade or slide tooltips",
            ],
            ["", ""],
        ],
        "selection_fade" => [
            [
                "Dissolvenza della voce di menu dopo il clic",
                "Fade out menu items after clicking",
            ],
            ["", ""],
        ],
        "saved_previews" => [
            [
                "Salva le anteprime della barra delle applicazioni",
                "Save taskbar thumbnail previews",
            ],
            ["", ""],
        ],
        "pointer_shadow" => [
            [
                "Ombra sotto il puntatore del mouse",
                "Shadow under the mouse pointer",
            ],
            ["", ""],
        ],
        "window_shadows" => [
            ["Ombra sotto le finestre", "Shadows under windows"],
            ["", ""],
        ],
        "thumbnails" => [
            ["Anteprime anziché icone", "Thumbnails instead of icons"],
            ["", ""],
        ],
        "translucent_selection" => [
            [
                "Rettangolo di selezione semitrasparente",
                "Translucent selection rectangle",
            ],
            ["", ""],
        ],
        "dragging" => [
            [
                "Contenuto della finestra mentre la trascini",
                "Window contents while dragging",
            ],
            ["", ""],
        ],
        "combo_boxes" => [
            [
                "Scorrimento delle caselle combinate",
                "Slide open combo boxes",
            ],
            ["", ""],
        ],
        "font_smoothing" => [
            [
                "Caratteri dello schermo smussati",
                "Smooth edges of screen fonts",
            ],
            ["", ""],
        ],
        "list_boxes" => [
            [
                "Scorrimento uniforme delle caselle di riepilogo",
                "Smooth-scroll list boxes",
            ],
            ["", ""],
        ],
        "label_shadows" => [
            [
                "Ombra sotto i nomi delle icone del desktop",
                "Shadows under desktop icon names",
            ],
            ["", ""],
        ],
        _ => [["", ""], ["", ""]],
    }
}

#[cfg(test)]
mod tests {
    use afla_core::look::{FILES, PERFORMANCE, WINDOWS};

    #[test]
    fn every_switch_has_a_title() {
        for switch in WINDOWS.iter().chain(&FILES).chain(&PERFORMANCE) {
            let [title, _] = super::switch(switch.key);
            assert!(title.iter().all(|text| !text.is_empty()), "{}", switch.key);
        }
    }
}
