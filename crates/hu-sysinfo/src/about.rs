//! What this PC is: maker, parts and version of Windows.

use serde::Serialize;

use crate::devices::date;
use crate::probe::{Hive, Probe, Read, ReadError, Row};

/// `None` wherever Windows or the maker says nothing useful.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct About {
    pub maker: Option<String>,
    pub model: Option<String>,
    pub mainboard: Option<String>,
    /// Version and date of the firmware (BIOS or UEFI).
    pub firmware: Option<String>,
    pub processor: Option<String>,
    pub cores: Option<u32>,
    pub threads: Option<u32>,
    pub memory_bytes: Option<u64>,
    /// Such as `DDR5 at 5600 MT/s, 2 modules`.
    pub memory_kind: Option<String>,
    pub graphics: Vec<String>,
    /// Such as `Windows 11 Home`.
    pub windows: Option<String>,
    /// Such as `25H2, build 26200.7462`.
    pub windows_version: Option<String>,
    /// Such as `2026-05-31`.
    pub installed_on: Option<String>,
    /// When it last started, in local time, such as `2026-05-31T08:15:00`.
    pub started_at: Option<String>,
}

const CIMV2: &str = r"ROOT\CIMV2";

fn first(probe: &dyn Probe, wql: &str) -> Row {
    probe.query(CIMV2, wql).unwrap_or_default().into_iter().next().unwrap_or_default()
}

/// Text that says something. Many makers never fill these in.
fn text(row: &Row, name: &str) -> Option<String> {
    const EMPTY: [&str; 7] = [
        "to be filled by o.e.m.",
        "default string",
        "system manufacturer",
        "system product name",
        "not applicable",
        "none",
        "o.e.m.",
    ];
    let text = row.text(name)?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty() && !EMPTY.contains(&text.to_lowercase().as_str())).then_some(text)
}

fn count(row: &Row, name: &str) -> Option<u32> {
    row.number(name).and_then(|number| u32::try_from(number).ok()).filter(|number| *number > 0)
}

/// Reads what it can. What it can't read stays empty.
pub fn read(probe: &dyn Probe) -> Read<About> {
    // If this fails, nothing below would work either.
    let system = probe
        .query(CIMV2, "SELECT Manufacturer, Model, TotalPhysicalMemory FROM Win32_ComputerSystem")?
        .into_iter()
        .next()
        .ok_or_else(|| ReadError::Failed("no answer".to_owned()))?;
    let product = first(probe, "SELECT Version FROM Win32_ComputerSystemProduct");
    let board = first(probe, "SELECT Manufacturer, Product FROM Win32_BaseBoard");
    let firmware = first(probe, "SELECT SMBIOSBIOSVersion, ReleaseDate FROM Win32_BIOS");
    let processor =
        first(probe, "SELECT Name, NumberOfCores, NumberOfLogicalProcessors FROM Win32_Processor");
    let modules = probe
        .query(
            CIMV2,
            "SELECT Capacity, ConfiguredClockSpeed, SMBIOSMemoryType FROM Win32_PhysicalMemory",
        )
        .unwrap_or_default();
    let graphics = probe.query(CIMV2, "SELECT Name FROM Win32_VideoController").unwrap_or_default();
    let windows =
        first(probe, "SELECT Caption, InstallDate, LastBootUpTime FROM Win32_OperatingSystem");

    let maker = text(&system, "Manufacturer");
    // This maker puts a number where the others put the name.
    let is_lenovo = maker.as_deref().is_some_and(|maker| maker.eq_ignore_ascii_case("lenovo"));
    let named = is_lenovo.then(|| text(&product, "Version")).flatten();
    let installed: u64 =
        modules.iter().filter_map(|module| u64::try_from(module.number("Capacity")?).ok()).sum();
    // Without the modules, this is a little less than what is built in.
    let usable = system.number("TotalPhysicalMemory").and_then(|bytes| u64::try_from(bytes).ok());
    Ok(About {
        model: named.or_else(|| text(&system, "Model")),
        maker,
        mainboard: joined([text(&board, "Manufacturer"), text(&board, "Product")], " "),
        firmware: joined(
            [
                text(&firmware, "SMBIOSBIOSVersion"),
                firmware.text("ReleaseDate").and_then(date).map(|date| format!("from {date}")),
            ],
            " ",
        ),
        processor: text(&processor, "Name"),
        cores: count(&processor, "NumberOfCores"),
        threads: count(&processor, "NumberOfLogicalProcessors"),
        memory_bytes: if installed > 0 { Some(installed) } else { usable },
        memory_kind: memory_kind(&modules),
        graphics: graphics.iter().filter_map(|card| text(card, "Name")).collect(),
        windows: text(&windows, "Caption")
            .map(|name| name.trim_start_matches("Microsoft ").to_owned()),
        windows_version: version(probe),
        installed_on: windows.text("InstallDate").and_then(date),
        started_at: windows.text("LastBootUpTime").and_then(local_time),
    })
}

fn joined<const N: usize>(parts: [Option<String>; N], between: &str) -> Option<String> {
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(between))
}

