//! The repairs of the Repairs page (PRD §6.10): which ones there are and what
//! each one leaves behind. What they do is in `afla_system::repairs`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Repair {
    /// System File Checker.
    Sfc,
    /// The component store SFC takes its good copies from.
    Dism,
    Wmi,
    Defender,
    Search,
    IconCache,
    Store,
    Dns,
    Hosts,
    TcpIp,
    /// Removes every network card, found again at the next start.
    NetworkCards,
    Spooler,
    Bluetooth,
    Audio,
}

/// The groups of the page, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairGroup {
    Windows,
    Network,
    Devices,
}

impl RepairGroup {
    pub const ALL: [Self; 3] = [Self::Windows, Self::Network, Self::Devices];
}

impl Repair {
    pub const ALL: [Self; 14] = [
        Self::Sfc,
        Self::Dism,
        Self::Wmi,
        Self::Defender,
        Self::Search,
        Self::IconCache,
        Self::Store,
        Self::Dns,
        Self::Hosts,
        Self::TcpIp,
        Self::NetworkCards,
        Self::Spooler,
        Self::Bluetooth,
        Self::Audio,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Sfc => "sfc",
            Self::Dism => "dism",
            Self::Wmi => "wmi",
            Self::Defender => "defender",
            Self::Search => "search",
            Self::IconCache => "icon_cache",
            Self::Store => "store",
            Self::Dns => "dns",
            Self::Hosts => "hosts",
            Self::TcpIp => "tcp_ip",
            Self::NetworkCards => "network_cards",
            Self::Spooler => "spooler",
            Self::Bluetooth => "bluetooth",
            Self::Audio => "audio",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|repair| repair.key() == key)
    }

    pub fn group(self) -> RepairGroup {
        match self {
            Self::Sfc
            | Self::Dism
            | Self::Wmi
            | Self::Defender
            | Self::Search
            | Self::IconCache
            | Self::Store => RepairGroup::Windows,
            Self::Dns | Self::Hosts | Self::TcpIp | Self::NetworkCards => RepairGroup::Network,
            Self::Spooler | Self::Bluetooth | Self::Audio => RepairGroup::Devices,
        }
    }

    /// The others act on the user's own account.
    pub fn needs_admin(self) -> bool {
        !matches!(self, Self::IconCache | Self::Store)
    }

    /// Changes Windows itself: the day's restore point first.
    pub fn wants_restore_point(self) -> bool {
        matches!(
            self,
            Self::Sfc | Self::Dism | Self::Wmi | Self::Hosts | Self::TcpIp | Self::NetworkCards
        )
    }
}

/// How a repair ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepairOutcome {
    /// It did its work; it can't tell whether something was broken.
    #[default]
    Done,
    /// Checked: nothing was broken.
    Healthy,
    /// Something was broken and now is not.
    Repaired,
    /// Something is still broken.
    NotRepaired,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepairReport {
    pub outcome: RepairOutcome,
    /// Complete only after Windows starts again.
    pub restart: bool,
    /// Whether there is a restore point; none when it needs none.
    pub restore_point: Option<bool>,
}

/// What System File Checker found, from the lines of its own log (CBS.log)
/// written during the scan. Its messages are in Windows' language; these
/// "[SR]" lines are always in English and are the ones Microsoft tells to
/// read. `None`: the log says nothing of a finished scan.
pub fn sfc_outcome(log: &str) -> Option<RepairOutcome> {
    let mut done = false;
    let mut repaired = false;
    let mut left = false;
    for line in log.lines() {
        let Some((_, text)) = line.split_once("[SR] ") else {
            continue;
        };
        done |= text.starts_with("Verify complete");
        left |= text.starts_with("Cannot repair member file");
        // "Beginning Verify and Repair transaction" is in every scan.
        repaired |= text.starts_with("Repairing corrupted file")
            || text.starts_with("Repaired file")
            || text.starts_with("Repairing file");
    }
    match (done, left, repaired) {
        (false, ..) => None,
        (_, true, _) => Some(RepairOutcome::NotRepaired),
        (_, _, true) => Some(RepairOutcome::Repaired),
        _ => Some(RepairOutcome::Healthy),
    }
}

/// What DISM found, from its output asked for in English (`/English`).
pub fn dism_outcome(output: &str) -> RepairOutcome {
    if output.contains("No component store corruption detected") {
        RepairOutcome::Healthy
    } else if output.contains("The component store corruption was repaired") {
        RepairOutcome::Repaired
    } else {
        RepairOutcome::Done
    }
}

/// The hosts file as Windows installs it: comments only.
pub const DEFAULT_HOSTS: &str = "\
# Copyright (c) 1993-2009 Microsoft Corp.\r\n\
#\r\n\
# This is a sample HOSTS file used by Microsoft TCP/IP for Windows.\r\n\
#\r\n\
# This file contains the mappings of IP addresses to host names. Each\r\n\
# entry should be kept on an individual line. The IP address should\r\n\
# be placed in the first column followed by the corresponding host name.\r\n\
# The IP address and the host name should be separated by at least one\r\n\
# space.\r\n\
#\r\n\
# Additionally, comments (such as these) may be inserted on individual\r\n\
# lines or following the machine name denoted by a '#' symbol.\r\n\
#\r\n\
# For example:\r\n\
#\r\n\
#      102.54.94.97     rhino.acme.com          # source server\r\n\
#       38.25.63.10     x.acme.com              # x client host\r\n\
\r\n\
# localhost name resolution is handled within DNS itself.\r\n\
#\t127.0.0.1       localhost\r\n\
#\t::1             localhost\r\n";

/// Whether a hosts file redirects no name: only comments and empty lines.
pub fn hosts_is_plain(text: &str) -> bool {
    text.lines().all(|line| {
        let line = line.trim_start_matches('\u{feff}').trim();
        line.is_empty() || line.starts_with('#')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_repair_comes_back_from_its_key() {
        for repair in Repair::ALL {
            assert_eq!(Repair::from_key(repair.key()), Some(repair));
        }
        assert_eq!(Repair::from_key("format"), None);
    }

    #[test]
    fn the_scan_is_read_from_its_own_lines() {
        let line = |text: &str| format!("2026-12-22 10:00:00, Info   CSI 0000 [SR] {text}\r\n");
        let clean = line("Verifying 100 components")
            + &line("Beginning Verify and Repair transaction")
            + &line("Verify complete");
        assert_eq!(sfc_outcome(&clean), Some(RepairOutcome::Healthy));
        let fixed = clean.clone() + &line(r"Repairing corrupted file \??\C:\Windows\a.dll");
        assert_eq!(sfc_outcome(&fixed), Some(RepairOutcome::Repaired));
        let broken = fixed + &line("Cannot repair member file [l:9]'a.dll' of X");
        assert_eq!(sfc_outcome(&broken), Some(RepairOutcome::NotRepaired));
        // Other lines of the log, or a scan that never ended.
        assert_eq!(sfc_outcome("Info CBS Verify complete"), None);
        assert_eq!(sfc_outcome(&line("Verifying 100 components")), None);
    }

    #[test]
    fn dism_says_what_it_found() {
        assert_eq!(
            dism_outcome("No component store corruption detected.\r\nThe operation completed"),
            RepairOutcome::Healthy
        );
        assert_eq!(
            dism_outcome("The restore operation completed successfully."),
            RepairOutcome::Done
        );
    }

    #[test]
    fn only_a_hosts_file_with_names_is_worth_keeping() {
        assert!(hosts_is_plain(DEFAULT_HOSTS));
        assert!(!hosts_is_plain("# mine\n127.0.0.1 example.com"));
    }
}
