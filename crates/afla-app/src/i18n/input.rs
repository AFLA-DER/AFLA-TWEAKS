//! Texts of the Keyboard, Mouse, Macros and USB pages.

use afla_core::battery_icon::Words;
use afla_core::input::Setting;
use afla_core::key_lights::{AsusEffect, Value};
use afla_core::key_show::Drawn;
use afla_core::keyboard::Knob;
use afla_core::macros::{Button, Problem};
use afla_core::mouse::Dial;
use afla_core::settings::Language;

use super::Both;
use crate::input_page::magnetic::Part;
use afla_core::key_inside::Inside;

/// Each page: simple, normal, technical.
pub const KEYBOARD_SUBTITLE: [Both; 3] = [
    [
        "Scegli cosa fa ogni tasto, regola le luci e prova la tastiera.",
        "Choose what each key does, set the lights and test your keyboard.",
    ],
    [
        "Cambia i tasti uno per uno, regola le luci e trova quelli rotti o consumati.",
        "Change the keys one by one, set the lights and find the broken or worn ones.",
    ],
    [
        "Tasti cambiati con WH_KEYBOARD_LL o dentro la tastiera via VIA; la prova usa lo stesso hook, solo a finestra attiva.",
        "Keys changed with WH_KEYBOARD_LL or inside the keyboard over VIA; the test uses the same hook, only while the window is active.",
    ],
];
pub const MOUSE_SUBTITLE: [Both; 3] = [
    [
        "Regola la velocità, scegli cosa fanno i pulsanti e prova il mouse.",
        "Set the speed, choose what the buttons do and test your mouse.",
    ],
    [
        "DPI, sensore, pulsanti e puntatore in una pagina sola, più un profilo per ogni gioco.",
        "DPI, sensor, buttons and pointer on one page, plus a profile for each game.",
    ],
    [
        "DPI e sensore via HID, puntatore con SystemParametersInfo, pulsanti con WH_MOUSE_LL.",
        "DPI and sensor over HID, pointer through SystemParametersInfo, buttons with WH_MOUSE_LL.",
    ],
];
pub const MACROS_SUBTITLE: [Both; 3] = [
    [
        "Tasti e clic che il PC ripete al posto tuo.",
        "Keys and clicks the PC repeats for you.",
    ],
    [
        "Tasti, clic, trascinamenti e rotella che si ripetono da soli, quando premi un tasto.",
        "Keys, clicks, drags and wheel that repeat by themselves, when you press a key.",
    ],
    [
        "Sequenze con SendInput o messaggi alla finestra, avviate con RegisterHotKey.",
        "Sequences with SendInput or window messages, started with RegisterHotKey.",
    ],
];
pub const USB_SUBTITLE: [Both; 3] = [
    [
        "Cosa è collegato al PC e cosa conviene spostare.",
        "What is plugged into your PC and what is worth moving.",
    ],
    [
        "Ogni dispositivo nella sua porta, quanto va veloce e se in un'altra andrebbe meglio.",
        "Each device in its port, how fast it goes and whether another would be better.",
    ],
    [
        "Porte lette dagli hub di Windows, senza svegliare i dispositivi: controller, velocità e bInterval.",
        "Ports read from Windows' hubs without waking the devices: controller, speed and bInterval.",
    ],
];
/// The mice, then the keyboards.
pub const SUPPORTED: [Both; 2] = [
    ["Mouse supportati", "Supported mice"],
    ["Tastiere supportate", "Supported keyboards"],
];
pub const NO_BOARD_TRIED: Both = [
    "Nessuna tastiera è stata ancora provata con l'app.",
    "No keyboard has been tried with the app yet.",
];
/// In the order of `Proof`, for the mice and for the keyboards.
pub const PROOFS: [[Both; 3]; 2] = [
    [
        ["Tutti", "All"],
        ["Verificati", "Verified"],
        ["Teorici", "In theory"],
    ],
    [
        ["Tutte", "All"],
        ["Verificate", "Verified"],
        ["Teoriche", "In theory"],
    ],
];
pub const VERIFIED: Both = ["Verificati", "Verified"];
pub const VERIFIED_TEXT: Both = [
    "Provati davvero con l'app, su un dispositivo vero.",
    "Really tried with the app, on a real device.",
];
pub const IN_THEORY: Both = ["Supporto teorico", "Supported in theory"];
pub const IN_THEORY_TEXT: Both = [
    "L'app conosce i comandi della loro famiglia, ma nessuno ha ancora provato questi modelli: qualcosa potrebbe non funzionare.",
    "The app knows the commands of their family, but nobody has tried them yet: something may not work.",
];
/// "{what}": one of the `SETS`.
pub const IT_SETS: Both = ["Si regolano: {what}.", "You can set: {what}."];
pub const SHARK_TRIED: Both = [
    "Provati: lettura di tutti i valori, batteria, DPI, frequenza e modalità del sensore. Gli altri valori non ancora.",
    "Tried: reading every value, battery, DPI, polling rate and sensor mode. The other values not yet.",
];
pub const SETS_SHARK: Both = [
    "DPI, livelli e luce, frequenza, sensore, attesa dei pulsanti e riposo, secondo il modello",
    "DPI, steps and light, polling rate, sensor, button debounce and sleep, depending on the model",
];
pub const SETS_SENSOR: Both = [
    "DPI, livelli, frequenza, sensore, attesa dei pulsanti e riposo, secondo il modello",
    "DPI, steps, polling rate, sensor, button debounce and sleep, depending on the model",
];
pub const SETS_ASUS_MICE: Both = [
    "DPI, livelli e luce, frequenza, movimenti raddrizzati, attesa dei pulsanti e riposo, secondo il modello",
    "DPI, steps and light, polling rate, straightened movements, button debounce and sleep, depending on the model",
];
pub const SETS_MICE: Both = ["DPI e frequenza", "DPI and polling rate"];
pub const SETS_MAGNETIC: Both = [
    "tasti salvati nella tastiera, luci, colore di ogni tasto, punto di attivazione e rilascio rapido",
    "keys saved in the keyboard, lights, color of each key, actuation point and rapid trigger",
];
pub const SETS_VIA: Both = [
    "tasti salvati nella tastiera e luci",
    "keys saved in the keyboard and lights",
];
pub const SETS_OWN: Both = [
    "luci, frequenza, riposo, tasto Windows, punto di attivazione e rilascio rapido, secondo il modello",
    "lights, polling rate, sleep, Windows key, actuation point and rapid trigger, depending on the model",
];
pub const SETS_ASUS: Both = ["luci", "lights"];
pub const MODELS_LOGITECH: Both = [
    "Quasi tutti quelli dal 2012 in poi",
    "Nearly all of those since 2012",
];
pub const MODELS_RAZER: Both = [
    "Molti modelli: l'app chiede al mouse cosa sa fare",
    "Many models: the app asks the mouse what it can do",
];
pub const FAMILY_VIA: Both = [
    "Tastiere compatibili con VIA",
    "Keyboards that VIA supports",
];
pub const MODELS_VIA: Both = [
    "Di ogni marca, se rispondono ai comandi di VIA",
    "Of every brand, if they answer VIA's commands",
];
pub const FAMILY_ASUS: Both = ["Portatili ASUS", "ASUS laptops"];
pub const MODELS_ASUS: Both = [
    "Quelli con la tastiera illuminata",
    "Those with a lit keyboard",
];
pub const EVERY_OTHER: Both = [
    "Con tutti gli altri mouse e tastiere puoi comunque cambiare tasti e pulsanti da Windows, regolare il puntatore, usare le macro e fare le prove.",
    "With every other mouse and keyboard you can still change keys and buttons from Windows, set the pointer, use macros and run the tests.",
];
pub const TELL_IT_WORKS: Both = [
    "Hai un modello con supporto teorico? Scrivici su Discord come va: se funziona, passa tra quelli verificati.",
    "Do you have one supported in theory? Tell us on Discord how it goes: if it works, it joins the verified ones.",
];
/// In the order of `KeyboardView`.
pub const KEYBOARD_VIEWS: [Both; 3] = [
    ["Tasti", "Keys"],
    ["Attivazione", "Actuation"],
    ["Luci", "Lights"],
];
/// In the order of `MouseView`.
pub const MOUSE_VIEWS: [Both; 3] = [
    ["Regolazioni", "Settings"],
    ["Profili", "Profiles"],
    ["Icona", "Icon"],
];
/// The buttons that open the test of a page, and the ones that leave it.
pub const TRY_KEYBOARD: Both = ["Prova la tastiera", "Test the keyboard"];
pub const TRY_MOUSE: Both = ["Prova il mouse", "Test the mouse"];
pub const BACK_KEYBOARD: Both = ["Torna alla tastiera", "Back to the keyboard"];
pub const BACK_MOUSE: Both = ["Torna al mouse", "Back to the mouse"];
pub const MACROS: Both = ["Macro", "Macros"];

pub const KEYS_HINT: Both = [
    "Clicca un tasto per scegliere cosa fa, o trascina un riquadro sul disegno per cambiarne tanti insieme. Con il tasto destro li spegni o li rimetti di base.",
    "Click a key to choose what it does, or drag a rectangle over the drawing to change many together. With a right click you turn them off or put them back to base.",
];
pub const BUTTONS_HINT: Both = [
    "Clicca un pulsante del disegno per scegliere cosa fa. Il sinistro resta un clic.",
    "Click a button of the drawing to choose what it does. The left one stays a click.",
];
/// In the order of `afla_core::input::MouseGroup`.
pub const MOUSE_GROUPS: [Both; 4] = [
    ["DPI", "DPI"],
    ["Sensore", "Sensor"],
    ["Pulsanti", "Buttons"],
    ["Puntatore", "Pointer"],
];
/// "{key}".
pub const THE_KEY: Both = ["Tasto {key}", "{key} key"];
/// As always, another key, nothing.
pub const DOES: [Both; 3] = [
    ["Come sempre", "As always"],
    ["Rimappa", "Remap"],
    ["Disattiva", "Turn off"],
];
/// In the order of `When`: what a key does without changes.
pub const DOES_OWN: [Both; 3] = [
    ["Fa il suo lavoro", "Does its own work"],
    ["Resta premuto, come sempre", "Stays down, as always"],
    ["Non succede altro", "Nothing more happens"],
];
pub const DOES_MANY: Both = [
    "Fanno cose diverse: quello che scegli vale per tutti.",
    "They do different things: what you choose goes for all.",
];
pub const NOTHING: Both = ["Niente", "Nothing"];
pub const WHAT_IT_DOES: Both = ["Cosa fa", "What it does"];
pub const MOMENT: Both = ["Quando", "When"];
/// In the order of `When`.
pub const MOMENTS: [Both; 3] = [
    ["Premuto", "Pressed"],
    ["Tenuto premuto", "Held down"],
    ["Rilasciato", "Released"],
];
pub const HOLD_MS: Both = ["Dopo", "After"];
pub const DEEPER: Both = [
    "A metà corsa e fino in fondo: solo con switch magnetici.",
    "Halfway and all the way down: only with magnetic switches.",
];
pub const DEEPER_THERE: Both = [
    "A metà corsa e fino in fondo: scegli Più azioni nella parte Attivazione.",
    "Halfway and all the way down: choose Several actions in the Actuation part.",
];
pub const DOES_NOTHING: Both = ["Non fa niente", "Does nothing"];
/// "{what}".
pub const DOES_THIS: Both = ["Diventa {what}", "Becomes {what}"];
pub const OFF_SHORT: Both = ["spento", "off"];
pub const PRESS_NEW: Both = ["Premi il nuovo tasto", "Press the new key"];
pub const PRESS_LISTENING: Both = [
    "Premi il tasto o la combinazione… Esc annulla",
    "Press the key or the shortcut… Esc cancels",
];
pub const NEW_KEY: Both = ["Nuovo tasto", "New key"];
pub const HELD_WITH: Both = ["Insieme a", "Together with"];
/// Ctrl, Shift, Alt, Win.
pub const HELD: [Both; 4] = [
    ["Ctrl", "Ctrl"],
    ["Maiusc", "Shift"],
    ["Alt", "Alt"],
    ["Win", "Win"],
];
pub const SPECIAL_KEYS: Both = ["Tasti speciali", "Special keys"];
pub const A_CLICK: Both = ["Clic del mouse", "Mouse click"];
/// In the order of `keys::Changed`.
pub const REMAPS: [Both; 3] = [
    ["Tasti cambiati", "Changed keys"],
    ["Pulsanti cambiati", "Changed buttons"],
    [
        "Tasti cambiati nella tastiera",
        "Keys changed in the keyboard",
    ],
];
pub const REMAPS_TEXT: [Both; 3] = [
    [
        "Valgono su ogni tastiera, finché l'app è aperta o accanto all'orologio.",
        "They work on every keyboard, while the app is open or by the clock.",
    ],
    [
        "Valgono su ogni mouse, finché l'app è aperta o accanto all'orologio.",
        "They work on every mouse, while the app is open or by the clock.",
    ],
    [
        "Restano nella tastiera: valgono anche senza l'app e su un altro PC.",
        "They stay in the keyboard: they also work without the app and on another PC.",
    ],
];
/// What Windows shows the app for that: the keys, and the buttons.
pub const REMAPS_SEES: [Both; 2] = [
    [
        "Per cambiare un tasto l'app deve vedere quelli che premi in ogni programma: non li salva e non li invia.",
        "To change a key the app has to see the ones you press in every program: it doesn't save them or send them.",
    ],
    [
        "Per cambiare un pulsante l'app deve vedere quelli che premi in ogni programma: non li salva e non li invia.",
        "To change a button the app has to see the ones you press in every program: it doesn't save them or send them.",
    ],
];
/// In programs run as administrator: in Base, in Pro, in Pro before the yes.
pub const REMAPS_ADMIN: [Both; 3] = [
    [
        "Nei programmi avviati come amministratore valgono solo in modalità Pro.",
        "In programs run as administrator they work only in Pro mode.",
    ],
    [
        "Valgono anche nei programmi avviati come amministratore.",
        "They also work in programs run as administrator.",
    ],
    [
        "Nei programmi avviati come amministratore per ora tornano come prima.",
        "In programs run as administrator they go back to normal for now.",
    ],
];
pub const REMAPS_THERE: Both = ["Usali anche lì", "Use them there too"];
pub const REMAPS_ELSEWHERE: Both = [
    "Tasti cambiati anche nei programmi amministratore",
    "Changed keys in administrator programs too",
];
pub const REMAPS_NOTE: Both = [
    "Alcuni giochi online non li ammettono: lì spegnili.",
    "Some online games don't allow them: turn them off there.",
];

