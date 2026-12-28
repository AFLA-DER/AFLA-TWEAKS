//! Drivers (PRD §6.2): the graphics cards, their makers' programs, what
//! Windows Update has that is newer, and the installed ones. Installing is for
//! Pro: the resident does it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use afla_core::advice::{DRIVER_OLD_DAYS, Seen};
use afla_core::driver_choices::{DriverChoice, Picked, Wish};
use afla_core::drivers::{
    AMD_PAGE, Device, InstallReport, Latest, Offer, UpdateRef, Vendor, maker_of, newer,
    nvidia_version, offers, size_in_bytes,
};
use afla_core::log::LogTag;
use afla_core::settings::{InternetUse, Settings, UiMode};
use afla_system::devices::Trouble;
use afla_system::drivers::Kept;
use afla_system::maker_apps::{self, MakerApp, Opens};
use afla_system::resident::serde_json;
use afla_system::{drivers, processes, profile_inspector};
use futures::StreamExt as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, Question};
use crate::i18n::Tr;
use crate::i18n::driver_parts;
use crate::i18n::graphics as text;
use crate::i18n::tools::tools;
use crate::optimize_page::rise_into_place;
use crate::pages::Page;
use crate::programs_page::{ask_consent, consent_card, install_one};
use crate::resident_link::TweakError;
use crate::sched_fields::date_text;
use crate::settings_store;
use crate::theme::Palette;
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
    /// Turn this card on again.
    TurnOn(String),
    /// In Base: go to Pro first, then this.
    Pro(Box<Ask>),
}

