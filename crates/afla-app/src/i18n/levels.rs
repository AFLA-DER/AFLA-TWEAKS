//! The same explanations told more simply or more technically
//! (`ExplainLevel`, Settings › Accessibility). Only what explains is here:
//! names, buttons, the legal notice, the consents and the permissions are the
//! same at every level, because they must say everything to everyone.

use super::{EN, IT, Tr};

pub static IT_SIMPLE: Tr = Tr {
    explain_desc: "Ora l'app ti spiega tutto con parole facili.",
    anim_desc: "Quanto si muovono le cose sullo schermo: niente, poco o tutto.",
    smooth_scroll_desc: "Le pagine scorrono in modo morbido quando giri la rotella del mouse.",
    refresh_desc: "Ogni quanto l'app aggiorna i numeri del PC. Più lento, meno fatica per il PC.",
    app_backup_desc: "Una copia delle tue impostazioni dell'app. Se cambi qualcosa e non ti piace, torni indietro.",
    system_backup_desc: "Prima di cambiare una cosa importante di Windows, l'app si segna com'era. Così si può rimettere a posto.",
    text_size_desc: "Rende più grandi o più piccole le scritte e i pulsanti di tutta l'app.",
    shortcut_desc: "I tasti che cambiano l'aspetto del menu. Clicca sui tasti per sceglierne altri.",
    opt_restore_text: "Windows torna com'era prima che l'app cambiasse queste cose.",
    opt_reboot_text: "Salva il tuo lavoro: il PC si spegne e si riaccende. Dopo, le modifiche funzionano.",
    opt_own_code: "Cambia queste impostazioni di Windows:",
    opt_needs_admin: "Per usarla serve la modalità Pro.",
    logs_subtitle: "Il diario dell'app: cosa ha fatto e cosa non è riuscito.",
    pro_admin_lost: "Una parte dell'app si è fermata. Premi Riprova, oppure continua in Base.",
    protection_text: "Windows ora non può salvare un punto a cui tornare. L'app si segna comunque com'era prima. Ottimizzazione:",
    protection_text_many: "Windows ora non può salvare un punto a cui tornare. L'app si segna comunque com'era prima. La scelta vale per tutte queste:",
    install_mode_desc: "Silenziosa: fa tutto da sola. Con installer: ti chiede dove e come installare.",
    welcome_backup_text: "Salva il PC com'è adesso. Se poi qualcosa non ti piace, torni indietro con un clic.",
    backup_offer_text: "Stai per cambiare Windows per la prima volta. Fai prima una copia di com'è adesso: potrai sempre tornarci.",
    downloads_winget_desc: "Qui vedi i programmi che stai scaricando e installando.",
    startup_subtitle: "I programmi che si aprono da soli quando accendi il PC. Meno sono, prima il PC è pronto.",
    cleanup_subtitle: "Toglie file che non servono più. I tuoi documenti e le tue foto non vengono toccati.",
    cleanup_temp_desc: "File di passaggio lasciati dai programmi. Non ti servono.",
    cleanup_thumbs_desc: "Le piccole immagini che vedi nelle cartelle. Windows le rifà da solo.",
    cleanup_bin_desc: "I file che hai già buttato. Dopo non si possono più recuperare.",
    cleanup_recent_desc: "L'elenco delle cose che hai aperto da poco. I file restano al loro posto.",
    cleanup_activity_desc: "Quello che Windows ricorda di ciò che hai fatto sul PC.",
    cleanup_user_reports_desc: "Appunti di Windows sui programmi che si sono bloccati. Non ti servono.",
    cleanup_shaders_desc: "File che aiutano i giochi. Tornano da soli, ma all'inizio i giochi possono andare a scatti.",
    cleanup_update_desc: "Aggiornamenti di Windows già installati: il file non serve più.",
    cleanup_delivery_desc: "Copie di aggiornamenti tenute per altri PC.",
    cleanup_dns_desc: "La rubrica degli indirizzi dei siti. Prova a svuotarla se un sito non si apre.",
    update_daily_desc: "Una volta al giorno l'app guarda se c'è una versione nuova e te lo dice.",
    update_launch_desc: "Quando apri l'app, guarda se c'è una versione nuova e te lo dice.",
    update_manual_desc: "L'app non guarda mai da sola: lo fai tu, in Impostazioni › Info.",
    update_search_desc: "Guarda su Internet se c'è una versione nuova.",
    close_action_desc: "Se resta attiva, trovi l'icona vicino all'orologio: un clic riapre l'app.",
    programs_system_tip: "Altri programmi ne hanno bisogno: meglio non toglierlo.",
    leftovers_text: "Dopo aver tolto un programma, l'app cerca le cose che ha dimenticato sul PC. Quelle con la spunta vengono tolte.",
    uninstall_find_desc: "Cerca le cose lasciate dal programma e te le mostra prima di toglierle.",
    sched_limit_note: "Il limite rallenta anche gli aggiornamenti di Windows. Quando lo spegni torna tutto come prima.",
    welcome_mode_text: "Base è facile e va bene per quasi tutti. Pro mostra di più, per chi se ne intende. Puoi cambiare quando vuoi in Impostazioni › Aspetto.",
    hw_refresh_text: "Risoluzione alta: immagini più nitide. Frequenza alta: movimenti più fluidi.",
    hw_cable_text: "Il cavo del monitor va nella scheda video: sono le prese in basso, sul retro del PC. Nelle altre prese lo schermo va più piano.",
    recovery_intro: "Se Windows non si accende, fai queste prove una alla volta, in quest'ordine:",
    ..IT
};