/// The keys that change inside the keyboard, for the ones VIA can set up.
pub const KEYS_WHERE: Both = ["Dove", "Where"];
pub const KEYS_LAYER: Both = ["Quando premi", "When you press"];
pub const KEYS_INSIDE: Both = ["Tasti nella tastiera", "Keys in the keyboard"];
pub const WIRED_TEXT: Both = [
    "Clicca un tasto, o trascina un riquadro, per scegliere cosa fa. Resta nella tastiera: vale su ogni PC e nei giochi, anche senza l'app. I comandi sono pubblici, ma nessuno li ha ancora provati con l'app su una tastiera vera: dopo ogni modifica l'app rilegge il tasto.",
    "Click a key, or drag a rectangle, to choose what it does. It stays in the keyboard: it works on every PC and in games, also without the app. The commands are public, but nobody has tried them with the app on a real keyboard yet: after each change the app reads the key again.",
];
/// The key alone, and the key with Fn held.
pub const LAYER_ALONE: Both = ["Il tasto da solo", "The key alone"];
pub const LAYER_FN: Both = ["Con Fn", "With Fn"];
/// "{n}": one of the sets of keys of the keyboard.
pub const LAYER_NUMBER: Both = ["Strato {n}", "Layer {n}"];
/// "{n}": empty, or its number when there are more.
pub const KNOB_WAYS: [Both; 2] = [
    [
        "Manopola{n}, in senso antiorario",
        "Knob{n}, counterclockwise",
    ],
    ["Manopola{n}, in senso orario", "Knob{n}, clockwise"],
];
pub const AS_ALONE: Both = ["Come da solo", "Same as alone"];
pub const KEYBOARD_OWN: Both = ["Una funzione della tastiera", "A keyboard function"];
pub const KEYBOARD_OWN_SHORT: Both = ["funz.", "func."];
pub const ONLY_HERE: Both = ["Solo nella tastiera", "Only in the keyboard"];
pub const WIRED_KEY: Both = ["Tasto nella tastiera", "Key in the keyboard"];
pub const KEY_UNKNOWN: Both = [
    "La tastiera non può tenere questo tasto.",
    "The keyboard can't keep this key.",
];

/// "{name}": the keyboard.
pub const INSIDE_TITLE: Both = ["Dentro {name}", "Inside {name}"];
pub const INSIDE_TEXT: Both = [
    "Quello che la tastiera lascia regolare di sé, e resta anche su un altro PC. Nessuno ha ancora provato questi comandi con l'app: dopo ognuno l'app rilegge il valore.",
    "What the keyboard lets you set of itself, and it stays on another PC too. Nobody has tried these commands with the app yet: after each one the app reads the value again.",
];

pub fn inside(which: Inside) -> Both {
    match which {
        Inside::Rate => ["Frequenza", "Polling rate"],
        Inside::Wait => ["Attesa dei tasti", "Key debounce"],
        Inside::Together => ["Tutti i tasti insieme", "All keys together"],
        Inside::Lights => ["Spegni le luci dopo", "Turn the lights off after"],
        Inside::Sleep => ["Riposo", "Sleep"],
    }
}

/// What a keyboard with commands of its own lets change of itself.
pub fn knob(knob: Knob) -> Both {
    match knob {
        Knob::Brightness => light(Value::Brightness),
        Knob::Effect => light(Value::Effect),
        Knob::Speed => light(Value::Speed),
        Knob::Color => light(Value::Color),
        Knob::Rate => inside(Inside::Rate),
        Knob::Debounce => inside(Inside::Wait),
        Knob::Sleep => inside(Inside::Sleep),
        Knob::NoWindowsKey => ["Blocca il tasto Windows", "Block the Windows key"],
        Knob::Depth => ["Punto di attivazione", "Actuation point"],
        Knob::RapidTrigger => ["Rilascio rapido", "Rapid trigger"],
        Knob::Press => ["Corsa per premere", "Travel to press"],
        Knob::Release => ["Corsa per rilasciare", "Travel to let go"],
    }
}

pub fn knob_text(knob: Knob) -> Both {
    match knob {
        Knob::Rate => inside_text(Inside::Rate),
        Knob::Debounce => inside_text(Inside::Wait),
        Knob::Sleep => inside_text(Inside::Sleep),
        Knob::NoWindowsKey => [
            "Così un gioco non si chiude se lo premi per sbaglio.",
            "So a game doesn't close if you press it by mistake.",
        ],
        Knob::Depth => [
            "Quanto deve scendere un tasto per contare: vale per tutti i tasti.",
            "How far a key goes down before it counts: the same for every key.",
        ],
        Knob::RapidTrigger => [
            "Un tasto torna pronto appena inizia a salire, senza arrivare in cima. Vale per tutti i tasti.",
            "A key is ready again as soon as it starts to rise, without reaching the top. The same for every key.",
        ],
        _ => ["", ""],
    }
}

/// The name of an effect, from the one in English.
pub fn effect(name: &'static str) -> Both {
    let italian = match name {
        "Off" => "Spento",
        "Static" => "Fisso",
        "Breathing" | "Breath" => "Respiro",
        "Wave" => "Onda",
        "Color cycle" => "Tutti i colori",
        "Rainbow" => "Arcobaleno",
        "Reactive" => "Alla pressione",
        "Ripple" => "Cerchi",
        "Starry night" | "Starry Night" => "Stelle",
        "Rain" => "Pioggia",
        "Spectral Cycle" => "Ciclo dei colori",
        "Left and Right Surf" => "Onde a destra e a sinistra",
        "Snake" => "Serpente",
        "Magnetic" => "Magnetico",
        "Rotate" => "Rotazione",
        "Middle Surf" => "Onde dal centro",
        "Colorful Fountain" => "Fontana colorata",
        "Cross Surf" => "Onde incrociate",
        "Traffic" => "Traffico",
        "Rippling" => "Increspature",
        "Dance Macabre" => "Danza macabra",
        "Random Fountain" => "Fontana casuale",
        "Love" => "Amore",
        "Always On" | "Constant On" => "Sempre acceso",
        "Raindrop" => "Goccia di pioggia",
        "Press Action" => "Al tocco",
        "Converge" => "Convergenza",
        "Sine Wave" => "Onda sinusoidale",
        "Kaleidoscope" => "Caleidoscopio",
        "Line Wave" => "Onda lineare",
        "User Picture" => "Immagine tua",
        "Circle Wave" => "Onda circolare",
        "Dazzling" => "Abbagliante",
        "Rain Down" => "Pioggia che cade",
        "Meteor" => "Meteora",
        "Press Action Off" => "Spento al tocco",
        "Music Follow 2" => "A ritmo di musica 2",
        "Music Follow 3" => "A ritmo di musica 3",
        "Screen Color" => "Colori dello schermo",
        "Train" => "Treno",
        "Fireworks" => "Fuochi d'artificio",
        "Custom" => "Personalizzato",
        "Key Ripple" => "Cerchi dal tasto",
        "Marquee" => "Luci che scorrono",
        "Click Highlight" => "Tasto premuto acceso",
        "Bloom" | "Blossom" => "Fioritura",
        "Breathing Rhythm" => "Respiro a ritmo",
        "Hue Wave" => "Onda di tinte",
        "Instant Flash" => "Lampo",
        "Spinning Windmill" => "Mulino che gira",
        "Rain Curtain" => "Tenda di pioggia",
        "Rain Walk" => "Passeggiata nella pioggia",
        "Pixel Flow" => "Flusso di pixel",
        "Snow Trace" => "Tracce sulla neve",
        "Horizontal Cycle" => "Ciclo orizzontale",
        "Trigger" => "Attivazione",
        "Rainbow Wheel" => "Ruota arcobaleno",
        "Stars" => "Stelle",
        "Snow" => "Neve",
        "Flow" => "Flusso",
        "Shadow" => "Ombra",
        "Left-Right Scan" => "Scansione a destra e a sinistra",
        "Windmill" => "Mulino",
        "Waterfall" => "Cascata",
        "Vortex" => "Vortice",
        "Spectrum" => "Spettro",
        "Ripple Row" => "Cerchi sulla riga",
        "Raindrops" => "Gocce di pioggia",
        "Twinkle" => "Luccichio",
        "Stream" => "Corrente",
        "Center Wave" => "Onda dal centro",
        "Center Flash" => "Lampo dal centro",
        "Rainbow Wave" => "Onda arcobaleno",
        "Spectrum Cycle" => "Ciclo dello spettro",
        "Trail" => "Scia",
        "Starlight" => "Luce di stelle",
        "Digital Rain" => "Pioggia digitale",
        "Mixed Flow" => "Flusso misto",
        "Horizontal Scan" => "Scansione orizzontale",
        "Radial Pulse" => "Impulso dal centro",
        "Spiral" => "Spirale",
        "Reverse Glow" => "Luce al contrario",
        "Gather" => "Raccolta",
        "Running Light" => "Luce che corre",
        "Starlit" => "Cielo stellato",
        "Heatup" => "Riscaldamento",
        "Lap" => "Giro",
        "Light Wave" => "Onda di luce",
        "Steady Stream" => "Corrente costante",
        "Start Up" => "Avvio",
        "Area Reactive" => "Zona alla pressione",
        "Line Reactive" => "Riga alla pressione",
        "Scanning" => "Scansione",
        "Heartbeat" => "Battito",
        "Fluxay" => "Luce fluida",
        "Heart Breath" => "Respiro a cuore",
        "Moon Breath" => "Respiro a luna",
        "Star Breath" => "Respiro a stella",
        "Wave 2" => "Onda 2",
        "Horiz Wave" => "Onda orizzontale",
        "Vert Wave" => "Onda verticale",
        "Center Spread" => "Dal centro",
        "Star Twinkle" => "Stelle che luccicano",
        "RainbowCycle" => "Ciclo arcobaleno",
        "Disco" => "Discoteca",
        "Linear Grad" => "Sfumatura",
        "Bottom Up" => "Dal basso",
        "Recip Rebound" => "Rimbalzo",
        "Center Spin" => "Giro dal centro",
        "Diag Flow" => "Flusso in diagonale",
        "Laser Rain" => "Pioggia di laser",
        "Dot Twinkle" => "Punti che luccicano",
        "Triangle Bounce" => "Triangolo che rimbalza",
        "Solid Ripple" => "Cerchi pieni",
        "Key Trail" => "Scia dal tasto",
        "Key Firework" => "Fuochi dal tasto",
        "Key Beam" => "Raggio dal tasto",
        // The same in Italian: Laser, Neon, Aurora.
        _ => name,
    };
    [italian, name]
}

