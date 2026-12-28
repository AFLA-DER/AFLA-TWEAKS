//! "Tailored services": what the user does with the PC decides how the
//! services of Windows start. What they don't use is disabled, the rest waits
//! on manual, and the other programs' services go no further than manual. No
//! OS calls here; the resident changes them one by one, as the Services page.
//!
//! The author chose the list on 26/12/2026, from how each service starts in a
//! new Windows 11 Pro and from Microsoft's guide for Windows IoT Enterprise
//! (learn.microsoft.com/windows/iot/iot-enterprise/optimize/services).
//! A service of Windows that is not here is never touched: the firewall, the
//! antivirus, Windows Update, sound and what the network needs to work are left
//! out on purpose.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::services::{Service, StartKind};
use StartKind::{Automatic, Delayed, Disabled, Manual};

/// What the user may do with the PC: one question each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    Wifi,
    Bluetooth,
    Sharing,
    Vpn,
    Hotspot,
    RemoteControl,
    Printing,
    Camera,
    Biometrics,
    Cards,
    Sim,
    Tablet,
    Midi,
    Xbox,
    Casting,
    Phone,
    Mail,
    Maps,
    Location,
    Search,
    Ai,
    Virtual,
    Work,
    Backup,
    Parental,
    Insider,
    Fax,
    Diagnostics,
}

impl Use {
    /// In the order of the questions.
    pub const ALL: [Self; 28] = [
        Self::Wifi,
        Self::Bluetooth,
        Self::Sharing,
        Self::Vpn,
        Self::Hotspot,
        Self::RemoteControl,
        Self::Printing,
        Self::Camera,
        Self::Biometrics,
        Self::Cards,
        Self::Sim,
        Self::Tablet,
        Self::Midi,
        Self::Xbox,
        Self::Casting,
        Self::Phone,
        Self::Mail,
        Self::Maps,
        Self::Location,
        Self::Search,
        Self::Ai,
        Self::Virtual,
        Self::Work,
        Self::Backup,
        Self::Parental,
        Self::Insider,
        Self::Fax,
        Self::Diagnostics,
    ];

    /// The service that says whether it was already turned off.
    pub fn main(self) -> &'static str {
        RULES
            .iter()
            .find(|rule| rule.uses.first() == Some(&self))
            .map_or("", |rule| rule.names[0])
    }
}

/// How a service should start for who uses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goal {
    Put(StartKind),
    /// As it is; if it was disabled, as here.
    Keep(StartKind),
}
use Goal::{Keep, Put};

/// Services that go together. With uses, they are disabled when the user does
/// none of them; without, the goal is for everybody.
struct Rule {
    names: &'static [&'static str],
    uses: &'static [Use],
    goal: Goal,
}

const fn rule(names: &'static [&'static str], uses: &'static [Use], goal: Goal) -> Rule {
    Rule { names, uses, goal }
}

