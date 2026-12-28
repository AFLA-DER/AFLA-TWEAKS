//! Texts of the Display page's colors, HDR and videos, and of the makers'
//! programs in Drivers.

use afla_core::graphics::{Part, Video};
use afla_system::display::filter::Filter;
use afla_system::maker_apps::MakerApp;

use super::Both;
use super::tools::Levels;

pub const COLORS: Both = ["Colori dello schermo", "Screen colors"];
/// "{name}": the monitor, with its number.
pub const COLORS_TEXT: Both = [
    "Solo per lo schermo {name}. Tieni d'occhio l'immagine mentre muovi le barre.",
    "For the screen {name} only. Keep an eye on the picture while you move the bars.",
];
pub const READING: Both = ["Leggo i colori…", "Reading the colors…"];
pub const COLORS_NONE: Both = [
    "Né Windows né il driver lasciano cambiare i colori di questo schermo.",
    "Neither Windows nor the driver lets this screen's colors be changed.",
];
pub const COLORS_FAILED: Both = [
    "Il driver non ha risposto: qui sotto c'è solo quello che offre Windows",
    "The driver gave no answer: below is only what Windows offers",
];
pub const DEFAULTS: Both = ["Valori iniziali", "Defaults"];
pub const DEFAULT_ONE: Both = ["Valore iniziale", "Default"];
/// As they were before the app changed them, not the defaults.
pub const PUT_BACK: Both = ["Rimetti com'era", "Put back as it was"];
pub const PUT_BACK_FAILED: Both = [
    "Alcuni colori non sono tornati com'erano",
    "Some colors did not go back to how they were",
];
pub const SET_FAILED: Both = [
    "Il cambio non è stato accettato",
    "The change was not accepted",
];
pub const BRIGHTNESS_NOTE: Both = [
    "La luminosità qui schiarisce o scurisce l'immagine. Quella della retroilluminazione si cambia dai tasti del monitor o del portatile.",
    "Brightness here lightens or darkens the picture. The backlight's changes from the buttons of the monitor or of the laptop.",
];
/// "{parts}": those that go through Windows and not through the driver.
pub const LIGHT_NOTE: Both = [
    "Un gioco o la sospensione possono azzerare: {parts}. L'app rimette tutto quando si avvia dopo il prossimo accesso a Windows.",
    "A game or sleep can reset: {parts}. The app puts everything back when it starts after your next sign-in to Windows.",
];
/// "{parts}": as above.
pub const LIGHT_IN_HDR: Both = [
    "Con l'HDR acceso si calibra in Windows: {parts}. Il pulsante è qui sotto, in HDR.",
    "With HDR on, calibrate in Windows: {parts}. The button is below, in HDR.",
];

pub const PICTURE: Both = ["Immagine di prova", "Test picture"];
pub const PICTURE_TEXT: Both = [
    "Sotto il tramonto: colori puri, quattro toni di pelle, sfumature e grigi. Nell'ultima riga ogni gradino si deve distinguere dal vicino.",
    "Under the sunset: pure colors, four skin tones, gradients and grays. In the last row you should tell each step from the next.",
];
pub const PICTURE_OPEN: Both = ["Apri su questo schermo", "Open on this screen"];

pub fn part(part: Part) -> Both {
    match part {
        Part::Vibrance => ["Brillantezza digitale", "Digital vibrance"],
        Part::Hue => ["Tonalità", "Hue"],
        Part::Saturation => ["Saturazione", "Saturation"],
        Part::Brightness => ["Luminosità", "Brightness"],
        Part::Contrast => ["Contrasto", "Contrast"],
        Part::Gamma => ["Gamma", "Gamma"],
    }
}

pub const HDR_TEXT: Both = [
    "Luci più forti e più colori, nei giochi e nei film fatti in HDR. Lo accende Windows, con schede NVIDIA, AMD e Intel.",
    "Brighter lights and more colors, in games and films made in HDR. Windows turns it on, with NVIDIA, AMD and Intel cards.",
];
/// "{name}": the monitor, with its number.
pub const HDR_NONE: Both = [
    "Secondo Windows lo schermo {name} non può usarlo. Se il monitor ha l'HDR, controlla che sia acceso nel suo menu e prova un altro cavo o un'altra presa.",
    "According to Windows, the screen {name} can't use it. If the monitor has HDR, check that it is on in its menu and try another cable or socket.",
];
pub const HDR_FAILED: Both = ["L'HDR non è cambiato", "HDR did not change"];
pub const HDR_SCREEN: Both = ["HDR su questo schermo", "HDR on this screen"];
pub const HDR_SCREEN_NOTE: Both = [
    "Lo schermo può restare nero per qualche secondo.",
    "The screen may stay black for a few seconds.",
];
pub const HDR_VIDEO: Both = ["Video in streaming in HDR", "HDR video streaming"];
pub const HDR_VIDEO_NOTE: Both = [
    "I video HDR del browser e delle app. Vale per tutti gli schermi.",
    "HDR videos in the browser and in apps. For all the screens.",
];

