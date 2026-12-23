//! Drivers (PRD §6.2): the graphics cards, what Windows
//! Update has that is newer, and the installed ones. Installing is for Pro:
//! the resident does it.

use std::collections::HashMap;
use std::time::Duration;

use afla_core::drivers::{
    AMD_PAGE, Device, InstallReport, Latest, Offer, UpdateRef, Vendor, newer, nvidia_version,
    offers,
};
use afla_core::log::LogTag;
use afla_core::settings::{InternetUse, Settings, UiMode};
use afla_system::drivers;
use afla_system::resident::serde_json;
use futures::StreamExt as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, Question};
use crate::i18n::Tr;
use crate::i18n::tools::tools;
use crate::pages::Page;
use crate::programs_page::consent_card;
use crate::resident_link::TweakError;
use crate::sched_fields::date_text;
use crate::settings_store;
use crate::widgets::*;

const WINDOWS_UPDATE: &str = "ms-settings:windowsupdate-optionalupdates";
/// How often the page reads how much of the maker's package arrived.
const TICK: Duration = Duration::from_millis(500);

/// The makers whose latest driver the app looks for and installs.
const MAKERS: [Vendor; 2] = [Vendor::Nvidia, Vendor::Amd];

/// What waits for a yes.
#[derive(Clone, PartialEq)]
enum Ask {
    /// Drivers of Windows Update, with the names to show.
    Updates(Vec<UpdateRef>, Vec<String>),
    /// The latest driver of the graphics card's maker.
    Maker(Vendor),
    /// Get the clean installation ready.
    Clean,
    /// It is ready: restart in safe mode.
    Restart,
}

/// What the resident is doing.
#[derive(Clone, Copy, PartialEq)]
enum Work {
    Updates,
    /// How many bytes arrived.
    Download(Vendor, u64),
    Backup,
    Installer(Vendor),
    Restarting,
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
    /// NVIDIA's and AMD's latest, for the cards of this PC; the inner
    /// `None`: the card is not in the maker's lists.
    latest: [Option<Result<Option<Latest>, String>>; 2],
    /// The version of AMD's program in use.
    adrenalin: Option<String>,
    ask: Option<Ask>,
    work: Option<Work>,
    /// The clean installation is ready; whether BitLocker is on.
    prepared: Option<bool>,
    /// How the last installation went, and whether all is well.
    ended: Option<(String, bool)>,
    show_all: bool,
}

impl DriversState {
    pub fn busy(&self) -> bool {
        self.work.is_some()
    }

    /// False when nothing was open.
    pub fn close_dialog(&mut self) -> bool {
        self.ask.take().is_some()
    }

    fn card(&self, vendor: Vendor) -> Option<&Device> {
        self.devices
            .iter()
            .find(|device| device.display && device.vendor() == Some(vendor))
    }

