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
pub const SCREENS: Both = ["Disposizione degli schermi", "Arrangement of the screens"];
pub const SCREENS_TEXT: Both = [
    "Trascina uno schermo per spostarlo accanto a un altro. La freccia lo gira, e la risoluzione si sceglie sulla sua immagine. Le misure sono quelle vere: se una è sbagliata, correggila in Schermo. Windows cambia solo quando premi Applica.",
    "Drag a screen to move it beside another. The arrow turns it, and its resolution is picked on its picture. The sizes are the real ones: if one is wrong, correct it in Display. Windows changes only when you press Apply.",
];
pub const TURN_IT: Both = ["Gira lo schermo", "Turn the screen"];
pub const SCREEN_TURN: Both = ["Orientamento", "Orientation"];
/// In the order of `Turn::ALL`.
pub const TURNS: [Both; 4] = [
    ["Orizzontale", "Landscape"],
    ["Verticale", "Portrait"],
    ["Orizzontale capovolto", "Landscape, flipped"],
    ["Verticale capovolto", "Portrait, flipped"],
];
pub const SCREENS_APPLY_TEXT: Both = [
    "Dopo Applica hai 15 secondi per confermare, altrimenti torna tutto com'era.",
    "After Apply you have 15 seconds to confirm, otherwise everything goes back.",
];
pub const SCREENS_ASK: Both = ["Vedi tutto bene?", "Does everything look right?"];
/// "{seconds}" counts down.
pub const SCREENS_ASK_TEXT: Both = [
    "Se non confermi, tra {seconds} secondi gli schermi tornano com'erano.",
    "Unless you confirm, in {seconds} seconds the screens go back as they were.",
];
pub const SCREENS_KEEP: Both = ["Tieni così", "Keep it"];
pub const SCREENS_UNDO: Both = ["Torna com'era", "Go back"];
pub const SCREENS_KEPT: Both = [
    "Nuova disposizione degli schermi salvata",
    "New arrangement of the screens saved",
];
pub const SCREENS_BACK: Both = [
    "Gli schermi sono tornati com'erano",
    "The screens are back as they were",
];
pub const SCREENS_LATE: Both = [
    "Nessuna conferma: gli schermi sono tornati com'erano",
    "No confirmation: the screens are back as they were",
];
/// "{code}" is Windows' answer.
pub const SCREENS_FAILED: Both = [
    "Windows non accetta questa disposizione (codice {code}). Non è cambiato nulla.",
    "Windows doesn't accept this arrangement (code {code}). Nothing changed.",
];
pub const PREVIEW_LARGE: Both = ["Ingrandisci l'anteprima", "Enlarge the preview"];
pub const PREVIEW_WINDOW: Both = [
    "Apri l'anteprima in una finestra",
    "Open the preview in a window",
];
pub const PREVIEW_BACK: Both = [
    "Rimetti l'anteprima nell'app",
    "Put the preview back in the app",
];
pub const PICTURE_DONE: Both = ["Sfondo cambiato", "Background changed"];

pub const SELECTION: Both = ["Rettangolo di selezione", "Selection rectangle"];
pub const SELECTION_TEXT: Both = [
    "Quello che disegni trascinando il mouse sul desktop e nelle cartelle. Windows usa il colore del bordo anche dietro al testo selezionato e quello interno anche per alcuni link. Alcuni programmi li vedono solo dopo un nuovo accesso a Windows.",
    "The one you draw by dragging the mouse on the desktop and in folders. Windows also uses the border's color behind selected text, and the inside one for some links. Some programs see them only after you sign in again.",
];
/// In the order of `Part::BOTH`.
pub const PARTS: [Both; 2] = [["Interno", "Inside"], ["Bordo", "Border"]];
pub const TOO_LIGHT: Both = [
    "Con un bordo così chiaro il testo bianco selezionato si legge male.",
    "With such a light border, selected white text is hard to read.",
];
pub const SELECTION_DONE: Both = ["Rettangolo di selezione", "Selection rectangle"];
pub const SELECTION_WINDOWS: Both = ["Colori di Windows", "Windows' own colors"];

