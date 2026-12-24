use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hu_core::{Risk, TextRef, UndoSupport};
use hu_fix::{About, Action, Approval, Problem, Reach};
use serde::{Deserialize, Serialize};

use crate::{Defender, Rule, Settings};

const OFF: u8 = 0;
const ON: u8 = 1;

/// Defender's settings, fresh, if it is the antivirus of this PC.
fn read(defender: &dyn Defender) -> Result<Settings, Problem> {
    let settings = defender.settings()?;
    if settings.in_use { Ok(settings) } else { Err(Problem::Unsupported) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "defender/"))]
pub enum Protection {
    /// Files are checked as they are opened.
    RealTime,
    /// Defender may ask Microsoft about files it has never seen.
    Cloud,
    /// Adware and apps that bring others along are blocked too.
    UnwantedApps,
    /// Known bad sites are blocked in every app, not only in the browser.
    NetworkProtection,
    /// Only trusted apps may change files in Documents, Pictures and so on.
    RansomwareShield,
}

impl Protection {
    pub const ALL: &[Self] = &[
        Self::RealTime,
        Self::Cloud,
        Self::UnwantedApps,
        Self::NetworkProtection,
        Self::RansomwareShield,
    ];

    pub(crate) fn of(self, settings: &Settings) -> u8 {
        match self {
            Self::RealTime => settings.real_time.into(),
            Self::Cloud => settings.cloud,
            Self::UnwantedApps => settings.unwanted_apps,
            Self::NetworkProtection => settings.network_protection,
            Self::RansomwareShield => settings.ransomware_shield,
        }
    }

    pub(crate) fn is_on(self, value: u8) -> bool {
        match self {
            // 1 shares basic data and 2 a little more. Both are on.
            Self::Cloud => value != OFF,
            _ => value == ON,
        }
    }

