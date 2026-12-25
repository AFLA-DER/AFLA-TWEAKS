//! Drivers (PRD §6.2): the graphics cards, what Windows
//! Update has that is newer, and the installed ones. Installing is for Pro:
//! the resident does it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use afla_core::driver_choices::{DriverChoice, Picked, Wish};
use afla_core::drivers::{
    AMD_PAGE, Device, InstallReport, Latest, Offer, UpdateRef, Vendor, newer, nvidia_version,
    offers,
};
use afla_core::log::LogTag;
use afla_core::settings::{InternetUse, Settings, UiMode};
use afla_system::maker_apps::{self, MakerApp, Opens};
use afla_system::resident::serde_json;
use afla_system::{drivers, processes, profile_inspector};
use futures::StreamExt as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, Question};
use crate::i18n::Tr;
use crate::i18n::driver_parts;
use crate::i18n::graphics as text;
use crate::i18n::tools::tools;
use crate::pages::Page;
use crate::programs_page::{consent_card, install_one};
use crate::resident_link::TweakError;
use crate::sched_fields::date_text;
use crate::settings_store;
use crate::widgets::*;

const WINDOWS_UPDATE: &str = "ms-settings:windowsupdate-optionalupdates";
/// How often the page reads how much of the maker's package arrived.
const TICK: Duration = Duration::from_millis(500);

/// What waits for a yes. A graphics card goes by its `Device::id`.
#[derive(Clone, PartialEq)]
enum Ask {
    /// Drivers of Windows Update, with the names to show.
    Updates(Vec<UpdateRef>, Vec<String>),
    /// A driver of this graphics card's maker.
    Maker(String),
    /// Get the clean installation ready for this card.
    Clean(String),
    /// It is ready: restart in safe mode.
    Restart(String),
}

impl Ask {
    fn card(&self) -> Option<&str> {
        match self {
            Self::Updates(..) => None,
            Self::Maker(card) | Self::Clean(card) | Self::Restart(card) => Some(card),
        }
    }
}

/// What the resident is doing.
#[derive(Clone, Copy, PartialEq)]
enum Work {
    Updates,
    /// How many bytes arrived.
    Download(Vendor, u64),
    Unpack(Vendor),
    Backup,
    Installer(Vendor),
    Restarting,
    /// The driver's settings go back as they were.
    Undo,
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct DriversState {
    /// The devices were read since the page opened.
    pub asked: bool,
    devices: Vec<Device>,
    /// Who signed the graphics cards' drivers, by the driver's file.
    signers: HashMap<String, String>,
    checking: bool,
    /// What Windows Update has; `None`: not asked yet.
    offers: Option<Result<Vec<Offer>, String>>,
    /// The makers' drivers for each graphics card, the latest first; none:
    /// the maker doesn't list the card.
    latest: HashMap<String, Result<Vec<Latest>, String>>,
    /// The version of AMD's program in use.
    adrenalin: Option<String>,
    ask: Option<Ask>,
    /// In the open question: which of the drivers, and which parts of it.
    version: usize,
    picked: Picked,
    parts_scroll: ScrollHandle,
    work: Option<Work>,
    /// The size of the driver that is arriving.
    size: String,
    /// The card whose clean installation is ready; whether BitLocker is on.
    prepared: Option<(String, bool)>,
    /// A choice changed the driver's settings.
    settings_changed: bool,
    /// How the last installation went, and whether all is well.
    ended: Option<(String, bool)>,
    show_all: bool,
    /// NVIDIA Profile Inspector's program, when it is installed.
    inspector: Option<PathBuf>,
    /// The folder picked for it, before it is downloaded.
    inspector_folder: Option<PathBuf>,
    /// The user can't write in the last folder picked.
    inspector_refused: bool,
    /// The makers' own programs on this PC.
    maker_apps: Vec<(MakerApp, Opens)>,
}

impl DriversState {
    pub fn busy(&self) -> bool {
        self.work.is_some()
    }

    /// False when nothing was open.
    pub fn close_dialog(&mut self) -> bool {
        self.ask.take().is_some()
    }

    fn card(&self, id: &str) -> Option<&Device> {
        self.devices
            .iter()
            .find(|device| device.display && device.id() == id)
    }

    fn drivers_of(&self, id: &str) -> &[Latest] {
        match self.latest.get(id) {
            Some(Ok(drivers)) => drivers,
            _ => &[],
        }
    }

    /// Opens a question on a graphics card, with nothing but the driver
    /// picked.
    fn ask_about(&mut self, ask: Ask) {
        let vendor = ask
            .card()
            .and_then(|id| self.card(id))
            .and_then(Device::vendor);
        self.version = 0;
        self.picked = vendor.map_or_else(Picked::default, |vendor| {
            Picked::first(vendor, drivers::laptop())
        });
        // AMD Software only works with its own version of the driver.
        if vendor == Some(Vendor::Amd) && self.adrenalin.is_some() {
            self.picked.set(DriverChoice::MakerApp, true);
        }
        self.parts_scroll.set_offset(point(px(0.), px(0.)));
        self.ask = Some(ask);
    }

