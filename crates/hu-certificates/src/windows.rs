//! The stores of this PC, read with Windows' own certificate functions.
#![allow(unsafe_code)] // Calls into Windows, each explained at its block.

use ::windows::Win32::Foundation::{CRYPT_E_NOT_FOUND, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES};
use ::windows::Win32::Security::Cryptography as crypt;
use ::windows::core::{Error, PCWSTR, w};

use crate::{Listing, Place, Raw, Stores};

/// More than a PC ever has. A store beyond it counts as read in part.
const MOST: usize = 5000;

/// This PC's certificate stores.
#[derive(Clone, Copy, Debug, Default)]
pub struct ThisPc;

impl Stores for ThisPc {
    fn read(&self, place: Place) -> Listing {
        let (location, name) = match place {
            Place::Machine => (crypt::CERT_SYSTEM_STORE_LOCAL_MACHINE_ID, w!("Root")),
            Place::User => (crypt::CERT_SYSTEM_STORE_CURRENT_USER_ID, w!("Root")),
            Place::MachinePolicy => {
                (crypt::CERT_SYSTEM_STORE_LOCAL_MACHINE_GROUP_POLICY_ID, w!("Root"))
            }
            Place::UserPolicy => {
                (crypt::CERT_SYSTEM_STORE_CURRENT_USER_GROUP_POLICY_ID, w!("Root"))
            }
            Place::Enterprise => (crypt::CERT_SYSTEM_STORE_LOCAL_MACHINE_ENTERPRISE_ID, w!("Root")),
            Place::WindowsThirdParty => (crypt::CERT_SYSTEM_STORE_LOCAL_MACHINE_ID, w!("AuthRoot")),
        };
        match Store::open(location, name) {
            Ok(store) => store.certificates(),
            // A store that was never made holds nothing.
            Err(error) => Listing {
                certificates: Vec::new(),
                complete: error.code() == ERROR_FILE_NOT_FOUND.to_hresult(),
            },
        }
    }
}

/// An open store, closed when dropped.
struct Store(crypt::HCERTSTORE);

impl Store {
    /// Opens only what is there, and only for reading. The registry provider
    /// gives that one location, without the others Windows adds to it.
    fn open(location: u32, name: PCWSTR) -> Result<Self, Error> {
        let flags = crypt::CERT_OPEN_STORE_FLAGS(
            (location << 16)
                | crypt::CERT_STORE_READONLY_FLAG.0
                | crypt::CERT_STORE_OPEN_EXISTING_FLAG.0,
        );
        // SAFETY: this provider takes a zero-ended name as its parameter, and
        // `w!` makes one that lives as long as the program.
        unsafe {
            crypt::CertOpenStore(
                crypt::CERT_STORE_PROV_SYSTEM_REGISTRY_W,
                crypt::CERT_QUERY_ENCODING_TYPE(0),
                None,
                flags,
                Some(name.as_ptr().cast()),
            )
        }
        .map(Self)
    }

    fn certificates(&self) -> Listing {
        let mut certificates = Vec::new();
        let mut last: *mut crypt::CERT_CONTEXT = std::ptr::null_mut();
        loop {
            // SAFETY: the store is open, and `last` is null or what the call
            // before returned, which this call frees.
            let next = unsafe {
                crypt::CertEnumCertificatesInStore(self.0, (!last.is_null()).then_some(last))
            };
            if next.is_null() {
                let code = Error::from_thread().code();
                let complete =
                    code == CRYPT_E_NOT_FOUND || code == ERROR_NO_MORE_FILES.to_hresult();
                return Listing { certificates, complete };
            }
            if certificates.len() == MOST {
                // SAFETY: `next` is a live certificate that is not used again.
                let _ = unsafe { crypt::CertFreeCertificateContext(Some(next)) };
                return Listing { certificates, complete: false };
            }
            certificates.push(read(next));
            last = next;
        }
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        // SAFETY: the store was opened here and is closed once.
        let _ = unsafe { crypt::CertCloseStore(Some(self.0), 0) };
    }
}

