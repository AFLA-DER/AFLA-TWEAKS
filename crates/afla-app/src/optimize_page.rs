//! Optimization: safe, reversible Windows tweaks for the current user.
//!
//! The page (proposal approved on 9/12/2026): "apply in one go" up to a risk
//! level; a bar pinned at the top with the filters, what waits for a restart,
//! the counters and the view; then the optimizations grouped by section, as a
//! list in one panel, cards in three columns or tiles in four. A click on an
//! optimization opens its details; its switch flips it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use crate::widgets::HoverHost as _;
use crate::widgets::SafeTooltip as _;
use afla_core::backup::BackupError;
use afla_core::log::LogTag;
use afla_core::settings::{ExplainLevel, Language, Settings, UiMode, ViewLayout};
use afla_core::tweak_file::{self, ImportPlan, TweakList};
use afla_core::tweaks::{
    Effect, RegKind, Risk, TweakCategory, TweakFilter, TweakId, TweakJournal, catalog, powershell,
    reg_file,
};
use afla_system::tweaks::here;
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::assets::halo_path;
use crate::i18n::{Both, Tr, settings as texts};
use crate::motion::{
    OPT_LEVEL_MS, OPT_LEVEL_STAGGER_MS, OPT_RISE, OPT_RISE_MS, OPT_STAGGER_MAX, OPT_STAGGER_MS,
    OPT_SWEEP_MS, OPT_SWEEP_STEP_MS, ease_out,
};
use crate::pages::Page;
use crate::settings_store::{self, notice, tweak_journal};
use crate::switch::{Toggle, switch_over};
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, GlowKind, MONO, R_CONTROL, R_PANEL, R_TILE, Rest, Ui, body_text, button, card,
    eyebrow, flash_card, floating_panel, glow, glow_shadow, icon_badge, icon_button, id2,
    notice_banner, page_header, page_with_sticky, scroll_frame, section_title,
    segmented_with_counts, size_px, small_button, text_px, tint, usage_bar,
};

/// Seven rows of 28 px chips, 6 px apart.
const BULK_LIST_HEIGHT: f32 = 7. * 28. + 6. * 6.;
/// Size of the drawing of the light in a card's corner (fixed pixels, like the
/// card's corners).
const CORNER_SIZE: f32 = crate::assets::CORNER_SIZE as f32;
/// Radius (px) of the light in a card's corner, and how strong it gets under
/// the mouse: the color of the risk level, none at rest.
const HALO_RADIUS: f32 = 168.;
const HALO_LIT: f32 = 0.22;
/// Widest the page gets: three cards or four tiles in a row.
const PAGE_WIDTH: f32 = 1240.;

/// What a tweak does, at the level the user chose. The technical one adds the
/// registry values and system settings it changes.
fn tweak_description(id: TweakId, s: Settings) -> SharedString {
    let normal = tweak_text(id, s.language).1;
    match s.explain {
        ExplainLevel::Simple => crate::i18n::tweaks::simple(id, s.language).into(),
        ExplainLevel::Normal => normal.into(),
        ExplainLevel::Technical => {
            format!("{normal}\n{}", afla_system::tweaks::technical(id)).into()
        }
    }
}

/// Name and one-sentence explanation of a tweak.
pub fn tweak_text(id: TweakId, language: Language) -> (&'static str, &'static str) {
    match language {
        Language::It => match id {
            TweakId::GameMode => (
                "Modalità Gioco",
                "Windows dà la precedenza al gioco aperto e rimanda aggiornamenti e notifiche mentre giochi.",
            ),
            TweakId::GameDvr => (
                "Registrazione in background spenta",
                "Spegne la registrazione automatica di Xbox Game Bar, che lavora mentre giochi. Win+Alt+R per registrare non funzionerà più.",
            ),
            TweakId::StartupDelay => (
                "App di avvio senza attesa",
                "Le app di avvio partono subito dopo l'accesso, invece di aspettare qualche secondo.",
            ),
            TweakId::MenuDelay => (
                "Menu più reattivi",
                "I sottomenu si aprono dopo 100 ms invece di 400 ms.",
            ),
            TweakId::WindowAnimations => (
                "Riduci e ingrandisci all'istante",
                "Toglie l'animazione delle finestre quando le riduci o le ingrandisci.",
            ),
            TweakId::PointerPrecision => (
                "Mouse senza accelerazione",
                "Spegne \"Precisione puntatore migliorata\": il puntatore si sposta sempre della stessa distanza, utile nei giochi di mira.",
            ),
            TweakId::AdsSuggestions => (
                "Niente annunci e suggerimenti",
                "Toglie da Start, Impostazioni e schermata di blocco i consigli di app, le promozioni e le notifiche pubblicitarie di Windows.",
            ),
            TweakId::SearchHighlights => (
                "Ricerca senza immagini del giorno",
                "Nella casella di ricerca non compaiono più le illustrazioni e le curiosità del giorno.",
            ),
            TweakId::FileExtensions => (
                "Estensioni dei file visibili",
                "Esplora file mostra il tipo completo dei file, per esempio .pdf o .exe, così riconosci subito quelli sospetti.",
            ),
            TweakId::HiddenFiles => (
                "File nascosti visibili",
                "Esplora file mostra anche file e cartelle nascosti. Meglio non toccarli, se non sai a cosa servono.",
            ),
            TweakId::Transparency => (
                "Finestre senza trasparenza",
                "Spegne gli effetti trasparenti di barra delle applicazioni, menu Start e finestre: un po' meno lavoro per la scheda video.",
            ),
            TweakId::AeroShake => (
                "Scuoti per ridurre a icona spento",
                "Se afferri una finestra e la scuoti, le altre finestre restano dove sono.",
            ),
            TweakId::ClassicContextMenu => (
                "Menu del clic destro completo",
                "Il clic destro mostra subito il menu classico con tutte le voci, senza passare da \"Mostra altre opzioni\".",
            ),
            TweakId::StorageSense => (
                "Pulizia automatica dello spazio",
                "Sensore memoria libera spazio da solo: toglie i file temporanei e svuota il Cestino dai file vecchi di 30 giorni.",
            ),
            TweakId::AccessibilityHotkeys => (
                "Niente finestre dei tasti di accessibilità",
                "Premere Maiusc cinque volte o tenerlo premuto non apre più le finestre di accessibilità, che nei giochi interrompono la partita.",
            ),
            TweakId::CallDucking => (
                "Suoni invariati durante le chiamate",
                "Quando fai o ricevi una chiamata, Windows non abbassa più il volume di musica e giochi.",
            ),
            TweakId::ActivityHistory => (
                "Niente cronologia attività",
                "Windows non tiene più l'elenco di app, file e siti che hai aperto.",
            ),
            TweakId::RemoteAssistance => (
                "Assistenza remota spenta",
                "Nessuno può essere invitato a vedere e comandare questo PC con Assistenza remota. Puoi riaccenderla da Proprietà del sistema.",
            ),
            TweakId::LongPaths => (
                "Percorsi lunghi dei file",
                "I programmi che lo supportano possono usare percorsi oltre i 260 caratteri. Utile soprattutto a chi programma. Serve un riavvio.",
            ),
            TweakId::OfficeTelemetry => (
                "Office senza dati di diagnostica",
                "Word, Excel e le altre app di Office smettono di inviare dati di diagnostica a Microsoft.",
            ),
            TweakId::DeferFeatureUpdates => (
                "Grandi aggiornamenti dopo un anno",
                "I nuovi aggiornamenti delle funzionalità di Windows arrivano 365 giorni dopo l'uscita, già corretti. Quelli di sicurezza arrivano come sempre.",
            ),
            TweakId::ActiveHours => (
                "Niente riavvii dalle 6 alle 23",
                "Windows non riavvia il PC per gli aggiornamenti in queste ore. In Impostazioni l'orario appare gestito dall'organizzazione.",
            ),
            TweakId::UpdateSharing => (
                "Aggiornamenti non condivisi",
                "Windows scarica gli aggiornamenti solo da Microsoft e non li passa ad altri PC. In Impostazioni l'opzione appare gestita dall'organizzazione.",
            ),
            TweakId::IndexOnBattery => (
                "Niente indicizzazione a batteria",
                "Sui portatili la ricerca di Windows non indicizza i file mentre il PC va a batteria.",
            ),
            TweakId::RemovableIndexing => (
                "Chiavette e dischi esterni non indicizzati",
                "La ricerca di Windows non indicizza i dischi rimovibili, come le chiavette USB.",
            ),
            TweakId::SearchLocation => (
                "Ricerca senza posizione",
                "La ricerca di Windows non usa la posizione del PC nei risultati.",
            ),
            TweakId::GpuScheduling => (
                "Programmazione GPU con accelerazione hardware",
                "La scheda video gestisce da sola la propria memoria: può ridurre il ritardo nei giochi. Funziona solo se la scheda e il driver la supportano. È lo stesso interruttore di Impostazioni › Schermo › Grafica. Serve un riavvio.",
            ),
            TweakId::UsbSuspend => (
                "USB sempre attive",
                "Con il PC in corrente, Windows non sospende più mouse, tastiere, cuffie e altri dispositivi USB per risparmiare energia. Risolve scatti e disconnessioni. A batteria non cambia nulla.",
            ),
            TweakId::PciePower => (
                "Scheda video e SSD senza risparmio energetico",
                "Con il PC in corrente, il collegamento PCI Express non va più a riposo: risposta più pronta, un po' di consumo in più. A batteria non cambia nulla.",
            ),
            TweakId::DiskSleep => (
                "Dischi sempre pronti",
                "Con il PC in corrente, i dischi meccanici non si fermano dopo 20 minuti: niente attesa quando li riapri. Con i soli SSD la differenza non si nota.",
            ),
            TweakId::WifiPower => (
                "Wi-Fi alla massima potenza",
                "Con il PC in corrente, la scheda Wi-Fi non risparmia energia: connessione più stabile e meno ritardo. A batteria non cambia nulla.",
            ),
            TweakId::PowerThrottling => (
                "Programmi in secondo piano senza freni",
                "Windows non rallenta più i programmi in secondo piano per risparmiare energia. Utile su un PC fisso; su un portatile la batteria dura meno. Serve un riavvio.",
            ),
            TweakId::FastStartup => (
                "Avvio rapido spento",
                "Quando spegni, il PC si spegne davvero e riparte da zero: risolve driver e aggiornamenti che restano a metà. L'accensione può durare qualche secondo in più.",
            ),
            TweakId::LocalNames => (
                "Niente richieste di nomi alla rete locale",
                "Windows non chiede più a tutti i PC della rete chi ha un certo nome (LLMNR): su una rete pubblica qualcuno può rispondere al posto di quello vero. Qualche vecchio dispositivo di casa può non trovarsi più per nome. Serve un riavvio.",
            ),
            TweakId::NetworkThrottling => (
                "Rete senza limiti durante audio e video",
                "Mentre un programma riproduce audio o video, Windows limita i pacchetti di rete da elaborare. Così il limite non c'è più: può servire solo con connessioni molto veloci, e su PC lenti l'audio può gracchiare. Serve un riavvio.",
            ),
            TweakId::TcpDelays => (
                "Risposte TCP senza attesa (Nagle)",
                "Le schede di rete rispondono subito a ogni pacchetto TCP invece di raggrupparli. Può ridurre il ritardo nei giochi che usano TCP; la maggior parte usa UDP e non cambia. Aumenta un po' il traffico. Serve un riavvio.",
            ),
            TweakId::OverlayPlanes => (
                "Piani di sovrapposizione spenti (MPO)",
                "Serve solo se vedi sfarfallii, scatti o schermate nere sul desktop o nei video: è la correzione pubblicata da NVIDIA. Senza questi problemi lasciala spenta, perché può aumentare i consumi e il ritardo nei giochi in finestra. Sulle versioni recenti di Windows può non avere effetto. Serve un riavvio.",
            ),
            TweakId::Hibernation => (
                "Ibernazione spenta",
                "Elimina il file di ibernazione e libera alcuni GB sul disco di Windows. Spegne anche l'Avvio rapido. Su un portatile, quando la batteria finisce, il PC si spegne e il lavoro non salvato si perde.",
            ),
            TweakId::ShortcutArrow => (
                "Freccia dei collegamenti nascosta",
                "Toglie la piccola freccia dalle icone dei collegamenti, per tutti gli utenti del PC. Non è consigliato: senza freccia non distingui più un collegamento dal programma o dal file vero, e rischi di cancellare quello sbagliato.",
            ),
        },
        Language::En => match id {
            TweakId::GameMode => (
                "Game Mode",
                "Windows gives priority to the game you're playing and holds back updates and notifications.",
            ),
            TweakId::GameDvr => (
                "Background recording off",
                "Turns off Xbox Game Bar's automatic recording, which runs while you play. Win+Alt+R recording will stop working.",
            ),
            TweakId::StartupDelay => (
                "Startup apps without waiting",
                "Startup apps launch right after sign-in instead of waiting a few seconds.",
            ),
            TweakId::MenuDelay => (
                "Snappier menus",
                "Submenus open after 100 ms instead of 400 ms.",
            ),
            TweakId::WindowAnimations => (
                "Instant minimize and maximize",
                "Removes the window animation when you minimize or maximize.",
            ),
            TweakId::PointerPrecision => (
                "Mouse without acceleration",
                "Turns off \"Enhance pointer precision\": the pointer always moves the same distance, useful in aiming games.",
            ),
            TweakId::AdsSuggestions => (
                "No ads and suggestions",
                "Removes app recommendations, promotions and advertising notifications from Start, Settings and the lock screen.",
            ),
            TweakId::SearchHighlights => (
                "Search without daily pictures",
                "The search box no longer shows the daily illustrations and trivia.",
            ),
            TweakId::FileExtensions => (
                "File extensions visible",
                "File Explorer shows the full file type, like .pdf or .exe, so suspicious files stand out.",
            ),
            TweakId::HiddenFiles => (
                "Hidden files visible",
                "File Explorer also shows hidden files and folders. Better leave them alone if you don't know what they do.",
            ),
            TweakId::Transparency => (
                "Windows without transparency",
                "Turns off the see-through effects of the taskbar, Start menu and windows, which saves a little graphics work.",
            ),
            TweakId::AeroShake => (
                "Shake to minimize off",
                "If you grab a window and shake it, the other windows stay where they are.",
            ),
            TweakId::ClassicContextMenu => (
                "Full right-click menu",
                "Right-click shows the classic menu with every item at once, without going through \"Show more options\".",
            ),
            TweakId::StorageSense => (
                "Automatic space cleanup",
                "Storage Sense frees space by itself: it removes temporary files and empties Recycle Bin files older than 30 days.",
            ),
            TweakId::AccessibilityHotkeys => (
                "No accessibility pop-ups",
                "Pressing Shift five times or holding it down no longer opens the accessibility windows, which interrupt games.",
            ),
            TweakId::CallDucking => (
                "Sound unchanged during calls",
                "When you make or take a call, Windows no longer lowers the volume of music and games.",
            ),
            TweakId::ActivityHistory => (
                "No activity history",
                "Windows no longer keeps the list of apps, files and sites you opened.",
            ),
            TweakId::RemoteAssistance => (
                "Remote Assistance off",
                "Nobody can be invited to see and control this PC with Remote Assistance. You can turn it back on in System Properties.",
            ),
            TweakId::LongPaths => (
                "Long file paths",
                "Programs that support it can use paths longer than 260 characters. Mostly useful to programmers. Needs a restart.",
            ),
            TweakId::OfficeTelemetry => (
                "Office without diagnostic data",
                "Word, Excel and the other Office apps stop sending diagnostic data to Microsoft.",
            ),
            TweakId::DeferFeatureUpdates => (
                "Big updates one year later",
                "New Windows feature updates arrive 365 days after release, already fixed. Security updates arrive as usual.",
            ),
            TweakId::ActiveHours => (
                "No restarts from 6 to 23",
                "Windows does not restart the PC for updates during these hours. Settings shows the hours as managed by your organization.",
            ),
            TweakId::UpdateSharing => (
                "Updates not shared",
                "Windows downloads updates only from Microsoft and does not pass them to other PCs. Settings shows the option as managed by your organization.",
            ),
            TweakId::IndexOnBattery => (
                "No indexing on battery",
                "On laptops, Windows Search does not index files while the PC runs on battery.",
            ),
            TweakId::RemovableIndexing => (
                "USB drives not indexed",
                "Windows Search does not index removable drives, like USB sticks.",
            ),
            TweakId::SearchLocation => (
                "Search without location",
                "Windows Search does not use the PC's location in its results.",
            ),
            TweakId::GpuScheduling => (
                "Hardware-accelerated GPU scheduling",
                "The graphics card manages its own memory: it can reduce delay in games. It works only if the card and the driver support it. It is the same switch as Settings › Display › Graphics. Needs a restart.",
            ),
            TweakId::UsbSuspend => (
                "USB always awake",
                "While the PC is plugged in, Windows no longer suspends mice, keyboards, headsets and other USB devices to save power. It fixes stutters and disconnections. On battery nothing changes.",
            ),
            TweakId::PciePower => (
                "Graphics card and SSD without power saving",
                "While the PC is plugged in, the PCI Express link no longer rests: quicker response, slightly more power used. On battery nothing changes.",
            ),
            TweakId::DiskSleep => (
                "Disks always ready",
                "While the PC is plugged in, hard drives no longer stop after 20 minutes: no wait when you open them again. With SSDs only you won't notice a difference.",
            ),
            TweakId::WifiPower => (
                "Wi-Fi at full power",
                "While the PC is plugged in, the Wi-Fi card doesn't save power: steadier connection and less delay. On battery nothing changes.",
            ),
            TweakId::PowerThrottling => (
                "Background programs at full speed",
                "Windows no longer slows down background programs to save power. Useful on a desktop; on a laptop the battery lasts less. Needs a restart.",
            ),
            TweakId::FastStartup => (
                "Fast startup off",
                "When you shut down, the PC really shuts down and starts from scratch: it fixes drivers and updates left halfway. Turning on may take a few seconds more.",
            ),
            TweakId::LocalNames => (
                "No name requests to the local network",
                "Windows no longer asks every PC on the network who has a given name (LLMNR): on a public network someone can answer in place of the real one. Some old home devices may no longer be found by name. Needs a restart.",
            ),
            TweakId::NetworkThrottling => (
                "Network without limits during audio and video",
                "While a program plays audio or video, Windows limits the network packets it processes. This removes the limit: it can only help on very fast connections, and on slow PCs the sound may crackle. Needs a restart.",
            ),
            TweakId::TcpDelays => (
                "TCP answers without waiting (Nagle)",
                "Network cards answer every TCP packet at once instead of grouping them. It can reduce delay in games that use TCP; most use UDP and don't change. It adds a little traffic. Needs a restart.",
            ),
            TweakId::OverlayPlanes => (
                "Overlay planes off (MPO)",
                "Useful only if you see flickering, stutters or black screens on the desktop or in videos: it is the fix NVIDIA published. Without these problems leave it off, because it can raise power use and delay in windowed games. On recent versions of Windows it may have no effect. Needs a restart.",
            ),
            TweakId::Hibernation => (
                "Hibernation off",
                "Deletes the hibernation file and frees a few GB on the Windows drive. It also turns off Fast startup. On a laptop, when the battery runs out, the PC turns off and unsaved work is lost.",
            ),
            TweakId::ShortcutArrow => (
                "Shortcut arrow hidden",
                "Removes the small arrow from shortcut icons, for every user of the PC. Not recommended: without the arrow you can't tell a shortcut from the real program or file, and you may delete the wrong one.",
            ),
        },
    }
}

