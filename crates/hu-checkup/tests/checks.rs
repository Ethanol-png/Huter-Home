//! Each check against made-up PCs, and all of them against the real one.
#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use hu_checkup::{Browsers, checks};
use hu_core::{Catalog, Finding, Status, run_checks};
use hu_sysinfo::probe::fake::{Fake, row};
use hu_sysinfo::probe::{DriveEncryption, EventXml, Read, Tpm, this_pc};
use hu_sysinfo::{Hive, Probe, ReadError, Row, Value};

use Hive::{CurrentUser as User, LocalMachine as Pc};
use Status::{Attention, Good, Info, Unknown, Urgent};

const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const POLICIES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";

fn run(pc: Fake, id: &str) -> Finding {
    let probe: Arc<dyn Probe> = Arc::new(pc);
    let check = checks(&probe, None).into_iter().find(|check| check.id() == id).unwrap();
    check.run()
}

/// An empty PC with one thing changed.
fn pc_with(change: impl FnOnce(&mut Fake)) -> Fake {
    let mut pc = Fake::default();
    change(&mut pc);
    pc
}

/// Asserts the status and the last part of the text's id.
#[track_caller]
fn expect(pc: Fake, id: &str, status: Status, outcome: &str) {
    let finding = run(pc, id);
    let seen = (finding.status, finding.text.id);
    assert_eq!(seen, (status, format!("{id}.{outcome}")), "{:?}", finding.evidence);
}

fn defender(on: bool, live: bool, age: i64, tamper: bool) -> Read<Vec<Row>> {
    Ok(vec![row([
        ("AntivirusEnabled", on.into()),
        ("RealTimeProtectionEnabled", live.into()),
        ("AntivirusSignatureAge", Value::Number(age)),
        ("IsTamperProtected", tamper.into()),
    ])])
}

fn with_defender(on: bool, live: bool) -> Fake {
    Fake::default().class("MSFT_MpComputerStatus", defender(on, live, 0, true))
}

fn product(name: &str, state: u32) -> Read<Vec<Row>> {
    Ok(vec![row([("displayName", name.into()), ("productState", state.into())])])
}

#[test]
fn antivirus() {
    let id = "checkup.antivirus";
    expect(with_defender(true, true), id, Good, "defender");

    let av = "AntiVirusProduct";
    let none = with_defender(true, false).class(av, product("Windows Defender", 0x60_100));
    expect(none.clone(), id, Urgent, "paused");
    expect(
        none.class("MSFT_MpComputerStatus", defender(false, false, 0, false)),
        id,
        Urgent,
        "off",
    );

    let other = with_defender(false, false);
    expect(other.clone().class(av, product("Avast", 0x41_000)), id, Good, "other");
    expect(other.clone().class(av, product("Avast", 0x41_010)), id, Attention, "other-old");
    expect(other.clone().class(av, product("Avast", 0x40_000)), id, Urgent, "off");
    // Defender is off and Windows won't say what else there is.
    expect(other, id, Unknown, "unknown");
    // Defender doesn't answer, but another antivirus is on.
    expect(Fake::default().class(av, product("Avast", 0x41_000)), id, Good, "other");
    expect(Fake::default().class(av, Ok(vec![])), id, Unknown, "unknown");
}

#[test]
fn virus_definitions() {
    let id = "checkup.virus-definitions";
    let aged =
        |age| Fake::default().class("MSFT_MpComputerStatus", defender(true, true, age, true));
    expect(aged(0), id, Good, "today");
    expect(aged(3), id, Good, "good");
    expect(aged(4), id, Attention, "old");
    expect(aged(30), id, Urgent, "old");
    expect(aged(i64::from(u32::MAX)), id, Urgent, "never");
    expect(with_defender(false, false), id, Info, "other");
}

