use std::sync::Arc;

use hu_core::{Needs, Risk};
use hu_fix::{About, Action, Problem, Reach};
use serde::{Deserialize, Serialize};

use crate::{Data, Hive, Place, Windows};

/// Settings of the whole PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Setting {
    /// Windows looks at downloaded programs before they run.
    SmartScreen,
    /// Windows asks before a program changes the system. Needs a restart.
    PermissionPrompts,
    /// The prompt asks every time, on a screen that programs can't draw on.
    StrongPrompts,
    /// Nobody can sign in to this PC from another one.
    RemoteDesktopOff,
    /// Remote Desktop asks for the password before it shows anything.
    RemoteDesktopSignIn,
    /// Windows refuses drivers that are known to be unsafe. Needs a restart.
    DriverBlocklist,
    /// Windows sends Microsoft only the data it has to.
    LessDiagnosticData,
    /// Ends a pause of Windows' updates.
    ResumeUpdates,
}

/// Settings of the signed-in user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MySetting {
    /// Nothing opens by itself from a USB stick.
    AutoPlayOff,
    /// Apps don't get an ID to recognise the person for ads.
    AdvertisingIdOff,
    /// What is copied stays on this PC.
    ClipboardSyncOff,
}

impl Setting {
    pub const ALL: &[Self] = &[
        Self::SmartScreen,
        Self::PermissionPrompts,
        Self::StrongPrompts,
        Self::RemoteDesktopOff,
        Self::RemoteDesktopSignIn,
        Self::DriverBlocklist,
        Self::LessDiagnosticData,
        Self::ResumeUpdates,
    ];
}

impl MySetting {
    pub const ALL: &[Self] = &[Self::AutoPlayOff, Self::AdvertisingIdOff, Self::ClipboardSyncOff];
}

/// One value, when it is fine as it is, and what it becomes if it isn't.
struct Want {
    place: Place,
    is_good: fn(Option<&Data>) -> bool,
    /// `None` removes the value.
    to: Option<Value>,
}