pub fn tweak_icon(id: TweakId) -> IconName {
    match id {
        TweakId::GameMode => IconName::Gamepad2,
        TweakId::GameDvr => IconName::VideoOff,
        TweakId::StartupDelay => IconName::Rocket,
        TweakId::MenuDelay => IconName::Timer,
        TweakId::WindowAnimations => IconName::AppWindowMac,
        TweakId::PointerPrecision => IconName::Crosshair,
        TweakId::AdsSuggestions => IconName::Megaphone,
        TweakId::SearchHighlights => IconName::Search,
        TweakId::FileExtensions => IconName::FileText,
        TweakId::HiddenFiles => IconName::Eye,
        TweakId::Transparency => IconName::Blend,
        TweakId::AeroShake => IconName::Move,
        TweakId::ClassicContextMenu => IconName::Menu,
        TweakId::StorageSense => IconName::HardDrive,
        TweakId::AccessibilityHotkeys => IconName::Accessibility,
        TweakId::CallDucking => IconName::Phone,
        TweakId::ActivityHistory => IconName::Timeline,
        TweakId::RemoteAssistance => IconName::ScreenShareOff,
        TweakId::LongPaths => IconName::FolderTree,
        TweakId::OfficeTelemetry => IconName::BriefcaseBusiness,
        TweakId::DeferFeatureUpdates => IconName::CalendarClock,
        TweakId::ActiveHours => IconName::Clock,
        TweakId::UpdateSharing => IconName::Share2,
        TweakId::IndexOnBattery => IconName::BatteryLow,
        TweakId::RemovableIndexing => IconName::Usb,
        TweakId::SearchLocation => IconName::MapPinOff,
        TweakId::GpuScheduling => IconName::Gpu,
        TweakId::UsbSuspend => IconName::Usb,
        TweakId::PciePower => IconName::CircuitBoard,
        TweakId::DiskSleep => IconName::HardDrive,
        TweakId::WifiPower => IconName::Wifi,
        TweakId::PowerThrottling => IconName::Gauge,
        TweakId::FastStartup => IconName::Power,
        TweakId::LocalNames => IconName::Radio,
        TweakId::NetworkThrottling => IconName::Gauge,
        TweakId::TcpDelays => IconName::Timer,
        TweakId::OverlayPlanes => IconName::Layers,
        TweakId::Hibernation => IconName::Moon,
        TweakId::ShortcutArrow => IconName::ExternalLink,
    }
}

/// Key used to highlight a tweak's card after a search (also its hover key).
pub fn highlight_key(id: TweakId) -> String {
    format!("tweak-{}", id.key())
}

/// Key of a tweak's switch.
fn switch_key(id: TweakId) -> String {
    format!("tweak-switch-{}", id.key())
}

// ---------------------------------------------------------------- State

/// What the Optimization page keeps while the app runs.
pub struct OptimizeState {
    /// The optimization whose details are open.
    pub detail: Option<TweakId>,
    /// "Restart the PC" asks first.
    pub reboot_confirm: bool,
    /// "Restore all" asks first.
    pub restore_confirm: bool,
    /// "Apply in one go" lists what changes first.
    pub bulk_confirm: bool,
    /// "Apply in one go" also turns back on what the user switched off.
    pub include_manual: bool,
    /// "Apply in one go" waiting for the answer to the original backup offer.
    pub bulk_after_offer: Option<Vec<TweakId>>,
    /// The last "apply in one go": its number (a new one sweeps again) and
    /// what it turned on, in order. The list is emptied once the light has
    /// crossed them all, or at once without Full animations; the number stays,
    /// so the next one is always new.
    pub sweep: Option<(u32, Vec<TweakId>)>,
    /// Which copy button of the details was just used (0 .reg, 1 PowerShell).
    pub copied: Option<u8>,
    /// The optimization a search result goes to: the next drawing scrolls
    /// once to its section, then forgets it.
    pub scroll_to: Option<TweakId>,
    /// The file being imported: what it would turn on.
    import: Option<ImportPlan>,
    /// The list of the "apply in one go" confirmation.
    pub bulk_scroll: ScrollHandle,
    /// When Windows started and the user signed in, in Unix seconds.
    pub boot: Option<u64>,
    pub signin: Option<u64>,
    /// The administrator tweaks the app applied, and when.
    pub admin_applied: HashMap<TweakId, u64>,
    /// Which optimizations are drawn: those near the window.
    near: Rc<RefCell<Near>>,
}

/// Drawing all the optimizations at every frame is too slow for a 144 Hz
/// screen: those far from the window leave an empty space of their height.
#[derive(Default)]
struct Near {
    /// Where each one was in the last frame: how far down the page, how tall.
    places: HashMap<TweakId, (f32, f32)>,
    /// What their heights depend on: when it changes, all are drawn once.
    look: Option<(Settings, f32)>,
    /// What they last rose into place for, and when (`rise_into_place`).
    risen: Option<(SharedString, Instant)>,
}

/// How far (px) from the window an optimization is drawn already.
const NEAR_MARGIN: f32 = 300.;
/// How many are drawn before their places are known, and how tall the others
/// are taken to be (px at 100% text).
const NEAR_FIRST: usize = 16;
const NEAR_HEIGHT: f32 = 110.;

impl Near {
    /// Whether what sits `place` (from the page's top, height) is near an
    /// area `tall` px high, scrolled `down`.
    fn shows(place: (f32, f32), down: f32, tall: f32) -> bool {
        let (top, height) = place;
        top + height > down - NEAR_MARGIN && top < down + tall + NEAR_MARGIN
    }

    /// Whether the optimizations still rise into place: from the page's
    /// opening, or a new `reason`, until the last one stands.
    fn rising(&mut self, reason: &SharedString, m: crate::motion::Motion) -> bool {
        let since = match &self.risen {
            Some((last, since)) if last == reason => *since,
            _ => {
                let now = Instant::now();
                self.risen = Some((reason.clone(), now));
                now
            }
        };
        let last = OPT_STAGGER_MAX as f32 * OPT_STAGGER_MS + OPT_RISE_MS.0;
        since.elapsed() <= m.ms(last + 100.)
    }
}