pub fn inside_text(which: Inside) -> Both {
    match which {
        Inside::Rate => [
            "Quante volte al secondo parla con il PC. Quando la cambi la tastiera si scollega per un attimo.",
            "How many times a second it speaks to the PC. The keyboard disconnects for a moment when you change it.",
        ],
        Inside::Wait => [
            "Quanto aspetta prima di accettare un'altra pressione. Alzala se un tasto scrive due volte.",
            "How long it waits before taking another press. Raise it if a key types twice.",
        ],
        Inside::Together => [
            "Ogni tasto conta, quanti ne premi. Spento: al massimo sei insieme, per vecchi computer e console.",
            "Every key counts, however many you press. Off: six together at most, for old computers and consoles.",
        ],
        Inside::Lights => [
            "Senza toccare un tasto, quando usa la batteria.",
            "With no key pressed, when it runs on battery.",
        ],
        Inside::Sleep => [
            "Poi si addormenta per risparmiare batteria. Il primo tasto la sveglia.",
            "Then it sleeps to save battery. The first key wakes it.",
        ],
    }
}

/// The keys no drawing has, in the order of `remap::MEDIA`.
pub const MEDIA: [Both; 8] = [
    ["Volume +", "Volume up"],
    ["Volume −", "Volume down"],
    ["Muto", "Mute"],
    ["Play / Pausa", "Play / Pause"],
    ["Brano dopo", "Next track"],
    ["Brano prima", "Previous track"],
    ["Stop", "Stop"],
    ["Calcolatrice", "Calculator"],
];
/// What a button does by itself.
pub fn click_of(which: Button) -> Both {
    match which {
        Button::Left => ["Clic sinistro", "Left click"],
        Button::Right => ["Clic destro", "Right click"],
        Button::Middle => ["Clic della rotella", "Wheel click"],
        Button::Back => ["Pulsante Indietro", "Back button"],
        Button::Forward => ["Pulsante Avanti", "Forward button"],
    }
}

pub const START: Both = ["Avvia la prova", "Start the test"];
pub const STOP: Both = ["Ferma", "Stop"];
pub const RESET: Both = ["Azzera", "Clear"];

pub const KEYS_TEXT: Both = [
    "Premi i tasti uno alla volta: si colorano quelli che funzionano. La prova ascolta solo mentre è in corso e solo con la finestra dell'app davanti. Non salva niente.",
    "Press the keys one at a time: the ones that work light up. The test listens only while it runs and only while the app's window is in front. Nothing is saved.",
];
pub const KEYS_ON: Both = [
    "Ti ascolto. Finché questa finestra è davanti nessun tasto esce da qui: né Win, né Alt + Tab, né i tasti multimediali, né le scorciatoie di altri programmi. Solo Ctrl + Alt + Canc resta a Windows. Per uscire premi Ferma o tieni premuto Esc per un secondo e mezzo. Qui i tasti cambiati e quelli opposti fanno il loro lavoro di sempre.",
    "Listening. While this window is in front no key leaves it: not Win, Alt + Tab, the media keys or other programs' shortcuts. Only Ctrl + Alt + Del still belongs to Windows. To leave press Stop, or hold Esc for a second and a half. Here changed keys and opposite keys do their usual work.",
];
pub const FN_TEXT: Both = [
    "Fn si colora solo se la tastiera lo dice al PC, come fanno i portatili ASUS. Molte lo usano solo al loro interno: se resta spento, non è rotto.",
    "Fn lights up only if the keyboard tells the PC, as ASUS laptops do. Many use it only inside themselves: if it stays dark, it isn't broken.",
];
pub const FN_CHOSEN: Both = [
    "Fn lavora dentro la tastiera e Windows non lo sente: da qui il suo compito non si può cambiare.",
    "Fn works inside the keyboard and Windows never hears it: what it does can't be changed from here.",
];
pub const LOST: Both = [
    "Prova fermata: un'altra finestra è passata davanti. Quello che hai provato è ancora qui.",
    "Test stopped: another window came to the front. What you tried is still here.",
];
pub const BOARD: Both = ["La tua tastiera", "Your keyboard"];
pub const BOARD_TEXT: Both = [
    "Windows non sa com'è fatta: scegli tu, e il disegno la segue.",
    "Windows can't tell what it's like: choose, and the drawing follows.",
];
pub const BOARD_LAPTOP: Both = ["Tastiera del portatile", "Laptop keyboard"];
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
    ["Rotella", "Wheel"],
    ["Indietro", "Back"],
    ["Avanti", "Forward"],
];
/// "{n}": clicks heard.
pub const HEARD_ONE: Both = ["1 clic", "1 click"];
pub const HEARD_MANY: Both = ["{n} clic", "{n} clicks"];
/// "{n}".
pub const DOUBLE: Both = ["{n} doppi", "{n} double"];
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

pub fn setting(which: Setting) -> Both {
    match which {
        Setting::PointerSpeed => ["Velocità del puntatore", "Pointer speed"],
        Setting::WheelLines => ["Righe per scatto", "Lines per notch"],
        Setting::DoubleClick => ["Tempo del doppio clic", "Double click time"],
        Setting::SwapButtons => ["Scambia sinistro e destro", "Swap left and right"],
        Setting::RepeatDelay => ["Attesa prima di ripetere", "Wait before repeating"],
        Setting::RepeatSpeed => ["Velocità di ripetizione", "Repeat speed"],
    }
}

pub fn setting_text(which: Setting) -> Both {
    match which {
        Setting::PointerSpeed => [
            "Con l'accelerazione spenta, 10 è il valore più preciso.",
            "With acceleration off, 10 is the most precise value.",
        ],
        Setting::WheelLines => [
            "Quanto scorre la pagina a ogni scatto della rotella.",
            "How far the page scrolls at each notch of the wheel.",
        ],
        Setting::DoubleClick => [
            "Quanto tempo hai tra un clic e l'altro. Alzalo se i doppi clic non ti riescono.",
            "How long you have between the two clicks. Raise it if your double clicks don't work.",
        ],
        Setting::SwapButtons => [
            "Per chi usa il mouse con la sinistra.",
            "For those who use the mouse with their left hand.",
        ],
        Setting::RepeatDelay => [
            "Quanto lo tieni premuto prima che si ripeta.",
            "How long you hold it before it repeats.",
        ],
        Setting::RepeatSpeed => [
            "Quante lettere scrive mentre lo tieni premuto.",
            "How many letters it types while you hold it.",
        ],
    }
}
/// About how many times a second a held key repeats: "{n}".
pub const A_SECOND: Both = ["~{n} al s", "~{n} per s"];
/// "{n}": lines at each notch of the wheel.
pub const LINES_ONE: Both = ["1 riga", "1 line"];
pub const LINES_MANY: Both = ["{n} righe", "{n} lines"];
pub const LINES_SCREEN: Both = ["1 schermata", "1 screen"];

pub const POINTER_TEXT: Both = [
    "Impostazioni di Windows: valgono subito, per ogni mouse e per il touchpad.",
    "Windows' own settings: they apply at once, to every mouse and to the touchpad.",
];
pub const REPEATING: Both = ["Ripetizione dei tasti", "Key repeat"];
pub const REPEATING_TEXT: Both = [
    "Quando tieni premuto un tasto. Vale subito, per ogni tastiera.",
    "When you hold a key down. It applies at once, to every keyboard.",
];
pub const ACCELERATION: Both = ["Accelerazione del puntatore", "Pointer acceleration"];
pub const ACCELERATION_TEXT: Both = [
    "Più muovi veloce il mouse, più strada fa. Per mirare è meglio spenta. È la stessa voce di Tweak.",
    "The faster you move the mouse, the farther the pointer goes. Off is better for aiming. It's the same item as in Tweaks.",
];
pub const BACK: Both = ["Rimetti com'era", "Put it back"];
pub const RESTORED: Both = ["Valori di prima rimessi", "Values from before put back"];

pub const MACROS_TEXT: Both = [
    "Tasti, clic, trascinamenti e rotella che si ripetono da soli, ovunque, in un programma o in una finestra. Funzionano mentre AFLA TWEAKS è aperta, anche ridotta a icona.",
    "Keys, clicks, drags and wheel that repeat by themselves, everywhere, in one program or in one window. They work while AFLA TWEAKS is open, even minimized.",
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
pub const CREATE: Both = ["Crea macro", "Create a macro"];
pub const RECORDING: Both = ["Registro i tasti…", "Recording the keys…"];
pub const RECORDING_TEXT: Both = [
    "Scrivi quello che la macro deve ripetere. Per finire premi Ferma, clicca un campo o tieni premuto Esc per un secondo e mezzo.",
    "Type what the macro must repeat. To finish press Stop, click a field, or hold Esc for a second and a half.",
];
pub const NOTHING_YET: Both = ["Ancora nessun tasto.", "No keys yet."];
/// "{n}" steps, "{time}" seconds.
pub const LENGTH: Both = ["{n} passi in {time} s", "{n} steps in {time} s"];
/// The same, for one step.
pub const LENGTH_ONE: Both = ["1 passo in {time} s", "1 step in {time} s"];
pub const NAME: Both = ["Nome (facoltativo)", "Name (optional)"];
pub const STARTS_WITH: Both = ["Parte con", "Starts with"];
pub const TRIGGER_NONE: Both = ["Scegli un tasto", "Choose a key"];
pub const TRIGGER_TEXT: Both = [
    "Premi il tasto o la combinazione che deve farla partire. Esc annulla.",
    "Press the key or the shortcut that must start it. Esc cancels.",
];
pub const STOPS_WITH: Both = ["Si ferma con", "Stops with"];
/// What stops it is what starts it.
pub const SAME_KEY: Both = ["Lo stesso", "The same"];
pub const STOP_KEY_TEXT: Both = [
    "Premi il tasto o la combinazione che deve fermarla. Esc annulla.",
    "Press the key or the shortcut that must stop it. Esc cancels.",
];
/// "{key}": the shortcut that only stops it, in the list.
pub const STOPS_AT: Both = ["Ferma: {key}", "Stop: {key}"];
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
        "Si ripete senza fine, finché non la fermi.",
        "It repeats without end, until you stop it.",
    ],
];
/// "{n}".
pub const TIMES: Both = ["{n} volte", "{n} times"];
pub const HOW_MANY: Both = ["Volte", "Times"];
pub const GAP: Both = ["Pausa tra una volta e l'altra", "Pause between times"];
pub const WAIT: Both = ["Attesa prima", "Wait before"];
pub const HOLD: Both = ["Quanto resta premuto", "How long it's held"];
pub const LASTS: Both = ["Durata", "How long it takes"];
pub const NOTCHES: Both = ["Scatti della rotella", "Notches of the wheel"];
pub const A_KEY: Both = ["Tasto", "Key"];
pub const BUTTON_TEXT: Both = [
    "Quel pulsante del mouse fa anche quello che faceva prima, per esempio Indietro nel browser.",
    "That mouse button also does what it did before, such as Back in the browser.",
];
pub const BUTTON: Both = ["Pulsante", "Button"];
pub const HOW_MANY_CLICKS: Both = ["Quanti clic", "How many clicks"];
/// One, two or three clicks.
pub const CLICKS: [Both; 3] = [
    ["Clic", "Click"],
    ["Doppio clic", "Double click"],
    ["Triplo clic", "Triple click"],
];
pub const RIGHT_CLICK: Both = ["Clic destro", "Right click"];
pub const DRAG: Both = ["Trascina", "Drag"];
pub const MOVE: Both = ["Sposta", "Move"];
pub const WHEEL_STEP: Both = ["Rotella", "Wheel"];
pub const WHEEL_WAY: Both = ["Verso", "Direction"];
pub const WHEEL_UP: Both = ["Su", "Up"];
pub const WHEEL_DOWN: Both = ["Giù", "Down"];