/// [`Data`] that can be written in a table.
enum Value {
    Number(u32),
    Text(&'static str),
}

impl Want {
    fn data(&self) -> Option<Data> {
        Some(match self.to.as_ref()? {
            Value::Number(number) => Data::Number(*number),
            Value::Text(text) => Data::Text((*text).to_owned()),
        })
    }
}

struct Rule {
    done: &'static str,
    risk: Risk,
    restart: bool,
    wants: &'static [Want],
    /// If one of these exists, a policy decides, and changing the setting would
    /// do nothing.
    policies: &'static [Place],
}

const fn pc(key: &'static str, name: &'static str) -> Place {
    Place { hive: Hive::LocalMachine, key, name }
}

const fn mine(key: &'static str, name: &'static str) -> Place {
    Place { hive: Hive::CurrentUser, key, name }
}

fn is_missing(data: Option<&Data>) -> bool {
    data.is_none()
}
fn is_zero(data: Option<&Data>) -> bool {
    data == Some(&Data::Number(0))
}
fn is_one(data: Option<&Data>) -> bool {
    data == Some(&Data::Number(1))
}
/// For settings that are on unless someone switched them off.
fn isnt_zero(data: Option<&Data>) -> bool {
    !is_zero(data)
}

const UAC: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
const TERMINAL: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";
const TERMINAL_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services";
const UPDATE: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";

/// 5 asks for programs that aren't part of Windows, as on a new PC.
const ASK_FOR_PROGRAMS: Want = Want {
    place: pc(UAC, "ConsentPromptBehaviorAdmin"),
    is_good: isnt_zero,
    to: Some(Value::Number(5)),
};
const ASK_ON_SAFE_SCREEN: Want = Want {
    place: pc(UAC, "PromptOnSecureDesktop"),
    is_good: isnt_zero,
    to: Some(Value::Number(1)),
};

const fn pause(name: &'static str) -> Want {
    Want { place: pc(UPDATE, name), is_good: is_missing, to: None }
}

const RULE: Rule = Rule { done: "", risk: Risk::Low, restart: false, wants: &[], policies: &[] };

static SMART_SCREEN: Rule = Rule {
    done: "settings.done.smartscreen",
    wants: &[Want {
        place: pc(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer", "SmartScreenEnabled"),
        is_good: |data| !matches!(data, Some(Data::Text(text)) if text.eq_ignore_ascii_case("off")),
        to: Some(Value::Text("Warn")),
    }],
    policies: &[pc(r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableSmartScreen")],
    ..RULE
};

static PERMISSION_PROMPTS: Rule = Rule {
    done: "settings.done.permission-prompts",
    restart: true,
    wants: &[
        Want { place: pc(UAC, "EnableLUA"), is_good: isnt_zero, to: Some(Value::Number(1)) },
        ASK_FOR_PROGRAMS,
        ASK_ON_SAFE_SCREEN,
    ],
    ..RULE
};

static STRONG_PROMPTS: Rule = Rule {
    done: "settings.done.strong-prompts",
    wants: &[ASK_FOR_PROGRAMS, ASK_ON_SAFE_SCREEN],
    ..RULE
};

static REMOTE_DESKTOP_OFF: Rule = Rule {
    done: "settings.done.remote-desktop-off",
    // Someone may use it to help this person, so it isn't ticked for them.
    risk: Risk::Medium,
    wants: &[Want {
        place: pc(TERMINAL, "fDenyTSConnections"),
        // Windows has it off if the value is missing.
        is_good: isnt_zero,
        to: Some(Value::Number(1)),
    }],
    policies: &[pc(TERMINAL_POLICY, "fDenyTSConnections")],
    ..RULE
};

static REMOTE_DESKTOP_SIGN_IN: Rule = Rule {
    done: "settings.done.remote-desktop-sign-in",
    wants: &[Want {
        place: pc(
            r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp",
            "UserAuthentication",
        ),
        is_good: is_one,
        to: Some(Value::Number(1)),
    }],
    policies: &[pc(TERMINAL_POLICY, "UserAuthentication")],
    ..RULE
};

static DRIVER_BLOCKLIST: Rule = Rule {
    done: "settings.done.driver-blocklist",
    restart: true,
    wants: &[Want {
        place: pc(r"SYSTEM\CurrentControlSet\Control\CI\Config", "VulnerableDriverBlocklistEnable"),
        is_good: is_one,
        to: Some(Value::Number(1)),
    }],
    ..RULE
};

static LESS_DIAGNOSTIC_DATA: Rule = Rule {
    done: "settings.done.diagnostic-data",
    wants: &[Want {
        place: pc(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection",
            "AllowTelemetry",
        ),
        // 1 is "required only". Some editions also know 0, "none".
        is_good: |data| is_zero(data) || is_one(data),
        to: Some(Value::Number(1)),
    }],
    policies: &[pc(r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry")],
    ..RULE
};

static RESUME_UPDATES: Rule = Rule {
    done: "settings.done.resume-updates",
    wants: &[
        pause("PauseUpdatesExpiryTime"),
        pause("PauseUpdatesStartTime"),
        pause("PauseFeatureUpdatesStartTime"),
        pause("PauseFeatureUpdatesEndTime"),
        pause("PauseQualityUpdatesStartTime"),
        pause("PauseQualityUpdatesEndTime"),
    ],
    ..RULE
};

static AUTOPLAY_OFF: Rule = Rule {
    done: "settings.done.autoplay",
    wants: &[Want {
        place: mine(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers",
            "DisableAutoplay",
        ),
        is_good: is_one,
        to: Some(Value::Number(1)),
    }],
    ..RULE
};

static ADVERTISING_ID_OFF: Rule = Rule {
    done: "settings.done.advertising-id",
    wants: &[Want {
        place: mine(r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled"),
        is_good: is_zero,
        to: Some(Value::Number(0)),
    }],
    ..RULE
};

static CLIPBOARD_SYNC_OFF: Rule = Rule {
    done: "settings.done.clipboard-sync",
    wants: &[Want {
        place: mine(r"Software\Microsoft\Clipboard", "EnableCloudClipboard"),
        // Windows has it off if the value is missing.
        is_good: |data| !is_one(data),
        to: Some(Value::Number(0)),
    }],
    ..RULE
};

impl Setting {
    fn rule(self) -> &'static Rule {
        match self {
            Self::SmartScreen => &SMART_SCREEN,
            Self::PermissionPrompts => &PERMISSION_PROMPTS,
            Self::StrongPrompts => &STRONG_PROMPTS,
            Self::RemoteDesktopOff => &REMOTE_DESKTOP_OFF,
            Self::RemoteDesktopSignIn => &REMOTE_DESKTOP_SIGN_IN,
            Self::DriverBlocklist => &DRIVER_BLOCKLIST,
            Self::LessDiagnosticData => &LESS_DIAGNOSTIC_DATA,
            Self::ResumeUpdates => &RESUME_UPDATES,
        }
    }
}

impl MySetting {
    fn rule(self) -> &'static Rule {
        match self {
            Self::AutoPlayOff => &AUTOPLAY_OFF,
            Self::AdvertisingIdOff => &ADVERTISING_ID_OFF,
            Self::ClipboardSyncOff => &CLIPBOARD_SYNC_OFF,
        }
    }
}

/// The values of a setting, in the order of its table.
type Values = Vec<Option<Data>>;

impl Rule {
    fn about(&self) -> About {
        About {
            risk: self.risk,
            needs: Needs { restart: self.restart, ..Needs::default() },
            ..About::protective(self.done)
        }
    }

    fn read(&self, pc: &dyn Windows) -> Result<Values, Problem> {
        for policy in self.policies {
            if pc.value(*policy)?.is_some() {
                return Err(Problem::Managed);
            }
        }
        self.wants.iter().map(|want| pc.value(want.place)).collect()
    }

    fn is_done(&self, now: &Values) -> bool {
        self.wants.iter().zip(now).all(|(want, data)| (want.is_good)(data.as_ref()))
    }

    fn apply(&self, pc: &dyn Windows, before: &Values) -> Result<(), Problem> {
        for (want, data) in self.wants.iter().zip(before) {
            if !(want.is_good)(data.as_ref()) {
                pc.set_value(want.place, want.data().as_ref())?;
            }
        }
        Ok(())
    }

    fn restore(&self, pc: &dyn Windows, before: &Values) -> Result<(), Problem> {
        if before.len() != self.wants.len() {
            return Err(Problem::failed("the saved state belongs to another version"));
        }
        for (want, data) in self.wants.iter().zip(before) {
            if pc.value(want.place)? != *data {
                pc.set_value(want.place, data.as_ref())?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichSetting {
    pub setting: Setting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichMine {
    pub setting: MySetting,
}

/// Switches one of the PC's settings to its safe side.
pub struct ChangeSetting(pub Arc<dyn Windows>);

/// The same for a setting of the signed-in user.
pub struct ChangeMySetting(pub Arc<dyn Windows>);

macro_rules! change {
    ($action:ident, $params:ident, $name:literal, $reach:ident) => {
        impl Action for $action {
            const NAME: &'static str = $name;
            const REACH: Reach = Reach::$reach;
            type Params = $params;
            type State = Values;

            fn about(&self, params: &$params) -> Result<About, Problem> {
                Ok(params.setting.rule().about())
            }
            fn read(&self, params: &$params) -> Result<Values, Problem> {
                params.setting.rule().read(&*self.0)
            }
            fn is_done(&self, params: &$params, now: &Values) -> bool {
                params.setting.rule().is_done(now)
            }
            fn apply(&self, params: &$params, before: &Values) -> Result<(), Problem> {
                params.setting.rule().apply(&*self.0, before)
            }
            fn restore(&self, params: &$params, before: &Values) -> Result<(), Problem> {
                params.setting.rule().restore(&*self.0, before)
            }
        }
    };
}

change!(ChangeSetting, WhichSetting, "windows.safe-setting", Pc);
change!(ChangeMySetting, WhichMine, "user.safe-setting", User);