/// An optimization, or the space it leaves, that notes its place for the next
/// frame. A space that came into the window asks for that frame at once.
fn in_place(
    near: &Rc<RefCell<Near>>,
    id: TweakId,
    content: Result<AnyElement, f32>,
    layout: ViewLayout,
    scroll: &ScrollHandle,
) -> AnyElement {
    let (near, scroll) = (near.clone(), scroll.clone());
    let empty = content.is_err();
    div()
        .relative()
        .w_full()
        .map(|place| match content {
            // A card is as tall as its line of the grid.
            Ok(content) => place
                .when(layout != ViewLayout::List, |place| place.h_full())
                .child(content),
            Err(height) => place.h(px(height)),
        })
        .child(
            canvas(
                move |area, window, _| {
                    let down = -f32::from(scroll.offset().y);
                    let frame = scroll.bounds();
                    let top = f32::from(area.top() - frame.top()) + down;
                    let place = (top, f32::from(area.size.height));
                    near.borrow_mut().places.insert(id, place);
                    if empty && Near::shows(place, down, f32::from(frame.size.height)) {
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .into_any_element()
}

impl OptimizeState {
    /// The page opens: its optimizations rise into place again.
    pub fn opened(&self) {
        self.near.borrow_mut().risen = None;
    }
}

impl Default for OptimizeState {
    fn default() -> Self {
        // Development builds only, for screenshots: AFLA_DEV_OPT_DIALOG=reboot|restore|bulk|<key>
        // opens that dialog of the page (<key>: the details of that optimization).
        let dialog = crate::app::dev_env("AFLA_DEV_OPT_DIALOG");
        let dialog = dialog.as_deref();
        Self {
            detail: dialog.and_then(|key| TweakId::ALL.into_iter().find(|id| id.key() == key)),
            reboot_confirm: dialog == Some("reboot"),
            restore_confirm: dialog == Some("restore"),
            bulk_confirm: dialog == Some("bulk"),
            // Every optimization there is, as if a file named them all.
            import: (dialog == Some("import")).then(|| ImportPlan {
                apply: TweakId::ALL
                    .into_iter()
                    .take(12)
                    .chain(ONE_BY_ONE)
                    .collect(),
                on: 3,
                pro: vec![TweakId::ALL[20]],
                absent: vec![TweakId::OfficeTelemetry],
                unknown: 1,
            }),
            include_manual: false,
            bulk_after_offer: None,
            sweep: None,
            copied: None,
            scroll_to: None,
            bulk_scroll: ScrollHandle::new(),
            boot: afla_system::session::boot_unix(),
            signin: afla_system::session::signin_unix(),
            admin_applied: HashMap::new(),
            near: Rc::default(),
        }
    }
}

impl OptimizeState {
    /// Closes the dialog on top (Esc); false when none is open.
    pub fn close_dialog(&mut self) -> bool {
        if self.reboot_confirm {
            self.reboot_confirm = false;
        } else if self.restore_confirm {
            self.restore_confirm = false;
        } else if self.import.take().is_some() {
        } else if self.bulk_confirm {
            self.bulk_confirm = false;
        } else if self.detail.is_some() {
            self.detail = None;
            self.copied = None;
        } else {
            return false;
        }
        true
    }
}

/// One optimization as the page shows it.
#[derive(Clone)]
struct Row {
    id: TweakId,
    state: Result<bool, String>,
    /// When the app switched it on (its original is saved); `None` if it never did.
    applied: Option<u64>,
    /// Found off since the app switched it on: another program changed it.
    elsewhere: bool,
}

impl Row {
    fn on(&self) -> bool {
        matches!(self.state, Ok(true))
    }

    /// Its original is saved and the app's change still stands: off again,
    /// it is "undone"; turned on again by another program, it is not the
    /// app's any more.
    fn by_afla(&self) -> bool {
        self.applied.is_some() && !(self.elsewhere && self.on())
    }
}

fn rows(app: &AflaApp, journal: &TweakJournal, mode: UiMode) -> Vec<Row> {
    app.tweak_states()
        .into_iter()
        // The medium and high ones are for Pro mode only.
        .filter(|(id, _)| mode == UiMode::Pro || !id.pro_only())
        .map(|(id, state)| Row {
            id,
            state,
            applied: journal
                .entries
                .iter()
                .find(|entry| entry.id == id)
                .map(|entry| entry.applied_unix)
                .or_else(|| app.optimize.admin_applied.get(&id).copied()),
            elsewhere: journal.changed_elsewhere.contains(&id),
        })
        .collect()
}

/// Whether a filter lists a row. Base mode has no "undone by Windows": there
/// those count as off.
fn listed(filter: TweakFilter, row: &Row, mode: UiMode) -> bool {
    filter.shows(&row.state, mode == UiMode::Pro && row.by_afla())
}

/// The two counters of the bar: on by the app's change, and on without it,
/// "already on in Windows" like the filter of that name.
fn on_counts(rows: &[Row]) -> (usize, usize) {
    let on = |by_afla: bool| {
        rows.iter()
            .filter(|row| row.on() && row.by_afla() == by_afla)
            .count()
    };
    (on(true), on(false))
}

/// Section of the page an optimization sits in (`Tr::opt_sections`).
fn section_of(id: TweakId) -> usize {
    id.category() as usize
}

pub fn category_icon(category: TweakCategory) -> IconName {
    match category {
        TweakCategory::Graphics => IconName::Gamepad2,
        TweakCategory::Hardware => IconName::Mouse,
        TweakCategory::Power => IconName::Zap,
        TweakCategory::Network => IconName::Globe,
        TweakCategory::Windows => IconName::AppWindow,
        TweakCategory::Privacy => IconName::Shield,
    }
}

/// The block of the scrolling page that holds `target`'s section: after the
/// top (0) and the filter bar (1) come only the sections that list something.
/// The target itself is listed whatever the filter, as a search result.
/// `None` when the page doesn't show it at all.
fn scroll_block(rows: &[Row], filter: TweakFilter, mode: UiMode, target: TweakId) -> Option<usize> {
    if !rows.iter().any(|row| row.id == target) {
        return None;
    }
    let shown_before = (0..section_of(target))
        .filter(|&section| {
            rows.iter()
                .any(|row| section_of(row.id) == section && listed(filter, row, mode))
        })
        .count();
    Some(2 + shown_before)
}

/// What the filter bar pinned at the top of the page covers, as
/// `page_with_sticky` draws it: the bar (`bar`, as tall as its place in the
/// page), py_3 above and below it and its 1 px line, then the page's gap
/// (gap_5), so a section's title stays clear of the bar's shadow. Nothing
/// when the bar is taller than half the `page` (`HEAD_MAX_SHARE` there):
/// then it scrolls with it. Keep in step with `page_with_sticky`.
fn pinned_cover(bar: f32, page: f32, rem: f32) -> f32 {
    if bar > page * 0.5 {
        return 0.;
    }
    bar + 2. * 0.75 * rem + 1. + 1.25 * rem
}

/// How far down the page scrolls so that a section starting `top` px into
/// it shows right under what the pinned bar covers (`cover`): never above
/// the page's start, never past its end (`max`).
fn jump_scroll(top: f32, cover: f32, max: f32) -> f32 {
    (top - cover).min(max).max(0.)
}

/// Once the page is laid out, moves a search's jump to the section `block`
/// down by what the pinned bar covers: scrolled to the top of the page, the
/// section's title and its first row would lie under the bar. Draws nothing.
fn below_the_bar(block: usize, scroll: ScrollHandle) -> impl IntoElement {
    canvas(
        move |_, window, _| {
            // The page's column has just been laid out: these are its own
            // blocks, the filter bar's place (1) among them.
            let (Some(section), Some(slot)) =
                (scroll.bounds_for_item(block), scroll.bounds_for_item(1))
            else {
                return;
            };
            let frame = scroll.bounds();
            let cover = pinned_cover(
                f32::from(slot.size.height),
                f32::from(frame.size.height),
                f32::from(window.rem_size()),
            );
            let down = jump_scroll(
                f32::from(section.top() - frame.top()),
                cover,
                f32::from(scroll.max_offset().y),
            );
            let offset = scroll.offset();
            if (f32::from(offset.y) + down).abs() > 0.5 {
                scroll.set_offset(point(offset.x, px(-down)));
                window.refresh();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
}

pub fn risk_icon(risk: Risk) -> IconName {
    match risk {
        Risk::Safe => IconName::ShieldCheck,
        Risk::Low => IconName::Shield,
        Risk::Medium => IconName::ShieldAlert,
        Risk::High => IconName::TriangleAlert,
    }
}

/// When a change shows: its name and icon.
fn effect_info(effect: Effect, tr: &'static Tr) -> (&'static str, IconName) {
    match effect {
        Effect::Now => (tr.opt_effect_now, IconName::Zap),
        Effect::NextGame => (tr.opt_effect_game, IconName::Gamepad2),
        Effect::NextSignIn => (tr.opt_effect_signin, IconName::LogIn),
        Effect::NextRestart => (tr.opt_effect_restart, IconName::Power),
        Effect::ExplorerRestart => (tr.opt_effect_explorer, IconName::RefreshCw),
    }
}

fn needs_admin(id: TweakId) -> bool {
    catalog(id).is_some_and(|tweak| tweak.needs_admin())
}

/// A registry value as the page writes it: a number, or a text in quotes.
fn value_text(value: &RegKind) -> String {
    match value {
        RegKind::Dword(value) => value.to_string(),
        RegKind::Str(value) => format!("\"{value}\""),
    }
}

/// How far an element that waits `delay` ms and then moves for `length` ms is,
/// at `t` of an animation `delay + length` ms long.
fn after_delay(t: f32, delay: f32, length: f32) -> f32 {
    ((t * (delay + length) - delay) / length).clamp(0., 1.)
}

/// The switch of an optimization: on, it is turned on by the app; off, it is
/// remembered as switched off by hand, so "apply in one go" leaves it alone.
fn tweak_toggle(id: TweakId, on: bool) -> Toggle {
    Rc::new(move |this: &mut AflaApp, _, cx| {
        // The first change with no original backup (setup's backup skipped):
        // the app offers one first.
        if settings_store::original_offer_pending() {
            this.optimize.bulk_after_offer = None;
            this.backup_offer = Some((id, !on));
            cx.notify();
            return;
        }
        settings_store::remember_hand_switch(cx, id, !on);
        settings_store::set_tweak(cx, id, !on);
        this.refresh_tweaks();
    })
}

/// "Apply in one go", after the original backup offer if it is still open.
fn apply_in_one_go(app: &mut AflaApp, ids: Vec<TweakId>, cx: &mut Context<AflaApp>) {
    app.optimize.bulk_confirm = false;
    app.optimize.import = None;
    let Some(&first) = ids.first() else {
        return;
    };
    if settings_store::original_offer_pending() {
        app.optimize.bulk_after_offer = Some(ids);
        app.backup_offer = Some((first, true));
        cx.notify();
        return;
    }
    run_apply_in_one_go(app, ids, cx);
}

/// Turns the optimizations on, then a light sweeps them one after the other.
pub fn run_apply_in_one_go(app: &mut AflaApp, ids: Vec<TweakId>, cx: &mut Context<AflaApp>) {
    for &id in &ids {
        settings_store::remember_hand_switch(cx, id, true);
    }
    settings_store::apply_in_one_go(cx, &ids);
    app.refresh_tweaks();
    let number = app
        .optimize
        .sweep
        .as_ref()
        .map_or(0, |(number, _)| number + 1);
    // The light shows with Full animations only. Once it has crossed the last
    // optimization the list is emptied: a new filter or view draws the cards
    // again, and would play it again.
    let m = crate::motion::Motion::of(cx);
    if !m.full() {
        app.optimize.sweep = Some((number, Vec::new()));
        cx.notify();
        return;
    }
    let length = m.ms(sweep_ms(ids.len()));
    app.optimize.sweep = Some((number, ids));
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(length).await;
        let _ = this.update(cx, |this, cx| {
            if end_sweep(&mut this.optimize.sweep, number) {
                cx.notify();
            }
        });
    })
    .detach();
    cx.notify();
}

/// How long the light of "apply in one go" takes over `count` optimizations
/// at 1x: the last one's wait plus its own crossing.
fn sweep_ms(count: usize) -> f32 {
    count.saturating_sub(1) as f32 * OPT_SWEEP_STEP_MS + OPT_SWEEP_MS
}

/// Empties the list of the sweep `number` once its light is over; a newer
/// "apply in one go" keeps its own. Whether anything changed.
fn end_sweep(sweep: &mut Option<(u32, Vec<TweakId>)>, number: u32) -> bool {
    match sweep {
        Some((current, ids)) if *current == number && !ids.is_empty() => {
            ids.clear();
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- Page

pub fn render(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let mode = s.mode;
    let view = s.optimize;
    let journal = tweak_journal(cx);
    let rows = rows(app, &journal, mode);
    // Switched on by the app and found off: remembered, so that turned on
    // again by another program it no longer counts as the app's.
    let changed: Vec<TweakId> = rows
        .iter()
        .filter(|row| row.applied.is_some() && !row.elsewhere && matches!(row.state, Ok(false)))
        .map(|row| row.id)
        .collect();
    if !changed.is_empty() {
        cx.defer(move |cx| settings_store::note_changed_elsewhere(cx, &changed));
    }
    let filter = view.filter_in(mode);
    // A search that lands on another group shows every group again.
    if let Some(target) = app.optimize.scroll_to
        && view
            .category
            .is_some_and(|category| category != target.category())
    {
        cx.defer(|cx| settings_store::save_view(cx, |s| s.optimize.category = None));
    }
    let every = rows;
    let rows: Vec<Row> = every
        .iter()
        .filter(|row| {
            view.category
                .is_none_or(|category| row.id.category() == category)
        })
        .cloned()
        .collect();
    let layout = s.optimize_layout;

    // Also when only administrator tweaks were applied (they are not in the journal).
    let restore_all = every.iter().any(Row::by_afla).then(|| {
        button(
            "tweaks-restore-all",
            tr.opt_restore_all,
            Some(IconName::Undo2),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.optimize.restore_confirm = true;
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    let title = Page::Optimize.info(s.language, mode).title;
    let subtitle = match mode {
        UiMode::Base => tr.opt_subtitle,
        UiMode::Pro => tr.opt_subtitle_pro,
    };
    let top = v_flex()
        .gap_5()
        .child(
            h_flex()
                .flex_wrap()
                .justify_between()
                .items_end()
                .gap_4()
                .child(page_header(title, subtitle, &p))
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child(export_button(ui, tr.at(), cx))
                        .child(import_button(ui, tr.at(), cx))
                        .children(restore_all),
                ),
        )
        .child(notice_banner(notice(cx), &p))
        .child(apply_panel(app, &every, &journal, s, tr, ui, cx));

    let bar = sticky_bar(app, &rows, &every, filter, layout, s, tr, ui, cx);

    // A search that lands on an optimization shows it whatever the filter.
    let highlighted = |row: &Row| app.highlight.as_deref() == Some(highlight_key(row.id).as_str());
    // ...and scrolls once to its section, not to the filter bar above it,
    // with the section's title under the bar once it pins.
    let mut jump = None;
    if let Some(id) = app.optimize.scroll_to {
        if let Some(block) = scroll_block(&rows, filter, mode, id) {
            ui.scroll.scroll_to_top_of_item(block);
            jump = Some(below_the_bar(block, ui.scroll.clone()));
        }
        let this = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = this.update(cx, |this, _| this.optimize.scroll_to = None);
        });
    }
    let sweep = app.optimize.sweep.as_ref();
    let near = &app.optimize.near;
    let reason: SharedString = format!("{filter:?}-{layout:?}-{:?}", view.category).into();
    // Every place is known again after a frame that draws them all: after a
    // change of what is shown, or before a search's jump, which needs them.
    let (rising, all) = {
        let mut near = near.borrow_mut();
        let look = Some((s, app.window_width));
        let changed = near.look.is_some() && near.look != look;
        near.look = look;
        let rising = near.rising(&reason, ui.m);
        (rising, changed || app.optimize.scroll_to.is_some())
    };
    let down = -f32::from(ui.scroll.offset().y);
    // Not laid out yet: as tall as a large window.
    let tall = match f32::from(ui.scroll.bounds().size.height) {
        0. => 1200.,
        tall => tall,
    };
    let mut blocks = Vec::new();
    let mut order = 0;
    for (section, name) in tr.opt_sections.iter().enumerate() {
        let mine: Vec<&Row> = rows
            .iter()
            .filter(|row| section_of(row.id) == section)
            .collect();
        let shown: Vec<&Row> = mine
            .iter()
            .copied()
            .filter(|row| listed(filter, row, mode) || highlighted(row))
            .collect();
        if shown.is_empty() {
            continue;
        }
        let on = mine.iter().filter(|row| row.on()).count();
        let mut items = Vec::new();
        for (index, row) in shown.into_iter().enumerate() {
            let place = near.borrow().places.get(&row.id).copied();
            let shows = place.map_or(order < NEAR_FIRST, |place| Near::shows(place, down, tall));
            if !(all || shows || highlighted(row)) {
                order += 1;
                let height = place.map_or(NEAR_HEIGHT * s.text_factor(), |place| place.1);
                items.push(in_place(near, row.id, Err(height), layout, &ui.scroll));
                continue;
            }
            let key = highlight_key(row.id);
            let look = TweakCardLook {
                id: row.id,
                highlighted: highlighted(row),
                switch_key: switch_key(row.id),
                risk: row.id.risk(),
                state: row.state.clone(),
                by_afla: row.by_afla(),
                toggle: tweak_toggle(row.id, row.on()),
                admin: needs_admin(row.id),
                labels: view.labels(mode),
                open: Some(open_detail(row.id)),
                rise: Some((reason.clone(), rising.then_some(order))),
                sweep: sweep.and_then(|(number, ids)| {
                    ids.iter()
                        .position(|id| *id == row.id)
                        .map(|place| (*number, place))
                }),
                first: index == 0,
                key,
            };
            order += 1;
            let card = tweak_card_view(look, layout, s, tr, ui, cx);
            items.push(in_place(near, row.id, Ok(card), layout, &ui.scroll));
        }
        let header = h_flex()
            .px(size_px(6.))
            .gap(size_px(10.))
            .items_center()
            .child(
                Icon::new(category_icon(TweakCategory::ALL[section]))
                    .size(size_px(15.))
                    .text_color(p.accent_text),
            )
            .child(eyebrow(name, &p))
            .child(
                div()
                    .text_xs()
                    .text_color(p.dim)
                    .child(format!("{on}/{}", mine.len())),
            );
        blocks.push(
            v_flex()
                .gap_3()
                .child(header)
                .child(cards_box(layout, items, s, &p, cx))
                .into_any_element(),
        );
    }
    if blocks.is_empty() {
        blocks.push(
            card(&p)
                .child(body_text(tr.opt_filter_empty, &p))
                .into_any_element(),
        );
    }
    blocks.push(honest_card(tr, mode, &p).into_any_element());

    page_with_sticky(
        "optimize",
        Some(PAGE_WIDTH),
        top.children(jump).into_any_element(),
        bar,
        blocks,
        &ui.scroll,
        &p,
        cx,
    )
}

/// Where the optimizations of a section go: one panel with a row each (List),
/// cards in up to three columns (Grid) or tiles in up to four (Tiles).
pub fn cards_box(
    layout: ViewLayout,
    items: Vec<AnyElement>,
    s: Settings,
    p: &crate::theme::Palette,
    cx: &App,
) -> Div {
    let f = s.text_factor();
    match layout {
        ViewLayout::List => v_flex()
            .w_full()
            .rounded(px(R_PANEL))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadow())
            .overflow_hidden()
            .children(items),
        ViewLayout::Grid => crate::widgets::fitting_grid("optimize-grid", 3, 280. * f, cx)
            .gap(size_px(14.))
            .children(items),
        ViewLayout::Tiles => crate::widgets::fitting_grid("optimize-tiles", 4, 280. * f, cx)
            .gap(size_px(10.))
            .children(items),
    }
}

fn honest_card(tr: &'static Tr, mode: UiMode, p: &crate::theme::Palette) -> Div {
    let lines = match mode {
        UiMode::Base => &tr.opt_honest,
        UiMode::Pro => &tr.opt_honest_pro,
    };
    card(p)
        .child(section_title(tr.opt_honest_title))
        .children(lines.iter().map(|line| {
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    Icon::new(IconName::Info)
                        .size(size_px(17.))
                        .text_color(p.dim),
                )
                .child(body_text(*line, p))
        }))
}

fn open_detail(id: TweakId) -> Toggle {
    Rc::new(move |this: &mut AflaApp, _, cx| {
        this.optimize.detail = Some(id);
        this.optimize.copied = None;
        cx.notify();
    })
}

// ---------------------------------------------------------------- Apply in one go

/// Never applied in one go: they take something away and only suit some PCs.
const ONE_BY_ONE: [TweakId; 3] = [
    TweakId::OverlayPlanes,
    TweakId::Hibernation,
    TweakId::ShortcutArrow,
];

/// The optimizations "apply in one go" turns on at the chosen level, and
/// those it skips because the user switched them off.
fn candidates(
    rows: &[Row],
    journal: &TweakJournal,
    level: usize,
    include_manual: bool,
) -> (Vec<TweakId>, usize) {
    let off: Vec<&Row> = rows
        .iter()
        .filter(|row| matches!(row.state, Ok(false)) && row.id.risk().index() <= level)
        .filter(|row| !ONE_BY_ONE.contains(&row.id))
        .collect();
    let manual = off
        .iter()
        .filter(|row| journal.turned_off_by_hand(row.id))
        .count();
    let ids = off
        .iter()
        .filter(|row| include_manual || !journal.turned_off_by_hand(row.id))
        .map(|row| row.id)
        .collect();
    (ids, manual)
}

#[allow(clippy::too_many_arguments)]
fn apply_panel(
    app: &AflaApp,
    rows: &[Row],
    journal: &TweakJournal,
    s: Settings,
    tr: &'static Tr,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let m = ui.m;
    let max = match s.mode {
        UiMode::Base => 1,
        UiMode::Pro => 3,
    };
    let level = s.optimize.apply_level_in(s.mode);
    let (ids, manual) = candidates(rows, journal, level, app.optimize.include_manual);

    // What the level means; it fades in when the level changes.
    let text = div()
        .text_size(text_px(13.))
        .line_height(text_px(19.5))
        .min_h(size_px(39.))
        .text_color(p.muted)
        .child(tr.opt_bulk_descs[level]);
    let text = if m.off() {
        text.into_any_element()
    } else {
        text.with_animation(
            ElementId::Name(format!("opt-level-text-{level}").into()),
            Animation::new(m.ms(OPT_LEVEL_MS)).with_easing(ease_out),
            |text, t| text.opacity(t),
        )
        .into_any_element()
    };
    let about = v_flex()
        .w(size_px(300.))
        .flex_shrink_0()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    Icon::new(IconName::Zap)
                        .size(size_px(17.))
                        .text_color(p.accent_text),
                )
                .child(
                    div()
                        .text_size(text_px(16.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(tr.opt_bulk_title),
                ),
        )
        .child(text);

    // The levels: each one up to the chosen lights in its color, one after the other.
    let mut levels = div().grid().grid_cols(max as u16 + 1).gap(size_px(6.));
    for index in 0..=max {
        let risk = Risk::ALL[index];
        let color = p.risk[index];
        let lit = index <= level;
        let chosen = index == level;
        // How many a click on "Apply" would turn on up to here.
        let count = candidates(rows, journal, index, app.optimize.include_manual)
            .0
            .len();
        let key: SharedString = format!("opt-level-{index}").into();
        let rest = Rest {
            bg: if chosen {
                tint(p.surface, color, 0.17)
            } else if lit {
                tint(p.surface, color, 0.08)
            } else {
                p.surface
            },
            border: if chosen {
                color
            } else if lit {
                color.opacity(0.4)
            } else {
                p.border_strong
            },
            shadow: if chosen {
                vec![glow_shadow(color.opacity(0.33 * p.glow_factor), 20., false)]
            } else {
                Vec::new()
            },
        };
        let tip: SharedString = if index == max {
            tr.opt_bulk_all_levels.into()
        } else {
            format!(
                "{} {}",
                tr.opt_bulk_up_to,
                tr.risk_names[index].to_lowercase()
            )
            .into()
        };
        let element = h_flex()
            .id(ElementId::Name(key.clone()))
            .role(Role::RadioButton)
            .aria_label(tr.risk_names[index])
            .h(size_px(38.))
            .justify_center()
            .items_center()
            .gap(size_px(7.))
            .rounded(px(R_CONTROL))
            .border_1()
            .cursor_pointer()
            .text_size(text_px(13.))
            .font_weight(FontWeight::BOLD)
            .text_color(if lit { p.text } else { p.dim })
            .child(
                Icon::new(risk_icon(risk))
                    .size(size_px(15.))
                    .text_color(if lit { color } else { p.dim }),
            )
            .child(tr.risk_names[index])
            .when(count > 0, |level| {
                level.child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(count.to_string()),
                )
            })
            .safe_tooltip(cx, move |window, cx| {
                Tooltip::new(tip.clone()).build(window, cx)
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.optimize.bulk_confirm = false;
                settings_store::save_view(cx, |s| s.optimize.apply_level = index as u8);
            }));
        let element = glow(element, key, GlowKind::CardIn(color), rest, ui, cx);
        let place = div().w_full().child(element);
        levels = levels.child(if lit {
            light_level(
                place,
                ElementId::Name(format!("opt-level-lit-{level}-{index}").into()),
                index,
                m,
            )
        } else {
            place.into_any_element()
        });
    }
    // Under the levels, a bar filled up to the chosen one in their colors.
    let filled = (level + 1) as f32 / (max + 1) as f32;
    let bar = div()
        .relative()
        .h(size_px(4.))
        .w_full()
        .rounded_full()
        .bg(p.track)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(relative(filled))
                .rounded_full()
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(p.risk[0], 0.),
                    linear_color_stop(p.risk[level], 1.),
                ))
                .shadow(vec![glow_shadow(
                    p.risk[level].opacity(0.6 * p.glow_factor),
                    12.,
                    false,
                )]),
        );
    let choose = v_flex()
        .flex_1()
        .min_w(size_px(280.))
        .gap(size_px(10.))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.muted)
                .child(tr.opt_bulk_choose),
        )
        .child(levels)
        .child(bar);

    // The button, and the switch that also takes back what the user switched off.
    let action = if ids.is_empty() {
        h_flex()
            .h(size_px(40.))
            .justify_center()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .border_color(p.border)
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(p.dim)
            .child(tr.opt_bulk_nothing)
            .into_any_element()
    } else {
        // In the color of the chosen level, like the bar beside it.
        let ui = &Ui {
            p: p.risk_button(level),
            m,
            hover: ui.hover.clone(),
            scroll: ui.scroll.clone(),
        };
        button(
            "opt-bulk-apply",
            format!("{} {}", tr.opt_bulk_apply, ids.len()),
            Some(IconName::Zap),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.optimize.bulk_confirm = true;
                cx.notify();
            }),
            ui,
            cx,
        )
    };
    let include = (manual > 0).then(|| {
        let toggle: Toggle = Rc::new(|this: &mut AflaApp, _, cx| {
            this.optimize.include_manual = !this.optimize.include_manual;
            cx.notify();
        });
        h_flex()
            .gap(size_px(10.))
            .items_center()
            .child(switch_over(
                "opt-bulk-manual",
                app.optimize.include_manual,
                toggle,
                ui,
                cx,
            ))
            // Wraps inside the column instead of running past its edge.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(p.muted)
                    .child(if manual == 1 {
                        tr.opt_bulk_manual_one
                    } else {
                        tr.opt_bulk_manual_many
                    }),
            )
    });
    let act = v_flex()
        .w(size_px(240.))
        .flex_shrink_0()
        .gap(size_px(10.))
        .child(action)
        .when(ids.is_empty(), |column| {
            let why = if manual > 0 {
                texts::NOTHING_BY_HAND
            } else {
                texts::NOTHING_LEFT
            };
            column.child(
                div()
                    .text_xs()
                    .text_color(p.muted)
                    .child(why[s.language as usize]),
            )
        })
        .children(include);

    h_flex()
        .flex_wrap()
        .items_center()
        .gap(size_px(32.))
        .px(size_px(22.))
        .py(size_px(18.))
        .rounded(px(R_PANEL + 2.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadow())
        .child(about)
        .child(choose)
        .child(act)
}