pub const FILTERS: Both = ["Modalità daltonico", "Color blind mode"];
pub const FILTERS_TEXT: Both = [
    "Cambia i colori di tutti gli schermi per chi ne confonde alcuni. Scegli quello con cui distingui meglio l'immagine di prova.",
    "Changes the colors of all the screens for people who confuse some of them. Pick the one that makes the test picture easiest to tell apart.",
];
pub const FILTERS_UNREADABLE: Both = [
    "Non riesco a leggere il filtro di Windows",
    "Can't read Windows' filter",
];
pub const INTENSITY: Both = ["Intensità", "Intensity"];
pub const INTENSITY_NOTE: Both = [
    "Quanto il filtro sposta i colori.",
    "How far the filter moves the colors.",
];
pub const BOOST: Both = ["Rinforzo", "Boost"];
pub const BOOST_NOTE: Both = [
    "Quanto risaltano i colori che confondi.",
    "How much the colors you confuse stand out.",
];

/// Its name, and who it is for.
pub fn filter(filter: Filter) -> [Both; 2] {
    match filter {
        Filter::GreenWeak => [
            ["Verde debole", "Green weak"],
            ["Rosso e verde, deuteranopia", "Red and green, deuteranopia"],
        ],
        Filter::RedWeak => [
            ["Rosso debole", "Red weak"],
            ["Rosso e verde, protanopia", "Red and green, protanopia"],
        ],
        Filter::BlueYellow => [
            ["Blu debole", "Blue weak"],
            ["Blu e giallo, tritanopia", "Blue and yellow, tritanopia"],
        ],
        Filter::Gray => [
            ["Scala di grigi", "Grayscale"],
            ["Senza colori", "Without colors"],
        ],
        Filter::Inverted => [
            ["Colori invertiti", "Inverted colors"],
            ["Il chiaro diventa scuro", "Light turns dark"],
        ],
        Filter::GrayInverted => [
            ["Grigi invertiti", "Inverted grays"],
            [
                "Senza colori, il chiaro diventa scuro",
                "Without colors, light turns dark",
            ],
        ],
    }
}

pub const VIDEOS: Both = ["Video più nitidi", "Sharper videos"];
pub const VIDEOS_TEXT: Both = [
    "La scheda video migliora i video a bassa risoluzione, nel browser e nei lettori che la usano. I giochi non cambiano.",
    "The graphics card improves low resolution videos, in the browser and in the players that use it. Games don't change.",
];

/// Its name, and what it does.
pub fn video(video: Video) -> [Both; 2] {
    match video {
        Video::RtxSuper => [
            ["RTX Video Super Resolution", "RTX Video Super Resolution"],
            [
                "Più alto è il livello, più lavora la scheda.",
                "The higher the level, the harder the card works.",
            ],
        ],
        Video::RtxHdr => [
            ["RTX Video HDR", "RTX Video HDR"],
            [
                "Dà l'HDR ai video che non ce l'hanno. Serve l'HDR acceso.",
                "Gives HDR to videos without it. HDR has to be on.",
            ],
        ],
        Video::AmdSuper => [
            ["AMD Video Super Resolution", "AMD Video Super Resolution"],
            [
                "Ingrandisce i video senza farli sgranare.",
                "Makes videos bigger without making them blurry.",
            ],
        ],
        Video::AmdUpscale => [
            ["AMD Video Upscale", "AMD Video Upscale"],
            [
                "Rende più nitidi i video ingranditi.",
                "Makes enlarged videos sharper.",
            ],
        ],
    }
}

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