    /// The driver chosen in the open question.
    fn wish(&self, card: &str) -> Option<Wish> {
        self.drivers_of(card).get(self.version).map(|one| Wish {
            card: card.to_string(),
            version: one.version.clone(),
            studio: one.studio,
        })
    }

    /// The driver's version as its maker writes it.
    fn version(&self, device: &Device) -> Option<String> {
        match device.vendor().filter(|_| device.display)? {
            Vendor::Nvidia => nvidia_version(&device.version),
            Vendor::Amd => self.adrenalin.clone(),
            Vendor::Intel => None,
        }
    }
}

/// Reads the devices again: no Internet.
fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.drivers.asked = true;
    find_programs(cx);
    let task = cx.background_executor().spawn(async {
        let devices = drivers::devices();
        let signers: HashMap<String, String> = devices
            .iter()
            .filter(|device| device.display && !device.basic())
            .filter_map(|device| Some((device.inf.clone(), drivers::signer(&device.inf)?)))
            .collect();
        let changed = afla_system::driver_setup::settings_changed();
        (devices, signers, drivers::adrenalin_version(), changed)
    });
    cx.spawn(async move |this, cx| {
        let (devices, signers, adrenalin, changed) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.devices = devices;
            this.drivers.signers = signers;
            this.drivers.adrenalin = adrenalin;
            this.drivers.settings_changed = changed;
            // Development builds only: AFLA_DEV_DRIVERS=1 checks at once.
            if crate::app::dev_env("AFLA_DEV_DRIVERS").is_some()
                && this.drivers.offers.is_none()
                && settings_store::settings(cx).internet.drivers.allowed()
            {
                check(this, cx);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Looks for NVIDIA Profile Inspector and the makers' own programs: when the
/// page opens, and after installs and uninstalls.
pub(crate) fn find_programs(cx: &mut Context<AflaApp>) {
    let task = cx.background_executor().spawn(async {
        let makers: Vec<_> = MakerApp::ALL
            .into_iter()
            .filter_map(|app| Some((app, maker_apps::find(app)?)))
            .collect();
        (profile_inspector::find(), makers)
    });
    cx.spawn(async move |this, cx| {
        let (found, makers) = task.await;
        // Development builds only: AFLA_DEV_INSPECTOR=1 shows it installed.
        let found = found.or(crate::app::dev_env("AFLA_DEV_INSPECTOR").map(PathBuf::from));
        let _ = this.update(cx, |this, cx| {
            this.drivers.inspector = found;
            this.drivers.maker_apps = makers;
            cx.notify();
        });
    })
    .detach();
}

/// Asks where to put NVIDIA Profile Inspector.
fn pick_inspector_folder(cx: &mut Context<AflaApp>) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = paths.await else {
            return;
        };
        let Some(chosen) = paths.into_iter().next() else {
            return;
        };
        let folder = cx
            .background_executor()
            .spawn(async move { profile_inspector::folder_in(&chosen) })
            .await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.inspector_refused = folder.is_err();
            if let Ok(folder) = folder {
                this.drivers.inspector_folder = Some(folder);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Opens NVIDIA Profile Inspector: it wants the administrator, so Windows
/// asks. A no there is not an error.
fn open_inspector(program: PathBuf, cx: &mut Context<AflaApp>) {
    let task = cx
        .background_executor()
        .spawn(async move { processes::run_as_admin(&program) });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |_, cx| {
            if let Err(error) = result {
                let failed = tools(cx).drivers.inspector_failed;
                settings_store::set_failure_in(cx, LogTag::App, format!("{failed}: {error}"));
            }
            // Its file may be gone.
            find_programs(cx);
        });
    })
    .detach();
}

/// Opens a maker's program.
fn open_maker_app(app: MakerApp, what: Opens, cx: &mut Context<AflaApp>) {
    let task = cx
        .background_executor()
        .spawn(async move { maker_apps::open(&what) });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |_, cx| {
            if let Err(error) = result {
                let failed = text::APP_FAILED[crate::i18n::at(cx)].replace("{name}", app.name());
                settings_store::set_failure_in(cx, LogTag::App, format!("{failed}: {error}"));
            }
            // It may be gone.
            find_programs(cx);
        });
    })
    .detach();
}

