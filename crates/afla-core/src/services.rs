//! The Services page (PRD §6.9): what Windows says of each service, and how
//! the page filters and sorts them. No OS calls here (they live in
//! `afla_system::services`).

use serde::{Deserialize, Serialize};

/// When a service starts. The numbers are Windows' own (`Start` in the
/// registry); a delayed start is an automatic one with `DelayedAutostart`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartKind {
    Automatic,
    Delayed,
    Manual,
    Disabled,
}

impl StartKind {
    pub const ALL: [Self; 4] = [Self::Automatic, Self::Delayed, Self::Manual, Self::Disabled];

    pub fn key(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::Delayed => "delayed",
            Self::Manual => "manual",
            Self::Disabled => "disabled",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    /// From `Start` and `DelayedAutostart`; `None` for a driver's boot and
    /// system starts.
    pub fn from_registry(start: u32, delayed: bool) -> Option<Self> {
        match start {
            2 if delayed => Some(Self::Delayed),
            2 => Some(Self::Automatic),
            3 => Some(Self::Manual),
            4 => Some(Self::Disabled),
            _ => None,
        }
    }

    /// `Start` in the registry.
    pub fn number(self) -> u32 {
        match self {
            Self::Automatic | Self::Delayed => 2,
            Self::Manual => 3,
            Self::Disabled => 4,
        }
    }
}

/// A service as Windows describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    /// The key name ("Spooler"): what the resident is told.
    pub name: String,
    /// The name Windows shows ("Print Spooler").
    pub title: String,
    /// The description registered in Windows, in its language.
    pub description: String,
    pub start: StartKind,
    pub running: bool,
    /// Part of Windows; the others come from programs and drivers.
    pub windows: bool,
    /// Who made its program, when the file says.
    pub company: String,
    /// The command line that runs it.
    pub command: String,
    /// The account it runs as.
    pub account: String,
    /// The services it needs.
    pub needs: Vec<String>,
}

/// Services Windows can't do without: changing them can stop it from starting,
/// signing in, connecting or protecting itself. They can be changed all the
/// same (the author's choice of 22/12/2026), after a warning of their own.
const ESSENTIAL: &[&str] = &[
    "appidsvc",
    "appinfo",
    "bfe",
    "brokerinfrastructure",
    "coremessagingregistrar",
    "cryptsvc",
    "dcomlaunch",
    "deviceinstall",
    "dhcp",
    "dnscache",
    "eventlog",
    "eventsystem",
    "gpsvc",
    "keyiso",
    "lanmanworkstation",
    "lsm",
    "mpssvc",
    "netprofm",
    "netsetupsvc",
    "nlasvc",
    "nsi",
    "plugplay",
    "power",
    "profsvc",
    "rpceptmapper",
    "rpcss",
    "samss",
    "schedule",
    "securityhealthservice",
    "sgrmbroker",
    "staterepository",
    "systemeventsbroker",
    "timebrokersvc",
    "trustedinstaller",
    "usermanager",
    "vaultsvc",
    "windefend",
    "winmgmt",
    "wscsvc",
];

