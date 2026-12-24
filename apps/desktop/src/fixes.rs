//! Which change fixes which finding, and who makes it.
//!
//! The checks only read and know nothing of changes. This is where the two meet.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use hu_app_updates::{Recent, UpdateApp};
use hu_core::{Finding, Fix, UndoRecord};
use hu_fix::{Actions, Applied, Engine, Journal, Problem, Reach, Tell};
use hu_ipc::Client;
use serde_json::{Value, json};

use crate::{autostart, folders};

/// A finding's text, the action that puts it right, and the action's one
/// parameter, if it has one.
type Row = (&'static str, &'static str, Option<(&'static str, &'static str)>);

const SETTING: &str = "windows.safe-setting";
const MY_SETTING: &str = "user.safe-setting";
const DEFENDER: &str = "defender.turn-on";

const FIXES: &[Row] = &[
    ("checkup.advertising-id.on", MY_SETTING, Some(("setting", "advertising-id-off"))),
    ("checkup.antivirus.off", DEFENDER, Some(("protection", "real-time"))),
    ("checkup.antivirus.paused", DEFENDER, Some(("protection", "real-time"))),
    ("checkup.autoplay.on", MY_SETTING, Some(("setting", "auto-play-off"))),
    ("checkup.clipboard-sync.on", MY_SETTING, Some(("setting", "clipboard-sync-off"))),
    ("checkup.cloud-protection.off", DEFENDER, Some(("protection", "cloud"))),
    ("checkup.diagnostic-data.not-set", SETTING, Some(("setting", "less-diagnostic-data"))),
    ("checkup.diagnostic-data.optional", SETTING, Some(("setting", "less-diagnostic-data"))),
    ("checkup.driver-blocklist.off", SETTING, Some(("setting", "driver-blocklist"))),
    ("checkup.firewall.off", "firewall.turn-on", None),
    ("checkup.network-protection.off", DEFENDER, Some(("protection", "network-protection"))),
    ("checkup.ransomware-shield.off", DEFENDER, Some(("protection", "ransomware-shield"))),
    ("checkup.remote-desktop.on", SETTING, Some(("setting", "remote-desktop-off"))),
    ("checkup.remote-desktop.weak", SETTING, Some(("setting", "remote-desktop-sign-in"))),
    ("checkup.smartscreen.off", SETTING, Some(("setting", "smart-screen"))),
    ("checkup.smb1.on", "windows.old-sharing-off", None),
    ("checkup.uac.off", SETTING, Some(("setting", "permission-prompts"))),
    ("checkup.uac.silent", SETTING, Some(("setting", "strong-prompts"))),
    ("checkup.uac.weak", SETTING, Some(("setting", "strong-prompts"))),
    ("checkup.unwanted-apps.off", DEFENDER, Some(("protection", "unwanted-apps"))),
    ("checkup.virus-definitions.never", "defender.update-definitions", None),
    ("checkup.virus-definitions.old", "defender.update-definitions", None),
    ("checkup.windows-update.off", "windows-update.turn-on", None),
    ("checkup.windows-update.paused", SETTING, Some(("setting", "resume-updates"))),
    ("scan.browser-hijack.found", "hijack.remove-pc", None),
    ("scan.browser-hijack.proxy", "hijack.turn-off-proxy", None),
];