// ---------------------------------------------------------------- Bar

/// The bar pinned at the top: filters with their counts, what waits for a
/// restart and the button that does it, the counters, the view.
#[allow(clippy::too_many_arguments)]
fn sticky_bar(
    app: &AflaApp,
    rows: &[Row],
    every: &[Row],
    filter: TweakFilter,
    layout: ViewLayout,
    s: Settings,
    tr: &'static Tr,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let mode = s.mode;
    let filters = TweakFilter::of_mode(mode)
        .iter()
        .map(|&f| {
            let (label, icon) = match f {
                TweakFilter::All => (tr.opt_filter_all, IconName::List),
                TweakFilter::On => (tr.opt_filter_on, IconName::CircleCheck),
                TweakFilter::ByAfla => (tr.opt_filter_by_afla, IconName::BadgeCheck),
                TweakFilter::AlreadyOn => (tr.opt_filter_already, IconName::CircleCheck),
                TweakFilter::Off => (tr.opt_filter_off, IconName::Circle),
                TweakFilter::Reverted => (tr.opt_filter_reverted, IconName::RotateCcw),
            };
            let count = rows.iter().filter(|row| listed(f, row, mode)).count();
            (f, SharedString::from(label), Some(icon), count)
        })
        .collect();
    let filters = segmented_with_counts("opt-filter", filters, filter, ui, cx, |f, cx| {
        settings_store::save_view(cx, |s| s.optimize.filter = f)
    });

    // Switched on by the app and not working yet: after a new sign-in, a
    // restart, or File Explorer's restart when it failed.
    let explorer_waiting = cx
        .try_global::<settings_store::ExplorerWaiting>()
        .is_some_and(|waiting| waiting.0);
    let mut waiting = [0usize; 3];
    for row in rows.iter().filter(|row| row.on()) {
        let Some(applied) = row.applied else {
            continue;
        };
        let effect = row.id.takes_effect();
        match effect {
            Effect::ExplorerRestart if explorer_waiting => waiting[2] += 1,
            Effect::NextSignIn if effect.waits(applied, app.optimize.boot, app.optimize.signin) => {
                waiting[0] += 1
            }
            Effect::NextRestart
                if effect.waits(applied, app.optimize.boot, app.optimize.signin) =>
            {
                waiting[1] += 1
            }
            _ => {}
        }
    }
    let total_waiting: usize = waiting.iter().sum();
    let pending = (total_waiting > 0).then(|| pending_pill(waiting, tr, ui, cx));
    // A restart also brings the sign-in and File Explorer.
    let reboot = (total_waiting > 0).then(|| {
        button(
            "opt-reboot",
            tr.opt_reboot,
            Some(IconName::Power),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.optimize.reboot_confirm = true;
                cx.notify();
            }),
            ui,
            cx,
        )
    });

    let (by_afla, already_on) = on_counts(rows);
    let total = rows.len().max(1);
    let counter = |id: &'static str, count: usize, color: Hsla, text: Hsla, tip: &'static str| {
        h_flex()
            .id(id)
            .gap(size_px(6.))
            .items_center()
            .text_xs()
            .text_color(p.muted)
            .child(div().w(size_px(44.)).child(usage_bar(
                count as f32 / total as f32 * 100.,
                color,
                4.,
                &p,
            )))
            .child(
                h_flex()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(text)
                            .child(count.to_string()),
                    )
                    .child(format!("/{}", rows.len())),
            )
            .safe_tooltip(cx, move |window, cx| Tooltip::new(tip).build(window, cx))
    };
    // In a box like the view choice next to it, instead of between rules.
    let counters = h_flex()
        .h(size_px(38.))
        .px_3()
        .gap_4()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .border_color(p.border)
        .bg(p.background)
        .child(counter(
            "opt-count-afla",
            by_afla,
            p.accent,
            p.accent_text,
            tr.opt_count_afla,
        ))
        .child(counter(
            "opt-count-on",
            already_on,
            p.green,
            p.green_text,
            tr.opt_count_windows,
        ));

    let layouts =
        crate::widgets::layout_choice("optimize-layout", layout, ui, tr, cx, |layout, cx| {
            settings_store::save_view(cx, |s| s.optimize_layout = layout)
        });
    let labels = view_toggle(
        "opt-labels",
        IconName::Tag,
        tr.opt_labels,
        s.optimize.labels(mode),
        cx.listener(move |_, _: &ClickEvent, _, cx| {
            settings_store::save_view(cx, |s| match mode {
                UiMode::Base => s.optimize.labels_base = !s.optimize.labels_base,
                UiMode::Pro => s.optimize.labels_pro = !s.optimize.labels_pro,
            })
        }),
        ui,
        cx,
    );

    let mut groups = vec![(
        None,
        SharedString::from(tr.opt_every_category),
        Some(IconName::LayoutGrid),
        every.len(),
    )];
    for (category, name) in TweakCategory::ALL.into_iter().zip(tr.opt_sections) {
        let count = every
            .iter()
            .filter(|row| row.id.category() == category)
            .count();
        let icon = Some(category_icon(category));
        groups.push((Some(category), name.into(), icon, count));
    }
    let groups = segmented_with_counts(
        "opt-category",
        groups,
        s.optimize.category,
        ui,
        cx,
        |category, cx| settings_store::save_view(cx, |s| s.optimize.category = category),
    );

    h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .gap(size_px(10.))
        .py(size_px(10.))
        .bg(p.background)
        .child(h_flex().w_full().child(groups))
        .child(filters)
        .child(div().flex_1())
        .children(pending)
        .children(reboot)
        .child(counters)
        .child(
            h_flex()
                .gap(size_px(6.))
                .items_center()
                .child(layouts)
                .child(labels),
        )
        .into_any_element()
}

