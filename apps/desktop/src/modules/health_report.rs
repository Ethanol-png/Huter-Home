//! The health report: how this PC is doing, in plain words, as one web page the
//! person can read in full, save and print. Hüter sends it nowhere, makes it
//! only when asked and never reminds anyone of it.
//!
//! It is built once. The screen shows that structure, and saving writes the page
//! made from the same structure. Every finding is redacted first, evidence is
//! never used, and every value is escaped on its way into the page.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use hu_backup::record::Record;
use hu_core::{Area, Catalog, Finding, Overview, Status, Verdict};
use hu_watch::{Event, Journal, journal};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};
use time::{Duration, OffsetDateTime};

use super::backup::Backups;
use super::drive::dialog;
use super::router::Routers;
use super::{scan, undo};
use crate::checks::Checks;
use crate::folders::{self, Scanning};
use crate::jobs::background;

/// How far back changes and events are counted.
const DAYS: i64 = 30;
const NOT_CHECKED: &str = "not checked";
const WARNING: &str = "Read it through before you share it. Hüter leaves out what the checks \
                       saw, and the names and numbers inside sentences, but names of devices and \
                       apps may still appear.";

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "trust/"))]
pub struct HealthReport {
    pub title: String,
    pub date: String,
    pub warning: String,
    pub sections: Vec<HealthSection>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "trust/"))]
pub struct HealthSection {
    pub heading: String,
    pub notes: Vec<String>,
    pub lines: Vec<HealthLine>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "trust/"))]
pub struct HealthLine {
    pub name: String,
    pub detail: String,
}

/// The page of the report the screen is showing. Saving writes exactly this.
#[derive(Default)]
pub struct Shown(Mutex<Option<String>>);

impl Shown {
    fn set(&self, page: String) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(page);
    }

    fn get(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// What is in the report besides the findings. `Err` is "couldn't be read".
struct Facts {
    now: OffsetDateTime,
    /// When the last scan started, and whether it was stopped early.
    last_scan: Result<Option<(OffsetDateTime, bool)>, ()>,
    last_backup: Result<Option<OffsetDateTime>, ()>,
    /// When each change in the undo history was made, and whether some of the
    /// history couldn't be read.
    changes: Result<(Vec<OffsetDateTime>, bool), ()>,
    /// The timeline, oldest first.
    events: Result<Vec<OffsetDateTime>, ()>,
}

fn line(name: impl Into<String>, detail: impl Into<String>) -> HealthLine {
    HealthLine { name: name.into(), detail: detail.into() }
}

fn section(heading: &str, notes: &[&str], lines: Vec<HealthLine>) -> HealthSection {
    HealthSection {
        heading: heading.to_owned(),
        notes: notes.iter().map(|&note| note.to_owned()).collect(),
        lines,
    }
}

fn day(at: OffsetDateTime) -> String {
    let at = at.to_offset(time::UtcOffset::UTC);
    format!("{} {} {}", at.day(), at.month(), at.year())
}

fn out_of_100(score: Option<u8>) -> String {
    score.map_or_else(|| NOT_CHECKED.to_owned(), |score| format!("{score} out of 100"))
}

fn area_name(area: Area) -> &'static str {
    match area {
        Area::Protection => "Protection",
        Area::Updates => "Updates",
        Area::Device => "Device health",
        Area::Network => "Network",
        Area::Privacy => "Privacy and accounts",
        Area::Backups => "Backups",
    }
}

fn verdict(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::NotChecked => "Nothing has been checked yet.",
        Verdict::Partial => "Some checks are missing.",
        Verdict::Protected => "Your home is protected.",
        Verdict::NeedsYou => "Something needs you now.",
    }
}

/// The findings with one of these statuses, in words.
fn found(
    findings: &[Finding],
    wanted: &[Status],
    catalog: &Catalog,
    explain: bool,
) -> Vec<HealthLine> {
    wanted
        .iter()
        .flat_map(|status| findings.iter().filter(move |finding| finding.status == *status))
        .map(|finding| {
            let words = catalog.words(&finding.text);
            line(words.title, if explain { words.means } else { String::new() })
        })
        .collect()
}