/// Findings that tell the person what to do, because Hüter can't or shouldn't.
/// A test makes sure that every finding with advice is here or in [`FIXES`].
pub const NEEDS_YOU: &[&str] = &[
    "checkup.activity-history.not-set", // Windows doesn't say what was chosen.
    "checkup.antivirus.other-old",      // Another maker's antivirus.
    "checkup.antivirus.unknown",
    "checkup.app-permissions.count",
    "checkup.drive-encryption.off", // The recovery key has to be saved first.
    "checkup.drive-encryption.suspended",
    "checkup.drive-encryption.waiting",
    "checkup.exploit-protection.off", // It may be off for one old app.
    "checkup.memory-integrity.not-running",
    "checkup.memory-integrity.off", // Windows checks the drivers first.
    "checkup.safe-browsing.off",    // Browsers guard this setting themselves.
    "checkup.secure-boot-certificates.old",
    "checkup.secure-boot.off",       // Only the PC's firmware can.
    "checkup.tamper-protection.off", // Windows lets no app do it.
    "checkup.windows-update.never",
    "checkup.windows-update.old",
    "checkup.windows-update.restart",
    "checkup.windows-version.ended",
    "checkup.windows-version.ending",
    "checkup.windows-version.windows-10",
];

/// The action for a finding's text, with its parameters.
pub fn fix_for(text: &str) -> Option<(&'static str, Value)> {
    let (_, action, parameter) = FIXES.iter().find(|(id, ..)| *id == text)?;
    Some((action, parameter.map_or(Value::Null, |(name, value)| json!({ name: value }))))
}

/// Everything the app can change, on its own or through the service.
fn everything() -> &'static Actions {
    static ACTIONS: OnceLock<Actions> = OnceLock::new();
    ACTIONS.get_or_init(|| hueterd::actions().and(own_actions()))
}

/// Newer versions of the installed apps. One list for every screen.
pub fn app_updates() -> Arc<Recent> {
    static RECENT: OnceLock<Arc<Recent>> = OnceLock::new();
    Arc::clone(RECENT.get_or_init(|| Arc::new(Recent::new(hu_app_updates::this_pc()))))
}

/// What the app does itself: the person's own settings and apps.
fn own_actions() -> Actions {
    let windows = hu_settings::this_pc();
    hu_settings::actions(&windows)
        .and(autostart::actions(&windows))
        .and(hu_hijack::actions(&hu_hijack::store::this_pc()))
        .with(UpdateApp(app_updates()))
        .only(Reach::User)
}

/// What an action would do for these parameters, or nothing if it can't.
pub fn offer(action: &str, params: &Value) -> Option<Fix> {
    everything().offer(action, params).ok()
}

/// Puts the offer of a fix on each finding that has one.
pub fn attach(findings: Vec<Finding>) -> Vec<Finding> {
    findings
        .into_iter()
        .map(|finding| {
            let offer =
                fix_for(&finding.text.id).and_then(|(action, params)| offer(action, &params));
            match offer {
                Some(fix) => finding.with_fix(fix),
                None => finding,
            }
        })
        .collect()
}

/// The engine for the person's own settings. Their undo history is in the app's
/// folder, and the service has its own.
fn own() -> Result<&'static Engine, Problem> {
    static ENGINE: OnceLock<Result<Engine, Problem>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            let folder = folders::data().ok_or(Problem::Unsupported)?;
            open(&folder.join("undo"), own_actions())
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Puts several changes back, with one question for all that the service made.
/// Says how many are back.
pub fn undo_all(changes: Vec<String>) -> usize {
    let own = own().ok();
    let (mine, theirs): (Vec<_>, Vec<_>) =
        changes.into_iter().partition(|id| own.is_some_and(|own| own.entry(id).is_ok()));
    let mut back = match own {
        Some(own) => mine.iter().filter(|id| own.undo(id, false).is_ok()).count(),
        None => 0,
    };
    if !theirs.is_empty()
        && let Ok(answers) = Client.undo_many(theirs, false)
    {
        back += answers.iter().filter(|answer| answer.is_ok()).count();
    }
    back
}

/// The engine whose undo history is in `folder`. A PC that has just got Hüter
/// doesn't have the folder yet.
fn open(folder: &Path, actions: Actions) -> Result<Engine, Problem> {
    std::fs::create_dir_all(folder).map_err(Problem::failed)?;
    let engine = Engine::new(actions, Journal::open(folder).map_err(Problem::failed)?);
    // A change that can't be sorted out now is still in the history.
    let _ = engine.recover();
    Ok(engine)
}

