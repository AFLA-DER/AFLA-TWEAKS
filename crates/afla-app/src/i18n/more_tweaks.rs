//! The tweaks added in 0.5, each with all its words in one place: icon, name,
//! what it does, the same in easy words, and what the search finds it by.

use afla_core::tweaks::TweakId;
use gpui_kit::assets::IconName;

use super::Both;

pub struct Words {
    pub icon: IconName,
    pub name: Both,
    pub text: Both,
    pub simple: Both,
    pub search: &'static str,
}

/// `None` for the tweaks from before: their words are in `optimize_page`,
/// `i18n::tweaks` and `search`.
pub fn words(id: TweakId) -> Option<&'static Words> {
    Some(match id {
        TweakId::FullscreenOptimizations => &Words {
            icon: IconName::Maximize,
            name: ["Schermo intero esclusivo", "Exclusive full screen"],
            text: [
                "Windows lascia lo schermo ai giochi vecchi che lo chiedono, senza le sue ottimizzazioni a schermo intero. L'effetto cambia da gioco a gioco e nei giochi recenti spesso non si nota: se il passaggio con Alt+Tab peggiora, spegnilo.",
                "Windows hands the screen to older games that ask for it, without its full-screen optimizations. The effect changes from game to game and recent games often show none: if Alt+Tab gets worse, turn it off.",
            ],
            simple: [
                "I giochi vecchi prendono tutto lo schermo per sé. Se qualcosa va peggio, spegnilo.",
                "Older games take the whole screen for themselves. If anything gets worse, turn it off.",
            ],
            search: "schermo intero fullscreen optimizations ottimizzazioni fso esclusivo exclusive giochi games alt tab",
        },
        TweakId::GamePriority => &Words {
            icon: IconName::Gamepad2,
            name: ["Giochi con precedenza alta", "High class for games"],
            text: [
                "I giochi che usano l'orario multimediale di Windows (MMCSS) ricevono la classe alta su processore e disco. Vale solo per i giochi che lo usano. Serve un riavvio.",
                "Games that use Windows' multimedia scheduler (MMCSS) get the high class on processor and disk. It only works for the games that use it. Needs a restart.",
            ],
            simple: [
                "Alcuni giochi passano davanti agli altri programmi.",
                "Some games go ahead of the other programs.",
            ],
            search: "mmcss priorita priority giochi games scheduling category sfio multimedia",
        },
        TweakId::SystemResponsiveness => &Words {
            icon: IconName::Cpu,
            name: [
                "Meno processore ai lavori in secondo piano",
                "Less processor for background work",
            ],
            text: [
                "Mentre un gioco o un audio usa l'orario multimediale, Windows riserva agli altri programmi il 10% del processore invece del 20%. È il minimo che Windows accetta. Serve un riavvio.",
                "While a game or audio uses the multimedia scheduler, Windows keeps 10% of the processor for the other programs instead of 20%. It is the least Windows accepts. Needs a restart.",
            ],
            simple: [
                "Quando giochi, gli altri programmi ricevono un po' meno.",
                "When you play, the other programs get a little less.",
            ],
            search: "systemresponsiveness mmcss processore cpu secondo piano background giochi games audio",
        },
        TweakId::GpuTimeout => &Words {
            icon: IconName::Hourglass,
            name: [
                "Più tempo alla scheda video",
                "More time for the graphics card",
            ],
            text: [
                "Windows aspetta 10 secondi, non 2, prima di riavviare il driver video che non risponde. Serve a chi fa rendering, calcolo o IA e vede l'errore \"il driver ha smesso di rispondere\". Se la scheda si blocca davvero, lo schermo resta fermo più a lungo. Serve un riavvio.",
                "Windows waits 10 seconds, not 2, before restarting a graphics driver that doesn't answer. For rendering, computing or AI that end with \"the driver stopped responding\". If the card really hangs, the screen stays frozen longer. Needs a restart.",
            ],
            simple: [
                "Serve solo se un programma pesante si chiude con un errore del driver video.",
                "Useful only if a heavy program closes with a graphics driver error.",
            ],
            search: "tdr tddelay tdrdelay timeout driver video gpu rendering blender ia ai stable diffusion smesso di rispondere stopped responding",
        },
        TweakId::MemoryIntegrity => &Words {
            icon: IconName::ShieldOff,
            name: ["Integrità della memoria spenta", "Memory integrity off"],
            text: [
                "Spegne l'isolamento del core che controlla i driver. Può dare più FPS nei giochi che caricano molto il processore, ma toglie una protezione vera contro i driver dannosi. Alcuni anti-cheat, come Vanguard e FACEIT, possono chiederla accesa. Serve un riavvio.",
                "Turns off the core isolation that checks drivers. It can give more FPS in games that load the processor, but it removes a real protection against malicious drivers. Some anti-cheats, such as Vanguard and FACEIT, may require it on. Needs a restart.",
            ],
            simple: [
                "I giochi possono andare più veloci, ma il PC è meno protetto.",
                "Games may run faster, but the PC is less protected.",
            ],
            search: "hvci integrita memoria memory integrity isolamento core isolation sicurezza security fps giochi games vanguard faceit",
        },
        TweakId::VirtualizationSecurity => &Words {
            icon: IconName::ShieldAlert,
            name: [
                "Sicurezza basata sulla virtualizzazione spenta",
                "Virtualization-based security off",
            ],
            text: [
                "Spegne la zona protetta (VBS) in cui Windows tiene password e controlli sui driver. Può dare più FPS su alcuni processori, ma il PC resta meno difeso e alcuni anti-cheat possono rifiutarsi di partire. Se l'azienda la impone, resta accesa. Serve un riavvio.",
                "Turns off the protected area (VBS) where Windows keeps passwords and driver checks. It can give more FPS on some processors, but the PC is less defended and some anti-cheats may refuse to start. If your company enforces it, it stays on. Needs a restart.",
            ],
            simple: [
                "I giochi possono andare più veloci, ma le password sono meno protette.",
                "Games may run faster, but passwords are less protected.",
            ],
            search: "vbs virtualizzazione virtualization sicurezza security credential guard device guard fps giochi games vanguard",
        },
        TweakId::CpuMitigations => &Words {
            icon: IconName::Bug,
            name: [
                "Protezioni Spectre e Meltdown spente",
                "Spectre and Meltdown protections off",
            ],
            text: [
                "Toglie le difese di Windows contro due difetti dei processori. Sui processori vecchi può rendere più veloci disco e giochi; su quelli recenti cambia poco o nulla. Un programma o un sito dannoso può così leggere dati che non dovrebbe. Serve un riavvio.",
                "Removes Windows' defenses against two flaws in processors. On older processors disk and games may get faster; on recent ones little or nothing changes. A malicious program or site could then read data it shouldn't. Needs a restart.",
            ],
            simple: [
                "Aiuta solo i processori vecchi e lascia una porta aperta a chi vuole rubare dati.",
                "It only helps old processors and leaves a door open to data thieves.",
            ],
            search: "spectre meltdown mitigazioni mitigations processore cpu sicurezza security featuresettingsoverride fps",
        },
        TweakId::AutoPlay => &Words {
            icon: IconName::Disc3,
            name: [
                "Niente che si apre da solo dalle chiavette",
                "Nothing opens by itself from USB sticks",
            ],
            text: [
                "Quando colleghi una chiavetta, un disco o una scheda, Windows non apre finestre e non propone azioni (AutoPlay).",
                "When you plug in a stick, a drive or a card, Windows opens no window and suggests nothing (AutoPlay).",
            ],
            simple: [
                "Colleghi una chiavetta e non succede niente da solo. Più tranquillo e più sicuro.",
                "You plug in a stick and nothing happens by itself. Quieter and safer.",
            ],
            search: "autoplay autorun chiavetta usb stick disco drive scheda sd card",
        },
        TweakId::BluetoothVolume => &Words {
            icon: IconName::Bluetooth,
            name: [
                "Volume delle cuffie Bluetooth separato",
                "Separate volume for Bluetooth headphones",
            ],
            text: [
                "Windows e le cuffie Bluetooth tengono ognuno il proprio volume. Prova se il volume è troppo alto già al minimo o cambia a scatti; con altre cuffie i loro tasti possono non muovere più il volume di Windows. Serve un riavvio.",
                "Windows and Bluetooth headphones each keep their own volume. Try it if the volume is too loud at its lowest or jumps; with other headphones their buttons may no longer move Windows' volume. Needs a restart.",
            ],
            simple: [
                "Serve solo se le cuffie Bluetooth sono troppo forti o cambiano volume a scatti.",
                "Useful only if Bluetooth headphones are too loud or their volume jumps.",
            ],
            search: "bluetooth volume assoluto absolute cuffie headphones auricolari earbuds audio avrcp",
        },
        TweakId::PrintScreenKey => &Words {
            icon: IconName::Keyboard,
            name: [
                "Tasto Stamp senza Strumento di cattura",
                "Print Screen without Snipping Tool",
            ],
            text: [
                "Il tasto Stamp copia tutto lo schermo negli appunti e non apre lo Strumento di cattura. Win+Maiusc+S continua ad aprirlo.",
                "The Print Screen key copies the whole screen to the clipboard and doesn't open Snipping Tool. Win+Shift+S still opens it.",
            ],
            simple: [
                "Premi Stamp e lo schermo è già copiato, senza finestre.",
                "Press Print Screen and the screen is already copied, with no window.",
            ],
            search: "stamp print screen prtsc schermata screenshot strumento cattura snipping tool tastiera keyboard",
        },
        TweakId::LanguageHotkeys => &Words {
            icon: IconName::Languages,
            name: [
                "Lingua della tastiera fissa con Alt+Maiusc",
                "Alt+Shift keeps the keyboard language",
            ],
            text: [
                "Alt+Maiusc e Ctrl+Maiusc non cambiano più lingua o layout della tastiera: utile nei giochi dove li premi insieme. Win+Spazio continua a cambiarla.",
                "Alt+Shift and Ctrl+Shift no longer change the keyboard's language or layout: useful in games where you press them together. Win+Space still changes it.",
            ],
            simple: [
                "Mentre giochi la tastiera non cambia più lingua per sbaglio.",
                "While you play, the keyboard no longer changes language by mistake.",
            ],
            search: "lingua language tastiera keyboard layout alt shift ctrl maiusc scorciatoia hotkey giochi games",
        },
        TweakId::StandbyNetwork => &Words {
            icon: IconName::WifiOff,
            name: ["Rete spenta in sospensione", "No network while asleep"],
            text: [
                "Nei portatili con sospensione moderna la rete si spegne quando il PC dorme: la batteria dura di più nello zaino. Posta e messaggi arrivano al risveglio. Serve un riavvio.",
                "On laptops with modern standby the network turns off while the PC sleeps: the battery lasts longer in the bag. Mail and messages arrive when it wakes. Needs a restart.",
            ],
            simple: [
                "Il portatile chiuso consuma meno. I messaggi arrivano quando lo riapri.",
                "The closed laptop uses less. Messages arrive when you open it.",
            ],
            search: "modern standby s0 sospensione sleep rete network batteria battery portatile laptop",
        },
        TweakId::MaintenanceWake => &Words {
            icon: IconName::AlarmClockOff,
            name: [
                "Il PC non si sveglia per la manutenzione",
                "The PC doesn't wake for maintenance",
            ],
            text: [
                "La manutenzione automatica di Windows aspetta che il PC sia acceso e non lo sveglia più di notte. Viene fatta lo stesso, quando non lo usi.",
                "Windows' automatic maintenance waits until the PC is on and no longer wakes it at night. It is still done, when you aren't using it.",
            ],
            simple: [
                "Di notte il PC resta spento.",
                "At night the PC stays asleep.",
            ],
            search: "manutenzione maintenance sveglia wake notte night sospensione sleep accende da solo",
        },
        TweakId::TimerRequests => &Words {
            icon: IconName::AlarmClock,
            name: [
                "Orologio preciso per tutto il PC",
                "Precise timer for the whole PC",
            ],
            text: [
                "Se un programma chiede a Windows un orologio più preciso, vale per tutti come nelle versioni di qualche anno fa. Aiuta solo alcuni giochi e programmi vecchi; consuma un po' di più. Microsoft non lo documenta. Serve un riavvio.",
                "If a program asks Windows for a more precise timer, it holds for all of them, as in versions of a few years ago. It only helps some old games and programs, and uses a little more power. Microsoft doesn't document it. Needs a restart.",
            ],
            simple: [
                "Aiuta solo alcuni giochi vecchi. Sul portatile consuma di più.",
                "It only helps some old games. On a laptop it uses more.",
            ],
            search: "timer resolution risoluzione orologio clock globaltimerresolutionrequests latenza latency giochi games 0.5 ms",
        },
        TweakId::NetbiosNames => &Words {
            icon: IconName::EyeOff,
            name: [
                "Niente nomi NetBIOS sulle reti pubbliche",
                "No NetBIOS names on public networks",
            ],
            text: [
                "Sulle reti pubbliche Windows non cerca più i nomi con NetBIOS, un vecchio metodo che permette a chi è sulla stessa rete di fingersi un altro PC. In casa non cambia. Serve un riavvio.",
                "On public networks Windows no longer looks up names with NetBIOS, an old method that lets anyone on the same network pose as another PC. Nothing changes at home. Needs a restart.",
            ],
            simple: [
                "Al bar o in albergo il tuo PC si fida di meno degli altri.",
                "In a café or hotel your PC trusts the others less.",
            ],
            search: "netbios nbt nomi names rete network pubblica public sicurezza security",
        },
        TweakId::IpOrder => &Words {
            icon: IconName::ListOrdered,
            name: ["IPv4 prima di IPv6", "IPv4 before IPv6"],
            text: [
                "Windows prova prima l'indirizzo IPv4, lasciando accesi tutti e due. Aiuta se la linea ha un IPv6 lento o che si interrompe; altrimenti non cambia nulla. È il metodo consigliato da Microsoft al posto di spegnere IPv6. Serve un riavvio.",
                "Windows tries the IPv4 address first and keeps both on. It helps if your line has slow or broken IPv6; otherwise nothing changes. It is what Microsoft recommends instead of turning IPv6 off. Needs a restart.",
            ],
            simple: [
                "Serve solo se alcuni siti si aprono lentamente.",
                "Useful only if some sites open slowly.",
            ],
            search: "ipv4 ipv6 ordine order preferenza prefer rete network internet lento slow disabledcomponents",
        },
        TweakId::OpenHotspots => &Words {
            icon: IconName::Router,
            name: [
                "Niente Wi-Fi aperti in automatico",
                "No open Wi-Fi by itself",
            ],
            text: [
                "Windows non si collega più da solo alle reti Wi-Fi aperte che suggerisce. Quelle che hai salvato tu continuano a funzionare.",
                "Windows no longer connects by itself to the open Wi-Fi networks it suggests. The ones you saved keep working.",
            ],
            simple: [
                "Il PC usa solo i Wi-Fi che hai scelto tu.",
                "The PC only uses the Wi-Fi networks you chose.",
            ],
            search: "wifi hotspot aperti open reti networks collegamento automatico autoconnect sicurezza security",
        },
        TweakId::FolderTypes => &Words {
            icon: IconName::FolderOpen,
            name: [
                "Cartelle aperte senza indovinarne il tipo",
                "Folders open without guessing their type",
            ],
            text: [
                "Esplora file apre ogni cartella nella vista generica, senza leggere prima i file per capire se sono foto, musica o video. Le cartelle con tanti file si aprono prima; quelle già personalizzate restano come sono. Microsoft non lo documenta.",
                "File Explorer opens every folder in the general view, without reading the files first to tell photos, music or videos. Folders with many files open sooner; those you customized stay as they are. Microsoft doesn't document it.",
            ],
            simple: [
                "Le cartelle piene, come Download, si aprono prima.",
                "Full folders, such as Downloads, open sooner.",
            ],
            search: "cartelle folders tipo type esplora file explorer lento slow download bags allfolders foldertype",
        },
        TweakId::ExplorerGallery => &Words {
            icon: IconName::Images,
            name: [
                "Esplora file senza Raccolta",
                "File Explorer without Gallery",
            ],
            text: [
                "Toglie la voce Raccolta dalla colonna di sinistra di Esplora file. Le foto restano dove sono.",
                "Removes Gallery from File Explorer's left column. The photos stay where they are.",
            ],
            simple: [
                "Una voce in meno a sinistra. Le foto non si toccano.",
                "One entry less on the left. Photos are not touched.",
            ],
            search: "raccolta gallery esplora file explorer foto photos colonna sidebar",
        },
        TweakId::AltTabTabs => &Words {
            icon: IconName::PanelsTopLeft,
            name: [
                "Alt+Tab senza le schede di Edge",
                "Alt+Tab without Edge's tabs",
            ],
            text: [
                "Alt+Tab mostra solo le finestre aperte, non anche le singole schede dei browser.",
                "Alt+Tab shows the open windows only, not every browser tab.",
            ],
            simple: [
                "Alt+Tab torna semplice: una finestra, un riquadro.",
                "Alt+Tab is simple again: one window, one tile.",
            ],
            search: "alt tab schede tabs edge finestre windows multitasking",
        },
        TweakId::WideScrollbars => &Words {
            icon: IconName::GalleryVertical,
            name: [
                "Barre di scorrimento sempre larghe",
                "Scroll bars always wide",
            ],
            text: [
                "Nelle app di Windows e nelle Impostazioni la barra di scorrimento resta visibile e larga, invece di ridursi a una linea.",
                "In Windows' apps and in Settings the scroll bar stays visible and wide instead of shrinking to a line.",
            ],
            simple: [
                "La barra a destra è sempre facile da prendere.",
                "The bar on the right is always easy to grab.",
            ],
            search: "barre scorrimento scrollbars scroll sempre always visibili visible accessibilita accessibility",
        },
        TweakId::WallpaperQuality => &Words {
            icon: IconName::Image,
            name: ["Sfondo a qualità piena", "Wallpaper at full quality"],
            text: [
                "Windows riduce la qualità degli sfondi JPEG: così li tiene al 100%. Vale dal prossimo sfondo che imposti.",
                "Windows lowers the quality of JPEG wallpapers: this keeps them at 100%. It works from the next wallpaper you set.",
            ],
            simple: [
                "Lo sfondo è più nitido, dalla prossima volta che lo cambi.",
                "The wallpaper is sharper, from the next time you change it.",
            ],
            search: "sfondo wallpaper qualita quality jpeg jpegimportquality compressione compression desktop",
        },
        TweakId::Widgets => &Words {
            icon: IconName::LayoutDashboard,
            name: ["Widget spenti", "Widgets off"],
            text: [
                "Spegne il pulsante, la bacheca e i widget della schermata di blocco, con i processi che li tengono aggiornati. Vale dal prossimo accesso a Windows. Impostazioni mostra la voce come gestita.",
                "Turns off the button, the board and the widgets of the lock screen, with the processes that keep them updated. It works from the next sign-in to Windows. Settings shows the entry as managed.",
            ],
            simple: [
                "Niente notizie e meteo dalla barra, e un po' di memoria libera in più.",
                "No news and weather from the taskbar, and a little more free memory.",
            ],
            search: "widget widgets notizie news meteo weather bacheca board dsh barra taskbar memoria memory",
        },
        TweakId::WebSearch => &Words {
            icon: IconName::Globe,
            name: [
                "Ricerca di Start solo sul PC",
                "Start search on this PC only",
            ],
            text: [
                "La ricerca nel menu Start trova app, file e impostazioni e non propone più risultati di Bing.",
                "The search in Start finds apps, files and settings and no longer suggests results from Bing.",
            ],
            simple: [
                "Quando cerchi qualcosa, Windows guarda solo nel tuo PC.",
                "When you search, Windows only looks in your PC.",
            ],
            search: "bing web ricerca search start risultati results internet suggerimenti suggestions disablesearchboxsuggestions",
        },
        TweakId::StopHungApps => &Words {
            icon: IconName::TimerOff,
            name: [
                "Chiusura forzata allo spegnimento",
                "Forced closing at shutdown",
            ],
            text: [
                "Quando spegni o esci, Windows chiude da solo i programmi che lo bloccano, senza chiedere. Un documento non salvato si perde: usalo solo se salvi sempre prima di spegnere.",
                "When you shut down or sign out, Windows closes by itself the programs that hold it up, without asking. An unsaved document is lost: use it only if you always save before shutting down.",
            ],
            simple: [
                "Il PC si spegne senza domande, ma il lavoro non salvato si perde.",
                "The PC shuts down with no questions, but unsaved work is lost.",
            ],
            search: "autoendtasks spegnimento shutdown programmi bloccati hung apps chiudi force close lento slow",
        },
        TweakId::ServiceStop => &Words {
            icon: IconName::PowerOff,
            name: [
                "Spegnimento che aspetta meno i servizi",
                "Shutdown waits less for services",
            ],
            text: [
                "Allo spegnimento ogni servizio ha 2 secondi per chiudersi invece di 5. Un database o un backup a metà può non fare in tempo a salvare. Serve un riavvio.",
                "At shutdown each service has 2 seconds to close instead of 5. A database or a backup halfway through may not save in time. Needs a restart.",
            ],
            simple: [
                "Il PC si spegne un po' prima. Non farlo se usi un database.",
                "The PC shuts down a little sooner. Don't if you run a database.",
            ],
            search: "waittokillservicetimeout servizi services spegnimento shutdown veloce fast",
        },
        TweakId::ShortNames => &Words {
            icon: IconName::FileType,
            name: [
                "Niente nomi corti per i file nuovi",
                "No short names for new files",
            ],
            text: [
                "Windows smette di creare, per ogni file nuovo, anche il nome breve in stile DOS (8.3). Le cartelle con migliaia di file ne guadagnano un po'; alcuni programmi molto vecchi ne hanno bisogno. Serve un riavvio.",
                "Windows stops creating the short DOS-style name (8.3) for every new file. Folders with thousands of files gain a little; some very old programs need it. Needs a restart.",
            ],
            simple: [
                "Meno lavoro per ogni file nuovo. Lascialo spento se usi programmi molto vecchi.",
                "Less work for each new file. Leave it off if you use very old programs.",
            ],
            search: "8.3 8dot3 nomi corti short names ntfs file dos",
        },
        TweakId::BlueScreenDetails => &Words {
            icon: IconName::MonitorX,
            name: [
                "Schermata d'errore con i dettagli",
                "Crash screen with details",
            ],
            text: [
                "Quando Windows si blocca, la schermata d'errore mostra anche i valori tecnici, utili a chi ti aiuta. Serve un riavvio.",
                "When Windows crashes, its error screen also shows the technical values, useful to whoever helps you. Needs a restart.",
            ],
            simple: [
                "Se il PC si blocca, vedi più informazioni da fotografare.",
                "If the PC crashes, you see more information to photograph.",
            ],
            search: "schermata blu nera blue black screen bsod crash errore error parametri parameters dettagli details",
        },
        TweakId::BlueScreenStays => &Words {
            icon: IconName::MonitorPause,
            name: ["Dopo un blocco il PC aspetta", "After a crash the PC waits"],
            text: [
                "Dopo una schermata d'errore il PC non si riavvia da solo: resta lì finché non lo spegni, così leggi il codice. Non usarlo su un PC che deve ripartire da solo. Serve un riavvio.",
                "After an error screen the PC doesn't restart by itself: it stays there until you turn it off, so you can read the code. Don't use it on a PC that must come back by itself. Needs a restart.",
            ],
            simple: [
                "Hai il tempo di leggere l'errore. Poi riavvii tu.",
                "You have time to read the error. Then you restart it.",
            ],
            search: "riavvio automatico automatic restart autoreboot schermata blu blue screen bsod crash errore error",
        },
        TweakId::SmallDumps => &Words {
            icon: IconName::FileArchive,
            name: ["File di blocco piccoli", "Small crash files"],
            text: [
                "Se Windows si blocca salva un file piccolo invece di uno che può occupare diversi GB. Alla Diagnostica di AFLA TWEAKS basta quello piccolo; un tecnico può chiederti quello grande. Serve un riavvio.",
                "If Windows crashes it saves a small file instead of one that can take several GB. AFLA TWEAKS' Diagnostics only needs the small one; a technician may ask for the big one. Needs a restart.",
            ],
            simple: [
                "Un blocco non ti riempie più il disco.",
                "A crash no longer fills your disk.",
            ],
            search: "dump minidump memory.dmp crash blocco spazio space disco disk gb",
        },
        TweakId::VerboseStatus => &Words {
            icon: IconName::MessageSquareText,
            name: [
                "Windows dice cosa sta facendo",
                "Windows says what it is doing",
            ],
            text: [
                "All'accesso e allo spegnimento Windows mostra il passo in corso, come \"Arresto dei servizi\". Serve a capire cosa lo rallenta. Serve un riavvio.",
                "At sign-in and shutdown Windows shows the current step, such as \"Stopping services\". It helps you see what slows it down. Needs a restart.",
            ],
            simple: [
                "Vedi perché il PC ci mette tanto a spegnersi.",
                "You see why the PC takes long to shut down.",
            ],
            search: "verbose status messaggi messages accesso sign-in spegnimento shutdown stato lento slow",
        },
        TweakId::SignInBlur => &Words {
            icon: IconName::LockOpen,
            name: ["Schermata di accesso nitida", "Sharp sign-in screen"],
            text: [
                "Dietro la password l'immagine della schermata di accesso resta nitida, senza sfocatura.",
                "Behind the password box the sign-in picture stays sharp, without the blur.",
            ],
            simple: [
                "L'immagine dell'accesso si vede bene.",
                "The sign-in picture is clear.",
            ],
            search: "sfocatura blur acrilico acrylic accesso login sign-in logon schermata blocco lock screen",
        },
        TweakId::DriverUpdates => &Words {
            icon: IconName::Wrench,
            name: [
                "Driver fuori da Windows Update",
                "Drivers out of Windows Update",
            ],
            text: [
                "Windows Update non installa più i driver e non sostituisce quello video che hai scelto tu. Per i dispositivi nuovi i driver li cerchi tu, anche dalla pagina Driver.",
                "Windows Update no longer installs drivers, nor replaces the graphics one you chose. For new devices you look for the drivers yourself, also from the Drivers page.",
            ],
            simple: [
                "Windows non cambia più i driver al posto tuo. Li aggiorni tu.",
                "Windows no longer changes drivers for you. You update them.",
            ],
            search: "driver drivers windows update aggiornamenti updates scheda video gpu esclusi exclude",
        },
        TweakId::StoreUpdates => &Words {
            icon: IconName::Store,
            name: [
                "App dello Store aggiornate solo da te",
                "Store apps updated only by you",
            ],
            text: [
                "Il Microsoft Store non aggiorna più le app da solo. Ricordati di farlo tu, dallo Store o dalla pagina Programmi: gli aggiornamenti correggono anche problemi di sicurezza.",
                "The Microsoft Store no longer updates apps by itself. Remember to do it, from the Store or the Programs page: updates also fix security problems.",
            ],
            simple: [
                "Le app dello Store si aggiornano solo quando lo dici tu.",
                "Store apps update only when you say so.",
            ],
            search: "store microsoft app apps aggiornamenti updates automatici automatic autodownload",
        },
        TweakId::BackgroundApps => &Words {
            icon: IconName::AppWindow,
            name: [
                "App dello Store ferme quando le chiudi",
                "Store apps stop when you close them",
            ],
            text: [
                "Le app dello Store non restano attive dopo che le hai chiuse. Risparmia memoria e batteria, ma posta, calendario e chat dello Store non avvisano finché non le apri. I programmi normali non cambiano.",
                "Store apps don't stay active after you close them. It saves memory and battery, but Store mail, calendar and chat apps don't notify you until you open them. Ordinary programs don't change.",
            ],
            simple: [
                "Le app chiuse sono chiuse davvero. Alcune non ti avvisano più.",
                "Closed apps are really closed. Some no longer notify you.",
            ],
            search: "app background secondo piano store uwp memoria memory batteria battery notifiche notifications letappsruninbackground",
        },
        TweakId::EdgeBackground => &Words {
            icon: IconName::PanelTopClose,
            name: [
                "Edge chiuso quando non lo usi",
                "Edge closed when you don't use it",
            ],
            text: [
                "Edge non si prepara più all'avvio di Windows e non resta attivo dopo che lo chiudi. La prima apertura può essere un po' più lenta. Edge scrive che è gestito dall'organizzazione: è normale.",
                "Edge no longer gets ready when Windows starts and doesn't stay active after you close it. The first opening may be a little slower. Edge says it is managed by your organization: that is normal.",
            ],
            simple: [
                "Edge non occupa memoria se non lo apri.",
                "Edge takes no memory unless you open it.",
            ],
            search: "edge startup boost browser avvio secondo piano background memoria memory",
        },
        TweakId::ServiceGroups => &Words {
            icon: IconName::Boxes,
            name: [
                "Servizi di Windows raggruppati",
                "Windows' services grouped",
            ],
            text: [
                "I servizi di Windows tornano a dividersi pochi processi svchost, come sui PC con poca memoria. Libera un po' di RAM, ma se un servizio si blocca porta giù quelli del suo gruppo. Con 16 GB o più non serve. Serve un riavvio.",
                "Windows' services go back to sharing a few svchost processes, as on PCs with little memory. It frees some RAM, but a service that crashes takes down its group. With 16 GB or more there is no need. Needs a restart.",
            ],
            simple: [
                "Utile solo con poca memoria, 8 GB o meno.",
                "Useful only with little memory, 8 GB or less.",
            ],
            search: "svchost servizi services processi processes memoria memory ram svchostsplitthresholdinkb",
        },
        TweakId::SuggestedApps => &Words {
            icon: IconName::PackageX,
            name: [
                "Niente app installate da sole",
                "No apps installed by themselves",
            ],
            text: [
                "Windows non aggiunge più al menu Start giochi e app che non hai chiesto. Quelle già installate restano: le togli da Programmi.",
                "Windows no longer adds games and apps you didn't ask for to Start. Those already installed stay: remove them from Programs.",
            ],
            simple: [
                "Windows non ti mette più giochi e app senza chiedere.",
                "Windows no longer adds games and apps without asking.",
            ],
            search: "app suggerite suggested bloatware candy crush installate automaticamente silentinstalledapps start",
        },
        TweakId::SetupReminders => &Words {
            icon: IconName::BellOff,
            name: [
                "Niente \"completa la configurazione\"",
                "No \"finish setting up\"",
            ],
            text: [
                "Dopo gli aggiornamenti Windows non mostra più le pagine che propongono OneDrive, Microsoft 365 ed Edge prima del desktop.",
                "After updates Windows no longer shows the pages that offer OneDrive, Microsoft 365 and Edge before the desktop.",
            ],
            simple: [
                "Dopo un aggiornamento arrivi subito al desktop.",
                "After an update you get straight to the desktop.",
            ],
            search: "scoobe configurazione setup completa finish benvenuto welcome aggiornamento update onedrive microsoft 365",
        },
        TweakId::AccountNotices => &Words {
            icon: IconName::UserX,
            name: [
                "Niente avvisi sull'account Microsoft",
                "No Microsoft account reminders",
            ],
            text: [
                "Impostazioni e il menu Start non mostrano più gli inviti a fare copie su OneDrive o ad accedere con un account Microsoft.",
                "Settings and Start no longer show invitations to back up to OneDrive or to sign in with a Microsoft account.",
            ],
            simple: [
                "Windows smette di insistere con OneDrive e l'account.",
                "Windows stops insisting on OneDrive and the account.",
            ],
            search: "account microsoft notifiche notifications onedrive backup avvisi reminders impostazioni settings start",
        },
        TweakId::NativeSsd => &Words {
            icon: IconName::MemoryStick,
            name: ["Windows native SSD", "Windows native SSD"],
            text: [
                "Usa il nuovo driver di Windows per gli SSD NVMe, senza passare dai comandi dei vecchi dischi: più operazioni al secondo e meno processore, soprattutto con tanti file piccoli. Microsoft lo offre in Windows Server 2025; su Windows 11 è sperimentale e nelle versioni più recenti può non attivarsi. Prima fai una copia dei dati e tieni a portata la chiave di BitLocker; non usarlo con Intel VMD o RST. Finché è acceso, DISM può segnalare errori che non ci sono. L'app prepara anche la Modalità provvisoria. Serve un riavvio.",
                "Uses Windows' new driver for NVMe SSDs, without going through the commands of old disks: more operations per second and less processor, above all with many small files. Microsoft offers it in Windows Server 2025; on Windows 11 it is experimental and the latest versions may not turn it on. First back up your data and keep the BitLocker key at hand; don't use it with Intel VMD or RST. While it is on, DISM may report errors that aren't there. The app also prepares Safe Mode. Needs a restart.",
            ],
            simple: [
                "L'SSD può diventare più veloce, ma è una prova: prima copia i tuoi file altrove.",
                "The SSD may get faster, but it is experimental: first copy your files elsewhere.",
            ],
            search: "ssd nvme nativo native nvmedisk driver disco disk velocita speed iops windows server 2025 featuremanagement overrides",
        },
        TweakId::AdvertisingId => &Words {
            icon: IconName::BadgeX,
            name: ["Identificativo pubblicitario spento", "Advertising ID off"],
            text: [
                "Le app non ricevono più il codice con cui riconoscerti da un'app all'altra per la pubblicità.",
                "Apps no longer get the code that recognizes you from one app to another for ads.",
            ],
            simple: [
                "Le app non sanno più chi sei per la pubblicità.",
                "Apps no longer know who you are for ads.",
            ],
            search: "pubblicita advertising id identificativo tracciamento tracking privacy",
        },
        TweakId::TailoredExperiences => &Words {
            icon: IconName::Target,
            name: [
                "Niente consigli dai dati di diagnostica",
                "No tips from diagnostic data",
            ],
            text: [
                "Microsoft non usa i dati di diagnostica del tuo PC per mostrarti consigli e offerte su misura.",
                "Microsoft doesn't use your PC's diagnostic data to show you tailored tips and offers.",
            ],
            simple: [
                "Windows non usa ciò che fai per consigliarti cose.",
                "Windows doesn't use what you do to suggest things.",
            ],
            search: "esperienze personalizzate tailored experiences diagnostica diagnostic privacy consigli tips",
        },
        TweakId::WebLanguages => &Words {
            icon: IconName::MessageSquareOff,
            name: [
                "Siti senza la lista delle tue lingue",
                "Websites without your list of languages",
            ],
            text: [
                "I siti non leggono più l'elenco delle lingue di Windows. Alcuni possono aprirsi in inglese.",
                "Websites no longer read Windows' list of languages. Some may open in English.",
            ],
            simple: [
                "I siti sanno una cosa in meno di te. Qualcuno può aprirsi in inglese.",
                "Websites know one thing less about you. Some may open in English.",
            ],
            search: "lingue languages siti websites elenco list privacy httpacceptlanguage",
        },
        TweakId::FeedbackRequests => &Words {
            icon: IconName::ThumbsDown,
            name: ["Niente richieste di opinioni", "No requests for feedback"],
            text: [
                "Windows non chiede più di dare un voto o un'opinione.",
                "Windows no longer asks for a rating or an opinion.",
            ],
            simple: [
                "Windows non ti chiede più cosa ne pensi.",
                "Windows no longer asks what you think.",
            ],
            search: "feedback opinione opinioni siuf richieste requests privacy",
        },
        TweakId::OnlineSpeech => &Words {
            icon: IconName::MicOff,
            name: [
                "Riconoscimento vocale online spento",
                "Online speech recognition off",
            ],
            text: [
                "La voce non va più ai server di Microsoft. La dettatura con Win+H smette di funzionare; l'Accesso vocale, che lavora sul PC, resta.",
                "Your voice no longer goes to Microsoft's servers. Dictation with Win+H stops working; Voice Access, which works on the PC, stays.",
            ],
            simple: [
                "La tua voce resta sul PC. La dettatura con Win+H non funziona più.",
                "Your voice stays on the PC. Dictation with Win+H no longer works.",
            ],
            search: "voce voice riconoscimento vocale speech recognition dettatura dictation microfono microphone privacy",
        },
        TweakId::TypingData => &Words {
            icon: IconName::PenOff,
            name: [
                "Niente dizionario di ciò che scrivi",
                "No dictionary of what you type",
            ],
            text: [
                "Windows non raccoglie più le parole che scrivi e i contatti per il dizionario personale. I suggerimenti di scrittura diventano meno precisi.",
                "Windows no longer gathers the words you type and your contacts for the personal dictionary. Typing suggestions get less precise.",
            ],
            simple: [
                "Windows non ricorda più le parole che scrivi.",
                "Windows no longer remembers the words you type.",
            ],
            search: "input penna inking typing digitazione dizionario dictionary parole words privacy inputpersonalization",
        },
        TweakId::CloudSearch => &Words {
            icon: IconName::CloudOff,
            name: ["Ricerca senza i file online", "Search without online files"],
            text: [
                "La ricerca di Windows non guarda in OneDrive, Outlook e negli altri servizi dei tuoi account.",
                "Windows' search doesn't look in OneDrive, Outlook and the other services of your accounts.",
            ],
            simple: [
                "La ricerca non va a guardare su Internet.",
                "Search doesn't look on the Internet.",
            ],
            search: "ricerca search cloud onedrive outlook account online privacy",
        },
        TweakId::SearchHistory => &Words {
            icon: IconName::SearchX,
            name: ["Ricerche non ricordate", "Searches not remembered"],
            text: [
                "Windows non conserva più ciò che cerchi. I risultati non migliorano più con l'uso.",
                "Windows no longer keeps what you search for. Results no longer improve with use.",
            ],
            simple: [
                "Le tue ricerche non restano salvate.",
                "Your searches are not kept.",
            ],
            search: "cronologia history ricerche search device privacy",
        },
        TweakId::DeviceResume => &Words {
            icon: IconName::Smartphone,
            name: [
                "Niente \"riprendi dal telefono\"",
                "No \"resume from your phone\"",
            ],
            text: [
                "Windows non propone più di continuare sul PC i file aperti poco prima sul telefono.",
                "Windows no longer offers to continue on the PC the files just opened on the phone.",
            ],
            simple: [
                "Il PC non ti propone più ciò che facevi sul telefono.",
                "The PC no longer suggests what you were doing on the phone.",
            ],
            search: "riprendi resume telefono phone cross device onedrive privacy",
        },
        TweakId::RequiredDiagnostics => &Words {
            icon: IconName::ChartNoAxesColumn,
            name: [
                "Solo i dati di diagnostica obbligatori",
                "Required diagnostic data only",
            ],
            text: [
                "Windows manda a Microsoft solo i dati che non si possono spegnere nelle edizioni Home e Pro. Non li azzera: nessuna app può farlo davvero su queste edizioni. Il programma Insider richiede quelli facoltativi.",
                "Windows sends Microsoft only the data that Home and Pro can't turn off. It doesn't bring them to zero: no app really can on these editions. The Insider program needs the optional ones.",
            ],
            simple: [
                "Windows manda a Microsoft il minimo possibile.",
                "Windows sends Microsoft as little as possible.",
            ],
            search: "telemetria telemetry diagnostica diagnostic dati data privacy allowtelemetry insider",
        },
        TweakId::ErrorReports => &Words {
            icon: IconName::Siren,
            name: [
                "Niente segnalazioni d'errore a Microsoft",
                "No error reports to Microsoft",
            ],
            text: [
                "Quando un programma si blocca, Windows non prepara e non invia il rapporto. Microsoft riceve meno dati, ma sparisce anche una traccia utile per capire il problema.",
                "When a program crashes, Windows neither prepares nor sends the report. Microsoft gets less data, but a useful trace for understanding the problem goes too.",
            ],
            simple: [
                "Se un programma si blocca, Microsoft non lo viene a sapere.",
                "If a program crashes, Microsoft doesn't hear about it.",
            ],
            search: "segnalazione errori error reporting wer crash rapporti reports privacy",
        },
        TweakId::Recall => &Words {
            icon: IconName::CameraOff,
            name: ["Recall spento", "Recall off"],
            text: [
                "Sui PC Copilot+ Windows non fotografa più lo schermo per ricordare ciò che hai fatto, e cancella le immagini già salvate. Sugli altri PC evita che arrivi con un aggiornamento. Serve un riavvio.",
                "On Copilot+ PCs Windows no longer photographs the screen to remember what you did, and deletes the pictures already saved. On other PCs it keeps it from arriving with an update. Needs a restart.",
            ],
            simple: [
                "Windows non salva immagini di ciò che fai.",
                "Windows doesn't keep pictures of what you do.",
            ],
            search: "recall ricordi snapshot istantanee schermo screen copilot ia ai privacy",
        },
        TweakId::ClickToDo => &Words {
            icon: IconName::MousePointerBan,
            name: ["Click to Do spento", "Click to Do off"],
            text: [
                "Sui PC Copilot+ Windows non analizza più testo e immagini sullo schermo per proporre azioni. Serve un riavvio.",
                "On Copilot+ PCs Windows no longer analyzes text and pictures on the screen to suggest actions. Needs a restart.",
            ],
            simple: [
                "Windows non legge più lo schermo per darti consigli.",
                "Windows no longer reads the screen to make suggestions.",
            ],
            search: "click to do azioni actions copilot ia ai schermo screen privacy",
        },
        TweakId::CloudClipboard => &Words {
            icon: IconName::ClipboardX,
            name: ["Appunti solo su questo PC", "Clipboard on this PC only"],
            text: [
                "Ciò che copi non passa più agli altri tuoi dispositivi. La cronologia degli appunti con Win+V resta.",
                "What you copy no longer goes to your other devices. The clipboard history with Win+V stays.",
            ],
            simple: [
                "Ciò che copi resta su questo PC.",
                "What you copy stays on this PC.",
            ],
            search: "appunti clipboard copia copy sincronizza sync cloud dispositivi devices privacy",
        },
        TweakId::OtherDevices => &Words {
            icon: IconName::Unplug,
            name: [
                "Niente condivisione con altri dispositivi",
                "No sharing with other devices",
            ],
            text: [
                "Windows non parla più con telefono e PC vicini. Smettono di funzionare Condivisione nelle vicinanze e parte di Collegamento al telefono. Serve un riavvio.",
                "Windows no longer talks to your phone and nearby PCs. Nearby sharing and part of Phone Link stop working. Needs a restart.",
            ],
            simple: [
                "Il PC non si collega più al telefono. Lascialo spento se usi Collegamento al telefono.",
                "The PC no longer links to the phone. Leave it off if you use Phone Link.",
            ],
            search: "condivisione vicinanze nearby sharing telefono phone link collegamento cdp dispositivi devices privacy",
        },
        TweakId::Location => &Words {
            icon: IconName::MapPinOff,
            name: [
                "Posizione spenta per tutto il PC",
                "Location off for the whole PC",
            ],
            text: [
                "Nessuna app legge più dove sei. Si fermano anche Trova il mio dispositivo, il fuso orario automatico e il meteo del posto.",
                "No app can read where you are any more. Find my device, the automatic time zone and local weather stop too.",
            ],
            simple: [
                "Nessun programma sa dove sei. Se perdi il portatile, non lo ritrovi sulla mappa.",
                "No program knows where you are. If you lose the laptop, you can't find it on the map.",
            ],
            search: "posizione location gps mappa map trova dispositivo find my device fuso orario time zone privacy",
        },
        TweakId::GameBarButton => &Words {
            icon: IconName::Gamepad,
            name: [
                "Tasto Xbox del controller senza Game Bar",
                "Controller's Xbox button without Game Bar",
            ],
            text: [
                "Il tasto con il logo sul controller non apre più Xbox Game Bar mentre giochi. La apri ancora con Win+G.",
                "The logo button on the controller no longer opens Xbox Game Bar while you play. Win+G still opens it.",
            ],
            simple: [
                "Se tocchi il tasto Xbox per sbaglio, il gioco non viene coperto.",
                "If you touch the Xbox button by mistake, nothing covers the game.",
            ],
            search: "game bar xbox controller joypad gamepad tasto button nexus giochi games",
        },
        TweakId::SystemBeep => &Words {
            icon: IconName::VolumeX,
            name: ["Niente bip di Windows", "No Windows beep"],
            text: [
                "Windows non suona più il bip semplice degli errori, quello usato da programmi vecchi e finestre dei comandi. Gli altri suoni restano.",
                "Windows no longer plays the plain error beep, the one old programs and command windows use. The other sounds stay.",
            ],
            simple: [
                "Via il bip che senti quando un programma dice di no.",
                "No more beep when a program says no.",
            ],
            search: "bip beep suono sound errore error audio",
        },
        TweakId::ProxySearch => &Words {
            icon: IconName::SearchX,
            name: [
                "Niente ricerca automatica del proxy",
                "No automatic proxy search",
            ],
            text: [
                "Windows smette di cercare sulla rete un proxy da usare (WPAD), una ricerca che su reti pubbliche può essere sfruttata per spiarti. Lascialo spento sulle reti di lavoro o scuola che usano un proxy. Serve un riavvio.",
                "Windows stops looking for a proxy on the network (WPAD), a search that can be abused on public networks to spy on you. Leave it off on work or school networks that use a proxy. Needs a restart.",
            ],
            simple: [
                "Una rete sconosciuta non può più mettersi in mezzo. In ufficio o a scuola lascialo spento.",
                "An unknown network can no longer get in between. At work or school leave it off.",
            ],
            search: "proxy wpad winhttp automatico automatic rete network sicurezza security",
        },
        TweakId::DnsEverywhere => &Words {
            icon: IconName::Network,
            name: [
                "Nomi dei siti chiesti a una sola rete",
                "Site names asked to one network only",
            ],
            text: [
                "Con più reti attive, per esempio Wi-Fi e VPN, Windows non chiede più i nomi dei siti a tutte insieme: li chiede in ordine. Con una VPN i nomi non escono anche dalla rete di casa. Se la prima rete non risponde, i siti si aprono più lentamente.",
                "With several networks on, such as Wi-Fi and a VPN, Windows no longer asks all of them for site names at once: it asks in order. With a VPN the names don't also go out through the home network. If the first network doesn't answer, sites open more slowly.",
            ],
            simple: [
                "Utile se usi una VPN: i siti che visiti restano dentro la VPN.",
                "Useful with a VPN: the sites you visit stay inside it.",
            ],
            search: "dns vpn nomi names smart multi homed resolution leak rete network privacy",
        },
        TweakId::SnapLayouts => &Words {
            icon: IconName::LayoutGrid,
            name: [
                "Niente riquadri per affiancare le finestre",
                "No boxes for snapping windows",
            ],
            text: [
                "I riquadri non compaiono più quando passi sul pulsante Ingrandisci o porti una finestra in alto. Affianchi ancora le finestre ai bordi o con Win+Freccia.",
                "The boxes no longer appear when you point at the maximize button or bring a window to the top. Windows still snap at the edges or with Win+Arrow.",
            ],
            simple: [
                "Spariscono i riquadri che si aprono sul pulsante Ingrandisci.",
                "The boxes that open on the maximize button go away.",
            ],
            search: "snap layout affiancare riquadri finestre windows ingrandisci maximize multitasking",
        },
        TweakId::ExplorerHome => &Words {
            icon: IconName::House,
            name: ["Esplora file senza Home", "File Explorer without Home"],
            text: [
                "Toglie Home dall'elenco a sinistra di Esplora file. Le cartelle restano dove sono; per aprirlo su Questo PC usa Personalizzazione.",
                "Takes Home out of the list on the left of File Explorer. The folders stay where they are; to open it on This PC use Personalize.",
            ],
            simple: [
                "Una voce in meno nell'elenco delle cartelle.",
                "One entry less in the list of folders.",
            ],
            search: "home esplora file explorer elenco laterale navigation pane cartelle folders",
        },
        TweakId::CloudFiles => &Words {
            icon: IconName::CloudOff,
            name: [
                "Niente file online in Esplora file",
                "No online files in File Explorer",
            ],
            text: [
                "La Home di Esplora file non mostra più i file di OneDrive e Office.com aperti di recente. I file restano al loro posto.",
                "File Explorer's Home no longer shows recent files from OneDrive and Office.com. The files stay where they are.",
            ],
            simple: [
                "Esplora file mostra solo i file di questo PC tra i recenti.",
                "File Explorer shows only this PC's files among the recent ones.",
            ],
            search: "cloud onedrive office recenti recent esplora file explorer home accesso rapido quick access",
        },
        TweakId::ShortcutNames => &Words {
            icon: IconName::Tag,
            name: [
                "Collegamenti senza \"- Collegamento\" nel nome",
                "Shortcuts without \"- Shortcut\" in the name",
            ],
            text: [
                "I collegamenti nuovi prendono solo il nome del programma o del file. Quelli che hai già non cambiano.",
                "New shortcuts take just the name of the program or file. The ones you already have don't change.",
            ],
            simple: [
                "I collegamenti nuovi hanno un nome più corto.",
                "New shortcuts get a shorter name.",
            ],
            search: "collegamento collegamenti shortcut nome name suffisso suffix desktop",
        },
        TweakId::SeparateFolders => &Words {
            icon: IconName::Folders,
            name: [
                "Ogni finestra di cartelle per conto suo",
                "Each folder window on its own",
            ],
            text: [
                "Le finestre di Esplora file girano in un processo separato dal desktop: se una si blocca, la barra delle applicazioni resta. Usa un po' di memoria in più.",
                "File Explorer windows run in a process separate from the desktop: if one hangs, the taskbar stays. It uses a little more memory.",
            ],
            simple: [
                "Se una cartella si blocca, il resto continua a funzionare.",
                "If a folder hangs, the rest keeps working.",
            ],
            search: "processo separato separate process cartelle folders esplora file explorer blocco crash",
        },
        TweakId::LastAccess => &Words {
            icon: IconName::FileClock,
            name: [
                "Niente data dell'ultima lettura dei file",
                "No last-read date on files",
            ],
            text: [
                "Windows non annota più quando ogni file è stato letto: qualche scrittura in meno sul disco. Alcuni programmi di backup o di pulizia usano quella data. Su molti PC è già così. Serve un riavvio.",
                "Windows no longer notes when each file was read: a few less writes to the drive. Some backup or cleanup programs use that date. Many PCs are already set this way. Needs a restart.",
            ],
            simple: [
                "Il disco scrive un po' meno.",
                "The drive writes a little less.",
            ],
            search: "ntfs last access ultimo accesso data date file disco disk ssd scritture writes",
        },
        TweakId::RestartSignIn => &Words {
            icon: IconName::LogIn,
            name: [
                "Nessun accesso da solo dopo gli aggiornamenti",
                "No sign-in by itself after updates",
            ],
            text: [
                "Quando un aggiornamento riavvia il PC, Windows non entra più da solo nel tuo account per preparare le app: aspetta che lo faccia tu.",
                "When an update restarts the PC, Windows no longer signs in to your account by itself to get the apps ready: it waits for you.",
            ],
            simple: [
                "Dopo un riavvio per aggiornamenti entri sempre tu.",
                "After a restart for updates it is always you who signs in.",
            ],
            search: "accesso sign in arso riavvio restart aggiornamenti updates account blocco lock",
        },
        TweakId::SettingsSync => &Words {
            icon: IconName::RefreshCwOff,
            name: [
                "Impostazioni non copiate nell'account",
                "Settings not copied to the account",
            ],
            text: [
                "Windows non copia più tema, password del Wi-Fi e preferenze nell'account Microsoft, e non le riprende dagli altri tuoi PC. Lascialo spento se cambi spesso PC.",
                "Windows no longer copies theme, Wi-Fi passwords and preferences to the Microsoft account, nor takes them from your other PCs. Leave it off if you often change PC.",
            ],
            simple: [
                "Le tue impostazioni restano su questo PC.",
                "Your settings stay on this PC.",
            ],
            search: "sincronizzazione sync impostazioni settings account microsoft cloud backup privacy",
        },
        TweakId::AppInventory => &Words {
            icon: IconName::ListX,
            name: [
                "Nessun elenco dei programmi per Microsoft",
                "No list of programs for Microsoft",
            ],
            text: [
                "Windows non raccoglie più l'elenco dei programmi e dei driver installati per mandarlo a Microsoft. Gli avvisi di compatibilità prima di una nuova versione di Windows possono essere meno precisi. Serve un riavvio.",
                "Windows no longer gathers the list of installed programs and drivers to send to Microsoft. The compatibility warnings before a new Windows version can be less precise. Needs a restart.",
            ],
            simple: [
                "Microsoft non riceve l'elenco dei tuoi programmi.",
                "Microsoft doesn't get the list of your programs.",
            ],
            search: "inventario inventory programmi programs telemetria telemetry compatibilita compatibility appcompat privacy",
        },
        TweakId::EdgeSuggestions => &Words {
            icon: IconName::PanelRightClose,
            name: [
                "Edge senza barra laterale e offerte",
                "Edge without sidebar and offers",
            ],
            text: [
                "Toglie da Microsoft Edge la barra laterale, i coupon mentre compri e i suggerimenti sulle sue funzioni. Edge scriverà che è gestito dall'organizzazione: è solo questa scelta.",
                "Takes the sidebar, the coupons while you shop and the tips about its features out of Microsoft Edge. Edge will say it is managed by your organization: it is just this choice.",
            ],
            simple: [
                "Edge più pulito, senza offerte né consigli.",
                "A cleaner Edge, with no offers or tips.",
            ],
            search: "edge browser barra laterale sidebar copilot coupon shopping offerte suggerimenti suggestions pubblicita ads privacy",
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::words;
    use afla_core::tweaks::{Effect, TweakId, catalog};

    #[test]
    fn every_tweak_has_its_words() {
        use afla_core::settings::Language;
        for id in TweakId::ALL {
            for language in [Language::It, Language::En] {
                let (name, text) = crate::optimize_page::tweak_text(id, language);
                assert!(!name.is_empty() && !text.is_empty(), "{id:?}");
                assert!(
                    !crate::i18n::tweaks::simple(id, language).is_empty(),
                    "{id:?}"
                );
            }
            assert!(!crate::search::tweak_keywords(id).is_empty(), "{id:?}");
        }
    }

    #[test]
    fn a_tweak_that_waits_for_a_restart_says_so() {
        for id in TweakId::ALL {
            let Some(words) = words(id) else { continue };
            let restart = catalog(id).unwrap().effect == Effect::NextRestart;
            assert_eq!(
                words.text[0].contains("Serve un riavvio."),
                restart,
                "{id:?}"
            );
            assert_eq!(
                words.text[1].contains("Needs a restart."),
                restart,
                "{id:?}"
            );
        }
    }
}
