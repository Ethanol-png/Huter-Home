//! Microsoft Defender, or whichever antivirus this PC uses instead.

use std::time::SystemTime;

use hu_core::{Status, TextRef};
use hu_sysinfo::probe::Read;
use hu_sysinfo::{Probe, ReadError, Row};

use crate::Seen;

const DEFENDER: &str = r"ROOT\Microsoft\Windows\Defender";
const SECURITY_CENTER: &str = r"ROOT\SecurityCenter2";

fn defender(probe: &dyn Probe) -> Read<Row> {
    let rows = probe.query(
        DEFENDER,
        "SELECT AntivirusEnabled, RealTimeProtectionEnabled, AntivirusSignatureAge, \
         IsTamperProtected FROM MSFT_MpComputerStatus",
    )?;
    rows.into_iter().next().ok_or_else(|| ReadError::Failed("Defender gave no status".into()))
}

fn flag(row: &Row, name: &str) -> Read<bool> {
    row.flag(name).ok_or_else(|| ReadError::Failed(format!("Defender didn't say {name}")))
}

fn defender_is_on(status: &Row) -> Read<bool> {
    Ok(flag(status, "AntivirusEnabled")? && flag(status, "RealTimeProtectionEnabled")?)
}

/// A security product that registered itself with Windows.
struct Product {
    name: String,
    on: bool,
    up_to_date: bool,
}

/// Products of `class`, apart from Microsoft's own.
fn other_products(probe: &dyn Probe, class: &str) -> Read<Vec<Product>> {
    // Windows packs the state into one number. The second byte says whether
    // the product is on, the lowest whether its definitions are current.
    const ON: i64 = 0x1000;
    const OUT_OF_DATE: i64 = 0x10;
    let wql = format!("SELECT displayName, productState FROM {class}");
    Ok(probe
        .query(SECURITY_CENTER, &wql)?
        .iter()
        .filter_map(|row| {
            let state = row.number("productState")?;
            Some(Product {
                name: row.text("displayName")?.to_owned(),
                on: state & 0xf000 == ON,
                up_to_date: state & OUT_OF_DATE == 0,
            })
        })
        .filter(|product| {
            !product.name.starts_with("Windows Defender")
                && !product.name.starts_with("Microsoft Defender")
        })
        .collect())
}

/// A third-party product of `class` that is switched on, by name.
pub(crate) fn other_product_on(probe: &dyn Probe, class: &str) -> Read<Option<String>> {
    Ok(other_products(probe, class)?.into_iter().find(|product| product.on).map(|p| p.name))
}

pub(crate) fn antivirus(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    let status = defender(probe);
    if let Ok(status) = &status
        && defender_is_on(status)?
    {
        return Ok(Seen::good("checkup.antivirus.defender"));
    }
    // Defender steps back when another antivirus is installed. If that can't be
    // looked up, "off" would be a guess.
    let others = other_products(probe, "AntiVirusProduct")?;
    if let Some(other) = others.iter().find(|product| product.on) {
        let with = |id| TextRef::new(id).with("name", &other.name);
        return Ok(if other.up_to_date {
            Seen::good(with("checkup.antivirus.other"))
        } else {
            Seen::attention(with("checkup.antivirus.other-old"))
        });
    }
    if flag(&status?, "AntivirusEnabled")? {
        Ok(Seen::urgent("checkup.antivirus.paused"))
    } else {
        Ok(Seen::urgent("checkup.antivirus.off"))
    }
}

pub(crate) fn definitions(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    let status = defender(probe)?;
    if !flag(&status, "AntivirusEnabled")? {
        return Ok(Seen::info("checkup.virus-definitions.other"));
    }
    let days = status
        .number("AntivirusSignatureAge")
        .ok_or_else(|| ReadError::Failed("Defender didn't say how old they are".into()))?;
    let with = |id| TextRef::new(id).with("days", days.to_string());
    Ok(match days {
        0 => Seen::good("checkup.virus-definitions.today"),
        1..=3 => Seen::good(with("checkup.virus-definitions.good")),
        4..=14 => Seen::attention(with("checkup.virus-definitions.old")),
        // Windows reports a huge number if there never was an update.
        15..=3650 => Seen::urgent(with("checkup.virus-definitions.old")),
        _ => Seen::urgent("checkup.virus-definitions.never"),
    })
}

pub(crate) fn tamper_protection(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    let status = defender(probe)?;
    if !flag(&status, "AntivirusEnabled")? {
        return Ok(not_used("checkup.tamper-protection"));
    }
    Ok(if flag(&status, "IsTamperProtected")? {
        Seen::good("checkup.tamper-protection.on")
    } else {
        Seen::attention("checkup.tamper-protection.off")
    })
}

/// These settings only do something while Defender is the antivirus in use.
fn not_used(check: &str) -> Seen {
    Seen::info(format!("{check}.not-used").as_str())
}

/// Reads one of Defender's settings, which are 0 for off, 1 for on and 2 for
/// "only write it down".
fn setting(
    probe: &dyn Probe,
    check: &str,
    property: &str,
    is_on: fn(i64) -> bool,
    when_off: Status,
) -> Read<Seen> {
    if !flag(&defender(probe)?, "AntivirusEnabled")? {
        return Ok(not_used(check));
    }
    let wql = format!("SELECT {property} FROM MSFT_MpPreference");
    let value = probe
        .query(DEFENDER, &wql)?
        .first()
        .and_then(|row| row.number(property))
        .ok_or_else(|| ReadError::Failed(format!("Defender didn't say {property}")))?;
    let seen = if is_on(value) {
        Seen::good(format!("{check}.on").as_str())
    } else {
        Seen::new(when_off, format!("{check}.off").as_str())
    };
    Ok(seen.because(property, value.to_string()))
}

pub(crate) fn unwanted_apps(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    setting(probe, "checkup.unwanted-apps", "PUAProtection", |v| v == 1, Status::Attention)
}

pub(crate) fn cloud_protection(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    setting(probe, "checkup.cloud-protection", "MAPSReporting", |v| v > 0, Status::Attention)
}

/// Off by default in Windows and it can get in the way of some apps, so "off"
/// is worth knowing but isn't a fault.
pub(crate) fn ransomware_shield(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    let property = "EnableControlledFolderAccess";
    setting(probe, "checkup.ransomware-shield", property, |v| v == 1, Status::Info)
}

/// Also off by default.
pub(crate) fn network_protection(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    let property = "EnableNetworkProtection";
    setting(probe, "checkup.network-protection", property, |v| v == 1, Status::Info)
}