pub fn button(which: Button) -> Both {
    match which {
        Button::Left => ["Sinistro", "Left"],
        Button::Right => ["Destro", "Right"],
        Button::Middle => ["Centrale", "Middle"],
        Button::Back => ["Indietro", "Back"],
        Button::Forward => ["Avanti", "Forward"],
    }
}

/// The buttons of the mouse that can start a macro.
pub fn starting_button(which: Button) -> Both {
    match which {
        Button::Middle => ["Rotella premuta", "Wheel button"],
        Button::Back => ["Laterale indietro", "Back button"],
        Button::Forward => ["Laterale avanti", "Forward button"],
        other => button(other),
    }
}

pub const WHERE: Both = ["Dove", "Where"];
/// Everywhere, with the program in front, in its window.
pub const WAYS: [Both; 3] = [
    ["Ovunque", "Everywhere"],
    ["Solo in un programma", "Only in one program"],
    ["In una finestra, mouse libero", "In a window, mouse free"],
];
pub const WAYS_TEXT: [Both; 3] = [
    [
        "Usa il tuo mouse e la tua tastiera, nella finestra che hai davanti.",
        "It uses your mouse and keyboard, in the window in front of you.",
    ],
    [
        "Parte solo quando quel programma è davanti e si ferma se passi a un altro.",
        "It starts only while that program is in front, and stops if you switch to another.",
    ],
    [
        "Clicca in quella finestra anche se è dietro le altre, mentre usi il mouse per altro. Non può essere ridotta a icona. Molti giochi ignorano questi clic: prova con Avvia.",
        "It clicks in that window even behind the others, while you use the mouse for something else. It can't be minimized. Many games ignore these clicks: try it with Start.",
    ],
];
pub const PROGRAM_CHOOSE: Both = ["Scegli il programma", "Choose the program"];
pub const OTHER_PROGRAM: Both = ["Cambia", "Change"];
pub const STEPS_OF_MACRO: Both = ["Passi", "Steps"];
pub const STEPS_NONE: Both = [
    "Aggiungi il primo: scegli i punti su un'immagine, usa un pulsante o registra i tasti.",
    "Add the first one: choose the places on a picture, use a button or record the keys.",
];
pub const STEPS_LEGEND: Both = [
    "Clicca un passo per cambiarlo; con Ctrl o Maiusc ne scegli più di uno. Clic destro per eliminarlo. I nuovi vanno dopo quello scelto, oppure in fondo. ↓ tasto premuto, ↑ lasciato.",
    "Click a step to change it; with Ctrl or Shift you choose more than one. Right click to delete it. New ones go after the chosen one, or at the end. ↓ key pressed, ↑ let go.",
];
pub const STEP_SEARCH: Both = [
    "Cerca un tasto, un clic o una posizione (420, 310)",
    "Search a key, a click or a place (420, 310)",
];
pub const STEP_NOT_FOUND: Both = ["Nessun passo trovato.", "No step found."];
pub const MACRO_SEARCH: Both = [
    "Cerca una macro per nome, tasto o posizione",
    "Search a macro by name, key or place",
];
pub const MACRO_NOT_FOUND: Both = ["Nessuna macro trovata.", "No macro found."];
pub const CHOOSE_ALL: Both = ["Scegli tutti", "Choose all"];
pub const CHOOSE_NONE: Both = ["Togli la scelta", "Clear the choice"];
pub const STEPS_CHOSEN: Both = ["{n} passi scelti", "{n} steps chosen"];
pub const STEPS_TOGETHER: Both = [
    "Quello che cambi qui vale per tutti quelli che ce l'hanno.",
    "What you change here goes to all the ones that have it.",
];
pub const DIFFERENT: Both = [
    "Ora sono diversi: qui vedi il primo.",
    "They differ now: this is the first one.",
];
pub const REKEY: Both = ["Cambia tasto", "Change key"];
pub const REKEYING: Both = [
    "Premi il nuovo tasto. Esc annulla.",
    "Press the new key. Esc cancels.",
];
pub const LOOK: Both = ["Scegli i punti", "Choose the places"];
pub const LOOK_AGAIN: Both = ["Aggiorna l'immagine", "New picture"];
pub const LOOK_CLOSE: Both = ["Chiudi l'immagine", "Close the picture"];
pub const GESTURES: Both = [
    "Fai qui quello che la macro deve fare: clic, doppio clic, clic destro o trascinamento. Ogni gesto diventa un passo. L'immagine non si salva.",
    "Do here what the macro must do: click, double click, right click or drag. Each gesture becomes a step. The picture isn't saved.",
];
pub const PLACE_AGAIN: Both = [
    "Clicca il punto del passo scelto. Se è un trascinamento, trascina.",
    "Click the place of the chosen step. If it's a drag, drag.",
];
pub const PLACE_CHOOSE: Both = ["Scegli il punto", "Choose the place"];
pub const PLACE_CHANGE: Both = ["Cambia punto", "Change place"];
pub const START_IT: Both = ["Avvia", "Start"];
pub const PLAYS: Both = ["In esecuzione", "Playing"];
pub const NOT_OPEN: Both = [
    "Il programma non è aperto: aprilo e riprova.",
    "The program isn't open: open it and try again.",
];
pub const MINIMIZED: Both = [
    "La finestra è ridotta a icona: riaprila, può restare dietro le altre.",
    "The window is minimized: open it again, it can stay behind the others.",
];
pub const AS_ADMIN: Both = [
    "Quel programma è avviato come amministratore e non accetta tasti e clic da AFLA TWEAKS.",
    "That program runs as administrator and doesn't take keys and clicks from AFLA TWEAKS.",
];
pub const EARLIER: Both = ["Prima", "Earlier"];
pub const LATER: Both = ["Dopo", "Later"];
pub const REMOVE: Both = ["Togli", "Remove"];
pub const ADDING: Both = [
    "Premi il tasto da aggiungere. Esc annulla.",
    "Press the key to add. Esc cancels.",
];
pub const SAVE: Both = ["Salva", "Save"];
pub const DISCARD: Both = ["Scarta", "Discard"];
pub const EDIT: Both = ["Modifica", "Change"];