// The Display page: under the name of each setting.
pub const SIZE_NOTE: [Levels; 2] = [
    [
        "Più è alta, più l'immagine è nitida.",
        "Quanti punti formano l'immagine: la più alta del monitor è la più nitida.",
        "Le modalità del driver (EnumDisplaySettingsEx). Quella nativa evita il ridimensionamento.",
    ],
    [
        "The higher, the sharper the picture.",
        "How many dots make up the picture: the monitor's highest is the sharpest.",
        "The driver's modes (EnumDisplaySettingsEx). The native one avoids scaling.",
    ],
];
pub const RATE_NOTE: [Levels; 2] = [
    [
        "Più è alta, più i movimenti sono fluidi.",
        "Quante volte al secondo il monitor ridisegna l'immagine: più è alta, più il movimento è fluido.",
        "L'intervallo fra due immagini scende con la frequenza (16,7 ms a 60 Hz, 6,9 ms a 144 Hz), e con lui la latenza.",
    ],
    [
        "The higher, the smoother the movement.",
        "How many times a second the monitor redraws the picture: the higher, the smoother the motion.",
        "The time between two pictures shrinks as the rate grows (16.7 ms at 60 Hz, 6.9 ms at 144 Hz), and so does the latency.",
    ],
];
pub const TURN_NOTE: Both = [
    "Per un monitor in verticale o montato capovolto.",
    "For a monitor in portrait, or mounted upside down.",
];
pub const INCHES: Both = ["Grandezza", "Size"];
pub const INCHES_NOTE: Both = [
    "In pollici, letta dal monitor: serve a disegnarlo in proporzione agli altri. Se è sbagliata, correggila qui.",
    "In inches, as the monitor says it: it is drawn in proportion to the others. If it is wrong, correct it here.",
];
pub const INCHES_LESS: Both = ["Più piccolo", "Smaller"];
pub const INCHES_MORE: Both = ["Più grande", "Bigger"];
pub const INCHES_READ: Both = ["Torna alla misura letta", "Back to the size read"];
pub const PICK: Both = [
    "Trascina gli schermi per metterli come sulla scrivania e girali con la freccia. Un clic sceglie quello da regolare.",
    "Drag the screens to place them as on your desk, and turn them with the arrow. A click picks the one to set.",
];
/// With one screen alone.
pub const PICK_ONE: Both = ["La freccia gira lo schermo.", "The arrow turns the screen."];
pub const HELP: Both = ["Se qualcosa non torna", "If something looks off"];

/// Where the changes are, in Backup.
pub const PLACE: Both = ["Schermo", "Display"];

pub const APPS: Both = ["Programmi della scheda video", "Graphics card programs"];
pub const APPS_TEXT: Both = [
    "I programmi per gestire la tua scheda: aprili da qui o scaricali.",
    "The programs to manage your card: open them from here, or download them.",
];
pub const HERE: Both = ["Su questo PC", "On this PC"];
pub const NOT_HERE: Both = ["Non installato", "Not installed"];
pub const FROM_STORE: Both = [
    "Arriva dal Microsoft Store, con WinGet.",
    "It comes from the Microsoft Store, through WinGet.",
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
    "Sta nel pacchetto del driver AMD: l'app li scarica insieme dal sito di AMD.",
    "It is in the AMD driver's package: the app downloads both from AMD's site.",
];
/// Asking a card's maker alone. "{maker}": its name.
pub const ASKING: Both = [
    "Chiedo al sito di {maker} il driver giusto…",
    "Asking {maker}'s site for the right driver…",
];

// The Drivers page: one panel for each graphics card.
pub const INSTALLED: Both = ["Installato", "Installed"];
pub const LATEST: Both = ["Ultima versione", "Latest version"];
pub const NOT_CHECKED: Both = ["Da controllare", "Not checked yet"];
pub const BASIC: Both = ["Quello di base", "The basic one"];
pub const BASIC_NOTE: Both = ["di Windows", "from Windows"];
pub const UP_TO_DATE: Both = ["Aggiornato", "Up to date"];
pub const UPDATE: Both = ["C'è una versione nuova", "New version available"];
pub const MISSING: Both = ["Driver mancante", "Driver missing"];
pub const OFF: Both = ["Disattivata", "Turned off"];
pub const OFF_TEXT: Both = [
    "Questa scheda è disattivata in Gestione dispositivi, quindi Windows non la usa. Per usarla riattivala, poi installa il suo driver.",
    "This card is turned off in Device Manager, so Windows doesn't use it. To use it, turn it on, then install its driver.",
];
pub const TURN_ON: Both = ["Riattiva la scheda", "Turn the card on"];
/// "{maker}": of the card, as Windows may only know it as a basic one.
pub const ASK_ON: Both = [
    "Riattivare la scheda video {maker}?",
    "Turn the {maker} graphics card on?",
];
pub const ASK_ON_TEXT: Both = [
    "Windows ricomincia a usare la scheda, come da Gestione dispositivi. Lo schermo può sfarfallare o diventare nero per qualche secondo. Windows può anche cercare e installare da solo il suo driver.\n\nPer tornare indietro disattivala in Gestione dispositivi.",
    "Windows goes back to using the card, as from Device Manager. The screen may flicker or go black for a few seconds. Windows may also look for its driver and install it by itself.\n\nTo go back, turn it off in Device Manager.",
];
pub const ASK_ON_PRO: Both = [
    "Riattivare una scheda cambia Windows per tutti gli account: l'app lo fa solo in modalità Pro, con il permesso dell'amministratore, che Windows ti chiede subito dopo. Poi confermi la riattivazione.",
    "Turning a card on changes Windows for every account: the app only does it in Pro mode, with the administrator's permission, which Windows asks for right after. Then you confirm.",
];
pub const TURNING_ON: Both = ["Riattivo la scheda…", "Turning the card on…"];
pub const TURNED_ON: Both = ["Scheda riattivata.", "The card is on."];
pub const ON_AFTER_RESTART: Both = [
    "Scheda riattivata: riavvia il PC per finire.",
    "The card is on: restart the PC to finish.",
];