pub static IT_TECHNICAL: Tr = Tr {
    explain_desc: "Ora l'app dice anche come lavora: chiavi del registro, servizi, comandi e API di Windows.",
    anim_desc: "Spente: nessuna transizione. Minime: solo opacità, senza spostamenti. Tutte: ingressi, indicatori ed effetti, ridisegnati alla frequenza del monitor.",
    smooth_scroll_desc: "Interpola lo scorrimento della rotella fra un fotogramma e l'altro invece di applicare subito lo scarto intero.",
    refresh_desc: "Intervallo di lettura dei contatori di CPU e memoria e dell'elenco dei processi. Un intervallo lungo riduce il tempo CPU dell'app.",
    app_backup_desc: "File JSON con impostazioni e preset in %APPDATA%\\AFLA TWEAKS\\backups. Si esportano e si importano su un altro PC.",
    system_backup_desc: "In Pro, prima di scrivere in HKLM o nei parametri di sistema, i valori originali finiscono nel kit d'emergenza (C:\\AFLA TWEAKS Ripristino: valori.json e ripristina.cmd), e con la prima modifica della giornata si crea un punto di ripristino con SRSetRestorePoint.",
    text_size_desc: "Fattore di scala dell'interfaccia: a 100% 1 rem = 14 px; agisce su testi, spazi e controlli, oltre al DPI di Windows. Ctrl + 0 torna a 100%; Ctrl + e Ctrl - cambiano del 10%.",
    shortcut_desc: "Passa allo stile successivo del menu (completo, solo icone, fluttuante). Vale solo con la finestra attiva, non è una scorciatoia globale. Clicca sui tasti per cambiarli.",
    opt_restore_text: "Riscrive i valori salvati prima della modifica; se un valore non esisteva, lo cancella. Le voci già attive prima dell'app non hanno un valore salvato e restano come sono.",
    opt_reboot_text: "Riavvia con shutdown /r. Le voci in attesa sono già scritte, ma Windows le legge solo all'avvio.",
    opt_own_code: "Questa voce chiama SystemParametersInfo o altre API di Windows, oltre a scrivere nel registro:",
    opt_needs_admin: "Scrive in HKEY_LOCAL_MACHINE: serve il processo residente con token elevato, attivo solo in modalità Pro.",
    logs_subtitle: "Operazioni, notifiche ed errori con ora, categoria e codice di Windows, dal più recente.",
    pro_admin_lost: "Il processo residente elevato non risponde sulla named pipe. Riprova per riavviarlo, o continua in Base.",
    protection_text: "La Protezione sistema è spenta sul volume di Windows, quindi SRSetRestorePoint non può creare un punto. Il kit d'emergenza salva comunque i valori originali in valori.json. Ottimizzazione:",
    protection_text_many: "La Protezione sistema è spenta sul volume di Windows, quindi SRSetRestorePoint non può creare un punto. Il kit d'emergenza salva comunque i valori originali in valori.json. La scelta vale per tutte queste ottimizzazioni:",
    install_mode_desc: "Silenziosa: winget install --silent, con le opzioni predefinite del pacchetto. Con installer: --interactive, con le finestre del programma.",
    welcome_backup_text: "Scrive un file JSON con le impostazioni dell'app e lo stato di ogni ottimizzazione letto da Windows. Si ripristina dalla pagina Backup.",
    backup_offer_text: "È la prima scrittura dell'app su Windows. Il backup Originale registra lo stato di ogni ottimizzazione prima di qualunque modifica e non rientra nella pulizia automatica dei backup.",
    downloads_winget_desc: "La coda di WinGet: avanzamento di download e installazione dei pacchetti avviati dalla pagina Programmi.",
    startup_subtitle: "Chiavi Run (HKCU e HKLM, 64 e 32 bit) e cartelle Esecuzione automatica, tue e di tutti gli account. Si spengono come in Gestione attività, con StartupApproved: la voce non viene cancellata.",
    cleanup_subtitle: "Cache, file temporanei e cronologie. Prima si misura ogni voce, poi si elimina solo quello che scegli. I file in uso vengono saltati.",
    cleanup_temp_desc: "Tutto il contenuto di %TEMP%. I file aperti restano; il programma che li tiene aperti viene trovato con Restart Manager.",
    cleanup_thumbs_desc: "I database thumbcache_*.db in %LOCALAPPDATA%\\Microsoft\\Windows\\Explorer. Esplora file li ricrea.",
    cleanup_bin_desc: "Svuota $Recycle.Bin di ogni unità con SHEmptyRecycleBin. Non si recupera.",
    cleanup_recent_desc: "I collegamenti di %APPDATA%\\Microsoft\\Windows\\Recent e le chiavi RunMRU e TypedPaths. Gli elementi aggiunti restano.",
    cleanup_activity_desc: "I file ActivitiesCache.db di ConnectedDevicesPlatform. Il servizio CDPUserSvc si ferma e riparte solo se era attivo.",
    cleanup_user_reports_desc: "Le code ReportArchive e ReportQueue di Segnalazione errori Windows (WER) del tuo account.",
    cleanup_shaders_desc: "D3DSCache e le cache degli shader del driver. I giochi li ricompilano: per qualche minuto il tempo per fotogramma può essere irregolare.",
    cleanup_update_desc: "C:\\Windows\\SoftwareDistribution\\Download. wuauserv e BITS si fermano e ripartono se erano attivi; DataStore (la cronologia) resta.",
    cleanup_delivery_desc: "La cache di Ottimizzazione recapito, svuotata con il cmdlet Delete-DeliveryOptimizationCache.",
    cleanup_dns_desc: "La cache del resolver DNS, come ipconfig /flushdns. Non libera spazio: serve dopo un cambio di rete o di record DNS.",
    update_daily_desc: "Una richiesta HTTPS all'API delle release di GitHub ogni 24 ore, anche con la sola icona nell'area di notifica. Se il tag è più recente arriva una notifica di Windows.",
    update_launch_desc: "Una richiesta HTTPS all'API delle release di GitHub a ogni apertura della finestra; nessuna mentre l'app è in background.",
    update_manual_desc: "Nessuna richiesta automatica: parte solo con il pulsante in Impostazioni › Info.",
    update_search_desc: "Legge l'ultima release dall'API di GitHub e confronta il tag con la versione installata.",
    close_action_desc: "In background la finestra e la sua memoria video si liberano; resta il processo residente con l'icona nell'area di notifica, che riavvia la finestra.",
    programs_system_tip: "Runtime o componente condiviso: i programmi che lo caricano possono non partire più.",
    leftovers_text: "Dopo la disinstallazione AFLA TWEAKS confronta nome, produttore e cartella con %ProgramFiles%, %APPDATA%, %LOCALAPPDATA%, registro, voci Run, attività pianificate e servizi. Quelli spuntati vengono tolti.",
    uninstall_find_desc: "Cartelle, chiavi del registro, voci Run, attività pianificate e servizi: li vedi uno per uno, con il percorso, prima che vengano tolti.",
    sched_limit_note: "Usa il cmdlet Set-DOMaxForegroundBandwidth di Ottimizzazione recapito, quindi vale anche per Windows Update e Microsoft Store. Serve l'amministratore; spegnendo l'interruttore si annulla con -Reset.",
    welcome_mode_text: "Base nasconde le voci con amministratore e quelle a rischio Medio o Alto. Pro le mostra, con PID, percorsi e codici d'errore, e tiene attivo un processo residente elevato. Si cambia quando vuoi in Impostazioni › Aspetto.",
    hw_refresh_text: "Le modalità esposte dal driver con EnumDisplaySettingsEx. La risoluzione nativa evita il ridimensionamento; una frequenza più alta riduce l'intervallo fra due immagini (16,7 ms a 60 Hz, 6,9 ms a 144 Hz) e la latenza.",
    hw_cable_text: "Su un PC fisso l'uscita della scheda madre è pilotata dalla grafica integrata: i fotogrammi della scheda dedicata vanno copiati, con più latenza e frequenze più basse. Collega il cavo alla scheda video, in basso sul retro.",
    recovery_intro: "In ordine dal meno al più invasivo. I primi passi usano WinRE e non toccano i file; il kit d'emergenza contiene ripristina.cmd, che riscrive i valori originali.",
    ..IT
};

