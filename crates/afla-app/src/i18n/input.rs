//! Texts of the Keyboard and mouse page.

use afla_core::input::Setting;
use afla_core::macros::Problem;

use super::Both;

/// Simple, normal, technical.
pub const SUBTITLE: [Both; 3] = [
    [
        "Prova tasti e mouse e regola la velocità del puntatore.",
        "Try your keys and mouse, and set how fast the pointer moves.",
    ],
    [
        "Trova i tasti rotti e i doppi clic involontari, misura il mouse e regola puntatore e tastiera.",
        "Find broken keys and double clicks you didn't make, measure the mouse and set pointer and keyboard.",
    ],
    [
        "Raw Input solo a finestra attiva e solo durante la prova; impostazioni con SystemParametersInfo.",
        "Raw Input only while the window is active and only during a test; settings through SystemParametersInfo.",
    ],
];
/// In the order of `InputTab`.
pub const TABS: [Both; 4] = [
    ["Tastiera", "Keyboard"],
    ["Mouse", "Mouse"],
    ["Regolazioni", "Settings"],
    ["Macro", "Macros"],
];
pub const START: Both = ["Avvia la prova", "Start the test"];
pub const STOP: Both = ["Ferma", "Stop"];
pub const RESET: Both = ["Azzera", "Clear"];

pub const KEYS_TEXT: Both = [
    "Premi i tasti uno alla volta: si colorano quelli che funzionano. L'app ascolta solo durante la prova e solo con la sua finestra davanti. Non salva niente.",
    "Press the keys one at a time: the ones that work light up. The app listens only during the test and only while its window is in front. Nothing is saved.",
];
pub const KEYS_ON: Both = [
    "Ti ascolto. Le scorciatoie dell'app sono ferme. Per uscire premi Ferma o tieni premuto Esc per un secondo e mezzo. Il tasto Win apre Start e ferma la prova.",
    "Listening. The app's shortcuts are resting. To leave press Stop, or hold Esc for a second and a half. The Win key opens Start and stops the test.",
];
pub const LOST: Both = [
    "Prova fermata: un'altra finestra è passata davanti. Quello che hai provato è ancora qui.",
    "Test stopped: another window came to the front. What you tried is still here.",
];
pub const BOARD: Both = ["La tua tastiera", "Your keyboard"];
pub const BOARD_TEXT: Both = [
    "La lingua segue quella in uso in Windows. Grandezza e forma dell'Invio Windows non le conosce: sceglile tu.",
    "The language follows the one in use in Windows. Windows doesn't know the size or the shape of Enter: choose them yourself.",
];
pub const LAYOUT: Both = ["Lingua dei tasti", "Key language"];
/// "{name}": the layout in use in Windows.
pub const AUTOMATIC: Both = ["Automatica: {name}", "Automatic: {name}"];
pub const LAYOUT_SEARCH: Both = ["Cerca una lingua", "Search for a language"];
pub const LAYOUT_NONE: Both = ["Nessuna lingua trovata.", "No language found."];
pub const SIZE: Both = ["Grandezza", "Size"];
pub const SHAPE: Both = ["Tasto Invio", "Enter key"];
/// Automatic, tall, wide.
pub const SHAPES: [Both; 3] = [
    ["Automatico", "Automatic"],
    ["Alto (ISO)", "Tall (ISO)"],
    ["Largo (ANSI)", "Wide (ANSI)"],
];
pub const SPACE: Both = ["Spazio", "Space"];
pub const LAST_KEY: Both = ["Ultimo tasto", "Last key"];
pub const TOGETHER_NOW: Both = ["Premuti adesso", "Down now"];
pub const TOGETHER_MOST: Both = ["Massimo insieme", "Most together"];
pub const TOGETHER_TEXT: Both = [
    "Molte tastiere ne leggono solo alcuni insieme: è normale.",
    "Many keyboards read only a few together: that's normal.",
];
pub const TRIED: Both = ["Tasti provati", "Keys tried"];
pub const OTHER_KEYS: Both = ["Altri tasti", "Other keys"];
/// Two presses of one key less than 40 ms apart.
pub const BOUNCES: Both = ["Doppie pressioni", "Double presses"];
pub const BOUNCES_NONE: Both = ["Nessuna", "None"];
pub const BOUNCES_TEXT: Both = [
    "Lo stesso tasto due volte in meno di 40 millesimi di secondo: di solito è il tasto consumato, non il dito.",
    "The same key twice within 40 thousandths of a second: usually it's a worn key, not your finger.",
];