/// "{version}": the one in use.
pub const AGAIN: Both = ["Reinstalla la {version}", "Reinstall {version}"];
pub const IN_USE: Both = ["in uso", "in use"];
pub const OTHER_VERSION: Both = ["Cambia versione", "Change version"];
pub const EARLIER: Both = ["Versioni precedenti", "Earlier versions"];
pub const LOOKING: Both = [
    "Cerco le versioni precedenti…",
    "Looking for earlier versions…",
];
/// "{date}", "{size}" of the version chosen.
pub const RELEASED: Both = ["Uscita il {date} · {size}", "Released on {date} · {size}"];
pub const OLDER_NOTE: Both = [
    "È più vecchia di quella in uso: può servire se l'ultima dà problemi, ma le mancano le correzioni di sicurezza uscite dopo.",
    "It is older than the one in use: it can help when the latest one gives trouble, but it lacks the security fixes released since.",
];
pub const NOT_THERE: Both = [
    "{maker} non offre più la versione {version}: puoi installare solo le altre.",
    "{maker} no longer offers version {version}: you can only install the others.",
];

/// "{maker}" and "{version}": the package on the disk.
pub const KEPT: Both = [
    "File del driver {maker} {version} conservato",
    "{maker} driver {version}: file kept",
];
/// "{size}": of the package.
pub const KEPT_TEXT: Both = [
    "L'app non ha ancora confermato che è installato. Se riprovi non riscarichi il file ({size}).",
    "The app hasn't confirmed yet that it is installed. If you try again you don't download the file ({size}) again.",
];
pub const KEPT_RESTART: Both = [
    "Driver {maker} {version} installato: riavvia il PC per finire",
    "{maker} driver {version} installed: restart the PC to finish",
];
pub const KEPT_DELETE: Both = ["Elimina il file", "Delete the file"];
pub const KEPT_ELSEWHERE: Both = [
    "Eliminazione di un driver scaricato",
    "Deletion of a downloaded driver",
];
pub const FOLDER: Both = ["Cartella dei driver scaricati", "Downloaded drivers folder"];
pub const NO_FOLDER: Both = [
    "Non c'è nessun driver scaricato: la cartella si crea con il primo download e il file si elimina quando il driver è installato.",
    "There is no downloaded driver: the folder is made with the first download, and the file is deleted once the driver is installed.",
];
pub const STUDIO: Both = [
    "Studio, per i programmi creativi",
    "Studio, for creative programs",
];
pub const TODAY: Both = ["oggi", "today"];
pub const YESTERDAY: Both = ["ieri", "yesterday"];
pub const DAYS_AGO: Both = ["{n} giorni fa", "{n} days ago"];
pub const CHECKED_AT: Both = ["Controllato alle {time}", "Checked at {time}"];
pub const NO_CARDS: Both = [
    "Windows non indica schede video NVIDIA, AMD o Intel.",
    "Windows reports no NVIDIA, AMD or Intel graphics card.",
];
pub const READING_DEVICES: Both = ["Leggo i dispositivi…", "Reading the devices…"];
pub const IN_PRO: Both = [
    "L'app installa i driver in modalità Pro.",
    "The app installs drivers in Pro mode.",
];
pub const ASK_PRO: Both = ["Passare alla modalità Pro?", "Switch to Pro mode?"];
pub const ASK_PRO_TEXT: Both = [
    "Installare un driver cambia Windows per tutti gli account: l'app lo fa solo in modalità Pro, con il permesso dell'amministratore, che Windows ti chiede subito dopo. Poi scegli la versione e le parti: niente si scarica finché non lo confermi.\n\nSe preferisci restare in Base, scarica il driver dalla pagina ufficiale. In Base torni quando vuoi, dal menu del profilo.",
    "Installing a driver changes Windows for every account: the app only does it in Pro mode, with the administrator's permission, which Windows asks for right after. Then you pick the version and the parts: nothing is downloaded until you confirm.\n\nIf you would rather stay in Base, download the driver from the official page. You can go back to Base at any time, from the profile menu.",
];
pub const SWITCH_TO_PRO: Both = ["Passa a Pro", "Switch to Pro"];