    fn latest(&self, vendor: Vendor) -> Option<&Result<Option<Latest>, String>> {
        let at = MAKERS.iter().position(|maker| *maker == vendor)?;
        self.latest[at].as_ref()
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
    let task = cx.background_executor().spawn(async {
        let devices = drivers::devices();
        let signers: HashMap<String, String> = devices
            .iter()
            .filter(|device| device.display && !device.basic())
            .filter_map(|device| Some((device.inf.clone(), drivers::signer(&device.inf)?)))
            .collect();
        (devices, signers, drivers::adrenalin_version())
    });
    cx.spawn(async move |this, cx| {
        let (devices, signers, adrenalin) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.devices = devices;
            this.drivers.signers = signers;
            this.drivers.adrenalin = adrenalin;
            // Development builds only: AFLA_DEV_DRIVERS=1 checks at once.
            if crate::app::dev_env("AFLA_DEV_DRIVERS").is_some()
                && this.drivers.offers.is_none()
                && settings_store::settings(cx).internet.drivers.allowed()
            {
                check(this, cx);
            }
            // And its two questions: AFLA_DEV_CLEAN=prepare or restart.
            if let Some(ask) = crate::app::dev_env("AFLA_DEV_CLEAN") {
                this.drivers.prepared = Some(true);
                this.drivers.ask = Some(if ask == "restart" {
                    Ask::Restart
                } else {
                    Ask::Clean
                });
            }
            cx.notify();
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
    let makers = MAKERS.map(|vendor| {
        let card = app.drivers.card(vendor).map(|device| device.name.clone());
        cx.background_executor()
            .spawn(async move { card.map(|card| drivers::latest(vendor, &card)) })
    });
    let windows = cx.background_executor().spawn(async {
        // Read again: one may have been installed meanwhile.
        let devices = drivers::devices();
        let offers = drivers::search().map(|updates| offers(&devices, &updates));
        (devices, offers)
    });
    cx.spawn(async move |this, cx| {
        // The makers answer in a second, Windows Update can take a minute.
        let [nvidia, amd] = makers;
        let latest = [nvidia.await, amd.await];
        let _ = this.update(cx, |this, cx| {
            this.drivers.latest = latest;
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
    app.drivers.ended = None;
    let (mut job, maker) = match &ask {
        Ask::Updates(updates, _) => {
            app.drivers.work = Some(Work::Updates);
            let job = crate::resident_link::install_drivers(cx, updates, texts.title);
            (job, None)
        }
        Ask::Maker(vendor) => {
            app.drivers.work = Some(Work::Download(*vendor, 0));
            let job = crate::resident_link::install_maker(cx, *vendor);
            (job, Some(*vendor))
        }
        Ask::Clean => {
            app.drivers.work = Some(Work::Download(Vendor::Nvidia, 0));
            let job = crate::resident_link::clean_nvidia(cx, false);
            (job, Some(Vendor::Nvidia))
        }
        Ask::Restart => {
            app.drivers.work = Some(Work::Restarting);
            (crate::resident_link::clean_nvidia(cx, true), None)
        }
    };
    cx.notify();
    if let Some(vendor) = maker {
        follow_download(vendor, cx);
        cx.spawn(async move |this, cx| {
            while let Some(step) = job.progress.next().await {
                let work = match step.as_str() {
                    "driver_installer" => Work::Installer(vendor),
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
        let (devices, adrenalin) = cx
            .background_executor()
            .spawn(async { (drivers::devices(), drivers::adrenalin_version()) })
            .await;
        let _ = this.update(cx, |this, cx| {
            this.drivers.work = None;
            this.drivers.devices = devices;
            this.drivers.adrenalin = adrenalin;
            let (text, well) = match result {
                Err(error) => {
                    // What was prepared may be gone: the next click starts over.
                    this.drivers.prepared = None;
                    let error = crate::resident_link::error_text(cx, error);
                    (format!("{}: {error}", texts.failed), false)
                }
                // Ready: the second question.
                Ok(reply) if ask == Ask::Clean => {
                    this.drivers.prepared = Some(reply["bitlocker"].as_bool() == Some(true));
                    this.drivers.ask = Some(Ask::Restart);
                    cx.notify();
                    return;
                }
                Ok(_) if ask == Ask::Restart => {
                    this.drivers.work = Some(Work::Restarting);
                    cx.notify();
                    return;
                }
                Ok(reply) => {
                    if let Some(vendor) = maker {
                        let state = &this.drivers;
                        let version = state.card(vendor).map(|card| shown_version(state, card));
                        let done = texts.done_maker.replace("{maker}", vendor.name());
                        let done = format!("{done} {}", version.unwrap_or_default());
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
        Vendor::Amd => AMD_PAGE,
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
        (Some(Work::Backup), _) => Some(texts.backing_up.to_string()),
        (Some(Work::Restarting), _) => Some(texts.restarting.to_string()),
        (Some(Work::Download(vendor, bytes)), _) => {
            let mut text = format!(
                "{} {}",
                texts.downloading.replace("{maker}", vendor.name()),
                afla_core::format::bytes(bytes)
            );
            if let Some(Ok(Some(latest))) = state.latest(vendor)
                && !latest.size.is_empty()
            {
                text.push_str(&format!(" / {}", latest.size));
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
        .children(cards);
    let info = Page::Drivers.info(s.language, s.mode);
    let mut blocks = vec![
        page_header(info.title, s.explain.pick(texts.text), &p).into_any_element(),
        main.into_any_element(),
    ];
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
    let nvidia = vendor == Vendor::Nvidia;
    let latest = match state.latest(vendor) {
        Some(Ok(latest)) => latest.as_ref(),
        _ => None,
    };
    let update = latest.is_some_and(|latest| {
        (state.version(device)).is_none_or(|installed| newer(&latest.version, &installed))
    });
    let status = match state.latest(vendor) {
        Some(Ok(Some(latest))) => Some(if update {
            (format!("{} {}", texts.latest, latest.version), p.text)
        } else {
            (texts.newest.to_string(), p.green_text)
        }),
        Some(Ok(None)) => {
            let text = texts.unknown_card.replace("{maker}", vendor.name());
            Some((text, p.muted))
        }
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
        small_button(
            format!("drivers-install-{}", vendor.name()),
            texts.download,
            Some(IconName::Download),
            if update {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.drivers.ask = Some(Ask::Maker(vendor));
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    let clean = (nvidia && latest.is_some() && s.mode == UiMode::Pro && !busy).then(|| {
        small_button(
            "drivers-clean",
            texts.clean_button,
            None,
            ButtonKind::Ghost,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.drivers.ask = Some(if this.drivers.prepared.is_some() {
                    Ask::Restart
                } else {
                    Ask::Clean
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
            format!("drivers-page-{}", vendor.name()),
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

pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let texts = &tools(cx).drivers;
    let ask = app.drivers.ask.as_ref()?;
    let (title, text, yes) = match ask {
        Ask::Updates(..) => (texts.ask_updates, texts.ask_updates_text, texts.install),
        Ask::Maker(_) => (texts.ask_maker, texts.ask_maker_text, texts.install),
        Ask::Clean => (texts.ask_clean, texts.ask_clean_text, texts.prepare),
        Ask::Restart => (texts.ask_restart, texts.ask_restart_text, texts.restart_now),
    };
    let maker = match ask {
        Ask::Maker(vendor) => *vendor,
        _ => Vendor::Nvidia,
    };
    let title = title.replace("{maker}", maker.name());
    let text = text.replace("{maker}", maker.name());
    let names = match ask {
        Ask::Updates(_, names) => names.join(", "),
        _ => String::new(),
    };
    let bitlocker = *ask == Ask::Restart && app.drivers.prepared == Some(true);
    let body = v_flex()
        .gap_3()
        .when(!names.is_empty(), |body| {
            body.child(div().text_sm().child(names))
        })
        .child(body_text(text, &p))
        .when(bitlocker, |body| {
            body.child(
                div()
                    .text_sm()
                    .text_color(p.danger_text)
                    .child(texts.bitlocker_on),
            )
        });
    Some(crate::app::ask(
        Question {
            id: "drivers-ask",
            icon: IconName::Cpu,
            title: title.into(),
            yes: yes.into(),
            kind: if *ask == Ask::Restart {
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