fn overview_sections(findings: &[Finding], catalog: &Catalog) -> Vec<HealthSection> {
    let overview = Overview::from_findings(findings);
    let summary = vec![
        line("Score", out_of_100(overview.score)),
        line("Verdict", verdict(overview.verdict)),
        line("Checks that couldn't be completed", overview.counts.unknown.to_string()),
    ];
    let areas = overview
        .areas
        .iter()
        .map(|area| {
            let mut detail = out_of_100(area.score);
            if area.counts.unknown > 0 {
                // Writing into a `String` can't fail.
                let _ = write!(detail, " ({} couldn't be completed)", area.counts.unknown);
            }
            line(area_name(area.area), detail)
        })
        .collect();

    let listed = |heading, wanted: &[Status], explain, note: &str, none: &str| {
        let lines = found(findings, wanted, catalog, explain);
        let note = if lines.is_empty() { none } else { note };
        let notes: &[&str] = if note.is_empty() { &[] } else { &[note] };
        section(heading, notes, lines)
    };
    vec![
        section("Summary", &[], summary),
        section("Areas", &["\"Not checked\" is not the same as good."], areas),
        listed(
            "Needs attention",
            &[Status::Urgent, Status::Attention],
            true,
            "",
            "Nothing that was checked needs action.",
        ),
        listed(
            "Not checked",
            &[Status::Unknown],
            true,
            "Hüter couldn't tell. This doesn't mean these are fine.",
            "Every check gave an answer.",
        ),
        listed("Checked and good", &[Status::Good], false, "", "Nothing was found to be good."),
        listed("Worth knowing", &[Status::Info], true, "", "Nothing else to mention."),
    ]
}

fn history_sections(facts: &Facts) -> Vec<HealthSection> {
    let scan = match facts.last_scan {
        Ok(Some((at, false))) => day(at),
        Ok(Some((at, true))) => format!("{}, stopped before the end", day(at)),
        Ok(None) => "none recorded".to_owned(),
        Err(()) => NOT_CHECKED.to_owned(),
    };
    let backup = match facts.last_backup {
        Ok(Some(at)) => day(at),
        Ok(None) => "none recorded by Hüter".to_owned(),
        Err(()) => NOT_CHECKED.to_owned(),
    };

    let since = facts.now - Duration::days(DAYS);
    let recent = |times: &[OffsetDateTime]| times.iter().filter(|&&at| at >= since).count();
    let mut notes = Vec::new();
    let changes = match &facts.changes {
        Ok((times, false)) => recent(times).to_string(),
        Ok((times, true)) => {
            notes.push("The list of changes is incomplete: part of the history couldn't be read.");
            format!("at least {}", recent(times))
        }
        Err(()) => {
            notes.push("The list of changes is incomplete: the history couldn't be read.");
            NOT_CHECKED.to_owned()
        }
    };
    notes.push("Files cleaned more than 7 days ago leave the history, so they aren't counted.");
    let events = match &facts.events {
        Ok(times) => {
            let count = recent(times);
            // A full timeline that starts inside the month has lost some of it.
            let cut = times.len() >= journal::KEPT && times.first().is_some_and(|&at| at >= since);
            if cut { format!("at least {count}") } else { count.to_string() }
        }
        Err(()) => {
            notes.push("The timeline couldn't be read.");
            NOT_CHECKED.to_owned()
        }
    };
    notes.push(
        "Hüter notes events only while it is open and keeps only the newest 1,000, so this may \
         not cover the whole time.",
    );
    vec![
        section(
            "Last scan and backup",
            &[],
            vec![line("Last scan", scan), line("Last backup", backup)],
        ),
        section(
            "The last 30 days",
            &notes,
            vec![
                line("Changes in the undo history", changes),
                line("Events in the timeline", events),
            ],
        ),
    ]
}

fn build(facts: &Facts, findings: &[Finding], catalog: &Catalog) -> HealthReport {
    let findings: Vec<Finding> = findings.iter().map(redacted).collect();
    let mut sections = overview_sections(&findings, catalog);
    sections.extend(history_sections(facts));
    HealthReport {
        title: "Hüter Home health report".to_owned(),
        date: format!("{} (UTC)", day(facts.now)),
        warning: WARNING.to_owned(),
        sections,
    }
}

