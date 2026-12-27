//! Texts of the measurement made while an app is open (Live monitor).

use afla_core::app_measure::{Cap, End};

use super::Both;

pub const TITLE: Both = ["Misura durante un'app", "Measure while using an app"];
/// No app is chosen yet.
pub const ABOUT: Both = [
    "Scegli un gioco o un programma: mentre lo usi l'app misura il PC in background e tiene minimi, medi e massimi.",
    "Choose a game or a program: while you use it the app measures the PC in the background and keeps the lowest, average and highest values.",
];
pub const SET: Both = ["Imposta…", "Set up…"];
pub const CHOOSE_APP: Both = ["Scegli l'app…", "Choose the app…"];

/// The plan in a line, while it is off. "{app}", "{start}", "{length}".
pub const PLAN: Both = ["{app}: {start}, {length}.", "{app}: {start}, {length}."];
pub const PLAN_KEY: Both = ["parte con {key}", "starts with {key}"];
pub const PLAN_AT_ONCE: Both = ["parte quando la apri", "starts when you open it"];
pub const PLAN_LATER: Both = [
    "parte {time} dopo l'apertura",
    "starts {time} after you open it",
];
pub const PLAN_WHILE_OPEN: Both = ["dura finché resta aperta", "lasts while it stays open"];
pub const PLAN_TIMED: Both = ["dura {time}", "lasts {time}"];

pub const WAITING: Both = ["Aspetto che apri {app}.", "Waiting for you to open {app}."];
pub const WAITING_KEY: Both = [
    "Apri {app}, poi premi {key} quando vuoi iniziare.",
    "Open {app}, then press {key} when you want to start.",
];
pub const PRESS: Both = [
    "{app} è aperta: premi {key} per iniziare.",
    "{app} is open: press {key} to start.",
];
pub const SOON: Both = [
    "{app} è aperta: la misura parte tra {time}.",
    "{app} is open: the measurement starts in {time}.",
];
pub const MEASURING: Both = [
    "Misuro il PC con {app}. Per fermare premi {key}.",
    "Measuring the PC with {app}. Press {key} to stop.",
];
/// "{why}": one of `why`.
pub const ENDED: Both = [
    "Misura con {app} finita dopo {time}: {why}.",
    "Measurement with {app} finished after {time}: {why}.",
];
/// The page's line on a measurement without a length.
pub const RUNNING: Both = [
    "Misura in corso: {time}. Dura finché {app} resta aperta.",
    "Measuring: {time}. It lasts while {app} stays open.",
];

pub fn why(end: End) -> Both {
    match end {
        End::Time => ["tempo scaduto", "time is up"],
        End::Closed => ["l'app si è chiusa", "the app was closed"],
        End::Hand => ["l'hai fermata tu", "you stopped it"],
        End::Over(Cap::CpuHeat, _) => [
            "il processore è arrivato a {value}",
            "the processor reached {value}",
        ],
        End::Over(Cap::GpuHeat, _) => [
            "la scheda video è arrivata a {value}",
            "the graphics card reached {value}",
        ],
        End::Over(Cap::CpuUse, _) => [
            "il processore era al {value}",
            "the processor was at {value}",
        ],
        End::Over(Cap::GpuUse, _) => [
            "la scheda video era al {value}",
            "the graphics card was at {value}",
        ],
    }
}

/// The notices of Windows.
pub const STARTED_NOTICE: Both = ["Misura avviata", "Measurement started"];
pub const STARTED_NOTICE_TEXT: Both = [
    "{app}. Premi {key} per fermarla.",
    "{app}. Press {key} to stop it.",
];
pub const ENDED_NOTICE: Both = ["Misura finita", "Measurement finished"];
pub const ENDED_NOTICE_TEXT: Both = [
    "{app}, {time}: {why}. I risultati sono in Monitor live.",
    "{app}, {time}: {why}. The results are in Live monitor.",
];
/// The same, for a measurement started by hand.
pub const RESULTS: Both = [
    "I risultati sono in Monitor live.",
    "The results are in Live monitor.",
];
pub const NOT_OPEN_NOTICE: Both = ["Misura non avviata", "Measurement not started"];
pub const NOT_OPEN_NOTICE_TEXT: Both = ["Prima apri {app}.", "Open {app} first."];

