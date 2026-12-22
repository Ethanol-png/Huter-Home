use std::time::SystemTime;

use hu_core::TextRef;
use hu_sysinfo::probe::Read;
use hu_sysinfo::{Hive, Probe, ReadError};
use time::format_description::well_known::Rfc3339;
use time::macros::{date, format_description};
use time::{Date, Duration, OffsetDateTime};

use crate::Seen;

/// Windows checks daily, and Defender's definitions count as updates too.
const LONG_WITHOUT_UPDATES: Duration = Duration::days(30);

pub(crate) fn automatic(probe: &dyn Probe, now: SystemTime) -> Read<Seen> {
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
    const SERVICE: &str = r"SYSTEM\CurrentControlSet\Services\wuauserv";
    const SETTINGS: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
    // Windows makes this key when an update waits for a restart.
    const RESTART: &str =
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired";
    let now = OffsetDateTime::from(now);

    if probe.number(Hive::LocalMachine, POLICY, "NoAutoUpdate")? == Some(1)
        || probe.number(Hive::LocalMachine, SERVICE, "Start")? == Some(4)
    {
        return Ok(Seen::urgent("checkup.windows-update.off"));
    }
    if let Some(until) = probe.text(Hive::LocalMachine, SETTINGS, "PauseUpdatesExpiryTime")?
        && let Ok(until) = OffsetDateTime::parse(&until, &Rfc3339)
        && until > now
    {
        let text = TextRef::new("checkup.windows-update.paused").with("until", day(until.date()));
        return Ok(Seen::attention(text));
    }
    if probe.values(Hive::LocalMachine, RESTART)?.is_some() {
        return Ok(Seen::attention("checkup.windows-update.restart"));
    }
    let Some(last) = probe.last_update()? else {
        return Ok(Seen::attention("checkup.windows-update.never"));
    };
    let age = now - OffsetDateTime::from(last);
    Ok(if age > LONG_WITHOUT_UPDATES {
        let days = age.whole_days().to_string();
        Seen::attention(TextRef::new("checkup.windows-update.old").with("days", days))
    } else {
        Seen::good("checkup.windows-update.on")
            .because("Last update", day(OffsetDateTime::from(last).date()))
    })
}

/// When Microsoft stops sending security updates: for Home and Pro, and for
/// Enterprise and Education. From Microsoft's Windows 11 release information,
/// read on 22 December 2026. Add new versions here.
const WINDOWS_11: &[(&str, Date, Date)] = &[
    ("21H2", date!(2023 - 10 - 10), date!(2024 - 10 - 08)),
    ("22H2", date!(2024 - 10 - 08), date!(2025 - 10 - 14)),
    ("23H2", date!(2025 - 11 - 11), date!(2026 - 11 - 10)),
    ("24H2", date!(2026 - 10 - 13), date!(2027 - 10 - 12)),
    ("25H2", date!(2027 - 10 - 12), date!(2028 - 10 - 10)),
    ("26H1", date!(2028 - 03 - 14), date!(2029 - 03 - 13)),
    ("26H2", date!(2028 - 10 - 10), date!(2029 - 10 - 09)),
];

/// The last day of paid or enrolled updates for Windows 10, version 22H2.
const WINDOWS_10_EXTENDED: Date = date!(2027 - 10 - 12);

const FIRST_WINDOWS_11_BUILD: u32 = 22_000;

pub(crate) fn windows_build(probe: &dyn Probe) -> Read<u32> {
    probe
        .text(Hive::LocalMachine, CURRENT_VERSION, "CurrentBuildNumber")?
        .and_then(|build| build.parse().ok())
        .ok_or_else(|| ReadError::Failed("Windows didn't say which build it is".into()))
}

const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