pub fn problem(which: Problem) -> Both {
    match which {
        Problem::NoKeys => ["Aggiungi almeno un passo.", "Add at least one step."],
        Problem::NoTrigger => [
            "Scegli il tasto che la fa partire.",
            "Choose the key that starts it.",
        ],
        Problem::Reserved => [
            "F12 ed Esc non si possono usare: scegli un altro tasto.",
            "F12 and Esc can't be used: choose another key.",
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
        Problem::NoStop => [
            "Scegli il tasto che la ferma.",
            "Choose the key that stops it.",
        ],
        Problem::StopsItself => [
            "Il tasto che la ferma è anche dentro la macro: si fermerebbe da sola.",
            "The key that stops it is also inside the macro: it would stop itself.",
        ],
        // "{name}": the other macro.
        Problem::Used(_) => [
            "La macro «{name}» usa già questa scorciatoia: scegli un altro tasto.",
            "The macro \"{name}\" already uses this shortcut: choose another key.",
        ],
        Problem::NoProgram => ["Scegli il programma.", "Choose the program."],
        Problem::NoPlace => [
            "In una finestra col mouse libero ogni clic ha bisogno del suo punto: scegli il passo e premi Scegli il punto.",
            "In a window with the mouse free each click needs its place: choose the step and press Choose the place.",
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
    "Finché l'app resta aperta puoi riaverla con Annulla, in alto.",
    "While the app stays open you can have it back with Undo, at the top.",
];
pub const TAKEN: Both = [
    "Un altro programma usa già questo tasto: qui non funziona.",
    "Another program already uses this key: it doesn't work here.",
];
pub const STOP_TAKEN: Both = [
    "Un altro programma usa già il tasto che la ferma: per ora la fermi con quello che la avvia.",
    "Another program already uses the key that stops it: for now the one that starts it stops it.",
];
/// Kept in the list, but it doesn't play.
pub const RESTS: Both = ["Spenta", "Off"];
pub const HOW_TO_STOP: Both = [
    "Per fermare una macro premi il tasto scelto per fermarla, di base lo stesso che la avvia, oppure Ferma. Mentre le macro sono attive i loro tasti non arrivano agli altri programmi; i pulsanti del mouse sì. Nei programmi avviati come amministratore non funzionano. Se un gioco, o il suo anti-cheat, rifiuta i tasti mandati da un programma, lì una macro non può funzionare: AFLA TWEAKS non aggira gli anti-cheat.",
    "To stop a macro press the key chosen to stop it, the same that starts it unless you change it, or Stop. While macros are on their keys don't reach other programs; mouse buttons do. They don't work in programs run as administrator. If a game, or its anti-cheat, refuses the keys a program sends, a macro can't work there: AFLA TWEAKS doesn't get around anti-cheats.",
];

/// "{what}": the last thing changed.
pub const UNDO_LAST: Both = ["Annulla: {what}", "Undo: {what}"];
pub const UNDO_ONE: Both = ["Annulla l'ultima modifica", "Undo the last change"];
pub const TYPE_IT: Both = ["scrivi il valore", "type the value"];
/// "{value}": what the app suggests.
pub const ADVISED: Both = ["Consigliato: {value}", "Suggested: {value}"];
/// "{value}": what the app suggests, on the button that sets it.
pub const ADVISED_USE: Both = ["Usa {value}, consigliato", "Use {value}, suggested"];
pub const ON: Both = ["Attivo", "On"];
pub const OFF: Both = ["Spento", "Off"];
pub const NEVER: Both = ["Mai", "Never"];

pub const YOUR_MOUSE: Both = ["Il tuo mouse", "Your mouse"];

/// "{n}": the top of the chart.
pub const PACE_CHART: Both = [
    "Ultimi 6 secondi. La cima del grafico è {n} Hz.",
    "The last 6 seconds. The top of the chart is {n} Hz.",
];
/// "{n}": the rate chosen in the mouse.
pub const RATE_SET: Both = ["Impostata: {n} Hz", "Set to {n} Hz"];
pub const PACE_USUAL: Both = ["Tra un segnale e l'altro", "Between two signals"];
/// "{n}" milliseconds.
pub const PACE_WORST: Both = ["Attesa più lunga: {n} ms", "Longest wait: {n} ms"];
pub const PACE_MISSING: Both = ["Segnali persi", "Missing signals"];
pub const PACE_MISSING_TEXT: Both = [
    "Turni saltati mentre lo muovi veloce. Fino all'1% è normale.",
    "Turns skipped while you move it fast. Up to 1% is normal.",
];
pub const PACE_MISSING_WHOLE: Both = [
    "Segnali persi: a 1000 Hz il mouse ha un turno ogni millesimo di secondo per dire dove si trova. Se si muove e salta un turno, quel segnale è perso; quelli arrivati in ritardo non contano. Dal 5% in su il puntatore può andare a scatti: avvicina il ricevitore, prova un'altra presa USB o abbassa la frequenza.",
    "Missing signals: at 1000 Hz the mouse has a turn every thousandth of a second to say where it is. If it moves and skips a turn, that signal is missing; the late ones don't count. From 5% up the pointer may stutter: move the receiver closer, try another USB socket or lower the rate.",
];
pub const DELAY: Both = ["Ritardo del segnale", "Signal delay"];
pub const DELAY_TEXT: Both = [
    "L'attesa media prima di partire verso il PC.",
    "The usual wait before it leaves for the PC.",
];
pub const DELAY_WHOLE: Both = [
    "Il ritardo completo, dal clic allo schermo, un programma da solo non lo può misurare: serve uno strumento con un sensore di luce.",
    "The whole delay, from the click to the screen, can't be measured by a program alone: it takes a tool with a light sensor.",
];

pub const READ_AGAIN: Both = ["Rileggi", "Read again"];
pub const READING: Both = ["Leggo il mouse…", "Reading the mouse…"];
/// A mouse or a keyboard the app doesn't know, and how to have it added.
pub const NOT_YET: Both = ["Non ancora supportato", "Not supported yet"];
pub const MOUSE_NOT_YET: Both = [
    "Questo mouse non è ancora supportato: l'app non ne cambia DPI e sensore e non ne legge la batteria. Se vuoi, i pulsanti li cambia l'app da Windows. Se prima lo riconosceva, forse dorme: muovilo e rileggi.",
    "This mouse isn't supported yet: the app can't change its DPI and sensor or read its battery. If you want, the app changes the buttons from Windows. If the app knew it before, it may be asleep: move it and read again.",
];
pub const BOARD_NOT_YET: Both = [
    "Questa tastiera non è ancora supportata: l'app non sa cambiarne le luci e la memoria interna. Se vuoi, i tasti li cambia l'app da Windows. La prova funziona lo stesso.",
    "This keyboard isn't supported yet: the app can't change its lights and its own memory. If you want, the app changes the keys from Windows. The test works all the same.",
];
/// Keys, then buttons: what the user accepts for a device not supported yet.
pub const BY_APP: [Both; 2] = [
    [
        "Vuoi cambiare i tasti con l'app?",
        "Do you want to change the keys with the app?",
    ],
    [
        "Vuoi cambiare i pulsanti con l'app?",
        "Do you want to change the buttons with the app?",
    ],
];
pub const BY_APP_TEXT: [Both; 2] = [
    [
        "Le modifiche non restano nella tastiera: valgono finché l'app è aperta o accanto all'orologio. Per sostituire un tasto l'app deve vedere quelli che premi in ogni programma: non li salva e non li invia. Alcuni giochi online non ammettono i tasti cambiati.",
        "The changes don't stay in the keyboard: they work while the app is open or by the clock. To replace a key the app has to see the ones you press in every program: it doesn't save them or send them. Some online games don't allow changed keys.",
    ],
    [
        "Le modifiche non restano nel mouse: valgono finché l'app è aperta o accanto all'orologio. Per sostituire un pulsante l'app deve vedere quelli che premi in ogni programma: non li salva e non li invia. Alcuni giochi online non ammettono i pulsanti cambiati.",
        "The changes don't stay in the mouse: they work while the app is open or by the clock. To replace a button the app has to see the ones you press in every program: it doesn't save them or send them. Some online games don't allow changed buttons.",
    ],
];
pub const BY_APP_YES: Both = ["Fallo con l'app", "Do it with the app"];
/// Below the drawn keyboard, for a key chosen before the yes.
pub const BY_APP_FIRST: Both = [
    "Per cambiare i tasti premi prima \"Fallo con l'app\", qui sopra.",
    "To change the keys, press \"Do it with the app\" above first.",
];
pub const TELL_US: Both = [
    "Vuoi che sia supportato? Entra nel server Discord e scrivici marca e modello.",
    "Do you want it supported? Join the Discord server and tell us the brand and the model.",
];
pub const UNKNOWN_MOUSE: Both = [
    "DPI e luci di questo mouse si cambiano dal programma del produttore. Pulsanti, puntatore e prova funzionano con tutti.",
    "Change this mouse's DPI and lights in the maker's program. Buttons, pointer and test work with every mouse.",
];
pub const ASLEEP: Both = [
    "Il mouse dorme o è spento: muovilo e l'app lo rilegge da sola.",
    "The mouse is asleep or off: move it and the app reads it again by itself.",
];
pub const BUSY: Both = [
    "Un altro programma tiene occupato il mouse: chiudi quello del produttore e rileggi.",
    "Another program keeps the mouse for itself: close the maker's one and read again.",
];
pub const REFUSED: Both = [
    "Questo mouse non accetta la richiesta.",
    "This mouse doesn't accept the request.",
];
pub const OTHER_MOUSE: Both = [
    "Il valore è di un altro mouse: collegalo e riprova.",
    "The value belongs to another mouse: connect it and try again.",
];
pub const ON_CABLE: Both = ["Collegato con il cavo", "Connected by cable"];
pub const ON_RECEIVER: Both = ["Collegato con il ricevitore", "Connected by receiver"];
pub const UNTRIED: Both = [
    "Nessuno ha ancora provato questo modello con l'app: i comandi sono quelli pubblici della sua famiglia. Dopo ogni modifica l'app rilegge il valore e ti avvisa se il mouse non l'ha preso.",
    "Nobody has tried this model with the app yet: the commands are the public ones of its family. After every change the app reads the value again and tells you if the mouse didn't take it.",
];
/// "{name}": the game.
pub const PLAYING: Both = [
    "Adesso il mouse usa il profilo di {name}. Quando lo chiudi tornano i valori di prima.",
    "The mouse is using the profile of {name} now. The values from before come back when you close it.",
];
pub const MOUSE_LOCKED: Both = [
    "Questo mouse segue le impostazioni salvate dentro di sé dal programma del produttore, e l'app non le tocca. Per cambiarle qui, spegni in quel programma la memoria del mouse.",
    "This mouse follows the settings its maker's program saved inside it, and the app leaves them alone. To change them here, turn off the mouse's own memory in that program.",
];
pub const MOUSE_RESTORED: Both = ["Mouse com'era prima", "Mouse as it was before"];

pub const MOUSE_SETTINGS_TEXT: Both = [
    "Restano dentro il mouse, anche su un altro PC.",
    "They stay inside the mouse, on another PC too.",
];
pub const RATE_SHORT: Both = ["Frequenza", "Polling rate"];
pub const DPI_USUAL: Both = ["Più usati", "Most used"];

pub const DPI_TITLE: Both = ["DPI", "DPI"];
pub const DPI_TEXT: Both = [
    "Quanta strada fa il puntatore. Molti giocatori stanno tra 800 e 1600. Clicca il numero per scriverlo.",
    "How far the pointer goes. Many players stay between 800 and 1600. Click the number to type it.",
];
pub const STEPS: Both = ["Livelli", "Levels"];
/// For a mouse without lights, and for one with them.
pub const STEPS_TEXT: [Both; 2] = [
    [
        "Il tasto DPI del mouse passa da un livello all'altro.",
        "The mouse's DPI button goes from one level to the next.",
    ],
    [
        "Il tasto DPI del mouse passa da un livello all'altro e ne mostra il colore per qualche secondo.",
        "The mouse's DPI button goes from one level to the next and shows its color for a few seconds.",
    ],
];
pub const STEP_ADD: Both = ["Aggiungi un livello", "Add a level"];
pub const STEP_LESS: Both = ["Togli l'ultimo livello", "Remove the last level"];
pub const DPI_COLORS: Both = ["Colore del livello", "Color of the level"];
/// As the colors of the DPI light.
pub const COLOR_NAMES: [Both; 9] = [
    ["Rosso", "Red"],
    ["Arancione", "Orange"],
    ["Giallo", "Yellow"],
    ["Verde", "Green"],
    ["Azzurro", "Light blue"],
    ["Blu", "Blue"],
    ["Viola", "Purple"],
    ["Bianco", "White"],
    ["Spenta", "Off"],
];

pub fn dial(which: Dial) -> Both {
    match which {
        Dial::Rate => ["Frequenza", "Polling rate"],
        Dial::Stage => ["Passo dei DPI", "DPI step"],
        Dial::LiftOff => ["Distanza di distacco", "Lift-off distance"],
        Dial::AngleSnap => ["Linee dritte", "Angle snapping"],
        Dial::MotionSync => ["Movimento sincronizzato", "Motion sync"],
        Dial::Ripple => ["Riduzione del tremolio", "Ripple control"],
        Dial::Performance => ["Modalità prestazioni", "Performance mode"],
        Dial::Hyper => ["Modalità Hyper", "Hyper mode"],
        Dial::Debounce => ["Attesa dei pulsanti", "Button debounce"],
        Dial::Sleep => ["Riposo", "Sleep"],
    }
}

pub fn dial_text(which: Dial) -> Both {
    match which {
        Dial::Rate => [
            "Quante volte al secondo parla con il PC. Oltre 1000 Hz il ritardo cala di meno di mezzo millesimo di secondo, ma batteria e processore lavorano di più.",
            "How many times a second it speaks to the PC. Above 1000 Hz the delay drops by less than half a thousandth of a second, but battery and processor work more.",
        ],
        Dial::Stage => STEPS_TEXT[0],
        Dial::LiftOff => [
            "A che altezza dal tappetino smette di seguire il movimento. Bassa è meglio se alzi spesso il mouse; se perde colpi, alzala.",
            "How high above the pad it stops following. Low is better if you lift the mouse often; raise it if tracking skips.",
        ],
        Dial::AngleSnap => [
            "Raddrizza i movimenti quasi dritti. Per mirare è meglio spento: il puntatore va dove vai tu.",
            "Straightens movements that are almost straight. Off is better for aiming: the pointer goes where you go.",
        ],
        Dial::MotionSync => [
            "Allinea la lettura del sensore ai segnali verso il PC: movimento più regolare, con un piccolo ritardo in più. È questione di gusti.",
            "Lines up the sensor's readings with the signals to the PC: smoother movement, with a tiny extra delay. It's a matter of taste.",
        ],
        Dial::Ripple => [
            "Leviga il movimento ad alti DPI, ma aggiunge ritardo. Serve solo se vedi il puntatore tremare.",
            "Smooths the movement at high DPI, but adds delay. You need it only if you see the pointer shake.",
        ],
        Dial::Performance => [
            "Il sensore legge sempre alla massima velocità: segue meglio i movimenti rapidi, ma consuma più batteria. Alcuni produttori la chiamano modalità competitiva o Hyper.",
            "The sensor always reads at full speed: it follows quick movements better, but uses more battery. Some makers call it competitive or Hyper mode.",
        ],
        Dial::Hyper => [
            "Un gradino sopra la modalità prestazioni: ancora più letture al secondo, e ancora più batteria.",
            "A step above performance mode: even more readings a second, and even more battery.",
        ],
        Dial::Debounce => [
            "Quanto aspetta prima di accettare un altro clic. Più basso è più rapido; se la prova trova doppi clic involontari, alzalo.",
            "How long it waits before taking another click. Lower is quicker; raise it if the test finds double clicks you didn't make.",
        ],
        Dial::Sleep => [
            "Dopo quanto si addormenta per risparmiare batteria. Al risveglio il primo movimento può perdersi.",
            "How long before it sleeps to save battery. When it wakes, the first movement can be lost.",
        ],
    }
}

pub const DAYS: [Both; 3] = [
    ["24 ore", "24 hours"],
    ["7 giorni", "7 days"],
    ["30 giorni", "30 days"],
];
/// "{time}" left, in little room.
pub const TIME_LEFT: Both = ["Dura ~{time}", "~{time} left"];
/// Full in "{time}", in little room.
pub const FULL_IN: Both = ["Piena in ~{time}", "Full in ~{time}"];
pub const NO_TIME: Both = ["Stima in corso…", "Estimating…"];
pub const BATTERY_TEXT: Both = [
    "Clicca per cambiare periodo. L'app la segna mentre questa pagina è aperta e, con l'icona della batteria accesa, anche accanto all'orologio. Gli spazi vuoti sono momenti in cui non la leggeva o il mouse dormiva.",
    "Click to change the period. The app notes it while this page is open and, with the battery icon on, by the clock too. The gaps are moments when it was not reading it or the mouse was asleep.",
];

pub const CLOCK: Both = ["Icona accanto all'orologio", "Icon by the clock"];
pub const CLOCK_TEXT: Both = [
    "Si mette da sola nella barra di Windows entro pochi secondi: se la trascini dietro la freccetta, ci resta. Cliccala per aprire una piccola finestra con il mouse, il profilo attivo e i tempi della batteria. Con «Niente» l'app smette di controllare la batteria e non manda avvisi.",
    "It puts itself on the Windows taskbar within a few seconds: if you drag it behind the little arrow, it stays there. Click it to open a small window with the mouse, its active profile and how long the battery takes. With \"Nothing\" the app stops checking the battery and sends no reminders.",
];
pub const CLOCK_NO_MOUSE: Both = [
    "Ora l'app non legge la batteria di nessun mouse: qui sotto la carica è un esempio. L'icona compare quando il mouse risponde.",
    "The app can't read any mouse's battery now: the charge below is an example. The icon appears when the mouse answers.",
];
/// In the order of `afla_core::battery_icon::Show::ALL`.
pub const CLOCK_SHOWS: [Both; 4] = [
    ["Niente", "Nothing"],
    ["Solo icona", "Icon only"],
    ["Solo percentuale", "Percent only"],
    ["Barra e percentuale", "Bar and percent"],
];
pub const CLOCK_DRAWING: Both = ["Icona", "Icon"];
pub const CLOCK_DRAWING_TEXT: Both = [
    "Il disegno che mostra la carica.",
    "The drawing that shows the charge.",
];
/// The small window: the names of its lines and what they can say.
pub const CARD_PROFILE: Both = ["Profilo attivo", "Active profile"];
pub const CARD_NO_PROFILE: Both = ["Nessuno", "None"];
/// On the battery, then on the cable.
pub const CARD_LASTS: [Both; 2] = [
    ["Dura ancora", "Time left"],
    ["Carica piena dura", "A full charge lasts"],
];
pub const CARD_FILLS: [Both; 2] = [
    ["Carica completa in", "Full charge takes"],
    ["Piena tra", "Full in"],
];
pub const CARD_ABOUT: Both = ["circa {time}", "about {time}"];
pub const CARD_FULL: Both = ["È già piena", "Already full"];
pub const CARD_UNKNOWN: Both = ["Non si sa ancora", "Not known yet"];
pub const CARD_LASTS_WHY: Both = [
    "La durata si stima dopo almeno due ore di uso.",
    "How long it lasts takes at least two hours of use to estimate.",
];
pub const CARD_FILLS_WHY: Both = [
    "La ricarica si stima dopo aver visto il mouse in carica per almeno dieci minuti.",
    "The charging time takes at least ten minutes on the cable to estimate.",
];
pub const CARD_IN_USE: Both = ["{n}% · a batteria", "{n}% · on battery"];
pub const CARD_CHARGING: Both = ["{n}% · in carica", "{n}% · charging"];
pub const CARD_PAGE: Both = ["Apri la pagina Mouse", "Open the Mouse page"];
/// In the order of `afla_core::battery_icon::Theme::ALL`.
pub const CLOCK_THEMES: [Both; 6] = [
    ["Cerchio", "Circle"],
    ["Batteria", "Battery"],
    ["Mouse", "Mouse"],
    ["Tacche", "Bars"],
    ["Anello", "Ring"],
    ["Le tue immagini", "Your pictures"],
];
pub const CLOCK_NUMBER: Both = ["Percentuale", "Percent"];
pub const CLOCK_NUMBER_TEXT: Both = ["Come è scritto il numero.", "How the number is written."];
/// In the order of `afla_core::battery_icon::Number::ALL`.
pub const CLOCK_NUMBERS: [Both; 6] = [
    ["Tondo", "Round"],
    ["Grande", "Bold"],
    ["Sottile", "Thin"],
    ["Inclinato", "Slanted"],
    ["Pieno", "Filled"],
    ["Cornice", "Framed"],
];
pub const CLOCK_SIGN: Both = ["Solo numero o numero e %", "Number only or number and %"];
pub const CLOCK_PICTURES_TEXT: Both = [
    "Quando mostrare ognuna: clicca per sceglierla.",
    "When each one shows: click to choose it.",
];
/// When each picture shows.
pub const CLOCK_PICTURES: [Both; 3] = [
    ["Sempre", "Always"],
    ["In carica", "Charging"],
    ["Fino al 20%", "Up to 20%"],
];
pub const CLOCK_PICTURE_REMOVE: Both = ["Togli l'immagine", "Remove the picture"];
/// The limits are in `afla_core::battery_icon`.
pub const CLOCK_PICTURE_RULES: Both = [
    "PNG, JPG, WebP, BMP o GIF, fino a 30 MB. Meglio semplice, quadrata e con lo sfondo trasparente: accanto all'orologio diventa grande 16-32 pixel. La prima si svuota dall'alto con la carica, e sotto ognuna una linea dice quanta ne resta. Le ultime due sono facoltative.",
    "PNG, JPG, WebP, BMP or GIF, up to 30 MB. Better simple, square and with a clear background: by the clock it becomes 16-32 pixels wide. The first one empties from the top with the charge, and a line under each says how much is left. The last two are optional.",
];
pub const PICTURE_UNREAD: Both = [
    "Questa immagine non si può usare: il file è rovinato o è di un altro tipo. Vanno bene PNG, JPG, WebP, BMP e GIF.",
    "This picture can't be used: the file is broken or of another type. PNG, JPG, WebP, BMP and GIF are fine.",
];
pub const PICTURE_HEAVY: Both = [
    "Questa immagine non si può usare: pesa {n} MB e il massimo è 30.",
    "This picture can't be used: it is {n} MB and the most is 30.",
];
pub const PICTURE_SIZE: Both = [
    "Questa immagine non si può usare: è {wide} × {high} pixel e ogni lato deve essere tra 16 e 8192.",
    "This picture can't be used: it is {wide} × {high} pixels and each side must be from 16 to 8192.",
];
pub const CLOCK_EVERY: Both = [
    "Ogni quanto controllare la batteria",
    "How often to check the battery",
];
pub const CLOCK_EVERY_TEXT: Both = [
    "Più spesso, prima l'icona e gli avvisi si accorgono del cavo.",
    "The more often, the sooner the icon and the reminders notice the cable.",
];
/// "{n}" percent left.
pub const LOW: Both = [
    "Batteria scarica: resta il {n}%. Collega il cavo per ricaricare il mouse.",
    "Low battery: {n}% left. Plug in the cable to charge the mouse.",
];
pub const CLOCK_COLORS: Both = ["Colori secondo la carica", "Colors by charge"];
pub const TELL: Both = ["Avvisi", "Reminders"];
pub const TELL_TEXT: Both = [
    "Tra il 20% e l'80% la batteria si consuma meno e dura più anni. Gli avvisi arrivano con l'app aperta o con la sua icona accanto all'orologio.",
    "Between 20% and 80% the battery wears out less and lasts more years. The reminders come with the app open or with its icon by the clock.",
];
pub const TELL_FULL: Both = [
    "All'80%, per staccare il cavo",
    "At 80%, to unplug the cable",
];
pub const TELL_LOW: Both = ["Al 20%, per ricaricare", "At 20%, to charge it"];

/// What the icon by the clock and its notices say.
pub fn battery_words(language: Language) -> Words {
    match language {
        Language::It => Words {
            left: "Dura ancora circa {time}",
            full_in: "In carica, piena tra circa {time}",
            full: "Carica completa",
            charging: "In carica",
            unknown: "Durata: serve ancora un po' di uso",
            days: "{n} giorni",
            tell_full: [
                "Puoi staccare il mouse",
                "{mouse} è al {n}%. Fermandosi qui la batteria dura più anni.",
            ],
            tell_low: [
                "Ricarica il mouse",
                "{mouse} è al {n}%. Meglio non farlo scaricare del tutto.",
            ],
        },
        Language::En => Words {
            left: "About {time} left",
            full_in: "Charging, full in about {time}",
            full: "Fully charged",
            charging: "Charging",
            unknown: "Time left: it needs a little more use",
            days: "{n} days",
            tell_full: [
                "You can unplug the mouse",
                "{mouse} is at {n}%. Stopping here, the battery lasts more years.",
            ],
            tell_low: [
                "Charge the mouse",
                "{mouse} is at {n}%. Better not to let it run out.",
            ],
        },
    }
}

pub const GAMES: Both = [
    "Un mouse diverso per ogni gioco",
    "A different mouse for each game",
];
pub const GAMES_TEXT: Both = [
    "Quando apri il gioco il mouse prende questi valori; quando lo chiudi tornano quelli di prima. Un profilo nuovo parte dai valori che hai ora in Regolazioni. Funziona con l'app aperta o con la sua icona accanto all'orologio.",
    "When you open the game the mouse takes these values; when you close it the ones from before come back. A new profile starts from the values you have now in Settings. It works with the app open or with its icon by the clock.",
];
pub const GAMES_TELL: Both = [
    "Avvisami quando il mouse prende un profilo",
    "Tell me when the mouse takes a profile",
];
/// All of Windows' notifications are off in the settings.
pub const GAMES_TELL_OFF: Both = [
    "Le notifiche di Windows sono spente: si accendono in Impostazioni › Notifiche.",
    "Windows notifications are off: turn them on in Settings › Notifications.",
];
/// "{name}": the game.
pub const GAME_TAKEN: Both = ["Profilo del mouse: {name}", "Mouse profile: {name}"];
/// "{what}": its DPI and polling rate, with their dot; or nothing.
pub const GAME_TAKEN_TEXT: Both = [
    "{what}Quando lo chiudi tornano i valori di prima.",
    "{what}The values from before come back when you close it.",
];
pub const GAMES_NO_MOUSE: Both = [
    "Non è collegato un mouse con cui l'app sa parlare: i profili si salvano, ma per ora non fanno niente.",
    "No mouse the app can talk to is connected: profiles are saved, but do nothing for now.",
];
pub const GAMES_NONE: Both = ["Nessun profilo.", "No profiles."];
pub const GAME_ADD: Both = [
    "Aggiungi un gioco o un programma",
    "Add a game or a program",
];
pub const GAME_BROWSE: Both = ["Scegli un file", "Choose a file"];
pub const GAME_SEARCH: Both = [
    "Cerca un gioco o un programma",
    "Search for a game or a program",
];
pub const READING_PROGRAMS: Both = ["Cerco i programmi…", "Looking for programs…"];
/// Open now, a game, any other program.
pub const KINDS: [Both; 3] = [
    ["Aperto ora", "Open now"],
    ["Gioco", "Game"],
    ["Programma", "Program"],
];
pub const NOT_A_PROGRAM: Both = ["Scegli un file .exe.", "Choose an .exe file."];
pub const GAME_EMPTY: Both = ["Non cambia ancora niente", "It changes nothing yet"];
pub const GAME_NOW: Both = ["Attivo ora", "Active now"];
pub const GAME_KEEP: Both = ["Resta com'è", "Stays as it is"];
pub const GAME_DELETE: Both = ["Elimina il profilo", "Delete the profile"];

pub const PORTS_READING: Both = ["Guardo le porte…", "Looking at the ports…"];
pub const PORTS_FINE: Both = ["È tutto collegato bene", "Everything is plugged in well"];
pub const PORTS_ONE_BETTER: Both = ["1 dispositivo può andare meglio", "1 device can do better"];
/// "{n}": devices.
pub const PORTS_MANY_BETTER: Both = [
    "{n} dispositivi possono andare meglio",
    "{n} devices can do better",
];
pub const PORTS_DEVICE: Both = ["1 dispositivo", "1 device"];
pub const PORTS_DEVICES: Both = ["{n} dispositivi", "{n} devices"];
pub const PORTS_EMPTY: Both = [
    "Nessun dispositivo USB collegato.",
    "No USB devices connected.",
];
pub const PORTS_MOVE: Both = [
    "Windows non sa dire dove si trova ogni porta sul PC: sposta il dispositivo e l'elenco si aggiorna da solo. Un ricevitore senza fili lavora meglio vicino al mouse e lontano da dischi e chiavette USB 3. Quelli collegati via Bluetooth e il touchpad qui non ci sono.",
    "Windows can't say where each port is on the PC: move the device and the list updates by itself. A wireless receiver works better close to the mouse and far from USB 3 drives and sticks. Devices connected over Bluetooth and the touchpad aren't here.",
];
pub const PLACE_PROCESSOR: Both = ["Porte del processore", "Processor ports"];
pub const PLACE_CHIPSET: Both = ["Porte del chipset", "Chipset ports"];
pub const PLACE_OTHER: Both = ["Porte di un chip a parte", "Ports of a separate chip"];
/// "{n}": hertz.
pub const PORT_MOST: Both = ["fino a {n} Hz", "up to {n} Hz"];
pub const PORT_BUILT_IN: Both = ["dentro il PC", "inside the PC"];
/// "{n}": beside the drawing of the free ports.
pub const PORT_FREE: Both = ["Libera", "Free"];
pub const PORTS_FREE: Both = ["{n} libere", "{n} free"];
pub const PORT_HUB_TEXT: Both = [
    "Passa da un hub, che divide con gli altri dispositivi. Collegalo direttamente al PC.",
    "It goes through a hub, shared with other devices. Plug it straight into the PC.",
];
pub const PORT_SLOWED_TEXT: Both = [
    "È un dispositivo USB 3 in una porta più lenta, o con un cavo USB 2. Spostalo in una porta USB 3.",
    "It is a USB 3 device in a slower port, or on a USB 2 cable. Move it to a USB 3 port.",
];
pub const PORT_FREE_NONE: Both = ["Nessuna porta libera", "No free ports"];
pub const PORT_FREE_ONE: Both = ["1 porta libera", "1 free port"];
pub const PORT_FREE_MANY: Both = ["{n} porte libere", "{n} free ports"];

pub const LIGHTS: Both = ["Luci della tastiera", "Keyboard lights"];
pub const LIGHTS_TEXT: Both = [
    "Quello che si può cambiare da qui, per ogni tastiera collegata.",
    "What can be changed from here, for each connected keyboard.",
];
pub const LIGHTS_NONE: Both = [
    "Nessuna tastiera collegata ha luci che l'app può cambiare. Funziona con le tastiere compatibili con VIA, con quelle di ASUS, anche dei portatili, e con quelle che Windows gestisce da sé: le altre si cambiano dal programma del produttore.",
    "No connected keyboard has lights the app can change. It works with keyboards that VIA supports, those of ASUS, laptops included, and those Windows manages by itself: change the others in the maker's program.",
];
pub const LIGHTS_OPEN: Both = ["Apri le impostazioni", "Open settings"];
pub const LIGHTS_WINDOWS: Both = [
    "Le sue luci si cambiano dalle impostazioni di Windows, alla voce Illuminazione dinamica.",
    "Its lights are changed in Windows' settings, under Dynamic Lighting.",
];
pub const LIGHTS_ASUS: Both = [
    "La tastiera non dice com'è accesa adesso: l'app può rimettere solo quello che hai scelto da qui. Se è aperto un programma ASUS o simile, può rimettere il suo. Con le luci solo bianche contano luminosità ed effetto.",
    "The keyboard doesn't say how it is lit now: the app can only put back what you chose here. An open ASUS program or a similar one may put its own back. With white-only lights, brightness and effect are what count.",
];
pub const LIGHTS_BOARD: Both = [
    "La tastiera non dice com'è accesa adesso: l'app può rimettere solo quello che hai scelto da qui. Le modifiche restano nella tastiera anche se la scolleghi. Nessuno ha ancora provato questi comandi con l'app.",
    "The keyboard doesn't say how it is lit now: the app can only put back what you chose here. Changes stay in the keyboard even if you unplug it. Nobody has tried these commands with the app yet.",
];
pub fn asus_effect(effect: AsusEffect) -> Both {
    match effect {
        AsusEffect::Still => ["Statico", "Static"],
        AsusEffect::Breathe => ["Respiro", "Breathing"],
        AsusEffect::Cycle => ["Ciclo colori", "Color cycle"],
        AsusEffect::Wave => ["Arcobaleno", "Rainbow"],
        AsusEffect::Stars => ["Stelle", "Stars"],
        AsusEffect::Rain => ["Pioggia", "Rain"],
        AsusEffect::React => ["Alla pressione", "On key press"],
        AsusEffect::Ripple => ["Cerchi", "Ripples"],
        AsusEffect::Pulse => ["Strobo", "Strobe"],
        AsusEffect::Quicksand => ["Sabbie mobili", "Quicksand"],
        AsusEffect::Current => ["Corrente", "Current"],
    }
}
/// What an effect of the laptops does; the ones sold by themselves have only
/// their names.
pub fn asus_effect_text(effect: AsusEffect) -> Both {
    match effect {
        AsusEffect::Still => ["Un solo colore, sempre acceso.", "One color, always on."],
        AsusEffect::Breathe => [
            "Il colore si accende e si spegne piano.",
            "The color slowly fades in and out.",
        ],
        AsusEffect::Cycle => [
            "Tutta la tastiera passa da un colore all'altro.",
            "The whole keyboard goes from one color to the next.",
        ],
        AsusEffect::Wave => [
            "I colori scorrono da un lato all'altro.",
            "The colors flow from one side to the other.",
        ],
        AsusEffect::Pulse => ["Il colore lampeggia veloce.", "The color flashes fast."],
        _ => ["", ""],
    }
}
pub fn drawn(effect: Drawn) -> Both {
    match effect {
        Drawn::Heat => ["Mappa di calore", "Heatmap"],
        Drawn::Cards => ["Modalità GPU", "GPU mode"],
        Drawn::Ambient => ["Ambiente", "Ambient"],
        Drawn::Battery => ["Batteria", "Battery"],
        Drawn::Spectrum => ["Spettro audio", "Audio spectrum"],
        Drawn::Beat => ["Impulso audio", "Audio pulse"],
        Drawn::Gradient => ["Sfumatura", "Gradient"],
        Drawn::Zones => ["Prova delle zone", "Zone test"],
    }
}
pub fn drawn_text(effect: Drawn) -> Both {
    match effect {
        Drawn::Heat => [
            "Segue la temperatura del processore: blu fino a 40 °C, poi verde e giallo, rosso da 90 °C. Bianco se il PC non la dice.",
            "Follows the processor's temperature: blue up to 40 °C, then green and yellow, red from 90 °C. White if the PC doesn't say it.",
        ],
        Drawn::Cards => [
            "Le schede grafiche che Windows vede accese: verde solo l'integrata, giallo tutte e due, rosso solo la dedicata.",
            "The graphics cards Windows sees on: green only the integrated one, yellow both, red only the dedicated one.",
        ],
        Drawn::Ambient => [
            "I colori dello schermo principale. Se la tastiera ha le zone, ognuna segue la sua parte.",
            "The colors of the main screen. If the keyboard has zones, each follows its own part.",
        ],
        Drawn::Battery => [
            "Verde con la batteria carica, poi giallo, rosso quando è quasi vuota.",
            "Green with a full battery, then yellow, red when it is almost empty.",
        ],
        Drawn::Spectrum => [
            "Segue il suono del PC: rosso i bassi, poi verde e azzurro, viola gli acuti.",
            "Follows the PC's sound: red the bass, then green and light blue, purple the treble.",
        ],
        Drawn::Beat => [
            "Il colore è più forte quando il suono del PC è più forte.",
            "The color is brighter when the PC's sound is louder.",
        ],
        Drawn::Gradient => [
            "Dal primo colore, a sinistra, al secondo. Se la tastiera non ha le zone passa piano dall'uno all'altro.",
            "From the first color, on the left, to the second. If the keyboard has no zones it slowly goes from one to the other.",
        ],
        Drawn::Zones => [
            "Accende di bianco una zona alla volta, un secondo ciascuna.",
            "Lights one zone at a time in white, a second each.",
        ],
    }
}
pub const EFFECT_CHOOSE: Both = ["Scegli un effetto", "Choose an effect"];
pub const DRAWN_BY_APP: Both = [
    "Lo disegna l'app: continua a finestra chiusa, finché resta vicino all'orologio. Quando l'app si chiude, la tastiera riprende l'ultimo effetto suo scelto da qui; se non ne hai scelti, resta su Statico.",
    "The app draws it: it goes on with the window closed, as long as the app stays by the clock. When the app quits, the keyboard goes back to its own effect last chosen here; if you chose none, it stays on Static.",
];
pub const FLASHES: Both = [
    "Luci lampeggianti: possono dare fastidio o causare crisi a chi è fotosensibile. Per spegnerle scegli un altro effetto.",
    "Flashing lights: they can bother people who are photosensitive or cause them seizures. To turn them off choose another effect.",
];
/// Beside their names in the list.
pub const FLASHES_NOTE: Both = ["lampeggia", "flashes"];
pub const COSTS_NOTE: Both = ["consuma di più", "uses more"];
pub const AMBIENT_COSTS: Both = [
    "Guarda lo schermo circa 6 volte al secondo: può consumare più prestazioni, soprattutto nei giochi.",
    "It looks at the screen about 6 times a second: it can use more performance, above all in games.",
];
/// The two ends of the gradient.
pub const GRADIENT_ENDS: [Both; 2] = [
    ["Primo colore", "First color"],
    ["Secondo colore", "Second color"],
];
pub const ASUS_SPEEDS: [Both; 3] = [["Lento", "Slow"], ["Medio", "Medium"], ["Veloce", "Fast"]];

pub const LIGHTS_VIA: Both = [
    "Le modifiche restano nella tastiera anche se la scolleghi. Nessuno ha ancora provato questi comandi con l'app: dopo ognuno l'app rilegge il valore.",
    "Changes stay in the keyboard even if you unplug it. Nobody has tried these commands with the app yet: after each one the app reads the value again.",
];
pub const LIGHT_REFUSED: Both = [
    "La tastiera non ha accettato il valore.",
    "The keyboard didn't accept the value.",
];
pub const LIGHT_EFFECT_TEXT: Both = [
    "La tastiera non dice i nomi, solo un numero. Di solito 0 spegne le luci.",
    "The keyboard doesn't say the names, only a number. 0 usually turns the lights off.",
];
pub const ASUS_LEVELS: [Both; 4] = [
    ["Spenta", "Off"],
    ["Bassa", "Low"],
    ["Media", "Medium"],
    ["Alta", "High"],
];

pub fn light(value: Value) -> Both {
    match value {
        Value::Brightness => ["Luminosità", "Brightness"],
        Value::Effect => ["Effetto", "Effect"],
        Value::Speed => ["Velocità dell'effetto", "Effect speed"],
        Value::Color => ["Colore", "Color"],
    }
}

/// A color for each key.
pub const EACH_COLOR: Both = ["Un colore per ogni tasto", "A color for each key"];
pub const EACH_TEXT: Both = [
    "Clicca uno o più tasti e scegli il colore: resta nella tastiera. Se non lo vedi, la tastiera sta mostrando un altro effetto: premi il pulsante. Comandi pubblicati dal produttore, non ancora provati con l'app su una tastiera vera.",
    "Click one or more keys and choose the color: it stays in the keyboard. If you don't see it, the keyboard is showing another effect: press the button. The maker published these commands; nobody has tried them with the app on a real keyboard yet.",
];
pub const EACH_SHOW: Both = ["Mostra questi colori", "Show these colors"];
pub const EACH_CHOSEN: Both = ["Colore", "Color"];
pub const EACH_KIND: Both = ["Effetto", "Effect"];
/// In the order of `key_colors::Kind::ALL`.
pub const EACH_KINDS: [Both; 5] = [
    ["Fisso", "Still"],
    ["Respiro", "Breathing"],
    ["Al tocco", "On touch"],
    ["Attorno al tasto", "Around the key"],
    ["Onda dal tasto", "Wave from the key"],
];

/// The keyboard with magnetic switches that is plugged in.
pub const MAGNETIC_TEXT: Both = [
    "Clicca un tasto, o prendine tanti trascinando un riquadro o tenendo premuto Ctrl; con il tasto destro li configuri o li rimetti di base. Su ognuno leggi a quanti millimetri scatta: in grigio se segue la tastiera, in verde con il rilascio rapido. Comandi pubblicati dal produttore, non ancora provati con l'app su una tastiera vera.",
    "Click a key, or take many by dragging a rectangle or holding Ctrl; with a right click you set them or put them back to base. On each you read how many millimeters down it acts: in gray if it follows the keyboard, in green with rapid trigger. The maker published these commands; nobody has tried them with the app on a real keyboard yet.",
];
/// The sets of values the keyboard remembers.
pub const PROFILE: Both = ["Profilo", "Profile"];
pub const PROFILE_NUMBER: Both = ["Profilo {n}", "Profile {n}"];
/// "{n}": how many keys.
pub const KEYS_CHOSEN: Both = ["{n} tasti scelti", "{n} keys chosen"];
/// Which keys to choose at once.
pub const PICKS: [Both; 3] = [
    ["Tutti", "All"],
    ["W A S D", "W A S D"],
    ["Nessuno", "None"],
];
pub const SWITCHES_PICK: Both = [
    "Scegli almeno un tasto sul disegno: cliccalo, o trascina un riquadro per prenderne tanti.",
    "Choose at least one key on the drawing: click it, or drag a rectangle to take many.",
];
/// "{row}" and "{column}": a key the drawing doesn't have.
pub const KEY_AT: Both = ["Fila {row}, tasto {column}", "Row {row}, key {column}"];

pub fn switch_part(part: Part) -> Both {
    match part {
        Part::Depth => ["Punto di attivazione", "Actuation point"],
        Part::Press => ["Sensibilità in giù", "Press sensitivity"],
        Part::Release => ["Sensibilità in su", "Release sensitivity"],
        Part::Point(point) => POINTS[point],
    }
}
/// Along the way of a key that presses others.
const POINTS: [Both; 4] = [
    ["Scendendo", "Going down"],
    ["In fondo", "At the bottom"],
    ["Risalendo", "Coming up"],
    ["In cima", "At the top"],
];
pub const POINT_TEXT: [Both; 4] = [
    ["Il primo punto che incontri.", "The first point you meet."],
    ["Premendo fino in fondo.", "Pressing all the way."],
    ["Lasciando il fondo.", "Leaving the bottom."],
    [
        "Appena prima di lasciare il tasto.",
        "Just before letting go of the key.",
    ],
];
/// In the order of `Act::ALL`.
pub const ACTS: [Both; 5] = [
    ["–", "–"],
    ["Premi", "Press"],
    ["Tocca", "Tap"],
    ["Lascia", "Release"],
    ["Ripremi", "Press again"],
];
pub const STEP_NONE: Both = ["Aggiungi un tasto", "Add a key"];
pub const STEP_LISTENING: Both = ["Premi il tasto…", "Press the key…"];
pub const STEP_CLEAR: Both = ["Togli il tasto", "Remove the key"];

/// What a magnetic key does besides: nothing, up to four keys, a switch, a
/// controller.
pub const EXTRA: Both = ["Funzione", "Function"];
pub const EXTRAS: [Both; 4] = [
    ["Tasto normale", "Normal key"],
    ["Più azioni", "Several actions"],
    ["Interruttore", "Toggle"],
    ["Controller", "Controller"],
];
pub const EXTRA_TEXT: [Both; 4] = [
    [
        "Fa il suo lavoro quando arriva al punto di attivazione.",
        "It does its own work when it reaches the actuation point.",
    ],
    [
        "Una pressione sola fino a quattro tasti, a profondità diverse. Clicca una casella per cambiare cosa succede in quel punto: per esempio cammini premendo poco e corri premendo a fondo.",
        "A single press does up to four keys, at different depths. Click a box to change what happens at that point: for example you walk with a light press and run with a full one.",
    ],
    [
        "Premi una volta e resta premuto, premi ancora e si lascia. Utile per correre o accovacciarsi nei giochi.",
        "Press once and it stays down, press again and it lets go. Useful to run or crouch in games.",
    ],
    [
        "Muove una levetta quanto lo premi, o fa da pulsante di un controller.",
        "It moves a stick as far as you press it, or works as a controller button.",
    ],
];
pub const EXTRA_UNKNOWN: Both = [
    "Ha una funzione che l'app non conosce. Resta com'è finché non ne scegli un'altra.",
    "It has a function the app doesn't know. It stays as it is until you choose another.",
];
/// "{n}": how many the keyboard has room for.
pub const SWITCHES_FULL: Both = [
    "La tastiera tiene al massimo {n} tasti con più azioni e altrettante coppie.",
    "The keyboard keeps at most {n} keys with several actions, and as many pairs.",
];

type PadPlaces = (Both, &'static [(u8, Both)]);
/// The numbers of the keyboard for each part of a controller.
pub const PAD_PLACES: [PadPlaces; 4] = [
    (
        ["Levetta sinistra", "Left stick"],
        &[
            (0, ["←", "←"]),
            (1, ["→", "→"]),
            (3, ["↑", "↑"]),
            (2, ["↓", "↓"]),
        ],
    ),
    (
        ["Levetta destra", "Right stick"],
        &[
            (6, ["←", "←"]),
            (7, ["→", "→"]),
            (9, ["↑", "↑"]),
            (8, ["↓", "↓"]),
        ],
    ),
    (
        ["Grilletti", "Triggers"],
        &[(4, ["Sinistro", "Left"]), (5, ["Destro", "Right"])],
    ),
    (
        ["Pulsanti", "Buttons"],
        &[
            (13, ["A", "A"]),
            (14, ["B", "B"]),
            (15, ["X", "X"]),
            (16, ["Y", "Y"]),
            (17, ["LB", "LB"]),
            (18, ["RB", "RB"]),
            (19, ["Indietro", "Back"]),
            (20, ["Start", "Start"]),
            (21, ["L3", "L3"]),
            (22, ["R3", "R3"]),
            (23, ["Croce ↑", "Pad ↑"]),
            (24, ["Croce ↓", "Pad ↓"]),
            (25, ["Croce ←", "Pad ←"]),
            (26, ["Croce →", "Pad →"]),
            (27, ["Guida", "Guide"]),
        ],
    ),
];
pub const PAD_MODE: Both = ["Tastiera come controller", "Keyboard as a controller"];
pub const PAD_MODES: [(Both, Both); 2] = [
    (
        ["Come un controller Xbox", "As an Xbox controller"],
        [
            "Quasi tutti i giochi lo vogliono così. Spento, funziona come un controller più vecchio.",
            "Almost every game wants it so. Off, it works as an older controller.",
        ],
    ),
    (
        ["I tasti scrivono anche", "The keys also type"],
        [
            "Il tasto fa anche il suo lavoro di sempre.",
            "The key also does its usual work.",
        ],
    ),
];

pub const OPPOSITES: Both = ["Tasti opposti", "Opposite keys"];
pub const OPPOSITES_TEXT: Both = [
    "Cosa succede quando ne premi due insieme, come A e D.",
    "What happens when you press two together, such as A and D.",
];
/// Only when Windows does it, not the keyboard.
pub const OPPOSITES_SEES: Both = [
    "Per riconoscere due tasti insieme l'app deve vedere quelli che premi in ogni programma: non li salva e non li invia.",
    "To notice two keys together the app has to see the ones you press in every program: it doesn't save them or send them.",
];
pub const OPPOSITES_CHEAT: Both = [
    "Alcuni giochi online possono considerarlo cheating e sospendere il tuo account. Prima di giocare controlla le regole del gioco e, se lo vieta, spegni l'opzione.",
    "Some online games may consider it cheating and suspend your account. Check the game's rules before you play and, if they forbid it, turn the option off.",
];
pub const OPPOSITES_PICK: Both = [
    "Scegli due tasti sul disegno.",
    "Choose two keys on the drawing.",
];
pub const OPPOSITES_SIDEWAYS: Both = ["Scegli A e D", "Choose A and D"];
pub const WINS_BOTH: Both = ["Valgono tutti e due", "Both count"];
/// In the order of `Wins::ALL`; "{first}" and "{second}": the keys.
pub const WINS: [Both; 6] = [
    ["Vince l'ultimo", "The last one wins"],
    ["Vince il più premuto", "The deeper one wins"],
    [
        "Il più premuto, o tutti e due in fondo",
        "The deeper one, or both at the bottom",
    ],
    ["Vince {first}", "{first} wins"],
    ["Vince {second}", "{second} wins"],
    ["Nessuno dei due", "Neither"],
];
pub const PAIR_REMOVE: Both = ["Togli la coppia", "Remove the pair"];

pub const PRESS_TEXT: Both = [
    "Quanto deve riscendere per contare di nuovo.",
    "How far down it goes to count again.",
];
pub const RELEASE_TEXT: Both = [
    "Quanto deve risalire per staccarsi.",
    "How far up it goes to let go.",
];

pub const DEPTH_TEXT: Both = [
    "Quanto premi prima che il tasto conti. Consigliato: 1–1,5 mm per scrivere, meno per muoverti nei giochi.",
    "How far you press before the key counts. Suggested: 1–1.5 mm for typing, less for moving in games.",
];
pub const SWITCH_DRAG: Both = [
    "Trascina il tasto su o giù, o clicca il righello.",
    "Drag the key up or down, or click the ruler.",
];
pub const SWITCH_CONFIGURE: Both = ["Configura lo switch", "Set the switch"];
pub const KEY_RESET: Both = ["Rimetti di base", "Back to base"];
pub const RAPID_TURN: [Both; 2] = [
    ["Attiva il rilascio rapido", "Turn rapid trigger on"],
    ["Spegni il rilascio rapido", "Turn rapid trigger off"],
];
/// With the mouse over a key: the first with what follows.
pub const SWITCH_AT: Both = ["{key}: scatta a {n}", "{key}: acts at {n}"];
pub const SWITCH_RAPID: Both = [
    ", rilascio rapido (giù {press}, su {release})",
    ", rapid trigger (down {press}, up {release})",
];
pub const SWITCH_BASE: Both = [", come tutta la tastiera", ", as the whole keyboard"];
pub const RAPID: Both = ["Rilascio rapido", "Rapid trigger"];
pub const RAPID_TEXT: Both = [
    "Il tasto si stacca appena lo alzi. Utile nei giochi di mira, inutile per scrivere.",
    "The key lets go as soon as you lift it. Useful in aiming games, useless for typing.",
];
pub const SWITCHES_KEEP: Both = [
    "Le modifiche valgono subito, ma la tastiera le dimentica quando la stacchi. Se le salvi restano, e puoi rimettere i valori di prima dalla pagina Backup.",
    "Changes work at once, but the keyboard forgets them when you unplug it. If you save them they stay, and you can put the old values back from the Backup page.",
];
pub const SWITCHES_SAVE: Both = ["Salva nella tastiera", "Save in the keyboard"];
pub const SWITCHES_SAVED: Both = ["Tasti salvati nella tastiera", "Keys saved in the keyboard"];
/// "{n}": the set of values.
pub const SWITCHES_CHANGED: Both = [
    "Switch magnetici, profilo {n}",
    "Magnetic switches, profile {n}",
];
pub const MAGNETIC_GONE: Both = [
    "La tastiera non risponde: controlla il cavo e riapri la pagina.",
    "The keyboard doesn't answer: check the cable and open the page again.",
];

pub const SWITCHES: Both = ["Switch", "Switches"];
pub const SWITCHES_TOLD: Both = ["Automatici", "Automatic"];
/// "{kind}": one of `SWITCH_KINDS`.
pub const SWITCHES_FOUND: Both = ["Riconosciuti: {kind}.", "Recognized: {kind}."];
pub const SWITCHES_UNKNOWN: Both = [
    "Questa tastiera non dice che switch ha: sceglili tu.",
    "This keyboard doesn't say which switches it has: choose them yourself.",
];
/// In the order of `Switches`.
pub const SWITCH_KINDS: [Both; 3] = [
    ["Meccanici", "Mechanical"],
    ["Magnetici", "Magnetic"],
    ["A membrana o portatile", "Membrane or laptop"],
];
/// In the order of `Switches`: what matters for each kind.
pub const SWITCH_WORDS: [&[(Both, Both)]; 3] = [
    &[
        (
            ["Tasti che scrivono due volte", "Keys that type twice"],
            [
                "Il contatto si consuma. Fai la prova dei tasti: se la casella Doppie pressioni ne segna qualcuno, pulisci o cambia quello switch.",
                "The contact wears out. Run the key test: if the Double presses box lists any, clean or replace that switch.",
            ],
        ),
        (
            ["Attesa del tasto", "Key debounce"],
            [
                "Alcune tastiere la fanno cambiare dal loro programma. Consigliato: il valore più basso che non fa scrivere due volte.",
                "Some keyboards let you change it in their program. Suggested: the lowest value that doesn't type twice.",
            ],
        ),
    ],
    &[
        (
            ["Punto di attivazione", "Actuation point"],
            [
                "Quanto devi premere perché il tasto conti. Consigliato: 1–1,5 mm per scrivere, meno per i tasti di movimento nei giochi.",
                "How far you press before the key counts. Suggested: 1–1.5 mm for typing, less for movement keys in games.",
            ],
        ),
        (
            ["Rilascio rapido", "Rapid trigger"],
            [
                "Il tasto si stacca appena lo alzi, senza tornare a un punto fisso. Utile nei giochi di mira, inutile per scrivere. Alcuni giochi vietano la funzione che preme due tasti opposti per te: controlla le loro regole.",
                "The key lets go as soon as you lift it, with no fixed point to go back to. Useful in aiming games, useless for typing. Some games forbid the function that handles two opposite keys for you: check their rules.",
            ],
        ),
        (
            ["Quali si regolano da qui", "Which ones can be set here"],
            [
                "Le tastiere HE di Keychron e Lemokey, collegate col cavo: il produttore pubblica i loro comandi. Quando ne colleghi una compare la parte Attivazione. Le altre marche usano comandi non pubblici, e uno sbagliato può rovinare la calibrazione: per quelle serve il loro programma o il loro sito.",
                "Keychron and Lemokey HE keyboards, plugged in with the cable: their maker publishes the commands. When you plug one in, the Actuation part shows up. Other brands use commands that aren't public, and a wrong one can spoil the calibration: those take their own program or website.",
            ],
        ),
    ],
    &[(
        ["Tasti insieme", "Keys together"],
        [
            "Molte di queste tastiere sentono solo pochi tasti insieme. Prova le combinazioni che usi nei giochi.",
            "Many of these keyboards hear only a few keys together. Test the combinations you use in games.",
        ],
    )],
];
