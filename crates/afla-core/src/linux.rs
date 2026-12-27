//! Windows Subsystem for Linux: what is missing to use it, Microsoft's list
//! of distributions and the rules on their names.

use serde::{Deserialize, Serialize};

/// A Linux on this PC.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Distribution {
    pub name: String,
    /// 1 or 2.
    pub version: u32,
    /// The one `wsl` opens when none is named.
    pub default: bool,
    /// Its disk's file, when it has one.
    pub bytes: Option<u64>,
}

/// Those that belong to another program, which makes and removes them.
const OWNED: [&str; 3] = ["docker-desktop", "rancher-desktop", "podman-"];

impl Distribution {
    pub fn owned(&self) -> bool {
        let name = self.name.to_lowercase();
        OWNED.iter().any(|start| name.starts_with(start))
    }
}

/// What this PC says of the subsystem.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The version of Microsoft's package.
    pub package: Option<String>,
    /// Windows' "Virtual Machine Platform" is on.
    pub platform: bool,
    /// It was turned on and Windows did not restart since.
    pub restart: bool,
    /// The processor's virtualization is on in the BIOS.
    pub virtualization: bool,
    /// Windows' hypervisor runs.
    pub hypervisor: bool,
    /// Services it needs that are disabled.
    pub disabled: Vec<String>,
    pub distributions: Vec<Distribution>,
    /// The PC's memory, in bytes: Linux takes up to half of it.
    pub memory: u64,
}

/// The one thing to do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The virtualization is off in the BIOS: nothing else would work.
    Firmware,
    /// The package or Windows' component is missing.
    Install,
    Restart,
    /// Its services were disabled.
    Services,
    /// All is there, but Windows does not start its hypervisor.
    Hypervisor,
    Ready,
}

impl Facts {
    pub fn stage(&self) -> Stage {
        if !self.virtualization {
            Stage::Firmware
        } else if self.restart {
            Stage::Restart
        } else if self.package.is_none() || !self.platform {
            Stage::Install
        } else if !self.disabled.is_empty() {
            Stage::Services
        } else if !self.hypervisor {
            Stage::Hypervisor
        } else {
            Stage::Ready
        }
    }
}

/// One of Microsoft's list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Online {
    /// For `wsl --install`.
    pub name: String,
    pub title: String,
    /// Its package, and the SHA-256 that tells it from the next one.
    pub url: String,
    pub sha: String,
    /// What there is to download.
    pub bytes: Option<u64>,
}

/// The names `wsl` accepts; anything else never reaches its command line.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// How curl writes the weight of each address it asked: see `weights`.
pub const WEIGHT_LINE: &str = r"\nafla-size %{urlnum} %{http_code} %header{content-length}\n";

/// Reads those lines among curl's: the place of the address and its bytes.
pub fn weights(said: &str) -> Vec<(usize, u64)> {
    said.lines()
        .filter_map(|line| {
            let mut words = line.trim().strip_prefix("afla-size ")?.split(' ');
            let (at, code) = (words.next()?.parse().ok()?, words.next()?);
            let bytes = words.next()?.parse().ok().filter(|bytes| *bytes > 0)?;
            (code == "200").then_some((at, bytes))
        })
        .collect()
}