pub(crate) fn version(probe: &dyn Probe, now: SystemTime) -> Read<Seen> {
    let text = |name| probe.text(Hive::LocalMachine, CURRENT_VERSION, name);
    let build = windows_build(probe)?;
    let version = text("DisplayVersion")?.unwrap_or_default();
    let edition = text("EditionID")?.unwrap_or_default();
    let today = OffsetDateTime::from(now).date();
    let details = |seen: Seen| {
        seen.because("Version", version.clone())
            .because("Edition", edition.clone())
            .because("Build", build.to_string())
    };

    // Server and long-term editions follow calendars of their own.
    let is_server = text("InstallationType")?.is_some_and(|kind| kind.starts_with("Server"));
    if is_server || edition.contains("EnterpriseS") {
        return Ok(details(Seen::info("checkup.windows-version.special")));
    }
    if build < FIRST_WINDOWS_11_BUILD {
        return Ok(details(if version == "22H2" && today <= WINDOWS_10_EXTENDED {
            let until = day(WINDOWS_10_EXTENDED);
            Seen::attention(TextRef::new("checkup.windows-version.windows-10").with("date", until))
        } else {
            Seen::urgent(
                TextRef::new("checkup.windows-version.ended").with("version", "Windows 10"),
            )
        }));
    }
    let Some((_, home, enterprise)) = WINDOWS_11.iter().find(|(known, _, _)| *known == version)
    else {
        return Ok(details(Seen::info("checkup.windows-version.new")));
    };
    let long = edition.starts_with("Enterprise") || edition.starts_with("Education");
    let end = if long { *enterprise } else { *home };
    let with = |id| {
        TextRef::new(id).with("version", format!("Windows 11 {version}")).with("date", day(end))
    };
    Ok(details(if today > end {
        Seen::urgent(with("checkup.windows-version.ended"))
    } else if end - today < Duration::days(60) {
        Seen::attention(with("checkup.windows-version.ending"))
    } else {
        Seen::good(with("checkup.windows-version.good"))
    }))
}

/// "12 October 2027". The same in every country.
fn day(date: Date) -> String {
    date.format(format_description!("[day padding:none] [month repr:long] [year]"))
        .unwrap_or_else(|_| date.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hu_core::Status;
    use hu_sysinfo::probe::fake::Fake;
    use time::macros::datetime;

    fn on(day: OffsetDateTime, build: &str, name: &str, edition: &str) -> (Status, String) {
        let pc = Fake::default()
            .set(Hive::LocalMachine, CURRENT_VERSION, "CurrentBuildNumber", build)
            .set(Hive::LocalMachine, CURRENT_VERSION, "DisplayVersion", name)
            .set(Hive::LocalMachine, CURRENT_VERSION, "EditionID", edition);
        let seen = version(&pc, day.into()).unwrap();
        (seen.status, seen.text.params.get("date").cloned().unwrap_or_default())
    }

    #[test]
    fn the_calendar_is_followed_to_the_day() {
        let home = |day| on(day, "26200", "25H2", "Core");
        assert_eq!(
            home(datetime!(2026-12-22 12:00 UTC)),
            (Status::Good, "12 October 2027".to_owned())
        );
        assert_eq!(home(datetime!(2027-09-01 12:00 UTC)).0, Status::Attention);
        assert_eq!(home(datetime!(2027-10-12 12:00 UTC)).0, Status::Attention);
        assert_eq!(home(datetime!(2027-10-13 12:00 UTC)).0, Status::Urgent);
        let enterprise = on(datetime!(2027-10-13 12:00 UTC), "26200", "25H2", "Enterprise");
        assert_eq!(enterprise, (Status::Good, "10 October 2028".to_owned()));
    }

    #[test]
    fn windows_10_depends_on_the_extra_updates() {
        let ten = |day| on(day, "19045", "22H2", "Professional").0;
        assert_eq!(ten(datetime!(2026-12-22 12:00 UTC)), Status::Attention);
        assert_eq!(ten(datetime!(2027-10-13 12:00 UTC)), Status::Urgent);
    }
}
