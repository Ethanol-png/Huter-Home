//! The trusted root certificates that are not Windows' own.
//!
//! It states facts and judges nothing: see the README. Nothing is changed.

#[cfg(windows)]
mod windows;

use serde::Serialize;
use time::OffsetDateTime;

#[cfg(windows)]
pub use crate::windows::ThisPc;

/// A store of certificates that Windows trusts as roots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Machine,
    User,
    MachinePolicy,
    UserPolicy,
    Enterprise,
    /// The PC's third-party authorities from Microsoft's root program. What is
    /// in it counts as Windows' own, so it is not listed.
    WindowsThirdParty,
}

impl Place {
    /// The stores whose certificates are listed.
    pub const LISTED: [Self; 5] =
        [Self::Machine, Self::User, Self::MachinePolicy, Self::UserPolicy, Self::Enterprise];

    /// What the screen calls it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Machine => "This PC",
            Self::User => "Your account",
            Self::MachinePolicy => "Group policy for this PC",
            Self::UserPolicy => "Group policy for your account",
            Self::Enterprise => "Your organisation",
            Self::WindowsThirdParty => "Windows' list of certificate authorities",
        }
    }
}

/// One certificate as a store gave it. `None` means Windows didn't say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Raw {
    pub name: Option<String>,
    pub issuer: Option<String>,
    /// Seconds since 1970.
    pub expires: Option<i64>,
    /// The fingerprint that Windows worked out.
    pub thumbprint: Option<Vec<u8>>,
    /// Whether Windows' policy check says it chains to a Microsoft root.
    pub microsoft: Option<bool>,
}

/// Old and special-purpose roots that Windows ships in the PC's own store, which
/// its policy check doesn't recognise. Each is in Microsoft's list of required
/// trusted roots (support.microsoft.com/kb/293781, read on 26 December 2026) and
/// was in that store on a clean Windows 10 22H2, where the thumbprint was read.
/// Nothing goes in here without both.
const SHIPPED_WITH_WINDOWS: [&str; 12] = [
    // Microsoft Root Certificate Authority, and the ones of 2010 and 2011.
    "CDD4EEAE6000AC7F40C3802C171E30148030C072",
    "3B1EFD3A66EA28B16697394703A72CA340A05BD5",
    "8F43288AD272F3103B6FB1428485EA3014C0BCFE",
    // Microsoft Root Authority, and Microsoft Authenticode(tm) Root Authority.
    "A43489159A520F0D93D032CCAF37E7FE20A8B419",
    "7F88CD7223F3C813818C994614A89C99FA3B5247",
    // Copyright (c) 1997 Microsoft Corp., Microsoft's first timestamp root.
    "245C97DF7514E7CF2DF8BE72AE957B9E04741E85",
    // Microsoft's ECC roots of 2018, and its timestamp root of 2014.
    "06F1AA330B927B753A40E68CDF22E34BCBEF3352",
    "31F9FC8BA3805986B721EA7295C65B3A44534274",
    "0119E81BE9A14CD8E22F40AC118C687ECBA3F4D8",
    // Symantec Enterprise Mobile Root for Microsoft.
    "92B46C76E13054E104F230517E6E504D43AB10B5",
    // The VeriSign and Thawte timestamp roots.
    "18F7C1FCC3090203FD5BAA2F861A754976C8DD25",
    "BE36A4562FB2EE05DBB3D32323ADF445084ED656",
];

/// What a store holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub certificates: Vec<Raw>,
    /// False if the store, or part of it, couldn't be read.
    pub complete: bool,
}

/// The certificate stores of a PC. It can only read.
pub trait Stores {
    /// A store that doesn't exist is empty and complete.
    fn read(&self, place: Place) -> Listing;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "certificates/"))]
pub struct Certificate {
    pub name: Option<String>,
    pub issuer: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(feature = "bindings", ts(type = "string | null"))]
    pub expires: Option<OffsetDateTime>,
    pub thumbprint: Option<String>,
    /// The stores it was found in.
    pub found: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "certificates/"))]
pub struct Roots {
    /// The ones that are not Windows' own, by name.
    pub certificates: Vec<Certificate>,
    /// The stores that couldn't be read in full.
    pub not_read: Vec<String>,
    /// How many are left out as Windows' own.
    pub windows_own: u32,
}

/// Reads the stores and keeps what is not Windows' own.
pub fn list(stores: &dyn Stores) -> Roots {
    let mut roots = Roots::default();
    let mut read = |place: Place| {
        let listing = stores.read(place);
        if !listing.complete {
            roots.not_read.push(place.name().to_owned());
        }
        listing.certificates
    };
    let third_party: Vec<Vec<u8>> = read(Place::WindowsThirdParty)
        .into_iter()
        .filter_map(|certificate| certificate.thumbprint)
        .collect();
    let found: Vec<(Place, Raw)> = Place::LISTED
        .into_iter()
        .flat_map(|place| read(place).into_iter().map(move |raw| (place, raw)))
        .collect();

    let mut own = Vec::new();
    for (place, raw) in found {
        let thumbprint = raw.thumbprint.as_ref();
        // Only in the PC's store, which takes an administrator to write. In any
        // other, the same certificate was put there by someone.
        let shipped = place == Place::Machine
            && thumbprint.is_some_and(|print| SHIPPED_WITH_WINDOWS.contains(&hex(print).as_str()));
        if raw.microsoft == Some(true)
            || shipped
            || thumbprint.is_some_and(|print| third_party.contains(print))
        {
            if thumbprint.is_none_or(|print| !own.contains(print)) {
                own.extend(thumbprint.cloned());
                roots.windows_own += 1;
            }
            continue;
        }
        let thumbprint = thumbprint.map(|print| hex(print));
        let place = place.name().to_owned();
        // Without a thumbprint, two can't be told to be the same.
        let same = roots
            .certificates
            .iter_mut()
            .find(|known| thumbprint.is_some() && known.thumbprint == thumbprint);
        if let Some(known) = same {
            if !known.found.contains(&place) {
                known.found.push(place);
            }
            continue;
        }
        let line = |text: Option<String>| text.and_then(|text| hu_core::plain_line(&text));
        roots.certificates.push(Certificate {
            name: line(raw.name),
            issuer: line(raw.issuer),
            expires: raw.expires.and_then(|at| OffsetDateTime::from_unix_timestamp(at).ok()),
            thumbprint,
            found: vec![place],
        });
    }
    roots.certificates.sort_by_cached_key(|certificate| {
        (certificate.name.as_deref().unwrap_or_default().to_lowercase(), certificate.expires)
    });
    roots
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}