/// The finding without what is private. Every value inside its sentences is
/// left out, except the dates and Windows versions of Microsoft's calendar,
/// which Hüter writes itself and which say nothing about the person.
fn redacted(finding: &Finding) -> Finding {
    let mut copy = finding.redacted();
    let public: &[&str] = match finding.text.id.as_str() {
        id if id.starts_with("checkup.windows-version.") => &["date", "version"],
        "checkup.windows-update.paused" => &["until"],
        _ => &[],
    };
    for &name in public {
        if let Some(value) = finding.text.params.get(name) {
            copy.text.params.insert(name.to_owned(), value.clone());
        }
    }
    copy
}

/// Text as it may stand between tags or inside quotes.
fn escape(text: &str) -> String {
    text.chars().fold(String::with_capacity(text.len()), |mut out, c| {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
        out
    })
}

const HEAD: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<meta name="referrer" content="no-referrer">
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>
body { max-width: 48rem; margin: 2rem auto; padding: 0 1rem; font: 1rem/1.5 "Segoe UI", system-ui, sans-serif; color: #111; background: #fff; overflow-wrap: anywhere; }
h1 { font-size: 1.6rem; }
h2 { font-size: 1.2rem; margin: 2rem 0 0.5rem; border-bottom: 1px solid #999; }
ul { padding-left: 1.2rem; }
li { margin-bottom: 0.5rem; break-inside: avoid; }
strong { display: block; }
.warning { border: 2px solid #111; padding: 0.75rem; }
@media print { body { max-width: none; margin: 0; font-size: 11pt; } h2 { break-after: avoid; } @page { margin: 18mm; } }
</style>
"#;

/// The report as one web page that loads and runs nothing.
fn page(report: &HealthReport) -> String {
    let mut html = HEAD.to_owned();
    // Writing into a `String` can't fail.
    let _ = write!(
        html,
        "<title>{title}</title>\n</head>\n<body>\n<h1>{title}</h1>\n<p>Made on {date}</p>\n\
         <p class=\"warning\">{warning}</p>\n",
        title = escape(&report.title),
        date = escape(&report.date),
        warning = escape(&report.warning),
    );
    for section in &report.sections {
        let _ = writeln!(html, "<h2>{}</h2>", escape(&section.heading));
        for note in &section.notes {
            let _ = writeln!(html, "<p>{}</p>", escape(note));
        }
        if !section.lines.is_empty() {
            html.push_str("<ul>\n");
            for line in &section.lines {
                let _ = writeln!(
                    html,
                    "<li><strong>{}</strong> {}</li>",
                    escape(&line.name),
                    escape(&line.detail)
                );
            }
            html.push_str("</ul>\n");
        }
    }
    html.push_str("</body>\n</html>\n");
    html
}

fn last_scan() -> Result<Option<(OffsetDateTime, bool)>, ()> {
    let files = Scanning::of_this_pc().map_err(drop)?;
    let last = scan::read_last(&files).map_err(drop)?;
    Ok(last.map(|last| (last.started, last.stopped)))
}

fn last_backup(record: Option<&Path>) -> Result<Option<OffsetDateTime>, ()> {
    // As with the check, the overview covers Windows only so far.
    let record = record.filter(|_| cfg!(windows)).ok_or(())?;
    let last = Record::load(record).map_err(drop)?.last;
    last.map(|last| {
        let made = i64::try_from(last.made).map_err(drop)?;
        OffsetDateTime::from_unix_timestamp(made).map_err(drop)
    })
    .transpose()
}

fn changes() -> Result<(Vec<OffsetDateTime>, bool), ()> {
    let history = undo::list("en").map_err(drop)?;
    let times = history.changes.iter().map(|change| change.at).collect();
    Ok((times, history.missing.is_some()))
}

fn events() -> Result<Vec<OffsetDateTime>, ()> {
    let file = folders::data().ok_or(())?.join("events.jsonl");
    let events: Vec<Event> = Journal::new(file).read().map_err(drop)?;
    Ok(events.iter().map(|event| event.at).collect())
}

/// Runs the same checks as the overview and writes the report. It only reads.
#[tauri::command]
pub async fn health_report<R: Runtime>(
    app: AppHandle<R>,
    checks: State<'_, Checks>,
    shown: State<'_, Shown>,
) -> Result<HealthReport, String> {
    let checks = checks.inner().clone();
    let report = background(move || {
        let catalog = Catalog::load("en").map_err(|error| error.to_string())?;
        let router = app.state::<Routers>().check();
        let findings = checks.run_with(router.as_slice());
        let facts = Facts {
            now: OffsetDateTime::now_utc(),
            last_scan: last_scan(),
            last_backup: last_backup(app.state::<Backups>().record_path()),
            changes: changes(),
            events: events(),
        };
        Ok(build(&facts, &findings, &catalog))
    })
    .await?;
    shown.set(page(&report));
    Ok(report)
}

/// Writes the page where the person said. `false`, and nothing written, if they
/// closed the dialog.
fn write_to(picked: Option<PathBuf>, page: &str) -> Result<bool, String> {
    let Some(path) = picked else { return Ok(false) };
    std::fs::write(path, page).map_err(|error| format!("Hüter can't save it: {error}."))?;
    Ok(true)
}

/// Saves the report that is on the screen, where the person says.
#[tauri::command]
pub async fn health_report_save<R: Runtime>(
    window: tauri::Window<R>,
    shown: State<'_, Shown>,
) -> Result<bool, String> {
    let page = shown.get().ok_or("Make the report first.")?;
    let picked = dialog(&window)
        .set_title("Save the health report")
        .set_file_name("huter-health-report.html")
        .add_filter("Web page", &["html"])
        .save_file()
        .await;
    let path = picked.map(|picked| picked.path().to_path_buf());
    background(move || write_to(path, &page)).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use hu_core::{Evidence, Module, TextRef};
    use time::macros::datetime;

    use super::*;

    const NOW: OffsetDateTime = datetime!(2026-12-24 10:00 UTC);

    fn facts() -> Facts {
        Facts {
            now: NOW,
            last_scan: Ok(None),
            last_backup: Err(()),
            changes: Ok((Vec::new(), false)),
            events: Ok(Vec::new()),
        }
    }

    fn catalog() -> Catalog {
        Catalog::load("en").unwrap()
    }

    fn finding(text: TextRef, status: Status) -> Finding {
        Finding::new("checkup.test", Module::Protect, Area::Protection, status, text)
    }

    fn lines<'a>(report: &'a HealthReport, heading: &str) -> &'a [HealthLine] {
        &report.sections.iter().find(|s| s.heading == heading).unwrap().lines
    }

    fn detail(report: &HealthReport, heading: &str, name: &str) -> String {
        lines(report, heading).iter().find(|l| l.name == name).unwrap().detail.clone()
    }

    #[test]
    fn hostile_text_stays_text() {
        const HOSTILE: &str = r#""'><script>alert(1)</script><img src=x onerror="a&b">"#;
        let report = HealthReport {
            title: HOSTILE.to_owned(),
            date: HOSTILE.to_owned(),
            warning: HOSTILE.to_owned(),
            sections: vec![section(HOSTILE, &[HOSTILE], vec![line(HOSTILE, HOSTILE)])],
        };
        let html = page(&report);
        for bad in ["<script", "<img", "alert(1)</", "onerror=\"", "\"'>"] {
            assert!(!html.contains(bad), "{bad} got through");
        }
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("a&amp;b") && html.contains("&#39;"));
        // A finding whose words are missing shows its id, escaped too.
        let report = build(&facts(), &[finding(HOSTILE.into(), Status::Attention)], &catalog());
        assert!(!page(&report).contains("<script"));
    }

    #[test]
    fn microsofts_dates_are_kept_and_nothing_else_is() {
        let text = TextRef::new("checkup.windows-version.windows-10")
            .with("date", "12 October 2027")
            .with("name", "sam");
        let report = build(&facts(), &[finding(text, Status::Attention)], &catalog());
        let detail = &lines(&report, "Needs attention")[0].detail;
        assert!(detail.contains("until 12 October 2027"), "{detail}");

        let paused = TextRef::new("checkup.windows-update.paused").with("until", "1 January 2027");
        let other = TextRef::new("checkup.windows-update.old").with("days", "sam");
        let copies = [paused, other].map(|text| redacted(&finding(text, Status::Attention)));
        assert_eq!(copies[0].text.params["until"], "1 January 2027");
        assert_eq!(copies[1].text.params["days"], "(left out)");
    }

    #[test]
    fn the_page_loads_and_runs_nothing() {
        let html = page(&build(&facts(), &[], &catalog()));
        assert!(html.contains("default-src 'none'"));
        assert!(html.contains("@media print"));
        for bad in ["http://", "https://", "<script", "<link", "<a ", "src=", "url(", "@import"] {
            assert!(!html.contains(bad), "{bad} is in the page");
        }
    }

    #[test]
    fn what_a_check_saw_stays_out() {
        const SECRETS: [&str; 3] =
            [r"C:\Users\maria.example\taxes.pdf", "The Smiths Wi-Fi", "maria@example.org"];
        let [path, network, mail] = SECRETS;
        let seeded =
            finding(TextRef::new("checkup.firewall.off").with("name", network), Status::Good)
                .with_evidence(Evidence::private("File", path))
                .with_evidence(Evidence::new(mail, mail));
        let report = build(&facts(), &[seeded], &catalog());
        let both = format!("{} {}", page(&report), serde_json::to_string(&report).unwrap());
        for secret in SECRETS {
            assert!(!both.contains(secret), "{secret} got in");
        }
    }

    #[test]
    fn what_wasnt_checked_is_never_zero_or_good() {
        let report = build(
            &facts(),
            &[finding("checkup.firewall.unknown".into(), Status::Unknown)],
            &catalog(),
        );
        assert_eq!(detail(&report, "Summary", "Score"), "not checked");
        assert_eq!(detail(&report, "Summary", "Checks that couldn't be completed"), "1");
        assert_eq!(detail(&report, "Areas", "Protection"), "not checked (1 couldn't be completed)");
        assert_eq!(detail(&report, "Areas", "Backups"), "not checked");
        assert_eq!(lines(&report, "Not checked").len(), 1);
        assert!(lines(&report, "Checked and good").is_empty());
        assert_eq!(detail(&report, "Last scan and backup", "Last scan"), "none recorded");
        assert_eq!(detail(&report, "Last scan and backup", "Last backup"), "not checked");
        assert_eq!(report.date, "24 December 2026 (UTC)");
    }

    #[test]
    fn history_that_cant_be_read_is_said_to_be_incomplete() {
        let old = NOW - Duration::days(31);
        let new = NOW - Duration::days(1);
        let count = |changes, events: Vec<OffsetDateTime>| {
            let facts = Facts { changes, events: Ok(events), ..facts() };
            let report = build(&facts, &[], &catalog());
            let notes = report.sections.last().unwrap().notes.join(" ");
            (
                detail(&report, "The last 30 days", "Changes in the undo history"),
                detail(&report, "The last 30 days", "Events in the timeline"),
                notes,
            )
        };
        let (changes, events, notes) = count(Ok((vec![old, new], false)), vec![old, new]);
        assert_eq!((changes.as_str(), events.as_str()), ("1", "1"));
        assert!(!notes.contains("incomplete") && notes.contains("may not cover"));
        let (changes, events, notes) = count(Ok((vec![new], true)), vec![new; journal::KEPT]);
        assert_eq!((changes.as_str(), events.as_str()), ("at least 1", "at least 1000"));
        assert!(notes.contains("incomplete"));
        let (changes, _, notes) = count(Err(()), Vec::new());
        assert_eq!(changes, "not checked");
        assert!(notes.contains("incomplete"));
    }

    #[test]
    fn a_closed_dialog_writes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(write_to(None, "page"), Ok(false));
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
        let file = folder.path().join("report.html");
        assert_eq!(write_to(Some(file.clone()), "page"), Ok(true));
        assert_eq!(std::fs::read_to_string(file).unwrap(), "page");
    }
}
