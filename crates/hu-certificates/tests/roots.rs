//! Which certificates are listed, with made-up stores.
#![allow(clippy::unwrap_used)]

use hu_certificates::{Listing, Place, Raw, Roots, Stores, list};

/// Stores that hold what a test put in them. The rest are empty.
#[derive(Default)]
struct Fake(Vec<(Place, Listing)>);

impl Fake {
    fn with(mut self, place: Place, certificates: Vec<Raw>) -> Self {
        self.0.push((place, Listing { certificates, complete: true }));
        self
    }

    fn partly(mut self, place: Place, certificates: Vec<Raw>) -> Self {
        self.0.push((place, Listing { certificates, complete: false }));
        self
    }
}

impl Stores for Fake {
    fn read(&self, place: Place) -> Listing {
        let found = self.0.iter().find(|(at, _)| *at == place);
        found.map_or(Listing { certificates: Vec::new(), complete: true }, |(_, l)| l.clone())
    }
}

fn certificate(name: &str, print: u8) -> Raw {
    Raw {
        name: Some(name.to_owned()),
        issuer: Some(format!("{name} issuer")),
        expires: Some(0),
        thumbprint: Some(vec![print, 0x0a]),
        microsoft: Some(false),
    }
}

fn names(roots: &Roots) -> Vec<&str> {
    roots.certificates.iter().map(|c| c.name.as_deref().unwrap_or("?")).collect()
}

#[test]
fn windows_own_are_left_out_and_the_rest_listed_once() {
    let microsoft = Raw { microsoft: Some(true), ..certificate("Microsoft", 1) };
    let public = certificate("Public authority", 2);
    let added = certificate("Web filter", 3);
    let stores = Fake::default()
        .with(Place::WindowsThirdParty, vec![public.clone()])
        .with(Place::Machine, vec![microsoft.clone(), public, added.clone()])
        .with(Place::User, vec![added, microsoft, certificate("A tool", 4)]);
    let roots = list(&stores);
    assert_eq!(names(&roots), ["A tool", "Web filter"]);
    assert_eq!(roots.certificates[1].found, ["This PC", "Your account"]);
    assert_eq!(roots.certificates[1].thumbprint.as_deref(), Some("030A"));
    assert_eq!(roots.windows_own, 2);
    assert!(roots.not_read.is_empty());
}

#[test]
fn only_the_pcs_list_of_authorities_makes_one_windows_own() {
    // The same certificate in an ordinary store twice is still not Windows' own.
    let added = certificate("Added", 3);
    let stores = Fake::default()
        .with(Place::Machine, vec![added.clone()])
        .with(Place::Enterprise, vec![added]);
    assert_eq!(names(&list(&stores)), ["Added"]);
}

#[test]
fn what_windows_doesnt_say_is_listed_not_guessed() {
    let unknown = Raw { microsoft: None, ..Raw::default() };
    let stores = Fake::default().with(Place::MachinePolicy, vec![unknown.clone(), unknown]);
    let roots = list(&stores);
    assert_eq!(roots.certificates.len(), 2, "without thumbprints they aren't taken as one");
    let first = &roots.certificates[0];
    assert_eq!((&first.name, &first.thumbprint, first.expires), (&None, &None, None));
    assert_eq!(first.found, ["Group policy for this PC"]);
}

#[test]
fn hostile_names_are_made_harmless() {
    let hostile = Raw {
        name: Some(format!("Micro\u{202e}soft\u{200b}\r\n Root{}", "x".repeat(500))),
        issuer: Some("\u{200b}\u{7}".to_owned()),
        expires: Some(i64::MAX),
        ..certificate("", 9)
    };
    let roots = list(&Fake::default().with(Place::User, vec![hostile]));
    let shown = &roots.certificates[0];
    let name = shown.name.as_deref().unwrap();
    assert!(name.starts_with("Microsoft Root"), "{name}");
    assert_eq!(name.chars().count(), 100);
    assert_eq!((&shown.issuer, shown.expires), (&None, None));
}

#[test]
fn a_store_read_in_part_is_said_and_what_was_read_is_shown() {
    let stores = Fake::default()
        .partly(Place::Machine, vec![certificate("Seen", 1)])
        .partly(Place::WindowsThirdParty, Vec::new())
        .partly(Place::UserPolicy, Vec::new());
    let roots = list(&stores);
    assert_eq!(names(&roots), ["Seen"]);
    assert_eq!(
        roots.not_read,
        ["Windows' list of certificate authorities", "This PC", "Group policy for your account"]
    );
}

/// Only reads the stores of the PC the test runs on.
#[cfg(windows)]
#[test]
fn the_stores_of_this_pc_can_be_read() {
    let roots = list(&hu_certificates::ThisPc);
    assert!(roots.not_read.is_empty(), "{:?}", roots.not_read);
    assert!(roots.windows_own > 0, "Windows ships Microsoft's roots");
    for certificate in &roots.certificates {
        println!("{:?} in {:?}", certificate.name, certificate.found);
        assert!(certificate.thumbprint.is_some());
    }
}

#[test]
fn a_root_that_windows_ships_is_its_own_only_in_the_pcs_store() {
    // Microsoft Root Authority, whose time has passed and which Windows keeps.
    let shipped = Raw {
        name: Some("Microsoft Root Authority".to_owned()),
        thumbprint: Some(vec![
            0xA4, 0x34, 0x89, 0x15, 0x9A, 0x52, 0x0F, 0x0D, 0x93, 0xD0, 0x32, 0xCC, 0xAF, 0x37,
            0xE7, 0xFE, 0x20, 0xA8, 0xB4, 0x19,
        ]),
        microsoft: Some(false),
        ..Raw::default()
    };
    // The same name with another thumbprint is somebody else's certificate.
    let namesake = Raw { thumbprint: Some(vec![1; 20]), ..shipped.clone() };
    let roots = list(&Fake::default().with(Place::Machine, vec![shipped.clone(), namesake]));
    assert_eq!((roots.windows_own, roots.certificates.len()), (1, 1));

    let roots = list(&Fake::default().with(Place::User, vec![shipped]));
    assert_eq!((roots.windows_own, roots.certificates.len()), (0, 1));
}
