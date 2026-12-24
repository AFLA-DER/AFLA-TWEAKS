//! The tweaks that need the administrator (PRD §6.2), as the resident runs
//! them: restore point first, then the originals in the emergency kit, then
//! the change (PRD §6.6, TRD §7). The window never calls this module.

use afla_core::emergency_kit::{EmergencyKit, KitAction, KitData, KitEntry, KitRoot};
use afla_core::services::StartKind;
use afla_core::tweaks::{CatalogTweak, RegOp, Root, SavedValue, TweakId};
use std::collections::HashMap;

use crate::dns::{self, Family};

/// Why an administrator tweak was not changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdminError {
    /// Not a catalog tweak that needs the administrator: the window does it.
    UnknownTweak,
    /// System Protection is off: no restore point. The user decides.
    ProtectionOff,
    Failed(String),
}

impl AdminError {
    /// Short code for the pipe's `err` field.
    pub fn code(&self) -> String {
        match self {
            AdminError::UnknownTweak => "unknown_tweak".into(),
            AdminError::ProtectionOff => "protection_off".into(),
            AdminError::Failed(text) => text.clone(),
        }
    }
}

/// Only these ids: the message names a tweak, never a key (TRD §5.2).
pub fn admin_tweak(key: &str) -> Option<&'static CatalogTweak> {
    TweakId::ALL
        .into_iter()
        .find(|id| id.key() == key)
        .and_then(crate::tweaks::here)
        .filter(|tweak| tweak.needs_admin())
}