/// How many optimizations wait, and for what under the mouse.
fn pending_pill(
    waiting: [usize; 3],
    tr: &'static Tr,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let amber = p.risk[2];
    let key: SharedString = "opt-pending".into();
    let open = ui.hover.is(&key);
    let listen = key.clone();
    let reasons = [
        (tr.opt_wait_signin, IconName::LogIn),
        (tr.opt_wait_restart, IconName::Power),
        (tr.opt_wait_explorer, IconName::RefreshCw),
    ];
    let list = open.then(|| {
        let panel = floating_panel(&p)
            .w(size_px(280.))
            .p_3()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(p.muted)
                    .child(tr.opt_pending_title),
            )
            .children(
                reasons
                    .into_iter()
                    .zip(waiting)
                    .filter(|(_, n)| *n > 0)
                    .map(|((text, icon), n)| {
                        h_flex()
                            .gap(size_px(9.))
                            .items_center()
                            .text_sm()
                            .child(Icon::new(icon).size(size_px(15.)).text_color(amber))
                            .child(div().flex_1().child(text))
                            .child(div().font_weight(FontWeight::BOLD).child(n.to_string()))
                    }),
            );
        deferred(div().absolute().top(size_px(44.)).right_0().child(panel)).with_priority(3)
    });
    let total: usize = waiting.iter().sum();
    div()
        .relative()
        .child(
            h_flex()
                .id("opt-pending")
                .role(Role::Status)
                .h(size_px(38.))
                .px(size_px(13.))
                .gap_2()
                .items_center()
                .rounded(px(R_TILE))
                .bg(tint(p.background, amber, 0.08))
                .border_1()
                .border_color(amber.opacity(0.28))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(amber)
                .child(
                    Icon::new(IconName::Hourglass)
                        .size(size_px(15.))
                        .text_color(amber),
                )
                .child(format!("{total} {}", tr.opt_pending))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if this.hover_mut().set(listen.clone(), *hovered) {
                        cx.notify();
                    }
                })),
        )
        .children(list)
        .into_any_element()
}

/// A button that stays lit while its choice is on (the badges' names).
fn view_toggle(
    key: &'static str,
    icon: IconName,
    label: &'static str,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let rest = if on {
        Rest {
            bg: p.selected,
            border: p.border_strong,
            shadow: Vec::new(),
        }
    } else {
        Rest::on(p.background)
    };
    let element = div()
        .id(key)
        .role(Role::Switch)
        .aria_label(label)
        .size(size_px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .cursor_pointer()
        .child(
            Icon::new(icon)
                .size(size_px(16.))
                .text_color(if on || ui.hover.is(key) {
                    p.accent
                } else {
                    p.muted
                }),
        )
        .safe_tooltip(cx, move |window, cx| Tooltip::new(label).build(window, cx))
        .on_click(on_click);
    glow(element, key, GlowKind::Control, rest, ui, cx)
}

// ---------------------------------------------------------------- Cards

/// What an optimization's card shows, apart from where its state comes from:
/// the Optimization page passes the state read from Windows and the real
/// switch; the design catalog passes made-up ones, so it never touches Windows.
pub struct TweakCardLook {
    pub id: TweakId,
    /// The card's key: its hover and the search's highlight.
    pub key: String,
    pub switch_key: String,
    pub risk: Risk,
    pub state: Result<bool, String>,
    /// Its original is saved: on, the app switched it on; off, Windows put it back.
    pub by_afla: bool,
    /// A search just landed on it.
    pub highlighted: bool,
    pub toggle: Toggle,
    /// Written with the administrator (a lock, in Pro mode).
    pub admin: bool,
    /// The badges show their names.
    pub labels: bool,
    /// A click on it opens its details; `None` in the catalog.
    pub open: Option<Toggle>,
    /// It rises into place: what makes the cards rise again, and its turn
    /// (none once it stands there).
    pub rise: Option<(SharedString, Option<usize>)>,
    /// "Apply in one go" turned it on: which time, and its turn in the sweep.
    pub sweep: Option<(u32, usize)>,
    /// The first row of a list has no line above it.
    pub first: bool,
}

/// Draws an optimization: a row of a list, a card or a tile (see [`TweakCardLook`]).
pub fn tweak_card_view(
    look: TweakCardLook,
    layout: ViewLayout,
    s: Settings,
    tr: &'static Tr,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let TweakCardLook {
        id,
        key,
        switch_key,
        risk,
        state,
        by_afla,
        highlighted,
        toggle,
        admin,
        labels,
        open,
        rise,
        sweep,
        first,
    } = look;
    let pro = s.mode == UiMode::Pro;
    let light = p.risk_glow[risk.index()];
    let title = tweak_text(id, s.language).0;
    let description = tweak_description(id, s);
    let readable = state.is_ok();
    let on = matches!(state, Ok(true));
    let reverted = by_afla && matches!(state, Ok(false));

    // The icon: red while the optimization is on.
    let (box_size, icon_size) = match layout {
        ViewLayout::List if pro => (40., 19.),
        ViewLayout::List => (44., 21.),
        ViewLayout::Grid => (48., 23.),
        ViewLayout::Tiles => (36., 18.),
    };
    let icon = div()
        .size(size_px(box_size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(R_TILE))
        .border_1()
        .bg(if on {
            tint(p.surface, p.accent, 0.12)
        } else {
            p.raised
        })
        .border_color(if on {
            p.accent.opacity(0.35)
        } else {
            p.border_strong
        })
        .when(on, |icon| {
            icon.shadow(vec![glow_shadow(
                p.accent.opacity(0.45 * p.glow_factor),
                18.,
                false,
            )])
        })
        .child(
            Icon::new(tweak_icon(id))
                .size(size_px(icon_size))
                .text_color(if on { p.accent_text } else { p.muted }),
        );

    // Name and explanation, cut where the view has no room: then whole in a tooltip.
    let (name_lines, text_lines, long_text) = match layout {
        ViewLayout::List => (1, 1, 70),
        ViewLayout::Grid => (2, 3, 120),
        ViewLayout::Tiles => (2, 2, 60),
    };
    let name = div()
        .id(id2("tweak-name", &key))
        .text_size(text_px(15.))
        .line_height(text_px(19.5))
        .font_weight(FontWeight::BOLD)
        .map(|name| {
            if name_lines == 1 {
                name.truncate()
            } else {
                // Always the same height, so the explanations below line up.
                name.h(size_px(19.5 * name_lines as f32))
                    .text_ellipsis()
                    .line_clamp(name_lines)
            }
        })
        .child(title)
        .when(title.chars().count() > long_text / 2, |name| {
            name.safe_tooltip(cx, move |window, cx| Tooltip::new(title).build(window, cx))
        });
    let text = div()
        .id(id2("tweak-text", &key))
        .text_size(text_px(13.))
        .line_height(text_px(19.5))
        .text_color(p.muted)
        .map(|text| {
            if text_lines == 1 {
                text.truncate()
            } else {
                text.min_h(size_px(19.5 * text_lines as f32))
                    .text_ellipsis()
                    .line_clamp(text_lines)
            }
        })
        .child(description.clone())
        .when(description.chars().count() > long_text, |text| {
            text.safe_tooltip(cx, move |window, cx| {
                Tooltip::new(description.clone()).build(window, cx)
            })
        });

    let mut words = v_flex()
        .flex_1()
        .min_w_0()
        .gap(size_px(6.))
        .child(name)
        .child(text);
    if let Err(error) = &state {
        let message = match s.mode {
            UiMode::Base => tr.opt_state_unknown.to_string(),
            UiMode::Pro => format!("{} {error}", tr.operation_failed),
        };
        words = words.child(div().text_xs().text_color(p.danger_text).child(message));
    }
    let key_line =
        (shows_writes(s) && layout == ViewLayout::List).then(|| key_line(id, on, &key, &p, cx));
    words = words.child(
        h_flex()
            .flex_wrap()
            .items_center()
            .gap_x(size_px(14.))
            .gap_y(size_px(6.))
            .mt_auto()
            .min_h(size_px(18.))
            .child(badges(
                id,
                &key,
                risk,
                on,
                by_afla,
                admin && pro,
                labels,
                layout == ViewLayout::Tiles,
                tr,
                &p,
                cx,
            ))
            .children(key_line),
    );

    let control = if readable {
        switch_over(switch_key, on, toggle.clone(), ui, cx)
    } else {
        div().into_any_element()
    };
    let reapply = (reverted && layout != ViewLayout::Tiles).then(|| {
        let toggle = toggle.clone();
        small_button(
            id2("tweak-reapply", &key).to_string(),
            tr.opt_reapply,
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, window, cx| toggle(this, window, cx)),
            ui,
            cx,
        )
    });

    let body = match layout {
        ViewLayout::List => h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_4()
            .child(icon)
            .child(words)
            .children(reapply)
            .child(control),
        ViewLayout::Grid => v_flex()
            .flex_1()
            .min_w_0()
            .gap(size_px(14.))
            .child(
                h_flex()
                    .justify_between()
                    .items_start()
                    .child(icon)
                    .child(control),
            )
            .child(words)
            .children(reapply.map(|button| h_flex().child(button))),
        ViewLayout::Tiles => h_flex()
            .flex_1()
            .min_w_0()
            .items_start()
            .gap_3()
            .child(icon)
            .child(words)
            .child(control),
    };

    // The card: a row of the list's panel, or a panel of its own whose edge
    // and corner glow in the risk level's color under the mouse.
    let lit = ui.hover.level(&key);
    let element = div()
        .id(ElementId::Name(key.clone().into()))
        .relative()
        .overflow_hidden()
        .w_full()
        .flex()
        .role(Role::Button)
        .aria_label(title)
        .when_some(open, |card, open| {
            card.cursor_pointer().on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| open(this, window, cx)),
            )
        })
        .when(layout != ViewLayout::List && lit > 0., |card| {
            card.child(
                svg()
                    .path(halo_path(HALO_RADIUS))
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .size(px(CORNER_SIZE))
                    .text_color(light.opacity(HALO_LIT * lit)),
            )
        })
        .children(sweep_light(sweep, &key, &p, m))
        .child(body);
    let card = match layout {
        ViewLayout::List => element
            .px(size_px(20.))
            .py(size_px(14.))
            .when(!first, |row| row.border_t_1().border_color(p.border))
            .bg(if lit > 0. { p.raised } else { p.surface })
            .on_hover({
                let key: SharedString = key.clone().into();
                cx.listener(move |this, hovered: &bool, _, cx| {
                    if this.hover_mut().set(key.clone(), *hovered) {
                        cx.notify();
                    }
                })
            })
            .into_any_element(),
        _ => {
            let element = element
                .h_full()
                .p(size_px(if layout == ViewLayout::Grid { 20. } else { 14. }))
                .rounded(px(R_TILE))
                .border_1();
            glow(
                element,
                key.clone(),
                GlowKind::CardIn(light),
                Rest::panel(&p),
                ui,
                cx,
            )
        }
    };

    // After a search, a red light around it shows where it landed.
    let place = div()
        .w_full()
        .when(layout != ViewLayout::List, |place| place.h_full())
        .when(layout != ViewLayout::List, |place| {
            place.rounded(px(R_TILE))
        })
        .child(card);
    let place = div()
        .w_full()
        .when(layout != ViewLayout::List, |place| place.h_full())
        .child(flash_card(place, &key, highlighted, &p, m));
    rise_into_place(place, rise, &key, m)
}