/// Asks the graphics cards' makers and Windows Update.
fn check(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.drivers.checking {
        return;
    }
    app.drivers.checking = true;
    cx.notify();
    // Each card by itself: two of the same maker may need different drivers.
    let cards: Vec<Device> = app
        .drivers
        .devices
        .iter()
        .filter(|device| {
            device.display && matches!(device.vendor(), Some(Vendor::Nvidia | Vendor::Amd))
        })
        .cloned()
        .collect();
    let makers = cx.background_executor().spawn(async move {
        std::thread::scope(|scope| {
            let asked: Vec<_> = cards
                .iter()
                .map(|card| (card, scope.spawn(|| drivers::latest(card))))
                .collect();
            asked
                .into_iter()
                .filter_map(|(card, answer)| Some((card.id().to_string(), answer.join().ok()?)))
                .collect::<HashMap<_, _>>()
        })
    });
    let windows = cx.background_executor().spawn(async {
        // Read again: one may have been installed meanwhile.
        let devices = drivers::devices();
        let offers = drivers::search().map(|updates| offers(&devices, &updates));
        (devices, offers)
    });
    cx.spawn(async move |this, cx| {
        // The makers answer in a second, Windows Update can take a minute.
        let latest = makers.await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.latest = latest;
            // Development builds only, one of the questions:
            // AFLA_DEV_CLEAN=maker, prepare or restart, then the maker.
            if let Some(ask) = crate::app::dev_env("AFLA_DEV_CLEAN") {
                let (ask, maker) = ask.split_once(' ').unwrap_or((&ask, "NVIDIA"));
                let card = (this.drivers.devices.iter()).find(|device| {
                    device.display && device.vendor().is_some_and(|one| one.name() == maker)
                });
                let id = card.map_or_else(String::new, |card| card.id().to_string());
                this.drivers.prepared = Some((id.clone(), true));
                this.drivers.ask_about(match ask {
                    "maker" => Ask::Maker(id),
                    "restart" => Ask::Restart(id),
                    _ => Ask::Clean(id),
                });
            }
            cx.notify();
        });
        let (devices, offers) = windows.await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.checking = false;
            this.drivers.devices = devices;
            this.drivers.offers = Some(offers);
            cx.notify();
        });
    })
    .detach();
}

