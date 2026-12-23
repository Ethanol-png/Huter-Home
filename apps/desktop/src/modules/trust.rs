//! The support report: a short text that the person can read in full, save and
//! hand to whoever helps them. Hüter sends it nowhere.
//!
//! It is built from a list of what may be in it, never by cleaning up text. A
//! finding gives its id and status and nothing else, so what a check saw, the
//! paths and the names of devices and networks can't get in.

use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};

use hu_core::{Finding, Status};
use hu_ipc::Client;
use hu_sysinfo::about;
use tauri::{AppHandle, Manager, Runtime, State};

use super::drive::dialog;
use super::router::Routers;
use super::{scan, watch};
use crate::checks::Checks;
use crate::jobs::background;

/// The report the screen is showing. Saving writes exactly this.
#[derive(Default)]
pub struct Shown(Mutex<Option<String>>);

impl Shown {
    fn set(&self, report: String) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(report);
    }

    fn get(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Everything about this PC that may be in a report, besides the findings.
struct Facts {
    app: String,
    windows: Option<String>,
    architecture: &'static str,
    rules: Option<String>,
    service: bool,
    watching: Option<bool>,
}

fn report(facts: &Facts, findings: &[Finding]) -> String {
    let unknown = || "unknown".to_owned();
    let watching = match facts.watching {
        Some(true) => "on",
        Some(false) => "off",
        None => "unknown",
    };
    let mut text = format!(
        "Hüter Home support report\n\n\
         Hüter version: {}\n\
         Windows version: {}\n\
         Architecture: {}\n\
         Threat data version: {}\n\
         Service reachable: {}\n\
         Watching: {watching}\n\n\
         Findings\n",
        facts.app,
        facts.windows.clone().unwrap_or_else(unknown),
        facts.architecture,
        facts.rules.clone().unwrap_or_else(unknown),
        if facts.service { "yes" } else { "no" },
    );
    for finding in findings {
        let status = match finding.status {
            Status::Good => "good",
            Status::Info => "info",
            Status::Unknown => "unknown",
            Status::Attention => "attention",
            Status::Urgent => "urgent",
        };
        // Writing into a `String` can't fail.
        let _ = writeln!(text, "{}: {status}", finding.id);
    }
    text
}

/// Runs the same checks as the overview and writes the report. It only reads.
#[tauri::command]
pub async fn support_report<R: Runtime>(
    app: AppHandle<R>,
    checks: State<'_, Checks>,
    shown: State<'_, Shown>,
) -> Result<String, String> {
    let checks = checks.inner().clone();
    let text = background(move || {
        let router = app.state::<Routers>().check();
        let findings = checks.run_with(router.as_slice());
        let facts = Facts {
            app: app.package_info().version.to_string(),
            windows: about::read(&*hu_sysinfo::probe::this_pc())
                .ok()
                .and_then(|about| about.windows_version),
            architecture: std::env::consts::ARCH,
            rules: scan::shipped().ok().map(|bundle| bundle.version.to_string()),
            service: Client.status().is_ok(),
            watching: watch::switched_on(),
        };
        Ok(report(&facts, &findings))
    })
    .await?;
    shown.set(text.clone());
    Ok(text)
}

/// Saves the report that is on the screen, where the person says. `false` if
/// they closed the dialog.
#[tauri::command]
pub async fn support_report_save<R: Runtime>(
    window: tauri::Window<R>,
    shown: State<'_, Shown>,
) -> Result<bool, String> {
    let text = shown.get().ok_or("Make the report first.")?;
    let picked = dialog(&window)
        .set_title("Save the support report")
        .set_file_name("huter-support-report.txt")
        .save_file()
        .await;
    let Some(picked) = picked else { return Ok(false) };
    let path = picked.path().to_path_buf();
    background(move || {
        std::fs::write(path, text).map_err(|error| format!("Hüter can't save it: {error}."))?;
        Ok(true)
    })
    .await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use hu_core::{ActionGroup, Area, Evidence, Fix, Module, Risk, TextRef, UndoSupport};

    use super::*;

    const SECRETS: [&str; 9] = [
        "maria.example",
        r"C:\Users\maria.example\Documents\taxes.pdf",
        "maria@example.org",
        "192.168.1.23",
        "fe80::1ff:fe23:4567:890a",
        "3C:22:FB:12:34:56",
        "The Smiths Wi-Fi",
        "correct horse battery",
        "ABCD-EFGH-IJKL-MNOP",
    ];

    /// A finding with a secret in every place that takes free text.
    fn seeded(id: &str, status: Status, secret: &str) -> Finding {
        let mut finding = Finding::new(
            id,
            Module::Protect,
            Area::Protection,
            status,
            TextRef::new(secret).with(secret, secret),
        )
        .with_evidence(Evidence::new(secret, secret))
        .with_evidence(Evidence::private(secret, secret));
        finding.fix = Some(Fix::new(secret, ActionGroup::Settings, Risk::Low, UndoSupport::Full));
        finding
    }

    #[test]
    fn a_report_has_ids_and_statuses_and_no_free_text() {
        let statuses =
            [Status::Good, Status::Info, Status::Unknown, Status::Attention, Status::Urgent];
        let findings: Vec<Finding> = SECRETS
            .iter()
            .enumerate()
            .map(|(n, secret)| seeded(&format!("checkup.number-{n}"), statuses[n % 5], secret))
            .collect();
        let facts = Facts {
            app: "1.2.3".to_owned(),
            windows: Some("25H2, build 26200.7462".to_owned()),
            architecture: "x86_64",
            rules: Some("7".to_owned()),
            service: false,
            watching: None,
        };
        let text = report(&facts, &findings);
        for secret in SECRETS {
            assert!(!text.contains(secret), "{secret} got in:\n{text}");
        }
        for line in
            ["checkup.number-0: good", "checkup.number-4: urgent", "checkup.number-8: attention"]
        {
            assert!(text.lines().any(|found| found == line), "{line} is missing:\n{text}");
        }
        for line in ["Hüter version: 1.2.3", "Service reachable: no", "Watching: unknown"] {
            assert!(text.lines().any(|found| found == line), "{line} is missing:\n{text}");
        }
    }
}