/// After a change of level, the lit levels light up from the first, 70 ms
/// apart (only with All animations). A new `id` lights them again.
pub(crate) fn light_level(
    place: Div,
    id: ElementId,
    index: usize,
    m: crate::motion::Motion,
) -> AnyElement {
    if !m.full() {
        return place.into_any_element();
    }
    let delay = index as f32 * OPT_LEVEL_STAGGER_MS;
    place
        .with_animation(
            id,
            Animation::new(m.ms(delay + OPT_LEVEL_MS)),
            move |place, t| {
                place.opacity(0.45 + 0.55 * ease_out(after_delay(t, delay, OPT_LEVEL_MS)))
            },
        )
        .into_any_element()
}

/// The optimizations rise 8 px into place one after the other when the page
/// opens or the filter or view changes; with Minimal they only fade in.
pub(crate) fn rise_into_place(
    place: Div,
    rise: Option<(SharedString, Option<usize>)>,
    key: &str,
    m: crate::motion::Motion,
) -> AnyElement {
    let Some((reason, turn)) = rise else {
        return place.into_any_element();
    };
    if m.off() {
        return place.into_any_element();
    }
    // The same id once it stands: what is inside keeps its own animations.
    let id = ElementId::Name(format!("opt-rise-{reason}-{key}").into());
    let Some(turn) = turn else {
        return place.id(id).into_any_element();
    };
    let length = if m.full() {
        OPT_RISE_MS.0
    } else {
        OPT_RISE_MS.1
    };
    let delay = turn.min(OPT_STAGGER_MAX) as f32 * OPT_STAGGER_MS;
    let full = m.full();
    place
        .relative()
        .with_animation(id, Animation::new(m.ms(delay + length)), move |place, t| {
            let t = ease_out(after_delay(t, delay, length));
            place
                .opacity(t)
                .top(size_px(if full { OPT_RISE * (1. - t) } else { 0. }))
        })
        .into_any_element()
}

/// After "apply in one go", a red light crosses each optimization it turned
/// on, 110 ms after the one before.
pub(crate) fn sweep_light(
    sweep: Option<(u32, usize)>,
    key: &str,
    p: &crate::theme::Palette,
    m: crate::motion::Motion,
) -> Option<AnyElement> {
    let (number, turn) = sweep?;
    if !m.full() {
        return None;
    }
    let red = p.accent;
    let half = |from: f32, to: f32| {
        div().w(relative(0.5)).h_full().bg(linear_gradient(
            90.,
            linear_color_stop(red.opacity(from), 0.),
            linear_color_stop(red.opacity(to), 1.),
        ))
    };
    let delay = turn as f32 * OPT_SWEEP_STEP_MS;
    Some(
        h_flex()
            .absolute()
            .top_0()
            .h_full()
            .w(relative(0.45))
            .left(relative(-0.45))
            .child(half(0., 0.16))
            .child(half(0.16, 0.))
            .with_animation(
                ElementId::Name(format!("opt-sweep-{number}-{key}").into()),
                Animation::new(m.ms(delay + OPT_SWEEP_MS)),
                move |light, t| {
                    let t = after_delay(t, delay, OPT_SWEEP_MS);
                    light
                        .left(relative(-0.45 + 1.45 * ease_out(t)))
                        .opacity(if t <= 0. || t >= 1. { 0. } else { 1. })
                },
            )
            .into_any_element(),
    )
}

/// The small badges under an optimization: risk, when it works, switched on
/// by the app, the administrator (Pro), put back by Windows. Their names show
/// when the user wants them; the tooltip always says it.
#[allow(clippy::too_many_arguments)]
fn badges(
    id: TweakId,
    key: &str,
    risk: Risk,
    on: bool,
    by_afla: bool,
    admin: bool,
    labels: bool,
    // Tiles: with their names, one under the other, never side by side.
    stacked: bool,
    tr: &'static Tr,
    p: &crate::theme::Palette,
    cx: &mut Context<AflaApp>,
) -> Div {
    let effect = id.takes_effect();
    let (when, when_icon) = effect_info(effect, tr);
    let amber = p.risk[2];
    // (name, icon, icon color, name color, tooltip, name shown)
    let mut list: Vec<(&str, IconName, Hsla, Hsla, &'static str, bool)> = vec![
        (
            "risk",
            risk_icon(risk),
            p.risk[risk.index()],
            p.muted,
            tr.risk_descs[risk.index()],
            true,
        ),
        (
            "when",
            when_icon,
            if effect == Effect::ExplorerRestart {
                amber
            } else {
                p.dim
            },
            p.dim,
            when,
            true,
        ),
    ];
    if on && by_afla {
        list.push((
            "afla",
            IconName::BadgeCheck,
            p.accent_text,
            p.accent_text,
            tr.opt_by_afla,
            true,
        ));
    }
    if admin {
        list.push(("admin", IconName::Lock, amber, p.dim, tr.opt_admin, false));
    }
    if !on && by_afla {
        list.push((
            "reverted",
            IconName::RotateCcw,
            amber,
            amber,
            tr.opt_reverted,
            true,
        ));
    }
    let names = [
        tr.risk_names[risk.index()],
        when,
        tr.opt_filter_by_afla,
        tr.opt_admin,
        tr.opt_reverted,
    ];
    let row = if stacked && labels {
        v_flex().items_start()
    } else {
        h_flex().flex_wrap().items_center()
    };
    row.gap_x(size_px(14.))
        .gap_y(size_px(6.))
        .children(
            list.into_iter()
                .map(|(kind, icon, color, text, tip, named)| {
                    let name = match kind {
                        "risk" => names[0],
                        "when" => names[1],
                        "afla" => names[2],
                        "admin" => names[3],
                        _ => names[4],
                    };
                    h_flex()
                        .id(id2(&format!("badge-{kind}"), key))
                        .role(Role::Image)
                        .aria_label(tip)
                        .gap(size_px(5.))
                        .items_center()
                        .child(Icon::new(icon).size(size_px(14.)).text_color(color))
                        .when(labels && named, |badge| {
                            badge.child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text)
                                    .whitespace_nowrap()
                                    .child(name),
                            )
                        })
                        .safe_tooltip(cx, move |window, cx| Tooltip::new(tip).build(window, cx))
                }),
        )
}

/// What an optimization writes in Windows is shown in Pro, but not with the
/// simple explanations (the user's request, 22/12/2026).
fn shows_writes(s: Settings) -> bool {
    s.mode == UiMode::Pro && s.explain != ExplainLevel::Simple
}

/// Pro mode, list: the value the optimization writes, from what to what; the
/// key in the tooltip.
fn key_line(
    id: TweakId,
    on: bool,
    key: &str,
    p: &crate::theme::Palette,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    // System settings are not registry values: shown as text.
    let Some(tweak) = catalog(id).filter(|tweak| tweak.only_registry()) else {
        return div()
            .font_family(MONO)
            .text_xs()
            .text_color(p.dim)
            .child(afla_system::tweaks::technical(id))
            .into_any_element();
    };
    let Some(op) = tweak.ops.first() else {
        return div().into_any_element();
    };
    let name = if op.name.is_empty() { "@" } else { op.name };
    let more = match tweak.ops.len() {
        1 => String::new(),
        n => format!(" +{}", n - 1),
    };
    let now = if on {
        value_text(&op.on)
    } else {
        op.off.as_ref().map_or_else(|| "—".to_string(), value_text)
    };
    // As the optimizations without a catalog entry show it: where, which
    // value and what it holds; while off, also what it becomes.
    let full: SharedString = format!(r"{}\{}", op.root.hive(), op.path).into();
    h_flex()
        .id(id2("tweak-key", key))
        .min_w_0()
        .gap(size_px(5.))
        .font_family(MONO)
        .text_size(text_px(11.5))
        .text_color(p.muted)
        .child(div().min_w_0().truncate().child(full.clone()))
        .child(div().flex_shrink_0().text_color(p.dim).child("·"))
        .child(
            div()
                .flex_shrink_0()
                .whitespace_nowrap()
                .child(format!("{name} = {now}{more}")),
        )
        .when(!on, |line| {
            line.child(
                div()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .text_color(p.accent_text)
                    .child(format!("→ {}", value_text(&op.on))),
            )
        })
        .safe_tooltip(cx, move |window, cx| {
            Tooltip::new(full.clone()).build(window, cx)
        })
        .into_any_element()
}

// ---------------------------------------------------------------- Dialogs

/// The dialog of the Optimization page that is open, if any: the restart,
/// "apply in one go" or an optimization's details.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    if app.optimize.reboot_confirm {
        return Some(reboot_dialog(ui, tr, cx));
    }
    if app.optimize.restore_confirm {
        return Some(restore_dialog(ui, tr, cx));
    }
    if app.optimize.bulk_confirm || app.optimize.import.is_some() {
        return Some(bulk_dialog(app, ui, tr, s, cx));
    }
    let id = app.optimize.detail?;
    Some(detail_dialog(app, id, ui, tr, s, cx))
}

fn reboot_dialog(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let close = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
        this.optimize.reboot_confirm = false;
        cx.notify();
    };
    let panel = card(&p)
        .id("opt-reboot-dialog")
        .role(Role::AlertDialog)
        .w(size_px(480.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Power, p.risk[2], 40., &p))
                .child(section_title(tr.opt_reboot_title)),
        )
        .child(body_text(tr.opt_reboot_text, &p))
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .child(button(
                    "opt-reboot-cancel",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
                    ui,
                    cx,
                ))
                .child(button(
                    "opt-reboot-yes",
                    tr.opt_reboot_yes,
                    Some(IconName::Power),
                    ButtonKind::Danger,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.optimize.reboot_confirm = false;
                        settings_store::restart_pc(cx);
                        cx.notify();
                    }),
                    ui,
                    cx,
                )),
        );
    crate::app::modal(
        "opt-reboot-backdrop",
        panel,
        cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
    )
}

fn restore_dialog(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let close = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
        this.optimize.restore_confirm = false;
        cx.notify();
    };
    let panel = card(&p)
        .id("opt-restore-dialog")
        .role(Role::AlertDialog)
        .w(size_px(480.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Undo2, p.accent, 40., &p))
                .child(section_title(tr.opt_restore_title)),
        )
        .child(body_text(tr.opt_restore_text, &p))
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .child(button(
                    "opt-restore-cancel",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
                    ui,
                    cx,
                ))
                .child(button(
                    "opt-restore-yes",
                    tr.opt_restore_all,
                    Some(IconName::Undo2),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.optimize.restore_confirm = false;
                        settings_store::restore_all_tweaks(cx);
                        this.refresh_tweaks();
                        cx.notify();
                    }),
                    ui,
                    cx,
                )),
        );
    crate::app::modal(
        "opt-restore-backdrop",
        panel,
        cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
    )
}