const RULES: &[Rule] = &[
    rule(&["WlanSvc"], &[Use::Wifi], Keep(Automatic)),
    rule(&["wcncsvc", "WFDSConMgrSvc"], &[Use::Wifi], Put(Manual)),
    rule(
        &[
            "bthserv",
            "BthAvctpSvc",
            "BTAGService",
            "BluetoothUserService",
        ],
        &[Use::Bluetooth],
        Put(Manual),
    ),
    rule(
        &["LanmanServer", "FDResPub", "lltdsvc"],
        &[Use::Sharing],
        Put(Manual),
    ),
    rule(&["RasMan", "RasAuto", "SstpSvc"], &[Use::Vpn], Put(Manual)),
    rule(&["icssvc"], &[Use::Hotspot], Put(Manual)),
    rule(
        &["SharedAccess"],
        &[Use::Hotspot, Use::Virtual],
        Put(Manual),
    ),
    rule(
        &[
            "TermService",
            "SessionEnv",
            "UmRdpService",
            "WinRM",
            "Wecsvc",
        ],
        &[Use::RemoteControl],
        Put(Manual),
    ),
    // Nothing starts the spooler when it is on manual: who prints keeps it.
    rule(&["Spooler"], &[Use::Printing], Keep(Automatic)),
    rule(
        &[
            "PrintNotify",
            "PrintWorkflowUserSvc",
            "PrintDeviceConfigurationService",
            "PrintScanBrokerService",
            "McpManagementService",
        ],
        &[Use::Printing],
        Put(Manual),
    ),
    rule(&["StiSvc"], &[Use::Camera], Keep(Manual)),
    rule(
        &["FrameServer", "FrameServerMonitor", "WiaRpc"],
        &[Use::Camera],
        Put(Manual),
    ),
    rule(&["WbioSrvc"], &[Use::Biometrics], Put(Manual)),
    rule(
        &[
            "SCardSvr",
            "ScDeviceEnum",
            "SCPolicySvc",
            "CertPropSvc",
            "SEMgrSvc",
            "WalletService",
        ],
        &[Use::Cards],
        Put(Manual),
    ),
    rule(
        &["WwanSvc", "autotimesvc", "wlpasvc"],
        &[Use::Sim],
        Put(Manual),
    ),
    rule(
        &[
            "PenService",
            "SensorService",
            "SensorDataService",
            "SensrSvc",
        ],
        &[Use::Tablet],
        Put(Manual),
    ),
    rule(&["midisrv"], &[Use::Midi], Put(Manual)),
    rule(
        &[
            "XblAuthManager",
            "XblGameSave",
            "XboxNetApiSvc",
            "XboxGipSvc",
            "BcastDVRUserService",
            "GamingServices",
            "GamingServicesNet",
        ],
        &[Use::Xbox],
        Put(Manual),
    ),
    // IPv6 tunnels for the Xbox voice chat, ports for Linux.
    rule(&["iphlpsvc"], &[Use::Xbox, Use::Virtual], Keep(Automatic)),
    rule(
        &["SSDPSRV", "upnphost", "WMPNetworkSvc", "QWAVE", "ApxSvc"],
        &[Use::Casting],
        Put(Manual),
    ),
    rule(
        &["PhoneSvc", "MessagingService", "SmsRouter"],
        &[Use::Phone],
        Put(Manual),
    ),
    rule(
        &[
            "OneSyncSvc",
            "PimIndexMaintenanceSvc",
            "UnistoreSvc",
            "UserDataSvc",
        ],
        &[Use::Mail],
        Put(Manual),
    ),
    rule(&["MapsBroker"], &[Use::Maps], Put(Manual)),
    rule(&["lfsvc"], &[Use::Location], Put(Manual)),
    rule(&["WSearch"], &[Use::Search], Keep(Delayed)),
    rule(&["WSAIFabricSvc", "AarSvc"], &[Use::Ai], Put(Manual)),
    rule(
        &[
            "HvHost",
            "vmms",
            "vmcompute",
            "hns",
            "nvagent",
            "HgClientService",
            "CmService",
            "CmAgent",
            "WSLService",
            "P9RdrService",
            "vmicguestinterface",
            "vmicheartbeat",
            "vmickvpexchange",
            "vmicrdv",
            "vmicshutdown",
            "vmictimesync",
            "vmicvmsession",
            "vmicvss",
        ],
        &[Use::Virtual],
        Put(Manual),
    ),
    rule(
        &[
            "Netlogon",
            "workfolderssvc",
            "PeerDistSvc",
            "NcaSvc",
            "CscService",
            "AppMgmt",
            "EntAppSvc",
            "dmwappushservice",
            "Sense",
        ],
        &[Use::Work],
        Keep(Manual),
    ),
    rule(
        &["SDRSVC", "wbengine", "fhsvc"],
        &[Use::Backup],
        Put(Manual),
    ),
    rule(&["WpcMonSvc"], &[Use::Parental], Put(Manual)),
    rule(&["wisvc"], &[Use::Insider], Put(Manual)),
    rule(&["Fax"], &[Use::Fax], Put(Manual)),
    rule(&["DiagTrack"], &[Use::Diagnostics], Keep(Automatic)),
    // For everybody.
    rule(&["SysMain", "RetailDemo", "AxInstSV"], &[], Put(Disabled)),
    rule(&["TrkWks"], &[], Put(Automatic)),
    rule(
        &[
            "ALG",
            "AssignedAccessManagerSvc",
            "CaptureService",
            "cbdhsvc",
            "CDPSvc",
            "CloudBackupRestoreSvc",
            "cloudidsvc",
            "ConsentUxUserSvc",
            "dcsvc",
            "defragsvc",
            "DevicePickerUserSvc",
            "DevicesFlowUserSvc",
            "diagsvc",
            "DmEnrollmentSvc",
            "DoSvc",
            "DsSvc",
            "edgeupdate",
            "edgeupdatem",
            "embeddedmode",
            "fdPHost",
            "FontCache3.0.0.0",
            "hpatchmon",
            "IKEEXT",
            "InventorySvc",
            "IpxlatCfgSvc",
            "KtmRm",
            "LxpSvc",
            "MicrosoftEdgeElevationService",
            "MSDTC",
            "MSiSCSI",
            "NaturalAuthentication",
            "NcdAutoSetup",
            "NPSMSvc",
            "PcaSvc",
            "PerfHost",
            "pla",
            "PolicyAgent",
            "PushToInstall",
            "refsdedupsvc",
            "RpcLocator",
            "ShellHWDetection",
            "smphost",
            "SNMPTrap",
            "sppsvc",
            "StorSvc",
            "svsvc",
            "swprv",
            "TapiSrv",
            "Themes",
            "TieringEngineService",
            "TroubleshootingSvc",
            "UdkUserSvc",
            "vds",
            "VSS",
            "WarpJITSvc",
            "WebClient",
            "WEPHOSTSVC",
            "wercplsupport",
            "WerSvc",
            "WManSvc",
            "wmiApSrv",
            "wuqisvc",
        ],
        &[],
        Put(Manual),
    ),
    // Of the optional features of Windows, when they are on.
    rule(
        &[
            "AppHostSvc",
            "FTPSVC",
            "IISADMIN",
            "LPDSVC",
            "MSMQ",
            "MSMQTriggers",
            "NfsClnt",
            "simptcp",
            "W3LOGSVC",
            "W3SVC",
            "WAS",
            "WMSvc",
        ],
        &[],
        Put(Manual),
    ),
];

