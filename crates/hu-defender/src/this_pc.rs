use std::sync::Arc;

#[cfg(windows)]
use windows::ThisPc;

use crate::Defender;

/// Defender on this PC. Everything is unsupported outside Windows.
pub fn this_pc() -> Arc<dyn Defender> {
    Arc::new(ThisPc)
}

/// Defender's settings are objects in WMI, Windows' management interface.
#[cfg(windows)]
mod windows {
    use std::collections::{BTreeMap, HashMap};
    use std::time::Duration;

    use hu_fix::Problem;
    use wmi::{Variant, WMIConnection, WMIError};

    use crate::{Defender, Protection, Settings};

    const NAMESPACE: &str = r"ROOT\Microsoft\Windows\Defender";
    const PREFERENCE: &str = "MSFT_MpPreference";
    const RULE_IDS: &str = "AttackSurfaceReductionRules_Ids";
    const RULE_ACTIONS: &str = "AttackSurfaceReductionRules_Actions";
    const ALLOWED_APPS: &str = "ControlledFolderAccessAllowedApplications";

    pub struct ThisPc;

    type Row = HashMap<String, Variant>;

    impl Defender for ThisPc {
        fn settings(&self) -> Result<Settings, Problem> {
            let status = one("SELECT * FROM MSFT_MpComputerStatus")?;
            let now = one("SELECT * FROM MSFT_MpPreference")?;
            let rules = texts(&now, RULE_IDS)
                .into_iter()
                .map(|id| id.to_ascii_lowercase())
                .zip(numbers(&now, RULE_ACTIONS))
                .collect::<BTreeMap<_, _>>();
            Ok(Settings {
                in_use: flag(&status, "AntivirusEnabled")?,
                real_time: flag(&status, "RealTimeProtectionEnabled")?,
                unwanted_apps: number(&now, "PUAProtection")?,
                cloud: number(&now, "MAPSReporting")?,
                ransomware_shield: number(&now, "EnableControlledFolderAccess")?,
                network_protection: number(&now, "EnableNetworkProtection")?,
                rules,
                allowed_apps: texts(&now, ALLOWED_APPS),
                guarded_folders: texts(&now, "ControlledFolderAccessProtectedFolders"),
                definitions_age: number(&status, "AntivirusSignatureAge")?,
            })
        }