    fn done(self) -> &'static str {
        match self {
            Self::RealTime => "defender.done.real-time",
            Self::Cloud => "defender.done.cloud",
            Self::UnwantedApps => "defender.done.unwanted-apps",
            Self::NetworkProtection => "defender.done.network-protection",
            Self::RansomwareShield => "defender.done.ransomware-shield",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichProtection {
    pub protection: Protection,
}

/// Switches one of Defender's protections on.
pub struct TurnOn(pub Arc<dyn Defender>);

impl Action for TurnOn {
    const NAME: &'static str = "defender.turn-on";
    const REACH: Reach = Reach::Pc;
    type Params = WhichProtection;
    type State = u8;

    fn about(&self, params: &WhichProtection) -> Result<About, Problem> {
        let about = About::protective(params.protection.done());
        Ok(match params.protection {
            // Hüter never switches the antivirus off, not even to undo.
            Protection::RealTime => About { undo: UndoSupport::None, ..about },
            // It stops apps it doesn't know from saving in Documents.
            Protection::RansomwareShield => About { risk: Risk::Medium, ..about },
            _ => about,
        })
    }

    fn read(&self, params: &WhichProtection) -> Result<u8, Problem> {
        Ok(params.protection.of(&read(&*self.0)?))
    }

    fn is_done(&self, params: &WhichProtection, now: &u8) -> bool {
        params.protection.is_on(*now)
    }

    fn apply(&self, params: &WhichProtection, _: &u8) -> Result<(), Problem> {
        self.0.set(params.protection, ON)
    }

    fn restore(&self, params: &WhichProtection, before: &u8) -> Result<(), Problem> {
        match params.protection {
            Protection::RealTime => Err(Problem::TooLate),
            protection => self.0.set(protection, *before),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichRule {
    pub rule: Rule,
}

/// Switches one of Defender's rules on.
pub struct ChangeRule(pub Arc<dyn Defender>);

impl Action for ChangeRule {
    const NAME: &'static str = "defender.rule";
    const REACH: Reach = Reach::Pc;
    type Params = WhichRule;
    /// `None` if nobody has set the rule.
    type State = Option<u8>;

    fn about(&self, params: &WhichRule) -> Result<About, Problem> {
        let name = serde_json::to_value(params.rule).map_err(Problem::failed)?;
        let id = format!("defender.done.rule.{}", name.as_str().unwrap_or_default());
        let risk = if params.rule.is_recommended() { Risk::Low } else { Risk::Medium };
        Ok(About { risk, ..About::protective(id.as_str()) })
    }

    fn read(&self, params: &WhichRule) -> Result<Option<u8>, Problem> {
        Ok(read(&*self.0)?.rules.get(params.rule.id()).copied())
    }

    fn is_done(&self, _: &WhichRule, now: &Option<u8>) -> bool {
        *now == Some(ON)
    }

    fn apply(&self, params: &WhichRule, _: &Option<u8>) -> Result<(), Problem> {
        self.0.set_rule(params.rule.id(), ON)
    }

    fn restore(&self, params: &WhichRule, before: &Option<u8>) -> Result<(), Problem> {
        match before {
            Some(action) => self.0.set_rule(params.rule.id(), *action),
            None => self.0.clear_rule(params.rule.id()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichApp {
    /// The full path of a program on this PC.
    pub path: String,
}

/// Lets one app through the ransomware shield. It is still scanned like any
/// other.
pub struct AllowApp(pub Arc<dyn Defender>);

impl Action for AllowApp {
    const NAME: &'static str = "defender.allow-app";
    const REACH: Reach = Reach::Pc;
    type Params = WhichApp;
    /// Whether it is on the list.
    type State = bool;

    fn about(&self, params: &WhichApp) -> Result<About, Problem> {
        let name = program_name(&params.path)
            .ok_or_else(|| Problem::bad_request("that isn't the full path of a program"))?;
        Ok(About {
            risk: Risk::Medium,
            approval: Approval::Always,
            ..About::protective(TextRef::new("defender.done.allow-app").with("app", name))
        })
    }

    fn read(&self, params: &WhichApp) -> Result<bool, Problem> {
        let settings = read(&*self.0)?;
        Ok(settings.allowed_apps.iter().any(|app| app.eq_ignore_ascii_case(&params.path)))
    }

    fn is_done(&self, _: &WhichApp, now: &bool) -> bool {
        *now
    }

    fn apply(&self, params: &WhichApp, _: &bool) -> Result<(), Problem> {
        self.0.allow_app(&params.path)
    }

    fn restore(&self, params: &WhichApp, before: &bool) -> Result<(), Problem> {
        if *before { self.0.allow_app(&params.path) } else { self.0.forbid_app(&params.path) }
    }
}

/// The file name of `C:\folder\program.exe`. `None` for anything else: a folder,
/// a pattern or a network path would let far more through than one program.
fn program_name(path: &str) -> Option<&str> {
    let (drive, rest) = path.split_at_checked(3)?;
    let is_drive =
        matches!(drive.as_bytes(), [letter, b':', b'\\'] if letter.is_ascii_alphabetic());
    let is_plain = path.len() <= 260
        && !rest.contains(|c: char| c.is_control() || r#"<>:"/|?*%"#.contains(c))
        && rest.split('\\').all(|part| !part.is_empty() && part != "." && part != "..");
    let name = rest.rsplit('\\').next()?;
    let is_program = name.len() > 4
        && name.get(name.len() - 4..).is_some_and(|end| end.eq_ignore_ascii_case(".exe"));
    (is_drive && is_plain && is_program).then_some(name)
}

/// Windows says only a number when this fails, such as when the PC is offline.
const NOT_FETCHED: &str = "Microsoft Defender couldn't get the newest list of known malware. \
     Check that this PC is connected to the internet, then try again. Until then Defender keeps \
     using the list it has.";

/// Gets the newest list of known malware from Microsoft.
pub struct UpdateDefinitions(pub Arc<dyn Defender>);

impl Action for UpdateDefinitions {
    const NAME: &'static str = "defender.update-definitions";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    /// Its age in days.
    type State = u32;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About {
            group: hu_core::ActionGroup::Updates,
            undo: UndoSupport::None,
            approval: Approval::Never,
            ..About::protective("defender.done.definitions")
        })
    }

    fn read(&self, (): &()) -> Result<u32, Problem> {
        Ok(read(&*self.0)?.definitions_age)
    }

    fn is_done(&self, (): &(), age: &u32) -> bool {
        *age == 0
    }

    fn apply(&self, (): &(), _: &u32) -> Result<(), Problem> {
        self.0.update_definitions().map_err(|problem| match problem {
            Problem::Failed { .. } => Problem::failed(NOT_FETCHED),
            other => other,
        })
    }

    fn restore(&self, (): &(), _: &u32) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }
}

/// Asks Defender to restart the PC and scan before Windows is fully running.
pub struct OfflineScan {
    defender: Arc<dyn Defender>,
    /// Set when Windows accepts the request, and cleared by the look that follows.
    accepted: AtomicBool,
}

impl OfflineScan {
    pub fn new(defender: Arc<dyn Defender>) -> Self {
        Self { defender, accepted: AtomicBool::new(false) }
    }
}

impl Action for OfflineScan {
    const NAME: &'static str = "defender.offline-scan";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    /// Whether Windows has just accepted the request. That is all Hüter can know:
    /// the PC restarts, and the result shows in Windows Security.
    type State = bool;

    fn about(&self, (): &()) -> Result<About, Problem> {
        // It restarts the PC, so it is asked about every time.
        Ok(About {
            risk: Risk::Medium,
            undo: UndoSupport::None,
            approval: Approval::Always,
            ..About::protective("defender.done.offline-scan")
        })
    }

    fn read(&self, (): &()) -> Result<bool, Problem> {
        read(&*self.defender)?;
        Ok(self.accepted.swap(false, Ordering::SeqCst))
    }

    fn is_done(&self, (): &(), accepted: &bool) -> bool {
        *accepted
    }

    fn apply(&self, (): &(), _: &bool) -> Result<(), Problem> {
        self.defender.offline_scan()?;
        self.accepted.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn restore(&self, (): &(), _: &bool) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }
}

#[cfg(test)]
mod tests {
    use super::program_name;

    #[test]
    fn only_one_program_is_let_through() {
        assert_eq!(program_name(r"C:\Program Files\App\app.exe"), Some("app.exe"));
        assert_eq!(program_name(r"d:\Größe\Ä.EXE"), Some("Ä.EXE"));
        for path in [
            "",
            "app.exe",
            r"C:\",
            r"C:\Windows",
            r"C:\.exe",
            r"C:\*.exe",
            r"C:\a\..\app.exe",
            r"C:\a\\app.exe",
            r"C:\a/app.exe",
            r"C:\%TEMP%\app.exe",
            r"C:\a\app.exe:stream.exe",
            r"\\server\share\app.exe",
            r"\\?\C:\app.exe",
            "C:\\a\napp.exe",
            "é",
        ] {
            assert_eq!(program_name(path), None, "{path}");
        }
    }
}