pub const MOUSE_TEXT: Both = [
    "Premi tutti i pulsanti, gira la rotella e muovi il mouse veloce in tondo per qualche secondo. Durante la prova rotella e pulsanti laterali non muovono la pagina.",
    "Press every button, turn the wheel and move the mouse fast in circles for a few seconds. During the test the wheel and the side buttons don't move the page.",
];
/// 0 left … 4 forward, as in `What::Button`.
pub const BUTTONS: [Both; 5] = [
    ["Sinistro", "Left"],
    ["Destro", "Right"],
    ["Clic della rotella", "Wheel click"],
    ["Laterale indietro", "Side, back"],
    ["Laterale avanti", "Side, forward"],
];
/// "{n}".
pub const DOUBLE: Both = [
    "Doppi clic involontari: {n}",
    "Double clicks you didn't make: {n}",
];
pub const DOUBLE_TEXT: Both = [
    "Un doppio clic involontario è un secondo clic a meno di 40 millesimi di secondo dal primo: il pulsante è consumato. Prova con clic singoli e lenti.",
    "A double click you didn't make is a second click within 40 thousandths of a second of the first: the button is worn. Try with slow single clicks.",
];
pub const WHEEL: Both = ["Rotella", "Wheel"];
/// "{n}".
pub const WHEEL_SKIPS: Both = ["Scatti all'indietro: {n}", "Steps backwards: {n}"];
pub const RATE: Both = ["Frequenza del mouse", "Mouse polling rate"];
/// "{n}": the highest measured.
pub const RATE_BEST: Both = ["Massima {n} Hz", "Highest {n} Hz"];
pub const RATE_TEXT: Both = [
    "Quante volte al secondo il mouse dice dove si trova. Conta solo mentre lo muovi; il touchpad ha la sua.",
    "How many times a second the mouse says where it is. It counts only while you move it; a touchpad has its own.",
];

pub fn setting(which: Setting) -> Both {
    match which {
        Setting::PointerSpeed => ["Velocità del puntatore", "Pointer speed"],
        Setting::RepeatDelay => ["Attesa prima di ripetere", "Wait before repeating"],
        Setting::RepeatSpeed => ["Velocità di ripetizione", "Repeat speed"],
    }
}

pub fn setting_text(which: Setting) -> Both {
    match which {
        Setting::PointerSpeed => [
            "10 è il valore di Windows. Con l'accelerazione spenta è anche quello più preciso.",
            "10 is Windows' own value. With acceleration off it is also the most precise one.",
        ],
        Setting::RepeatDelay => [
            "Quanto tieni premuto un tasto prima che inizi a ripetersi.",
            "How long you hold a key before it starts to repeat.",
        ],
        Setting::RepeatSpeed => [
            "Quante volte al secondo si ripete un tasto tenuto premuto.",
            "How many times a second a held key repeats.",
        ],
    }
}
/// About how many times a second a held key repeats: "{n}".
pub const A_SECOND: Both = ["circa {n} al secondo", "about {n} a second"];
pub const POINTER: Both = ["Puntatore e tastiera", "Pointer and keyboard"];
pub const POINTER_TEXT: Both = [
    "Valgono subito e solo per il tuo account. L'app ricorda i valori di prima.",
    "They apply at once and only to your account. The app remembers the values from before.",
];
pub const ACCELERATION: Both = ["Accelerazione del puntatore", "Pointer acceleration"];
pub const ACCELERATION_TEXT: Both = [
    "\"Precisione puntatore migliorata\" di Windows: più muovi veloce il mouse, più strada fa. Nei giochi di mira si tiene spenta. È la stessa voce di Ottimizzazione.",
    "Windows' \"Enhance pointer precision\": the faster you move the mouse, the farther the pointer goes. For aiming games keep it off. It is the same item as in Optimization.",
];
pub const BACK: Both = ["Rimetti com'era", "Put it back"];
pub const RESTORED: Both = [
    "Puntatore e tastiera come prima",
    "Pointer and keyboard as before",
];
pub const PLACE: Both = ["Tastiera e mouse", "Keyboard and mouse"];

