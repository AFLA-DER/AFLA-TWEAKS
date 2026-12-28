//! The optimizations told in easy words (`ExplainLevel::Simple`); the normal
//! ones are in `optimize_page::tweak_text`.

use afla_core::settings::Language;
use afla_core::tweaks::TweakId;

pub fn simple(id: TweakId, language: Language) -> &'static str {
    if let Some(words) = super::more_tweaks::words(id) {
        return words.simple[language as usize];
    }
    let (it, en) = match id {
        TweakId::GameMode => (
            "Quando giochi, il PC pensa prima al gioco.",
            "When you play, the PC thinks of the game first.",
        ),
        TweakId::GameDvr => (
            "Il PC smette di registrare i giochi di nascosto. Non potrai più registrare con Win+Alt+R.",
            "The PC stops recording your games in the background. You can no longer record with Win+Alt+R.",
        ),
        TweakId::StartupDelay => (
            "I programmi che si aprono da soli partono subito.",
            "The programs that open by themselves start at once.",
        ),
        TweakId::MenuDelay => ("I menu si aprono prima.", "Menus open sooner."),
        TweakId::WindowAnimations => (
            "Le finestre si chiudono e si aprono di colpo, senza effetto.",
            "Windows open and shrink at once, without an effect.",
        ),
        TweakId::PointerPrecision => (
            "La freccia del mouse si muove sempre uguale. All'inizio può sembrarti strano.",
            "The mouse arrow always moves the same way. It may feel odd at first.",
        ),
        TweakId::AdsSuggestions => (
            "Windows smette di mostrarti pubblicità e consigli.",
            "Windows stops showing you ads and tips.",
        ),
        TweakId::SearchHighlights => (
            "La ricerca resta pulita, senza disegni e curiosità.",
            "Search stays clean, without drawings and trivia.",
        ),
        TweakId::FileExtensions => (
            "Vedi che tipo di file è ogni file. Aiuta a riconoscere quelli pericolosi.",
            "You see what type each file is. It helps you spot dangerous ones.",
        ),
        TweakId::HiddenFiles => (
            "Vedi anche i file che Windows nasconde. Non cancellarli se non li conosci.",
            "You also see the files Windows hides. Don't delete the ones you don't know.",
        ),
        TweakId::Transparency => (
            "Le finestre non sono più trasparenti. Il PC fatica un po' meno.",
            "Windows are no longer see-through. The PC works a little less.",
        ),
        TweakId::AeroShake => (
            "Se scuoti una finestra, le altre non spariscono più.",
            "If you shake a window, the others no longer disappear.",
        ),
        TweakId::ClassicContextMenu => (
            "Il clic destro mostra subito tutte le scelte.",
            "Right-click shows every choice at once.",
        ),
        TweakId::StorageSense => (
            "Windows butta da solo i file inutili e svuota il Cestino dopo 30 giorni.",
            "Windows throws away useless files by itself and empties the Recycle Bin after 30 days.",
        ),
        TweakId::AccessibilityHotkeys => (
            "Se premi tante volte Maiusc mentre giochi, non si apre più nessuna finestra.",
            "If you press Shift many times while playing, no window opens any more.",
        ),
        TweakId::CallDucking => (
            "Durante una chiamata la musica non si abbassa da sola.",
            "During a call, music doesn't get quieter by itself.",
        ),
        TweakId::ActivityHistory => (
            "Windows non si segna più cosa hai aperto.",
            "Windows no longer notes what you opened.",
        ),
        TweakId::RemoteAssistance => (
            "Nessuno può comandare il tuo PC da lontano con l'Assistenza remota.",
            "Nobody can control your PC from afar with Remote Assistance.",
        ),
        TweakId::LongPaths => (
            "I programmi possono usare nomi di cartelle molto lunghi. Serve quasi solo a chi programma.",
            "Programs can use very long folder names. Mostly useful to people who write programs.",
        ),
        TweakId::OfficeTelemetry => (
            "Word ed Excel non mandano più a Microsoft dati su come li usi.",
            "Word and Excel no longer send Microsoft data about how you use them.",
        ),
        TweakId::DeferFeatureUpdates => (
            "Le grandi novità di Windows arrivano un anno dopo, quando funzionano meglio. La sicurezza resta aggiornata.",
            "Big Windows changes come a year later, when they work better. Security stays up to date.",
        ),
        TweakId::ActiveHours => (
            "Di giorno Windows non riavvia il PC per aggiornarsi.",
            "During the day Windows doesn't restart the PC to update.",
        ),
        TweakId::UpdateSharing => (
            "Il tuo PC non manda gli aggiornamenti di Windows ad altri PC.",
            "Your PC doesn't send Windows updates to other PCs.",
        ),
        TweakId::IndexOnBattery => (
            "Sul portatile la ricerca riposa quando non è attaccato alla corrente.",
            "On a laptop, search rests when it isn't plugged in.",
        ),
        TweakId::RemovableIndexing => (
            "La ricerca non guarda dentro chiavette e dischi esterni.",
            "Search doesn't look inside USB sticks and external drives.",
        ),
        TweakId::SearchLocation => (
            "La ricerca non sa dove ti trovi.",
            "Search doesn't know where you are.",
        ),
        TweakId::GpuScheduling => (
            "La scheda video si organizza da sola. In qualche gioco i comandi rispondono prima.",
            "The graphics card organizes itself. In some games the controls respond sooner.",
        ),
        TweakId::UsbSuspend => (
            "Mouse, tastiera e cuffie non si addormentano più quando il PC è attaccato alla presa.",
            "Mouse, keyboard and headset no longer fall asleep while the PC is plugged in.",
        ),
        TweakId::PciePower => (
            "Scheda video e disco restano svegli quando il PC è attaccato alla presa.",
            "Graphics card and disk stay awake while the PC is plugged in.",
        ),
        TweakId::DiskSleep => (
            "I dischi non si fermano da soli, così non aspetti quando apri un file.",
            "Disks don't stop by themselves, so you don't wait when you open a file.",
        ),
        TweakId::WifiPower => (
            "Il Wi-Fi va al massimo quando il PC è attaccato alla presa.",
            "Wi-Fi runs at its best while the PC is plugged in.",
        ),
        TweakId::PowerThrottling => (
            "Anche i programmi che non stai guardando vanno alla massima velocità. Sui portatili consuma più batteria.",
            "Programs you are not looking at run at full speed too. On laptops it uses more battery.",
        ),
        TweakId::FastStartup => (
            "Quando spegni il PC, si spegne davvero. Aiuta se qualcosa non funziona dopo l'accensione.",
            "When you turn the PC off, it really turns off. It helps if something doesn't work after turning it on.",
        ),
        TweakId::LocalNames => (
            "Più al sicuro sulle reti Wi-Fi pubbliche. A casa, qualche vecchio apparecchio può non comparire più per nome.",
            "Safer on public Wi-Fi. At home, some old devices may no longer show up by name.",
        ),
        TweakId::NetworkThrottling => (
            "Internet non rallenta mentre ascolti musica o guardi un video. Quasi nessuno nota la differenza.",
            "The Internet doesn't slow down while you listen to music or watch a video. Hardly anyone notices the difference.",
        ),
        TweakId::TcpDelays => (
            "Il PC risponde subito alla rete. Aiuta solo in alcuni giochi online.",
            "The PC answers the network at once. It helps only in some online games.",
        ),
        TweakId::OverlayPlanes => (
            "Prova questa solo se lo schermo sfarfalla o diventa nero per un attimo.",
            "Try this only if the screen flickers or goes black for a moment.",
        ),
        TweakId::Hibernation => (
            "Libera spazio sul disco. Su un portatile salva sempre il lavoro prima che finisca la batteria.",
            "Frees space on the disk. On a laptop, always save your work before the battery runs out.",
        ),
        TweakId::ShortcutArrow => (
            "Toglie la freccia dai collegamenti. Non è consigliato: non li distingui più dai file veri.",
            "Removes the arrow from shortcuts. Not recommended: you can't tell them from real files.",
        ),
        // The others are in `more_tweaks`, and a test looks for them.
        _ => ("", ""),
    };
    match language {
        Language::It => it,
        Language::En => en,
    }
}
