//! Texts of the Display page's colors and super resolution, and of the makers'
//! programs in Drivers.

use afla_core::graphics::Part;
use afla_system::maker_apps::MakerApp;

use super::Both;

pub const COLORS: Both = ["Colori dello schermo", "Screen colors"];
/// "{name}": the monitor.
pub const COLORS_TEXT: Both = [
    "Valgono solo per {name}, in Windows e nei giochi. Il cambio si applica quando lasci la barra.",
    "They apply to {name} only, in Windows and in games. The change applies when you let go of the bar.",
];
pub const READING: Both = [
    "Leggo i colori dal driver…",
    "Reading the colors from the driver…",
];
/// "{adapter}": the graphics card the monitor is connected to.
pub const COLORS_NONE: Both = [
    "Questo schermo usa {adapter}, che qui non offre i colori. Servono una scheda NVIDIA o AMD e il driver del produttore.",
    "This screen uses {adapter}, which offers no colors here. It takes an NVIDIA or AMD card and its maker's driver.",
];
pub const COLORS_FAILED: Both = [
    "Il driver non ha risposto sui colori",
    "The driver gave no answer about the colors",
];
pub const DEFAULTS: Both = ["Valori del driver", "Driver defaults"];
pub const SET_FAILED: Both = [
    "Il driver non ha accettato il cambio",
    "The driver did not take the change",
];

pub fn part(part: Part) -> Both {
    match part {
        Part::Vibrance => ["Vivacità", "Vibrance"],
        Part::Hue => ["Tonalità", "Hue"],
        Part::Saturation => ["Saturazione", "Saturation"],
        Part::Brightness => ["Luminosità", "Brightness"],
        Part::Contrast => ["Contrasto", "Contrast"],
    }
}

pub const VIDEO: Both = ["RTX Video Super Resolution", "RTX Video Super Resolution"];
pub const VIDEO_TEXT: Both = [
    "Rende più nitidi i video a bassa risoluzione nel browser e nei lettori che la usano. Non cambia i giochi. Più alto è il livello, più lavora la scheda video.",
    "Makes low resolution videos sharper in the browser and in the players that use it. Games don't change. The higher the level, the harder the graphics card works.",
];

/// A level of `VIDEO_LEVELS`.
pub fn video_level(level: u32) -> Both {
    match level {
        0 => ["Spenta", "Off"],
        1 => ["1, leggera", "1, light"],
        2 => ["2", "2"],
        3 => ["3", "3"],
        4 => ["4, massima", "4, strongest"],
        _ => ["Automatica", "Automatic"],
    }
}

/// Where the changes are, in Backup.
pub const PLACE: Both = ["Schermo", "Display"];

pub const APPS: Both = ["Programmi della scheda video", "Graphics card programs"];
pub const APPS_TEXT: Both = [
    "I programmi ufficiali di chi ha fatto la tua scheda. Quelli di NVIDIA arrivano dal Microsoft Store con WinGet.",
    "The official programs of your card's maker. NVIDIA's come from the Microsoft Store through WinGet.",
];

pub fn app(app: MakerApp) -> Both {
    match app {
        MakerApp::NvidiaApp => [
            "L'app nuova: driver, impostazioni dei giochi, registrazione e overlay.",
            "The new app: drivers, game settings, recording and overlay.",
        ],
        MakerApp::NvidiaPanel => [
            "Il vecchio pannello di controllo: impostazioni 3D, risoluzioni e colori.",
            "The old control panel: 3D settings, resolutions and colors.",
        ],
        MakerApp::AmdSoftware => [
            "Impostazioni dei giochi, colori, registrazione e prestazioni.",
            "Game settings, colors, recording and performance.",
        ],
    }
}

pub const AMD_WITH_DRIVER: Both = [
    "Non è su questo PC. Arriva con il driver AMD: installalo da questa pagina o dal sito.",
    "Not on this PC. It comes with the AMD driver: install it from this page or from the site.",
];
/// "{name}": the program.
pub const APP_FAILED: Both = ["{name} non si è aperto", "{name} didn't open"];