/// Asks the resident for what the user said yes to.
fn install(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(ask) = app.drivers.ask.take() else {
        return;
    };
    if app.drivers.work.is_some() {
        return;
    }
    let texts = &tools(cx).drivers;
    let at = crate::i18n::at(cx);
    app.drivers.ended = None;
    let vendor = ask
        .card()
        .and_then(|id| app.drivers.card(id))
        .and_then(Device::vendor);
    let wish = ask.card().and_then(|id| app.drivers.wish(id));
    let chosen = ask
        .card()
        .and_then(|id| app.drivers.drivers_of(id).get(app.drivers.version));
    app.drivers.size = chosen.map_or_else(String::new, |one| one.size.clone());
    let (mut job, maker) = match &ask {
        Ask::Updates(updates, _) => {
            app.drivers.work = Some(Work::Updates);
            let job = crate::resident_link::install_drivers(cx, updates, texts.title);
            (job, None)
        }
        Ask::Maker(_) | Ask::Clean(_) => {
            // The card went away, or the list was read again.
            let Some((vendor, wish)) = vendor.zip(wish) else {
                return;
            };
            app.drivers.work = Some(Work::Download(vendor, 0));
            let job = if matches!(ask, Ask::Maker(_)) {
                crate::resident_link::install_maker(cx, &wish, &app.drivers.picked)
            } else {
                crate::resident_link::prepare_clean_driver(cx, &wish)
            };
            (job, Some(vendor))
        }
        Ask::Restart(_) => {
            app.drivers.work = Some(Work::Restarting);
            (crate::resident_link::restart_for_clean_driver(cx), None)
        }
    };
    cx.notify();
    if let Some(vendor) = maker {
        follow_download(vendor, cx);
        cx.spawn(async move |this, cx| {
            while let Some(step) = job.progress.next().await {
                let work = match step.as_str() {
                    "driver_installer" => Work::Installer(vendor),
                    "driver_unpack" => Work::Unpack(vendor),
                    "driver_backup" => Work::Backup,
                    _ => continue,
                };
                let _ = this.update(cx, |this, cx| {
                    if this.drivers.work.is_some() {
                        this.drivers.work = Some(work);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
    let answer = job.answer;
    cx.spawn(async move |this, cx| {
        let result = answer.await.unwrap_or(Err(TweakError::NoResident));
        let (devices, adrenalin, changed) = cx
            .background_executor()
            .spawn(async {
                (
                    drivers::devices(),
                    drivers::adrenalin_version(),
                    afla_system::driver_setup::settings_changed(),
                )
            })
            .await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.work = None;
            this.drivers.devices = devices;
            this.drivers.adrenalin = adrenalin;
            this.drivers.settings_changed = changed;
            let (text, well) = match result {
                Err(error) => {
                    // What was prepared may be gone: the next click starts over.
                    this.drivers.prepared = None;
                    let error = crate::resident_link::error_text(cx, error);
                    let mut text = format!("{}: {error}", texts.failed);
                    if let (Ask::Maker(_), Some(vendor)) = (&ask, vendor) {
                        let page = driver_parts::BY_PAGE[at];
                        let advice = driver_parts::advice(vendor)[at];
                        text.push_str(&format!(". {page} {advice}"));
                    }
                    (text, false)
                }
                // Ready: the second question.
                Ok(reply) if let Ask::Clean(card) = &ask => {
                    let bitlocker = reply["bitlocker"].as_bool() == Some(true);
                    this.drivers.prepared = Some((card.clone(), bitlocker));
                    this.drivers.ask = Some(Ask::Restart(card.clone()));
                    cx.notify();
                    return;
                }
                Ok(_) if matches!(ask, Ask::Restart(_)) => {
                    this.drivers.work = Some(Work::Restarting);
                    cx.notify();
                    return;
                }
                Ok(reply) => {
                    if let Some(vendor) = maker {
                        let state = &this.drivers;
                        let card = ask.card().and_then(|id| state.card(id));
                        let version = card.map(|card| shown_version(state, card));
                        let done = texts.done_maker.replace("{maker}", vendor.name());
                        let mut done = done.replace("{version}", &version.unwrap_or_default());
                        let missed: Vec<String> =
                            serde_json::from_value(reply["missed"].clone()).unwrap_or_default();
                        if !missed.is_empty() {
                            let name =
                                |one: &String| crate::driver_window::part_name(one, vendor, at);
                            let missed: Vec<String> = missed.iter().map(name).collect();
                            let missed = missed.join(", ");
                            done.push_str(&format!(" {} {missed}.", driver_parts::MISSED[at]));
                        }
                        settings_store::set_notice_in(cx, LogTag::Windows, done.clone(), true);
                        this.drivers.ended = Some((done, true));
                        cx.notify();
                        return;
                    }
                    let report: InstallReport =
                        serde_json::from_value(reply["report"].clone()).unwrap_or_default();
                    let mut text = format!("{}: {}.", texts.done, report.installed);
                    if !report.failed.is_empty() {
                        text.push_str(&format!(" {}: {}.", texts.failed, report.failed.join("; ")));
                    }
                    if report.reboot {
                        text.push_str(&format!(" {}", texts.reboot));
                    }
                    (text, report.failed.is_empty() && report.installed > 0)
                }
            };
            if well {
                settings_store::set_notice_in(cx, LogTag::Windows, text.clone(), true);
                check(this, cx);
            } else {
                settings_store::set_failure_in(cx, LogTag::Windows, text.clone());
            }
            this.drivers.ended = Some((text, well));
            cx.notify();
        });
    })
    .detach();
}

/// Puts back what the choices changed in the driver's settings.
fn undo_settings(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.drivers.work = Some(Work::Undo);
    cx.notify();
    let answer = crate::resident_link::undo_driver_settings(cx).answer;
    let texts = &tools(cx).drivers;
    cx.spawn(async move |this, cx| {
        let result = answer.await.unwrap_or(Err(TweakError::NoResident));
        let _ = this.update(cx, |this, cx| {
            this.drivers.work = None;
            this.drivers.settings_changed = afla_system::driver_setup::settings_changed();
            this.drivers.ended = Some(match result {
                Ok(_) => (texts.settings_undone.to_string(), true),
                Err(error) => {
                    let error = crate::resident_link::error_text(cx, error);
                    (format!("{}: {error}", texts.failed), false)
                }
            });
            cx.notify();
        });
    })
    .detach();
}

/// While the maker's package arrives, how much of it there is.
fn follow_download(vendor: Vendor, cx: &mut Context<AflaApp>) {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            let bytes = drivers::arrived(vendor);
            let more = this.update(cx, |this, cx| {
                let going = matches!(this.drivers.work, Some(Work::Download(..)));
                if going {
                    this.drivers.work = Some(Work::Download(vendor, bytes));
                    cx.notify();
                }
                going
            });
            if !matches!(more, Ok(true)) {
                break;
            }
        }
    })
    .detach();
}

/// The maker's version, or Windows' number where the maker has none.
fn shown_version(state: &DriversState, device: &Device) -> String {
    state
        .version(device)
        .unwrap_or_else(|| device.version.clone())
}

fn installed(state: &DriversState, device: &Device, cx: &App) -> String {
    let texts = &tools(cx).drivers;
    format!(
        "{} {} {} {}",
        texts.installed,
        shown_version(state, device),
        texts.of,
        date_text(device.date)
    )
}

/// The maker's page for a graphics card.
fn official_page(vendor: Vendor, latest: Option<&Latest>) -> String {
    match vendor {
        Vendor::Nvidia => latest.map_or("https://www.nvidia.com/en-us/drivers/", |latest| {
            latest.page.as_str()
        }),
        Vendor::Amd => latest.map_or(AMD_PAGE, |latest| latest.page.as_str()),
        Vendor::Intel => "https://www.intel.com/content/www/us/en/support/detect.html",
    }
    .to_string()
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if !app.drivers.asked {
        read(app, cx);
    }
    let p = ui.p;
    let texts = &tools(cx).drivers;
    let allowed = s.internet.drivers.allowed();
    let state = &app.drivers;
    let busy = state.checking || state.work.is_some();
    let check_button = (allowed && !busy).then(|| {
        button(
            "drivers-check",
            texts.check,
            Some(IconName::RefreshCw),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, _, cx| check(this, cx)),
            ui,
            cx,
        )
    });
    let status = match (state.work, state.checking) {
        (Some(Work::Updates), _) => Some(texts.working.to_string()),
        (Some(Work::Installer(vendor)), _) => {
            Some(texts.installer_open.replace("{maker}", vendor.name()))
        }
        (Some(Work::Unpack(vendor)), _) => Some(texts.unpacking.replace("{maker}", vendor.name())),
        (Some(Work::Backup), _) => Some(texts.backing_up.to_string()),
        (Some(Work::Restarting), _) => Some(texts.restarting.to_string()),
        (Some(Work::Undo), _) => Some(texts.settings_undoing.to_string()),
        (Some(Work::Download(vendor, bytes)), _) => {
            let mut text = format!(
                "{} {}",
                texts.downloading.replace("{maker}", vendor.name()),
                afla_core::format::bytes(bytes)
            );
            if !state.size.is_empty() {
                text.push_str(&format!(" / {}", state.size));
            }
            Some(text)
        }
        (None, true) => Some(texts.checking.to_string()),
        _ => None,
    };
    let ended = state.ended.clone().map(|(text, well)| {
        let color = if well { p.green_text } else { p.danger_text };
        div().text_sm().text_color(color).child(text)
    });
    let cards: Vec<AnyElement> = state
        .devices
        .iter()
        .filter(|device| device.display && device.vendor().is_some())
        .map(|device| graphics_card(app, device, busy, ui, s, cx).into_any_element())
        .collect();
    let undo = (state.settings_changed && s.mode == UiMode::Pro && !busy).then(|| {
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w(size_px(260.))
                    .child(body_text(texts.settings_changed, &p)),
            )
            .child(small_button(
                "drivers-settings-undo",
                texts.settings_undo,
                Some(IconName::Undo2),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| undo_settings(this, cx)),
                ui,
                cx,
            ))
    });
    let main = card(&p)
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Cpu, p.accent, 40., &p))
                .child(
                    div()
                        .flex_1()
                        .min_w(size_px(240.))
                        .child(section_title(texts.title)),
                )
                .children(check_button),
        )
        .children(status.map(|text| div().font_weight(FontWeight::SEMIBOLD).child(text)))
        .children(ended)
        .children(undo)
        .children(cards);
    let info = Page::Drivers.info(s.language, s.mode);
    let mut blocks = vec![
        page_header(info.title, s.explain.pick(texts.text), &p).into_any_element(),
        main.into_any_element(),
    ];
    let nvidia = |device: &Device| {
        device.display && !device.basic() && device.vendor() == Some(Vendor::Nvidia)
    };
    blocks.extend(maker_programs(app, ui, tr, cx).map(IntoElement::into_any_element));
    if app.drivers.devices.iter().any(nvidia) {
        blocks.push(inspector(app, ui, tr, s, cx).into_any_element());
    }
    if !allowed {
        blocks.push(consent_card(InternetUse::Drivers, ui, tr, s, cx).into_any_element());
    }
    if let Some(offers) = &app.drivers.offers {
        blocks.push(updates(app, offers, busy, ui, s, cx).into_any_element());
    }
    blocks.push(everything(app, ui, cx).into_any_element());
    page("drivers", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

fn graphics_card(
    app: &AflaApp,
    device: &Device,
    busy: bool,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let texts = &tools(cx).drivers;
    let state = &app.drivers;
    let vendor = device.vendor().unwrap_or(Vendor::Nvidia);
    let id = device.id().to_string();
    let latest = state.drivers_of(&id).first();
    let update = latest.is_some_and(|latest| {
        (state.version(device)).is_none_or(|installed| newer(&latest.version, &installed))
    });
    let status = match state.latest.get(&id) {
        Some(Ok(drivers)) => Some(match drivers.first() {
            Some(latest) if update => (format!("{} {}", texts.latest, latest.version), p.text),
            Some(_) => (texts.newest.to_string(), p.green_text),
            None => {
                let text = texts.unknown_card.replace("{maker}", vendor.name());
                (text, p.muted)
            }
        }),
        Some(Err(error)) => Some((format!("{}: {error}", vendor.name()), p.danger_text)),
        None => None,
    };
    let warning = if device.basic() {
        Some(texts.basic.to_string())
    } else {
        // Windows' own certificate signs the drivers it checked.
        state
            .signers
            .get(&device.inf)
            .filter(|signer| {
                !signer.starts_with("Microsoft")
                    && !signer
                        .to_uppercase()
                        .starts_with(&vendor.name().to_uppercase())
            })
            .map(|signer| format!("{} \"{signer}\".", texts.signed_by))
    };
    let page = official_page(vendor, latest);
    let install = (latest.is_some() && s.mode == UiMode::Pro && !busy).then(|| {
        let id = id.clone();
        small_button(
            format!("drivers-install-{id}"),
            texts.download,
            Some(IconName::Download),
            if update {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.drivers.ask_about(Ask::Maker(id.clone()));
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    // With Windows' basic driver there is nothing to clean.
    let clean = !device.basic() && latest.is_some() && s.mode == UiMode::Pro && !busy;
    let clean = clean.then(|| {
        let id = id.clone();
        small_button(
            format!("drivers-clean-{id}"),
            texts.clean_button,
            None,
            ButtonKind::Ghost,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                let ready = (this.drivers.prepared.as_ref()).is_some_and(|(card, _)| *card == id);
                this.drivers.ask_about(if ready {
                    Ask::Restart(id.clone())
                } else {
                    Ask::Clean(id.clone())
                });
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    h_flex()
        .flex_wrap()
        .gap_4()
        .items_center()
        .pt_4()
        .border_t_1()
        .border_color(p.border)
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(260.))
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if device.basic() {
                            format!("{} · {}", vendor.name(), device.name)
                        } else {
                            device.name.clone()
                        }),
                )
                .when(!device.basic(), |info| {
                    info.child(body_text(installed(state, device, cx), &p))
                })
                .children(status.map(|(text, color)| div().text_sm().text_color(color).child(text)))
                .children(
                    warning.map(|text| div().text_sm().text_color(p.danger_text).child(text)),
                ),
        )
        .child(small_button(
            format!("drivers-page-{id}"),
            texts.page,
            Some(IconName::ExternalLink),
            ButtonKind::Secondary,
            move |_, _, cx| cx.open_url(&page),
            ui,
            cx,
        ))
        .children(clean)
        .children(install)
}

/// The programs of the makers of this PC's graphics cards: open them, or
/// download those that are not here.
fn maker_programs(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let at = tr.at();
    let texts = &tools(cx).drivers;
    let here = |vendor: Vendor| {
        let devices = &app.drivers.devices;
        devices
            .iter()
            .any(|device| device.display && device.vendor() == Some(vendor))
    };
    let mut rows = Vec::new();
    for program in MakerApp::ALL {
        if !here(program.vendor()) {
            continue;
        }
        let found = app
            .drivers
            .maker_apps
            .iter()
            .find(|(one, _)| *one == program);
        let key = format!("drivers-maker-{program:?}");
        let mut said = text::app(program)[at];
        let action = if let Some((_, opens)) = found {
            let opens = opens.clone();
            small_button(
                key,
                texts.inspector_open,
                Some(IconName::ExternalLink),
                ButtonKind::Primary,
                cx.listener(move |_, _: &ClickEvent, _, cx| {
                    open_maker_app(program, opens.clone(), cx)
                }),
                ui,
                cx,
            )
        } else if let Some(id) = program.id() {
            if crate::downloads::is_active(cx, id) {
                badge(tr.programs_in_progress, Tone::Accent, &p).into_any_element()
            } else {
                small_button(
                    key,
                    texts.download,
                    Some(IconName::Download),
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        install_one(this, id, program.name(), None, cx);
                    }),
                    ui,
                    cx,
                )
            }
        } else {
            said = text::AMD_WITH_DRIVER[at];
            small_button(
                key,
                texts.page,
                Some(IconName::ExternalLink),
                ButtonKind::Secondary,
                |_, _, cx| cx.open_url(AMD_PAGE),
                ui,
                cx,
            )
        };
        rows.push(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(size_px(240.))
                        .gap_1()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(program.name()),
                        )
                        .child(body_text(said, &p)),
                )
                .child(action),
        );
    }
    (!rows.is_empty()).then(|| {
        card(&p)
            .gap_4()
            .child(section_title(text::APPS[at]))
            .child(body_text(text::APPS_TEXT[at], &p))
            .children(rows)
    })
}

