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
        if raw.microsoft == Some(true)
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