pub const WINDOWS: Both = ["Aspetto di Windows", "Windows' look"];
pub const TASKBAR: Both = ["Barra delle applicazioni e Start", "Taskbar and Start"];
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

/// The title of a switch and what it does.
pub fn switch(key: &str) -> [Both; 2] {
    match key {
        "dark_apps" => [
            ["App scure", "Dark apps"],
            [
                "Sfondo scuro nelle finestre dei programmi che lo prevedono.",
                "A dark background in the windows of programs that support it.",
            ],
        ],
        "dark_windows" => [
            ["Windows scuro", "Dark Windows"],
            [
                "Barra delle applicazioni, Start e notifiche.",
                "Taskbar, Start and notifications.",
            ],
        ],
        "transparency" => [
            ["Trasparenza", "Transparency"],
            [
                "Barra, Start e pannelli lasciano intravedere cosa c'è dietro.",
                "The taskbar, Start and panels let what is behind show through.",
            ],
        ],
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
            [
                "Accanto a Start: mostra tutte le finestre aperte e i desktop.",
                "Next to Start: shows every open window and desktop.",
            ],
        ],
        "seconds" => [
            ["Secondi nell'orologio", "Seconds in the clock"],
            [
                "L'orologio della barra mostra anche i secondi.",
                "The taskbar's clock shows the seconds too.",
            ],
        ],
        "taskbar_search" => [
            ["Ricerca nella barra", "Search on the taskbar"],
            [
                "Come si presenta la ricerca di Windows accanto a Start.",
                "How Windows' search looks next to Start.",
            ],
        ],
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
            [
                "Su quale barra compare ogni finestra aperta.",
                "The taskbar on which each open window shows.",
            ],
        ],
        "taskbar_other_buttons" => [
            [
                "Unisci i pulsanti sugli altri schermi",
                "Combine buttons on the other screens",
            ],
            [
                "Come sopra, ma per le barre degli schermi secondari.",
                "As above, but for the taskbars of the other screens.",
            ],
        ],
        "start_layout" => [
            ["Spazio nel menu Start", "Space in the Start menu"],
            [
                "App aggiunte in alto e consigli in basso. Il menu Start più recente può non averli.",
                "Pinned apps above and recommendations below. The newest Start menu may not have them.",
            ],
        ],
        "taskbar_hides" => [
            ["Nascondi la barra da sola", "Hide the taskbar by itself"],
            [
                "Ricompare quando porti il mouse sul bordo.",
                "It comes back when the mouse reaches the edge.",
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
            [
                "I programmi installati da poco compaiono in evidenza.",
                "Programs installed recently are shown first.",
            ],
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
        "hidden_files" => [
            ["Mostra i file nascosti", "Show hidden files"],
            [
                "Cartelle come AppData, che Windows di solito non mostra.",
                "Folders like AppData, which Windows usually doesn't show.",
            ],
        ],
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
            [
                "Una casella accanto a ogni file: ne scegli più di uno senza tastiera.",
                "A box next to each file: pick several without the keyboard.",
            ],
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
            [
                "Pulsanti ed elenchi cambiano con un breve movimento.",
                "Buttons and lists change with a short movement.",
            ],
        ],
        "minimize" => [
            [
                "Animazione delle finestre ridotte a icona e ingrandite",
                "Animate windows when minimizing and maximizing",
            ],
            [
                "Le finestre si muovono quando le riduci o le ingrandisci.",
                "Windows move when you minimize or maximize them.",
            ],
        ],
        "taskbar" => [
            [
                "Animazioni della barra delle applicazioni",
                "Animations in the taskbar",
            ],
            [
                "I pulsanti della barra si muovono quando apri e chiudi.",
                "The taskbar's buttons move when you open and close things.",
            ],
        ],
        "peek" => [
            ["Anteprima del desktop (Peek)", "Desktop preview (Peek)"],
            [
                "Il mouse nell'angolo in basso a destra mostra il desktop.",
                "The mouse in the bottom right corner shows the desktop.",
            ],
        ],
        "menus" => [
            ["Dissolvenza o scorrimento dei menu", "Fade or slide menus"],
            [
                "I menu classici compaiono piano invece che di colpo.",
                "Classic menus appear gradually instead of at once.",
            ],
        ],
        "tooltips" => [
            [
                "Dissolvenza o scorrimento dei suggerimenti",
                "Fade or slide tooltips",
            ],
            [
                "I riquadri con le spiegazioni compaiono piano.",
                "The boxes with explanations appear gradually.",
            ],
        ],
        "selection_fade" => [
            [
                "Dissolvenza della voce di menu dopo il clic",
                "Fade out menu items after clicking",
            ],
            [
                "La voce scelta sfuma mentre il menu si chiude.",
                "The chosen item fades while the menu closes.",
            ],
        ],
        "saved_previews" => [
            [
                "Salva le anteprime della barra delle applicazioni",
                "Save taskbar thumbnail previews",
            ],
            [
                "Windows conserva le miniature delle finestre anche dopo.",
                "Windows keeps the small pictures of windows for later.",
            ],
        ],
        "pointer_shadow" => [
            [
                "Ombra sotto il puntatore del mouse",
                "Shadow under the mouse pointer",
            ],
            [
                "Una piccola ombra che stacca la freccia dallo sfondo.",
                "A small shadow that lifts the arrow off the background.",
            ],
        ],
        "window_shadows" => [
            ["Ombra sotto le finestre", "Shadows under windows"],
            [
                "Un'ombra attorno a finestre e menu li separa da ciò che è dietro.",
                "A shadow around windows and menus sets them apart from what is behind.",
            ],
        ],
        "thumbnails" => [
            ["Anteprime anziché icone", "Thumbnails instead of icons"],
            [
                "Foto e video mostrano il loro contenuto nelle cartelle.",
                "Photos and videos show their content in folders.",
            ],
        ],
        "translucent_selection" => [
            [
                "Rettangolo di selezione semitrasparente",
                "Translucent selection rectangle",
            ],
            [
                "Il riquadro che disegni col mouse lascia vedere cosa c'è sotto.",
                "The box you draw with the mouse lets what is below show through.",
            ],
        ],
        "dragging" => [
            [
                "Contenuto della finestra mentre la trascini",
                "Window contents while dragging",
            ],
            [
                "Vedi la finestra intera mentre la sposti, non solo il bordo.",
                "You see the whole window while you move it, not just its edge.",
            ],
        ],
        "combo_boxes" => [
            [
                "Scorrimento delle caselle combinate",
                "Slide open combo boxes",
            ],
            [
                "Gli elenchi a discesa si aprono scorrendo.",
                "Drop-down lists slide open.",
            ],
        ],
        "font_smoothing" => [
            [
                "Caratteri dello schermo smussati",
                "Smooth edges of screen fonts",
            ],
            [
                "I bordi delle lettere sono morbidi invece che a gradini.",
                "The edges of letters are smooth instead of stepped.",
            ],
        ],
        "list_boxes" => [
            [
                "Scorrimento uniforme delle caselle di riepilogo",
                "Smooth-scroll list boxes",
            ],
            [
                "Gli elenchi classici scorrono in modo continuo.",
                "Classic lists scroll smoothly.",
            ],
        ],
        "label_shadows" => [
            [
                "Ombra sotto i nomi delle icone del desktop",
                "Shadows under desktop icon names",
            ],
            [
                "I nomi delle icone si leggono anche su uno sfondo chiaro.",
                "Icon names stay readable on a light background too.",
            ],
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
            for text in super::switch(switch.key).iter().flatten() {
                assert!(!text.is_empty(), "{}", switch.key);
            }
            if let Place::Number { values, .. } = switch.place {
                assert_eq!(super::choices(switch.key).len(), values.len());
            }
        }
    }
}
