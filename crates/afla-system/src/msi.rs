//! Removing the programs that Windows Installer put in for all the users
//! (Node.js, the JDK). Only an administrator may, and Windows Installer asks
//! for one only from its own windows: silently, as WinGet runs it, it refuses
//! with 1730 "You must be an Administrator" (seen on 27/12/2026). So the app
//! asks, or the resident does it with the rights it has.

/// How Windows Installer calls a program: "{8-4-4-4-12}". Nothing else ever
/// reaches its command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Product(String);

impl Product {
    /// The one of Windows' entry `arp_id` ("ARP\Machine\X64\{…}"), when
    /// Windows Installer put it in for all the users.
    pub fn of(arp_id: &str) -> Option<Self> {
        let product = Self::named(arp_id)?;
        imp::installed(&product.0).then_some(product)
    }

    /// The one with this code, when it is installed for all the users.
    pub fn installed(code: &str) -> Option<Self> {
        (is_code(code) && imp::installed(code)).then(|| Self(code.to_string()))
    }

    fn named(arp_id: &str) -> Option<Self> {
        let (scope, code) = arp_id.strip_prefix(r"ARP\Machine\")?.split_once('\\')?;
        (matches!(scope, "X64" | "X86") && is_code(code)).then(|| Self(code.to_string()))
    }

    pub fn code(&self) -> &str {
        &self.0
    }

    /// Nothing on screen, and no restart: Windows finishes at the next one.
    fn arguments(&self) -> [String; 3] {
        let quiet = ["/qn", "/norestart"].map(String::from);
        let [silent, stay] = quiet;
        [format!("/x{}", self.0), silent, stay]
    }

    /// Removes it, with the rights this process has.
    pub fn remove(&self) -> Result<(), String> {
        let status = std::process::Command::new(crate::drivers::system32("msiexec.exe"))
            .args(self.arguments())
            .status()
            .map_err(|error| error.to_string())?;
        ended(status.code().map_or(u32::MAX, |code| code as u32))
    }

    /// Removes it after Windows asked the user for the administrator; false
    /// when the user said no.
    pub fn remove_asking(&self) -> Result<bool, String> {
        let program = crate::drivers::system32("msiexec.exe");
        match crate::schedule::elevated(&program.to_string_lossy(), &self.arguments().join(" "))? {
            Some(code) => ended(code).map(|()| true),
            None => Ok(false),
        }
    }
}

fn is_code(text: &str) -> bool {
    let inside = text
        .strip_prefix('{')
        .and_then(|text| text.strip_suffix('}'));
    inside.is_some_and(|inside| {
        let parts: Vec<&str> = inside.split('-').collect();
        parts.iter().map(|part| part.len()).eq([8, 4, 4, 4, 12])
            && (parts.iter()).all(|part| part.bytes().all(|byte| byte.is_ascii_hexdigit()))
    })
}

/// Windows Installer's exit codes with the program gone: done, not installed
/// (1605, 1614), done but for a restart (1641, 3010).
fn ended(code: u32) -> Result<(), String> {
    match code {
        0 | 1605 | 1614 | 1641 | 3010 => Ok(()),
        // Another installation is at work.
        1618 => Err("Windows Installer is busy (1618)".into()),
        code => Err(format!("msiexec: {code}")),
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

    use crate::installed::registry;

    pub fn installed(code: &str) -> bool {
        [
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ]
        .iter()
        .any(|list| {
            let entry = format!(r"{list}\{code}");
            registry::dword(HKEY_LOCAL_MACHINE, &entry, "WindowsInstaller") == Some(1)
        })
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn installed(_: &str) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE: &str = "{943F6D8C-08E2-4F54-8E3D-623E82DC6BF0}";

    #[test]
    fn only_a_product_code_for_all_users_is_taken() {
        let named = |id: &str| Product::named(id).map(|product| product.0);
        assert_eq!(
            named(&format!(r"ARP\Machine\X64\{NODE}")),
            Some(NODE.into())
        );
        assert_eq!(
            named(&format!(r"ARP\Machine\X86\{NODE}")),
            Some(NODE.into())
        );
        assert_eq!(named(&format!(r"ARP\User\X64\{NODE}")), None);
        assert_eq!(named(r"ARP\Machine\X64\7-Zip"), None);
        assert_eq!(named(NODE), None);
        for wrong in [
            "{943F6D8C-08E2-4F54-8E3D-623E82DC6BF0} /i evil.msi",
            "{943F6D8C-08E2-4F54-8E3D-623E82DC6BFG}",
            "{943F6D8C08E24F548E3D623E82DC6BF0}",
            "{}",
        ] {
            assert!(!is_code(wrong), "{wrong}");
        }
    }

    #[test]
    fn the_command_line_removes_one_program_silently() {
        let arguments = Product(NODE.into()).arguments().join(" ");
        assert_eq!(arguments, format!("/x{NODE} /qn /norestart"));
    }

    #[test]
    fn a_program_that_is_gone_is_a_success() {
        for code in [0, 1605, 1614, 1641, 3010] {
            assert_eq!(ended(code), Ok(()));
        }
        assert!(ended(1603).unwrap_err().contains("1603"));
        assert!(ended(1618).is_err());
    }

    /// `cargo test -p afla-system msi:: -- --ignored --nocapture`: the programs
    /// of this PC it would be used for. Removes nothing.
    #[test]
    #[ignore = "reads this PC"]
    fn lists_the_programs_of_this_pc() {
        for app in crate::installed::every_entry() {
            if let Some(product) = Product::of(&app.arp_id) {
                println!("{} {}", product.code(), app.name);
            }
        }
    }
}
