//! Microsoft Defender's extra protections.
//!
//! Defender comes with Windows and stays the antivirus of the PC. Some of what
//! it can do is off until someone switches it on. Hüter does that, and can put
//! back what was there before.
//!
//! There is no way to switch a protection off, to weaken one, or to tell Defender
//! to skip a file or folder when it scans. The nearest thing is
//! [`AllowApp`]: it lets one app save files in folders that the ransomware shield
//! guards, and Windows asks an administrator first.

mod actions;
pub mod fake;
mod rule;
mod this_pc;

use std::collections::BTreeMap;
use std::sync::Arc;

use hu_fix::{Actions, Look, Problem};
use serde::{Deserialize, Serialize};

pub use actions::{
    AllowApp, ChangeRule, OfflineScan, Protection, TurnOn, UpdateDefinitions, WhichApp,
    WhichProtection, WhichRule,
};
pub use rule::Rule;
pub use this_pc::this_pc;

/// What Defender is set to. Settings are 0 for off, 1 for on and 2 for "only
/// write it down", unless it says otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    /// Whether it is the antivirus of this PC. If another one is, Defender's
    /// settings do nothing.
    pub in_use: bool,
    pub real_time: bool,
    pub unwanted_apps: u8,
    /// 0 is off. 1 and 2 are on, and Windows 10 and 11 treat them alike.
    pub cloud: u8,
    pub ransomware_shield: u8,
    pub network_protection: u8,
    /// Rules that were set to something, by their id. 6 is "warn".
    pub rules: BTreeMap<String, u8>,
    /// Programs that may change files in folders the ransomware shield guards.
    pub allowed_apps: Vec<String>,
    /// Folders the shield guards on top of Documents, Pictures and so on.
    pub guarded_folders: Vec<String>,
    /// Days since the list of known malware was updated.
    pub definitions_age: u32,
}

/// Defender on one PC. The real one is [`this_pc`], tests use
/// [`fake::Fake`].
pub trait Defender: Send + Sync {
    fn settings(&self) -> Result<Settings, Problem>;
    fn set(&self, protection: Protection, value: u8) -> Result<(), Problem>;
    fn set_rule(&self, id: &str, action: u8) -> Result<(), Problem>;
    /// Back to "nobody has set it".
    fn clear_rule(&self, id: &str) -> Result<(), Problem>;
    fn allow_app(&self, path: &str) -> Result<(), Problem>;
    fn forbid_app(&self, path: &str) -> Result<(), Problem>;
    /// Can take minutes.
    fn update_definitions(&self) -> Result<(), Problem>;
    /// Asks Windows to restart and scan. Returns once Windows has accepted.
    fn offline_scan(&self) -> Result<(), Problem>;
}

/// Everything in this crate, for the service.
pub fn actions(defender: &Arc<dyn Defender>) -> Actions {
    Actions::new()
        .with(TurnOn(Arc::clone(defender)))
        .with(ChangeRule(Arc::clone(defender)))
        .with(AllowApp(Arc::clone(defender)))
        .with(UpdateDefinitions(Arc::clone(defender)))
        .with(OfflineScan::new(Arc::clone(defender)))
        .with_look(Overview(Arc::clone(defender)))
}

/// What the Defender screen shows. Windows only tells an administrator about
/// the rules and apps, so the service looks.
pub struct Overview(pub Arc<dyn Defender>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "defender/"))]
pub struct State {
    pub in_use: bool,
    pub protections: Vec<ProtectionState>,
    pub rules: Vec<RuleState>,
    pub allowed_apps: Vec<String>,
    pub guarded_folders: Vec<String>,
    pub definitions_age: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "defender/"))]
pub struct ProtectionState {
    pub protection: Protection,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "defender/"))]
pub struct RuleState {
    pub rule: Rule,
    pub on: bool,
    /// Fine on nearly every PC. The others can get in the way of some apps.
    pub recommended: bool,
}

impl Look for Overview {
    const NAME: &'static str = "defender.overview";
    type Params = ();
    type Answer = State;

    fn look(&self, (): &()) -> Result<State, Problem> {
        let settings = self.0.settings()?;
        Ok(State {
            in_use: settings.in_use,
            protections: Protection::ALL
                .iter()
                .map(|&protection| ProtectionState {
                    protection,
                    on: protection.is_on(protection.of(&settings)),
                })
                .collect(),
            rules: Rule::ALL
                .iter()
                .map(|&rule| RuleState {
                    rule,
                    on: settings.rules.get(rule.id()) == Some(&1),
                    recommended: rule.is_recommended(),
                })
                .collect(),
            allowed_apps: settings.allowed_apps,
            guarded_folders: settings.guarded_folders,
            definitions_age: settings.definitions_age,
        })
    }
}