pub const TROUBLE: Both = ["Dispositivi con problemi", "Devices with problems"];
pub const TROUBLE_TEXT: Both = [
    "Windows li segna con un avviso in Gestione dispositivi. Quelli che hai disattivato tu non sono in elenco.",
    "Windows marks them with a warning in Device Manager. Those you turned off are not listed.",
];
pub const DEVICE_MANAGER: Both = ["Apri Gestione dispositivi", "Open Device Manager"];
/// Without a driver Windows may not know its name.
pub const UNKNOWN_DEVICE: Both = ["Dispositivo sconosciuto", "Unknown device"];
pub const OTHER_DEVICES: Both = ["Altri dispositivi", "Other devices"];
pub const COPY_ID: Both = ["Copia il codice", "Copy the code"];
pub const ID_COPIED: Both = ["Codice copiato", "Code copied"];
pub const NO_DRIVER: Both = [
    "Per un driver che manca premi prima \"Controlla i driver\": se Microsoft ce l'ha, lo trovi lì. Altrimenti di solito è uno di quelli della scheda madre o del portatile, a partire dal chipset: scaricali dal sito di chi ha fatto il PC. Il codice dice quale pezzo è.",
    "For a missing driver, press \"Check the drivers\" first: if Microsoft has it, you find it there. Otherwise it is usually one of the motherboard's or laptop's, starting with the chipset: get them from the site of the PC's maker. The code says which part it is.",
];

/// What a device without a type is, from how it is connected.
pub fn bus(id: &str) -> Option<Both> {
    let (bus, _) = id.split_once('\\')?;
    Some(match bus.to_uppercase().as_str() {
        "ACPI" => ["Parte della scheda madre", "Part of the motherboard"],
        "PCI" => ["Scheda o chip interno", "Internal card or chip"],
        "USB" => ["Dispositivo USB", "USB device"],
        _ => return None,
    })
}

/// What Device Manager's number means, in short.
pub fn trouble(code: u32) -> Both {
    match code {
        28 => ["Manca il driver", "The driver is missing"],
        10 => ["Non si avvia", "It doesn't start"],
        14 => [
            "Aspetta il riavvio del PC",
            "It waits for the PC to restart",
        ],
        31 | 39 => [
            "Windows non carica il suo driver",
            "Windows can't load its driver",
        ],
        43 => [
            "Windows l'ha fermato perché segnala errori",
            "Windows stopped it because it reports errors",
        ],
        52 => [
            "Windows non riconosce la firma del suo driver",
            "Windows can't verify its driver's signature",
        ],
        _ => ["Non funziona bene", "It doesn't work properly"],
    }
}
pub const CODE: Both = ["codice", "code"];

pub const OFFERS_LATER: Both = [
    "Premi \"Controlla i driver\" per vedere che cosa propone Microsoft per questo PC.",
    "Press \"Check the drivers\" to see what Microsoft offers for this PC.",
];
pub const OFFERS_WAIT: Both = [
    "Aspetto Windows Update: può durare un minuto…",
    "Waiting for Windows Update: it can take a minute…",
];
pub const OTHERS: Both = ["Driver installati", "Installed drivers"];
/// "{n}": how many.
pub const OTHERS_TEXT: Both = [
    "{n} driver di altri produttori, oltre alle schede video. Quelli di Microsoft non sono in elenco.",
    "{n} drivers by other makers, besides the graphics cards. Microsoft's are not listed.",
];
pub const SHOW: Both = ["Mostra", "Show"];
pub const HIDE: Both = ["Nascondi", "Hide"];

/// "{name}": the program.
pub const APP_FAILED: Both = ["{name} non si è aperto", "{name} didn't open"];