fn bulk_dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let import = app.optimize.import.as_ref();
    let ids = match import {
        Some(plan) => plan.apply.clone(),
        None => {
            let journal = tweak_journal(cx);
            let rows = rows(app, &journal, s.mode);
            let level = s.optimize.apply_level_in(s.mode);
            candidates(&rows, &journal, level, app.optimize.include_manual).0
        }
    };
    let at = s.language as usize;
    let (title, text) = match import {
        Some(_) => (texts::TWEAK_ASK[at], texts::TWEAK_ASK_TEXT[at]),
        None => (tr.opt_bulk_title, tr.opt_bulk_confirm),
    };
    let notes = import.map(|plan| import_notes(plan, s, &p));
    let close = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
        this.optimize.bulk_confirm = false;
        this.optimize.import = None;
        cx.notify();
    };
    let chips = ids.iter().enumerate().map(|(turn, &id)| {
        let risk = id.risk();
        let chip = h_flex()
            .h(size_px(28.))
            .px(size_px(11.))
            .gap(size_px(7.))
            .items_center()
            .rounded_full()
            .bg(p.background)
            .border_1()
            .border_color(p.border)
            .text_xs()
            .child(
                Icon::new(risk_icon(risk))
                    .size(size_px(13.))
                    .text_color(p.risk[risk.index()]),
            )
            .child(tweak_text(id, s.language).0);
        if m.full() {
            let delay = turn.min(OPT_STAGGER_MAX) as f32 * 30.;
            chip.with_animation(
                ElementId::Name(format!("opt-bulk-chip-{}", id.key()).into()),
                Animation::new(m.ms(delay + OPT_LEVEL_MS)),
                move |chip, t| chip.opacity(ease_out(after_delay(t, delay, OPT_LEVEL_MS))),
            )
            .into_any_element()
        } else {
            chip.into_any_element()
        }
    });
    let confirm_ids = ids.clone();
    let panel = card(&p)
        .id("opt-bulk-dialog")
        .role(Role::Dialog)
        .w(size_px(540.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Zap, p.accent, 40., &p))
                .child(section_title(title)),
        )
        .child(body_text(text, &p))
        // Seven rows of chips at most, then the list scrolls with its rail.
        .child(
            div().max_h(size_px(BULK_LIST_HEIGHT)).child(scroll_frame(
                "opt-bulk-list",
                div()
                    .id("opt-bulk-list")
                    .max_h(size_px(BULK_LIST_HEIGHT))
                    .overflow_y_scroll()
                    .track_scroll(&app.optimize.bulk_scroll)
                    .child(h_flex().flex_wrap().gap(size_px(6.)).children(chips)),
                &app.optimize.bulk_scroll,
            )),
        )
        .children(notes)
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .child(button(
                    "opt-bulk-cancel",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
                    ui,
                    cx,
                ))
                .child(button(
                    "opt-bulk-yes",
                    format!("{} {}", tr.opt_bulk_apply, ids.len()),
                    Some(IconName::Zap),
                    ButtonKind::Primary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        apply_in_one_go(this, confirm_ids.clone(), cx)
                    }),
                    ui,
                    cx,
                )),
        );
    crate::app::modal(
        "opt-bulk-backdrop",
        panel,
        cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
    )
}

/// What of the file needs a second look, and what stays out.
fn import_notes(plan: &ImportPlan, s: Settings, p: &Palette) -> Div {
    let at = s.language as usize;
    let names = |ids: &[TweakId]| {
        ids.iter()
            .map(|&id| tweak_text(id, s.language).0)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let careful: Vec<TweakId> = plan
        .apply
        .iter()
        .copied()
        .filter(|id| ONE_BY_ONE.contains(id))
        .collect();
    let mut notes = v_flex().gap_1().text_xs().text_color(p.muted);
    if !careful.is_empty() {
        notes = notes.child(
            div()
                .pb_1()
                .text_sm()
                .text_color(p.text)
                .child(texts::TWEAK_ASK_CAREFUL[at].replace("{names}", &names(&careful))),
        );
    }
    let count = |text: Both, count: usize| {
        (count > 0).then(|| text[at].replace("{count}", &count.to_string()))
    };
    let list = |text: Both, ids: &[TweakId]| {
        (!ids.is_empty()).then(|| text[at].replace("{names}", &names(ids)))
    };
    notes.children(
        [
            count(texts::TWEAK_SKIP_ON, plan.on),
            list(texts::TWEAK_SKIP_PRO, &plan.pro),
            list(texts::TWEAK_SKIP_ABSENT, &plan.absent),
            count(texts::TWEAK_SKIP_UNKNOWN, plan.unknown),
        ]
        .into_iter()
        .flatten()
        .map(|note| div().child(note)),
    )
}

/// "Export optimizations": a file with every optimization that is on in this
/// PC, whoever turned it on.
pub fn export_button(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    button(
        "tweaks-export",
        texts::TWEAK_EXPORT[at],
        Some(IconName::Upload),
        ButtonKind::Secondary,
        cx.listener(move |_, _: &ClickEvent, _, cx| export(at, cx)),
        ui,
        cx,
    )
}

/// "Import optimizations": reads such a file, shows what it would turn on and
/// turns it all on after a yes.
pub fn import_button(ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    button(
        "tweaks-import",
        texts::TWEAK_IMPORT[at],
        Some(IconName::Download),
        ButtonKind::Secondary,
        cx.listener(move |_, _: &ClickEvent, _, cx| import(at, cx)),
        ui,
        cx,
    )
}

fn export(at: usize, cx: &mut Context<AflaApp>) {
    let on: Vec<TweakId> = TweakId::ALL
        .into_iter()
        .filter(|&id| afla_system::tweaks::is_applied(id) == Ok(true))
        .collect();
    if on.is_empty() {
        settings_store::set_notice(cx, texts::TWEAK_NONE[at], true);
        return;
    }
    let name = format!(
        "AFLA-TWEAKS-tweak-{}.json",
        chrono::Local::now().format("%Y%m%d")
    );
    let receiver = cx.prompt_for_new_path(&settings_store::documents_dir(), Some(&name));
    cx.spawn(async move |_, cx| {
        let Ok(Ok(Some(path))) = receiver.await else {
            return;
        };
        let text = tweak_file::to_json(&on, env!("CARGO_PKG_VERSION"), settings_store::now_unix());
        cx.update(|cx| match settings_store::write(&path, &text) {
            Ok(()) => settings_store::set_notice_in(
                cx,
                LogTag::Backup,
                texts::TWEAK_EXPORTED[at]
                    .replace("{count}", &on.len().to_string())
                    .replace("{path}", &path.display().to_string()),
                true,
            ),
            Err(error) => settings_store::set_failure_in(cx, LogTag::Backup, error),
        });
    })
    .detach();
}

fn import(at: usize, cx: &mut Context<AflaApp>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(texts::TWEAK_IMPORT[at].into()),
    });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let _ = this.update(cx, |app, cx| {
            let tr = crate::i18n::tr(cx);
            let refused = match read_list(&path) {
                Ok(Ok(list)) => {
                    let pro = settings_store::settings(cx).mode == UiMode::Pro;
                    let plan = ImportPlan::new(
                        &list,
                        pro,
                        afla_system::tweaks::is_applied,
                        afla_system::tweaks::on_this_pc,
                    );
                    if !plan.apply.is_empty() || !plan.pro.is_empty() {
                        app.optimize.import = Some(plan);
                        cx.notify();
                        return;
                    }
                    settings_store::set_notice(cx, texts::TWEAK_ALL_ON[at], true);
                    return;
                }
                Ok(Err(BackupError::TooNew)) => tr.backup_too_new.to_string(),
                Ok(Err(BackupError::NotABackup)) => texts::TWEAK_NOT_A_LIST[at].to_string(),
                Err(error) => error.to_string(),
            };
            settings_store::set_notice(cx, refused, false);
        });
    })
    .detach();
}

fn read_list(path: &std::path::Path) -> std::io::Result<Result<TweakList, BackupError>> {
    use std::io::Read as _;
    // One byte more than allowed: a bigger file is not one of these lists,
    // and is never read whole.
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(tweak_file::MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > tweak_file::MAX_BYTES {
        return Ok(Err(BackupError::NotABackup));
    }
    Ok(String::from_utf8(bytes)
        .map_err(|_| BackupError::NotABackup)
        .and_then(|text| tweak_file::from_json(&text)))
}

#[allow(clippy::too_many_arguments)]
fn detail_dialog(
    app: &AflaApp,
    id: TweakId,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let pro = s.mode == UiMode::Pro;
    let journal = tweak_journal(cx);
    let row = rows(app, &journal, s.mode)
        .into_iter()
        .find(|row| row.id == id)
        .unwrap_or(Row {
            id,
            state: Ok(false),
            applied: None,
            elsewhere: false,
        });
    let on = row.on();
    let by_afla = row.by_afla();
    let risk = id.risk();
    let amber = p.risk[2];
    let title = tweak_text(id, s.language).0;
    let description = tweak_description(id, s);
    let close = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
        this.optimize.detail = None;
        this.optimize.copied = None;
        cx.notify();
    };

    // Its state: on by the app (red), already on (green), put back by Windows
    // (amber) or off.
    let chip = match &row.state {
        Ok(true) if by_afla => Some((tr.opt_by_afla, p.accent_text)),
        Ok(true) => Some((tr.opt_state_on, p.green_text)),
        Ok(false) if by_afla => Some((tr.opt_reverted, amber)),
        Ok(false) => Some((tr.opt_state_off, p.muted)),
        Err(_) => None,
    };
    let chip = chip.map(|(text, color)| {
        h_flex()
            .self_start()
            .h(size_px(26.))
            .px(size_px(11.))
            .gap(size_px(7.))
            .items_center()
            .rounded_full()
            .bg(tint(p.surface, color, 0.1))
            .border_1()
            .border_color(color.opacity(0.3))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(
                div()
                    .size(size_px(7.))
                    .rounded_full()
                    .bg(color)
                    .shadow(vec![glow_shadow(
                        color.opacity(0.8 * p.glow_factor),
                        8.,
                        false,
                    )]),
            )
            .child(text)
    });
    let close_button = icon_button(
        "opt-detail-close",
        IconName::X,
        tr.close,
        34.,
        p.surface,
        Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
            close(this, cx)
        }))),
        ui,
        cx,
    );
    let icon = div()
        .size(size_px(64.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(size_px(18.))
        .border_1()
        .bg(if on {
            tint(p.surface, p.accent, 0.13)
        } else {
            p.raised
        })
        .border_color(if on {
            p.accent.opacity(0.45)
        } else {
            p.border_strong
        })
        .when(on, |icon| {
            icon.shadow(vec![glow_shadow(
                p.accent.opacity(0.4 * p.glow_factor),
                40.,
                false,
            )])
        })
        .child(
            Icon::new(tweak_icon(id))
                .size(size_px(30.))
                .text_color(if on { p.accent_text } else { p.muted }),
        );
    let head = h_flex()
        .gap(size_px(18.))
        .items_center()
        .child(icon)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(size_px(6.))
                .child(eyebrow(tr.opt_sections[section_of(id)], &p))
                .child(
                    div()
                        .text_size(text_px(22.))
                        .line_height(text_px(27.5))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(title),
                )
                .children(chip),
        )
        .child(div().self_start().child(close_button));

    // The facts, two by two.
    let (when, when_icon) = effect_info(id.takes_effect(), tr);
    let mut facts = vec![
        (
            tr.opt_fact_risk,
            tr.risk_names[risk.index()],
            risk_icon(risk),
            p.risk[risk.index()],
        ),
        (
            tr.opt_fact_when,
            when,
            when_icon,
            if id.takes_effect() == Effect::ExplorerRestart {
                amber
            } else {
                p.muted
            },
        ),
    ];
    if pro {
        let admin = needs_admin(id);
        facts.push((
            tr.opt_fact_rights,
            if admin {
                tr.opt_admin
            } else {
                tr.opt_rights_user
            },
            if admin {
                IconName::Lock
            } else {
                IconName::User
            },
            if admin { amber } else { p.muted },
        ));
        facts.push((
            tr.opt_fact_by,
            if on && by_afla {
                "AFLA TWEAKS"
            } else if on {
                tr.opt_by_windows
            } else {
                tr.opt_by_nobody
            },
            IconName::BadgeCheck,
            if on && by_afla { p.accent_text } else { p.dim },
        ));
    } else {
        facts.push((
            tr.opt_fact_undo,
            tr.opt_fact_undo_value,
            IconName::RotateCcw,
            p.green_text,
        ));
    }
    let facts = div()
        .grid()
        .grid_cols(2)
        .gap(size_px(8.))
        .children(facts.into_iter().map(|(name, value, icon, color)| {
            h_flex()
                .gap_3()
                .items_center()
                .px(size_px(14.))
                .py(size_px(12.))
                .rounded(px(R_TILE))
                .bg(p.background)
                .border_1()
                .border_color(p.border)
                .child(Icon::new(icon).size(size_px(17.)).text_color(color))
                .child(
                    v_flex()
                        .min_w_0()
                        .gap(size_px(2.))
                        .child(
                            div()
                                .text_size(text_px(11.))
                                .text_color(p.muted)
                                .child(name),
                        )
                        .child(
                            div()
                                .text_size(text_px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(value),
                        ),
                )
        }));

    // Pro: what it writes in Windows, and how to copy it.
    let writes = shows_writes(s).then(|| writes_block(app, id, ui, tr, cx));

    let saved = match row.applied {
        Some(time) => format!("{} {}", tr.opt_saved_on, settings_store::format_time(time)),
        None => tr.opt_not_saved.to_string(),
    };
    let foot = h_flex()
        .gap_2()
        .items_center()
        .pt(size_px(14.))
        .border_t_1()
        .border_color(p.border)
        .text_xs()
        .text_color(p.muted)
        .child(
            Icon::new(if by_afla {
                IconName::Check
            } else {
                IconName::Info
            })
            .size(size_px(14.))
            .text_color(if by_afla { p.green_text } else { p.dim }),
        )
        .child(saved);

    let panel = v_flex()
        .id("opt-detail")
        .role(Role::Dialog)
        .aria_label(title)
        .w(size_px(if writes.is_some() { 660. } else { 520. }))
        .max_w(relative(0.92))
        .max_h(relative(0.9))
        .overflow_y_scroll()
        .occlude()
        .p(size_px(26.))
        .gap(size_px(20.))
        .rounded(px(R_PANEL + 6.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .shadow({
            let mut shadow = p.card_shadow();
            shadow.extend(p.glow(crate::theme::PANEL_GLOW));
            shadow
        })
        .child(head)
        .child(
            div()
                .text_size(text_px(15.))
                .line_height(text_px(24.))
                .text_color(p.text)
                .child(description),
        )
        .child(facts)
        .children(writes)
        .child(foot);
    crate::app::modal(
        "opt-detail-backdrop",
        panel,
        cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
    )
}

/// Pro details: each value the optimization writes, from what to what and how
/// it is undone; then copy it as a .reg file or PowerShell commands.
fn writes_block(
    app: &AflaApp,
    id: TweakId,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let amber = p.risk[2];
    let Some(tweak) = here(id).filter(|tweak| tweak.only_registry()) else {
        return v_flex()
            .gap_2()
            .child(eyebrow(tr.opt_writes, &p))
            .child(body_text(tr.opt_own_code, &p))
            .child(
                div()
                    .font_family(MONO)
                    .text_xs()
                    .text_color(p.muted)
                    .child(afla_system::tweaks::technical(id)),
            );
    };
    let undo = if tweak.undo_deletes_key.is_some() {
        tr.opt_undo_deletes
    } else {
        tr.opt_undo_puts_back
    };
    let ops = tweak
        .ops
        .iter()
        .enumerate()
        .map(|(index, op)| {
            let machine = op.root.hive() == "HKLM";
            let name = if op.name.is_empty() { "@" } else { op.name };
            let (root, path) = (op.root, op.path);
            let regedit = icon_button(
                format!("opt-regedit-{index}"),
                IconName::FolderTree,
                tr.opt_open_regedit,
                26.,
                p.background,
                Some(Box::new(move |_, _, cx| {
                    // Away from the window's thread: ShellExecute waits for
                    // Windows' prompt and runs the window's messages meanwhile.
                    cx.spawn(async move |cx| {
                        let result = cx
                            .background_executor()
                            .spawn(async move { afla_system::tweaks::open_in_regedit(root, path) })
                            .await;
                        // `Ok(false)`: the user said no in Windows' prompt.
                        if let Err(error) = result {
                            cx.update(|cx| {
                                settings_store::set_failure_in(
                                    cx,
                                    afla_core::log::LogTag::Windows,
                                    error,
                                )
                            });
                        }
                    })
                    .detach();
                })),
                ui,
                cx,
            );
            v_flex()
                .gap(size_px(7.))
                .px(size_px(14.))
                .py(size_px(12.))
                .rounded(px(R_TILE))
                .bg(p.background)
                .border_1()
                .border_color(p.border)
                .child(
                    h_flex()
                        .justify_between()
                        .child(
                            div()
                                .px(size_px(6.))
                                .py(size_px(3.))
                                .rounded(size_px(6.))
                                .bg(if machine {
                                    tint(p.background, amber, 0.12)
                                } else {
                                    p.raised
                                })
                                .font_family(MONO)
                                .text_size(text_px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if machine { amber } else { p.muted })
                                .child(op.root.hive()),
                        )
                        .child(regedit),
                )
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(text_px(11.5))
                        .text_color(p.muted)
                        .child(op.path),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .font_family(MONO)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name)
                        .child(div().text_color(p.dim).child(op.on.shown()))
                        .child(div().flex_1())
                        .child(
                            div()
                                .text_color(p.muted)
                                .child(op.off.as_ref().map_or_else(|| "—".to_string(), value_text)),
                        )
                        .child(
                            div()
                                .text_color(p.accent_text)
                                .child(format!("→ {}", value_text(&op.on))),
                        ),
                )
                .child(div().text_xs().text_color(p.muted).child(undo))
        })
        .collect::<Vec<_>>();
    let copied = app.optimize.copied;
    let copy = |which: u8, label: &'static str, text: String, cx: &mut Context<AflaApp>| {
        let done = copied == Some(which);
        small_button(
            format!("opt-copy-{which}"),
            if done { tr.opt_copied } else { label },
            Some(if done {
                IconName::Check
            } else {
                IconName::Copy
            }),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                this.optimize.copied = Some(which);
                cx.notify();
            }),
            ui,
            cx,
        )
    };
    let reg = copy(0, tr.opt_copy_reg, reg_file(&[tweak]), cx);
    let ps = copy(1, tr.opt_copy_ps, powershell(tweak), cx);
    v_flex()
        .gap(size_px(10.))
        .child(eyebrow(
            &format!("{} · {}", tr.opt_writes, tweak.ops.len()),
            &p,
        ))
        .children(ops)
        .child(h_flex().flex_wrap().gap(size_px(6.)).child(reg).child(ps))
}

