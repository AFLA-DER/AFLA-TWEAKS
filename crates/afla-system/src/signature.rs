//! Whether a file carries a valid digital signature from Microsoft (PRD §6.4:
//! a startup entry is "Windows" only under the Windows folder and signed by
//! Microsoft). The signature can sit in the file itself or, as for most of
//! Windows' own programs, in a catalog of the system. Nothing goes online:
//! revocation is not checked, the app works offline.

use std::path::Path;

/// True when the file's signature is valid and its chain ends at one of
/// Microsoft's root certificates. Any failure reads as "not signed by
/// Microsoft". Call it from a background thread: a catalog lookup can take
/// some milliseconds.
pub fn signed_by_microsoft(path: &Path) -> bool {
    #[cfg(windows)]
    {
        imp::embedded(path) || imp::in_catalog(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::File;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::Security::Cryptography::Catalog::{
        CATALOG_INFO, CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2,
        CryptCATAdminEnumCatalogFromHash, CryptCATAdminReleaseCatalogContext,
        CryptCATAdminReleaseContext, CryptCATCatalogInfoFromContext,
    };
    use windows::Win32::Security::Cryptography::{
        BCRYPT_SHA256_ALGORITHM, CERT_CHAIN_POLICY_MICROSOFT_ROOT, CERT_CHAIN_POLICY_PARA,
        CERT_CHAIN_POLICY_STATUS, CertVerifyCertificateChainPolicy,
    };
    use windows::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_CATALOG_INFO, WINTRUST_DATA, WINTRUST_DATA_0,
        WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_CATALOG, WTD_CHOICE_FILE,
        WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
        WTD_UI_NONE, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
    };
    use windows::core::PCWSTR;

    fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain(Some(0)).collect()
    }

    /// The common part of both checks: no window, no revocation, no network.
    fn trust_data(choice: WINTRUST_DATA_0, catalog: bool) -> WINTRUST_DATA {
        WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: if catalog {
                WTD_CHOICE_CATALOG
            } else {
                WTD_CHOICE_FILE
            },
            Anonymous: choice,
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE,
            ..Default::default()
        }
    }

    /// Runs the check, reads the signer's chain before Windows frees it, then
    /// frees it.
    fn verify(data: &mut WINTRUST_DATA) -> bool {
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let pointer = data as *mut WINTRUST_DATA as *mut core::ffi::c_void;
        // SAFETY: `data` and what it points to live through both calls; the
        // second call releases the state the first one opened.
        unsafe {
            let trusted = WinVerifyTrust(HWND::default(), &mut action, pointer) == 0
                && microsoft_root(data.hWVTStateData);
            data.dwStateAction = WTD_STATEACTION_CLOSE;
            WinVerifyTrust(HWND::default(), &mut action, pointer);
            trusted
        }
    }

    /// Whether the first signer's chain ends at a Microsoft root.
    ///
    /// # Safety
    /// `state` must come from a `WinVerifyTrust` call not yet closed.
    unsafe fn microsoft_root(state: HANDLE) -> bool {
        unsafe {
            let provider = WTHelperProvDataFromStateData(state);
            if provider.is_null() {
                return false;
            }
            let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
            if signer.is_null() || (*signer).pChainContext.is_null() {
                return false;
            }
            let para = CERT_CHAIN_POLICY_PARA {
                cbSize: size_of::<CERT_CHAIN_POLICY_PARA>() as u32,
                ..Default::default()
            };
            let mut status = CERT_CHAIN_POLICY_STATUS {
                cbSize: size_of::<CERT_CHAIN_POLICY_STATUS>() as u32,
                ..Default::default()
            };
            CertVerifyCertificateChainPolicy(
                CERT_CHAIN_POLICY_MICROSOFT_ROOT,
                (*signer).pChainContext,
                &para,
                &mut status,
            )
            .as_bool()
                && status.dwError == 0
        }
    }

    /// A signature inside the file.
    pub fn embedded(path: &Path) -> bool {
        let path = wide(path);
        let mut file = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(path.as_ptr()),
            ..Default::default()
        };
        verify(&mut trust_data(WINTRUST_DATA_0 { pFile: &mut file }, false))
    }

    /// A signature in one of the system's catalogs, found by the file's hash.
    pub fn in_catalog(path: &Path) -> bool {
        let Ok(file) = File::open(path) else {
            return false;
        };
        let handle = HANDLE(file.as_raw_handle());
        let mut admin = 0isize;
        // SAFETY: every handle opened here is released before returning;
        // the buffers outlive the calls that read them.
        unsafe {
            if CryptCATAdminAcquireContext2(&mut admin, None, BCRYPT_SHA256_ALGORITHM, None, None)
                .is_err()
            {
                return false;
            }
            let mut size = 0u32;
            // The first call only says how long the hash is.
            let _ = CryptCATAdminCalcHashFromFileHandle2(admin, handle, &mut size, None, None);
            let mut hash = vec![0u8; size as usize];
            let catalog = if size > 0
                && CryptCATAdminCalcHashFromFileHandle2(
                    admin,
                    handle,
                    &mut size,
                    Some(hash.as_mut_ptr()),
                    None,
                )
                .is_ok()
            {
                CryptCATAdminEnumCatalogFromHash(admin, &hash, None, None)
            } else {
                0
            };
            let mut trusted = false;
            let mut info = CATALOG_INFO {
                cbStruct: size_of::<CATALOG_INFO>() as u32,
                ..Default::default()
            };
            if catalog != 0 && CryptCATCatalogInfoFromContext(catalog, &mut info, 0).is_ok() {
                let tag: String = hash.iter().map(|byte| format!("{byte:02X}")).collect();
                let tag = wide(tag);
                let member = wide(path);
                let mut member_info = WINTRUST_CATALOG_INFO {
                    cbStruct: size_of::<WINTRUST_CATALOG_INFO>() as u32,
                    pcwszCatalogFilePath: PCWSTR(info.wszCatalogFile.as_ptr()),
                    pcwszMemberTag: PCWSTR(tag.as_ptr()),
                    pcwszMemberFilePath: PCWSTR(member.as_ptr()),
                    hMemberFile: handle,
                    hCatAdmin: admin,
                    ..Default::default()
                };
                trusted = verify(&mut trust_data(
                    WINTRUST_DATA_0 {
                        pCatalog: &mut member_info,
                    },
                    true,
                ));
            }
            if catalog != 0 {
                let _ = CryptCATAdminReleaseCatalogContext(admin, catalog, 0);
            }
            let _ = CryptCATAdminReleaseContext(admin, 0);
            trusted
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn windows_programs_are_signed_by_microsoft() {
        let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        // cmd.exe is signed through a catalog, explorer.exe as well on most builds.
        assert!(signed_by_microsoft(Path::new(&format!(
            r"{windir}\System32\cmd.exe"
        ))));
        assert!(signed_by_microsoft(Path::new(&format!(
            r"{windir}\explorer.exe"
        ))));
    }

    #[test]
    fn an_unsigned_program_is_not() {
        // The test binary itself carries no signature.
        let me = std::env::current_exe().unwrap();
        assert!(!signed_by_microsoft(&me));
        assert!(!signed_by_microsoft(Path::new(r"C:\does\not\exist.exe")));
    }
}