pub const APP: Both = ["App da seguire", "App to follow"];
pub const NO_APP: Both = ["Nessuna ancora", "None yet"];
pub const START: Both = ["Inizio", "Start"];
pub const STARTS: [Both; 2] = [
    ["Quando apri l'app", "When you open the app"],
    ["Solo con la scorciatoia", "Only with the shortcut"],
];
pub const WAIT: Both = ["Aspetta prima di iniziare", "Wait before starting"];
pub const WAIT_TEXT: Both = [
    "Lascia fuori il caricamento, che falsa le medie.",
    "Leaves out the loading, which skews the averages.",
];
pub const AT_ONCE: Both = ["Subito", "At once"];
pub const KEY: Both = ["Scorciatoia", "Shortcut"];
pub const KEY_TEXT: Both = [
    "Avvia e ferma la misura anche con il gioco davanti. Senti un suono quando l'app la riceve.",
    "Starts and stops the measurement even with the game in front. You hear a sound when the app gets it.",
];
pub const KEY_HEARING: Both = [
    "Premi il tasto o la combinazione da usare. Esc annulla.",
    "Press the key or the shortcut to use. Esc cancels.",
];
pub const KEY_TAKEN: Both = [
    "{key} è già usata da un altro programma: scegline un'altra.",
    "{key} is already used by another program: choose another one.",
];
pub const LENGTH: Both = ["Durata", "Length"];
pub const LENGTHS: [Both; 2] = [
    ["Finché l'app è aperta", "While the app is open"],
    ["A tempo", "Timed"],
];
pub const LASTS: Both = ["Dura", "Lasts"];
pub const LIMITS: Both = ["Ferma prima se", "Stop earlier if"];
pub const LIMITS_TEXT: Both = [
    "Si ferma solo la misura: l'app che stai usando resta aperta.",
    "Only the measurement stops: the app you are using stays open.",
];
pub const HOLD: Both = ["Per almeno", "For at least"];
pub const HOLD_TEXT: Both = [
    "Un picco più breve non ferma la misura.",
    "A shorter peak doesn't stop the measurement.",
];
pub const NO_SENSOR: Both = [
    "Il tuo PC non comunica questo valore.",
    "Your PC doesn't provide this value.",
];
/// Of the processor, when the app could read it from its sensors.
pub const NO_HEAT: Both = [
    "Windows non la dà. Per leggerla attiva Temperatura di ogni core nelle Opzioni di Monitor live.",
    "Windows doesn't give it. To read it turn on Temperature of each core in Live monitor's Options.",
];
pub const BACKGROUND: Both = [
    "Puoi ridurre la finestra o chiuderla con la X: l'app resta accanto all'orologio e continua. Dopo un riavvio del PC aprila di nuovo.",
    "You can minimize the window or close it with the X: the app stays next to the clock and goes on. After restarting the PC open it again.",
];
/// The X ends the whole app, as the user chose in Settings.
pub const FOREGROUND: Both = [
    "Puoi ridurre la finestra, ma non chiuderla: con le tue impostazioni la X chiude tutta l'app.",
    "You can minimize the window but not close it: with your settings the X ends the whole app.",
];
pub const TURN_ON: Both = ["Attiva", "Turn on"];
pub const TURN_OFF: Both = ["Disattiva", "Turn off"];
pub const OFF_LOG: Both = [
    "Misura durante un'app spenta",
    "Measure while using an app off",
];
pub const ON_LOG: Both = [
    "Misura durante un'app attiva",
    "Measure while using an app on",
];

pub fn cap(cap: Cap) -> Both {
    match cap {
        Cap::CpuHeat => ["Temperatura del processore", "Processor temperature"],
        Cap::GpuHeat => [
            "Temperatura della scheda video",
            "Graphics card temperature",
        ],
        Cap::CpuUse => ["Uso del processore", "Processor use"],
        Cap::GpuUse => ["Uso della scheda video", "Graphics card use"],
    }
}
