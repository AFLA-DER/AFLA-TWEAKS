//! Optimization: safe, reversible Windows tweaks for the current user.
//!
//! Each tweak is a wide card, one under the other ("Alone", docs/DESIGN.md 9.10):
//! the color of its risk level glows from the bottom-left corner and spreads
//! under the mouse, while a ring leaves the risk dot; the switch on the right
//! flips it, and so does a click anywhere on the card.

use crate::widgets::SafeTooltip as _;
use afla_core::settings::{Language, Settings, UiMode, ViewLayout};
use afla_core::tweaks::{Effect, Risk, TweakId, TweakJournal};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::assets::{halo_path, ring_path};
use crate::i18n::Tr;
use crate::motion::ease_out;
use crate::pages::Page;
use crate::settings_store::{self, notice, tweak_journal};
use crate::switch::switch_over;
use crate::widgets::{
    ButtonKind, GlowKind, MONO, PAGE_MAX_WIDTH, R_TILE, Rest, Tone, Ui, badge, body_text, button,
    card, flash_card, glow, icon_badge, id2, notice_banner, page, page_header, section_title,
    size_px, text_px,
};

/// Size of the drawing of the light and the ring in a card's corner (fixed
/// pixels, like the card's corners).
const CORNER_SIZE: f32 = crate::assets::CORNER_SIZE as f32;
/// Strength and radius (px) of the light in a card's corner, at rest and under
/// the mouse. Strengths are capped by the contrast tests in theme.rs.
const HALO_REST: (f32, f32) = (0.30, 96.);
const HALO_LIT: (f32, f32) = (0.32, 168.);
/// The ring that leaves the risk dot under the mouse: radius from and to (px).
const RING: (f32, f32) = (12., 102.);
/// How long the ring takes to leave the dot, and the dot to beat, under the
/// mouse (ms at 1x). The author's choice, against the animation skills
/// (docs/DESIGN-SYSTEM.md section 10).
const RING_MS: f32 = 900.;
/// Where the risk dot's center is, from the card's bottom-left corner (px at 100%).
const DOT_FROM_LEFT: f32 = 20.;
const DOT_FROM_BOTTOM: f32 = 29.;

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

pub fn render(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let journal = tweak_journal(cx);

    let restore_all = button(
        "tweaks-restore-all",
        tr.opt_restore_all,
        Some(IconName::Undo2),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            settings_store::restore_all_tweaks(cx);
            this.refresh_tweaks();
            cx.notify();
        }),
        ui,
        cx,
    );

    // Wide cards one under the other, cards in two columns, or small tiles in
    // three (the user's request, 28/11/2026); the choice is kept.
    let layout = s.optimize_layout;
    let cards: Vec<AnyElement> = app
        .tweak_states()
        .into_iter()
        // The medium-risk ones are for Pro mode only.
        .filter(|(id, _)| s.mode == UiMode::Pro || !id.pro_only())
        .map(|(id, state)| tweak_card(app, id, state, &journal, layout, s, tr, ui, cx))
        .collect();
    let grid = match layout {
        ViewLayout::List => v_flex().w_full().gap_3(),
        ViewLayout::Grid => {
            crate::widgets::fitting_grid("optimize-grid", 2, 340. * s.text_factor(), cx).gap_3()
        }
        ViewLayout::Tiles => {
            crate::widgets::fitting_grid("optimize-tiles", 3, 280. * s.text_factor(), cx).gap_3()
        }
    }
    .children(cards);
    let layout_choice =
        crate::widgets::layout_choice("optimize-layout", layout, ui, tr, cx, |layout, cx| {
            settings_store::save_view(cx, |s| s.optimize_layout = layout)
        });

    let quick = v_flex()
        .gap_4()
        .child(
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap_4()
                        .child(section_title(tr.opt_quick_title))
                        .child(
                            h_flex()
                                .gap_3()
                                .items_center()
                                .when(!journal.entries.is_empty(), |row| row.child(restore_all))
                                .child(layout_choice),
                        ),
                )
                .child(body_text(tr.opt_quick_desc, &p))
                .child(notice_banner(notice(cx), &p)),
        )
        .child(grid);

    let honest =
        card(&p)
            .child(section_title(tr.opt_honest_title))
            .children(tr.opt_honest.iter().map(|line| {
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        Icon::new(IconName::Info)
                            .size(size_px(17.))
                            .text_color(p.dim),
                    )
                    .child(body_text(*line, &p))
            }));

    let title = Page::Optimize.info(s.language, s.mode).title;
    page(
        "optimize",
        Some(PAGE_MAX_WIDTH),
        vec![
            page_header(title, tr.opt_subtitle, &p).into_any_element(),
            quick.into_any_element(),
            honest.into_any_element(),
        ],
        &ui.scroll,
    )
}