/// NVIDIA Profile Inspector, for who has an NVIDIA card: download it, then
/// open it.
fn inspector(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let texts = &tools(cx).drivers;
    let busy = crate::downloads::is_active(cx, profile_inspector::ID);
    let program = app.drivers.inspector.as_deref();
    let folder = match program {
        Some(program) => program.parent(),
        None => app.drivers.inspector_folder.as_deref(),
    };
    let folder = folder.map_or_else(
        || texts.inspector_default.to_string(),
        |folder| folder.display().to_string(),
    );
    let folder_button = if let Some(program) = app.drivers.inspector.clone() {
        Some(small_button(
            "drivers-inspector-show",
            tr.open_folder,
            Some(IconName::FolderOpen),
            ButtonKind::Ghost,
            cx.listener(move |_, _: &ClickEvent, _, cx| {
                if let Err(error) = processes::show_in_folder(&program) {
                    settings_store::set_failure_in(cx, LogTag::App, error.to_string());
                }
                // Its file may be gone.
                find_programs(cx);
            }),
            ui,
            cx,
        ))
    } else if !busy {
        Some(small_button(
            "drivers-inspector-folder",
            texts.inspector_change,
            Some(IconName::FolderOpen),
            ButtonKind::Ghost,
            cx.listener(|_, _: &ClickEvent, _, cx| pick_inspector_folder(cx)),
            ui,
            cx,
        ))
    } else {
        None
    };
    let place = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w(size_px(240.))
                .text_sm()
                .child(format!("{} {folder}", texts.inspector_folder)),
        )
        .children(folder_button);
    let refused = (app.drivers.inspector_refused && program.is_none()).then(|| {
        div()
            .text_sm()
            .text_color(p.danger_text)
            .child(texts.inspector_refused)
    });
    let action = if busy {
        badge(tr.programs_in_progress, Tone::Accent, &p).into_any_element()
    } else if let Some(program) = app.drivers.inspector.clone() {
        small_button(
            "drivers-inspector-open",
            texts.inspector_open,
            Some(IconName::SlidersHorizontal),
            ButtonKind::Primary,
            cx.listener(move |_, _: &ClickEvent, _, cx| open_inspector(program.clone(), cx)),
            ui,
            cx,
        )
        .into_any_element()
    } else {
        small_button(
            "drivers-inspector-install",
            texts.download,
            Some(IconName::Download),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                let folder = this.drivers.inspector_folder.clone();
                install_one(
                    this,
                    profile_inspector::ID,
                    profile_inspector::NAME,
                    folder,
                    cx,
                );
            }),
            ui,
            cx,
        )
        .into_any_element()
    };
    card(&p)
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::SlidersHorizontal, p.accent, 40., &p))
                .child(
                    div()
                        .flex_1()
                        .min_w(size_px(240.))
                        .child(section_title(profile_inspector::NAME)),
                )
                .child(small_button(
                    "drivers-inspector-page",
                    texts.inspector_page,
                    Some(IconName::ExternalLink),
                    ButtonKind::Secondary,
                    |_, _, cx| cx.open_url(profile_inspector::PAGE),
                    ui,
                    cx,
                ))
                .child(action),
        )
        .child(body_text(s.explain.pick(texts.inspector_text), &p))
        .child(place)
        .children(refused)
}