pub static EN_SIMPLE: Tr = Tr {
    explain_desc: "Now the app explains everything in easy words.",
    anim_desc: "How much things move on the screen: not at all, a little or everything.",
    smooth_scroll_desc: "Pages glide when you turn the mouse wheel.",
    refresh_desc: "How often the app updates the PC's numbers. Slower is less work for the PC.",
    app_backup_desc: "A copy of your app settings. If you change something and don't like it, you go back.",
    system_backup_desc: "Before changing something important in Windows, the app notes how it was. So it can be put back.",
    text_size_desc: "Makes the text and buttons of the whole app bigger or smaller.",
    shortcut_desc: "The keys that change how the menu looks. Click the keys to choose others.",
    opt_restore_text: "Windows goes back to how it was before the app changed these things.",
    opt_reboot_text: "Save your work: the PC turns off and on again. After that, the changes work.",
    opt_own_code: "It changes these Windows settings:",
    opt_needs_admin: "You need Pro mode to use it.",
    logs_subtitle: "The app's diary: what it did and what didn't work.",
    pro_admin_lost: "A part of the app stopped. Press Try again, or go on in Base.",
    protection_text: "Windows can't save a point to go back to now. The app still notes how things were. Optimization:",
    protection_text_many: "Windows can't save a point to go back to now. The app still notes how things were. Your choice counts for all of these:",
    install_mode_desc: "Silent: does everything by itself. With installer: asks you where and how to install.",
    welcome_backup_text: "Saves the PC as it is now. If you don't like something later, you go back with one click.",
    backup_offer_text: "You are about to change Windows for the first time. Make a copy of how it is now: you can always go back to it.",
    downloads_winget_desc: "Here you see the programs you are downloading and installing.",
    startup_subtitle: "The programs that open by themselves when you turn on the PC. The fewer they are, the sooner the PC is ready.",
    cleanup_subtitle: "Removes files you no longer need. Your documents and photos are not touched.",
    cleanup_temp_desc: "Passing files left by programs. You don't need them.",
    cleanup_thumbs_desc: "The small pictures you see in folders. Windows makes them again by itself.",
    cleanup_bin_desc: "Files you already threw away. After this you can't get them back.",
    cleanup_recent_desc: "The list of things you opened lately. The files stay where they are.",
    cleanup_activity_desc: "What Windows remembers of what you did on the PC.",
    cleanup_user_reports_desc: "Windows' notes about programs that froze. You don't need them.",
    cleanup_shaders_desc: "Files that help games. They come back by themselves, but games may stutter at first.",
    cleanup_update_desc: "Windows updates already installed: the file is no longer needed.",
    cleanup_delivery_desc: "Copies of updates kept for other PCs.",
    cleanup_dns_desc: "The address book of websites. Try emptying it if a site won't open.",
    update_daily_desc: "Once a day the app looks for a new version and tells you.",
    update_launch_desc: "When you open the app, it looks for a new version and tells you.",
    update_manual_desc: "The app never looks by itself: you do it, in Settings › About.",
    update_search_desc: "Looks on the Internet for a new version.",
    close_action_desc: "If it stays on, its icon is near the clock: one click opens the app again.",
    programs_system_tip: "Other programs need it: better not to remove it.",
    leftovers_text: "After removing a program, the app looks for things it forgot on the PC. The ticked ones are removed.",
    uninstall_find_desc: "Looks for things the program left and shows them to you before removing them.",
    sched_limit_note: "The limit slows down Windows updates too. When you turn it off, everything goes back as before.",
    welcome_mode_text: "Base is easy and right for almost everyone. Pro shows more, for people who know PCs. You can change it any time in Settings › Appearance.",
    hw_refresh_text: "High resolution: sharper pictures. High refresh rate: smoother movement.",
    hw_cable_text: "The monitor's cable goes into the graphics card: the sockets low on the back of the PC. In the other sockets the screen is slower.",
    recovery_intro: "If Windows won't start, try these things one at a time, in this order:",
    ..EN
};