/// What the user answered and what was changed from here (`service-plan.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// Only the answers given: the others are what the PC says.
    pub uses: BTreeMap<Use, bool>,
    /// The apps' services that keep starting with the PC, or not, when the
    /// user said so; in lower case.
    pub apps: BTreeMap<String, bool>,
    /// The programs of the Startup page to turn on or off, not done yet
    /// (`StartupEntry::key`).
    pub startup: BTreeMap<String, bool>,
    /// The services, and those programs, whose tick the user changed, in lower case.
    pub flipped: BTreeSet<String>,
    /// How each service was set from here, in lower case. A different start
    /// is a later choice of the user or of Windows.
    pub set: BTreeMap<String, StartKind>,
}

/// What this PC says, besides the services.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// What seems to be used here; not known counts as used.
    pub uses: BTreeMap<Use, bool>,
    /// The Internet arrives by Wi-Fi now.
    pub online_by_wifi: bool,
    /// The services Windows lets nobody change, in lower case.
    pub protected: HashSet<String>,
    /// The apps that start with the PC (`app_folder`).
    pub starting: HashSet<String>,
}

impl Facts {
    pub fn wants(&self, saved: &Saved, use_: Use) -> bool {
        let found = self.uses.get(&use_).copied().unwrap_or(true);
        saved.uses.get(&use_).copied().unwrap_or(found)
    }

    /// Whether this app's service keeps starting with the PC: as the user
    /// said, else when its app starts too.
    pub fn starts(&self, saved: &Saved, service: &Service) -> bool {
        let said = saved.apps.get(&service.name.to_lowercase()).copied();
        said.unwrap_or_else(|| {
            app_folder(&service.command).is_some_and(|app| self.starting.contains(&app))
        })
    }

    /// Without it the PC would lose the Internet, or the company's sign-in.
    fn in_use(&self, name: &str) -> bool {
        match name {
            "wlansvc" => self.online_by_wifi,
            "netlogon" => self.uses.get(&Use::Work) == Some(&true),
            _ => false,
        }
    }
}

