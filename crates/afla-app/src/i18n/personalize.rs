//! Texts of the Personalization page.

use super::Both;

pub const SUBTITLE: Both = [
    "Lo sfondo, il rettangolo di selezione, i file e gli effetti di Windows. Ogni modifica si annulla da qui.",
    "The background, the selection rectangle, files and Windows' effects. Every change can be undone here.",
];
/// The parts of the page, in the order of `LookTab::ALL`.
pub const TABS: [Both; 6] = [
    ["Sfondo", "Background"],
    ["Selezione", "Selection"],
    ["Windows", "Windows"],
    ["Barra e Start", "Taskbar and Start"],
    ["Esplora file", "File Explorer"],
    ["Prestazioni", "Performance"],
];
pub const PREVIEW_TEXT: Both = [
    "Con il mouse su un interruttore o su una scelta vedi qui come diventerebbe. Windows cambia solo quando fai clic.",
    "With the mouse on a switch or a choice you see here how it would look. Windows changes only when you click.",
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
pub const TASKBAR: Both = ["Barra delle applicazioni e Start", "Taskbar and Start"];
pub const TASKBAR_TEXT: Both = [
    "I widget e la barra che si nasconde da sola si cambiano dalle impostazioni di Windows.",
    "The widgets and a taskbar that hides by itself are changed in Windows' settings.",
];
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

/// The words inside the small pictures of Windows.
pub const PREVIEW: Both = ["Anteprima", "Preview"];
pub const PIC_FILES: Both = ["Esplora file", "File Explorer"];
pub const PIC_BROWSER: Both = ["Browser", "Browser"];
pub const PIC_CHAT: Both = ["Chat", "Chat"];
pub const PIC_SEARCH: Both = ["Cerca", "Search"];
pub const PIC_WINDOW: Both = ["Una finestra", "A window"];
pub const PIC_NOTICE: Both = ["Notifica", "Notification"];
pub const PIC_RECENT: Both = ["Recenti", "Recent"];
pub const PIC_REPORT: Both = ["Relazione", "Report"];
pub const PIC_PHOTO: Both = ["Foto", "Photo"];
pub const PIC_NOTES: Both = ["Appunti", "Notes"];
pub const PIC_NEW_APP: Both = ["App nuova", "New app"];
pub const PIC_END: Both = ["Termina attività", "End task"];
pub const PIC_CLOSE: Both = ["Chiudi finestra", "Close window"];
pub const PIC_PINNED: Both = ["Aggiunte", "Pinned"];
pub const PIC_ALL: Both = ["Mostra tutto", "Show all"];
pub const PIC_ADVICE: Both = ["Consigliati", "Recommended"];
pub const PIC_NOTHING: Both = ["Nessun consiglio.", "Nothing to recommend."];
pub const PIC_HOME: Both = ["Home", "Home"];
pub const PIC_THIS_PC: Both = ["Questo PC", "This PC"];
pub const PIC_FOLDER_OPEN: Both = ["Documenti", "Documents"];
pub const PIC_FOLDER: Both = ["Lavoro", "Work"];
pub const PIC_HOLIDAY: Both = ["Vacanza", "Holiday"];
pub const PIC_DOCUMENT: Both = ["Contratto", "Contract"];
pub const PIC_GAME: Both = ["Gioco", "Game"];
pub const PIC_SECRET: Both = ["File nascosto", "Hidden file"];
pub const PIC_STATUS: Both = [
    "{count} elementi · 1 selezionato",
    "{count} items · 1 selected",
];
pub const PIC_DRAG: Both = ["Trascinata", "Dragged"];
/// The effects that are only movement, with a short name.
pub const PIC_MOTION: [(&str, Both); 8] = [
    ("controls", ["Controlli", "Controls"]),
    ("minimize", ["Riduci e ingrandisci", "Minimize, maximize"]),
    ("taskbar", ["Barra", "Taskbar"]),
    ("menus", ["Menu", "Menus"]),
    ("tooltips", ["Suggerimenti", "Tooltips"]),
    ("selection_fade", ["Voce scelta", "Chosen item"]),
    ("combo_boxes", ["Caselle combinate", "Combo boxes"]),
    ("list_boxes", ["Elenchi", "Lists"]),
];
pub const PIC_UNSEEN: Both = [
    "Le barrette piene sono le animazioni accese. Peek e le anteprime salvate della barra non si vedono in un'immagine.",
    "The full bars are the animations turned on. Peek and the saved taskbar previews can't be shown in a picture.",
];

const COMBINE: [Both; 3] = [
    ["Sempre", "Always"],
    ["Quando è piena", "When it is full"],
    ["Mai", "Never"],
];

/// The names of the values of a choice, in the order of its `values`.
pub fn choices(key: &str) -> &'static [Both] {
    match key {
        "taskbar_search" => &[
            ["Nascosta", "Hidden"],
            ["Icona", "Icon"],
            ["Icona e nome", "Icon and name"],
            ["Casella", "Box"],
        ],
        "taskbar_buttons" | "taskbar_other_buttons" => &COMBINE,
        "taskbar_screens" => &[
            ["Solo il principale", "Only the main one"],
            ["Tutti", "All"],
        ],
        "taskbar_windows" => &[
            ["Tutte le barre", "All taskbars"],
            [
                "Principale e schermo della finestra",
                "Main and the window's screen",
            ],
            ["Schermo della finestra", "The window's screen"],
        ],
        "start_layout" => &[
            ["Uguali", "Even"],
            ["Più app aggiunte", "More pins"],
            ["Più consigli", "More recommendations"],
        ],
        _ => &[],
    }
}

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
        "taskbar_search" => [["Ricerca nella barra", "Search on the taskbar"], ["", ""]],
        "taskbar_buttons" => [
            [
                "Unisci i pulsanti dello stesso programma",
                "Combine the buttons of a program",
            ],
            [
                "Con Mai, ogni finestra ha il suo pulsante col nome.",
                "With Never, each window has its own button with its name.",
            ],
        ],
        "taskbar_screens" => [
            ["Barra sugli schermi", "Taskbar on the screens"],
            [
                "Conta solo con due o più schermi.",
                "Matters only with two or more screens.",
            ],
        ],
        "taskbar_windows" => [
            [
                "Con più barre, i pulsanti stanno su",
                "With more taskbars, buttons are on",
            ],
            ["", ""],
        ],
        "taskbar_other_buttons" => [
            [
                "Unisci i pulsanti sugli altri schermi",
                "Combine buttons on the other screens",
            ],
            ["", ""],
        ],
        "start_layout" => [
            ["Spazio nel menu Start", "Space in the Start menu"],
            [
                "App aggiunte in alto e consigli in basso. Il menu Start più recente può non averli.",
                "Pinned apps above and recommendations below. The newest Start menu may not have them.",
            ],
        ],
        "taskbar_badges" => [
            ["Numeri sulle icone", "Badges on icons"],
            [
                "Per esempio i messaggi non letti.",
                "For example unread messages.",
            ],
        ],
        "taskbar_flashing" => [
            ["Icone che lampeggiano", "Flashing icons"],
            [
                "Quando un programma chiede attenzione.",
                "When a program asks for attention.",
            ],
        ],
        "taskbar_end_task" => [
            [
                "Termina attività col tasto destro",
                "End task with a right click",
            ],
            [
                "Per i programmi bloccati: il lavoro non salvato si perde.",
                "For stuck programs: unsaved work is lost.",
            ],
        ],
        "start_all_pins" => [
            [
                "Mostra subito tutte le app aggiunte",
                "Show all pinned apps at once",
            ],
            [
                "Solo nel menu Start più recente.",
                "Only in the newest Start menu.",
            ],
        ],
        "start_new_apps" => [
            [
                "App installate da poco in Start",
                "Recently added apps in Start",
            ],
            ["", ""],
        ],
        "start_recent_files" => [
            ["File recenti", "Recent files"],
            [
                "In Start, in Esplora file e col tasto destro sulle icone della barra.",
                "In Start, in File Explorer and with a right click on taskbar icons.",
            ],
        ],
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
    use afla_core::look::Place;

    #[test]
    fn every_switch_has_a_title() {
        for switch in afla_core::look::all() {
            let [title, _] = super::switch(switch.key);
            assert!(title.iter().all(|text| !text.is_empty()), "{}", switch.key);
            if let Place::Number { values, .. } = switch.place {
                assert_eq!(super::choices(switch.key).len(), values.len());
            }
        }
    }
}
