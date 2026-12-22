use serde::{Deserialize, Serialize};

/// A part of the suite. Each one has a screen in the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub enum Module {
    Scan,
    Protect,
    Clean,
    Passwords,
    Privacy,
    Network,
    Router,
    Family,
    Drive,
}

impl Module {
    pub const ALL: [Module; 9] = [
        Module::Scan,
        Module::Protect,
        Module::Clean,
        Module::Passwords,
        Module::Privacy,
        Module::Network,
        Module::Router,
        Module::Family,
        Module::Drive,
    ];
}

/// One of the six parts of the health score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub enum Area {
    /// Antivirus on and updated, firewall, anything the scanner found.
    Protection,
    /// Windows, apps, browsers, router firmware.
    Updates,
    /// Drives, battery, Windows integrity, free space, crashes, speed.
    Device,
    /// Router settings, open doors, Wi-Fi security, unknown devices.
    Network,
    /// Breached passwords, privacy settings, camera and microphone use, 2FA.
    Privacy,
    /// Last good backup, restore test.
    Backups,
}

impl Area {
    pub const ALL: [Area; 6] = [
        Area::Protection,
        Area::Updates,
        Area::Device,
        Area::Network,
        Area::Privacy,
        Area::Backups,
    ];

    /// Share of the overall score, in percent. The six add up to 100.
    pub const fn weight(self) -> u32 {
        match self {
            Area::Protection => 30,
            Area::Updates => 20,
            Area::Device => 15,
            Area::Network => 15,
            Area::Privacy => 10,
            Area::Backups => 10,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_weights_add_up_to_one_hundred() {
        assert_eq!(Area::ALL.iter().map(|a| a.weight()).sum::<u32>(), 100);
    }
}
