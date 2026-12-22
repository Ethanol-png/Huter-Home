//! Tells whether the Wi-Fi this PC uses is well protected.
//!
//! It asks Windows how the PC joined, not which network that is. So it needs no
//! permission to use the location, which Windows 11 wants for the network's name.

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};

/// How a PC and its Wi-Fi keep others out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// WPA3, with a password or a company account.
    Wpa3,
    /// WPA2 with AES.
    Wpa2,
    /// No password, but every device's data is encrypted ("Enhanced Open").
    EnhancedOpen,
    /// The first WPA, or WPA2 with its old encryption (TKIP).
    OldWpa,
    /// Broken since 2001.
    Wep,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    Wifi(Protection),
    /// By cable, a mobile network, or not at all.
    NotWifi,
}

pub struct WifiCheck<F = fn() -> Option<Connection>>(pub F);

impl Default for WifiCheck {
    fn default() -> Self {
        Self(this_pc)
    }
}

impl<F: Fn() -> Option<Connection> + Send + Sync> Check for WifiCheck<F> {
    fn id(&self) -> &str {
        "network.wifi"
    }

    fn module(&self) -> Module {
        Module::Network
    }

    fn area(&self) -> Area {
        Area::Network
    }

    fn run(&self) -> Finding {
        let finding = |status, text: TextRef| {
            Finding::new(self.id(), self.module(), self.area(), status, text)
        };
        let protection = match (self.0)() {
            None => return finding(Status::Unknown, "network.wifi.unknown".into()),
            Some(Connection::NotWifi) => {
                return finding(Status::Good, "network.wifi.not-used".into());
            }
            Some(Connection::Wifi(protection)) => protection,
        };
        let (status, text, name) = match protection {
            Protection::Wpa3 => (Status::Good, "network.wifi.good", "WPA3"),
            Protection::Wpa2 => (Status::Good, "network.wifi.good", "WPA2"),
            Protection::EnhancedOpen => {
                (Status::Good, "network.wifi.enhanced-open", "Enhanced Open")
            }
            Protection::OldWpa => (Status::Attention, "network.wifi.old", "WPA with TKIP"),
            Protection::Wep => (Status::Attention, "network.wifi.wep", "WEP"),
            Protection::Open => (Status::Attention, "network.wifi.open", "None"),
        };
        finding(status, TextRef::new(text).with("protection", name))
            .with_evidence(Evidence::new("Protection", name))
    }
}

/// What this PC uses right now. `None` if it can't be told.
#[cfg(not(windows))]
pub fn this_pc() -> Option<Connection> {
    None
}

/// What this PC uses right now. `None` if it can't be told.
#[cfg(windows)]
pub fn this_pc() -> Option<Connection> {
    use windows::Networking::Connectivity::{
        NetworkAuthenticationType as Authentication, NetworkEncryptionType as Encryption,
        NetworkInformation,
    };

    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        // Windows returns nothing at all without a connection, which arrives as an
        // error with the code for success.
        return Some(Connection::NotWifi);
    };
    if !profile.IsWlanConnectionProfile().ok()? {
        return Some(Connection::NotWifi);
    }
    let security = profile.NetworkSecuritySettings().ok()?;
    let encryption = security.NetworkEncryptionType().ok()?;
    let old = encryption == Encryption::Tkip;
    let protection = match security.NetworkAuthenticationType().ok()? {
        _ if [Encryption::Wep, Encryption::Wep40, Encryption::Wep104].contains(&encryption) => {
            Protection::Wep
        }
        Authentication::SharedKey80211 => Protection::Wep,
        Authentication::Open80211 if encryption == Encryption::None => Protection::Open,
        Authentication::Wpa | Authentication::WpaPsk | Authentication::WpaNone => {
            Protection::OldWpa
        }
        Authentication::Rsna | Authentication::RsnaPsk if old => Protection::OldWpa,
        Authentication::Rsna | Authentication::RsnaPsk => Protection::Wpa2,
        Authentication::Wpa3 | Authentication::Wpa3Sae | Authentication::Wpa3Enterprise => {
            Protection::Wpa3
        }
        Authentication::Owe => Protection::EnhancedOpen,
        _ => return None,
    };
    Some(Connection::Wifi(protection))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use hu_core::Catalog;

    #[test]
    fn every_outcome_has_the_right_status_and_words() {
        let catalog = Catalog::load("en").unwrap();
        let wifi = |protection| Some(Connection::Wifi(protection));
        for (connection, status, text) in [
            (None, Status::Unknown, "network.wifi.unknown"),
            (Some(Connection::NotWifi), Status::Good, "network.wifi.not-used"),
            (wifi(Protection::Wpa3), Status::Good, "network.wifi.good"),
            (wifi(Protection::Wpa2), Status::Good, "network.wifi.good"),
            (wifi(Protection::EnhancedOpen), Status::Good, "network.wifi.enhanced-open"),
            (wifi(Protection::OldWpa), Status::Attention, "network.wifi.old"),
            (wifi(Protection::Wep), Status::Attention, "network.wifi.wep"),
            (wifi(Protection::Open), Status::Attention, "network.wifi.open"),
        ] {
            let finding = WifiCheck(move || connection).run();
            assert_eq!((finding.status, finding.text.id.as_str()), (status, text));
            assert!(catalog.contains(text), "{text}");
        }
    }

    #[test]
    fn a_pc_that_cannot_be_read_gives_no_made_up_answer() {
        // Prints what a developer's PC says, and never fails for it.
        println!("{:?}", this_pc());
        #[cfg(not(windows))]
        assert_eq!(this_pc(), None);
    }
}