impl Ask {
    fn card(&self) -> Option<&str> {
        match self {
            Self::Updates(..) => None,
            Self::Maker(card) | Self::Clean(card) | Self::Restart(card) | Self::TurnOn(card) => {
                Some(card)
            }
            Self::Pro(then) => then.card(),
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
    TurnOn,
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct DriversState {
    /// The devices were read since the page opened.
    pub asked: bool,
    /// They were read at least once.
    read: bool,
    devices: Vec<Device>,
    /// Who signed the graphics cards' drivers, by the driver's file.
    signers: HashMap<String, String>,
    checking: bool,
    /// When the last check ended, as a clock shows it.
    checked: Option<String>,
    /// The card whose maker alone is being asked, for its program.
    asking: Option<String>,
    /// The card whose maker's program waits for the Internet permission.
    waiting: Option<String>,
    /// The connected devices Windows can't use.
    troubles: Vec<Trouble>,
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
    /// It shows the earlier versions too.
    earlier: bool,
    /// The cards whose earlier versions are known, or being asked for: false.
    earlier_of: HashMap<String, bool>,
    picked: Picked,
    parts_scroll: ScrollHandle,
    work: Option<Work>,
    /// The packages on the disk whose driver is not in use yet, with their size.
    kept: Vec<(Vendor, Kept, u64)>,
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
        self.earlier = false;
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

/// The packages that wait on the disk.
fn kept() -> Vec<(Vendor, Kept, u64)> {
    // Development builds only: AFLA_DEV_KEPT=1 makes one up.
    if crate::app::dev_env("AFLA_DEV_KEPT").is_some() {
        let wish = Wish {
            card: String::new(),
            version: "26.12.1".into(),
            studio: false,
        };
        let kept = Kept {
            wish,
            installed: None,
        };
        return vec![(Vendor::Amd, kept, 1_002_346_680)];
    }
    [Vendor::Nvidia, Vendor::Amd]
        .into_iter()
        .filter_map(|vendor| Some((vendor, drivers::kept(vendor)?, drivers::arrived(vendor))))
        .collect()
}

/// Device Manager's number for a device without a driver.
const NO_DRIVER: u32 = 28;

fn troubles() -> Vec<Trouble> {
    // Development builds only: AFLA_DEV_TROUBLE=1 makes some up.
    if crate::app::dev_env("AFLA_DEV_TROUBLE").is_some() {
        let one = |name: Option<&str>, class: Option<&str>, id: &str, code| Trouble {
            name: name.map(String::from),
            class: class.map(String::from),
            id: id.into(),
            code,
        };
        return vec![
            one(None, None, r"ACPI\VEN_AMDI&DEV_0030", NO_DRIVER),
            one(
                Some("SM Bus Controller"),
                None,
                r"PCI\VEN_8086&DEV_A0A3&SUBSYS_0A2C1028&REV_20",
                NO_DRIVER,
            ),
            one(
                Some("USB Camera"),
                Some("Fotocamere"),
                r"USB\VID_1234&PID_5678&REV_0100",
                43,
            ),
        ];
    }
    afla_system::devices::troubles()
}

/// Reads the devices again: no Internet.
pub(crate) fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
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
        let adrenalin = drivers::adrenalin_version();
        (devices, signers, adrenalin, changed, troubles(), kept())
    });
    cx.spawn(async move |this, cx| {
        let (devices, signers, adrenalin, changed, troubles, kept) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.read = true;
            this.drivers.devices = devices;
            this.drivers.troubles = troubles;
            this.drivers.signers = signers;
            this.drivers.kept = kept;
            this.drivers.adrenalin = adrenalin;
            this.drivers.settings_changed = changed;
            // Development builds only: AFLA_DEV_ASK_ON=1 asks about the card
            // that is off.
            if crate::app::dev_env("AFLA_DEV_ASK_ON").is_some()
                && let Some(card) = this.drivers.devices.iter().find(|one| one.off)
            {
                let card = card.id().to_string();
                this.drivers.ask_about(Ask::TurnOn(card));
                in_pro(this, cx);
            }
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

/// Opens the question about a card's driver, on this one of its versions.
/// `program`: with the maker's own program too.
fn propose(
    app: &mut AflaApp,
    card: String,
    version: usize,
    program: bool,
    cx: &mut Context<AflaApp>,
) {
    app.drivers.ask_about(Ask::Maker(card));
    app.drivers.version = version;
    if program {
        app.drivers.picked.set(DriverChoice::MakerApp, true);
    }
    in_pro(app, cx);
}

/// Shows the earlier versions in the open question, asking the maker the first
/// time.
fn show_earlier(app: &mut AflaApp, id: String, cx: &mut Context<AflaApp>) {
    app.drivers.earlier = true;
    cx.notify();
    let Some(card) = app.drivers.card(&id).cloned() else {
        return;
    };
    if app.drivers.earlier_of.contains_key(&id) {
        return;
    }
    app.drivers.earlier_of.insert(id.clone(), false);
    let task = cx
        .background_executor()
        .spawn(async move { drivers::with_earlier(&card) });
    cx.spawn(async move |this, cx| {
        let answer = task.await;
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.drivers;
            match answer {
                Ok(found) if !found.is_empty() => {
                    // The one chosen stays chosen, wherever it is now.
                    let chosen = state.wish(&id);
                    let same = |one: &Latest| {
                        (chosen.as_ref())
                            .is_some_and(|it| it.version == one.version && it.studio == one.studio)
                    };
                    state.version = found.iter().position(same).unwrap_or(0);
                    state.latest.insert(id.clone(), Ok(found));
                    state.earlier_of.insert(id, true);
                }
                answer => {
                    // It can be asked again.
                    state.earlier_of.remove(&id);
                    state.earlier = false;
                    if let Err(error) = answer {
                        settings_store::set_failure_in(cx, LogTag::Windows, error);
                    }
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// In Base, the question about Pro comes before the open one.
fn in_pro(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if settings_store::settings(cx).mode != UiMode::Pro {
        let then = app.drivers.ask.take().map(Box::new);
        app.drivers.ask = then.map(Ask::Pro);
    }
    cx.notify();
}

/// Gets a card's driver with its maker's program: asks the maker for it when
/// nobody did yet, and the user for the Internet before that.
fn get_program(app: &mut AflaApp, card: String, cx: &mut Context<AflaApp>) {
    if !settings_store::settings(cx).internet.drivers.allowed() {
        app.drivers.waiting = Some(card);
        ask_consent(app, InternetUse::Drivers, cx);
        return;
    }
    if !app.drivers.drivers_of(&card).is_empty() {
        propose(app, card, 0, true, cx);
        return;
    }
    let Some(device) = app.drivers.card(&card).cloned() else {
        return;
    };
    if app.drivers.asking.is_some() || app.drivers.checking {
        return;
    }
    app.drivers.asking = Some(card.clone());
    app.drivers.ended = None;
    cx.notify();
    let task = cx
        .background_executor()
        .spawn(async move { drivers::latest(&device) });
    cx.spawn(async move |this, cx| {
        let answer = task.await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.asking = None;
            let found = matches!(&answer, Ok(drivers) if !drivers.is_empty());
            // What went wrong shows in the card's own panel.
            this.drivers.latest.insert(card.clone(), answer);
            if found && this.page == Page::Drivers {
                propose(this, card, 0, true, cx);
            }
            cx.notify();
        });
    })
    .detach();
}

/// The Internet permission was given or refused; `go_on`: to a click that was
/// waiting for it.
pub(crate) fn consent_answered(app: &mut AflaApp, go_on: bool, cx: &mut Context<AflaApp>) {
    if let Some(card) = app.drivers.waiting.take().filter(|_| go_on) {
        get_program(app, card, cx);
    }
}

/// Asks the graphics cards' makers and Windows Update.
fn check(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.drivers.checking || app.drivers.asking.is_some() {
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
        (devices, offers, troubles())
    });
    cx.spawn(async move |this, cx| {
        // The makers answer in a second, Windows Update can take a minute.
        let latest = makers.await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.latest = latest;
            settings_store::save_latest_drivers(
                (this.drivers.latest.iter())
                    .filter_map(|(id, answer)| {
                        let first = answer.as_ref().ok()?.first()?;
                        Some((id.clone(), first.version.clone()))
                    })
                    .collect(),
            );
            // Development builds only, one of the questions:
            // AFLA_DEV_CLEAN=maker, program, prepare or restart, then the maker.
            if let Some(ask) = crate::app::dev_env("AFLA_DEV_CLEAN") {
                let (ask, maker) = ask.split_once(' ').unwrap_or((&ask, "NVIDIA"));
                let card = (this.drivers.devices.iter()).find(|device| {
                    device.display && device.vendor().is_some_and(|one| one.name() == maker)
                });
                let id = card.map_or_else(String::new, |card| card.id().to_string());
                if ask == "program" {
                    get_program(this, id, cx);
                    return;
                }
                this.drivers.prepared = Some((id.clone(), true));
                this.drivers.ask_about(match ask {
                    "maker" => Ask::Maker(id),
                    "restart" => Ask::Restart(id),
                    _ => Ask::Clean(id),
                });
            }
            cx.notify();
        });
        let (devices, offers, troubles) = windows.await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.checking = false;
            this.drivers.checked = Some(chrono::Local::now().format("%H:%M").to_string());
            this.drivers.troubles = troubles;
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
    if let Ask::Pro(then) = ask {
        // Windows asks for the administrator meanwhile.
        settings_store::update(cx, |s| s.mode = UiMode::Pro);
        app.drivers.ask = Some(*then);
        cx.notify();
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
        Ask::TurnOn(card) => {
            app.drivers.work = Some(Work::TurnOn);
            (crate::resident_link::turn_card_on(cx, card), None)
        }
        Ask::Pro(_) => return,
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
        let (devices, adrenalin, changed, kept) = cx
            .background_executor()
            .spawn(async {
                (
                    drivers::devices(),
                    drivers::adrenalin_version(),
                    afla_system::driver_setup::settings_changed(),
                    kept(),
                )
            })
            .await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.work = None;
            this.drivers.devices = devices;
            this.drivers.adrenalin = adrenalin;
            this.drivers.settings_changed = changed;
            this.drivers.kept = kept;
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
                Ok(reply) if matches!(ask, Ask::TurnOn(_)) => {
                    let restart = reply["restart"].as_bool() == Some(true);
                    let done = if restart {
                        text::ON_AFTER_RESTART
                    } else {
                        text::TURNED_ON
                    };
                    settings_store::set_notice_in(cx, LogTag::Windows, done[at], true);
                    this.drivers.ended = Some((done[at].to_string(), true));
                    // Its driver, and what Windows says of it now.
                    read(this, cx);
                    cx.notify();
                    return;
                }
                Ok(reply) => {
                    if let Some(vendor) = maker {
                        // Its program came with it.
                        find_programs(cx);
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

/// How long ago a driver was made.
fn age(days: i64, at: usize) -> String {
    let today = crate::schedule::now() as i64 / 86_400;
    match today - days {
        0 => text::TODAY[at].to_string(),
        1 => text::YESTERDAY[at].to_string(),
        many => text::DAYS_AGO[at].replace("{n}", &many.max(0).to_string()),
    }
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
    let at = tr.at();
    let texts = &tools(cx).drivers;
    let allowed = s.internet.drivers.allowed();
    let state = &app.drivers;
    let busy = state.checking || state.asking.is_some() || state.work.is_some();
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
    let checked = state.checked.as_ref().filter(|_| !busy).map(|time| {
        div()
            .text_xs()
            .text_color(p.dim)
            .child(text::CHECKED_AT[at].replace("{time}", time))
    });
    let folder = button(
        "drivers-folder",
        text::FOLDER[at],
        Some(IconName::FolderOpen),
        ButtonKind::Secondary,
        cx.listener(|_, _: &ClickEvent, _, cx| open_downloads(cx)),
        ui,
        cx,
    );
    let info = Page::Drivers.info(s.language, s.mode);
    let commands = h_flex()
        .flex_wrap()
        .gap_2()
        .items_center()
        .children(checked)
        .child(folder)
        .children(check_button);
    let header = page_header_with(info.title, s.explain.pick(texts.text), commands, &p);
    let mut blocks = vec![header.into_any_element()];
    if !allowed {
        blocks.extend(consent_card(app, InternetUse::Drivers, ui, tr, s, cx));
    }
    blocks.extend(activity(app, ui, s, cx).map(IntoElement::into_any_element));
    if !busy {
        for at in 0..app.drivers.kept.len() {
            blocks.push(kept_card(app, at, ui, tr, cx).into_any_element());
        }
    }
    let cards: Vec<Device> = (app.drivers.devices.iter())
        .filter(|device| device.display && device.vendor().is_some())
        .cloned()
        .collect();
    if cards.is_empty() {
        let said = if app.drivers.read {
            text::NO_CARDS[at]
        } else {
            text::READING_DEVICES[at]
        };
        blocks.push(card(&p).child(body_text(said, &p)).into_any_element());
    }
    for device in &cards {
        blocks.push(graphics_card(app, device, busy, ui, s, cx).into_any_element());
    }
    blocks.extend(trouble_card(app, ui, at, cx).map(IntoElement::into_any_element));
    blocks.extend(programs(app, ui, tr, s, cx).map(IntoElement::into_any_element));
    blocks.push(updates(app, busy, ui, s, cx).into_any_element());
    blocks.push(everything(app, ui, at, cx).into_any_element());
    page("drivers", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// What is going on now, how the last installation went, and the way back
/// from the driver's settings; nothing when there is nothing to say.
fn activity(app: &AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Option<Div> {
    let p = ui.p;
    let texts = &tools(cx).drivers;
    let state = &app.drivers;
    let maker = |text: &str, vendor: Vendor| text.replace("{maker}", vendor.name());
    let mut arrived = None;
    let now = match state.work {
        Some(Work::Updates) => Some(texts.working.to_string()),
        Some(Work::Installer(vendor)) => Some(maker(texts.installer_open, vendor)),
        Some(Work::Unpack(vendor)) => Some(maker(texts.unpacking, vendor)),
        Some(Work::Backup) => Some(texts.backing_up.to_string()),
        Some(Work::Restarting) => Some(texts.restarting.to_string()),
        Some(Work::Undo) => Some(texts.settings_undoing.to_string()),
        Some(Work::TurnOn) => Some(text::TURNING_ON[crate::i18n::at(cx)].to_string()),
        Some(Work::Download(vendor, bytes)) => {
            let mut text = format!(
                "{} {}",
                maker(texts.downloading, vendor),
                afla_core::format::bytes(bytes)
            );
            if !state.size.is_empty() {
                text.push_str(&format!(" / {}", state.size));
            }
            // Only the bytes that really arrived; no bar without a size.
            arrived = size_in_bytes(&state.size).map(|all| bytes as f32 / all as f32 * 100.);
            Some(text)
        }
        None if state.checking => Some(texts.checking.to_string()),
        None => (state.asking.as_deref())
            .and_then(|id| state.card(id)?.vendor())
            .map(|vendor| maker(text::ASKING[crate::i18n::at(cx)], vendor)),
    };
    let ended = state.ended.clone().filter(|_| now.is_none());
    let undo = (state.settings_changed && s.mode == UiMode::Pro && now.is_none()).then(|| {
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(
                body_text(texts.settings_changed, &p)
                    .flex_1()
                    .min_w(size_px(260.)),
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
    if now.is_none() && ended.is_none() && undo.is_none() {
        return None;
    }
    let line = |icon: IconName, color: Hsla, text: String| {
        h_flex()
            .gap_3()
            .items_start()
            .child(
                Icon::new(icon)
                    .size(size_px(18.))
                    .mt(size_px(2.))
                    .flex_shrink_0()
                    .text_color(color),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text),
            )
    };
    Some(
        card(&p)
            .gap_3()
            .children(now.map(|text| line(IconName::Hourglass, p.accent, text)))
            .children(arrived.map(|percent| usage_bar(percent, p.accent, 6., &p)))
            .children(ended.map(|(text, well)| {
                if well {
                    line(IconName::CircleCheck, p.green_text, text)
                } else {
                    line(IconName::CircleAlert, p.danger_text, text)
                }
            }))
            .children(undo),
    )
}

/// Opens the folder of the makers' packages; only while there is one.
fn open_downloads(cx: &mut Context<AflaApp>) {
    let Some(folder) = drivers::download_folder() else {
        let at = crate::i18n::at(cx);
        settings_store::set_notice(cx, text::NO_FOLDER[at], true);
        return;
    };
    if let Err(error) = processes::open_file(&folder) {
        settings_store::set_failure_in(cx, LogTag::App, error.to_string());
    }
}

/// Deletes a package that was downloaded and not installed.
fn delete_package(vendor: Vendor, cx: &mut Context<AflaApp>) {
    let answer = crate::resident_link::remove_driver_package(cx, vendor).answer;
    cx.spawn(async move |this, cx| {
        let result = answer.await.unwrap_or(Err(TweakError::NoResident));
        let left = cx.background_executor().spawn(async { kept() }).await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.kept = left;
            if let Err(error) = result {
                let error = crate::resident_link::error_text(cx, error);
                settings_store::set_failure_in(cx, LogTag::App, error);
            }
            cx.notify();
        });
    })
    .detach();
}

/// A package on the disk: what it waits for, its folder, and how to delete it.
fn kept_card(
    app: &AflaApp,
    index: usize,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = tr.at();
    let (vendor, kept, size) = &app.drivers.kept[index];
    let vendor = *vendor;
    let title = if kept.installed.is_some() {
        text::KEPT_RESTART
    } else {
        text::KEPT
    };
    let title = title[at]
        .replace("{maker}", vendor.name())
        .replace("{version}", &kept.wish.version);
    let size = afla_core::format::bytes(*size);
    let open = small_button(
        format!("drivers-kept-open-{index}"),
        tr.open_folder,
        Some(IconName::FolderOpen),
        ButtonKind::Secondary,
        cx.listener(|_, _: &ClickEvent, _, cx| open_downloads(cx)),
        ui,
        cx,
    );
    let pro = settings_store::settings(cx).mode == UiMode::Pro;
    let delete = pro.then(|| {
        small_button(
            format!("drivers-kept-delete-{index}"),
            text::KEPT_DELETE[at],
            Some(IconName::Trash),
            ButtonKind::Ghost,
            cx.listener(move |_, _: &ClickEvent, _, cx| delete_package(vendor, cx)),
            ui,
            cx,
        )
    });
    card(&p).child(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(260.))
                    .gap_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(body_text(text::KEPT_TEXT[at].replace("{size}", &size), &p)),
            )
            .child(open)
            .children(delete),
    )
}

/// How a card's driver is, against its maker's latest.
#[derive(Clone, Copy, PartialEq)]
enum Standing {
    Off,
    Missing,
    /// Nobody asked the maker yet.
    Unchecked,
    Newest,
    Older,
    /// The maker doesn't list the card, didn't answer, or its number and
    /// Windows' can't be compared.
    Unknown,
}

fn standing(state: &DriversState, device: &Device) -> Standing {
    let latest = state.latest.get(device.id());
    match (state.version(device), latest) {
        _ if device.off => Standing::Off,
        _ if device.basic() => Standing::Missing,
        (_, None) => Standing::Unchecked,
        (Some(here), Some(Ok(drivers))) if !drivers.is_empty() => {
            if newer(&drivers[0].version, &here) {
                Standing::Older
            } else {
                Standing::Newest
            }
        }
        _ => Standing::Unknown,
    }
}

/// A card whose driver is old while its maker had a newer one at the user's
/// last check, for the home page's advice: its name and that version. The
/// makers are asked only from this page. `today`: days since 1970.
pub(crate) fn old_driver(today: i64) -> Seen<Option<(String, String)>> {
    let state = DriversState {
        devices: drivers::devices(),
        adrenalin: drivers::adrenalin_version(),
        ..DriversState::default()
    };
    let saved = crate::settings_store::latest_drivers();
    let mut found = Seen::Is(None);
    let cards = state.devices.iter().filter(|device| {
        device.display
            && !device.off
            && matches!(device.vendor(), Some(Vendor::Nvidia | Vendor::Amd))
    });
    for card in cards {
        match (state.version(card), saved.get(card.id())) {
            (Some(here), Some(latest)) => {
                if newer(latest, &here) && today - card.date >= DRIVER_OLD_DAYS {
                    return Seen::Is(Some((card.name.clone(), latest.clone())));
                }
            }
            _ => found = Seen::NotChecked,
        }
    }
    found
}

/// One of the two numbers of a card: its name, the version, a line under it.
/// Without a version, the words that say so.
fn version_block(
    name: &str,
    version: Option<String>,
    otherwise: &str,
    note: &str,
    p: &Palette,
) -> Div {
    let value = match version {
        Some(version) => div()
            .font_family(MONO)
            .font_weight(FontWeight::BOLD)
            .child(version),
        None => div()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.muted)
            .child(otherwise.to_string()),
    };
    v_flex()
        .gap_1()
        .child(eyebrow(name, p))
        .child(
            value
                .text_size(text_px(24.))
                .line_height(text_px(32.))
                .truncate(),
        )
        .when(!note.is_empty(), |block| {
            block.child(div().text_sm().text_color(p.muted).child(note.to_string()))
        })
}

/// A graphics card: who made it, its driver and its maker's latest one side by
/// side, what is wrong, what can be done.
fn graphics_card(
    app: &AflaApp,
    device: &Device,
    busy: bool,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = crate::i18n::at(cx);
    let texts = &tools(cx).drivers;
    let state = &app.drivers;
    let vendor = device.vendor().unwrap_or(Vendor::Nvidia);
    let id = device.id().to_string();
    let latest = state.drivers_of(&id).first();
    let standing = standing(state, device);
    let sign = match standing {
        Standing::Off => Some((text::OFF, Tone::Neutral)),
        Standing::Missing => Some((text::MISSING, Tone::Accent)),
        Standing::Newest => Some((text::UP_TO_DATE, Tone::Success)),
        Standing::Older => Some((text::UPDATE, Tone::Accent)),
        Standing::Unchecked | Standing::Unknown => None,
    };
    let here = version_block(
        text::INSTALLED[at],
        (!device.basic()).then(|| shown_version(state, device)),
        text::BASIC[at],
        &if device.basic() {
            text::BASIC_NOTE[at].to_string()
        } else {
            format!("{} · {}", date_text(device.date), age(device.date, at))
        },
        &p,
    );
    // Intel's versions are not looked up.
    let asked = vendor != Vendor::Intel;
    let theirs = asked.then(|| {
        let mut note = String::new();
        if let Some(latest) = latest {
            note = latest.size.clone();
            if latest.studio {
                note = format!("{} · {note}", text::STUDIO[at]);
            }
        } else if let Some(answer) = state.latest.get(&id) {
            note = match answer {
                Err(error) => format!("{}: {error}", vendor.name()),
                Ok(_) => texts.unknown_card.replace("{maker}", vendor.name()),
            };
        }
        let otherwise = if state.latest.contains_key(&id) {
            "?"
        } else {
            text::NOT_CHECKED[at]
        };
        version_block(
            text::LATEST[at],
            latest.map(|latest| latest.version.clone()),
            otherwise,
            &note,
            &p,
        )
    });
    let warning = match standing {
        Standing::Off => Some(text::OFF_TEXT[at].to_string()),
        Standing::Missing => Some(texts.basic.to_string()),
        // Windows' own certificate signs the drivers it checked.
        _ => state
            .signers
            .get(&device.inf)
            .filter(|signer| {
                !signer.starts_with("Microsoft")
                    && !signer
                        .to_uppercase()
                        .starts_with(&vendor.name().to_uppercase())
            })
            .map(|signer| format!("{} \"{signer}\".", texts.signed_by)),
    };
    let page = official_page(vendor, latest);
    // The version in use, among those its maker still offers.
    let own = (!device.basic() && !device.off)
        .then(|| state.version(device))
        .flatten();
    let here_at = (own.as_ref())
        .and_then(|own| (state.drivers_of(&id).iter()).position(|one| one.version == *own));
    let gone = (own.as_ref())
        .filter(|_| latest.is_some() && here_at.is_none())
        .map(|own| {
            let text = text::NOT_THERE[at].replace("{maker}", vendor.name());
            div()
                .text_xs()
                .text_color(p.dim)
                .child(text.replace("{version}", own))
        });
    let again = own.zip(here_at).filter(|_| !busy).map(|(own, version)| {
        let id = id.clone();
        button(
            format!("drivers-again-{id}"),
            text::AGAIN[at].replace("{version}", &own),
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                propose(this, id.clone(), version, false, cx)
            }),
            ui,
            cx,
        )
    });
    let turn_on = (device.off && !busy).then(|| {
        let id = id.clone();
        button(
            format!("drivers-turn-on-{id}"),
            text::TURN_ON[at],
            Some(IconName::Power),
            ButtonKind::Primary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.drivers.ask_about(Ask::TurnOn(id.clone()));
                in_pro(this, cx);
            }),
            ui,
            cx,
        )
    });
    // The latest is the one in use: only that button.
    let install = (latest.is_some() && !busy && here_at != Some(0)).then(|| {
        let id = id.clone();
        button(
            format!("drivers-install-{id}"),
            texts.download,
            Some(IconName::Download),
            if matches!(standing, Standing::Older | Standing::Missing) {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            cx.listener(move |this, _: &ClickEvent, _, cx| propose(this, id.clone(), 0, false, cx)),
            ui,
            cx,
        )
    });
    let other = (latest.is_some() && !busy).then(|| {
        let id = id.clone();
        button(
            format!("drivers-other-{id}"),
            text::OTHER_VERSION[at],
            Some(IconName::ListRestart),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                propose(this, id.clone(), here_at.unwrap_or(0), false, cx);
                show_earlier(this, id.clone(), cx);
            }),
            ui,
            cx,
        )
    });
    let pro = s.mode == UiMode::Pro;
    let in_pro = ((install.is_some() || again.is_some()) && !pro)
        .then(|| div().text_xs().text_color(p.dim).child(text::IN_PRO[at]));
    // With Windows' basic driver there is nothing to clean.
    let clean = (!device.basic() && latest.is_some() && pro && !busy).then(|| {
        let id = id.clone();
        button(
            format!("drivers-clean-{id}"),
            texts.clean_button,
            Some(IconName::Eraser),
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
    // The maker is already in the line above.
    let name = device.name.strip_prefix(vendor.name());
    let name = name.map_or(device.name.as_str(), str::trim).to_string();
    card(&p)
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .child(icon_badge(IconName::Gpu, p.accent, 44., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(eyebrow(vendor.name(), &p))
                        .child(section_title(name)),
                )
                .children(sign.map(|(text, tone)| badge(text[at], tone, &p)))
                .child(small_button(
                    format!("drivers-page-{id}"),
                    texts.page,
                    Some(IconName::ExternalLink),
                    ButtonKind::Ghost,
                    move |_, _, cx| cx.open_url(&page),
                    ui,
                    cx,
                )),
        )
        .child(
            fitting_grid("drivers-versions", 2, 260. * s.text_factor(), cx)
                .gap_4()
                .pt_4()
                .border_t_1()
                .border_color(p.border)
                .child(here)
                .children(theirs),
        )
        .children(warning.map(|text| attention(text, &p)))
        .when(
            turn_on.is_some() || install.is_some() || again.is_some(),
            |card| {
                card.child(
                    h_flex()
                        .flex_wrap()
                        .gap_3()
                        .items_center()
                        .children(turn_on)
                        .children(install)
                        .children(again)
                        .children(other)
                        .children(clean)
                        .children(in_pro),
                )
            },
        )
        .children(gone)
}

/// The connected devices Windows can't use, when there are any.
fn trouble_card(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Option<Div> {
    let p = ui.p;
    let troubles = &app.drivers.troubles;
    if troubles.is_empty() {
        return None;
    }
    let missing = troubles.iter().any(|one| one.code == NO_DRIVER);
    let rows: Vec<Div> = troubles
        .iter()
        .enumerate()
        .map(|(row, one)| {
            let name = one.name.clone();
            let kind = one.class.clone();
            let known = [
                kind.or_else(|| text::bus(&one.id).map(|kind| kind[at].into())),
                maker_of(&one.id).map(String::from),
                Some(one.id.clone()),
            ];
            let known: Vec<String> = known
                .into_iter()
                .flatten()
                .filter(|part| !part.is_empty())
                .collect();
            let id = one.id.clone();
            let copy = (!id.is_empty()).then(|| {
                small_button(
                    format!("drivers-trouble-{row}"),
                    text::COPY_ID[at],
                    Some(IconName::Copy),
                    ButtonKind::Secondary,
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(id.clone()));
                        settings_store::set_notice(cx, text::ID_COPIED[at], true);
                    },
                    ui,
                    cx,
                )
            });
            list_row(&p)
                .child(row_text(
                    name.unwrap_or_else(|| text::UNKNOWN_DEVICE[at].into()),
                    known.join(" · "),
                    &p,
                ))
                .children(copy)
                .child(
                    div()
                        .max_w(relative(0.5))
                        .text_sm()
                        .text_color(p.danger_text)
                        .child(format!(
                            "{} ({} {})",
                            text::trouble(one.code)[at],
                            text::CODE[at],
                            one.code
                        )),
                )
        })
        .collect();
    let open = button(
        "drivers-device-manager",
        text::DEVICE_MANAGER[at],
        Some(IconName::ExternalLink),
        ButtonKind::Secondary,
        cx.listener(|_, _: &ClickEvent, _, cx| {
            if let Err(error) = processes::open_file(&drivers::device_manager()) {
                settings_store::set_failure_in(cx, LogTag::App, error.to_string());
            }
        }),
        ui,
        cx,
    );
    Some(
        card(&p)
            .child(
                headline(
                    IconName::TriangleAlert,
                    text::TROUBLE[at],
                    text::TROUBLE_TEXT[at].to_string(),
                    &p,
                )
                .child(open),
            )
            .child(v_flex().children(rows))
            .children(missing.then(|| body_text(text::NO_DRIVER[at], &p))),
    )
}

/// One program of the list: its name, whether it is here, what it is for, and
/// its buttons on the right.
fn program_row(
    name: &'static str,
    here: bool,
    said: AnyElement,
    actions: Vec<AnyElement>,
    at: usize,
    p: &Palette,
) -> Div {
    let state = h_flex()
        .gap_1()
        .items_center()
        .text_xs()
        .text_color(if here { p.green_text } else { p.dim })
        .when(here, |state| {
            state.child(Icon::new(IconName::CircleCheck).size(size_px(13.)))
        })
        .child(if here {
            text::HERE[at]
        } else {
            text::NOT_HERE[at]
        });
    list_row(p)
        .flex_wrap()
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(300.))
                .gap_1()
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_3()
                        .items_center()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                        .child(state),
                )
                .child(said),
        )
        .child(h_flex().gap_2().items_center().children(actions))
}

/// The programs of the makers of this PC's graphics cards: open them, or
/// download those that are not here.
fn programs(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let at = tr.at();
    let texts = &tools(cx).drivers;
    let state = &app.drivers;
    // A card in use before one that is off.
    let card_of = |vendor: Vendor| {
        (state.devices.iter())
            .filter(|device| device.display && device.vendor() == Some(vendor))
            .min_by_key(|device| device.off)
    };
    let mut rows = Vec::new();
    for program in MakerApp::ALL {
        let Some(device) = card_of(program.vendor()) else {
            continue;
        };
        let found = (state.maker_apps.iter()).find(|(one, _)| *one == program);
        let key = format!("drivers-maker-{program:?}");
        let mut said = text::app(program)[at].to_string();
        let action = if let Some((_, opens)) = found {
            let opens = opens.clone();
            Some(small_button(
                key,
                texts.inspector_open,
                Some(IconName::ExternalLink),
                ButtonKind::Secondary,
                cx.listener(move |_, _: &ClickEvent, _, cx| {
                    open_maker_app(program, opens.clone(), cx)
                }),
                ui,
                cx,
            ))
        } else if let Some(id) = program.id() {
            said = format!("{said} {}", text::FROM_STORE[at]);
            Some(if crate::downloads::is_active(cx, id) {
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
            })
        } else {
            let id = device.id().to_string();
            let answer = state.latest.get(&id);
            // Only the site is left when AMD has no driver for the card.
            if matches!(answer, Some(Ok(drivers)) if drivers.is_empty()) {
                said = texts
                    .unknown_card
                    .replace("{maker}", program.vendor().name());
                Some(small_button(
                    key,
                    texts.page,
                    Some(IconName::ExternalLink),
                    ButtonKind::Secondary,
                    |_, _, cx| cx.open_url(AMD_PAGE),
                    ui,
                    cx,
                ))
            } else {
                said = format!("{said} {}", text::AMD_WITH_DRIVER[at]);
                if s.mode != UiMode::Pro {
                    said = format!("{said} {}", text::IN_PRO[at]);
                }
                // Windows Update can take a minute: AMD has answered by then.
                let ready = state.work.is_none()
                    && state.asking.is_none()
                    && (!state.checking || answer.is_some());
                ready.then(|| {
                    small_button(
                        key,
                        texts.download,
                        Some(IconName::Download),
                        ButtonKind::Secondary,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            get_program(this, id.clone(), cx);
                        }),
                        ui,
                        cx,
                    )
                })
            }
        };
        rows.push(program_row(
            program.name(),
            found.is_some(),
            body_text(said, &p).into_any_element(),
            action.into_iter().collect(),
            at,
            &p,
        ));
        // The last of NVIDIA's three.
        if program == MakerApp::NvidiaPanel && !device.basic() {
            rows.push(inspector(app, ui, tr, s, cx));
        }
    }
    if rows.is_empty() {
        return None;
    }
    let rows = rows.into_iter().enumerate();
    Some(
        card(&p)
            .gap_0()
            .child(headline(IconName::Package, text::APPS[at], text::APPS_TEXT[at], &p).pb_4())
            // One after the other, as the optimizations.
            .children(rows.map(|(turn, row)| {
                let rise = Some(("drivers".into(), Some(turn)));
                rise_into_place(row, rise, &format!("program-{turn}"), ui.m)
            })),
    )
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
        Some(icon_button(
            "drivers-inspector-show",
            IconName::FolderOpen,
            tr.open_folder,
            32.,
            p.surface,
            Some(Box::new(cx.listener(move |_, _: &ClickEvent, _, cx| {
                if let Err(error) = processes::show_in_folder(&program) {
                    settings_store::set_failure_in(cx, LogTag::App, error.to_string());
                }
                // Its file may be gone.
                find_programs(cx);
            }))),
            ui,
            cx,
        ))
    } else if !busy {
        Some(icon_button(
            "drivers-inspector-folder",
            IconName::FolderOpen,
            texts.inspector_change,
            32.,
            p.surface,
            Some(Box::new(cx.listener(|_, _: &ClickEvent, _, cx| {
                pick_inspector_folder(cx)
            }))),
            ui,
            cx,
        ))
    } else {
        None
    };
    let refused = (app.drivers.inspector_refused && program.is_none())
        .then(|| attention(texts.inspector_refused, &p));
    let said = v_flex()
        .gap_1()
        .child(body_text(s.explain.pick(texts.inspector_text), &p))
        .child(
            div()
                .text_xs()
                .text_color(p.dim)
                .child(format!("{} {folder}", texts.inspector_folder)),
        )
        .children(refused);
    let action = if busy {
        badge(tr.programs_in_progress, Tone::Accent, &p).into_any_element()
    } else if let Some(program) = app.drivers.inspector.clone() {
        small_button(
            "drivers-inspector-open",
            texts.inspector_open,
            Some(IconName::ExternalLink),
            ButtonKind::Secondary,
            cx.listener(move |_, _: &ClickEvent, _, cx| open_inspector(program.clone(), cx)),
            ui,
            cx,
        )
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
    };
    let page = icon_button(
        "drivers-inspector-page",
        IconName::Globe,
        texts.inspector_page,
        32.,
        p.surface,
        Some(Box::new(|_, _, cx| cx.open_url(profile_inspector::PAGE))),
        ui,
        cx,
    );
    program_row(
        profile_inspector::NAME,
        program.is_some(),
        said.into_any_element(),
        folder_button.into_iter().chain([page, action]).collect(),
        tr.at(),
        &p,
    )
}

/// What Windows Update has that is newer.
fn updates(app: &AflaApp, busy: bool, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = crate::i18n::at(cx);
    let texts = &tools(cx).drivers;
    let pro = s.mode == UiMode::Pro;
    let state = &app.drivers;
    let (offers, said): (&[Offer], String) = match &state.offers {
        _ if state.checking => (&[], text::OFFERS_WAIT[at].to_string()),
        None => (&[], text::OFFERS_LATER[at].to_string()),
        Some(Err(error)) => (&[], format!("{}: {error}", texts.check_failed)),
        Some(Ok(offers)) if offers.iter().all(|offer| offer.firmware) => {
            (offers, texts.nothing.to_string())
        }
        Some(Ok(offers)) => (offers, s.explain.pick(texts.offers_text).to_string()),
    };
    let drivers: Vec<&Offer> = offers.iter().filter(|offer| !offer.firmware).collect();
    let all: Vec<UpdateRef> = drivers
        .iter()
        .flat_map(|offer| offer.updates.clone())
        .collect();
    let names: Vec<String> = drivers.iter().map(|offer| offer.model.clone()).collect();
    let windows_update = small_button(
        "drivers-windows-update",
        texts.windows_update,
        Some(IconName::ExternalLink),
        ButtonKind::Ghost,
        |_, _, cx| cx.open_url(WINDOWS_UPDATE),
        ui,
        cx,
    );
    let install_all = (pro && !busy && drivers.len() > 1).then(|| {
        small_button(
            "drivers-all",
            texts.install_all,
            Some(IconName::Download),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.drivers.ask = Some(Ask::Updates(all.clone(), names.clone()));
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    let mut rows = v_flex();
    for (at, offer) in offers.iter().enumerate() {
        let now = match offer.device.map(|at| state.devices.get(at)) {
            Some(Some(device)) if device.provider != "Microsoft" => installed(state, device, cx),
            Some(Some(_)) if !offer.firmware => texts.generic.to_string(),
            _ => String::new(),
        };
        let install = (pro && !busy && !offer.firmware).then(|| {
            let (wanted, name) = (offer.updates.clone(), offer.model.clone());
            small_button(
                format!("drivers-install-{at}"),
                texts.install,
                Some(IconName::Download),
                ButtonKind::Ghost,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.drivers.ask = Some(Ask::Updates(wanted.clone(), vec![name.clone()]));
                    cx.notify();
                }),
                ui,
                cx,
            )
        });
        rows = rows.child(
            list_row(&p)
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
                                        .min_w_0()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(offer.model.clone()),
                                )
                                .when(offer.firmware, |title| {
                                    title.child(badge(texts.firmware, Tone::Neutral, &p))
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.muted)
                                .child(offer.title.clone()),
                        )
                        .when(!now.is_empty(), |info| {
                            info.child(div().text_xs().text_color(p.dim).child(now))
                        }),
                )
                .child(
                    v_flex()
                        .flex_shrink_0()
                        .items_end()
                        .font_family(MONO)
                        .text_xs()
                        .text_color(p.muted)
                        .child(date_text(offer.date))
                        .child(afla_core::format::bytes(offer.bytes)),
                )
                .children(install),
        );
    }
    card(&p)
        .child(
            headline(IconName::Package, texts.offers, said, &p)
                .children(install_all)
                .child(windows_update),
        )
        .when(!pro && !drivers.is_empty(), |list| {
            list.child(body_text(texts.pro, &p))
        })
        .when(!offers.is_empty(), |list| list.child(rows))
        .when(offers.iter().any(|offer| offer.firmware), |list| {
            list.child(body_text(texts.firmware_text, &p))
        })
}