fn memory_kind(modules: &[Row]) -> Option<String> {
    let first = modules.first()?;
    // From the SMBIOS standard, "Memory Device: Type".
    let kind = match first.number("SMBIOSMemoryType")? {
        24 => "DDR3",
        26 => "DDR4",
        30 => "LPDDR4",
        34 => "DDR5",
        35 => "LPDDR5",
        _ => return None,
    };
    let speed = count(first, "ConfiguredClockSpeed").map(|speed| format!(" at {speed} MT/s"));
    let modules = match modules.len() {
        1 => "1 module".to_owned(),
        count => format!("{count} modules"),
    };
    Some(format!("{kind}{}, {modules}", speed.unwrap_or_default()))
}

fn version(probe: &dyn Probe) -> Option<String> {
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let text = |name| probe.text(Hive::LocalMachine, key, name).ok().flatten();
    let build =
        text("CurrentBuild").map(|build| match probe.number(Hive::LocalMachine, key, "UBR") {
            Ok(Some(update)) => format!("build {build}.{update}"),
            _ => format!("build {build}"),
        });
    joined([text("DisplayVersion"), build], ", ")
}

/// `20260531081500.500000+120` is local time with the minutes to UTC.
fn local_time(text: &str) -> Option<String> {
    let day = date(text)?;
    let time = text.get(8..14).filter(|digits| digits.bytes().all(|b| b.is_ascii_digit()))?;
    Some(format!("{day}T{}:{}:{}", &time[..2], &time[2..4], &time[4..]))
}

/// The PC's serial number, which its maker asks for in a warranty claim. Read
/// only when the person asks to see it.
pub fn serial_number(probe: &dyn Probe) -> Read<Option<String>> {
    let rows = probe.query(CIMV2, "SELECT SerialNumber FROM Win32_BIOS")?;
    let serial = rows.first().and_then(|row| text(row, "SerialNumber"));
    Ok(serial.filter(|serial| serial.chars().any(|c| !matches!(c, '0' | ' ' | '-'))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::fake::{Fake, row};

    fn pc(maker: &str, model: &str) -> Fake {
        Fake::default()
            .class(
                "Win32_ComputerSystem",
                Ok(vec![row([
                    ("Manufacturer", maker.into()),
                    ("Model", model.into()),
                    ("TotalPhysicalMemory", "34000000000".into()),
                ])]),
            )
            .class("Win32_ComputerSystemProduct", Ok(vec![row([("Version", "Slim 7".into())])]))
    }

    #[test]
    fn parts_that_say_nothing_stay_empty() {
        let about = read(&pc("To Be Filled By O.E.M.", " ")).unwrap();
        assert_eq!((about.maker, about.model, about.processor), (None, None, None));
        assert_eq!(about.memory_bytes, Some(34_000_000_000));
        assert_eq!(read(&Fake::default()), Err(ReadError::Unsupported));
    }

    #[test]
    fn a_lenovo_shows_its_name_instead_of_its_number() {
        assert_eq!(read(&pc("LENOVO", "82XY")).unwrap().model.as_deref(), Some("Slim 7"));
        assert_eq!(read(&pc("Dell Inc.", "XPS")).unwrap().model.as_deref(), Some("XPS"));
    }

    #[test]
    fn memory_and_windows_are_put_in_words() {
        let module = row([
            ("Capacity", "17179869184".into()),
            ("ConfiguredClockSpeed", 5600u32.into()),
            ("SMBIOSMemoryType", 34u32.into()),
        ]);
        let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let pc = pc("Dell Inc.", "XPS")
            .class("Win32_PhysicalMemory", Ok(vec![module.clone(), module]))
            .class(
                "Win32_OperatingSystem",
                Ok(vec![row([
                    ("Caption", "Microsoft Windows 11 Home".into()),
                    ("InstallDate", "20250102030405.000000+060".into()),
                    ("LastBootUpTime", "20260531081500.500000+120".into()),
                ])]),
            )
            .set(Hive::LocalMachine, key, "DisplayVersion", "25H2")
            .set(Hive::LocalMachine, key, "CurrentBuild", "26200")
            .set(Hive::LocalMachine, key, "UBR", 7462u32);
        let about = read(&pc).unwrap();
        assert_eq!(about.memory_bytes, Some(32 << 30));
        assert_eq!(about.memory_kind.as_deref(), Some("DDR5 at 5600 MT/s, 2 modules"));
        assert_eq!(about.windows.as_deref(), Some("Windows 11 Home"));
        assert_eq!(about.windows_version.as_deref(), Some("25H2, build 26200.7462"));
        assert_eq!(about.installed_on.as_deref(), Some("2025-01-02"));
        assert_eq!(about.started_at.as_deref(), Some("2026-05-31T08:15:00"));
    }

    #[test]
    fn an_empty_serial_number_is_none() {
        let serial = |text: &str| {
            let bios = row([("SerialNumber", text.into())]);
            serial_number(&Fake::default().class("Win32_BIOS", Ok(vec![bios]))).unwrap()
        };
        assert_eq!(serial("ABC-123").as_deref(), Some("ABC-123"));
        assert_eq!(serial("0000-0000"), None);
        assert_eq!(serial("Default string"), None);
    }
}