pub static EN_TECHNICAL: Tr = Tr {
    explain_desc: "Now the app also says how it works: registry keys, services, commands and Windows APIs.",
    anim_desc: "Off: no transitions. Minimal: opacity only, no movement. Full: entrances, indicators and effects, redrawn at the monitor's refresh rate.",
    smooth_scroll_desc: "Interpolates wheel scrolling between frames instead of applying the whole step at once.",
    refresh_desc: "Interval for reading the CPU and memory counters and the process list. A long interval lowers the app's CPU time.",
    app_backup_desc: "JSON files with settings and presets in %APPDATA%\\AFLA TWEAKS\\backups. They can be exported and imported on another PC.",
    system_backup_desc: "In Pro, before writing to HKLM or to system parameters, the original values go to the emergency kit (C:\\AFLA TWEAKS Ripristino: valori.json and ripristina.cmd), and the first change of the day creates a restore point with SRSetRestorePoint.",
    text_size_desc: "Interface scale factor: at 100% 1 rem = 14 px; it acts on text, spacing and controls, on top of Windows' DPI. Ctrl + 0 goes back to 100%; Ctrl + and Ctrl - change it by 10%.",
    shortcut_desc: "Moves to the next menu style (full, icons only, floating). It works only while the window is active, it is not a global hotkey. Click the keys to change them.",
    opt_restore_text: "Writes back the values saved before the change; a value that didn't exist is deleted. Items already on before the app have no saved value and stay as they are.",
    opt_reboot_text: "Restarts with shutdown /r. The waiting items are already written, but Windows only reads them at startup.",
    opt_own_code: "This item calls SystemParametersInfo or other Windows APIs, besides writing to the registry:",
    opt_needs_admin: "It writes to HKEY_LOCAL_MACHINE: it needs the resident process with an elevated token, running only in Pro mode.",
    logs_subtitle: "Operations, notifications and errors with time, category and Windows code, newest first.",
    pro_admin_lost: "The elevated resident process isn't answering on the named pipe. Try again to restart it, or go on in Base.",
    protection_text: "System Protection is off on the Windows volume, so SRSetRestorePoint can't create a point. The emergency kit still saves the original values in valori.json. Optimization:",
    protection_text_many: "System Protection is off on the Windows volume, so SRSetRestorePoint can't create a point. The emergency kit still saves the original values in valori.json. Your choice counts for all of these optimizations:",
    install_mode_desc: "Silent: winget install --silent, with the package's default options. With installer: --interactive, with the program's own windows.",
    welcome_backup_text: "Writes a JSON file with the app's settings and the state of every optimization read from Windows. Restore it from the Backup page.",
    backup_offer_text: "This is the app's first write to Windows. The Original backup records the state of every optimization before any change and is left out of the automatic cleanup of backups.",
    downloads_winget_desc: "WinGet's queue: download and install progress of the packages started from the Programs page.",
    startup_subtitle: "Run keys (HKCU and HKLM, 64 and 32 bit) and Startup folders, yours and every account's. They are turned off as Task Manager does, with StartupApproved: the entry is not deleted.",
    cleanup_subtitle: "Caches, temporary files and histories. Each item is measured first, then only what you choose is deleted. Files in use are skipped.",
    cleanup_temp_desc: "Everything in %TEMP%. Open files stay; the program holding them is found with Restart Manager.",
    cleanup_thumbs_desc: "The thumbcache_*.db databases in %LOCALAPPDATA%\\Microsoft\\Windows\\Explorer. File Explorer builds them again.",
    cleanup_bin_desc: "Empties $Recycle.Bin on every drive with SHEmptyRecycleBin. It can't be recovered.",
    cleanup_recent_desc: "The shortcuts in %APPDATA%\\Microsoft\\Windows\\Recent and the RunMRU and TypedPaths keys. Pinned items stay.",
    cleanup_activity_desc: "ConnectedDevicesPlatform's ActivitiesCache.db files. The CDPUserSvc service stops and restarts only if it was running.",
    cleanup_user_reports_desc: "Your account's ReportArchive and ReportQueue folders of Windows Error Reporting (WER).",
    cleanup_shaders_desc: "D3DSCache and the driver's shader caches. Games compile them again: frame times may be uneven for a few minutes.",
    cleanup_update_desc: "C:\\Windows\\SoftwareDistribution\\Download. wuauserv and BITS stop and restart if they were running; DataStore (the history) stays.",
    cleanup_delivery_desc: "The Delivery Optimization cache, emptied with the Delete-DeliveryOptimizationCache cmdlet.",
    cleanup_dns_desc: "The DNS resolver cache, like ipconfig /flushdns. It frees no space: useful after a change of network or DNS records.",
    update_daily_desc: "One HTTPS request to GitHub's releases API every 24 hours, even with only the icon in the notification area. A newer tag gives a Windows notification.",
    update_launch_desc: "One HTTPS request to GitHub's releases API each time the window opens; none while the app is in the background.",
    update_manual_desc: "No automatic requests: only the button in Settings › About sends one.",
    update_search_desc: "Reads the latest release from GitHub's API and compares its tag with the installed version.",
    close_action_desc: "In the background the window and its video memory are freed; the resident process stays with the icon in the notification area and starts the window again.",
    programs_system_tip: "A runtime or shared component: programs that load it may no longer start.",
    leftovers_text: "After uninstalling, AFLA TWEAKS compares name, publisher and folder with %ProgramFiles%, %APPDATA%, %LOCALAPPDATA%, the registry, Run entries, scheduled tasks and services. The ticked ones are removed.",
    uninstall_find_desc: "Folders, registry keys, Run entries, scheduled tasks and services: you see each one, with its path, before it is removed.",
    sched_limit_note: "Uses Delivery Optimization's Set-DOMaxForegroundBandwidth cmdlet, so it also applies to Windows Update and the Microsoft Store. It needs the administrator; turning the switch off undoes it with -Reset.",
    welcome_mode_text: "Base hides administrator items and Medium or High risk ones. Pro shows them, with PIDs, paths and error codes, and keeps an elevated resident process running. You can change it any time in Settings › Appearance.",
    hw_refresh_text: "The modes the driver exposes through EnumDisplaySettingsEx. The native resolution avoids scaling; a higher refresh rate shortens the time between two pictures (16.7 ms at 60 Hz, 6.9 ms at 144 Hz) and the latency.",
    hw_cable_text: "On a desktop PC the motherboard's output is driven by the integrated graphics: the dedicated card's frames must be copied, with more latency and lower refresh rates. Plug the cable into the graphics card, low on the back.",
    recovery_intro: "From the least to the most invasive. The first steps use WinRE and don't touch your files; the emergency kit holds ripristina.cmd, which writes the original values back.",
    ..EN
};