/// Makes a change, here or in the service. `None` means there was nothing to do.
pub fn apply(
    action: &str,
    params: &Value,
    finding: &str,
    tell: Tell<'_>,
) -> Result<Option<UndoRecord>, Problem> {
    let is_own = own_actions().names().any(|name| name == action);
    if !is_own {
        return Client.apply_telling(action, params.clone(), finding, tell);
    }
    Ok(match own()?.apply_telling(action, params, finding, tell)? {
        Applied::Changed(record) => Some(*record),
        Applied::AlreadyDone => None,
    })
}

/// The changes made here and by the service. The second part is a problem that
/// kept some of them from being read.
pub fn history() -> (Vec<UndoRecord>, Option<Problem>) {
    let mut problem = None;
    let mut all = Vec::new();
    for list in [own().and_then(Engine::history), Client.history()] {
        match list {
            Ok(list) => all.extend(list),
            Err(error) => problem = Some(error),
        }
    }
    (all, problem)
}

/// Puts a change back. `anyway` also replaces a newer choice.
pub fn undo(change: &str, anyway: bool) -> Result<UndoRecord, Problem> {
    // The service keeps its own history, so trouble with this one doesn't stop it.
    match own() {
        Ok(own) if own.entry(change).is_ok() => own.undo(change, anyway),
        _ => Client.undo(change, anyway),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_own_history_starts_on_a_pc_that_has_none() {
        let folder = tempfile::tempdir().unwrap();
        let engine = open(&folder.path().join("app").join("undo"), Actions::new()).unwrap();
        assert!(engine.history().unwrap().is_empty());
    }

    /// The way a person's click goes, on a PC where Hüter was just installed. The
    /// installer test runs it: see `tests/windows/smoke.ps1`.
    #[cfg(windows)]
    #[test]
    #[ignore = "changes a setting of this PC, and needs the installed service"]
    fn a_change_made_by_the_installed_service_can_be_undone() {
        use hu_settings::{Data, Hive, Place, Windows, this_pc};

        /// Puts the values back when the test ends, also if it fails.
        struct PutBack(Arc<dyn Windows>, [(Place, Option<Data>); 2]);

        impl Drop for PutBack {
            fn drop(&mut self) {
                for (place, data) in &self.1 {
                    self.0.set_value(*place, data.as_ref()).unwrap();
                }
            }
        }

        let value = |key| Place { hive: Hive::LocalMachine, key, name: "AllowTelemetry" };
        let policy = value(r"SOFTWARE\Policies\Microsoft\Windows\DataCollection");
        let chosen = value(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection");
        let pc = this_pc();
        let before = [policy, chosen].map(|place| (place, pc.value(place).unwrap()));
        let _put_back = PutBack(pc.clone(), before);
        // GitHub's machines have this policy, so Hüter would leave the setting
        // to it. And there has to be something to change.
        pc.set_value(policy, None).unwrap();
        pc.set_value(chosen, Some(&Data::Number(3))).unwrap();

        // As on a new PC: the app has never written a change of its own.
        let _ = std::fs::remove_dir_all(folders::data().unwrap().join("undo"));
        let change = || {
            let params = json!({ "setting": "less-diagnostic-data" });
            apply("windows.safe-setting", &params, "", &|_| ())
                .unwrap()
                .expect("the setting is not on yet")
        };
        let put_back = |id: &str| {
            let undone = undo(id, false).unwrap();
            assert!(matches!(undone.undo, hu_core::UndoState::Undone { .. }));
        };

        let first = change();
        let (listed, problem) = history();
        assert_eq!(problem, None);
        assert!(listed.iter().any(|record| record.id == first.id));
        put_back(&first.id);
        // It really is off again, or there would be nothing to do now.
        put_back(&change().id);
    }
}