/// What Windows Update has that is newer.
fn updates(
    app: &AflaApp,
    offers: &Result<Vec<Offer>, String>,
    busy: bool,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let texts = &tools(cx).drivers;
    let pro = s.mode == UiMode::Pro;
    let offers = match offers {
        Ok(offers) => offers.as_slice(),
        Err(error) => {
            return card(&p)
                .child(section_title(texts.offers))
                .child(body_text(format!("{}: {error}", texts.check_failed), &p));
        }
    };
    let drivers: Vec<&Offer> = offers.iter().filter(|offer| !offer.firmware).collect();
    let all: Vec<UpdateRef> = drivers
        .iter()
        .flat_map(|offer| offer.updates.clone())
        .collect();
    let names: Vec<String> = drivers.iter().map(|offer| offer.model.clone()).collect();
    let windows_update = button(
        "drivers-windows-update",
        texts.windows_update,
        Some(IconName::ExternalLink),
        ButtonKind::Secondary,
        |_, _, cx| cx.open_url(WINDOWS_UPDATE),
        ui,
        cx,
    );
    let install_all = (pro && !busy && drivers.len() > 1).then(|| {
        button(
            "drivers-all",
            texts.install_all,
            Some(IconName::Download),
            ButtonKind::Primary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.drivers.ask = Some(Ask::Updates(all.clone(), names.clone()));
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    let mut list = card(&p).child(
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(240.))
                    .gap_1()
                    .child(section_title(texts.offers))
                    .child(body_text(
                        if drivers.is_empty() {
                            texts.nothing
                        } else {
                            s.explain.pick(texts.offers_text)
                        },
                        &p,
                    ))
                    .when(!pro && !drivers.is_empty(), |info| {
                        info.child(body_text(texts.pro, &p))
                    }),
            )
            .child(windows_update)
            .children(install_all),
    );
    for (at, offer) in offers.iter().enumerate() {
        let now = match offer.device.map(|at| app.drivers.devices.get(at)) {
            Some(Some(device)) if device.provider != "Microsoft" => {
                installed(&app.drivers, device, cx)
            }
            Some(Some(_)) if !offer.firmware => texts.generic.to_string(),
            _ => String::new(),
        };
        let install = (pro && !busy && !offer.firmware).then(|| {
            let (wanted, name) = (offer.updates.clone(), offer.model.clone());
            small_button(
                format!("drivers-install-{at}"),
                texts.install,
                Some(IconName::Download),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.drivers.ask = Some(Ask::Updates(wanted.clone(), vec![name.clone()]));
                    cx.notify();
                }),
                ui,
                cx,
            )
        });
        list = list.child(
            h_flex()
                .gap_4()
                .items_center()
                .pt_4()
                .border_t_1()
                .border_color(p.border)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(offer.model.clone()),
                                )
                                .when(offer.firmware, |title| {
                                    title.child(badge(texts.firmware, Tone::Accent, &p))
                                }),
                        )
                        .child(body_text(
                            format!(
                                "{} · {} · {}",
                                offer.title,
                                date_text(offer.date),
                                afla_core::format::bytes(offer.bytes)
                            ),
                            &p,
                        ))
                        .when(!now.is_empty(), |info| {
                            info.child(div().text_xs().text_color(p.dim).child(now))
                        }),
                )
                .children(install),
        );
    }
    list.when(offers.iter().any(|offer| offer.firmware), |list| {
        list.child(body_text(texts.firmware_text, &p))
    })
}