/// One optimization: icon, name and explanation with the switch; along the
/// bottom its risk level (colored light in the corner, dot and name) and when
/// the change shows. As a wide card (List) the switch is on the right of the
/// text; as a card in columns (Grid) icon and switch sit above the text; as a
/// tile (Tiles) the explanation moves to the tooltip.
#[allow(clippy::too_many_arguments)]
fn tweak_card(
    app: &AflaApp,
    id: TweakId,
    state: Result<bool, String>,
    journal: &TweakJournal,
    layout: ViewLayout,
    s: Settings,
    tr: &'static Tr,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let on = matches!(state, Ok(true));
    let toggle: crate::switch::Toggle = std::rc::Rc::new(move |this, _, cx| {
        // The first change with no original backup (setup's backup skipped):
        // the app offers one first.
        if settings_store::original_offer_pending() {
            this.backup_offer = Some((id, !on));
            cx.notify();
            return;
        }
        settings_store::set_tweak(cx, id, !on);
        this.refresh_tweaks();
    });
    let key = highlight_key(id);
    let look = TweakCardLook {
        id,
        highlighted: app.highlight.as_deref() == Some(key.as_str()),
        key,
        switch_key: switch_key(id),
        risk: id.risk(),
        state,
        by_afla: journal.contains(id),
        toggle,
    };
    tweak_card_view(look, layout, s, tr, ui, cx)
}

/// What a tweak's card shows, apart from where its state comes from: the
/// Optimization page passes the state read from Windows and the real switch;
/// the design catalog passes made-up ones, so it never touches Windows.
pub struct TweakCardLook {
    pub id: TweakId,
    /// The card's key: its hover and the search's highlight.
    pub key: String,
    pub switch_key: String,
    pub risk: Risk,
    pub state: Result<bool, String>,
    /// Switched on by the app ("by AFLA" badge).
    pub by_afla: bool,
    /// A search just landed on it.
    pub highlighted: bool,
    pub toggle: crate::switch::Toggle,
}

