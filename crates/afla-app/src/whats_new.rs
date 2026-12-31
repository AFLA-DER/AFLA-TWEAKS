//! "What's new": every version and what it brought, one change at a time, in
//! a window over the page. It opens from the version number in the title bar
//! (top left), from the home page's "All updates", from the profile menu and
//! from the notification of an installed update (the user's choice,
//! 28/11/2026: one window for all of them).
//!
//! On the left, the versions with their changes; on the right, the chosen
//! change with a picture, its version, title and text; at the bottom, where
//! it is in the list and the way forward. ← and → move, Esc closes.
//!
//! The contents are the real history (`HISTORY`), since 2/12/2026; until
//! then the window showed made-up examples (the user's request of 28/11/2026).

use afla_core::changelog::Text;
use afla_core::settings::{Language, Settings};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, modal, scroll_list};
use crate::i18n::Tr;
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, GlowKind, MONO, R_CONTROL, R_TILE, Rest, Ui, button, glow, icon_badge, icon_button,
    size_px, small_button,
};

/// What a change is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Something new, with its own picture and color.
    New,
    /// Small improvements, listed together.
    Improved,
    /// Problems solved, listed together.
    Fixed,
}

/// One change.
#[derive(Clone, Copy, Debug)]
pub struct Change {
    pub kind: Kind,
    pub icon: IconName,
    /// Which of the palette's four colors marks it.
    pub color: usize,
    pub title: Text,
    pub text: Text,
    /// For improvements and fixes: one line each.
    pub points: &'static [Text],
}

/// A version and its changes.
#[derive(Clone, Copy, Debug)]
pub struct Release {
    pub version: &'static str,
    pub changes: &'static [Change],
}

const fn t(it: &'static str, en: &'static str) -> Text {
    Text { it, en }
}

const fn new(icon: IconName, color: usize, title: Text, text: Text) -> Change {
    Change {
        kind: Kind::New,
        icon,
        color,
        title,
        text,
        points: &[],
    }
}