/// Why one is left as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Left {
    /// Windows refuses to change it.
    Protected,
    /// The user chose its start on the Services page.
    Chosen,
    /// The Internet or the company's sign-in goes through it.
    InUse,
    /// This other service, which stays, needs it.
    Needed(String),
    /// NVIDIA, AMD or Realtek.
    Driver,
    /// Its app starts with the PC.
    Starting,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Change(StartKind),
    /// Set from here: it can go back.
    Done,
    Left(Left),
}

#[derive(Clone, Debug)]
pub struct Row<'a> {
    pub service: &'a Service,
    pub state: State,
    /// Ticked, with the user's changes.
    pub picked: bool,
}

fn automatic(kind: StartKind) -> bool {
    matches!(kind, Automatic | Delayed)
}

fn same(a: StartKind, b: StartKind) -> bool {
    a == b || automatic(a) && automatic(b)
}

/// The services with something to do or to say, in the list's order.
/// `originals`: how they started before the app changed them.
pub fn plan<'a>(
    list: &'a [Service],
    originals: &HashMap<String, StartKind>,
    facts: &Facts,
    saved: &Saved,
) -> Vec<Row<'a>> {
    let rules: HashMap<String, &Rule> = RULES
        .iter()
        .flat_map(|rule| {
            rule.names
                .iter()
                .map(move |name| (name.to_lowercase(), rule))
        })
        .collect();
    let mut rows: Vec<Row> = list
        .iter()
        .filter_map(|service| {
            let name = service.name.to_lowercase();
            let original = originals.get(&service.name).copied();
            let mine = original.is_some() && saved.set.get(&name) == Some(&service.start);
            let state = match rules.get(&name) {
                Some(rule) => {
                    let wanted =
                        rule.uses.is_empty() || rule.uses.iter().any(|u| facts.wants(saved, *u));
                    of_windows(service, rule, wanted, original, mine)
                }
                None if service.windows => None,
                None => of_others(service, facts, saved, original, mine),
            }?;
            let state = match state {
                State::Change(_) if facts.protected.contains(&name) => State::Left(Left::Protected),
                State::Change(_) if original.is_some() && !mine => State::Left(Left::Chosen),
                State::Change(Disabled) if facts.in_use(&name) => State::Left(Left::InUse),
                state => state,
            };
            // Other parts of the hardware: only if the user says so.
            Some(Row {
                service,
                state,
                picked: of_a_driver(service) == saved.flipped.contains(&name),
            })
        })
        .collect();
    keep_what_is_needed(list, &mut rows);
    rows
}

/// None: it is already as it should be.
fn of_windows(
    service: &Service,
    rule: &Rule,
    wanted: bool,
    original: Option<StartKind>,
    mine: bool,
) -> Option<State> {
    let asked = !rule.uses.is_empty();
    let target = match rule.goal {
        _ if !wanted => Disabled,
        Put(kind) => kind,
        // Disabled from here before the user changed their answer.
        Keep(kind) if service.start == Disabled => original.unwrap_or(kind),
        Keep(_) => service.start,
    };
    if same(service.start, target) {
        return mine.then_some(State::Done);
    }
    // One the user or Windows turned off stays off, unless they use it.
    let raises = service.start != Disabled || asked || mine || target == Automatic;
    raises.then_some(State::Change(target))
}

/// Another program's service: automatic only for the drivers' makers and for
/// the apps the user lets start with the PC.
fn of_others(
    service: &Service,
    facts: &Facts,
    saved: &Saved,
    original: Option<StartKind>,
    mine: bool,
) -> Option<State> {
    let starts = facts.starts(saved, service);
    if mine {
        // On manual from here before the user changed their answer.
        let back =
            original.filter(|kind| starts && automatic(*kind) && !same(*kind, service.start));
        return Some(back.map_or(State::Done, State::Change));
    }
    if !automatic(service.start) {
        return None;
    }
    Some(if is_driver_maker(service) {
        State::Left(Left::Driver)
    } else if starts {
        State::Left(Left::Starting)
    } else {
        State::Change(Manual)
    })
}

