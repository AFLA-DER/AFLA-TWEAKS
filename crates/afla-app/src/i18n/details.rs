//! What each option does in full: shown when its row is opened.

use afla_core::cleanup::CleanupItem;

use super::{Both, Tr, downloads, monitor, personalize, settings, transfer};

pub const UNDO: Both = ["Come tornare indietro", "How to go back"];
pub const UNDO_SETTING: Both = [
    "Ctrl + Z subito dopo la modifica, oppure rimetti la scelta di prima. Windows non cambia.",
    "Ctrl + Z right after the change, or pick the old choice again. Windows doesn't change.",
];

/// The full explanation of the option called `title`, in the language of `tr`.
pub fn more(title: &str, tr: &'static Tr) -> Option<&'static str> {
    let at = tr.at();
    let of_tr: [(&'static str, Both); 38] = [
        (
            tr.menu_position,
            [
                "In alto il menu sta sotto la barra della finestra e lascia alla pagina tutta la larghezza. Ai lati occupa una colonna: comodo su schermi larghi, perché i nomi restano sempre in vista.",
                "At the top the menu sits under the window's bar and leaves the page its whole width. On the sides it takes a column: handy on wide screens, since the names stay in view.",
            ],
        ),
        (
            tr.sidebar,
            [
                "Completo mostra icone e nomi. Solo icone lascia più spazio alla pagina, e il nome compare passando sopra col mouse. Fluttuante sparisce del tutto e torna quando porti il mouse sul bordo della finestra.",
                "Full shows icons and names. Icons only leaves the page more room, and the name shows under the mouse. Floating goes away completely and comes back when the mouse reaches the window's edge.",
            ],
        ),
        (
            tr.menu_handle,
            [
                "Serve solo con lo stile fluttuante: ricorda dove si apre il menu. Più è grande, più è facile da trovare. Se sai già dove andare la puoi nascondere: il bordo funziona lo stesso.",
                "It matters only with the floating style: it reminds you where the menu opens. The bigger, the easier to find. Once you know the place you can hide it: the edge works all the same.",
            ],
        ),
        (
            tr.shortcut,
            [
                "Fai clic sui tasti e premi la nuova combinazione. L'app avvisa se è già usata da un'altra azione. Vale solo con la finestra di AFLA TWEAKS davanti, quindi non disturba gli altri programmi.",
                "Click the keys and press the new combination. The app warns when another action uses it. It works only with the AFLA TWEAKS window in front, so other programs aren't disturbed.",
            ],
        ),
        (
            tr.search_bar,
            [
                "La ricerca trova pagine, impostazioni e tweak. In alto è sempre a portata di clic. Al centro la barra resta pulita e la casella si apre in mezzo alla finestra, con il pulsante o con la scorciatoia.",
                "Search finds pages, settings and tweaks. At the top it is always one click away. In the center the bar stays clean and the box opens in the middle of the window, with the button or the shortcut.",
            ],
        ),
        (
            tr.font,
            [
                "Cambia i caratteri dei testi di tutta l'app; ogni nome qui è scritto col suo carattere, così vedi l'effetto prima di scegliere. I codici e i percorsi restano a larghezza fissa per leggerli meglio.",
                "Changes the typeface of every text in the app; each name here is written in its own font, so you see it before choosing. Codes and paths keep a fixed width, which reads better.",
            ],
        ),
        (
            tr.text_size,
            [
                "Cambia insieme testi, icone, spazi e pulsanti, così la pagina resta in ordine. È utile se leggi da lontano o hai uno schermo con molti punti. Non tocca la scala di Windows né gli altri programmi.",
                "Changes texts, icons, spaces and buttons together, so the page stays tidy. Useful if you read from afar or have a very dense screen. Windows' scale and other programs aren't touched.",
            ],
        ),
        (
            tr.glow_title,
            [
                "Regola la forza di ogni luce colorata: attorno ai pulsanti, ai riquadri e agli interruttori accesi. A 0% l'interfaccia è piatta; sopra il 100% le luci sono più forti del disegno originale.",
                "Sets the strength of every colored light: around buttons, panels and switches that are on. At 0% the interface is flat; above 100% the lights are stronger than the original design.",
            ],
        ),
        (
            tr.title_line,
            [
                "È solo un dettaglio grafico, del colore scelto per l'app. Aiuta a distinguere la barra dalla pagina, soprattutto col tema OLED, dove tutto è nero.",
                "A purely visual touch, in the color chosen for the app. It helps to tell the bar from the page, mostly with the OLED theme, where everything is black.",
            ],
        ),
        (
            tr.language,
            [
                "Cambia subito tutti i testi dell'app, comprese notifiche, novità e termini. Non cambia la lingua di Windows né quella degli altri programmi.",
                "Changes every text of the app at once: notifications, release notes and terms included. Windows' language and that of other programs stay as they are.",
            ],
        ),
        (
            tr.explain_title,
            [
                "Semplice usa poche parole e nessun termine tecnico. Normale dice anche cosa cambia per te. Tecnico aggiunge nomi di file, chiavi del registro e comandi. Cambia solo i testi: le funzioni restano le stesse.",
                "Simple uses few words and no technical terms. Normal also says what changes for you. Technical adds file names, registry keys and commands. Only the texts change: the functions stay the same.",
            ],
        ),
        (
            tr.animations,
            [
                "Complete muovono pagine, riquadri e luci. Ridotte tengono solo le dissolvenze brevi. Spente cambiano tutto di colpo: è la scelta giusta se il movimento dà fastidio o il PC è lento.",
                "Full moves pages, panels and lights. Reduced keeps only short fades. Off changes everything at once: the right choice if movement bothers you or the PC is slow.",
            ],
        ),
        (
            tr.anim_speed,
            [
                "Moltiplica la durata di ogni animazione. Più veloce fa sembrare l'app più scattante, più lenta fa vedere meglio cosa si muove. Non cambia i tempi delle operazioni vere.",
                "Multiplies the length of every animation. Faster makes the app feel snappier, slower shows better what moves. The time real operations take doesn't change.",
            ],
        ),
        (
            tr.smooth_scroll,
            [
                "Ogni scatto della rotella diventa un movimento continuo che si ferma dolcemente. Il touchpad scorre già così e non cambia. Con le animazioni spente le pagine saltano come in un programma classico.",
                "Each notch of the wheel becomes a continuous movement that stops gently. Touchpads already scroll like this and don't change. With animations off, pages jump as in a classic program.",
            ],
        ),
        (
            tr.startup_on,
            [
                "Accesa, l'app parte quando entri nel tuo account e ti avvisa di spazio, aggiornamenti e lavori programmati. Spenta, si apre solo quando la apri tu e il PC parte con un programma in meno.",
                "On, the app starts when you sign in and tells you about space, updates and scheduled jobs. Off, it opens only when you open it and the PC starts with one program less.",
            ],
        ),
        (
            tr.startup_background,
            [
                "Conta solo se l'app parte con Windows. In background compare la sola icona vicino all'orologio, che usa molta meno memoria della finestra; la finestra la apri tu quando serve.",
                "It matters only when the app starts with Windows. In the background only the icon near the clock shows, using far less memory than the window; you open the window when you need it.",
            ],
        ),
        (
            tr.close_action_title,
            [
                "In background la finestra si chiude davvero e libera la sua memoria: resta un piccolo processo con l'icona, che in Pro tiene anche i permessi da amministratore. Se scegli di chiudere tutto non resta nulla, e la prossima apertura è un po' più lenta.",
                "In the background the window really closes and frees its memory: a small process with the icon stays, which in Pro also keeps the administrator rights. If you choose to close everything nothing stays, and the next start is a little slower.",
            ],
        ),
        (
            tr.tray_click_title,
            [
                "Un clic è più rapido, due evitano di aprire la finestra per sbaglio mentre cerchi un'altra icona. Il clic destro mostra sempre il menu con Apri, Impostazioni ed Esci.",
                "One click is quicker, two keep the window from opening by mistake while you look for another icon. A right click always shows the menu with Open, Settings and Exit.",
            ],
        ),
        (
            tr.whats_new_row,
            [
                "Le note di versione dicono cosa è nuovo, cosa è cambiato e cosa è stato corretto. Le ritrovi sempre anche nella parte Note di versione delle Impostazioni.",
                "The release notes say what is new, what changed and what was fixed. You always find them in the Release notes part of Settings too.",
            ],
        ),
        (
            tr.auto_backup_title,
            [
                "Il backup automatico contiene quello che hai scelto in «Cosa salvare», tranne il punto di ripristino e i driver, che si fanno solo con i backup a mano. Non contiene i tuoi file. Si fa all'apertura dell'app, se l'ultimo è troppo vecchio, e di solito pesa meno di 1 MB.",
                "The automatic backup holds what you chose in \"What to save\", except the restore point and the drivers, which come only with the backups made by hand. It doesn't hold your files. It is made when the app opens, if the last one is too old, and usually takes less than 1 MB.",
            ],
        ),
        (
            tr.before_changes_title,
            [
                "Prima di accendere o spegnere un tweak l'app salva com'era tutto. Se poi qualcosa non va, dalla pagina Backup torni al momento prima della modifica. Conviene lasciarla accesa: pesa pochissimo.",
                "Before turning a tweak on or off the app saves how everything was. If something goes wrong, the Backup page takes you back to the moment before the change. Better kept on: it weighs next to nothing.",
            ],
        ),
        (
            tr.backup_count_title,
            [
                "Vale solo per i backup automatici: quelli che fai tu e il primo, con Windows com'era prima dell'app, non si cancellano mai da soli.",
                "It applies only to automatic backups: the ones you make and the first one, with Windows as it was before the app, are never deleted by themselves.",
            ],
        ),
        (
            tr.backup_space_title,
            [
                "È un secondo limite, insieme al numero: vale quello che si raggiunge per primo. I backup sono file di testo piccoli, quindi 10 MB bastano quasi sempre.",
                "A second limit next to the number: whichever is reached first counts. Backups are small text files, so 10 MB are almost always enough.",
            ],
        ),
        (
            tr.refresh,
            [
                "Con 0,5 secondi i grafici seguono ogni picco ma l'app lavora di più. Con 5 secondi quasi non si sente, però i picchi brevi possono sfuggire. Un secondo è il valore di Gestione attività.",
                "At 0.5 seconds the charts follow every spike but the app works more. At 5 seconds you hardly notice it, but short spikes can be missed. One second is Task Manager's value.",
            ],
        ),
        (
            tr.install_mode,
            [
                "Silenziosa installa con le opzioni scelte da chi fa il programma, senza finestre. Con installer apre la sua procedura, dove scegli cartella e componenti. Per programma te lo chiede ogni volta.",
                "Silent installs with the options the program's maker chose, with no windows. With installer opens its own setup, where you pick folder and components. Per program asks you each time.",
            ],
        ),
        (
            tr.reset,
            [
                "Tornano ai valori iniziali aspetto, menu, scorciatoie, notifiche, permessi Internet e viste delle pagine. Restano i tweak attivi, il profilo, i backup e le copie salvate. Nulla cambia in Windows.",
                "Look, menu, shortcuts, notifications, Internet permissions and page views go back to the initial values. Tweaks that are on, profile, backups and saved copies stay. Nothing changes in Windows.",
            ],
        ),
        (
            super::advice::TITLE[tr.at()],
            [
                "Controlla dischi, schermi, programmi all'avvio, spazio, memoria, temperature, rete, riavvii, tweak e blocchi ogni volta che apri la Home. Ogni consiglio ha un pulsante per la pagina giusta e uno per ignorarlo. Non cambia niente da solo e non usa Internet.",
                "It checks drives, displays, startup programs, space, memory, temperatures, network, restarts, tweaks and failures each time you open Home. Each advice has a button for the right page and one to ignore it. It changes nothing on its own and doesn't use the Internet.",
            ],
        ),
        (
            tr.downloads_title,
            [
                "Mostra quanti programmi si stanno scaricando o installando e a che punto sono. Un clic apre la pagina Download.",
                "Shows how many programs are being downloaded or installed and how far along they are. A click opens the Downloads page.",
            ],
        ),
        (
            tr.notifications_title,
            [
                "Sono le stesse della campanella in alto. Nasconderle dalla Home non le cancella e non ferma gli avvisi.",
                "They are the same as in the bell at the top. Hiding them from Home doesn't delete them or stop the notices.",
            ],
        ),
        (
            tr.home_opt_search,
            [
                "Nella Home la casella sta grande al centro, come in un motore di ricerca. Spenta, resta nella barra in alto come nelle altre pagine.",
                "On Home the box is big in the center, as in a search engine. Off, it stays in the bar at the top as on the other pages.",
            ],
        ),
        (
            tr.home_opt_night,
            [
                "È solo un messaggio e non blocca niente: di notte consiglia di rimandare a domani le modifiche importanti a Windows.",
                "It is only a message and blocks nothing: at night it suggests leaving important changes to Windows for tomorrow.",
            ],
        ),
        (
            tr.home_opt_discord,
            [
                "Apre nel browser il server Discord di AFLA TWEAKS, dove chiedere aiuto e proporre idee. L'app non si collega a Discord da sola.",
                "Opens the AFLA TWEAKS Discord server in the browser, where you can ask for help and suggest ideas. The app never connects to Discord by itself.",
            ],
        ),
        (
            tr.home_opt_donate,
            [
                "L'app è gratuita e lo resta. Il cuore porta alla pagina con i modi per sostenere chi la fa; nascosto, la pagina resta raggiungibile dal menu.",
                "The app is free and stays free. The heart leads to the page with the ways to support its maker; hidden, the page is still in the menu.",
            ],
        ),
        (
            tr.home_opt_support,
            [
                "Il messaggio accanto al cuore compare da solo e se ne va da solo. Spegnerlo non toglie il cuore.",
                "The message next to the heart comes and goes by itself. Turning it off doesn't remove the heart.",
            ],
        ),
        (
            tr.home_opt_help,
            [
                "Se resti un po' nella Home, il pulsante Discord fa un solo lampo per ricordare che lì puoi chiedere aiuto.",
                "If you stay on Home for a while, the Discord button pulses once to remind you that you can ask for help there.",
            ],
        ),
        (tr.net_programs_title, [tr.net_programs_pro; 2]),
        (tr.net_icons_title, [tr.net_icons_pro; 2]),
        (
            tr.update_search,
            [
                "L'app chiede a GitHub il numero dell'ultima versione pubblicata e lo confronta con il suo. Non manda dati su di te o sul PC. Se ne trova una nuova te la propone: la installi solo con il tuo sì.",
                "The app asks GitHub for the number of the latest version and compares it with its own. It sends nothing about you or the PC. If there is a new one it offers it: it is installed only with your yes.",
            ],
        ),
    ];
    let of_texts: &[(Both, Both)] = &[
        (
            settings::ACCENT,
            [
                "Vale per pulsanti, icone, interruttori e luci. Se un colore si legge male sul tema scelto, l'app usa il rosso e te lo dice. Il nome AFLA TWEAKS, gli errori e i livelli di rischio tengono i loro colori.",
                "It applies to buttons, icons, switches and lights. If a color reads badly on the chosen theme, the app uses red and tells you. The AFLA TWEAKS name, errors and risk levels keep their own colors.",
            ],
        ),
        (
            settings::DENSITY,
            [
                "Riduce l'altezza delle righe e i margini dei riquadri in tutta l'app. Vedi più voci senza scorrere, ma i bersagli per il mouse sono più piccoli. La dimensione del testo non cambia.",
                "Reduces row height and panel margins all over the app. You see more entries without scrolling, but targets for the mouse are smaller. The text size doesn't change.",
            ],
        ),
        (
            settings::START_PAGE,
            [
                "Con Home vedi sempre il riepilogo. Con l'ultima usata l'app riparte da dove eri, comodo se apri sempre la stessa pagina.",
                "With Home you always see the summary. With the last one used the app starts where you were, handy if you always open the same page.",
            ],
        ),
        (
            settings::CONFIRM_CLOSE,
            [
                "Interrompere un'installazione o una riparazione può lasciarla a metà. Con l'avviso acceso l'app dice cosa sta facendo e ti fa scegliere se aspettare o chiudere lo stesso.",
                "Stopping an installation or a repair can leave it half done. With the warning on, the app says what it is doing and lets you choose between waiting and closing anyway.",
            ],
        ),
        (
            settings::NOTIFY_WINDOWS,
            [
                "Gli avvisi compaiono nell'angolo dello schermo e nel centro notifiche di Windows. Se li spegni, li trovi comunque nella campanella dell'app. Rispettano la modalità Non disturbare di Windows.",
                "Notices show in the corner of the screen and in Windows' notification center. If you turn them off, you still find them in the app's bell. They follow Windows' Do not disturb mode.",
            ],
        ),
        (
            settings::NOTIFY_SOUND,
            [
                "È il suono scelto in Windows per le notifiche, con il volume di sistema. Spento, l'avviso compare in silenzio.",
                "It is the sound chosen in Windows for notifications, at the system volume. Off, the notice shows silently.",
            ],
        ),
        (
            settings::DESKTOP_LINK,
            [
                "Mette sul desktop un'icona che apre l'app installata. La puoi cancellare quando vuoi, come ogni collegamento: l'app resta installata.",
                "Puts an icon on the desktop that opens the installed app. You can delete it any time, like any shortcut: the app stays installed.",
            ],
        ),
        (
            settings::UNIT,
            [
                "Cambia tutte le temperature mostrate: monitor, grafici e avvisi. I file CSV restano in gradi Celsius, così si possono confrontare tra loro.",
                "Changes every temperature shown: monitor, charts and notices. CSV files stay in degrees Celsius, so they can be compared with each other.",
            ],
        ),
        (
            monitor::CORE_TEMPS,
            [
                "Windows dà ai programmi solo una temperatura generale. Per leggere ogni core serve un driver: l'app usa PawnIO, firmato e aperto, e lo installa solo dopo il tuo sì. Quando spegni la voce non lo usa più. Alcuni antivirus possono segnalare i driver che leggono i sensori.",
                "Windows gives programs only a general temperature. Reading each core needs a driver: the app uses PawnIO, signed and open, and installs it only after your yes. When you turn this off it no longer uses it. Some antivirus programs may flag drivers that read sensors.",
            ],
        ),
        (
            settings::LOG_KEEP,
            [
                "Nella pagina Registro c'è ogni cosa fatta dall'app, con ora ed esito. Resta solo su questo PC. Tenerlo a lungo aiuta a capire quando è cambiato qualcosa; pesa pochissimo.",
                "The Log page lists everything the app did, with time and outcome. It stays only on this PC. Keeping it long helps to find out when something changed; it weighs next to nothing.",
            ],
        ),
        (
            settings::DELETE,
            [
                "Spariscono impostazioni, copie salvate, profilo, notifiche e registro, poi l'app si chiude e riparte come nuova. Restano i backup e i valori originali di Windows, che servono per annullare i tweak ancora attivi.",
                "Settings, saved copies, profile, notifications and log go away, then the app closes and starts as new. Backups and Windows' original values stay: they are needed to undo the tweaks still on.",
            ],
        ),
        (
            settings::CLEAN_ON,
            [
                "Un'attività di Windows avvia la pulizia all'ora scelta e poi si chiude: non serve tenere l'app aperta. Cancella solo le voci spuntate qui sotto e mai le cartelle dell'elenco da non toccare. Alla fine ti dice quanto spazio ha liberato.",
                "A Windows task starts the cleanup at the chosen time and then ends: the app needn't stay open. It deletes only the items ticked below and never the folders of the list to leave alone. At the end it tells you how much space it freed.",
            ],
        ),
        (
            settings::CLEAN_WHEN,
            [
                "Ogni settimana va bene per la maggior parte dei PC. Ogni giorno serve solo se il disco è quasi pieno: svuotare spesso le cache può rallentare un po' i programmi, che devono ricrearle.",
                "Every week suits most PCs. Every day helps only when the disk is almost full: emptying caches often can slow programs a little, since they have to make them again.",
            ],
        ),
        (
            settings::CLEAN_DAY,
            [
                "Il giorno in cui parte la pulizia. Scegline uno in cui il PC di solito è acceso.",
                "The day the cleanup starts. Pick one when the PC is usually on.",
            ],
        ),
        (
            settings::CLEAN_TIME,
            [
                "Meglio un'ora in cui non stai giocando o lavorando. Se il PC è spento o in sospensione, la pulizia parte appena torna attivo.",
                "Better a time when you aren't playing or working. If the PC is off or asleep, the cleanup starts as soon as it is back.",
            ],
        ),
        (
            settings::CLEAN_WHAT,
            [
                "Queste scelte valgono solo per la pulizia automatica: quelle della pagina restano le tue. I file temporanei delle ultime 24 ore e quelli in uso non si toccano.",
                "These choices apply only to the automatic cleanup: those of the page stay yours. Temporary files of the last 24 hours and files in use aren't touched.",
            ],
        ),
        (
            downloads::UPDATES_ROW,
            [
                "L'app può cercare versioni nuove dei programmi a orari fissi e avvisarti, oppure installarle da sola. Puoi escludere i programmi che vuoi aggiornare a mano. Usa WinGet di Microsoft.",
                "The app can look for new versions of your programs at set times and tell you, or install them by itself. You can leave out programs you prefer to update by hand. It uses Microsoft's WinGet.",
            ],
        ),
        (
            downloads::ICONS_ROW,
            [
                "Rende più facile riconoscere i programmi negli elenchi. Google riceve l'indirizzo del sito del programma e, come per ogni visita, il tuo indirizzo IP. Spenta, al posto delle icone c'è un simbolo generico.",
                "Makes programs easier to recognize in the lists. Google receives the address of the program's site and, as with any visit, your IP address. Off, a generic symbol takes the place of the icons.",
            ],
        ),
        (
            downloads::TERMS_ROW,
            [
                "Sono le condizioni di Microsoft per il suo catalogo di programmi. Servono per installare: l'app te le fa leggere e le accetta solo dopo il tuo sì.",
                "Microsoft's terms for its catalog of programs. They are needed to install: the app lets you read them and accepts them only after your yes.",
            ],
        ),
        (
            transfer::IN_APP,
            [
                "La copia resta tra i dati dell'app su questo PC e compare in Importa. Così torni a queste scelte con un clic, anche se sposti o cancelli il file.",
                "The copy stays among the app's data on this PC and shows under Import. So you go back to these choices with a click, even if you move or delete the file.",
            ],
        ),
    ];
    let of_notify: [Both; 6] = [
        [
            "Ti dice quando esce una versione nuova di AFLA TWEAKS e, se lo hai scelto, quando è pronta da installare.",
            "Tells you when a new version of AFLA TWEAKS is out and, if you chose so, when it is ready to install.",
        ],
        [
            "Riguarda i programmi installati con WinGet: aggiornamenti trovati, installati o non riusciti.",
            "About the programs installed with WinGet: updates found, installed or failed.",
        ],
        [
            "Avvisa quando un disco ha poco spazio libero. Sotto quella soglia Windows può rallentare e gli aggiornamenti possono non riuscire.",
            "Warns when a disk has little free space. Below that level Windows can slow down and updates can fail.",
        ],
        [
            "Avvisa dopo alcuni minuti sopra 87 gradi per la scheda video e 90 per il processore. Il processore si legge solo in modalità Pro, con le temperature dei core accese in Monitor live.",
            "Warns after some minutes above 87 degrees for the graphics card and 90 for the processor. The processor is read only in Pro mode, with the core temperatures turned on in Live monitor.",
        ],
        [
            "Dice quando un backup è stato fatto o non è riuscito, così sai di poter tornare indietro.",
            "Says when a backup was made or failed, so you know you can go back.",
        ],
        [
            "Alla fine della pulizia automatica dice quanto spazio ha liberato e se qualcosa è rimasto.",
            "At the end of the automatic cleanup it says how much space was freed and whether something was left.",
        ],
    ];
    of_tr
        .into_iter()
        .find(|(name, _)| *name == title)
        .map(|(_, text)| text)
        .or_else(|| {
            of_texts
                .iter()
                .find(|(name, _)| name[at] == title)
                .map(|(_, text)| *text)
        })
        .or_else(|| {
            settings::NOTIFY_ROWS
                .iter()
                .zip(of_notify)
                .find(|([name, _], _)| name[at] == title)
                .map(|(_, text)| text)
        })
        .map(|text| text[at])
}

/// Whether Ctrl+Z puts this option back: not what starts something, nor what
/// Windows or a schedule keeps.
pub fn undoes(title: &str, tr: &'static Tr) -> bool {
    let at = tr.at();
    ![
        tr.reset,
        tr.whats_new_row,
        tr.startup_on,
        tr.startup_background,
        tr.update_search,
        settings::DELETE[at],
        settings::DESKTOP_LINK[at],
        monitor::CORE_TEMPS[at],
        settings::CLEAN_ON[at],
        settings::CLEAN_WHEN[at],
        settings::CLEAN_DAY[at],
        settings::CLEAN_TIME[at],
        settings::CLEAN_WHAT[at],
        downloads::UPDATES_ROW[at],
        downloads::TERMS_ROW[at],
        transfer::IN_APP[at],
    ]
    .contains(&title)
}

pub const NOW: Both = ["Adesso", "Now"];
pub const ON: Both = ["Acceso", "On"];
pub const OFF: Both = ["Spento", "Off"];
pub const SUGGESTED: Both = ["Consigliato", "Suggested"];
pub const UNDO_LOOK: Both = [
    "\"Rimetti com'era\", in alto nel riquadro: tornano i valori di prima dell'app.",
    "\"Put it back\", at the top of the panel: the values from before the app return.",
];
pub const UNDO_TWEAK: Both = [
    "Da qui o dalla pagina Tweak: è la stessa ottimizzazione.",
    "Here or on the Tweaks page: it is the same optimization.",
];

pub const BIN_LAST: Both = [
    "I file cancellati dalla pulizia non si recuperano.",
    "Files deleted by the cleanup can't be recovered.",
];
pub const KNOW: Both = ["Da sapere", "Good to know"];

/// What a cleanup item is about, in full.
pub fn cleanup(item: CleanupItem) -> Both {
    match item {
        CleanupItem::UserTemp => [
            "I programmi creano qui file di lavoro e spesso non li tolgono. Cancellarli non tocca documenti né impostazioni. Se un'installazione è a metà, finiscila prima. I file in uso restano e si tolgono la volta dopo.",
            "Programs make working files here and often leave them behind. Deleting them doesn't touch documents or settings. If an installation is half done, finish it first. Files in use stay and go the next time.",
        ],
        CleanupItem::Thumbnails => [
            "È utile quando le anteprime sono sbagliate o vuote. La prima volta che apri una cartella con molte foto ci vuole un po' di più, poi torna veloce.",
            "Useful when thumbnails are wrong or blank. The first time you open a folder with many photos takes a little longer, then it is quick again.",
        ],
        CleanupItem::RecycleBin => [
            "Prima di spuntarla guarda cosa c'è nel Cestino: dopo la pulizia né l'app né Windows possono riavere quei file.",
            "Look at what is in the Recycle Bin before ticking it: after the cleanup neither the app nor Windows can bring those files back.",
        ],
        CleanupItem::RecentFiles => [
            "Serve alla privacy, non allo spazio: chi usa il PC dopo di te non vede cosa hai aperto. I file restano dove sono; perdi solo le scorciatoie per ritrovarli.",
            "It is about privacy, not space: whoever uses the PC after you doesn't see what you opened. The files stay where they are; you lose only the shortcuts to find them.",
        ],
        CleanupItem::ActivityHistory => [
            "Windows annota programmi e documenti usati per proporteli di nuovo. Cancellare lo storico non spegne la funzione: per quello c'è il tweak dedicato.",
            "Windows notes the programs and documents you used to suggest them again. Deleting the history doesn't turn the feature off: there is a tweak for that.",
        ],
        CleanupItem::UserErrorReports => [
            "Se un programma si blocca spesso e stai chiedendo aiuto, tienile: possono servire a chi lo ripara. Altrimenti occupano solo spazio.",
            "If a program crashes often and you are asking for help, keep them: they may help whoever fixes it. Otherwise they only take room.",
        ],
        CleanupItem::ShaderCache => [
            "Conviene solo se un gioco mostra difetti grafici o dopo aver cambiato scheda video. Per il resto è meglio lasciarla: i giochi la riempiono di nuovo e intanto vanno meno fluidi.",
            "Worth it only if a game shows graphic glitches or after changing the graphics card. Otherwise leave it: games fill it again and run less smoothly meanwhile.",
        ],
        CleanupItem::WindowsTemp => [
            "È la cartella temporanea dei servizi di Windows e dei programmi di installazione. Serve l'amministratore. I file in uso restano.",
            "The temporary folder of Windows' services and of setup programs. It needs an administrator. Files in use stay.",
        ],
        CleanupItem::UpdateCache => [
            "Può liberare diversi GB dopo un aggiornamento grosso, o sbloccare un aggiornamento che non riesce. Se ce n'è uno in attesa, Windows lo scarica di nuovo.",
            "It can free several GB after a big update, or unblock an update that keeps failing. If one is waiting, Windows downloads it again.",
        ],
        CleanupItem::DeliveryCache => [
            "Windows può passare gli aggiornamenti già scaricati agli altri PC della rete per risparmiare Internet. Svuotarla libera spazio subito; si riempie di nuovo col prossimo aggiornamento.",
            "Windows can pass updates it already downloaded to other PCs on the network to save Internet traffic. Emptying it frees space at once; it fills again with the next update.",
        ],
        CleanupItem::ErrorReports => [
            "Come quelle del tuo account, ma raccolte per tutto il PC, compresi i servizi di Windows. Serve l'amministratore.",
            "Like those of your account, but gathered for the whole PC, Windows' services included. It needs an administrator.",
        ],
        CleanupItem::DnsCache => [
            "Windows ricorda per un po' a quale indirizzo sta ogni sito. Se un sito ha cambiato indirizzo o hai cambiato DNS, svuotarla fa cercare di nuovo quello giusto.",
            "Windows remembers for a while which address each site has. If a site moved or you changed DNS, emptying it makes Windows look for the right one again.",
        ],
    }
}

/// The parts of Personalization that aren't switches, by title.
pub fn look_part(title: Both) -> Option<Both> {
    let parts: [(Both, Both); 5] = [
        (
            personalize::BACKGROUND,
            [
                "Ogni schermo può avere la sua immagine. L'app non copia né modifica il file: dice a Windows dove si trova, quindi se lo sposti o lo cancelli dovrai sceglierne un altro. Togli lascia solo il colore.",
                "Each screen can have its own picture. The app doesn't copy or change the file: it tells Windows where it is, so if you move or delete it you will need another. Remove leaves only the color.",
            ],
        ),
        (
            personalize::FIT,
            [
                "Riempi copre tutto e può tagliare i bordi. Adatta mostra l'immagine intera e può lasciare bande di colore. Estendi la deforma per coprire lo schermo. Affianca la ripete. Centra la mette in mezzo alla sua misura. Su più schermi ne stende una sola su tutti.",
                "Fill covers everything and may cut the edges. Fit shows the whole picture and may leave bands of color. Stretch distorts it to cover the screen. Tile repeats it. Center puts it in the middle at its own size. Span lays a single one across all screens.",
            ],
        ),
        (
            personalize::BEHIND,
            [
                "Si vede ai lati quando l'immagine non copre lo schermo, e al posto dell'immagine se la togli. Un colore scuro stanca meno e, sugli schermi OLED, il nero consuma meno.",
                "It shows at the sides when the picture doesn't cover the screen, and in place of the picture if you remove it. A dark color is easier on the eyes and, on OLED screens, black uses less power.",
            ],
        ),
        (
            personalize::SELECTION,
            [
                "L'interno è il colore del velo e del testo selezionato, il bordo è il contorno e il colore di alcuni link. Un colore di media intensità funziona meglio: se è troppo chiaro, il testo bianco selezionato non si legge.",
                "The inside is the color of the veil and of selected text, the border is the outline and the color of some links. A medium color works best: if it is too light, selected white text can't be read.",
            ],
        ),
        (
            personalize::SCREENS,
            [
                "La posizione dice da che lato il mouse passa da uno schermo all'altro: mettili come stanno sulla scrivania. Una risoluzione più bassa ingrandisce tutto ma è meno nitida. Verticale serve se hai girato davvero lo schermo. Se dopo Applica lo schermo resta nero non fare nulla: dopo 15 secondi torna com'era.",
                "The position says on which side the mouse goes from one screen to another: place them as they stand on your desk. A lower resolution makes everything bigger but less sharp. Portrait is for a screen you really turned. If the screen stays black after Apply do nothing: after 15 seconds it goes back.",
            ],
        ),
    ];
    parts
        .into_iter()
        .find(|(name, _)| *name == title)
        .map(|(_, text)| text)
}

/// What a switch or a choice of Personalization does, in full.
pub fn look(key: &str) -> Option<Both> {
    Some(match key {
        "dark_apps" => [
            "Vale per Esplora file, Impostazioni e per i programmi che seguono Windows. Di sera stanca meno la vista. Alcuni programmi hanno una scelta propria e non cambiano; altri vanno riaperti.",
            "It covers File Explorer, Settings and the programs that follow Windows. In the evening it is easier on the eyes. Some programs have their own choice and don't change; others need to be reopened.",
        ],
        "dark_windows" => [
            "Cambia le parti di Windows sempre in vista: barra, menu Start, notifiche e pannelli rapidi. È separato dalle app, quindi puoi avere la barra scura e i programmi chiari.",
            "It changes the parts of Windows always in view: taskbar, Start menu, notifications and quick panels. It is separate from apps, so you can have a dark taskbar and light programs.",
        ],
        "transparency" => [
            "È un effetto della scheda grafica: su un PC recente non pesa, su uno vecchio o con la batteria scarica spegnerlo aiuta un po'. Spento, i pannelli hanno un colore pieno e si leggono meglio.",
            "It is drawn by the graphics card: on a recent PC it costs nothing, on an old one or on a low battery turning it off helps a little. Off, panels have a solid color and read better.",
        ],
        "accent_taskbar" => [
            "Usa il colore principale di Windows, quello scelto in Personalizzazione › Colori, per Start, barra e centro notifiche. Con Windows chiaro il colore non si vede: è una regola di Windows.",
            "It uses Windows' accent color, the one chosen in Personalization › Colors, for Start, taskbar and notification center. With light Windows the color doesn't show: that is Windows' rule.",
        ],
        "accent_titles" => [
            "La finestra che stai usando prende il colore principale di Windows su barra del titolo e bordo, così la riconosci tra tante. I programmi che disegnano la propria barra, come i browser, non cambiano.",
            "The window in use takes Windows' accent color on its title bar and border, so you spot it among many. Programs that draw their own bar, such as browsers, don't change.",
        ],
        "taskbar_center" => [
            "Al centro è come esce Windows 11. A sinistra il pulsante Start resta sempre nello stesso angolo, come in Windows 10, qualunque sia il numero di programmi aperti.",
            "In the center is how Windows 11 comes. On the left the Start button always stays in the same corner, as in Windows 10, however many programs are open.",
        ],
        "task_view" => [
            "Toglierlo lascia posto agli altri pulsanti. La funzione resta: Windows + Tab apre la stessa schermata con finestre e desktop virtuali.",
            "Removing it leaves room for the other buttons. The feature stays: Windows + Tab opens the same screen with windows and virtual desktops.",
        ],
        "seconds" => [
            "Windows aggiorna l'orologio ogni secondo invece che ogni minuto. Consuma pochissimo in più, ma su un portatile a batteria Microsoft consiglia di lasciarlo spento.",
            "Windows refreshes the clock every second instead of every minute. It uses very little more, but on a laptop on battery Microsoft suggests leaving it off.",
        ],
        "taskbar_search" => [
            "La casella occupa più spazio ma si usa con un clic. L'icona è più discreta. Nascosta, la ricerca funziona lo stesso: apri Start e comincia a scrivere.",
            "The box takes more room but is one click away. The icon is more discreet. Hidden, search still works: open Start and begin typing.",
        ],
        "taskbar_buttons" => [
            "Con Sempre c'è una sola icona per programma e le finestre si scelgono dalle miniature. Quando è piena le unisce solo se manca lo spazio. Mai mostra un pulsante col nome per ogni finestra: comodo con molti documenti aperti.",
            "With Always there is one icon per program and you pick windows from the thumbnails. When it is full combines them only when room runs out. Never shows a named button for each window: handy with many documents open.",
        ],
        "taskbar_screens" => [
            "Con Tutti ogni schermo ha la sua barra, così non devi tornare al principale per cambiare programma. Con Solo il principale gli altri schermi restano liberi, utile per film e giochi. Con un solo schermo non cambia nulla.",
            "With All every screen has its own taskbar, so you needn't go back to the main one to change program. With Only the main one the others stay clear, useful for films and games. With a single screen nothing changes.",
        ],
        "taskbar_windows" => [
            "Tutte le barre mostra ogni finestra ovunque. Schermo della finestra tiene ogni barra in ordine: ci trovi solo ciò che è aperto lì. Conta quando la barra è su più schermi.",
            "All taskbars shows every window everywhere. The window's screen keeps each taskbar tidy: you find there only what is open on it. It matters when the taskbar is on more screens.",
        ],
        "taskbar_other_buttons" => [
            "Puoi tenere la barra principale compatta e mostrare i nomi sugli altri schermi, o il contrario. Conta quando la barra è su più schermi.",
            "You can keep the main taskbar compact and show names on the other screens, or the other way round. It matters when the taskbar is on more screens.",
        ],
        "start_layout" => [
            "Decide quanto spazio danno le due parti di Start. Più app aggiunte mostra una riga in più di icone fissate; Più consigli lascia posto a file e programmi recenti.",
            "It decides how much room the two parts of Start get. More pins shows an extra row of pinned icons; More recommendations leaves room for recent files and programs.",
        ],
        "taskbar_hides" => [
            "La barra sparisce e lascia tutto lo schermo ai programmi. Torna quando porti il mouse sul bordo, premi il tasto Windows o un programma chiede attenzione. Aiuta anche gli schermi OLED: un'immagine ferma per ore può lasciare il segno.",
            "The taskbar goes away and leaves the whole screen to programs. It comes back when the mouse reaches the edge, when you press the Windows key or when a program asks for attention. It also helps OLED screens: a picture still for hours can leave a mark.",
        ],
        "taskbar_badges" => [
            "È il numerino sopra l'icona di posta e chat. Spento non perdi i messaggi: vedi solo quanti sono quando apri il programma. Aiuta chi si distrae facilmente.",
            "The small number on top of mail and chat icons. Off you don't lose messages: you only see how many there are when you open the program. It helps if you are easily distracted.",
        ],
        "taskbar_flashing" => [
            "L'icona diventa rossa o lampeggia quando un programma aspetta una risposta. Spento, potresti non accorgerti di una finestra che chiede conferma dietro le altre.",
            "The icon turns red or flashes when a program waits for an answer. Off, you may miss a window asking for confirmation behind the others.",
        ],
        "taskbar_end_task" => [
            "Aggiunge Termina attività al menu del tasto destro sulle icone della barra. Chiude subito un programma bloccato senza passare da Gestione attività. Non chiede di salvare: usalo solo se il programma non risponde.",
            "It adds End task to the right-click menu of taskbar icons. It closes a stuck program at once without Task Manager. It doesn't ask to save: use it only when the program doesn't respond.",
        ],
        "start_all_pins" => [
            "Start si apre con tutte le app che hai fissato, senza dover premere Mostra tutto. Funziona solo col menu Start più recente, che Microsoft distribuisce un po' alla volta; negli altri non cambia nulla.",
            "Start opens with every app you pinned, without having to press Show all. It works only with the newest Start menu, which Microsoft rolls out gradually; in the others nothing changes.",
        ],
        "start_new_apps" => [
            "Ti aiuta a trovare ciò che hai appena installato. Se condividi lo schermo o vuoi un menu Start più pulito puoi spegnerlo: i programmi restano nell'elenco di tutte le app.",
            "It helps you find what you have just installed. If you share your screen or want a cleaner Start menu you can turn it off: programs stay in the list of all apps.",
        ],
        "start_recent_files" => [
            "Windows ricorda gli ultimi file aperti per ritrovarli in fretta. Spento, chi usa il tuo PC non vede su cosa hai lavorato, ma anche tu perdi queste scorciatoie. I file non si toccano.",
            "Windows remembers the last files you opened so you find them quickly. Off, whoever uses your PC doesn't see what you worked on, but you lose these shortcuts too. The files aren't touched.",
        ],
        "extensions" => [
            "L'estensione dice cos'è davvero un file. Un allegato chiamato fattura.pdf.exe sembra un documento se Windows nasconde la parte finale, ma è un programma. Attenzione quando rinomini: se cambi l'estensione il file può non aprirsi più.",
            "The extension says what a file really is. An attachment called invoice.pdf.exe looks like a document if Windows hides the last part, but it is a program. Take care when renaming: if you change the extension the file may not open any more.",
        ],
        "hidden_files" => [
            "Serve per raggiungere cartelle come AppData, dove i programmi tengono impostazioni e salvataggi. I file nascosti si vedono sbiaditi. Non cancellarli se non sai a cosa servono.",
            "You need it to reach folders like AppData, where programs keep settings and saves. Hidden files look faded. Don't delete them if you don't know what they are for.",
        ],
        "system_files" => [
            "Sono i file da cui dipende l'avvio di Windows. Vederli serve solo a chi ripara il PC e sa cosa cerca. Tenerli nascosti evita di cancellarne uno per sbaglio.",
            "These are the files Windows needs to start. Seeing them helps only those who repair the PC and know what to look for. Keeping them hidden avoids deleting one by mistake.",
        ],
        "check_boxes" => [
            "La casella compare vuota su ogni voce e si riempie su quelle scelte. È comoda col touch o se non vuoi tenere premuto Ctrl. Il modo di sempre, con Ctrl e Maiusc, continua a funzionare.",
            "The box shows empty on each entry and fills on the chosen ones. It is handy with touch or if you don't want to hold Ctrl. The usual way, with Ctrl and Shift, keeps working.",
        ],
        "compact" => [
            "Toglie lo spazio pensato per le dita, così vedi più file senza scorrere, come in Windows 10. Su uno schermo touch le righe diventano più difficili da toccare.",
            "It removes the space meant for fingers, so you see more files without scrolling, as in Windows 10. On a touch screen rows become harder to tap.",
        ],
        "this_pc" => [
            "Questo PC mostra subito dischi e spazio libero. La pagina Home mostra invece i file recenti e le cartelle preferite. Cambia solo la prima schermata: le altre restano nella colonna a sinistra.",
            "This PC shows drives and free space at once. The Home page shows recent files and favorite folders instead. Only the first screen changes: the others stay in the left column.",
        ],
        "status_bar" => [
            "È la riga in fondo a Esplora file: dice quanti elementi ci sono, quanti ne hai scelti e il loro peso. Spenta, guadagni una riga di spazio.",
            "The line at the bottom of File Explorer: it says how many items there are, how many you picked and their size. Off, you gain a line of room.",
        ],
        "shortcut_arrow" => [
            "La freccia distingue un collegamento dal file vero: cancellare il primo è innocuo, cancellare il secondo no. Toglierla è solo una questione di gusto. La modifica riguarda tutti gli utenti del PC, quindi serve l'amministratore.",
            "The arrow tells a shortcut from the real file: deleting the first is harmless, deleting the second isn't. Removing it is only a matter of taste. The change affects every user of the PC, so it needs an administrator.",
        ],
        "controls" => [
            "Riguarda i movimenti dentro le finestre: pulsanti che sfumano, pannelli che si aprono. Spento, Windows e molti siti mostrano tutto subito: utile se il movimento ti dà fastidio.",
            "It is about movement inside windows: buttons that fade, panels that open. Off, Windows and many websites show everything at once: useful if movement bothers you.",
        ],
        "minimize" => [
            "Il movimento fa capire dove finisce la finestra. Spento, le finestre compaiono e spariscono di colpo e il PC sembra più rapido, soprattutto se è vecchio.",
            "The movement shows where the window goes. Off, windows appear and vanish at once and the PC feels quicker, mostly if it is old.",
        ],
        "taskbar" => [
            "Riguarda solo la barra: icone che scorrono e miniature che si aprono. Spento, tutto cambia subito. Il guadagno è di sensazione, non di potenza.",
            "It concerns only the taskbar: icons that slide and thumbnails that open. Off, everything changes at once. What you gain is feel, not power.",
        ],
        "peek" => [
            "Fermando il mouse nell'angolo in basso a destra le finestre diventano trasparenti e vedi il desktop. Il clic nello stesso punto continua a ridurle tutte anche se questo è spento.",
            "Resting the mouse in the bottom right corner makes windows transparent so you see the desktop. A click there still minimizes them all, even with this off.",
        ],
        "menus" => [
            "Riguarda i menu classici, come quelli del tasto destro nei programmi meno recenti. Spento, si aprono all'istante.",
            "It concerns classic menus, like the right-click ones in older programs. Off, they open instantly.",
        ],
        "tooltips" => [
            "Sono i piccoli testi che compaiono lasciando il mouse fermo su un pulsante. Spento, compaiono di colpo; il tempo di attesa non cambia.",
            "These are the small texts that show when the mouse rests on a button. Off, they appear at once; the waiting time doesn't change.",
        ],
        "selection_fade" => [
            "Dopo il clic la voce resta visibile per un attimo e sfuma, così sei sicuro di cosa hai scelto. Spento, il menu sparisce subito.",
            "After the click the item stays visible for a moment and fades, so you are sure what you chose. Off, the menu vanishes at once.",
        ],
        "saved_previews" => [
            "Windows salva su disco le miniature che vedi passando sulle icone della barra, per mostrarle più in fretta. Spento, risparmi un po' di disco e su questo PC non restano immagini delle tue finestre.",
            "Windows saves to disk the thumbnails you see over taskbar icons, to show them sooner. Off, you save a little disk and no pictures of your windows stay on this PC.",
        ],
        "pointer_shadow" => [
            "Aiuta a ritrovare la freccia su sfondi chiari. Non incide sulle prestazioni e non cambia la forma del puntatore.",
            "It helps to find the arrow on light backgrounds. It has no effect on performance and doesn't change the pointer's shape.",
        ],
        "window_shadows" => [
            "Con più finestre sovrapposte l'ombra fa capire quale sta davanti. Spento, il disegno è più piatto e la scheda grafica lavora un po' meno.",
            "With several overlapping windows the shadow shows which one is in front. Off, the look is flatter and the graphics card works a little less.",
        ],
        "thumbnails" => [
            "Con le anteprime riconosci una foto senza aprirla. Spento, ogni file mostra solo l'icona del suo tipo: le cartelle con migliaia di immagini si aprono prima, ma trovare quella giusta è più difficile.",
            "With thumbnails you recognize a photo without opening it. Off, each file shows only the icon of its type: folders with thousands of pictures open sooner, but finding the right one is harder.",
        ],
        "translucent_selection" => [
            "Acceso, il riquadro è un velo di colore. Spento, resta solo un contorno tratteggiato come nelle versioni vecchie di Windows. Se hai scelto un colore per il rettangolo, tienilo acceso.",
            "On, the box is a veil of color. Off, only a dotted outline is left, as in old versions of Windows. If you chose a color for the rectangle, keep it on.",
        ],
        "dragging" => [
            "Vedere il contenuto aiuta a mettere la finestra al posto giusto. Spento, si muove solo un contorno e la finestra arriva quando lasci il tasto: serviva sui PC molto vecchi.",
            "Seeing the content helps to put the window in the right place. Off, only an outline moves and the window follows when you release the button: it was useful on very old PCs.",
        ],
        "combo_boxes" => [
            "Sono le caselle con la freccia che aprono un elenco di scelte. Spento, l'elenco compare intero subito.",
            "These are the boxes with an arrow that open a list of choices. Off, the whole list appears at once.",
        ],
        "font_smoothing" => [
            "È la voce che si nota di più: senza, i testi di molti programmi diventano spigolosi e stancano la vista. Conviene lasciarla accesa anche su un PC lento, perché non costa quasi nulla.",
            "The one you notice most: without it, texts in many programs become jagged and tire the eyes. Better kept on even on a slow PC, since it costs almost nothing.",
        ],
        "list_boxes" => [
            "Riguarda gli elenchi dei programmi classici. Spento, saltano di riga in riga. Non cambia lo scorrimento di browser ed Esplora file.",
            "It concerns the lists of classic programs. Off, they jump from line to line. Scrolling in browsers and File Explorer doesn't change.",
        ],
        "label_shadows" => [
            "Il testo sotto le icone è bianco: su una foto chiara l'ombra lo stacca dallo sfondo. Spento, con uno sfondo scuro non noti differenze.",
            "The text under icons is white: on a light photo the shadow lifts it off the background. Off, with a dark background you see no difference.",
        ],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::more;
    use crate::i18n::{EN, IT};

    #[test]
    fn everything_in_personalization_opens() {
        for switch in afla_core::look::all() {
            assert!(super::look(switch.key).is_some(), "{}", switch.key);
        }
    }

    #[test]
    fn a_title_finds_its_text_in_its_own_language() {
        for tr in [&IT, &EN] {
            assert!(more(tr.font, tr).is_some_and(|text| text.len() > 80));
            assert_eq!(more("no such option", tr), None);
        }
        assert_ne!(more(IT.reset, &IT), more(EN.reset, &EN));
    }
}