/// Microsoft's list, the one `wsl --list --online` reads. Only those WSL
/// installs by itself: the older ones are Store apps, and are there only
/// after their first start.
pub fn online(json: &str) -> Option<Vec<Online>> {
    #[derive(Default, Deserialize)]
    #[serde(rename_all = "PascalCase", default)]
    struct Package {
        url: String,
        sha256: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Version {
        name: String,
        friendly_name: String,
        /// Those without it are for ARM only.
        amd64_url: Option<Package>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct List {
        modern_distributions: std::collections::BTreeMap<String, Vec<Version>>,
        #[serde(default)]
        default: String,
    }
    let list: List = serde_json::from_str(json).ok()?;
    let mut all: Vec<Online> = list
        .modern_distributions
        .into_values()
        .flatten()
        .filter(|one| valid_name(&one.name))
        .filter_map(|one| {
            let package = one.amd64_url?;
            Some(Online {
                name: one.name,
                title: one.friendly_name,
                bytes: crate::distributions::weight(&package.sha256),
                url: package.url,
                sha: package.sha256,
            })
        })
        .collect();
    // Microsoft's own choice first.
    all.sort_by_key(|one| (one.name != list.default, one.title.to_lowercase()));
    (!all.is_empty()).then_some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> Facts {
        Facts {
            package: Some("2.7.14.0".into()),
            platform: true,
            virtualization: true,
            hypervisor: true,
            ..Default::default()
        }
    }

    #[test]
    fn one_thing_at_a_time_is_missing() {
        assert_eq!(ready().stage(), Stage::Ready);
        let with = |change: fn(&mut Facts)| {
            let mut facts = ready();
            change(&mut facts);
            facts.stage()
        };
        assert_eq!(with(|f| f.package = None), Stage::Install);
        assert_eq!(with(|f| f.platform = false), Stage::Install);
        assert_eq!(with(|f| f.disabled.push("hns".into())), Stage::Services);
        assert_eq!(with(|f| f.hypervisor = false), Stage::Hypervisor);
        // The component shows only after the restart.
        assert_eq!(
            with(|f| (f.platform, f.restart) = (false, true)),
            Stage::Restart
        );
        assert_eq!(
            with(|f| (f.package, f.virtualization) = (None, false)),
            Stage::Firmware
        );
    }

    #[test]
    fn only_plain_names_reach_the_command_line() {
        for name in ["Ubuntu", "Ubuntu-24.04", "openSUSE-Leap-16.1", "my_linux"] {
            assert!(valid_name(name), "{name}");
        }
        for name in ["", "--shutdown", "a b", "a\"b", "a&b", "è"] {
            assert!(!valid_name(name), "{name}");
        }
    }

    #[test]
    fn a_weight_is_read_only_from_a_good_answer() {
        let said = "HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nafla-size 1 200 89228801\r\n\
            \nafla-size 0 404 162\n\nafla-size 2 200 \n\nafla-size 3 200 0\n";
        assert_eq!(weights(said), [(1, 89_228_801)]);
    }

    #[test]
    fn docker_keeps_its_own() {
        let named = |name: &str| Distribution {
            name: name.into(),
            ..Default::default()
        };
        assert!(named("docker-desktop-data").owned());
        assert!(named("podman-machine-default").owned());
        assert!(!named("Debian").owned());
    }

    #[test]
    fn microsoft_s_list_is_read() {
        let json = r#"{
            "ModernDistributions": {
                "Debian": [{"Name": "Debian", "FriendlyName": "Debian GNU/Linux", "Default": true,
                    "Amd64Url": {"Url": "https://a", "Sha256": "0x5EC7DC68216E75D1D4"}}],
                "Only arm": [{"Name": "Arm", "FriendlyName": "Arm", "Default": true,
                    "Arm64Url": {"Url": "https://a", "Sha256": "00"}}],
                "Ubuntu": [
                    {"Name": "Ubuntu", "FriendlyName": "Ubuntu", "Default": true, "Amd64Url": {}},
                    {"Name": "bad name", "FriendlyName": "Bad", "Default": false, "Amd64Url": {}}]
            },
            "Default": "Ubuntu",
            "Distributions": [{"Name": "OracleLinux_9_5", "FriendlyName": "Oracle Linux 9.5"}]
        }"#;
        let list = online(json).unwrap();
        // The app knows what this very package weighs, and not the other.
        assert_eq!((list[1].bytes, list[0].bytes), (Some(89_228_801), None));
        assert_eq!(list[1].url, "https://a");
        let names: Vec<String> = list.into_iter().map(|one| one.name).collect();
        assert_eq!(names, ["Ubuntu", "Debian"]);
        assert_eq!(online("<html>"), None);
        assert_eq!(online(r#"{"ModernDistributions": {}}"#), None);
    }
}