/// Every version, newest first.
pub const HISTORY: &[Release] = &[
    Release {
        version: "0.5.1",
        changes: &[
            new(
                IconName::Sparkles,
                0,
                t("Tema di Capodanno", "New Year theme"),
                t(
                    "Fuochi d'artificio, città e lanterne dietro ogni pagina, e il conto alla rovescia nella barra del titolo. Si accende da Impostazioni.",
                    "Fireworks, a city and lanterns behind every page, and the countdown in the title bar. Turn it on in Settings.",
                ),
            ),
            new(
                IconName::Package,
                1,
                t(
                    "Programmi dal tasto destro",
                    "Programs from the right click",
                ),
                t(
                    "Su un programma installato, il tasto destro lo avvia o apre la cartella del suo file.",
                    "On an installed program, a right click starts it or opens the folder of its file.",
                ),
            ),
            Change {
                kind: Kind::Improved,
                icon: IconName::Keyboard,
                color: 2,
                title: t("Miglioramenti", "Improvements"),
                text: t(
                    "Tastiera, macro, energia e temperature.",
                    "Keyboard, macros, power and temperatures.",
                ),
                points: &[
                    t(
                        "Otto effetti in più per le luci della tastiera.",
                        "Eight more keyboard light effects.",
                    ),
                    t(
                        "Un solo pulsante per creare una macro e un tasto per fermarla.",
                        "One button to make a macro and a key to stop it.",
                    ),
                    t(
                        "I piani AFLA già presenti si riusano o si ripristinano.",
                        "AFLA plans already on the PC are used again or restored.",
                    ),
                    t(
                        "PawnIO si installa anche dalla prima configurazione.",
                        "PawnIO can be installed from the first setup too.",
                    ),
                ],
            },
            Change {
                kind: Kind::Fixed,
                icon: IconName::CheckCheck,
                color: 3,
                title: t("Correzioni", "Fixes"),
                text: t(
                    "Finestra, disinstallazione e Linux.",
                    "Window, uninstalling and Linux.",
                ),
                points: &[
                    t(
                        "Riduci, ingrandisci e chiudi rispondono sempre al clic.",
                        "Minimize, maximize and close always take the click.",
                    ),
                    t(
                        "La disinstallazione trova collegamenti e tipi di file rimasti.",
                        "Uninstalling finds the shortcuts and file types left.",
                    ),
                    t(
                        "Linux: Arch crea il suo account e Stamp funziona.",
                        "Linux: Arch creates its account and Print Screen works.",
                    ),
                ],
            },
        ],
    },
    Release {
        version: "0.5.0",
        changes: &[
            new(
                IconName::Lightbulb,
                0,
                t("Consigli nella Home", "Advice in Home"),
                t(
                    "Sotto la ricerca trovi al massimo tre cose da sistemare, dalla più importante: un disco che segnala problemi, lo schermo fermo a 60 Hz, troppi programmi all'avvio. Un pulsante apre la pagina giusta, Ignora la toglie. Se non c'è niente, leggi Tutto a posto.",
                    "Under the search you find at most three things to fix, the most important first: a drive that reports problems, a display stuck at 60 Hz, too many startup programs. One button opens the right page, Ignore takes it away. When there is nothing, you read All good.",
                ),
            ),
            new(
                IconName::MemoryStick,
                1,
                t("Moduli di memoria", "Memory modules"),
                t(
                    "In Monitor live la scheda della memoria mostra ogni slot: capacità, tipo, marca e velocità, quanti sono liberi e se il profilo XMP o EXPO sembra spento.",
                    "In Live monitor the memory card shows each slot: size, type, brand and speed, how many are free and whether the XMP or EXPO profile seems off.",
                ),
            ),
            new(
                IconName::Activity,
                2,
                t("Misura durante un'app", "Measure while using an app"),
                t(
                    "Monitor live misura il PC mentre giochi: parte quando apri l'app, dopo un'attesa o con una scorciatoia, dura quanto vuoi e si ferma da sola se il PC scalda o lavora troppo. Continua anche con la finestra chiusa e un avviso ti dice quando ha finito.",
                    "Live monitor measures the PC while you play: it starts when you open the app, after a wait or with a shortcut, lasts as long as you want and stops by itself if the PC gets too hot or too busy. It goes on with the window closed too, and a notification tells you when it is done.",
                ),
            ),
            new(
                IconName::Thermometer,
                3,
                t(
                    "Dischi, temperature, rete e cambiamenti",
                    "Drives, temperatures, network and changes",
                ),
                t(
                    "Monitor live mostra l'usura nella scheda di ogni disco e una notifica avvisa se la scheda video resta troppo calda (in Pro anche il processore). In Pro, la pagina Rete dice chi usa Internet. In Diagnostica un diario mostra cosa è cambiato, accanto agli errori.",
                    "Live monitor shows the wear in each drive's card, and a notification warns if the graphics card stays too hot (in Pro the processor too). In Pro, the Network page says who uses the Internet. In Diagnostics a diary shows what changed, next to the errors.",
                ),
            ),
            new(
                IconName::SlidersHorizontal,
                0,
                t("100 tweak", "100 tweaks"),
                t(
                    "Un elenco molto più ampio, con una categoria per Esplora file e barra delle applicazioni e il driver nativo di Windows per gli SSD. Nessun doppione: ciò che sta in Personalizzazione, Energia o Mouse si cambia solo lì. In Riparazioni un pulsante riavvia il PC nel BIOS una volta sola.",
                    "A much longer list, with a category for File Explorer and the taskbar and Windows' native driver for SSDs. No doubles: what Personalize, Power or Mouse has is changed only there. In Repairs a button restarts the PC into the BIOS, once.",
                ),
            ),
            new(
                IconName::Zap,
                1,
                t("Tre piani per l'energia", "Three power plans"),
                t(
                    "In Energia trovi AFLA-ECO, AFLA-BALANCED e AFLA-PERFORMANCE: dal più silenzioso al più veloce. Nessuno spegne lo schermo o sospende il PC da solo.",
                    "In Power you find AFLA-ECO, AFLA-BALANCED and AFLA-PERFORMANCE: from the quietest to the fastest. None of them turns off the screen or puts the PC to sleep by itself.",
                ),
            ),
            new(
                IconName::Power,
                2,
                t("Servizi su misura", "Tailored services"),
                t(
                    "In Pro, dalla pagina Servizi: spunti quello che usi, dal Wi-Fi alla stampa, e l'app disattiva i servizi di quello che non usi. Il resto parte solo quando serve; scegli tu quali app, come Wallpaper Engine, partono ancora da sole. Vedi l'elenco prima di applicare e li rimetti com'erano, tutti o uno alla volta.",
                    "In Pro, from the Services page: you tick what you use, from Wi-Fi to printing, and the app disables the services of what you don't use. The rest starts only when needed; you choose which apps, such as Wallpaper Engine, still start by themselves. You see the list before anything changes and can put them back, all or one at a time.",
                ),
            ),
            new(
                IconName::Monitor,
                3,
                t(
                    "Schermo: risoluzioni, luce notturna e colori",
                    "Display: resolutions, night light and colors",
                ),
                t(
                    "Scrivi una risoluzione su misura, anche solo per quando apri un gioco: l'app dice se l'immagine riempie lo schermo. Ci sono anche HDR, luce notturna, profili di colore e calibrazione.",
                    "Type a custom resolution, even only for when you open a game: the app says whether the picture fills the screen. HDR, night light, color profiles and calibration are there too.",
                ),
            ),
            new(
                IconName::MonitorCog,
                0,
                t(
                    "Driver video: scegli la versione",
                    "Graphics drivers: choose the version",
                ),
                t(
                    "In Driver scegli quale versione del driver NVIDIA o AMD installare, anche una più vecchia di quella che hai.",
                    "In Drivers you choose which version of the NVIDIA or AMD driver to install, even one older than yours.",
                ),
            ),
            new(
                IconName::Eye,
                1,
                t("Modalità daltonico", "Color blind mode"),
                t(
                    "In Schermo accendi il filtro per chi confonde alcuni colori, scegli il tipo e regoli intensità e rinforzo. Vale per tutti gli schermi e resta anche dopo il riavvio.",
                    "In Display you turn on the filter for people who confuse some colors, pick its kind and set intensity and boost. It is for all the screens and stays after a restart.",
                ),
            ),
            new(
                IconName::Type,
                2,
                t(
                    "Un font per chi ha la dislessia",
                    "A font for people with dyslexia",
                ),
                t(
                    "Tra i caratteri di Impostazioni › Aspetto c'è OpenDyslexic, disegnato per chi ha la dislessia. Non aiuta tutti allo stesso modo: provalo e tieni quello con cui leggi meglio.",
                    "Among the fonts in Settings › Appearance there is OpenDyslexic, designed for people with dyslexia. It doesn't help everyone in the same way: try it and keep the one you read best.",
                ),
            ),
            new(
                IconName::Keyboard,
                3,
                t(
                    "Tastiera, Mouse, Macro e USB",
                    "Keyboard, Mouse, Macros and USB",
                ),
                t(
                    "Quattro pagine nuove nel menu Dispositivi. Clicchi un tasto o un pulsante sul disegno e scegli cosa fa, regoli DPI, luci e switch magnetici dei modelli compatibili e vedi cosa c'è in ogni porta USB. In Pro crei macro con tasti, clic e trascinamenti; all'inizio sono spente. I tasti che premi non vengono mai salvati, tranne quelli che registri in una macro.",
                    "Four new pages in the Devices menu. You click a key or a button on the drawing and choose what it does, set DPI, lights and magnetic switches of the supported models and see what is in each USB port. In Pro you make macros with keys, clicks and drags; they are off at first. The keys you press are never saved, except those you record in a macro.",
                ),
            ),
            new(
                IconName::BatteryCharging,
                0,
                t("Batteria del mouse", "The mouse's battery"),
                t(
                    "Accanto all'orologio una sola icona mostra la carica del mouse: un disegno, anche tuo, oppure il numero, e tutti e due cambiano con la carica. Si mette da sola nella barra di Windows. Con un clic apre una piccola finestra con il mouse, il profilo attivo, quanto dura ancora la batteria e in quanto si ricarica. Se vuoi, un avviso all'80% ti ricorda di staccare il cavo e uno al 20% di ricaricare.",
                    "By the clock, a single icon shows the mouse's charge: a drawing, one of yours too, or the number, and both change with the charge. It puts itself on the Windows taskbar. A click opens a small window with the mouse, its active profile, how long the battery still lasts and how long it takes to charge. If you want, a reminder at 80% tells you to unplug the cable and one at 20% to charge it.",
                ),
            ),
            new(
                IconName::Package,
                1,
                t("Nuovo catalogo dei programmi", "A new programs catalog"),
                t(
                    "I consigliati passano da 30 a 49, con le categorie Video, Audio e AI: tra gli altri Claude, ChatGPT, Ollama, Zed, Docker Desktop e Apple Music. Un tag segna quelli open source. Sui portatili ASUS c'è anche G-Helper, che la Home suggerisce. Quelli tolti si trovano ancora con la ricerca.",
                    "The recommended programs go from 30 to 49, with the Video, Audio and AI categories: among them Claude, ChatGPT, Ollama, Zed, Docker Desktop and Apple Music. A tag marks the open source ones. ASUS laptops also get G-Helper, which the Home suggests. The ones removed can still be found with the search.",
                ),
            ),
            new(
                IconName::Gamepad2,
                2,
                t("Giochi di Epic", "Epic games"),
                t(
                    "I giochi installati con l'Epic Games Launcher compaiono in Programmi › Installati con icona, versione e spazio. Si aggiornano e si tolgono da Epic: un pulsante lo apre.",
                    "Games installed with the Epic Games Launcher show in Programs › Installed with icon, version and size. They are updated and removed in Epic: a button opens it.",
                ),
            ),
            new(
                IconName::SquareTerminal,
                3,
                t("Linux dentro Windows", "Linux inside Windows"),
                t(
                    "In Pro installi un vero Linux con i comandi di Microsoft e lo usi in una finestra, con la sua scrivania, i file e un browser. Nome utente e password li scegli nell'app, e decidi quanti processori e quanta RAM può usare. Lo togli solo dopo aver scritto il suo nome.",
                    "In Pro you install a real Linux with Microsoft's commands and use it in a window, with its desktop, its files and a browser. You choose user name and password in the app, and decide how many processors and how much RAM it may use. You remove it only after typing its name.",
                ),
            ),
            new(
                IconName::Timer,
                0,
                t("Test dei dischi", "Disk test"),
                t(
                    "Misuri lettura e scrittura di un disco con le stesse prove di CrystalDiskMark, così i numeri si confrontano. Scegli grandezza e ripetizioni; l'app dice prima quanto scrive e cancella il file di prova anche se la fermi. I risultati restano, per confrontarli.",
                    "You measure how fast a drive reads and writes with the same tests as CrystalDiskMark, so the numbers can be compared. You choose size and repetitions; the app says first how much it writes, and deletes the test file even if you stop it. The results stay, so you can compare them.",
                ),
            ),
            new(
                IconName::ListFilter,
                1,
                t("Filtri in Diagnostica", "Filters in Diagnostics"),
                t(
                    "In Affidabilità scegli quali tipi di errore vedere e cerchi per programma, numero o testo.",
                    "In Reliability you choose which kinds of errors to see and search by program, number or text.",
                ),
            ),
            Change {
                kind: Kind::Improved,
                icon: IconName::CheckCheck,
                color: 0,
                title: t("Miglioramenti", "Improvements"),
                text: t("", ""),
                points: &[
                    t(
                        "La pagina In arrivo mostra tutto quello che manca in un elenco solo, su due colonne.",
                        "The Coming next page shows everything still to come in one list on two columns.",
                    ),
                    t(
                        "La notifica di poco spazio libero arriva prima per gli SSD: sotto il 25% invece del 20%.",
                        "The low space notification comes earlier for SSDs: under 25% instead of 20%.",
                    ),
                    t(
                        "Tutte le pagine hanno lo stesso aspetto: titolo e pulsanti nello stesso punto, filtri con icona e numero di righe, elenchi che si aprono con un clic.",
                        "Every page looks the same: title and buttons in the same place, filters with an icon and the number of rows, lists that open with a click.",
                    ),
                    t(
                        "In Programmi › Avvio clicchi su un programma per sapere a cosa serve, da dove parte e quanta memoria usa.",
                        "In Programs › Startup you click a program to know what it is for, where it starts from and how much memory it uses.",
                    ),
                    t(
                        "Gli interruttori si accendono e si spengono anche trascinandoli: basta una spinta breve o veloce.",
                        "Switches turn on and off by dragging them too: a short or quick push is enough.",
                    ),
                    t(
                        "Nelle impostazioni e nel selettore dei colori, il rosso e il verde dell'app hanno il loro colore accanto al nome.",
                        "In the settings and in the color picker, the app's red and green have their color next to the name.",
                    ),
                    t(
                        "Dopo una disinstallazione leggi \"Cerco le tracce…\" appena Windows non elenca più il programma.",
                        "After an uninstall you read \"Looking for traces…\" as soon as Windows no longer lists the program.",
                    ),
                    t(
                        "Nella Home puoi mettere una stella al progetto su GitHub.",
                        "In Home you can star the project on GitHub.",
                    ),
                    t(
                        "Il primo backup è completo: punto di ripristino e copia dei driver in modalità Pro, impostazioni, profilo, tweak e valori di Windows. Per gli altri scegli cosa salvare dalle opzioni della pagina Backup.",
                        "The first backup is complete: restore point and copy of the drivers in Pro mode, settings, profile, tweaks and Windows values. For the others, choose what to save in the options of the Backup page.",
                    ),
                    t(
                        "Quando apri un gioco con un suo profilo del mouse, una notifica dice quale profilo è attivo. Si spegne dalla scheda Profili.",
                        "When you open a game with its own mouse profile, a notification says which profile is on. Turn it off in the Profiles tab.",
                    ),
                    t(
                        "In Monitor live, in Pro, l'app può leggere dal chip della RAM se c'è un profilo XMP o EXPO e a che velocità va.",
                        "In Live monitor, in Pro, the app can read from the RAM's chip whether there is an XMP or EXPO profile and how fast it is.",
                    ),
                    t(
                        "Se il mouse o la tastiera non sono ancora supportati, l'app lo dice e decidi tu se cambiare tasti e pulsanti con l'app, da Windows. Puoi segnalarli sul server Discord.",
                        "If your mouse or keyboard isn't supported yet, the app says so and you decide whether to change keys and buttons with the app, from Windows. You can report it on the Discord server.",
                    ),
                    t(
                        "Nei menu Mouse e Tastiera un pulsante apre l'elenco dei modelli supportati, con un filtro tra quelli verificati e quelli supportati solo in teoria.",
                        "In the Mouse and Keyboard menus a button opens the list of supported models, with a filter between the verified ones and those supported only in theory.",
                    ),
                    t(
                        "L'app conosce i mouse di circa sessanta marche e le tastiere di circa diciotto. Quasi tutti sono supportati solo in teoria: nessuno li ha ancora provati con l'app.",
                        "The app knows the mice of about sixty makers and the keyboards of about eighteen. Nearly all are supported only in theory: nobody has tried them with the app yet.",
                    ),
                    t(
                        "Con il tasto destro nascondi una sezione della Home; la rimetti dalle sue opzioni.",
                        "Right-click to hide a section of Home; its options bring it back.",
                    ),
                    t(
                        "Energia mostra tutte le sezioni del piano, e sotto ogni voce spiega cosa fa.",
                        "Power shows every section of the plan, and explains under each setting what it does.",
                    ),
                    t(
                        "La configurazione di benvenuto ha un interruttore per ogni permesso, con la spiegazione intera se clicchi la voce.",
                        "The first setup has a switch for each permission, with the whole explanation if you click it.",
                    ),
                    t(
                        "In Personalizzazione gli schermi sono disegnati nelle loro misure vere.",
                        "In Personalize the screens are drawn in their real sizes.",
                    ),
                    t(
                        "La pulizia non chiude più l'app: se restano file suoi, puoi riavviarla per togliere anche quelli.",
                        "The cleanup no longer closes the app: if files of its own are left, you can restart it to remove those too.",
                    ),
                    t(
                        "I test dei dischi salvati si possono eliminare.",
                        "Saved disk tests can be deleted.",
                    ),
                ],
            },
            Change {
                kind: Kind::Fixed,
                icon: IconName::CheckCheck,
                color: 0,
                title: t("Correzioni", "Fixes"),
                text: t("", ""),
                points: &[
                    t(
                        "Un gioco di Steam risulta disinstallato appena Steam lo toglie, senza aspettare che Steam si chiuda. Se annulli le app restano selezionate.",
                        "A Steam game counts as uninstalled as soon as Steam removes it, without waiting for Steam to close. If you cancel, the apps stay selected.",
                    ),
                    t(
                        "Monitor live in vista completa resta fluido anche con ogni thread e ogni temperatura.",
                        "Live monitor's complete view stays smooth even with every thread and every temperature.",
                    ),
                    t(
                        "In Pro la priorità Alta funziona anche sui processi avviati come amministratore, compresa l'app stessa.",
                        "In Pro, High priority also works on processes run as administrator, the app itself included.",
                    ),
                    t(
                        "Servizi su misura elenca anche le app all'avvio senza un servizio, come Wallpaper Engine.",
                        "Tailored services also lists the startup apps without a service, such as Wallpaper Engine.",
                    ),
                    t(
                        "Nella prova del mouse la rotella del disegno gira, e i segnali persi si contano meglio.",
                        "In the mouse test the drawing's wheel turns, and lost signals are counted better.",
                    ),
                    t(
                        "Nella Home, con un carattere largo, il titolo Notifiche non va più a capo a ogni lettera.",
                        "In Home, with a wide font, the Notifications title no longer breaks at every letter.",
                    ),
                    t(
                        "Aprendo l'app dall'icona vicino all'orologio non si vede più per un attimo una finestra vuota con il solo bordo.",
                        "Opening the app from the icon by the clock no longer shows an empty window with only its border for a moment.",
                    ),
                    t(
                        "Con il testo grande o la finestra bassa gli elenchi lunghi restano leggibili: la pagina scorre.",
                        "With large text or a short window the long lists stay readable: the page scrolls.",
                    ),
                    t(
                        "I tweak che chiedono i permessi di amministratore, come \"Freccia sui collegamenti\", mostrano subito lo stato giusto.",
                        "Tweaks that ask for administrator rights, such as \"Arrow on shortcuts\", show their right state at once.",
                    ),
                    t(
                        "La finestra per scegliere un file si apre sempre, per esempio per lo sfondo in Personalizzazione.",
                        "The window to pick a file always opens, for example for the background in Personalize.",
                    ),
                    t(
                        "Scorrendo un elenco dentro una pagina, come i piani in Energia, la pagina resta ferma finché l'elenco non finisce.",
                        "When you scroll a list inside a page, such as the plans in Power, the page stays still until the list reaches its end.",
                    ),
                ],
            },
        ],
    },
    Release {
        version: "0.4.1",
        changes: &[
            new(
                IconName::Cpu,
                1,
                t("Driver: più scelte", "Drivers: more choices"),
                t(
                    "Una scheda video disattivata si riattiva con un pulsante. Puoi reinstallare da zero la versione che hai già. Il file scaricato resta finché il driver non è installato, così se qualcosa va storto non lo riscarichi, e un pulsante apre la sua cartella.",
                    "A graphics card that is turned off comes back with a button. You can reinstall from scratch the version you already have. The downloaded file stays until the driver is installed, so if something goes wrong you don't download it again, and a button opens its folder.",
                ),
            ),
            new(
                IconName::Pipette,
                0,
                t("Il colore della selezione", "The selection's color"),
                t(
                    "In Personalizzazione il rettangolo di selezione ha lo stesso selettore del colore dell'app: tinta, intensità, luminosità e codice. Il colore cambia solo quando premi il pulsante.",
                    "In Personalization the selection rectangle has the same picker as the app's color: hue, saturation, lightness and code. The color changes only when you press the button.",
                ),
            ),
            new(
                IconName::FolderOpen,
                2,
                t(
                    "Installazione pulita con le tue scelte",
                    "Clean installation with your choices",
                ),
                t(
                    "Se installi da zero sopra l'app che hai, puoi scegliere un preset, un file esportato, un backup o una lista di tweak. Al primo avvio l'app lo apre e decidi cosa prendere.",
                    "If you install from scratch over the app you have, you can choose a preset, an exported file, a backup or a list of tweaks. At the first start the app opens it and you decide what to take.",
                ),
            ),
            Change {
                kind: Kind::Fixed,
                icon: IconName::CheckCheck,
                color: 0,
                title: t("Correzioni", "Fixes"),
                text: t("", ""),
                points: &[
                    t(
                        "Le temperature dei core spariscono da Monitor live appena le spegni.",
                        "The core temperatures leave Live monitor as soon as you turn them off.",
                    ),
                    t(
                        "Ryzen 3000 e 5000 da 6 o 12 core: l'app chiede al processore quali core sono attivi. Sugli Intel un core che non risponde non nasconde più gli altri.",
                        "6 or 12-core Ryzen 3000 and 5000: the app asks the processor which cores are on. On Intel a core that doesn't answer no longer hides the others.",
                    ),
                    t(
                        "In Colori dello schermo \"Rimetti com'era\" riporta i valori di prima dell'app; \"Valori iniziali\" resta per quelli di fabbrica.",
                        "In the screen colors \"Put back as it was\" brings back the values from before the app; \"Defaults\" stays for the factory ones.",
                    ),
                    t(
                        "In Spazio su disco F11 usa tutto lo schermo, anche mentre scrivi un percorso. Esci con F11, con Esc o aprendo un'altra pagina.",
                        "In Disk space F11 uses the whole screen, also while you write a path. Leave it with F11, with Esc or by opening another page.",
                    ),
                    t(
                        "Driver AMD: l'app ora riconosce la scheda nel pacchetto ufficiale. Prima si fermava con \"not in this package\". La versione scelta si installa anche se quella presente è più recente.",
                        "AMD drivers: the app now recognizes the card in the official package. Before, it stopped with \"not in this package\". The version you choose goes on even if the one in place is newer.",
                    ),
                ],
            },
        ],
    },
    Release {
        version: "0.4.0",
        changes: &[
            new(
                IconName::Palette,
                0,
                t("Il tuo colore", "Your color"),
                t(
                    "Rosso, verde o un colore scelto da te. Se non si vedrebbe bene sul tema l'app lo dice, non lo usa e propone il più simile che va bene. Con le righe compatte entrano più cose sullo schermo.",
                    "Red, green or a color of your choice. If it wouldn't show well on the theme the app says so, doesn't use it and suggests the closest one that does. With compact rows more things fit on the screen.",
                ),
            ),
            new(
                IconName::RefreshCw,
                2,
                t("L'app si aggiorna da sola", "The app updates itself"),
                t(
                    "Scarica la versione nuova e controlla che sia quella pubblicata. In alto compare \"Riavvia per aggiornare\": un clic e l'app si riapre aggiornata. Se la nuova non parte, torna quella di prima.",
                    "It downloads the new version and checks that it is the published one. \"Restart to update\" shows at the top: one click and the app opens again, updated. If the new one doesn't start, the previous one comes back.",
                ),
            ),
            new(
                IconName::Settings,
                1,
                t("Impostazioni rifatte", "Settings rebuilt"),
                t(
                    "Nove parti: tema, testo, menu e animazioni stanno insieme in Aspetto, e le opzioni di una pagina stanno in quella pagina. Clic sul nome di una voce per leggere cosa fa e come si torna indietro.",
                    "Nine parts: theme, text, menu and animations are together in Appearance, and the options of a page are on that page. Click the name of an entry to read what it does and how to go back.",
                ),
            ),
            new(
                IconName::Upload,
                2,
                t("Esporta e importa", "Export and import"),
                t(
                    "Scegli cosa mettere nel file: aspetto, preferenze, profilo, tweak attivi e altro. Quando importi, anche su un altro PC, spunti solo quello che ti serve.",
                    "Pick what goes in the file: looks, preferences, profile, tweaks that are on and more. When you import, on another PC too, tick only what you need.",
                ),
            ),
            new(
                IconName::DatabaseBackup,
                3,
                t("Backup del sistema", "System backup"),
                t(
                    "Punti di ripristino di Windows e copia di tutti i driver, in Pro. Se qualcosa non funziona più, una guida annulla le modifiche dell'app una alla volta finché trovi quale è stata.",
                    "Windows restore points and a copy of every driver, in Pro. If something stopped working, a guide undoes the app's changes one at a time until you find which one it was.",
                ),
            ),
            new(
                IconName::HardDrive,
                1,
                t("Spazio su disco", "Disk space"),
                t(
                    "Icone con le miniature, una mappa di cosa occupa di più e l'anteprima a lato. Scegli se vedere estensioni, file nascosti e di sistema. F11 per la vista piena.",
                    "Icons with thumbnails, a map of what takes the most space and a preview at the side. Choose whether to see extensions, hidden and system files. F11 for the full view.",
                ),
            ),
            new(
                IconName::Power,
                0,
                t("Avvio spiegato", "Startup explained"),
                t(
                    "Per ogni programma che parte con Windows: a cosa serve, se conviene spegnerlo, chi l'ha firmato e quanta memoria e processore sta usando.",
                    "For each program that starts with Windows: what it is for, whether to turn it off, who signed it and how much memory and processor it is using.",
                ),
            ),
            new(
                IconName::PanelTop,
                1,
                t(
                    "Personalizzazione con anteprima",
                    "Personalization with a preview",
                ),
                t(
                    "Sei schede, con la nuova Barra e Start. A lato un disegno di Windows: con il mouse su un interruttore vedi come diventerebbe, poi il clic cambia Windows. L'anteprima si ingrandisce o va in una finestra sua, e in Sfondo disponi gli schermi.",
                    "Six tabs, with the new Taskbar and Start. At the side a drawing of Windows: with the mouse on a switch you see how it would look, then a click changes Windows. The preview can be enlarged or put in its own window, and in Background you arrange the screens.",
                ),
            ),
            new(
                IconName::CalendarClock,
                2,
                t("Pulizia programmata", "Scheduled cleanup"),
                t(
                    "Ogni settimana o ogni mese, all'ora che vuoi, anche con l'app chiusa. Le cartelle che indichi non vengono mai toccate, da nessuna pulizia.",
                    "Every week or every month, at the time you like, even with the app closed. The folders you name are never touched, by any cleanup.",
                ),
            ),
            new(
                IconName::Cpu,
                3,
                t("Driver NVIDIA e AMD", "NVIDIA and AMD drivers"),
                t(
                    "In Pro l'app installa il driver della tua scheda con le sole parti che scegli: la telemetria resta fuori. L'installazione pulita ora vale anche per AMD.",
                    "In Pro the app installs your card's driver with only the parts you pick: telemetry stays out. The clean installation now works for AMD too.",
                ),
            ),
            new(
                IconName::Thermometer,
                0,
                t("Temperatura di ogni core", "Temperature of each core"),
                t(
                    "In Monitor live, in Pro. Serve PawnIO, un driver gratuito e aperto che l'app installa solo dopo il tuo sì. Se il processore non è ancora noto all'app, vedi quella complessiva.",
                    "In Live monitor, in Pro. It needs PawnIO, a free and open driver the app installs only after your yes. If the app doesn't know your processor yet, you see the overall one.",
                ),
            ),
            Change {
                kind: Kind::Improved,
                icon: IconName::CheckCheck,
                color: 0,
                title: t("Miglioramenti", "Improvements"),
                text: t("", ""),
                points: &[
                    t(
                        "L'installer è ridisegnato, sta in una schermata e crea il collegamento sul desktop. Dalla disinstallazione puoi usare il kit d'emergenza.",
                        "The installer is redrawn, fits in one screen and creates a desktop shortcut. When uninstalling you can use the emergency kit.",
                    ),
                    t(
                        "La configurazione iniziale chiede anche quanto l'app deve spiegare. Nelle nuove installazioni animazioni complete e scorrimento fluido sono accesi.",
                        "The first setup also asks how much the app should explain. On new installations full animations and smooth scrolling are on.",
                    ),
                    t(
                        "Servizi, Attività pianificate e livelli dei tweak mostrano quante voci ci sono in ognuno.",
                        "Services, Scheduled tasks and the levels of the tweaks show how many entries each one has.",
                    ),
                    t(
                        "In Pro puoi avere un punto di ripristino al giorno anche prima dei tweak che non chiedono l'amministratore.",
                        "In Pro you can have a restore point a day before the tweaks that don't need the administrator too.",
                    ),
                    t(
                        "Se chiudi la finestra durante un'installazione, una pulizia o una riparazione, l'app chiede conferma.",
                        "If you close the window during an installation, a cleanup or a repair, the app asks first.",
                    ),
                    t(
                        "In Monitor live il grafico della rete mostra anche il valore del download, con il colore della sua linea.",
                        "In Live monitor the network graph also shows the download's value, with the color of its line.",
                    ),
                    t(
                        "In Rete, accanto a ogni DNS, le icone con il loro nome dicono cosa blocca, se tutela la privacy e se va bene per i giochi.",
                        "In Network, next to each DNS, icons with their names say what it blocks, whether it cares for privacy and whether it is fine for games.",
                    ),
                    t(
                        "Scegli quali notifiche ricevere, con o senza suono, e per quanto tenere il registro delle attività.",
                        "Pick which notifications to get, with or without sound, and how long to keep the activity log.",
                    ),
                    t(
                        "La pagina Driver è nuova: versione installata e ultima uscita una accanto all'altra, e i dispositivi che Windows segnala con un problema.",
                        "The Drivers page is new: the installed version next to the latest one, and the devices Windows reports with a problem.",
                    ),
                    t(
                        "Dalla pagina Driver apri o scarichi l'app di NVIDIA, il suo vecchio pannello e AMD Software. Con una scheda NVIDIA scarichi anche NVIDIA Profile Inspector.",
                        "From the Drivers page you open or download NVIDIA's app, its old panel and AMD Software. With an NVIDIA card you also download NVIDIA Profile Inspector.",
                    ),
                    t(
                        "La pagina Schermo è nuova: trascini e giri gli schermi in un disegno, di ognuno regoli colori, luminosità, contrasto e gamma con un'immagine di prova, e accendi l'HDR se c'è. Con NVIDIA e AMD migliori anche i video a bassa risoluzione.",
                        "The Display page is new: you drag and turn the screens in a drawing, set the colors, brightness, contrast and gamma of each one with a test picture, and turn on HDR if there is any. With NVIDIA and AMD you also improve low resolution videos.",
                    ),
                    t(
                        "Nel catalogo di Programmi un segno verde dice cosa hai già, i riquadri restano allineati e tornano le icone che mancavano.",
                        "In the Programs catalog a green mark says what you already have, the tiles stay aligned and the missing icons are back.",
                    ),
                ],
            },
            Change {
                kind: Kind::Fixed,
                icon: IconName::CheckCheck,
                color: 0,
                title: t("Correzioni", "Fixes"),
                text: t("", ""),
                points: &[
                    t(
                        "La Pulizia non chiude più l'app all'improvviso mentre cerca quale programma tiene aperto un file.",
                        "Cleanup no longer closes the app suddenly while it looks for the program that keeps a file open.",
                    ),
                    t(
                        "La ricerca del driver trova anche le schede NVIDIA con \"Max-Q Design\" nel nome.",
                        "The driver search also finds NVIDIA cards with \"Max-Q Design\" in their name.",
                    ),
                    t(
                        "Nelle notifiche di Windows l'icona dell'app ora ha il rosso del logo.",
                        "In Windows notifications the app's icon now has the red of the logo.",
                    ),
                ],
            },
        ],
    },
    Release {
        version: "0.3.0",
        changes: &[
            new(
                IconName::Activity,
                0,
                t("Monitor live", "Live monitor"),
                t(
                    "Uso, frequenze, temperature e consumi di processore, scheda video, memoria, dischi e rete, con i grafici. Scegli per quanto misurare e leggi minimi, medi e massimi.",
                    "Use, frequencies, temperatures and power of processor, graphics card, memory, drives and network, with graphs. Choose how long to measure and read lowest, average and highest.",
                ),
            ),
            new(
                IconName::BatteryCharging,
                1,
                t("Energia", "Power"),
                t(
                    "I tuoi piani di Windows con ogni impostazione, anche quelle nascoste, e due piani consigliati: uno per il fisso e uno per il portatile, con il processore al 99% per scaldare meno.",
                    "Your Windows plans with every setting, hidden ones too, and two suggested plans: one for desktops and one for laptops, with the processor at 99% to run cooler.",
                ),
            ),
            new(
                IconName::Palette,
                2,
                t("Personalizzazione", "Personalization"),
                t(
                    "Sfondo per ogni schermo, colori del rettangolo di selezione, estensioni dei file, icone del desktop ed effetti visivi. Ogni modifica si annulla.",
                    "A background for each screen, the selection rectangle's colors, file extensions, desktop icons and visual effects. Every change can be undone.",
                ),
            ),
            new(
                IconName::Stethoscope,
                3,
                t("Diagnostica", "Diagnostics"),
                t(
                    "L'affidabilità del PC giorno per giorno e tutti i registri eventi di Windows, con filtri, viste salvate e una spiegazione semplice degli errori più comuni.",
                    "The PC's reliability day by day and all of Windows' event logs, with filters, saved views and a plain explanation of the most common errors.",
                ),
            ),
            new(
                IconName::CalendarClock,
                0,
                t("Attività pianificate", "Scheduled tasks"),
                t(
                    "Che cosa parte da solo sul PC, quando, e com'è andata l'ultima volta. In Pro accendi, spegni e avvii ogni attività, e torni a com'era.",
                    "What runs by itself on the PC, when, and how it went the last time. In Pro you turn each task on or off, start it, and go back to how it was.",
                ),
            ),
            new(
                IconName::Download,
                1,
                t("Download", "Downloads"),
                t(
                    "La coda dei programmi da installare: cambi l'ordine, metti in pausa, riprovi. In Pro scegli anche il limite di velocità.",
                    "The queue of programs to install: change the order, pause, try again. In Pro you also pick the speed limit.",
                ),
            ),
            new(
                IconName::Languages,
                0,
                t("Livello di spiegazione", "Explanation level"),
                t(
                    "In Impostazioni scegli tra semplice, normale e tecnico: cambia come l'app spiega ottimizzazioni, servizi, riparazioni, rete e driver.",
                    "In Settings pick simple, normal or technical: it changes how the app explains optimizations, services, repairs, the network and drivers.",
                ),
            ),
            new(
                IconName::HardDrive,
                1,
                t("Spazio su disco", "Disk space"),
                t(
                    "Misura un disco intero e mostra il peso di cartelle e file. Da lì apri, copi, sposti, rinomini ed elimini. Le cartelle di Windows e dei programmi si vedono ma non si toccano.",
                    "It measures a whole drive and shows how much folders and files weigh. From there you open, copy, move, rename and delete. The folders of Windows and of the programs are shown but can't be changed.",
                ),
            ),
            new(
                IconName::Gauge,
                2,
                t("Test della rete", "Network test"),
                t(
                    "Misura latenza, jitter, pacchetti persi, velocità e bufferbloat, trova il DNS più rapido e ti dice cosa migliorare. In Pro cambi il DNS da lì.",
                    "It measures delay, jitter, lost packets, speed and bufferbloat, finds the quickest DNS and tells you what to improve. In Pro you change the DNS from there.",
                ),
            ),
            new(
                IconName::Wrench,
                3,
                t("Riparazioni", "Repairs"),
                t(
                    "Quattordici riparazioni per Windows, la rete e i dispositivi, da SFC e DISM a Bluetooth e audio. Ognuna dice prima che cosa si perde.",
                    "Fourteen repairs for Windows, the network and devices, from SFC and DISM to Bluetooth and audio. Each one first says what you lose.",
                ),
            ),
            new(
                IconName::Cog,
                0,
                t("Servizi", "Services"),
                t(
                    "Tutti i servizi del PC con la descrizione di Windows, da ordinare e filtrare. In Pro li avvii, li fermi e cambi come partono.",
                    "Every service of the PC with Windows' own description, to sort and filter. In Pro you start them, stop them and change how they start.",
                ),
            ),
            new(
                IconName::Cpu,
                1,
                t("Driver", "Drivers"),
                t(
                    "La pagina Driver confronta i tuoi driver con quelli di Windows Update e con l'ultima versione di NVIDIA. In Pro li installi da lì.",
                    "The Drivers page compares your drivers with Windows Update's and with NVIDIA's latest version. In Pro you install them from there.",
                ),
            ),
            new(
                IconName::SlidersHorizontal,
                2,
                t("Tweak in categorie", "Tweaks in categories"),
                t(
                    "Ottimizzazione ora si chiama Tweak: sei categorie con il loro filtro e tredici voci nuove per scheda video, USB, energia, rete e aspetto.",
                    "Optimization is now called Tweaks: six categories with their own filter and thirteen new entries for the graphics card, USB, power, the network and looks.",
                ),
            ),
            Change {
                kind: Kind::Improved,
                icon: IconName::CheckCheck,
                color: 0,
                title: t("Miglioramenti", "Improvements"),
                text: t("", ""),
                points: &[
                    t(
                        "Programmi riconosce come installate molte app che prima non trovava.",
                        "Programs recognizes as installed many apps it didn't find before.",
                    ),
                    t(
                        "L'elenco Installati si ordina per nome, origine, stato e peso; i componenti di Windows si possono nascondere o vedere da soli.",
                        "The Installed list sorts by name, source, status and size; Windows components can be hidden or shown alone.",
                    ),
                    t(
                        "La scheda Avvio mostra le icone delle app.",
                        "The Startup tab shows the apps' icons.",
                    ),
                    t(
                        "L'icona vicino all'orologio apre l'app con un doppio clic. In Impostazioni puoi tornare a uno solo.",
                        "The icon by the clock opens the app with a double click. In Settings you can go back to a single one.",
                    ),
                    t(
                        "Disinstallando un programma ancora aperto, l'app te lo dice e lo chiudi da lì con un tasto.",
                        "When you uninstall a program that is still open, the app tells you and you close it from there with a button.",
                    ),
                    t(
                        "Le Impostazioni hanno un pulsante accanto al profilo; i Download si aprono dal menu del profilo.",
                        "Settings has a button next to the profile; Downloads open from the profile menu.",
                    ),
                    t(
                        "Ogni versione ha il collegamento alla sua pagina su GitHub.",
                        "Each version has a link to its page on GitHub.",
                    ),
                    t(
                        "L'app cerca i suoi aggiornamenti una volta al giorno, a ogni avvio o con il pulsante in Impostazioni › Info. Le note di ogni versione si leggono in Impostazioni.",
                        "The app checks for its updates once a day, at every launch or with the button in Settings › About. The notes of each version can be read in Settings.",
                    ),
                ],
            },
            Change {
                kind: Kind::Fixed,
                icon: IconName::CheckCheck,
                color: 0,
                title: t("Correzioni", "Fixes"),
                text: t("", ""),
                points: &[
                    t(
                        "Programmi mostra il peso dei giochi di Steam e di molti altri programmi che prima non lo avevano.",
                        "Programs shows the size of Steam games and of many other programs that had none.",
                    ),
                    t(
                        "L'immagine del profilo trascinata viene sempre presa, in tutta la finestra e anche al primo avvio.",
                        "A dropped profile picture is always taken, anywhere in the window and on the first start too.",
                    ),
                    t(
                        "Il menu dell'icona vicino all'orologio compare già pronto, senza riquadri per un attimo.",
                        "The menu of the icon by the clock appears ready, with no box showing for a moment.",
                    ),
                    t(
                        "\"Se Windows non si avvia\", in Impostazioni › Info, spiega come usare il kit d'emergenza.",
                        "\"If Windows won't start\", in Settings › About, explains how to use the emergency kit.",
                    ),
                    t(
                        "Un programma disinstallato sparisce subito dall'elenco.",
                        "An uninstalled program leaves the list at once.",
                    ),
                    t(
                        "Il test della rete non misura due volte il DNS che stai già usando.",
                        "The network test no longer measures the DNS you already use twice.",
                    ),
                    t(
                        "Le note di una versione nuova si leggono nella lingua dell'app, senza codici.",
                        "The notes of a new version read in the app's language, without codes.",
                    ),
                    t(
                        "Al primo avvio l'app non cerca aggiornamenti prima che tu abbia scelto come riceverli.",
                        "On the first start the app doesn't check for updates before you have chosen how to get them.",
                    ),
                    t(
                        "Tolto il pulsante TikTok, che non portava da nessuna parte.",
                        "The TikTok button, which led nowhere, is gone.",
                    ),
                ],
            },
        ],
    },
    Release {
        version: "0.2.0",
        changes: &[
            new(
                IconName::ShieldCheck,
                0,
                t(
                    "Ottimizzazioni con amministratore",
                    "Optimizations with administrator rights",
                ),
                t(
                    "Dieci nuove, solo in Pro. Le fa un processo a parte, mai la finestra, e prima di ognuna l'app salva i valori originali nel kit d'emergenza. Con la prima della giornata crea anche un punto di ripristino.",
                    "Ten new ones, Pro only. A separate process makes them, never the window, and before each one the app saves the original values in the emergency kit. With the first one of the day it also creates a restore point.",
                ),
            ),
            new(
                IconName::BrushCleaning,
                3,
                t("Pulizia con dodici voci", "Cleanup with twelve items"),
                t(
                    "Cestino, file recenti, rapporti errori e cache degli shader per tutti; in Pro anche i file di Windows Update, i temporanei di Windows, la cache DNS e i dispositivi fantasma.",
                    "Recycle Bin, recent files, error reports and the shader cache for everyone; in Pro also Windows Update files, Windows temporary files, the DNS cache and phantom devices.",
                ),
            ),
            new(
                IconName::Bell,
                1,
                t(
                    "Icona nell'area di notifica",
                    "Icon in the notification area",
                ),
                t(
                    "Il clic destro apre il menu. La X ora chiude solo la finestra e riaprirla è quasi immediato; per chiudere del tutto scegli Esci dal menu.",
                    "Right-click opens the menu. The X now closes only the window and opening it again is almost instant; to close the app completely choose Exit from the menu.",
                ),
            ),
            new(
                IconName::Monitor,
                2,
                t("Pagina Hardware", "Hardware page"),
                t(
                    "Frequenza e risoluzione di ogni schermo. Un cambio resta solo se lo confermi entro 15 secondi.",
                    "Refresh rate and resolution of each screen. A change stays only if you confirm it within 15 seconds.",
                ),
            ),
            new(
                IconName::SlidersHorizontal,
                0,
                t("Ottimizzazione rifatta", "Optimization redone"),
                t(
                    "Filtri, sezioni per argomento, viste Schede e Compatta, e un pulsante che applica tutto fino al livello di rischio che scegli.",
                    "Filters, sections by topic, Cards and Compact views, and a button that applies everything up to the risk level you pick.",
                ),
            ),
            Change {
                kind: Kind::Improved,
                icon: IconName::Check,
                color: 0,
                title: t("Migliorie", "Improvements"),
                text: t("", ""),
                points: &[
                    t(
                        "Pro può partire senza la richiesta di Windows, se lo attivi in Impostazioni › Permessi.",
                        "Pro can start without the Windows prompt, if you turn it on in Settings › Permissions.",
                    ),
                    t(
                        "La disinstallazione può cancellare anche il file scaricato e il kit d'emergenza.",
                        "Uninstall can also delete the downloaded file and the emergency kit.",
                    ),
                    t(
                        "Un'immagine trascinata sulla finestra apre l'editor del profilo.",
                        "A picture dragged onto the window opens the profile editor.",
                    ),
                    t(
                        "La voce di AFLA TWEAKS compare in Programmi › Avvio, e le Licenze hanno i testi completi.",
                        "AFLA TWEAKS's own entry shows up in Programs › Startup, and Licenses has the full texts.",
                    ),
                ],
            },
        ],
    },
    Release {
        version: "0.1.0",
        changes: &[
            new(
                IconName::BrushCleaning,
                3,
                t("Pulizia", "Cleanup"),
                t(
                    "Tutti i file temporanei e la cache delle miniature. Prima vedi quanto spazio liberi, poi scegli tu: l'app si chiude, pulisce e si riapre, e ogni file rimasto ha la sua ragione, con il programma che lo usa.",
                    "All temporary files and the thumbnail cache. First you see how much space you free, then you choose: the app closes, cleans and opens again, and every file left has its reason, with the program using it.",
                ),
            ),
            new(
                IconName::Rocket,
                1,
                t("Programmi › Avvio", "Programs › Startup"),
                t(
                    "I programmi che partono con Windows, con un interruttore come in Gestione attività. Niente viene cancellato, e i backup tengono anche l'Avvio.",
                    "The programs that start with Windows, with a switch as in Task Manager. Nothing is deleted, and backups keep Startup too.",
                ),
            ),
            new(
                IconName::Zap,
                2,
                t("Dieci ottimizzazioni nuove", "Ten new optimizations"),
                t(
                    "Annunci, evidenziazioni della ricerca, estensioni e file nascosti, trasparenza e altre: tutte senza amministratore, e ognuna provata applicando, controllando e annullando.",
                    "Ads, search highlights, file extensions and hidden files, transparency and more: all without administrator, and each one tested by applying, checking and undoing it.",
                ),
            ),
            new(
                IconName::Package,
                0,
                t("Installazione e disinstallazione", "Install and uninstall"),
                t(
                    "Lo stesso file installa l'app senza amministratore, la aggiorna tenendo i dati e la toglie. Prima di togliere i dati puoi ripristinare un backup, con l'Originale già scelto.",
                    "The same file installs the app without administrator, updates it keeping your data and removes it. Before the data goes you can restore a backup, with the Original already picked.",
                ),
            ),
            new(
                IconName::Globe,
                1,
                t(
                    "Internet solo col tuo permesso",
                    "Internet only with your permission",
                ),
                t(
                    "Programmi e icone chiedono prima di usare Internet. Senza permesso non parte nessuna chiamata, e lo cambi in Impostazioni › Permessi.",
                    "Programs and icons ask before using the Internet. Without permission no call goes out, and you change it in Settings › Permissions.",
                ),
            ),
            Change {
                kind: Kind::Improved,
                icon: IconName::Check,
                color: 0,
                title: t("Migliorie", "Improvements"),
                text: t("", ""),
                points: &[
                    t(
                        "I dati si salvano in un passo solo: uno spegnimento a metà non lascia file rovinati.",
                        "Data is saved in a single step: a power cut halfway never leaves a broken file.",
                    ),
                    t(
                        "Un solo bagliore, regolabile da 0 a 200%, e caratteri su una scala sola.",
                        "One glow, adjustable from 0 to 200%, and text sizes on a single scale.",
                    ),
                    t(
                        "Un ripristino non ridà mai un permesso Internet che hai tolto.",
                        "A restore never gives back an Internet permission you took away.",
                    ),
                ],
            },
        ],
    },
    Release {
        version: "0.0.1",
        changes: &[new(
            IconName::Sparkles,
            0,
            t("Il primo prototipo", "The first prototype"),
            t(
                "Home, Processi, Ottimizzazioni, Programmi con WinGet, backup, Log e Impostazioni, nelle modalità Base e Pro.",
                "Home, Processes, Optimizations, Programs with WinGet, backups, Logs and Settings, in Base and Pro mode.",
            ),
        )],
    },
];