#[cfg(test)]
mod tests {
    use super::{
        Instant, Near, ONE_BY_ONE, Row, candidates, end_sweep, jump_scroll, listed, on_counts,
        pinned_cover, scroll_block, sweep_ms,
    };
    use afla_core::settings::UiMode;
    use afla_core::tweaks::{TweakFilter, TweakId, TweakJournal};

    fn row(id: TweakId, state: Result<bool, String>, by_afla: bool) -> Row {
        Row {
            id,
            state,
            applied: by_afla.then_some(1),
            elsewhere: false,
        }
    }

    /// One optimization of each risk level, from safe to high.
    fn one_per_level() -> [TweakId; 4] {
        [0, 1, 2, 3].map(|level| {
            TweakId::ALL
                .into_iter()
                .find(|id| id.risk().index() == level)
                .expect("an optimization at every level")
        })
    }

    #[test]
    fn only_what_is_near_the_window_is_drawn() {
        // A window 800 px high, scrolled 1000 px down.
        let shows = |top, height| Near::shows((top, height), 1000., 800.);
        assert!(shows(1200., 100.));
        assert!(shows(750., 100.) && shows(2000., 100.));
        assert!(!shows(500., 100.) && !shows(2200., 100.));
        // A tall one that crosses the whole window.
        assert!(shows(0., 5000.));
    }

    #[test]
    fn they_rise_once_for_each_reason() {
        let m = crate::motion::Motion {
            level: afla_core::settings::AnimationLevel::Full,
            speed: 1.,
        };
        let mut near = Near::default();
        assert!(near.rising(&"all".into(), m));
        let ago = Instant::now() - std::time::Duration::from_secs(2);
        near.risen = Some(("all".into(), ago));
        assert!(!near.rising(&"all".into(), m));
        assert!(near.rising(&"on".into(), m));
    }

    #[test]
    fn base_counts_put_back_by_windows_as_off() {
        let reverted = row(TweakId::GameMode, Ok(false), true);
        assert!(listed(TweakFilter::Off, &reverted, UiMode::Base));
        assert!(!listed(TweakFilter::Off, &reverted, UiMode::Pro));
        assert!(listed(TweakFilter::Reverted, &reverted, UiMode::Pro));
    }

    #[test]
    fn the_filters_of_a_mode_split_every_optimization_once() {
        let rows = [
            row(TweakId::GameMode, Ok(true), true),
            row(TweakId::GameDvr, Ok(true), false),
            row(TweakId::PointerPrecision, Ok(false), false),
            row(TweakId::CallDucking, Ok(false), true),
        ];
        for mode in [UiMode::Base, UiMode::Pro] {
            let filters = TweakFilter::of_mode(mode);
            assert_eq!(filters[0], TweakFilter::All);
            for row in &rows {
                let shown = filters[1..]
                    .iter()
                    .filter(|filter| listed(**filter, row, mode))
                    .count();
                assert_eq!(shown, 1, "{:?} in {mode:?}", row.id);
                assert!(listed(TweakFilter::All, row, mode));
            }
        }
        // An unreadable one shows under All only.
        let unknown = row(TweakId::GameMode, Err("denied".into()), false);
        for filter in TweakFilter::of_mode(UiMode::Pro) {
            assert_eq!(
                listed(*filter, &unknown, UiMode::Pro),
                *filter == TweakFilter::All
            );
        }
    }

    #[test]
    fn already_on_in_windows_leaves_out_the_apps_changes() {
        let rows = [
            row(TweakId::GameMode, Ok(true), true),
            row(TweakId::GameDvr, Ok(true), false),
            // Switched on by the app, then off and on again by another
            // program: no longer the app's change.
            Row {
                id: TweakId::PointerPrecision,
                state: Ok(true),
                applied: Some(1),
                elsewhere: true,
            },
            row(TweakId::CallDucking, Ok(false), true),
            row(TweakId::GameMode, Ok(false), false),
            row(TweakId::GameDvr, Err("denied".into()), true),
        ];
        assert_eq!(on_counts(&rows), (1, 2));
        // The same as the filters of the same names.
        let shown = |filter| {
            rows.iter()
                .filter(|row| listed(filter, row, UiMode::Pro))
                .count()
        };
        assert_eq!(
            on_counts(&rows),
            (shown(TweakFilter::ByAfla), shown(TweakFilter::AlreadyOn))
        );
    }

    #[test]
    fn apply_in_one_go_takes_the_off_ones_up_to_the_level() {
        let levels = one_per_level();
        let mut rows: Vec<Row> = levels.iter().map(|id| row(*id, Ok(false), false)).collect();
        // Already on: never a candidate.
        let on = TweakId::ALL
            .into_iter()
            .find(|id| !levels.contains(id))
            .unwrap();
        rows.push(row(on, Ok(true), false));
        let journal = TweakJournal::default();
        for level in 0..4 {
            let (ids, manual) = candidates(&rows, &journal, level, false);
            assert_eq!(ids, levels[..=level].to_vec());
            assert_eq!(manual, 0);
        }
    }

    #[test]
    fn hibernation_and_overlay_planes_are_only_turned_on_by_hand() {
        let rows = ONE_BY_ONE.map(|id| row(id, Ok(false), false));
        let journal = TweakJournal::default();
        assert_eq!(candidates(&rows, &journal, 3, true), (Vec::new(), 0));
    }

    #[test]
    fn switched_off_by_hand_waits_to_be_asked() {
        let levels = one_per_level();
        let rows: Vec<Row> = levels.iter().map(|id| row(*id, Ok(false), false)).collect();
        let mut journal = TweakJournal::default();
        journal.switched_by_hand(levels[0], false);
        let (ids, manual) = candidates(&rows, &journal, 3, false);
        assert_eq!(ids, levels[1..].to_vec());
        assert_eq!(manual, 1);
        let (ids, manual) = candidates(&rows, &journal, 3, true);
        assert_eq!(ids, levels.to_vec());
        assert_eq!(manual, 1);
        // Switched back on by hand: forgotten.
        journal.switched_by_hand(levels[0], true);
        assert_eq!(candidates(&rows, &journal, 3, false).1, 0);
    }

    #[test]
    fn the_sweep_lasts_until_the_last_light_has_crossed() {
        use crate::motion::{OPT_SWEEP_MS, OPT_SWEEP_STEP_MS};
        assert_eq!(sweep_ms(1), OPT_SWEEP_MS);
        // The third waits two steps, then crosses.
        assert_eq!(sweep_ms(3), 2. * OPT_SWEEP_STEP_MS + OPT_SWEEP_MS);
        assert_eq!(sweep_ms(0), OPT_SWEEP_MS);
    }

    #[test]
    fn a_sweep_is_ended_only_by_its_own_timer() {
        let mut sweep = Some((1, vec![TweakId::GameMode, TweakId::GameDvr]));
        // The timer of an older "apply in one go" leaves this one alone.
        assert!(!end_sweep(&mut sweep, 0));
        assert_eq!(sweep, Some((1, vec![TweakId::GameMode, TweakId::GameDvr])));
        // Its own empties the list and keeps the number, so the next is new.
        assert!(end_sweep(&mut sweep, 1));
        assert_eq!(sweep, Some((1, Vec::new())));
        assert!(!end_sweep(&mut sweep, 1));
        // A long sweep #0 still running when #2 starts does not end #2.
        let mut sweep = Some((2, vec![TweakId::GameMode]));
        assert!(!end_sweep(&mut sweep, 0));
        assert_eq!(sweep, Some((2, vec![TweakId::GameMode])));
    }

    #[test]
    fn a_search_scrolls_to_its_section_among_the_shown_ones() {
        // One optimization in each of the six sections, in order.
        let rows = [
            row(TweakId::GameMode, Ok(true), false),
            row(TweakId::PointerPrecision, Ok(false), false),
            row(TweakId::IndexOnBattery, Ok(true), true),
            row(TweakId::UpdateSharing, Ok(false), false),
            row(TweakId::FileExtensions, Ok(false), false),
            row(TweakId::SearchLocation, Ok(true), false),
        ];
        let block = |rows: &[Row], filter, target| scroll_block(rows, filter, UiMode::Pro, target);
        // After the top and the filter bar, the fifth section.
        assert_eq!(
            block(&rows, TweakFilter::All, TweakId::FileExtensions),
            Some(6)
        );
        assert_eq!(block(&rows, TweakFilter::All, TweakId::GameMode), Some(2));
        // The sections the filter empties are not drawn; the target's own is,
        // even if the filter alone would hide it.
        assert_eq!(
            block(&rows, TweakFilter::ByAfla, TweakId::FileExtensions),
            Some(3)
        );
        assert_eq!(
            block(&rows, TweakFilter::Reverted, TweakId::FileExtensions),
            Some(2)
        );
        // A section with no optimization in this mode is not drawn either.
        let fewer: Vec<Row> = rows
            .iter()
            .filter(|row| row.id != TweakId::PointerPrecision)
            .cloned()
            .collect();
        assert_eq!(
            block(&fewer, TweakFilter::All, TweakId::FileExtensions),
            Some(5)
        );
        // Not on the page (a Pro one in Base mode): no scrolling.
        assert_eq!(block(&rows, TweakFilter::All, TweakId::LongPaths), None);
    }

    #[test]
    fn a_search_lands_under_the_pinned_bar() {
        // A 60 px bar at 100%: py_3 twice (24), its line (1), the gap (20).
        assert_eq!(pinned_cover(60., 800., 16.), 105.);
        // Bigger text, bigger padding and gap.
        assert_eq!(pinned_cover(60., 800., 32.), 149.);
        // Up to half the page the bar pins; taller, it scrolls with the page
        // and covers nothing.
        assert_eq!(pinned_cover(400., 800., 16.), 445.);
        assert_eq!(pinned_cover(401., 800., 16.), 0.);

        // A section far down: its top goes right under the bar.
        assert_eq!(jump_scroll(900., 105., 3000.), 795.);
        // The first section, closer to the start than the bar is tall: the
        // page stays at its start, never above it.
        assert_eq!(jump_scroll(80., 105., 3000.), 0.);
        assert_eq!(jump_scroll(105., 105., 3000.), 0.);
        // The last one, near the end: as far as the page goes.
        assert_eq!(jump_scroll(2900., 105., 2500.), 2500.);
        // A page too short to scroll.
        assert_eq!(jump_scroll(900., 105., 0.), 0.);
    }
}