/// The apps' services that start with the PC, or did until they were changed
/// from here, in the list's order: the user says which ones keep doing it.
pub fn of_apps<'a>(
    list: &'a [Service],
    originals: &HashMap<String, StartKind>,
    facts: &Facts,
    saved: &Saved,
) -> Vec<&'a Service> {
    let ruled = |name: &str| {
        let mut names = RULES.iter().flat_map(|rule| rule.names);
        names.any(|one| one.eq_ignore_ascii_case(name))
    };
    list.iter()
        .filter(|service| {
            let name = service.name.to_lowercase();
            let original = originals.get(&service.name).copied();
            let mine = original.is_some() && saved.set.get(&name) == Some(&service.start);
            let started = match original {
                Some(original) => mine && automatic(original),
                None => automatic(service.start),
            };
            let of_app = !service.windows && !is_driver_maker(service) && !of_a_driver(service);
            started && of_app && !facts.protected.contains(&name) && !ruled(&service.name)
        })
        .collect()
}

/// A part of the hardware, whoever made it.
fn of_a_driver(service: &Service) -> bool {
    !service.windows && service.command.to_lowercase().contains(r"\driverstore\")
}

/// A service is not disabled while one that stays on needs it.
fn keep_what_is_needed(list: &[Service], rows: &mut [Row]) {
    loop {
        // How each will start: as the plan says when it is ticked.
        let mut starts: HashMap<&str, StartKind> = list
            .iter()
            .map(|service| (service.name.as_str(), service.start))
            .collect();
        for row in rows.iter().filter(|row| row.picked) {
            if let State::Change(kind) = row.state {
                starts.insert(&row.service.name, kind);
            }
        }
        let needed = rows.iter().enumerate().find_map(|(at, row)| {
            if row.state != State::Change(Disabled) {
                return None;
            }
            let by = list.iter().find(|other| {
                starts[other.name.as_str()] != Disabled
                    && other
                        .needs
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&row.service.name))
            })?;
            Some((at, by.title.clone()))
        });
        let Some((at, by)) = needed else { return };
        rows[at].state = State::Left(Left::Needed(by));
    }
}