/// Every driver that is not Windows' own, when asked.
fn everything(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let state = &app.drivers;
    let others: Vec<&Device> = state
        .devices
        .iter()
        .filter(|device| !device.display && device.provider != "Microsoft")
        .collect();
    let (label, icon) = if state.show_all {
        (text::HIDE[at], IconName::ChevronUp)
    } else {
        (text::SHOW[at], IconName::ChevronDown)
    };
    let said = text::OTHERS_TEXT[at].replace("{n}", &others.len().to_string());
    let show = (!others.is_empty()).then(|| {
        small_button(
            "drivers-show-all",
            label,
            Some(icon),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.drivers.show_all = !this.drivers.show_all;
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    let rows = others.iter().filter(|_| state.show_all).map(|device| {
        list_row(&p)
            .child(row_text(
                device.name.clone(),
                format!("{} · {}", device.class, device.provider),
                &p,
            ))
            .child(
                v_flex()
                    .flex_shrink_0()
                    .items_end()
                    .font_family(MONO)
                    .text_xs()
                    .child(device.version.clone())
                    .child(div().text_color(p.dim).child(date_text(device.date))),
            )
    });
    card(&p)
        .child(headline(IconName::Layers, text::OTHERS[at], said, &p).children(show))
        .when(state.show_all, |list| list.child(v_flex().children(rows)))
}

/// The versions to pick from, NVIDIA's for creative programs on their own
/// line; nothing when there is only one. The earlier ones show when asked.
fn versions(app: &AflaApp, card: &str, ui: &Ui, cx: &mut Context<AflaApp>) -> Option<Div> {
    const FEW: usize = 5;
    let at = crate::i18n::at(cx);
    let texts = &tools(cx).drivers;
    let drivers = app.drivers.drivers_of(card);
    let here = app
        .drivers
        .card(card)
        .and_then(|card| app.drivers.version(card));
    let in_use = text::IN_USE[crate::i18n::at(cx)];
    if drivers.len() < 2 {
        return None;
    }
    let chosen = drivers.get(app.drivers.version);
    let released = chosen.and_then(|one| {
        let text = text::RELEASED[at].replace("{date}", &date_text(one.date?));
        Some(body_text(text.replace("{size}", &one.size), &ui.p).text_sm())
    });
    let older = chosen
        .zip(here.as_ref())
        .is_some_and(|(one, here)| newer(here, &one.version));
    let mut rows = (v_flex().gap_2().children(released)).when(older, |rows| {
        rows.child(attention(text::OLDER_NOTE[at], &ui.p))
    });
    for (studio, label) in [(false, texts.version), (true, texts.studio)] {
        let mut row = h_flex().flex_1().min_w_0().flex_wrap().gap_1();
        let mut count = 0;
        for (at, one) in drivers.iter().enumerate() {
            if one.studio != studio {
                continue;
            }
            count += 1;
            let known = at == app.drivers.version || here.as_ref() == Some(&one.version);
            if count > FEW && !app.drivers.earlier && !known {
                continue;
            }
            row = row.child(small_button(
                format!("drivers-version-{at}"),
                if here.as_ref() == Some(&one.version) {
                    format!("{} · {in_use}", one.version)
                } else {
                    one.version.clone()
                },
                None,
                ButtonKind::Choice(at == app.drivers.version),
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.drivers.version = at;
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        if count > 0 {
            let label = div()
                .w(size_px(76.))
                .flex_shrink_0()
                .pt(size_px(5.))
                .text_sm()
                .text_color(ui.p.muted)
                .child(label);
            rows = rows.child(h_flex().items_start().child(label).child(row));
        }
    }
    let looking = app.drivers.earlier_of.get(card) == Some(&false);
    if looking {
        rows = rows.child(body_text(text::LOOKING[at], &ui.p).text_sm());
    } else if !app.drivers.earlier {
        let id = card.to_string();
        rows = rows.child(h_flex().child(small_button(
            "drivers-earlier",
            text::EARLIER[at],
            Some(IconName::ListRestart),
            ButtonKind::Ghost,
            cx.listener(move |this, _: &ClickEvent, _, cx| show_earlier(this, id.clone(), cx)),
            ui,
            cx,
        )));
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
    let at = tr.at();
    let accept = driver_parts::ACCEPT[at];
    // This card is off: its driver alone won't bring it back.
    let off = matches!(ask, Ask::Maker(card) | Ask::Clean(card)
        if app.drivers.card(card).is_some_and(|card| card.off));
    let (title, text, yes) = match ask {
        Ask::Updates(..) => (texts.ask_updates, texts.ask_updates_text, texts.install),
        Ask::Maker(_) => (texts.ask_maker, texts.ask_maker_text, accept),
        Ask::Clean(_) => (texts.ask_clean, texts.ask_clean_text, texts.prepare),
        Ask::Restart(_) => (texts.ask_restart, texts.ask_restart_text, texts.restart_now),
        Ask::TurnOn(_) => (text::ASK_ON[at], text::ASK_ON_TEXT[at], text::TURN_ON[at]),
        Ask::Pro(then) => (
            text::ASK_PRO[at],
            if matches!(**then, Ask::TurnOn(_)) {
                text::ASK_ON_PRO[at]
            } else {
                text::ASK_PRO_TEXT[at]
            },
            text::SWITCH_TO_PRO[at],
        ),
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
        .when(off, |body| body.child(attention(text::OFF_TEXT[at], &p)))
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
    let area = crate::app::wheel_scrolls(div().id("drivers-ask-scroll"), scroll)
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