/// `certificate` must be one that a store just returned and has not freed.
fn read(certificate: *const crypt::CERT_CONTEXT) -> Raw {
    // SAFETY: a live certificate points to its own information, which Windows
    // decoded and keeps as long as the certificate.
    let expires = unsafe { certificate.as_ref().and_then(|c| c.pCertInfo.as_ref()) }.map(|info| {
        let time = info.NotAfter;
        let ticks = i64::from(time.dwHighDateTime) << 32 | i64::from(time.dwLowDateTime);
        // Windows counts 100 ns from 1601.
        ticks / 10_000_000 - 11_644_473_600
    });
    Raw {
        name: name(certificate, 0),
        issuer: name(certificate, crypt::CERT_NAME_ISSUER_FLAG),
        expires,
        thumbprint: thumbprint(certificate),
        microsoft: chains_to_microsoft(certificate),
    }
}

fn name(certificate: *const crypt::CERT_CONTEXT, flags: u32) -> Option<String> {
    let mut text = [0u16; 512];
    // SAFETY: the certificate is live, this kind of name needs no parameter, and
    // Windows writes no more than the buffer holds.
    let length = unsafe {
        crypt::CertGetNameStringW(
            certificate,
            crypt::CERT_NAME_SIMPLE_DISPLAY_TYPE,
            flags,
            None,
            Some(&mut text),
        )
    };
    // The length counts the zero at the end.
    let text = text.get(..(length as usize).checked_sub(1)?)?;
    (!text.is_empty()).then(|| String::from_utf16_lossy(text))
}

fn thumbprint(certificate: *const crypt::CERT_CONTEXT) -> Option<Vec<u8>> {
    let mut hash = [0u8; 64];
    let mut length = hash.len() as u32;
    // SAFETY: the certificate is live, and `length` says how big the buffer is.
    unsafe {
        crypt::CertGetCertificateContextProperty(
            certificate,
            crypt::CERT_HASH_PROP_ID,
            Some(hash.as_mut_ptr().cast()),
            &raw mut length,
        )
    }
    .ok()?;
    hash.get(..length as usize).map(<[u8]>::to_vec)
}

/// Asks Windows whether the certificate's chain ends at a Microsoft root.
/// Nothing is fetched and revocation isn't checked. `None` if Windows can't say.
fn chains_to_microsoft(certificate: *const crypt::CERT_CONTEXT) -> Option<bool> {
    let parameters = crypt::CERT_CHAIN_PARA {
        cbSize: size_of::<crypt::CERT_CHAIN_PARA>() as u32,
        ..Default::default()
    };
    let mut chain: *mut crypt::CERT_CHAIN_CONTEXT = std::ptr::null_mut();
    // SAFETY: the certificate is live, the parameters say their own size, and
    // `chain` receives a chain that is freed below.
    unsafe {
        crypt::CertGetCertificateChain(
            None,
            certificate,
            None,
            None,
            &parameters,
            crypt::CERT_CHAIN_CACHE_ONLY_URL_RETRIEVAL
                | crypt::CERT_CHAIN_DISABLE_AIA
                | crypt::CERT_CHAIN_DISABLE_AUTH_ROOT_AUTO_UPDATE,
            None,
            &raw mut chain,
        )
    }
    .ok()?;
    // Microsoft has one root for Windows and another for apps.
    let answers = [
        crypt::CERT_CHAIN_POLICY_FLAGS(0),
        crypt::MICROSOFT_ROOT_CERT_CHAIN_POLICY_CHECK_APPLICATION_ROOT_FLAG,
    ]
    .map(|flags| {
        let policy = crypt::CERT_CHAIN_POLICY_PARA {
            cbSize: size_of::<crypt::CERT_CHAIN_POLICY_PARA>() as u32,
            dwFlags: flags,
            ..Default::default()
        };
        let mut status = crypt::CERT_CHAIN_POLICY_STATUS {
            cbSize: size_of::<crypt::CERT_CHAIN_POLICY_STATUS>() as u32,
            ..Default::default()
        };
        // SAFETY: the chain is live, and both structures say their own size.
        let asked = unsafe {
            crypt::CertVerifyCertificateChainPolicy(
                crypt::CERT_CHAIN_POLICY_MICROSOFT_ROOT,
                chain,
                &policy,
                &raw mut status,
            )
        };
        asked.as_bool().then_some(status.dwError == 0)
    });
    // SAFETY: the chain came from the call above and is not used again.
    unsafe { crypt::CertFreeCertificateChain(chain) };
    if answers.contains(&Some(true)) {
        Some(true)
    } else {
        answers.into_iter().collect::<Option<Vec<_>>>().map(|_| false)
    }
}