/// Every driver that is not Windows' own, when asked.
fn everything(app: &AflaApp, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).drivers;
    let state = &app.drivers;
    let others: Vec<&Device> = state
        .devices
        .iter()
        .filter(|device| !device.display && device.provider != "Microsoft")
        .collect();
    let label = if state.show_all {
        texts.hide_all
    } else {
        texts.show_all
    };
    let mut list = card(&p).gap_3().child(h_flex().child(small_button(
        "drivers-show-all",
        format!("{label} ({})", others.len()),
        None,
        ButtonKind::Ghost,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.drivers.show_all = !this.drivers.show_all;
            cx.notify();
        }),
        ui,
        cx,
    )));
    if state.show_all {
        for device in others {
            list = list.child(
                h_flex()
                    .gap_4()
                    .pt_2()
                    .border_t_1()
                    .border_color(p.border)
                    .text_sm()
                    .child(div().flex_1().min_w_0().child(device.name.clone()))
                    .child(
                        div()
                            .w(size_px(230.))
                            .text_color(p.muted)
                            .child(device.provider.clone()),
                    )
                    .child(div().w(size_px(250.)).text_color(p.muted).child(format!(
                        "{} · {}",
                        device.version,
                        date_text(device.date)
                    ))),
            );
        }
    }
    list
}