/// Every change in order, with its version: the window steps through these.
pub fn changes() -> Vec<(&'static str, &'static Change)> {
    HISTORY
        .iter()
        .flat_map(|release| {
            release
                .changes
                .iter()
                .map(move |change| (release.version, change))
        })
        .collect()
}

/// Width of the list of changes, and the least the chosen one needs beside
/// it (pixels at 100% text). Narrower, the two stack.
const LIST_WIDTH: f32 = 250.;
const DETAIL_MIN: f32 = 380.;

impl AflaApp {
    /// Opens "What's new" on the newest change.
    pub(crate) fn open_whats_new(&mut self) {
        self.show_changelog = true;
        self.whats_new_index = 0;
    }

    /// Moves to the change before (`-1`) or after (`1`), if there is one.
    pub(crate) fn step_whats_new(&mut self, by: isize) {
        let last = changes().len().saturating_sub(1);
        self.whats_new_index = self.whats_new_index.saturating_add_signed(by).min(last);
    }
}

/// The window, over the page. A click outside, Esc or the X closes it.
pub fn overlay(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let all = changes();
    let index = app.whats_new_index.min(all.len().saturating_sub(1));
    let (version, chosen) = all[index];
    // Side by side when both fit at this text size; otherwise one above the other.
    let factor = s.text_factor();
    let width = f32::from(window.viewport_size().width);
    let side_by_side = width * 0.92 >= (LIST_WIDTH + DETAIL_MIN + 120.) * factor;

    let header = h_flex()
        .flex_shrink_0()
        .gap_3()
        .items_center()
        .child(icon_badge(IconName::Sparkles, p.accent, 36., &p))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr.whats_new_title),
        )
        .child(icon_button(
            "whats-new-close",
            IconName::Close,
            tr.close,
            32.,
            p.surface,
            Some(Box::new(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show_changelog = false;
                cx.notify();
            }))),
            ui,
            cx,
        ));

    let list = change_list(index, ui, s, cx);
    let detail = detail(version, chosen, !side_by_side, tr, s, &p);
    let body = if side_by_side {
        // Each side scrolls on its own; the rows fill a frame of fixed size
        // (see `scroll_list`).
        h_flex()
            .flex_1()
            .min_h_0()
            .items_stretch()
            .gap_5()
            .child(
                scroll_list(
                    "whats-new-list",
                    div().size_full().pr_3().child(list),
                    0.,
                    cx,
                )
                .w(size_px(LIST_WIDTH))
                .flex_shrink_0()
                .border_r_1()
                .border_color(p.border),
            )
            .child(
                scroll_list(
                    "whats-new-detail",
                    div().size_full().pr_3().child(detail),
                    0.,
                    cx,
                )
                .flex_1()
                .min_w_0(),
            )
    } else {
        // Narrow or big text: the chosen change first, the list under it.
        v_flex().flex_1().min_h_0().child(
            scroll_list(
                "whats-new-stacked",
                v_flex()
                    .size_full()
                    .pr_3()
                    .gap_5()
                    .child(detail)
                    .child(div().h(px(1.)).bg(p.border))
                    .child(list),
                0.,
                cx,
            )
            .flex_1()
            .min_h_0(),
        )
    };

    let total = all.len();
    let last = index + 1 == total;
    let footer = h_flex()
        .flex_shrink_0()
        .flex_wrap()
        .gap_3()
        .items_center()
        .pt_3()
        .border_t_1()
        .border_color(p.border)
        .child(
            div()
                .flex_1()
                .font_family(MONO)
                .text_sm()
                .text_color(p.muted)
                .child(
                    tr.whats_new_count
                        .replace("{n}", &(index + 1).to_string())
                        .replace("{total}", &total.to_string()),
                ),
        )
        .children(github_button("whats-new", version, ui, cx))
        .when(index > 0, |row| {
            row.child(button(
                "whats-new-back",
                tr.whats_new_back,
                Some(IconName::ChevronLeft),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.step_whats_new(-1);
                    cx.notify();
                }),
                ui,
                cx,
            ))
        })
        .child(button(
            "whats-new-next",
            if last { tr.close } else { tr.whats_new_next },
            Some(if last {
                IconName::Check
            } else {
                IconName::ChevronRight
            }),
            ButtonKind::Primary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                if last {
                    this.show_changelog = false;
                } else {
                    this.step_whats_new(1);
                }
                cx.notify();
            }),
            ui,
            cx,
        ));

    let panel = crate::widgets::card(&p)
        .id("whats-new-panel")
        .w(size_px(920.))
        .max_w(relative(0.92))
        .h(size_px(620.))
        .max_h(relative(0.86))
        .occlude()
        .child(header)
        .child(body)
        .child(footer);
    modal(
        "whats-new-backdrop",
        panel,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.show_changelog = false;
            cx.notify();
        }),
    )
}