#[test]
fn defender_settings() {
    let set = |name: &str, value: u32| {
        with_defender(true, true).class("MSFT_MpPreference", Ok(vec![row([(name, value.into())])]))
    };
    for (id, name, when_off) in [
        ("checkup.unwanted-apps", "PUAProtection", Attention),
        ("checkup.cloud-protection", "MAPSReporting", Attention),
        ("checkup.ransomware-shield", "EnableControlledFolderAccess", Info),
        ("checkup.network-protection", "EnableNetworkProtection", Info),
    ] {
        expect(set(name, 1), id, Good, "on");
        expect(set(name, 0), id, when_off, "off");
        expect(set("SomethingElse", 1), id, Unknown, "unknown");
        expect(with_defender(false, false), id, Info, "not-used");
        expect(Fake::default(), id, Unknown, "unknown");
    }
    // 2 means "only write it down", which stops nothing.
    expect(set("PUAProtection", 2), "checkup.unwanted-apps", Attention, "off");

    let id = "checkup.tamper-protection";
    expect(with_defender(true, true), id, Good, "on");
    let open = Fake::default().class("MSFT_MpComputerStatus", defender(true, true, 0, false));
    expect(open, id, Attention, "off");
}

#[test]
fn firewall() {
    const RULES: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";
    let id = "checkup.firewall";
    let off = |pc: Fake, profile: &str| {
        pc.set(Pc, &format!(r"{RULES}\{profile}"), "EnableFirewall", 0u32)
    };
    let pc = Fake::default;
    expect(pc(), id, Good, "on");
    expect(off(pc(), "PublicProfile"), id, Urgent, "off");
    expect(off(pc(), "DomainProfile"), id, Attention, "off");
    let both = run(off(off(pc(), "PublicProfile"), "StandardProfile"), id);
    assert_eq!(both.text.params["networks"], "public and private");

    // A policy wins over the setting, both ways.
    let policy = r"SOFTWARE\Policies\Microsoft\WindowsFirewall\PublicProfile";
    let forced_on = off(pc(), "PublicProfile").set(Pc, policy, "EnableFirewall", 1u32);
    expect(forced_on, id, Good, "on");
    expect(pc().set(Pc, policy, "EnableFirewall", 0u32), id, Urgent, "off");

    let service = r"SYSTEM\CurrentControlSet\Services\mpssvc";
    expect(pc().set(Pc, service, "Start", 4u32), id, Urgent, "off");
    let other = off(pc(), "PublicProfile").class("FirewallProduct", product("Other", 0x41_000));
    expect(other, id, Good, "other");
}

#[test]
fn smartscreen() {
    const EXPLORER: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer";
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";
    let id = "checkup.smartscreen";
    expect(Fake::default(), id, Good, "on");
    let set = |value: &str| Fake::default().set(Pc, EXPLORER, "SmartScreenEnabled", value);
    expect(set("Warn"), id, Good, "on");
    expect(set("Off"), id, Attention, "off");
    expect(set("Off").set(Pc, POLICY, "EnableSmartScreen", 1u32), id, Good, "on");
    expect(set("Warn").set(Pc, POLICY, "EnableSmartScreen", 0u32), id, Attention, "off");
}

#[test]
fn windows_update() {
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
    const SETTINGS: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
    const RESTART: &str =
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired";
    let id = "checkup.windows-update";
    let days_ago = |days: u64| {
        pc_with(|pc| {
            pc.last_update = Ok(Some(SystemTime::now() - Duration::from_secs(days * 86_400)))
        })
    };
    expect(days_ago(1), id, Good, "on");
    expect(days_ago(45), id, Attention, "old");
    expect(pc_with(|pc| pc.last_update = Ok(None)), id, Attention, "never");
    expect(Fake::default(), id, Unknown, "unknown");
    expect(days_ago(1).set(Pc, POLICY, "NoAutoUpdate", 1u32), id, Urgent, "off");
    let service = r"SYSTEM\CurrentControlSet\Services\wuauserv";
    expect(days_ago(1).set(Pc, service, "Start", 4u32), id, Urgent, "off");
    expect(days_ago(1).set(Pc, RESTART, "x", 1u32), id, Attention, "restart");
    let paused = |until: &str| days_ago(1).set(Pc, SETTINGS, "PauseUpdatesExpiryTime", until);
    expect(paused("2099-01-31T10:00:00Z"), id, Attention, "paused");
    expect(paused("2020-01-31T10:00:00Z"), id, Good, "on");
    let until = run(paused("2099-01-31T10:00:00Z"), id).text.params["until"].clone();
    assert_eq!(until, "31 January 2099");
}