pub fn is_essential(name: &str) -> bool {
    ESSENTIAL.contains(&name.to_lowercase().as_str())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerFilter {
    #[default]
    All,
    Windows,
    Others,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateFilter {
    #[default]
    All,
    Running,
    Stopped,
    /// Those whose start type AFLA TWEAKS changed.
    Changed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceSort {
    #[default]
    Name,
    State,
    Start,
    Owner,
}

/// The page's choices, kept with the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServicesView {
    pub owner: OwnerFilter,
    pub state: StateFilter,
    /// Only one start type (none: every one).
    pub start: Option<StartKind>,
    pub sort: ServiceSort,
    pub reversed: bool,
}

impl OwnerFilter {
    /// `windows`: it is a part of Windows.
    pub fn takes(self, windows: bool) -> bool {
        match self {
            Self::All => true,
            Self::Windows => windows,
            Self::Others => !windows,
        }
    }
}

impl StateFilter {
    /// `changed`: AFLA TWEAKS changed when it starts.
    pub fn takes(self, service: &Service, changed: bool) -> bool {
        match self {
            Self::All => true,
            Self::Running => service.running,
            Self::Stopped => !service.running,
            Self::Changed => changed,
        }
    }
}

/// The positions in `list` that the page shows, in order.
pub fn visible(
    list: &[Service],
    view: ServicesView,
    search: &str,
    changed: impl Fn(&str) -> bool,
) -> Vec<usize> {
    let search = search.trim().to_lowercase();
    let mut shown: Vec<usize> = (0..list.len())
        .filter(|at| {
            let service = &list[*at];
            view.owner.takes(service.windows)
                && view.state.takes(service, changed(&service.name))
                && view.start.is_none_or(|start| start == service.start)
                && (search.is_empty()
                    || [&service.title, &service.name, &service.description]
                        .iter()
                        .any(|text| text.to_lowercase().contains(&search)))
        })
        .collect();
    shown.sort_by_cached_key(|at| {
        let service = &list[*at];
        let first = match view.sort {
            ServiceSort::Name => 0,
            ServiceSort::State => u32::from(!service.running),
            ServiceSort::Start => service.start as u32,
            ServiceSort::Owner => u32::from(service.windows),
        };
        (first, service.title.to_lowercase())
    });
    if view.reversed {
        shown.reverse();
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(name: &str, start: StartKind, running: bool, windows: bool) -> Service {
        Service {
            name: name.into(),
            title: name.into(),
            description: format!("About {name}"),
            start,
            running,
            windows,
            company: String::new(),
            command: String::new(),
            account: String::new(),
            needs: Vec::new(),
        }
    }

    #[test]
    fn start_types_read_from_the_registry_and_back() {
        for kind in StartKind::ALL {
            let delayed = kind == StartKind::Delayed;
            assert_eq!(StartKind::from_registry(kind.number(), delayed), Some(kind));
            assert_eq!(StartKind::from_key(kind.key()), Some(kind));
        }
        assert_eq!(StartKind::from_registry(0, false), None, "a boot driver");
        assert_eq!(StartKind::from_key("boot"), None);
    }

    #[test]
    fn filters_search_and_order_work_together() {
        let list = [
            service("Beta", StartKind::Manual, false, true),
            service("alpha", StartKind::Automatic, true, false),
            service("Gamma", StartKind::Disabled, false, false),
        ];
        let names = |view: ServicesView, search: &str| {
            visible(&list, view, search, |name| name == "Gamma")
                .into_iter()
                .map(|at| list[at].name.as_str())
                .collect::<Vec<_>>()
        };
        let all = ServicesView::default();
        assert_eq!(names(all, ""), ["alpha", "Beta", "Gamma"]);
        assert_eq!(names(all, "about b"), ["Beta"]);
        let others = OwnerFilter::Others;
        assert_eq!(
            names(
                ServicesView {
                    owner: others,
                    ..all
                },
                ""
            ),
            ["alpha", "Gamma"]
        );
        let changed = StateFilter::Changed;
        assert_eq!(
            names(
                ServicesView {
                    state: changed,
                    ..all
                },
                ""
            ),
            ["Gamma"]
        );
        let manual = Some(StartKind::Manual);
        assert_eq!(
            names(
                ServicesView {
                    start: manual,
                    ..all
                },
                ""
            ),
            ["Beta"]
        );
        // The numbers on the filters count the rows each one leaves.
        for owner in [OwnerFilter::All, OwnerFilter::Windows, OwnerFilter::Others] {
            let count = list.iter().filter(|one| owner.takes(one.windows)).count();
            assert_eq!(names(ServicesView { owner, ..all }, "").len(), count);
        }
        for state in [StateFilter::Running, StateFilter::Stopped] {
            let count = list.iter().filter(|one| state.takes(one, false)).count();
            assert_eq!(names(ServicesView { state, ..all }, "").len(), count);
        }
        let by_start = ServicesView {
            sort: ServiceSort::Start,
            reversed: true,
            ..all
        };
        assert_eq!(names(by_start, ""), ["Gamma", "Beta", "alpha"]);
    }

    #[test]
    fn the_essential_list_is_sorted_and_lowercase() {
        assert!(ESSENTIAL.is_sorted());
        assert!(is_essential("RpcSs") && !is_essential("Spooler"));
    }
}