/// Opens the page of `version` on GitHub, in the browser. `place` keeps the
/// buttons of two places apart.
pub fn github_button(
    place: &str,
    version: &str,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let page = crate::links::release_page(version)?;
    Some(small_button(
        format!("{place}-github-{version}"),
        crate::i18n::VERSION_ON_GITHUB[crate::i18n::at(cx)].replace("{version}", version),
        Some(IconName::ExternalLink),
        ButtonKind::Ghost,
        cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(&page)),
        ui,
        cx,
    ))
}

/// The versions, each with its changes; the chosen change is lit.
fn change_list(index: usize, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let mut list = v_flex().gap_1();
    let mut at = 0;
    for release in HISTORY {
        list = list.child(
            div().pt_2().pb_1().child(
                div()
                    .px_2()
                    .py_0p5()
                    .rounded(px(R_CONTROL))
                    .border_1()
                    .border_color(p.accent)
                    .text_color(p.accent_text)
                    .font_family(MONO)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .child(release.version),
            ),
        );
        for change in release.changes {
            let this_index = at;
            at += 1;
            let key = format!("whats-new-item-{this_index}");
            let lit = this_index == index;
            let row = h_flex()
                .id(ElementId::Name(key.clone().into()))
                .gap_3()
                .items_center()
                .px_2()
                .py_1p5()
                .rounded(px(R_CONTROL))
                .border_1()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.whats_new_index = this_index;
                    cx.notify();
                }))
                .child(mark(change, &p))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .when(lit, |name| name.font_weight(FontWeight::SEMIBOLD))
                        .text_color(if lit { p.text } else { p.muted })
                        .child(change.title.get(s.language)),
                );
            let rest = if lit {
                Rest::selected(&p)
            } else {
                Rest::on(p.surface)
            };
            list = list.child(glow(row, key, GlowKind::Control, rest, ui, cx));
        }
    }
    list
}