fn windows(build: &str, version: &str, edition: &str, kind: &str) -> Fake {
    Fake::default()
        .set(Pc, VERSION, "CurrentBuildNumber", build)
        .set(Pc, VERSION, "DisplayVersion", version)
        .set(Pc, VERSION, "EditionID", edition)
        .set(Pc, VERSION, "InstallationType", kind)
}

/// These hold whenever the test runs, because the dates are in the past or
/// the edition has none. The dates themselves are tested in the crate.
#[test]
fn windows_version() {
    let id = "checkup.windows-version";
    expect(windows("22631", "23H2", "Core", "Client"), id, Urgent, "ended");
    expect(windows("19044", "21H2", "Professional", "Client"), id, Urgent, "ended");
    expect(windows("99999", "39H2", "Core", "Client"), id, Info, "new");
    expect(windows("19044", "21H2", "EnterpriseS", "Client"), id, Info, "special");
    expect(windows("26100", "24H2", "ServerStandard", "Server"), id, Info, "special");
    expect(Fake::default(), id, Unknown, "unknown");
}

#[test]
fn starting_safely() {
    const STATE: &str = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State";
    const SERVICING: &str = r"SYSTEM\CurrentControlSet\Control\SecureBoot\Servicing";
    let secure = |on: u32| Fake::default().set(Pc, STATE, "UEFISecureBootEnabled", on);
    let status = |state: &str| secure(1).set(Pc, SERVICING, "UEFICA2023Status", state);
    let id = "checkup.secure-boot";
    expect(secure(1), id, Good, "on");
    expect(secure(0), id, Attention, "off");
    expect(Fake::default(), id, Info, "old-start");
    let id = "checkup.secure-boot-certificates";
    expect(status("Updated"), id, Good, "new");
    expect(status("InProgress"), id, Attention, "old");
    expect(secure(1), id, Info, "unclear");
    expect(secure(0), id, Info, "not-used");

    let id = "checkup.tpm";
    let chip = |tpm| pc_with(|pc| pc.tpm = tpm);
    expect(chip(Ok(Some(Tpm::V2))), id, Good, "v2");
    expect(chip(Ok(Some(Tpm::V1))), id, Info, "v1");
    expect(chip(Ok(None)), id, Info, "none");
    expect(chip(Err(ReadError::Denied)), id, Unknown, "unknown");
}

#[test]
fn drive_encryption() {
    let id = "checkup.drive-encryption";
    let state =
        |state| Fake::default().set(Pc, VERSION, "SystemRoot", r"D:\Windows").encrypted('D', state);
    expect(state(DriveEncryption::On), id, Good, "on");
    expect(state(DriveEncryption::Off), id, Attention, "off");
    expect(state(DriveEncryption::Decrypting), id, Attention, "off");
    expect(state(DriveEncryption::Suspended), id, Attention, "suspended");
    expect(state(DriveEncryption::WaitingForActivation), id, Attention, "waiting");
    expect(state(DriveEncryption::Encrypting), id, Info, "working");
    expect(state(DriveEncryption::NotEncryptable), id, Info, "not-possible");
    expect(state(DriveEncryption::Locked), id, Unknown, "unknown");
    expect(Fake::default(), id, Unknown, "unknown");
}

