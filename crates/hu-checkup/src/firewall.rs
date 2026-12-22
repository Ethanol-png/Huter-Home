use std::time::SystemTime;

use hu_core::TextRef;
use hu_sysinfo::probe::Read;
use hu_sysinfo::{Hive, Probe};

use crate::Seen;
use crate::antivirus::other_product_on;

const LOCAL: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";
const POLICY: &str = r"SOFTWARE\Policies\Microsoft\WindowsFirewall";

/// Windows' own names for its three kinds of network, and ours. A policy may
/// use either of two names for "private".
const NETWORKS: &[(&str, &[&str], &str)] = &[
    ("PublicProfile", &["PublicProfile"], "public"),
    ("StandardProfile", &["PrivateProfile", "StandardProfile"], "private"),
    ("DomainProfile", &["DomainProfile"], "work"),
];

pub(crate) fn firewall(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    let mut off = Vec::new();
    for (local, policies, name) in NETWORKS {
        if !is_on(probe, local, policies)? {
            off.push(*name);
        }
    }
    // 4 means the service never starts, whatever the settings say.
    const SERVICE: &str = r"SYSTEM\CurrentControlSet\Services\mpssvc";
    if probe.number(Hive::LocalMachine, SERVICE, "Start")? == Some(4) {
        off = NETWORKS.iter().map(|(_, _, name)| *name).collect();
    }
    if off.is_empty() {
        return Ok(Seen::good("checkup.firewall.on"));
    }
    if let Ok(Some(name)) = other_product_on(probe, "FirewallProduct") {
        return Ok(Seen::good(TextRef::new("checkup.firewall.other").with("name", name)));
    }
    let text = TextRef::new("checkup.firewall.off").with("networks", off.join(" and "));
    // Home PCs never join a work network, so that one alone isn't pressing.
    Ok(if off == ["work"] { Seen::attention(text) } else { Seen::urgent(text) })
}

fn is_on(probe: &dyn Probe, local: &str, policies: &[&str]) -> Read<bool> {
    for policy in policies {
        let key = format!(r"{POLICY}\{policy}");
        if let Some(value) = probe.number(Hive::LocalMachine, &key, "EnableFirewall")? {
            return Ok(value != 0);
        }
    }
    let key = format!(r"{LOCAL}\{local}");
    Ok(probe.number(Hive::LocalMachine, &key, "EnableFirewall")? != Some(0))
}

pub(crate) fn smartscreen(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";
    const EXPLORER: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer";
    let on = match probe.number(Hive::LocalMachine, POLICY, "EnableSmartScreen")? {
        Some(value) => value != 0,
        None => probe
            .text(Hive::LocalMachine, EXPLORER, "SmartScreenEnabled")?
            .is_none_or(|value| !value.eq_ignore_ascii_case("off")),
    };
    Ok(if on {
        Seen::good("checkup.smartscreen.on")
    } else {
        Seen::attention("checkup.smartscreen.off")
    })
}