pub const MAKERS: Both = ["Il programma del produttore", "The maker's program"];
pub const MAKERS_TEXT: Both = [
    "DPI, luci, tasti da riassegnare e frequenza stanno nel mouse o nella tastiera: li cambia solo il programma di chi li ha fatti.",
    "DPI, lights, remapped keys and polling rate live inside the mouse or the keyboard: only the program of who made them can change them.",
];
/// "{maker}".
pub const MAKER_FOUND: Both = ["Dispositivo {maker} collegato", "{maker} device connected"];
pub const MAKER_OPEN: Both = ["Apri", "Open"];
pub const MAKER_SEARCH: Both = ["Cerca in Programmi", "Search in Programs"];
pub const MAKER_UNKNOWN: Both = [
    "Per gli altri dispositivi l'app non riconosce il produttore: cerca il programma sul suo sito, con il nome scritto sotto il mouse o la tastiera.",
    "For the other devices the app doesn't recognize the maker: look for the program on its site, with the name written under the mouse or the keyboard.",
];

pub const MACROS_TEXT: Both = [
    "Registri una serie di tasti e la ripeti con un tasto o una combinazione. Funzionano solo mentre la finestra di AFLA TWEAKS è aperta, anche ridotta a icona, e non nei programmi avviati come amministratore.",
    "Record a series of keys and play it again with a key or a shortcut. They work only while the AFLA TWEAKS window is open, even minimized, and not in programs run as administrator.",
];
pub const MACROS_ON: Both = ["Macro attive", "Macros on"];
pub const ANTICHEAT: Both = [
    "Molti giochi online vietano le macro. Gli anti-cheat possono riconoscerle e bloccare il tuo account, anche per sempre. Tienile spente quando giochi.",
    "Many online games forbid macros. Anti-cheats can recognize them and ban your account, even forever. Keep them off while you play.",
];
pub const ON_TITLE: Both = ["Attivare le macro?", "Turn macros on?"];
pub const ON_YES: Both = ["Attiva", "Turn on"];
pub const PASSWORDS: Both = [
    "Non registrare password: i tasti di una macro restano salvati in chiaro sul PC.",
    "Don't record passwords: a macro's keys are saved unprotected on the PC.",
];
/// Title of the card and of the editor.
pub const NEW: Both = ["Nuova macro", "New macro"];
pub const CHANGE: Both = ["Modifica macro", "Change macro"];
pub const RECORD: Both = ["Registra i tasti", "Record the keys"];
pub const COMPOSE: Both = ["Componi a mano", "Build it by hand"];
pub const RECORDING: Both = ["Registro i tasti…", "Recording the keys…"];
pub const RECORDING_TEXT: Both = [
    "Scrivi quello che la macro deve ripetere. Per finire premi Ferma o tieni premuto Esc per un secondo e mezzo.",
    "Type what the macro must repeat. To finish press Stop, or hold Esc for a second and a half.",
];
pub const NOTHING_YET: Both = ["Ancora nessun tasto.", "No keys yet."];
/// "{n}" keys, "{time}" seconds.
pub const LENGTH: Both = ["{n} tasti in {time} s", "{n} keys in {time} s"];
pub const NAME: Both = ["Nome (facoltativo)", "Name (optional)"];
pub const STARTS_WITH: Both = ["Parte con", "Starts with"];
pub const TRIGGER_NONE: Both = ["Scegli un tasto", "Choose a key"];
pub const TRIGGER_TEXT: Both = [
    "Premi il tasto o la combinazione che deve farla partire. Esc annulla.",
    "Press the key or the shortcut that must start it. Esc cancels.",
];
pub const HOW_OFTEN: Both = ["Quante volte", "How many times"];
/// Once, a number of times, held, loop.
pub const REPEAT: [Both; 4] = [
    ["Una volta", "Once"],
    ["Più volte", "Several times"],
    ["Finché tengo premuto", "While I hold it"],
    ["Continua", "Loop"],
];
pub const REPEAT_TEXT: [Both; 4] = [
    [
        "Parte quando lasci il tasto e si ripete una volta sola.",
        "It starts when you let go of the key and plays only once.",
    ],
    [
        "Si ripete il numero di volte che scegli, poi si ferma.",
        "It plays as many times as you choose, then stops.",
    ],
    [
        "Si ripete finché tieni premuto il tasto. Serve un tasto da solo, senza Ctrl, Alt o Maiusc.",
        "It repeats while you hold the key. It needs a key alone, without Ctrl, Alt or Shift.",
    ],
    [
        "Si ripete senza fine: premi di nuovo il tasto per fermarla.",
        "It repeats without end: press the key again to stop it.",
    ],
];
/// "{n}".
pub const TIMES: Both = ["{n} volte", "{n} times"];
pub const HOW_MANY: Both = ["Volte (da 2 a 1000)", "Times (2 to 1000)"];
pub const GAP: Both = ["Pausa tra le volte (ms)", "Pause between times (ms)"];
pub const KEYS: Both = ["Tasti", "Keys"];
pub const KEYS_LEGEND: Both = [
    "↓ premuto, ↑ lasciato. Il numero è l'attesa prima, in millesimi di secondo. Clicca un tasto per cambiarlo.",
    "↓ pressed, ↑ let go. The number is the wait before it, in thousandths of a second. Click a key to change it.",
];
pub const WAIT: Both = ["Attesa prima (ms)", "Wait before (ms)"];
pub const EARLIER: Both = ["Prima", "Earlier"];
pub const LATER: Both = ["Dopo", "Later"];
pub const REMOVE: Both = ["Togli", "Remove"];
pub const ADD: Both = ["Aggiungi un tasto", "Add a key"];
pub const ADDING: Both = [
    "Premi il tasto da aggiungere. Esc annulla.",
    "Press the key to add. Esc cancels.",
];
pub const RECORD_AGAIN: Both = ["Registra di nuovo", "Record again"];
pub const SAVE: Both = ["Salva", "Save"];
pub const DISCARD: Both = ["Scarta", "Discard"];
pub const EDIT: Both = ["Modifica", "Change"];