#[test]
fn hardening() {
    let id = "checkup.memory-integrity";
    let running = |on| pc_with(|pc| pc.memory_integrity = Ok(on));
    let setting =
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";
    expect(running(true), id, Good, "on");
    expect(running(false), id, Attention, "off");
    expect(running(false).set(Pc, setting, "Enabled", 1u32), id, Attention, "not-running");
    expect(Fake::default(), id, Unknown, "unknown");

    let id = "checkup.driver-blocklist";
    let config = r"SYSTEM\CurrentControlSet\Control\CI\Config";
    let name = "VulnerableDriverBlocklistEnable";
    let build = |build: &str| running(false).set(Pc, VERSION, "CurrentBuildNumber", build);
    expect(build("26200"), id, Good, "on");
    expect(build("19045"), id, Attention, "off");
    expect(build("26200").set(Pc, config, name, 0u32), id, Attention, "off");
    expect(build("19045").set(Pc, config, name, 1u32), id, Good, "on");
    expect(running(true).set(Pc, VERSION, "CurrentBuildNumber", "19045"), id, Good, "on");

    let id = "checkup.exploit-protection";
    let kernel = r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel";
    let normal = || pc_with(|pc| pc.dep = Ok(true));
    let options = |bytes: Vec<u8>| normal().set(Pc, kernel, "MitigationOptions", bytes);
    expect(normal(), id, Good, "on");
    // Control flow guard: bits 40 to 43. 1 is "always on", 2 "always off".
    expect(options(vec![0, 0, 0, 0, 0, 1, 0, 0, 0]), id, Good, "on");
    expect(options(vec![0, 0, 0, 0, 0, 2, 0, 0, 0]), id, Attention, "off");
    // Both kinds of random memory layout: bits 16 to 23.
    assert_eq!(run(options(vec![0, 0, 0x22]), id).text.params["count"], "2");
    expect(pc_with(|pc| pc.dep = Ok(false)), id, Attention, "off");
}

#[test]
fn permission_prompts_and_autoplay() {
    let id = "checkup.uac";
    let set = |name: &str| Fake::default().set(Pc, POLICIES, name, 0u32);
    expect(Fake::default(), id, Good, "on");
    expect(set("EnableLUA"), id, Urgent, "off");
    expect(set("ConsentPromptBehaviorAdmin"), id, Urgent, "silent");
    expect(set("PromptOnSecureDesktop"), id, Attention, "weak");

    let id = "checkup.autoplay";
    let handlers = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers";
    let policy = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
    expect(Fake::default(), id, Info, "on");
    expect(Fake::default().set(User, handlers, "DisableAutoplay", 1u32), id, Good, "off");
    expect(Fake::default().set(Pc, policy, "NoDriveTypeAutoRun", 0xffu32), id, Good, "off");
    expect(Fake::default().set(Pc, policy, "NoDriveTypeAutoRun", 0x91u32), id, Info, "on");
}

#[test]
fn ways_in_from_the_network() {
    const SERVER: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";
    const CONNECTION: &str =
        r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp";
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services";
    let id = "checkup.remote-desktop";
    let on = || Fake::default().set(Pc, SERVER, "fDenyTSConnections", 0u32);
    expect(Fake::default(), id, Good, "off");
    expect(on(), id, Urgent, "weak");
    expect(on().set(Pc, CONNECTION, "UserAuthentication", 1u32), id, Attention, "on");
    expect(on().set(Pc, POLICY, "fDenyTSConnections", 1u32), id, Good, "off");

    let id = "checkup.smb1";
    let driver = r"SYSTEM\CurrentControlSet\Services\mrxsmb10";
    let feature = |state: u32| {
        Fake::default()
            .class("Win32_OptionalFeature", Ok(vec![row([("InstallState", state.into())])]))
    };
    let no_feature = || Fake::default().class("Win32_OptionalFeature", Ok(vec![]));
    expect(feature(1), id, Attention, "on");
    expect(feature(2), id, Good, "off");
    expect(no_feature(), id, Good, "off");
    expect(no_feature().set(Pc, driver, "Start", 2u32), id, Attention, "on");
    expect(Fake::default(), id, Unknown, "unknown");
}

#[test]
fn privacy() {
    let id = "checkup.advertising-id";
    let info = r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo";
    expect(Fake::default(), id, Attention, "on");
    expect(Fake::default().set(User, info, "Enabled", 0u32), id, Good, "off");

    let id = "checkup.diagnostic-data";
    let key = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection";
    let level = |level: u32| Fake::default().set(Pc, key, "AllowTelemetry", level);
    expect(Fake::default(), id, Info, "not-set");
    expect(level(1), id, Good, "required");
    expect(level(3), id, Attention, "optional");

    let id = "checkup.clipboard-sync";
    let key = r"Software\Microsoft\Clipboard";
    expect(Fake::default(), id, Good, "off");
    expect(Fake::default().set(User, key, "EnableCloudClipboard", 1u32), id, Attention, "on");

    let id = "checkup.activity-history";
    let key = r"SOFTWARE\Policies\Microsoft\Windows\System";
    expect(Fake::default(), id, Info, "not-set");
    expect(Fake::default().set(Pc, key, "UploadUserActivities", 0u32), id, Info, "not-set");
    expect(Fake::default().set(Pc, key, "EnableActivityFeed", 0u32), id, Good, "off");
    expect(Fake::default().set(Pc, key, "PublishUserActivities", 0u32), id, Good, "off");
}