/// Draws a tweak's card from its look (see [`tweak_card`]).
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
    } = look;
    let color = p.risk[risk.index()];
    // The lights (corner glow, ring, edge) use the level's bright version.
    let light = p.risk_glow[risk.index()];
    let (title, description) = tweak_text(id, s.language);
    let effect = match id.takes_effect() {
        Effect::Now => tr.opt_effect_now,
        Effect::NextGame => tr.opt_effect_game,
        Effect::NextSignIn => tr.opt_effect_signin,
        Effect::NextRestart => tr.opt_effect_restart,
    };
    let readable = state.is_ok();
    let on = matches!(state, Ok(true));
    let hovered = ui.hover.is(&key);
    let lit = ui.hover.level(&key);

    let control = if readable {
        switch_over(switch_key.clone(), on, toggle.clone(), ui, cx)
    } else {
        div().into_any_element()
    };

    let mut text = v_flex()
        .flex_1()
        .min_w_0()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                // A tile has room for one line: a long name ends in "…".
                .map(|row| {
                    if layout == ViewLayout::Tiles {
                        row.min_w_0()
                    } else {
                        row.flex_wrap()
                    }
                })
                .child(
                    div()
                        .text_size(text_px(16.))
                        .font_weight(FontWeight::BOLD)
                        .when(layout == ViewLayout::Tiles, |name| {
                            name.min_w_0().truncate()
                        })
                        .child(title),
                )
                .when(by_afla, |row| {
                    if layout == ViewLayout::Tiles {
                        // A tile has no room for the badge: it covered the
                        // name. An icon, with the words in its tooltip.
                        row.child(
                            div()
                                .id(id2("by-afla", &key))
                                .flex_shrink_0()
                                .role(Role::Image)
                                .aria_label(tr.opt_by_afla)
                                .child(
                                    Icon::new(IconName::BadgeCheck)
                                        .size(size_px(15.))
                                        .text_color(p.red_text),
                                )
                                .safe_tooltip(cx, move |window, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(tr.opt_by_afla)
                                        .build(window, cx)
                                }),
                        )
                    } else {
                        row.child(badge(tr.opt_by_afla, Tone::Accent, &p))
                    }
                }),
        )
        .when(layout != ViewLayout::Tiles, |text| {
            text.child(body_text(description, &p))
        });
    if s.mode == UiMode::Pro && layout != ViewLayout::Tiles {
        text = text.child(
            div()
                .font_family(MONO)
                .text_xs()
                .text_color(p.dim)
                .child(afla_system::tweaks::technical(id)),
        );
    }
    if let Err(error) = &state {
        let message = match s.mode {
            UiMode::Base => tr.opt_state_unknown.to_string(),
            UiMode::Pro => format!("{} {error}", tr.operation_failed),
        };
        text = text.child(div().text_xs().text_color(p.red_text).child(message));
    }
    let top = match layout {
        ViewLayout::List => h_flex()
            .items_center()
            .gap_4()
            .child(icon_badge(tweak_icon(id), p.red, 40., &p))
            .child(text)
            .child(control),
        ViewLayout::Grid => v_flex()
            .flex_1()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(icon_badge(tweak_icon(id), p.red, 40., &p))
                    .child(control),
            )
            .child(text),
        ViewLayout::Tiles => h_flex()
            .flex_1()
            .items_center()
            .gap_3()
            .child(icon_badge(tweak_icon(id), p.red, 32., &p))
            .child(text)
            .child(control),
    };

    // The risk level: a dot that beats when the mouse arrives, and its name,
    // explained in the tooltip.
    let dot = div()
        .absolute()
        .rounded_full()
        .bg(color)
        .shadow(vec![crate::widgets::glow_shadow(
            light.opacity(0.7 * p.glow_factor),
            8.,
            false,
        )]);
    let beat = |dot: Div, t: f32| {
        // Grows to 1.7 times its size a third of the way, then settles.
        let scale = if t < 0.35 {
            1. + 0.7 * ease_out(t / 0.35)
        } else {
            1.7 - 0.7 * ease_out((t - 0.35) / 0.65)
        };
        let size = 8. * scale;
        dot.size(size_px(size))
            .top(size_px((8. - size) / 2.))
            .left(size_px((8. - size) / 2.))
    };
    // Back on 1/12/2026 at the author's wish, against the animation skills
    // (900 ms on a frequent gesture, moving size and place). Only with All
    // animations: with Minimal nothing moves.
    let dot = if hovered && m.full() {
        dot.with_animation(id2("risk-beat", &key), Animation::new(m.ms(RING_MS)), beat)
            .into_any_element()
    } else {
        beat(dot, 1.).into_any_element()
    };
    let risk_label = h_flex()
        .id(id2("risk", &key))
        .gap(size_px(7.))
        .items_center()
        .child(
            div()
                .relative()
                .flex_shrink_0()
                .size(size_px(8.))
                .child(dot),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr.risk_names[risk.index()]),
        )
        .safe_tooltip(cx, move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(tr.risk_descs[risk.index()])
                .build(window, cx)
        });
    // A fixed height, so the dot sits where the ring starts (DOT_FROM_BOTTOM).
    let foot = h_flex()
        .h(size_px(26.))
        .justify_between()
        .items_center()
        .gap_2()
        .child(risk_label)
        .child(
            div()
                .font_family(MONO)
                .text_size(text_px(11.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.dim)
                .child(effect.to_uppercase()),
        );

    // The light in the corner grows under the mouse, and a ring leaves the dot
    // once, widening and fading. Their drawings already follow the card's rounded
    // corner (assets.rs), so none of it shows outside the card.
    let corner = |path: String| {
        svg()
            .path(path)
            .absolute()
            .left_0()
            .bottom_0()
            .size(px(CORNER_SIZE))
    };
    let halo_at = move |halo: Svg, t: f32| {
        let strength = HALO_REST.0 + (HALO_LIT.0 - HALO_REST.0) * t;
        let radius = HALO_REST.1 + (HALO_LIT.1 - HALO_REST.1) * t;
        halo.path(halo_path(radius))
            .text_color(light.opacity(strength))
    };
    let halo = halo_at(corner(halo_path(HALO_REST.1)), lit);
    let f = s.text_factor();
    let (dot_x, dot_y) = (DOT_FROM_LEFT * f, DOT_FROM_BOTTOM * f);
    // Development builds only: AFLA_DEV_RING=<0-1> holds the ring at that point, for screenshots.
    let held_ring = crate::app::dev_env("AFLA_DEV_RING").and_then(|t| t.parse::<f32>().ok());
    let ring_at = move |ring: Svg, t: f32| {
        ring.path(ring_path(dot_x, dot_y, RING.0 + (RING.1 - RING.0) * t))
            .text_color(light.opacity(0.9 * (1. - t)))
    };
    let ring = (hovered && m.full()).then(|| match held_ring {
        Some(t) => ring_at(corner(ring_path(dot_x, dot_y, RING.0)), t).into_any_element(),
        None => corner(ring_path(dot_x, dot_y, RING.0))
            .with_animation(
                id2("risk-ring", &key),
                Animation::new(m.ms(RING_MS)).with_easing(ease_out),
                ring_at,
            )
            .into_any_element(),
    });

    // Side by side, the cards of a row are as tall as the tallest.
    let side_by_side = layout != ViewLayout::List;
    let card = v_flex()
        .id(ElementId::Name(key.clone().into()))
        .relative()
        .overflow_hidden()
        .w_full()
        .when(side_by_side, |card| card.h_full())
        .p_4()
        .gap_3()
        .rounded(px(R_TILE))
        .border_1()
        .when(layout == ViewLayout::Tiles, |card| {
            card.safe_tooltip(cx, move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(description).build(window, cx)
            })
        })
        .when(readable, |card| card.cursor_pointer())
        .when(readable, |card| {
            let switch: SharedString = switch_key.into();
            let press = (switch.clone(), toggle.clone());
            card.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.press_switch(
                        press.0.clone(),
                        on,
                        false,
                        press.1.clone(),
                        f32::from(event.position.x),
                        window,
                        cx,
                    );
                }),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.click_switch(switch.clone(), toggle.clone(), window, cx)
            }))
        })
        .child(halo)
        .children(ring)
        .child(top)
        .child(foot);
    let card = glow(
        card,
        key.clone(),
        GlowKind::CardIn(light),
        Rest::panel(&p),
        ui,
        cx,
    );

    // Under the mouse the card rises a little.
    // With Minimal animations nothing moves: no lift.
    let lift = |wrapper: Div, t: f32| wrapper.top(size_px(if m.full() { -3. * t } else { 0. }));
    let lifted = lift(
        div()
            .relative()
            .w_full()
            .when(side_by_side, |lifted| lifted.h_full())
            .child(card),
        lit,
    );
    // After a search, a red light around the card shows where it landed.
    let place = div()
        .w_full()
        .when(side_by_side, |place| place.h_full())
        .rounded(px(R_TILE))
        .child(lifted);
    flash_card(place, &key, highlighted, &p, m)
}