/// Where a catalog value lives for a Windows that is not running.
fn kit_place(op: &RegOp, sid: &str) -> Option<(KitRoot, String)> {
    let strip = |prefix: &str| {
        op.path
            .get(..prefix.len())
            .filter(|head| head.eq_ignore_ascii_case(prefix))
            .map(|_| op.path[prefix.len()..].to_string())
    };
    match op.root {
        Root::User => Some((
            KitRoot::User {
                sid: sid.to_string(),
            },
            op.path.to_string(),
        )),
        Root::Machine => strip(r"SOFTWARE\")
            .map(|path| (KitRoot::Software, path))
            .or_else(|| strip(r"SYSTEM\").map(|path| (KitRoot::System, path))),
    }
}

/// The kit entries for the values saved before a change (one per value).
pub fn kit_entries(
    tweak: &CatalogTweak,
    sid: &str,
    saved: &[SavedValue],
    now_unix: u64,
) -> Result<Vec<KitEntry>, String> {
    let values = match tweak.undo_deletes_key {
        Some(_) => saved.get(1..).unwrap_or_default(),
        None => saved,
    };
    if values.len() != tweak.ops.len() {
        return Err("saved values do not match".into());
    }
    let mut entries = Vec::new();
    for (op, value) in tweak.ops.iter().zip(values) {
        let (root, path) = kit_place(op, sid).ok_or("key outside SOFTWARE and SYSTEM")?;
        let action = match value {
            SavedValue::Dword { value: Some(v) } => KitAction::Set {
                original: KitData::Dword(*v),
            },
            SavedValue::Str { value: Some(v) } => KitAction::Set {
                original: KitData::Str(v.clone()),
            },
            SavedValue::Dword { value: None } | SavedValue::Str { value: None } => {
                KitAction::DeleteValue
            }
            _ => return Err("saved values do not match".into()),
        };
        entries.push(KitEntry {
            tweak: tweak.id.key().to_string(),
            root,
            path,
            name: op.name.to_string(),
            action,
            changed_unix: now_unix,
        });
    }
    Ok(entries)
}

/// The originals of a tweak as the kit keeps them, or `None` if the kit has
/// no entry for one of its values (then undo switches the tweak off).
pub fn saved_from_kit(
    tweak: &CatalogTweak,
    sid: &str,
    kit: &EmergencyKit,
) -> Option<Vec<SavedValue>> {
    if tweak.undo_deletes_key.is_some() {
        return None;
    }
    tweak
        .ops
        .iter()
        .map(|op| {
            let (root, path) = kit_place(op, sid)?;
            let entry = kit.entries.iter().find(|entry| {
                entry.root == root
                    && entry.path.eq_ignore_ascii_case(&path)
                    && entry.name.eq_ignore_ascii_case(op.name)
                    && !matches!(entry.action, KitAction::DeleteKey)
            })?;
            Some(match (&entry.action, op.on) {
                (
                    KitAction::Set {
                        original: KitData::Dword(v),
                    },
                    _,
                ) => SavedValue::Dword { value: Some(*v) },
                (
                    KitAction::Set {
                        original: KitData::Str(v),
                    },
                    _,
                ) => SavedValue::Str {
                    value: Some(v.clone()),
                },
                (_, afla_core::tweaks::RegKind::Dword(_)) => SavedValue::Dword { value: None },
                (_, afla_core::tweaks::RegKind::Str(_)) => SavedValue::Str { value: None },
            })
        })
        .collect()
}

/// After an apply that failed, once its values were put back (`restored`):
/// the kit entries this attempt added go, since nothing changed. Entries from
/// before stay (they hold the first original), and so do this attempt's when
/// the values could not go back: they are then the only copy of the
/// originals. Returns whether the kit changed.
fn forget_failed_apply(kit: &mut EmergencyKit, key: &str, added: bool, restored: bool) -> bool {
    if !(added && restored) {
        return false;
    }
    kit.forget(key);
    true
}

/// The kit's name for a service's start type.
pub fn service_key(name: &str) -> String {
    format!("service:{name}")
}

/// The kit entries for how a service started before a change: `Start` and
/// `DelayedAutostart` as the registry held them.
fn service_entries(name: &str, start: u32, delayed: Option<u32>, now_unix: u64) -> Vec<KitEntry> {
    let entry = |value: &str, action| KitEntry {
        tweak: service_key(name),
        root: KitRoot::System,
        path: format!(r"CurrentControlSet\Services\{name}"),
        name: value.to_string(),
        action,
        changed_unix: now_unix,
    };
    let set = |number| KitAction::Set {
        original: KitData::Dword(number),
    };
    vec![
        entry("Start", set(start)),
        entry(
            "DelayedAutostart",
            delayed.map_or(KitAction::DeleteValue, set),
        ),
    ]
}

/// How the services AFLA TWEAKS changed started before, by name.
pub fn service_originals(kit: &EmergencyKit) -> HashMap<String, StartKind> {
    let number = |name: &str, value: &str| {
        kit.entries
            .iter()
            .find(|entry| entry.tweak == service_key(name) && entry.name == value)
            .and_then(|entry| match entry.action {
                KitAction::Set {
                    original: KitData::Dword(number),
                } => Some(number),
                _ => None,
            })
    };
    kit.entries
        .iter()
        .filter_map(|entry| entry.tweak.strip_prefix("service:"))
        .filter_map(|name| {
            let delayed = number(name, "DelayedAutostart") == Some(1);
            let kind = StartKind::from_registry(number(name, "Start")?, delayed)?;
            Some((name.to_string(), kind))
        })
        .collect()
}

/// The kit's name for a network card's DNS servers.
pub const DNS_KEY: &str = "dns:";

fn dns_entries(card: &str, before: &[Option<String>; 2], now_unix: u64) -> Vec<KitEntry> {
    let entry = |(family, servers): (Family, &Option<String>)| KitEntry {
        tweak: format!("{DNS_KEY}{card}"),
        root: KitRoot::System,
        path: dns::key(card, family),
        name: dns::VALUE.to_string(),
        action: servers
            .clone()
            .map_or(KitAction::DeleteValue, |servers| KitAction::Set {
                original: KitData::Str(servers),
            }),
        changed_unix: now_unix,
    };
    Family::BOTH.into_iter().zip(before).map(entry).collect()
}

/// The DNS servers set by hand before AFLA TWEAKS changed them, IPv4 then
/// IPv6, for each network card; empty: the router's.
pub fn dns_originals(kit: &EmergencyKit) -> Vec<(String, [String; 2])> {
    let mut found: Vec<(String, [String; 2])> = Vec::new();
    for entry in &kit.entries {
        let Some(card) = entry.tweak.strip_prefix(DNS_KEY) else {
            continue;
        };
        let servers = match &entry.action {
            KitAction::Set {
                original: KitData::Str(servers),
            } => servers.clone(),
            _ => String::new(),
        };
        let at = found
            .iter()
            .position(|(known, _)| known == card)
            .unwrap_or_else(|| {
                found.push((card.to_string(), Default::default()));
                found.len() - 1
            });
        let family = usize::from(entry.path == dns::key(card, Family::V6));
        found[at].1[family] = servers;
    }
    found
}

/// The kit in `dir`; an empty one if there is none.
pub fn read_kit(dir: &std::path::Path) -> EmergencyKit {
    std::fs::read_to_string(kit_file(dir))
        .map(|text| EmergencyKit::from_json(&text))
        .unwrap_or_default()
}

pub use imp::{AdminTweaks, kit_file};

mod imp {
    use super::*;
    use crate::recovery::{self, RestorePointOutcome};
    use afla_core::network::{DnsChoice, Medium};
    use std::path::PathBuf;
    use std::time::Duration;

    /// `valori.json` in the kit folder.
    pub fn kit_file(dir: &std::path::Path) -> PathBuf {
        dir.join("valori.json")
    }

    /// The resident's state for administrator tweaks.
    pub struct AdminTweaks {
        pub sid: String,
        pub kit_dir: PathBuf,
        /// Day (days since 1970, UTC) of the last restore point check.
        restore_point_day: Option<u64>,
    }

    fn now_unix() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    fn put_back(card: &str, servers: &[String; 2]) -> Result<(), String> {
        dns::set(card, Family::V4, &servers[0])?;
        dns::set(card, Family::V6, &servers[1])
    }

    /// Waits until Windows uses the chosen servers; it takes a moment.
    fn in_use(choice: DnsChoice) -> Result<(), String> {
        let DnsChoice::Public(server) = choice else {
            return Ok(());
        };
        for _ in 0..20 {
            if crate::network::link().dns.first() == Some(&server.address) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Err("dns_not_used".into())
    }

    /// Only a service this PC has, never a driver (TRD §5.2).
    fn known_service(name: &str) -> Result<String, AdminError> {
        crate::services::known(name).ok_or(AdminError::UnknownTweak)
    }

    impl AdminTweaks {
        pub fn new(sid: &str, kit_dir: PathBuf) -> Self {
            Self {
                sid: sid.to_string(),
                kit_dir,
                restore_point_day: None,
            }
        }

        fn read_kit(&self) -> EmergencyKit {
            read_kit(&self.kit_dir)
        }

        /// Changes how a service starts: the day's restore point, its
        /// original in the kit, then the change. Says whether there is a
        /// restore point.
        pub fn service_set(
            &mut self,
            name: &str,
            kind: StartKind,
            point: &str,
        ) -> Result<bool, AdminError> {
            let name = known_service(name)?;
            let (start, delayed) = crate::services::start_values(&name)
                .ok_or_else(|| AdminError::Failed(format!("{name}: no start type")))?;
            let point = self.restore_point_if_on(point)?;
            let key = service_key(&name);
            let mut kit = self.read_kit();
            let added = !kit.entries.iter().any(|entry| entry.tweak == key);
            kit.record(service_entries(&name, start, delayed, now_unix()))
                .map_err(|error| AdminError::Failed(error.to_string()))?;
            // No kit, no change.
            recovery::write_kit_to(&self.kit_dir, &kit).map_err(AdminError::Failed)?;
            let changed = crate::services::set_start(&name, kind);
            // Nothing to put back: it failed and is as before, or this is the
            // original again.
            let untouched = crate::services::start_values(&name) == Some((start, delayed));
            let forget = match &changed {
                Ok(()) => service_originals(&kit).get(&name) == Some(&kind),
                Err(_) => added && untouched,
            };
            if forget {
                kit.forget(&key);
                recovery::write_kit_to(&self.kit_dir, &kit).map_err(AdminError::Failed)?;
            }
            changed.map(|()| point).map_err(AdminError::Failed)
        }

        /// Puts back how a service started before AFLA TWEAKS changed it.
        pub fn service_restore(&mut self, name: &str) -> Result<(), AdminError> {
            let name = known_service(name)?;
            let mut kit = self.read_kit();
            let original = *service_originals(&kit)
                .get(&name)
                .ok_or_else(|| AdminError::Failed(format!("{name}: no original")))?;
            crate::services::set_start(&name, original).map_err(AdminError::Failed)?;
            kit.forget(&service_key(&name));
            recovery::write_kit_to(&self.kit_dir, &kit).map_err(AdminError::Failed)
        }

        /// Gives the connection in use the DNS servers of a known service, or
        /// the router's: the day's restore point, the originals in the kit,
        /// then the change. When Windows goes on using others (a Wi-Fi network
        /// can have its own), everything goes back. Says whether there is a
        /// restore point.
        pub fn dns_set(&mut self, choice: &str, point: &str) -> Result<bool, AdminError> {
            let choice = DnsChoice::from_key(choice).ok_or(AdminError::UnknownTweak)?;
            let link = crate::network::link();
            if link.medium == Medium::Other || link.adapter.is_empty() {
                return Err(AdminError::Failed("dns_no_card".into()));
            }
            let card = link.adapter.as_str();
            let read = |family| dns::fixed(card, family).map_err(AdminError::Failed);
            let before = [read(Family::V4)?, read(Family::V6)?];
            let point = self.restore_point_if_on(point)?;
            let key = format!("{DNS_KEY}{card}");
            let mut kit = self.read_kit();
            let added = !kit.entries.iter().any(|entry| entry.tweak == key);
            kit.record(dns_entries(card, &before, now_unix()))
                .map_err(|error| AdminError::Failed(error.to_string()))?;
            // No kit, no change.
            recovery::write_kit_to(&self.kit_dir, &kit).map_err(AdminError::Failed)?;
            let [v4, v6] = choice.servers();
            let changed = dns::set(card, Family::V4, &v4)
                // Always, or old IPv6 servers would wait for IPv6 to come
                // back; without it in use Windows may refuse, and it's fine.
                .and_then(|()| match dns::set(card, Family::V6, &v6) {
                    Err(_) if link.dns6.is_empty() => Ok(()),
                    done => done,
                })
                .and_then(|()| in_use(choice));
            let old = before.map(Option::unwrap_or_default);
            let forget = match &changed {
                // The originals again: nothing left to put back.
                Ok(()) => {
                    let now = Family::BOTH
                        .map(|family| dns::fixed(card, family).ok().flatten().unwrap_or_default());
                    dns_originals(&kit).contains(&(card.to_string(), now))
                }
                Err(_) => put_back(card, &old).is_ok() && added,
            };
            if forget {
                kit.forget(&key);
                recovery::write_kit_to(&self.kit_dir, &kit).map_err(AdminError::Failed)?;
            }
            let _ = crate::repairs::flush_dns();
            changed.map(|()| point).map_err(AdminError::Failed)
        }

        /// Puts back the DNS servers from before, on every card changed.
        pub fn dns_restore(&mut self) -> Result<(), AdminError> {
            let mut kit = self.read_kit();
            let mut result = Ok(());
            for (card, servers) in dns_originals(&kit) {
                // Not one that is no longer in the PC: nothing to put back.
                match put_back(&card, &servers) {
                    Err(error) if crate::network::cards().contains(&card.to_lowercase()) => {
                        result = Err(AdminError::Failed(error));
                    }
                    _ => kit.forget(&format!("{DNS_KEY}{card}")),
                }
            }
            recovery::write_kit_to(&self.kit_dir, &kit).map_err(AdminError::Failed)?;
            let _ = crate::repairs::flush_dns();
            result
        }

        /// Puts back every system change the kit still has the original of,
        /// the newest first: tweaks, services, DNS, tasks and event logs. What
        /// can't go back stays in the kit; returns its errors.
        pub fn restore_everything(&mut self) -> Vec<String> {
            let mut keys: Vec<String> = Vec::new();
            for entry in self.read_kit().entries.into_iter().rev() {
                // One step puts back the DNS of every card.
                let key = match entry.tweak.starts_with(DNS_KEY) {
                    true => DNS_KEY.to_string(),
                    false => entry.tweak,
                };
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
            let mut errors = Vec::new();
            for key in keys {
                let done = match key.strip_prefix("service:") {
                    Some(name) => self.service_restore(name),
                    None if key == DNS_KEY => self.dns_restore(),
                    None => self.restore(&key),
                };
                if let Err(error) = done {
                    errors.push(format!("{key}: {}", error.code()));
                }
            }
            for path in crate::tasks::originals(&self.kit_dir).into_keys() {
                if let Err(error) = crate::tasks::set_enabled(&self.kit_dir, &path, None) {
                    errors.push(format!("{path}: {error}"));
                }
            }
            for log in crate::events::originals(&self.kit_dir).into_keys() {
                if let Err(error) = crate::events::restore_log(&self.kit_dir, &log) {
                    errors.push(format!("{log}: {error}"));
                }
            }
            errors
        }

        /// Is the tweak in its optimized state?
        pub fn state(&self, key: &str) -> Result<bool, AdminError> {
            let tweak = admin_tweak(key).ok_or(AdminError::UnknownTweak)?;
            crate::tweaks::is_applied_for(tweak.id, &self.sid).map_err(AdminError::Failed)
        }

        pub fn has_restore_point_of_today(&self) -> bool {
            self.restore_point_day == Some(now_unix() / 86_400)
        }

        /// Before a change the kit can't undo (removing devices): the day's
        /// restore point, made now if there is none. `Ok(false)`: System
        /// Protection is off and the change goes on without one.
        pub fn restore_point_if_on(&mut self, before: &str) -> Result<bool, AdminError> {
            let today = now_unix() / 86_400;
            if self.restore_point_day == Some(today) {
                return Ok(true);
            }
            match recovery::ensure_restore_point(before).map_err(AdminError::Failed)? {
                RestorePointOutcome::ProtectionOff => Ok(false),
                _ => {
                    self.restore_point_day = Some(today);
                    Ok(true)
                }
            }
        }

        /// Restore point (first change of the day), kit, then the change.
        /// `without_restore_point`: the user chose to go on with System
        /// Protection off. `point`: the restore point's name after
        /// "AFLA TWEAKS - ".
        pub fn apply(
            &mut self,
            key: &str,
            point: &str,
            without_restore_point: bool,
        ) -> Result<(), AdminError> {
            let tweak = admin_tweak(key).ok_or(AdminError::UnknownTweak)?;
            let today = now_unix() / 86_400;
            if self.restore_point_day != Some(today) {
                match recovery::ensure_restore_point(point).map_err(AdminError::Failed)? {
                    RestorePointOutcome::ProtectionOff if !without_restore_point => {
                        return Err(AdminError::ProtectionOff);
                    }
                    RestorePointOutcome::ProtectionOff => {}
                    _ => self.restore_point_day = Some(today),
                }
            }
            let saved =
                crate::tweaks::snapshot_for(tweak.id, &self.sid).map_err(AdminError::Failed)?;
            let mut kit = self.read_kit();
            let added = !kit.entries.iter().any(|entry| entry.tweak == key);
            let entries =
                kit_entries(tweak, &self.sid, &saved, now_unix()).map_err(AdminError::Failed)?;
            kit.record(entries)
                .map_err(|error| AdminError::Failed(error.to_string()))?;
            // No kit, no change.
            recovery::write_kit_to(&self.kit_dir, &kit).map_err(AdminError::Failed)?;
            if let Err(error) = crate::tweaks::apply_for(tweak.id, &self.sid) {
                // It may have written part of the values: they go back first.
                let restored =
                    crate::tweaks::restore_for(tweak.id, &self.sid, Some(&saved)).is_ok();
                // The change's error is the one to report: a kit that could
                // not be written again only keeps originals already back.
                if forget_failed_apply(&mut kit, key, added, restored) {
                    let _ = recovery::write_kit_to(&self.kit_dir, &kit);
                }
                return Err(AdminError::Failed(error));
            }
            Ok(())
        }

        /// Puts the originals from the kit back (or switches the tweak off),
        /// then drops them from the kit.
        pub fn restore(&mut self, key: &str) -> Result<(), AdminError> {
            let tweak = admin_tweak(key).ok_or(AdminError::UnknownTweak)?;
            let mut kit = self.read_kit();
            let saved = saved_from_kit(tweak, &self.sid, &kit);
            crate::tweaks::restore_for(tweak.id, &self.sid, saved.as_deref())
                .map_err(AdminError::Failed)?;
            kit.forget(key);
            recovery::write_kit_to(&self.kit_dir, &kit).map_err(AdminError::Failed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-5-21-1-2-3-1001";

    #[test]
    fn a_services_original_comes_back_from_the_kit() {
        let mut kit = EmergencyKit::default();
        for (name, start, delayed) in [
            ("Spooler", 2, None),
            ("wuauserv", 2, Some(1)),
            ("Fax", 3, Some(0)),
        ] {
            kit.record(service_entries(name, start, delayed, 1))
                .unwrap();
        }
        // A second change never takes the first original's place.
        kit.record(service_entries("Fax", 4, None, 2)).unwrap();
        let originals = service_originals(&kit);
        assert_eq!(originals["Spooler"], StartKind::Automatic);
        assert_eq!(originals["wuauserv"], StartKind::Delayed);
        assert_eq!(originals["Fax"], StartKind::Manual);
        assert!(
            kit.script()
                .unwrap()
                .contains(r#"AFLA_SYS\%CSN%\Services\Spooler" /v "Start" /t REG_DWORD /d 2"#)
        );
        kit.forget(&service_key("Fax"));
        assert_eq!(service_originals(&kit).len(), 2);
    }

    #[test]
    fn the_dns_servers_from_before_come_back_from_the_kit() {
        const WIFI: &str = "{25e11b6e-98c1-4501-8c23-f19ee14bd7b9}";
        let by_hand = [Some("1.1.1.1,1.0.0.1".to_string()), None];
        let mut kit = EmergencyKit::default();
        kit.record(dns_entries(WIFI, &by_hand, 1)).unwrap();
        // A second change never takes the first original's place.
        let later = [Some("9.9.9.9".to_string()), Some("2620:fe::fe".to_string())];
        kit.record(dns_entries(WIFI, &later, 2)).unwrap();
        // The router's: no value at all, or an empty one.
        kit.record(dns_entries("{B}", &[Some(String::new()), None], 1))
            .unwrap();
        assert_eq!(
            dns_originals(&kit),
            [
                (WIFI.into(), ["1.1.1.1,1.0.0.1".into(), String::new()]),
                ("{B}".into(), Default::default()),
            ]
        );
        let script = kit.script().unwrap();
        assert!(script.contains(&format!(
            r#"Services\Tcpip\Parameters\Interfaces\{WIFI}" /v "NameServer" /t REG_SZ /d "1.1.1.1,1.0.0.1""#
        )), "{script}");
        kit.forget(&format!("{DNS_KEY}{WIFI}"));
        assert_eq!(dns_originals(&kit).len(), 1);
    }

    #[test]
    fn only_known_names_change_the_dns() {
        let mut admin = AdminTweaks::new(SID, std::env::temp_dir());
        for wrong in ["", "6.6.6.6", "Cloudflare;"] {
            assert_eq!(admin.dns_set(wrong, "x"), Err(AdminError::UnknownTweak));
        }
    }

    #[test]
    fn only_admin_tweaks_are_accepted() {
        assert!(admin_tweak("file_extensions").is_none());
        assert!(admin_tweak("nope").is_none());
    }

    #[test]
    fn kit_round_trip_gives_back_the_originals() {
        for tweak in afla_core::tweaks::CATALOG
            .iter()
            .filter(|t| t.needs_admin())
        {
            let saved: Vec<SavedValue> = tweak
                .ops
                .iter()
                .enumerate()
                .map(|(i, op)| match op.on {
                    afla_core::tweaks::RegKind::Dword(_) => SavedValue::Dword {
                        value: (i % 2 == 0).then_some(i as u32),
                    },
                    afla_core::tweaks::RegKind::Str(_) => SavedValue::Str {
                        value: (i % 2 == 0).then(|| "x".to_string()),
                    },
                })
                .collect();
            let mut kit = EmergencyKit::default();
            kit.record(kit_entries(tweak, SID, &saved, 1).unwrap())
                .unwrap();
            assert_eq!(
                saved_from_kit(tweak, SID, &kit),
                Some(saved),
                "{:?}",
                tweak.id
            );
            kit.script().unwrap();
        }
    }

    #[test]
    fn a_failed_apply_takes_back_only_its_own_entries() {
        // The originals of the administrator tweaks, all in one kit.
        let mut full = EmergencyKit::default();
        for tweak in afla_core::tweaks::CATALOG
            .iter()
            .filter(|t| t.needs_admin() && t.undo_deletes_key.is_none())
        {
            let saved: Vec<SavedValue> = tweak
                .ops
                .iter()
                .map(|op| match op.on {
                    afla_core::tweaks::RegKind::Dword(_) => SavedValue::Dword { value: Some(1) },
                    afla_core::tweaks::RegKind::Str(_) => SavedValue::Str { value: None },
                })
                .collect();
            full.record(kit_entries(tweak, SID, &saved, 1).unwrap())
                .unwrap();
        }
        let key = full.entries[0].tweak.clone();
        assert!(full.entries.iter().any(|entry| entry.tweak != key));

        // Added by this attempt and put back: only its entries go.
        let mut kit = full.clone();
        assert!(forget_failed_apply(&mut kit, &key, true, true));
        assert!(kit.entries.iter().all(|entry| entry.tweak != key));
        assert_eq!(
            kit.entries.len(),
            full.entries.iter().filter(|e| e.tweak != key).count()
        );

        // Not put back: the kit keeps the only copy of the originals.
        let mut kit = full.clone();
        assert!(!forget_failed_apply(&mut kit, &key, true, false));
        assert_eq!(kit, full);

        // Entries from an earlier change hold the first original: they stay.
        let mut kit = full.clone();
        assert!(!forget_failed_apply(&mut kit, &key, false, true));
        assert_eq!(kit, full);
    }
}