/// NVIDIA, AMD and Realtek (the author's exceptions). Not every file says who
/// made it: then the name or the folder does.
fn is_driver_maker(service: &Service) -> bool {
    let company = service.company.to_lowercase();
    let name = service.name.to_lowercase();
    let title = service.title.to_lowercase();
    let command = service.command.to_lowercase();
    let any = |word: &str| {
        [&company, &title, &command]
            .iter()
            .any(|text| text.contains(word))
    };
    any("nvidia")
        || name.starts_with("nvdisplay")
        || any("realtek")
        || name.starts_with("rtk")
        || any("advanced micro devices")
        // Never "amd" alone in a path: "amd64" is in most of them.
        || company == "amd"
        || title.starts_with("amd ")
        || command.contains(r"\amd\")
}

/// The app a program belongs to: the first folder with a name of its own,
/// in lower case ("steam" for both of Steam's, but not for what it installed).
pub fn app_folder(command: &str) -> Option<String> {
    const SHARED: [&str; 10] = [
        "program files",
        "program files (x86)",
        "common files",
        "programdata",
        "users",
        "appdata",
        "local",
        "roaming",
        "programs",
        "windowsapps",
    ];
    let path = crate::startup::program_path(command).to_lowercase();
    let mut folders: Vec<&str> = path.split('\\').skip(1).collect();
    folders.pop();
    if folders.first() == Some(&"windows") {
        return None;
    }
    // The account's name comes after "Users".
    if folders.first() == Some(&"users") && folders.len() > 1 {
        folders.remove(1);
    }
    // A game or a program of Steam has its folder in Steam's.
    if let Some(at) = folders.iter().position(|folder| *folder == "steamapps") {
        folders.drain(..=at);
        folders.retain(|folder| *folder != "common");
    }
    let own = folders
        .into_iter()
        .find(|folder| !SHARED.contains(folder))?;
    // A Store app's folder has its version after the name.
    Some(match path.contains(r"\windowsapps\") {
        true => own.split('_').next().unwrap_or(own).to_string(),
        false => own.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::is_essential;

    fn service(name: &str, start: StartKind) -> Service {
        Service {
            name: name.into(),
            title: name.into(),
            description: String::new(),
            start,
            running: true,
            windows: true,
            company: String::new(),
            command: String::new(),
            account: String::new(),
            needs: Vec::new(),
        }
    }

    fn other(name: &str, company: &str, command: &str) -> Service {
        Service {
            windows: false,
            company: company.into(),
            command: command.into(),
            ..service(name, Automatic)
        }
    }

    fn answers(all: &[(Use, bool)]) -> Saved {
        Saved {
            uses: all.iter().copied().collect(),
            ..Default::default()
        }
    }

    /// The state of the first one of the list; None when nothing is said.
    fn first(list: &[Service], facts: &Facts, saved: &Saved) -> Option<State> {
        let rows = plan(list, &HashMap::new(), facts, saved);
        rows.iter()
            .find(|row| row.service.name == list[0].name)
            .map(|row| row.state.clone())
    }

    #[test]
    fn no_essential_service_and_no_doubles() {
        let mut seen = HashSet::new();
        for name in RULES.iter().flat_map(|rule| rule.names) {
            assert!(!is_essential(name), "{name}");
            assert!(seen.insert(name.to_lowercase()), "{name} twice");
        }
        for kept in [
            "WinDefend",
            "WdNisSvc",
            "mpssvc",
            "BFE",
            "wscsvc",
            "wuauserv",
            "UsoSvc",
            "Audiosrv",
            "Dhcp",
            "Dnscache",
            "NlaSvc",
            "NgcSvc",
            "BDESVC",
        ] {
            assert!(!seen.contains(&kept.to_lowercase()), "{kept}");
        }
    }

    #[test]
    fn every_question_decides_something() {
        for use_ in Use::ALL {
            assert!(
                RULES.iter().any(|rule| rule.uses.contains(&use_)),
                "{use_:?}"
            );
            assert!(!use_.main().is_empty(), "{use_:?}");
        }
    }

    #[test]
    fn what_is_not_used_is_disabled_and_the_rest_waits() {
        let list = [service("PhoneSvc", Automatic)];
        let facts = Facts::default();
        let ask = |yes| first(&list, &facts, &answers(&[(Use::Phone, yes)]));
        assert_eq!(ask(true), Some(State::Change(Manual)));
        assert_eq!(ask(false), Some(State::Change(Disabled)));
        // Nothing known, nothing answered: it counts as used.
        assert_eq!(
            first(&list, &facts, &Saved::default()),
            Some(State::Change(Manual))
        );
    }

    #[test]
    fn a_shared_service_goes_only_when_nobody_uses_it() {
        let list = [service("SharedAccess", Manual)];
        let facts = Facts::default();
        let ask = |hotspot, machines| {
            let saved = answers(&[(Use::Hotspot, hotspot), (Use::Virtual, machines)]);
            first(&list, &facts, &saved)
        };
        assert_eq!(ask(false, true), None);
        assert_eq!(ask(true, false), None);
        assert_eq!(ask(false, false), Some(State::Change(Disabled)));
    }

    #[test]
    fn a_disabled_one_comes_back_only_for_who_uses_it() {
        let facts = Facts::default();
        let ask = |name| first(&[service(name, Disabled)], &facts, &Saved::default());
        assert_eq!(ask("bthserv"), Some(State::Change(Manual)));
        assert_eq!(ask("Spooler"), Some(State::Change(Automatic)));
        assert_eq!(ask("TrkWks"), Some(State::Change(Automatic)));
        // No question about it: whoever turned it off had a reason.
        assert_eq!(ask("PcaSvc"), None);
    }

    #[test]
    fn who_prints_keeps_the_spooler() {
        let facts = Facts::default();
        let list = [service("Spooler", Automatic)];
        assert_eq!(first(&list, &facts, &Saved::default()), None);
        assert_eq!(
            first(&list, &facts, &answers(&[(Use::Printing, false)])),
            Some(State::Change(Disabled))
        );
    }

    #[test]
    fn protected_and_in_use_are_left() {
        let facts = Facts {
            online_by_wifi: true,
            uses: BTreeMap::from([(Use::Work, true)]),
            protected: HashSet::from(["dosvc".to_string()]),
            ..Default::default()
        };
        let no_wifi = answers(&[(Use::Wifi, false)]);
        assert_eq!(
            first(&[service("DoSvc", Delayed)], &facts, &no_wifi),
            Some(State::Left(Left::Protected))
        );
        assert_eq!(
            first(&[service("WlanSvc", Automatic)], &facts, &no_wifi),
            Some(State::Left(Left::InUse))
        );
        // The PC of a company, whatever the answer.
        assert_eq!(
            first(
                &[service("Netlogon", Automatic)],
                &facts,
                &answers(&[(Use::Work, false)])
            ),
            Some(State::Left(Left::InUse))
        );
    }

    #[test]
    fn one_that_another_needs_is_not_disabled() {
        let mut needy = service("SomeVpn", Manual);
        needy.needs = vec!["rasman".into()];
        let list = [service("RasMan", Manual), needy];
        let saved = answers(&[(Use::Vpn, false)]);
        assert_eq!(
            first(&list, &Facts::default(), &saved),
            Some(State::Left(Left::Needed("SomeVpn".into())))
        );
        // Disabled now, but this same plan turns it on again.
        let mut raised = service("NcaSvc", Disabled);
        raised.needs = vec!["iphlpsvc".into()];
        let list = [service("iphlpsvc", Automatic), raised];
        let saved = answers(&[(Use::Xbox, false), (Use::Virtual, false), (Use::Work, true)]);
        assert_eq!(
            first(&list, &Facts::default(), &saved),
            Some(State::Left(Left::Needed("NcaSvc".into())))
        );
        // Both go: nobody is left without.
        let mut second = service("upnphost", Manual);
        second.needs = vec!["SSDPSRV".into()];
        let list = [service("SSDPSRV", Manual), second];
        let saved = answers(&[(Use::Casting, false)]);
        assert_eq!(
            first(&list, &Facts::default(), &saved),
            Some(State::Change(Disabled))
        );
    }

    #[test]
    fn what_was_set_from_here_goes_back_and_the_users_own_choice_stays() {
        let list = [service("MapsBroker", Disabled)];
        let originals = HashMap::from([("MapsBroker".to_string(), Delayed)]);
        let facts = Facts::default();
        let mut saved = answers(&[(Use::Maps, false)]);
        saved.set.insert("mapsbroker".into(), Disabled);
        let state = |saved: &Saved| plan(&list, &originals, &facts, saved)[0].state.clone();
        assert_eq!(state(&saved), State::Done);
        // A new answer changes it again.
        saved.uses.insert(Use::Maps, true);
        assert_eq!(state(&saved), State::Change(Manual));
        // Changed on the Services page: not from here.
        saved.set.clear();
        assert_eq!(state(&saved), State::Left(Left::Chosen));
    }

    #[test]
    fn other_programs_go_on_manual_but_for_drivers_and_starting_apps() {
        let facts = Facts {
            starting: HashSet::from(["wallpaper_engine".to_string()]),
            ..Default::default()
        };
        let state = |one: Service| first(&[one], &facts, &Saved::default());
        let driver = Some(State::Left(Left::Driver));
        assert_eq!(
            state(other(
                "AppUpdater",
                "Some Maker",
                r"C:\Program Files\App\up.exe"
            )),
            Some(State::Change(Manual))
        );
        // Its file doesn't say who made it.
        let nvidia = r"C:\Windows\System32\DriverStore\FileRepository\nv.inf_amd64_1\NVDisplay.Container.exe";
        assert_eq!(
            state(other("NVDisplay.ContainerLocalSystem", "", nvidia)),
            driver
        );
        assert_eq!(
            state(other(
                "RtkAudioUniversalService",
                "Realtek Semiconductor",
                ""
            )),
            driver
        );
        assert_eq!(
            state(other("amdfendrsr", "Advanced Micro Devices, Inc.", "")),
            driver
        );
        assert_eq!(
            state(other(
                "wpe",
                "",
                r#""C:\Program Files (x86)\Wallpaper_Engine\bin\s.exe" -k"#
            )),
            Some(State::Left(Left::Starting))
        );
        // "amd64" doesn't make it AMD's; a driver's part starts without a tick.
        let intel = r"C:\Windows\System32\DriverStore\FileRepository\i.inf_amd64_2\esrv.exe";
        let list = [other("esrv", "Intel", intel)];
        let rows = plan(&list, &HashMap::new(), &facts, &Saved::default());
        assert_eq!(rows[0].state, State::Change(Manual));
        assert!(!rows[0].picked);
        let mut stopped = other("x", "", "");
        stopped.start = Disabled;
        assert_eq!(state(stopped), None);
    }

    #[test]
    fn the_user_says_which_apps_keep_starting() {
        let engine = r"C:\Steam\steamapps\common\wallpaper_engine\service.exe";
        let mut list = [other("Wallpaper", "", engine), service("Themes", Automatic)];
        let facts = Facts::default();
        let mut originals = HashMap::new();
        let mut saved = Saved::default();
        let asked = |list: &[Service], originals: &HashMap<String, StartKind>, saved: &Saved| {
            let of_apps = of_apps(list, originals, &facts, saved);
            of_apps
                .iter()
                .map(|one| one.name.clone())
                .collect::<Vec<_>>()
        };
        let state = |list: &[Service], originals: &HashMap<String, StartKind>, saved: &Saved| {
            plan(list, originals, &facts, saved)[0].state.clone()
        };
        assert_eq!(asked(&list, &originals, &saved), ["Wallpaper"]);
        assert_eq!(state(&list, &originals, &saved), State::Change(Manual));
        saved.apps.insert("wallpaper".into(), true);
        assert_eq!(
            state(&list, &originals, &saved),
            State::Left(Left::Starting)
        );

        // Put on manual from here, then the user wants it back.
        saved.apps.clear();
        saved.set.insert("wallpaper".into(), Manual);
        originals.insert("Wallpaper".to_string(), Automatic);
        list[0].start = Manual;
        assert_eq!(asked(&list, &originals, &saved), ["Wallpaper"]);
        assert_eq!(state(&list, &originals, &saved), State::Done);
        saved.apps.insert("wallpaper".into(), true);
        assert_eq!(state(&list, &originals, &saved), State::Change(Automatic));
        // Changed on the Services page: their own choice, nothing to ask.
        saved.set.clear();
        assert!(asked(&list, &originals, &saved).is_empty());
    }

    #[test]
    fn an_unknown_service_of_windows_is_never_touched() {
        let list = [service("SomethingNew", Automatic)];
        assert_eq!(first(&list, &Facts::default(), &Saved::default()), None);
    }

    #[test]
    fn the_app_of_a_program() {
        let app = |path: &str| app_folder(path);
        let steam = Some("steam".to_string());
        assert_eq!(
            app(r"C:\Program Files (x86)\Steam\steam.exe -silent"),
            steam
        );
        assert_eq!(
            app(r"C:\Program Files (x86)\Common Files\Steam\steamservice.exe"),
            steam
        );
        assert_eq!(
            app(r"C:\Users\Someone\AppData\Local\Discord\Update.exe"),
            Some("discord".into())
        );
        assert_eq!(
            app(r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe"),
            Some("wallpaper_engine".into())
        );
        assert_eq!(
            app(r"C:\Program Files\WindowsApps\Claude_1.2_x64__abc\app\c.exe"),
            Some("claude".into())
        );
        assert_eq!(app(r"C:\Windows\System32\x.exe"), None);
    }

    #[test]
    fn the_answers_survive_a_restart() {
        let mut saved = answers(&[(Use::RemoteControl, false)]);
        saved.flipped.insert("themes".into());
        saved.set.insert("fax".into(), Disabled);
        let text = serde_json::to_string(&saved).unwrap();
        assert_eq!(serde_json::from_str::<Saved>(&text).unwrap(), saved);
        assert_eq!(
            serde_json::from_str::<Saved>("{}").unwrap(),
            Saved::default()
        );
    }
}