pub fn problem(which: Problem) -> Both {
    match which {
        Problem::NoKeys => [
            "Aggiungi almeno un tasto da premere.",
            "Add at least one key to press.",
        ],
        Problem::NoTrigger => [
            "Scegli il tasto che la fa partire.",
            "Choose the key that starts it.",
        ],
        Problem::Reserved => [
            "F12 ed Esc non si possono usare per farla partire: scegli un altro tasto.",
            "F12 and Esc can't be used to start it: choose another key.",
        ],
        Problem::NeedsMore => [
            "Questo tasto serve per scrivere e smetterebbe di funzionare negli altri programmi. Aggiungi Ctrl o Alt, oppure usa un tasto da F1 a F11, il tastierino, Ins, Bloc Scorr o Pausa.",
            "This key is needed to write and would stop working in other programs. Add Ctrl or Alt, or use a key from F1 to F11, the number pad, Ins, Scroll Lock or Pause.",
        ],
        Problem::HeldAlone => [
            "Per ripetere finché tieni premuto serve un tasto da solo, per esempio F6: Ctrl, Alt e Maiusc si mescolerebbero con i tasti della macro.",
            "To repeat while you hold it, use a key alone, such as F6: Ctrl, Alt and Shift would mix with the macro's keys.",
        ],
        Problem::Itself => [
            "Il tasto che la fa partire è anche dentro la macro: si riavvierebbe da sola.",
            "The key that starts it is also inside the macro: it would start itself again.",
        ],
        Problem::Used => [
            "Un'altra macro parte già con questo tasto.",
            "Another macro already starts with this key.",
        ],
    }
}
pub const NO_KEYS: Both = ["Nessun tasto registrato.", "No key was recorded."];
pub const FULL: Both = [
    "Hai già 30 macro, il massimo. Eliminane una per farne un'altra.",
    "You already have 30 macros, the most there can be. Delete one to make another.",
];
pub const LIST: Both = ["Le tue macro", "Your macros"];
pub const NONE: Both = ["Nessuna macro.", "No macros."];
pub const DELETE: Both = ["Elimina", "Delete"];
/// "{keys}": its name, or the keys that start it.
pub const DELETE_TITLE: Both = ["Eliminare la macro {keys}?", "Delete the macro {keys}?"];
pub const DELETE_TEXT: Both = [
    "I tasti registrati si cancellano e non si recuperano.",
    "The recorded keys are deleted and can't be recovered.",
];
pub const TAKEN: Both = [
    "Un altro programma usa già questo tasto: qui non funziona.",
    "Another program already uses this key: it doesn't work here.",
];
pub const HOW_TO_STOP: Both = [
    "Per interrompere una macro premi di nuovo il suo tasto. Mentre le macro sono attive, quel tasto non arriva agli altri programmi.",
    "To interrupt a macro press its key again. While macros are on, that key doesn't reach other programs.",
];
