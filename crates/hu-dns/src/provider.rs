use serde::{Deserialize, Serialize};

use crate::{Adapter, Encrypted, Servers};

/// Where the PC looks names up. All of them are free and need no account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "dns/"))]
pub enum Provider {
    /// A Swiss foundation. Blocks dangerous sites.
    Quad9,
    /// Blocks dangerous sites.
    CloudflareSecurity,
    /// Blocks dangerous sites and adult content.
    CloudflareFamily,
    /// Blocks nothing.
    Cloudflare,
    /// Whatever the network says, which is usually the router.
    Automatic,
}

/// `DNS_DOH_SERVER_SETTINGS_ENABLE`: ask over the encrypted service named in the
/// template.
const ENCRYPT: u64 = 2;
/// `DNS_DOH_SERVER_SETTINGS_FALLBACK_TO_UDP`: if a network blocks it, ask in the
/// open. Without this such a network has no internet at all.
const OR_ELSE_IN_THE_OPEN: u64 = 4;

impl Provider {
    pub const ALL: &[Self] = &[
        Self::Quad9,
        Self::CloudflareSecurity,
        Self::CloudflareFamily,
        Self::Cloudflare,
        Self::Automatic,
    ];

    /// `None` for [`Automatic`](Self::Automatic).
    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::Quad9 => Some("Quad9"),
            Self::CloudflareSecurity => Some("Cloudflare for Families, malware"),
            Self::CloudflareFamily => Some("Cloudflare for Families, malware and adult content"),
            Self::Cloudflare => Some("Cloudflare 1.1.1.1"),
            Self::Automatic => None,
        }
    }

    pub fn blocks_dangerous_sites(self) -> bool {
        matches!(self, Self::Quad9 | Self::CloudflareSecurity | Self::CloudflareFamily)
    }

    fn v4(self) -> &'static [&'static str] {
        match self {
            Self::Quad9 => &["9.9.9.9", "149.112.112.112"],
            Self::CloudflareSecurity => &["1.1.1.2", "1.0.0.2"],
            Self::CloudflareFamily => &["1.1.1.3", "1.0.0.3"],
            Self::Cloudflare => &["1.1.1.1", "1.0.0.1"],
            Self::Automatic => &[],
        }
    }

    fn v6(self) -> &'static [&'static str] {
        match self {
            Self::Quad9 => &["2620:fe::fe", "2620:fe::9"],
            Self::CloudflareSecurity => &["2606:4700:4700::1112", "2606:4700:4700::1002"],
            Self::CloudflareFamily => &["2606:4700:4700::1113", "2606:4700:4700::1003"],
            Self::Cloudflare => &["2606:4700:4700::1111", "2606:4700:4700::1001"],
            Self::Automatic => &[],
        }
    }

    fn template(self) -> &'static str {
        match self {
            Self::Quad9 => "https://dns.quad9.net/dns-query",
            Self::CloudflareSecurity => "https://security.cloudflare-dns.com/dns-query",
            Self::CloudflareFamily => "https://family.cloudflare-dns.com/dns-query",
            Self::Cloudflare => "https://cloudflare-dns.com/dns-query",
            Self::Automatic => "",
        }
    }

    pub(crate) fn settings(self, adapter: &str, encrypt: bool) -> Adapter {
        let servers = |addresses: &[&str]| Servers {
            addresses: addresses.iter().map(|&address| address.to_owned()).collect(),
            encrypted: if encrypt {
                (0..addresses.len() as u32)
                    .map(|server| Encrypted {
                        server,
                        template: self.template().to_owned(),
                        flags: ENCRYPT | OR_ELSE_IN_THE_OPEN,
                    })
                    .collect()
            } else {
                Vec::new()
            },
        };
        Adapter { id: adapter.to_owned(), v4: servers(self.v4()), v6: Some(servers(self.v6())) }
    }

    /// Whether an adapter asks this provider, and only this one. With
    /// `encrypted`, also whether it does so over an encrypted connection.
    pub(crate) fn is_set(self, adapter: &Adapter, encrypted: bool) -> bool {
        let same = |now: &Servers, wanted: &[&str]| {
            now.addresses == wanted && (!encrypted || now.encrypted.len() == wanted.len())
        };
        same(&adapter.v4, self.v4()) && adapter.v6.as_ref().is_none_or(|v6| same(v6, self.v6()))
    }
}