#[cfg(test)]
mod tests {
    use super::*;

    /// (name, simple, normal, technical) of every text above.
    macro_rules! texts {
        ($($field:ident)*) => {
            [(&IT_SIMPLE, &IT, &IT_TECHNICAL), (&EN_SIMPLE, &EN, &EN_TECHNICAL)]
                .map(|(simple, normal, technical)| {
                    [$((stringify!($field), simple.$field, normal.$field, technical.$field)),*]
                })
        };
    }

    #[test]
    fn every_explanation_changes_with_the_level() {
        let languages = texts!(
            explain_desc
            anim_desc smooth_scroll_desc refresh_desc app_backup_desc system_backup_desc
            text_size_desc shortcut_desc opt_restore_text opt_reboot_text opt_own_code
            opt_needs_admin logs_subtitle pro_admin_lost protection_text protection_text_many
            install_mode_desc welcome_backup_text backup_offer_text downloads_winget_desc
            startup_subtitle cleanup_subtitle cleanup_temp_desc cleanup_thumbs_desc
            cleanup_bin_desc cleanup_recent_desc cleanup_activity_desc cleanup_user_reports_desc
            cleanup_shaders_desc cleanup_update_desc cleanup_delivery_desc cleanup_dns_desc
            update_daily_desc update_launch_desc update_manual_desc update_search_desc
            close_action_desc programs_system_tip leftovers_text uninstall_find_desc
            sched_limit_note welcome_mode_text hw_refresh_text hw_cable_text recovery_intro
        );
        for (name, simple, normal, technical) in languages.into_iter().flatten() {
            assert!(
                simple != normal && normal != technical && simple != technical,
                "{name}"
            );
        }
        for (it, en) in languages[0].iter().zip(&languages[1]) {
            assert!(it.1 != en.1 && it.2 != en.2 && it.3 != en.3, "{}", it.0);
        }
    }

    #[test]
    fn what_must_be_said_in_full_is_the_same_at_every_level() {
        for (level, normal) in [
            (&IT_SIMPLE, &IT),
            (&IT_TECHNICAL, &IT),
            (&EN_SIMPLE, &EN),
            (&EN_TECHNICAL, &EN),
        ] {
            assert_eq!(level.inst_legal, normal.inst_legal);
            assert_eq!(level.perm_internet_desc, normal.perm_internet_desc);
            assert_eq!(level.net_programs_base, normal.net_programs_base);
            assert_eq!(level.cleanup_confirm_now, normal.cleanup_confirm_now);
        }
    }
}