/// The versions to pick from, NVIDIA's for creative programs on their own
/// line; nothing when there is only one.
fn versions(app: &AflaApp, card: &str, ui: &Ui, cx: &mut Context<AflaApp>) -> Option<Div> {
    let texts = &tools(cx).drivers;
    let drivers = app.drivers.drivers_of(card);
    if drivers.len() < 2 {
        return None;
    }
    let mut rows = v_flex().gap_2();
    for (studio, label) in [(false, texts.version), (true, texts.studio)] {
        let mut row = h_flex().flex_wrap().gap_1().items_center().child(
            div()
                .w(size_px(76.))
                .text_sm()
                .text_color(ui.p.muted)
                .child(label),
        );
        let mut any = false;
        for (at, one) in drivers.iter().enumerate() {
            if one.studio != studio {
                continue;
            }
            any = true;
            row = row.child(small_button(
                format!("drivers-version-{at}"),
                one.version.clone(),
                None,
                if at == app.drivers.version {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.drivers.version = at;
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        if any {
            rows = rows.child(row);
        }
    }
    Some(rows)
}

pub fn dialog(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: &Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let texts = &tools(cx).drivers;
    let ask = app.drivers.ask.as_ref()?;
    let accept = driver_parts::ACCEPT[crate::i18n::at(cx)];
    let (title, text, yes) = match ask {
        Ask::Updates(..) => (texts.ask_updates, texts.ask_updates_text, texts.install),
        Ask::Maker(_) => (texts.ask_maker, texts.ask_maker_text, accept),
        Ask::Clean(_) => (texts.ask_clean, texts.ask_clean_text, texts.prepare),
        Ask::Restart(_) => (texts.ask_restart, texts.ask_restart_text, texts.restart_now),
    };
    let maker = ask
        .card()
        .and_then(|id| app.drivers.card(id))
        .and_then(Device::vendor)
        .unwrap_or(Vendor::Nvidia);
    let title = title.replace("{maker}", maker.name());
    let text = text.replace("{maker}", maker.name());
    let names = match ask {
        Ask::Updates(_, names) => names.join(", "),
        _ => String::new(),
    };
    let restart = matches!(ask, Ask::Restart(_));
    let bitlocker = restart && matches!(app.drivers.prepared, Some((_, true)));
    let versions = match ask {
        Ask::Maker(card) | Ask::Clean(card) => versions(app, card, ui, cx),
        _ => None,
    };
    let parts = matches!(ask, Ask::Maker(_)).then(|| {
        let toggle = |this: &mut AflaApp, choice| {
            let on = !this.drivers.picked.has(choice);
            this.drivers.picked.set(choice, on);
        };
        crate::driver_window::parts(&app.drivers.picked, maker, toggle, ui, cx)
    });
    let license = parts
        .is_some()
        .then(|| crate::driver_window::license(maker, ui, cx));
    let body = v_flex()
        .gap_3()
        .when(!names.is_empty(), |body| {
            body.child(div().text_sm().child(names))
        })
        .child(body_text(text, &p))
        .children(versions)
        .children(parts)
        .when(bitlocker, |body| {
            body.child(
                div()
                    .text_sm()
                    .text_color(p.danger_text)
                    .child(texts.bitlocker_on),
            )
        });
    // The buttons stay on screen however small the window is.
    let room = f32::from(window.viewport_size().height) / s.text_factor() - 270.;
    let scroll = &app.drivers.parts_scroll;
    let area = div()
        .id("drivers-ask-scroll")
        .overflow_y_scroll()
        .track_scroll(scroll);
    let body = if license.is_some() {
        let area = area.size_full().child(body.pr_4());
        v_flex()
            .gap_3()
            .child(div().h(size_px(room.min(560.))).child(scroll_frame(
                "drivers-ask-scroll",
                area,
                scroll,
            )))
            .children(license)
            .into_any_element()
    } else {
        area.max_h(size_px(room)).child(body).into_any_element()
    };
    Some(crate::app::ask(
        Question {
            id: "drivers-ask",
            icon: IconName::Cpu,
            title: title.into(),
            yes: yes.into(),
            kind: if restart {
                ButtonKind::Danger
            } else {
                ButtonKind::Primary
            },
        },
        body,
        |this| {
            this.drivers.close_dialog();
        },
        install,
        ui,
        tr,
        cx,
    ))
}