/// The sign before a change in the list: a ring in its color for something
/// new, a check for improvements, a wrench for fixes.
fn mark(change: &Change, p: &Palette) -> AnyElement {
    match change.kind {
        Kind::New => div()
            .flex_shrink_0()
            .size(size_px(14.))
            .rounded_full()
            .border_2()
            .border_color(p.risk[change.color % 4])
            .into_any_element(),
        Kind::Improved | Kind::Fixed => Icon::new(change.icon)
            .size(size_px(14.))
            .text_color(p.green_text)
            .into_any_element(),
    }
}

/// One change in Settings › Release notes: its icon, title and whole text.
pub fn line(change: &Change, language: Language, p: &Palette) -> Div {
    let color = match change.kind {
        Kind::New => p.risk[change.color % 4],
        Kind::Improved | Kind::Fixed => p.green,
    };
    let text = change.text.get(language);
    let points = change.points.iter().map(|point| {
        h_flex()
            .items_start()
            .gap_2()
            .child("•")
            .child(div().flex_1().min_w_0().child(point.get(language)))
    });
    h_flex()
        .items_start()
        .gap_3()
        .child(
            Icon::new(change.icon)
                .size(size_px(18.))
                .flex_shrink_0()
                .text_color(color),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .text_sm()
                .text_color(p.muted)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(change.title.get(language)),
                )
                .when(!text.is_empty(), |column| column.child(text))
                .children(points),
        )
}

