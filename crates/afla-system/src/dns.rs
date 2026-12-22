//! Changing the DNS servers of one network card (PRD §6.8): the ones set by
//! hand, for IPv4 and IPv6. Only the resident calls `set`.

use crate::tweaks::read_text_in;
use std::net::IpAddr;
use std::time::Duration;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::NetworkManagement::IpHelper::{
    DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS_VERSION1, DNS_SETTING_IPV6,
    DNS_SETTING_NAMESERVER, SetInterfaceDnsSettings,
};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::core::{GUID, HSTRING, PWSTR};

/// The value with the servers set by hand, separated by commas; empty or
/// missing: the router's are used.
pub const VALUE: &str = "NameServer";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    V4,
    V6,
}

impl Family {
    pub const BOTH: [Self; 2] = [Self::V4, Self::V6];
}

/// The key of a card's settings, under `HKLM\SYSTEM`.
pub fn key(card: &str, family: Family) -> String {
    let service = match family {
        Family::V4 => "Tcpip",
        Family::V6 => "Tcpip6",
    };
    format!(r"CurrentControlSet\Services\{service}\Parameters\Interfaces\{card}")
}

/// The servers set by hand, as the registry holds them.
pub fn fixed(card: &str, family: Family) -> Result<Option<String>, String> {
    let key = format!(r"SYSTEM\{}", key(card, family));
    read_text_in(HKEY_LOCAL_MACHINE, &key, VALUE)
}

/// `{25e11b6e-…}` as a number; `None` if it isn't a GUID.
fn guid(card: &str) -> Option<GUID> {
    let digits = card.strip_prefix('{')?.strip_suffix('}')?.replace('-', "");
    if digits.len() != 32 {
        return None;
    }
    u128::from_str_radix(&digits, 16).ok().map(GUID::from_u128)
}

/// The same servers in the same order, however they are written: Windows
/// accepts commas and spaces, and an IPv6 address has many forms.
fn same(one: &str, other: &str) -> bool {
    let list = |servers: &str| -> Vec<Result<IpAddr, String>> {
        servers
            .split([',', ' '])
            .filter(|server| !server.is_empty())
            .map(|server| server.parse().map_err(|_| server.to_string()))
            .collect()
    };
    list(one) == list(other)
}

/// Sets the servers of a card, at once and for good; empty: the router's.
/// What is already so is not touched, and it is an error (`dns_not_used`) if
/// Windows says yes but goes on with others.
pub fn set(card: &str, family: Family, servers: &str) -> Result<(), String> {
    let done = || fixed(card, family).map(|now| same(&now.unwrap_or_default(), servers));
    if done()? {
        return Ok(());
    }
    let guid = guid(card).ok_or("not a network card")?;
    let text = HSTRING::from(servers);
    let mut flags = DNS_SETTING_NAMESERVER;
    if family == Family::V6 {
        flags |= DNS_SETTING_IPV6;
    }
    let settings = DNS_INTERFACE_SETTINGS {
        Version: DNS_INTERFACE_SETTINGS_VERSION1,
        Flags: flags.into(),
        // Windows only reads it.
        NameServer: PWSTR(text.as_ptr().cast_mut()),
        ..Default::default()
    };
    // SAFETY: the text and the settings live until the call returns.
    let status = unsafe { SetInterfaceDnsSettings(guid, &settings) };
    if status != ERROR_SUCCESS {
        return Err(format!(
            "DNS: {}",
            windows::core::Error::from(status.to_hresult()).message()
        ));
    }
    for _ in 0..10 {
        if done()? {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("dns_not_used".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_guid_names_a_card() {
        let card = "{25e11b6e-98c1-4501-8c23-f19ee14bd7b9}";
        assert_eq!(
            guid(card),
            Some(GUID::from_u128(0x25e11b6e_98c1_4501_8c23_f19ee14bd7b9))
        );
        for wrong in ["", "{}", "25e11b6e-98c1-4501-8c23-f19ee14bd7b9", r"{..\x}"] {
            assert_eq!(guid(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_same_servers_in_another_form_are_the_same() {
        assert!(same("1.1.1.1,1.0.0.1", "1.1.1.1 1.0.0.1"));
        assert!(same("2620:FE::fe", "2620:fe:0:0:0:0:0:fe"));
        assert!(same("", ""));
        assert!(!same("1.1.1.1", ""));
        assert!(!same("1.1.1.1,1.0.0.1", "1.0.0.1,1.1.1.1"));
        assert!(!same("wrong", "other"));
    }

    /// Reads only: Windows' own function and the registry say the same about
    /// the connection in use, separators included.
    #[test]
    #[ignore]
    fn windows_and_the_registry_agree() {
        use windows::Win32::NetworkManagement::IpHelper::{
            FreeInterfaceDnsSettings, GetInterfaceDnsSettings,
        };
        let card = crate::network::link().adapter;
        let mut settings = DNS_INTERFACE_SETTINGS {
            Version: DNS_INTERFACE_SETTINGS_VERSION1,
            ..Default::default()
        };
        // SAFETY: Windows fills the texts, read before they are freed.
        let told = unsafe {
            let status = GetInterfaceDnsSettings(guid(&card).unwrap(), &mut settings);
            assert_eq!(status, ERROR_SUCCESS);
            let told = if settings.NameServer.is_null() {
                String::new()
            } else {
                settings.NameServer.to_string().unwrap()
            };
            FreeInterfaceDnsSettings(&mut settings);
            told
        };
        println!("{told:?}");
        assert_eq!(told, fixed(&card, Family::V4).unwrap().unwrap_or_default());
    }
}