#[test]
fn app_permissions() {
    const STORE: &str =
        r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
    let set =
        |pc: Fake, key: &str, value: &str| pc.set(User, &format!(r"{STORE}\{key}"), "Value", value);
    let mut pc = Fake::default();
    for (key, value) in [
        ("webcam", "Allow"),
        (r"webcam\Microsoft.WindowsCamera_8wekyb", "Allow"),
        (r"webcam\Some.App_123", "Deny"),
        (r"webcam\NonPackaged", "Allow"),
        (r"webcam\NonPackaged\C:#Apps#Zoom.exe", ""),
        ("microphone", "Deny"),
        (r"microphone\Some.App_123", "Allow"),
    ] {
        pc = set(pc, key, value);
    }
    let finding = run(pc, "checkup.app-permissions");
    assert_eq!(finding.status, Info);
    let count = |name: &str| finding.text.params[name].as_str();
    assert_eq!((count("camera"), count("microphone"), count("location")), ("2", "0", "0"));
    assert!(finding.evidence.iter().all(|evidence| evidence.private));
    assert_eq!(finding.evidence[0].value, "microsoft.windowscamera, zoom.exe");
}

fn browser_check(folder: &Path, pc: Fake) -> Finding {
    let browsers =
        Browsers { local_app_data: folder.join("Local"), roaming_app_data: folder.join("Roaming") };
    let probe: Arc<dyn Probe> = Arc::new(pc);
    checks(&probe, Some(browsers)).pop().unwrap().run()
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn browser_warnings() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let outcome = |pc: Fake| {
        let finding = browser_check(root, pc);
        (finding.status, finding.text)
    };
    assert_eq!(outcome(Fake::default()).1.id, "checkup.safe-browsing.no-browser");

    let chrome = root.join("Local/Google/Chrome/User Data");
    write(&chrome.join("Default/Preferences"), r#"{"safebrowsing":{"enabled":true}}"#);
    write(&chrome.join("Profile 1/Preferences"), "{}");
    let firefox = root.join("Roaming/Mozilla/Firefox/Profiles/x.default/prefs.js");
    write(&firefox, "user_pref(\"browser.startup.page\", 3);\n");
    assert_eq!(outcome(Fake::default()).0, Good);

    write(&chrome.join("Profile 1/Preferences"), r#"{"safebrowsing":{"enabled":false}}"#);
    write(&firefox, "user_pref(\"browser.safebrowsing.phishing.enabled\", false);\n");
    let (status, text) = outcome(Fake::default());
    assert_eq!(status, Attention);
    assert_eq!(text.params["browsers"], "Chrome and Firefox");

    // Off is off, even if another profile can't be read. Without it, nobody
    // knows.
    write(&chrome.join("Default/Preferences"), "{ not finished");
    assert_eq!(outcome(Fake::default()).1.params["browsers"], "Chrome and Firefox");
    write(&chrome.join("Profile 1/Preferences"), "{}");
    assert_eq!(outcome(Fake::default()).1.params["browsers"], "Firefox");
    let firefox_off = fs::read(&firefox).unwrap();
    write(&firefox, "");
    assert_eq!(outcome(Fake::default()).0, Unknown);
    fs::write(&firefox, firefox_off).unwrap();

    // A policy decides without looking at the file.
    let policy = r"SOFTWARE\Policies\Google\Chrome";
    let pc = Fake::default().set(Pc, policy, "SafeBrowsingProtectionLevel", 1u32);
    assert_eq!(outcome(pc).1.params["browsers"], "Firefox");
}

/// Refuses everything, like a PC where Hüter isn't allowed to look.
struct Locked;

impl Probe for Locked {
    fn value(&self, _: Hive, _: &str, _: &str) -> Read<Option<Value>> {
        Err(ReadError::Denied)
    }
    fn values(&self, _: Hive, _: &str) -> Read<Option<BTreeMap<String, Value>>> {
        Err(ReadError::Denied)
    }
    fn subkeys(&self, _: Hive, _: &str) -> Read<Option<Vec<String>>> {
        Err(ReadError::Denied)
    }
    fn query(&self, _: &str, _: &str) -> Read<Vec<Row>> {
        Err(ReadError::Denied)
    }
    fn tpm(&self) -> Read<Option<Tpm>> {
        Err(ReadError::Denied)
    }
    fn drive_encryption(&self, _: char) -> Read<DriveEncryption> {
        Err(ReadError::Denied)
    }
    fn memory_integrity_running(&self) -> Read<bool> {
        Err(ReadError::Denied)
    }
    fn dep_enabled(&self) -> Read<bool> {
        Err(ReadError::Denied)
    }
    fn last_update(&self) -> Read<Option<SystemTime>> {
        Err(ReadError::Denied)
    }
    fn events(&self, _: &str, _: &str, _: usize) -> Read<Vec<EventXml>> {
        Err(ReadError::Denied)
    }
}

#[test]
fn what_cannot_be_read_is_never_good() {
    let probe: Arc<dyn Probe> = Arc::new(Locked);
    for finding in run_checks(&checks(&probe, None)) {
        assert_eq!(finding.status, Unknown, "{}", finding.id);
        assert_eq!(finding.text.id, format!("{}.unknown", finding.id));
    }
}

/// Runs on whatever PC the tests run on. On Windows, most checks must get an
/// answer; elsewhere none may claim to have one.
#[test]
fn this_pc_gets_an_answer_for_every_check() {
    let findings = run_checks(&checks(&this_pc(), None));
    let catalog = Catalog::load("en").unwrap();
    for finding in &findings {
        let words = catalog.words(&finding.text);
        println!("{:?} {} {:?}", finding.status, words.title, finding.evidence);
        assert!(!words.title.contains('{') && !words.means.contains('{'), "{}", finding.id);
    }
    let unknown: Vec<&str> =
        findings.iter().filter(|f| f.status == Unknown).map(|f| f.id.as_str()).collect();
    if cfg!(windows) {
        // Windows Server, which CI uses, has no Security Center.
        let expected = ["checkup.antivirus", "checkup.drive-encryption"];
        let surprising: Vec<_> = unknown.iter().filter(|id| !expected.contains(id)).collect();
        assert!(surprising.is_empty(), "{surprising:?}");
    } else {
        assert_eq!(unknown.len(), findings.len());
    }
}

/// Every text a check can show exists, and no text is left over.
#[test]
fn texts_and_checks_match() {
    let mut used = BTreeSet::new();
    for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap() {
        let source = fs::read_to_string(entry.unwrap().path()).unwrap();
        for text in source.split('"').filter(|text| text.starts_with("checkup.")) {
            if text.matches('.').count() == 2 {
                used.insert(text.to_owned());
            }
        }
    }
    let probe: Arc<dyn Probe> = Arc::new(Fake::default());
    let browsers = Browsers { local_app_data: "/none".into(), roaming_app_data: "/none".into() };
    let all = checks(&probe, Some(browsers));
    used.extend(all.iter().map(|check| format!("{}.unknown", check.id())));
    for id in ["unwanted-apps", "cloud-protection", "ransomware-shield", "network-protection"] {
        used.extend(["on", "off", "not-used"].map(|outcome| format!("checkup.{id}.{outcome}")));
    }
    used.insert("checkup.tamper-protection.not-used".to_owned());

    let catalog = Catalog::load("en").unwrap();
    let written: BTreeSet<String> =
        catalog.ids().filter(|id| id.starts_with("checkup.")).map(str::to_owned).collect();
    assert_eq!(used, written);

    // A button needs something to open.
    for id in &written {
        let words = catalog.words(&id.as_str().into());
        let check = id.rsplit_once('.').unwrap().0;
        let page = hu_checkup::settings_page(check);
        assert!(words.button.is_none() || page.is_some(), "{id} has a button without a page");
    }
}