/// The chosen change: its picture, "New in 0.4.0", its title and text.
/// `short`: one column (narrow window or big text), so the picture is lower.
fn detail(
    version: &str,
    change: &Change,
    short: bool,
    tr: &'static Tr,
    s: Settings,
    p: &Palette,
) -> Div {
    let color = match change.kind {
        Kind::New => p.risk[change.color % 4],
        Kind::Improved | Kind::Fixed => p.green,
    };
    // A picture made of the change's icon and color, until real screenshots exist.
    let picture = div()
        .w_full()
        .h(size_px(if short { 110. } else { 220. }))
        .rounded(px(R_TILE))
        .border_1()
        .border_color(p.border)
        .bg(linear_gradient(
            135.,
            linear_color_stop(color.opacity(0.32), 0.),
            linear_color_stop(p.background, 1.),
        ))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(size_px(96.))
                .rounded_full()
                .border_1()
                .border_color(color.opacity(0.6))
                .bg(p.surface.opacity(0.85))
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(change.icon).size(size_px(44.)).text_color(color)),
        );
    let eyebrow = match change.kind {
        Kind::New => tr.whats_new_in,
        Kind::Improved => tr.whats_new_better_in,
        Kind::Fixed => tr.whats_new_fixed_in,
    }
    .replace("{version}", version);
    let mut detail = v_flex()
        .gap_3()
        .child(picture)
        .child(
            div()
                .pt_2()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(p.accent_text)
                .child(eyebrow.to_uppercase()),
        )
        .child(
            div()
                .text_size(crate::widgets::text_px(28.))
                .font_weight(FontWeight::BOLD)
                .child(change.title.get(s.language)),
        );
    let text = change.text.get(s.language);
    if !text.is_empty() {
        detail = detail.child(div().text_color(p.muted).child(text));
    }
    for point in change.points {
        detail = detail.child(
            h_flex()
                .gap_3()
                .items_start()
                .child(
                    Icon::new(change.icon)
                        .size(size_px(16.))
                        .flex_shrink_0()
                        .text_color(p.green_text)
                        .mt_0p5(),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(p.muted)
                        .child(point.get(s.language)),
                ),
        );
    }
    detail
}

#[cfg(test)]
mod tests {
    use super::{HISTORY, Kind, changes};

    #[test]
    fn every_change_is_complete_in_both_languages() {
        assert!(!changes().is_empty());
        for release in HISTORY {
            assert!(!release.changes.is_empty(), "{}", release.version);
            for change in release.changes {
                assert!(!change.title.it.is_empty() && !change.title.en.is_empty());
                match change.kind {
                    Kind::New => assert!(!change.text.it.is_empty() && !change.text.en.is_empty()),
                    Kind::Improved | Kind::Fixed => {
                        assert!(!change.points.is_empty());
                        for point in change.points {
                            assert!(!point.it.is_empty() && !point.en.is_empty());
                        }
                    }
                }
            }
        }
    }
}