        fn set(&self, protection: Protection, value: u8) -> Result<(), Problem> {
            let (name, value) = match protection {
                Protection::RealTime => ("DisableRealtimeMonitoring", Variant::Bool(value == 0)),
                Protection::Cloud => ("MAPSReporting", Variant::UI1(value)),
                Protection::UnwantedApps => ("PUAProtection", Variant::UI1(value)),
                Protection::NetworkProtection => ("EnableNetworkProtection", Variant::UI1(value)),
                Protection::RansomwareShield => {
                    ("EnableControlledFolderAccess", Variant::UI1(value))
                }
            };
            call(PREFERENCE, "Set", vec![(name, value)])?;
            if protection == Protection::RealTime {
                // Defender takes a few seconds to start watching.
                for _ in 0..20 {
                    if self.settings()?.real_time {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
            Ok(())
        }

        fn set_rule(&self, id: &str, action: u8) -> Result<(), Problem> {
            let ids = Variant::Array(vec![Variant::String(id.to_owned())]);
            let actions = Variant::Array(vec![Variant::UI1(action)]);
            call(PREFERENCE, "Add", vec![(RULE_IDS, ids), (RULE_ACTIONS, actions)])
        }

        fn clear_rule(&self, id: &str) -> Result<(), Problem> {
            let ids = Variant::Array(vec![Variant::String(id.to_owned())]);
            call(PREFERENCE, "Remove", vec![(RULE_IDS, ids)])
        }

        fn allow_app(&self, path: &str) -> Result<(), Problem> {
            let paths = Variant::Array(vec![Variant::String(path.to_owned())]);
            call(PREFERENCE, "Add", vec![(ALLOWED_APPS, paths)])
        }

        fn forbid_app(&self, path: &str) -> Result<(), Problem> {
            let paths = Variant::Array(vec![Variant::String(path.to_owned())]);
            call(PREFERENCE, "Remove", vec![(ALLOWED_APPS, paths)])
        }

        fn update_definitions(&self) -> Result<(), Problem> {
            call("MSFT_MpSignature", "Update", vec![])
        }

        fn offline_scan(&self) -> Result<(), Problem> {
            call("MSFT_MpWDOScan", "Start", vec![])
        }
    }

    fn connect() -> Result<WMIConnection, Problem> {
        WMIConnection::with_namespace_path(NAMESPACE).map_err(problem)
    }

    /// Reads the one object a query names.
    ///
    /// While Defender is busy it answers reads with Windows' "generic failure",
    /// sometimes for a few seconds. A read changes nothing, so it is asked again,
    /// waiting longer each time, for about 15 seconds before giving up.
    fn one(query: &str) -> Result<Row, Problem> {
        const GENERIC_FAILURE: i32 = 0x8004_1001_u32 as i32;
        let ask = || -> Result<Vec<Row>, WMIError> {
            WMIConnection::with_namespace_path(NAMESPACE)?.raw_query(query)
        };
        let mut answer = ask();
        for seconds in [1, 2, 4, 8] {
            if !matches!(answer, Err(WMIError::HResultError { hres: GENERIC_FAILURE })) {
                break;
            }
            std::thread::sleep(Duration::from_secs(seconds));
            answer = ask();
        }
        let rows = answer.map_err(problem)?;
        rows.into_iter().next().ok_or_else(|| Problem::failed("Defender gave no answer"))
    }

    /// Calls a method that belongs to a class, not to one of its objects.
    fn call(class: &str, method: &str, parameters: Vec<(&str, Variant)>) -> Result<(), Problem> {
        let wmi = connect()?;
        // A method that takes nothing has no description of its input. A method
        // that doesn't exist is an error.
        let signature =
            wmi.get_object(class).and_then(|class| class.get_method(method)).map_err(problem)?;
        let input = match signature {
            Some(signature) => {
                let input = signature.spawn_instance().map_err(problem)?;
                for (name, value) in parameters {
                    input.put_property(name, value).map_err(problem)?;
                }
                Some(input)
            }
            None if parameters.is_empty() => None,
            None => return Err(Problem::Unsupported),
        };
        let output = wmi.exec_method(class, method, input.as_ref()).map_err(problem)?;
        let result = output.and_then(|output| output.get_property("ReturnValue").ok());
        match result.as_ref().and_then(whole) {
            None | Some(0) => Ok(()),
            Some(code) => Err(Problem::failed(format!("Defender answered with {code:#x}"))),
        }
    }

    fn flag(row: &Row, name: &str) -> Result<bool, Problem> {
        match row.get(name) {
            Some(Variant::Bool(flag)) => Ok(*flag),
            _ => Err(silent(name)),
        }
    }

    fn number<T: TryFrom<i64>>(row: &Row, name: &str) -> Result<T, Problem> {
        row.get(name)
            .and_then(whole)
            .and_then(|number| T::try_from(number).ok())
            .ok_or_else(|| silent(name))
    }

    fn whole(value: &Variant) -> Option<i64> {
        match value {
            Variant::UI1(number) => Some((*number).into()),
            Variant::UI2(number) => Some((*number).into()),
            Variant::UI4(number) => Some((*number).into()),
            Variant::I4(number) => Some((*number).into()),
            _ => None,
        }
    }

    fn silent(name: &str) -> Problem {
        Problem::failed(format!("Defender didn't say {name}"))
    }

    fn list<'a>(row: &'a Row, name: &str) -> &'a [Variant] {
        match row.get(name) {
            Some(Variant::Array(values)) => values,
            _ => &[],
        }
    }

    fn numbers(row: &Row, name: &str) -> Vec<u8> {
        list(row, name)
            .iter()
            .filter_map(|value| whole(value).and_then(|number| u8::try_from(number).ok()))
            .collect()
    }

    fn texts(row: &Row, name: &str) -> Vec<String> {
        list(row, name)
            .iter()
            .filter_map(|value| match value {
                Variant::String(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn problem(error: WMIError) -> Problem {
        const INVALID_NAMESPACE: i32 = 0x8004_100E_u32 as i32;
        const INVALID_CLASS: i32 = 0x8004_1010_u32 as i32;
        match error {
            WMIError::HResultError { hres: INVALID_NAMESPACE | INVALID_CLASS } => {
                Problem::Unsupported
            }
            other => Problem::failed(other),
        }
    }
}

#[cfg(not(windows))]
struct ThisPc;

#[cfg(not(windows))]
impl Defender for ThisPc {
    fn settings(&self) -> Result<crate::Settings, hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn set(&self, _: crate::Protection, _: u8) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn set_rule(&self, _: &str, _: u8) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn clear_rule(&self, _: &str) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn allow_app(&self, _: &str) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn forbid_app(&self, _: &str) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn update_definitions(&self) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn offline_scan(&self) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
}
