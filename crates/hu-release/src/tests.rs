#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Cursor, Write as _};
use std::net::TcpListener;

use sha2::{Digest as _, Sha256};
use time::macros::datetime;

use super::*;

const CONTENT: &[u8] = b"a harmless stand-in for an installer";

/// Serves these paths on this machine until the test ends.
fn serve(files: HashMap<String, Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut lines = BufReader::new(&stream).lines();
            let Some(Ok(first)) = lines.next() else { continue };
            for line in lines {
                if line.map_or(true, |line| line.is_empty()) {
                    break;
                }
            }
            let path = first.split(' ').nth(1).unwrap_or_default();
            let (status, body) = match files.get(path) {
                Some(body) => ("200 OK", body.as_slice()),
                None => ("404 Not Found", &b""[..]),
            };
            let mut stream = &stream;
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(body);
        }
    });
    base
}

/// A release of 1.2.0, signed with a key made for this test, serving `served`
/// as the installer.
fn release(listed: &str, served: &[u8]) -> Source {
    let keys =
        minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::SlhDsa).unwrap();
    let hash: String = Sha256::digest(CONTENT).iter().map(|b| format!("{b:02x}")).collect();
    let manifest = serde_json::json!({
        "schema": 1,
        "kind": "app",
        "channel": "stable",
        "version": "1.2.0",
        "published_at": "2027-01-09T00:00:00Z",
        "expires_at": "2027-07-09T00:00:00Z",
        "files": [{ "name": listed, "size": CONTENT.len(), "sha256": hash }],
    })
    .to_string()
    .into_bytes();
    let signature = minisign::sign(None, &keys.sk, Cursor::new(&manifest), None, None).unwrap();
    let base = serve(HashMap::from([
        (format!("/latest/download/{MANIFEST}"), manifest),
        (format!("/latest/download/{SIGNATURE}"), signature.into_string().into_bytes()),
        (format!("/download/v1.2.0/{INSTALLER}"), served.to_vec()),
    ]));
    let public = keys.pk.to_base64();
    Source::new(base, TrustedKeys::new([public.as_str()]).unwrap(), false).unwrap()
}

fn now() -> OffsetDateTime {
    datetime!(2027-01-10 00:00 UTC)
}

fn folders(into: &Path) -> usize {
    fs::read_dir(into).map_or(0, Iterator::count)
}

#[test]
fn a_good_release_is_downloaded_and_checked() {
    let source = release(INSTALLER, CONTENT);
    let found = source.latest(&Version::new(1, 0, 0), now()).unwrap().unwrap();
    assert_eq!((found.version(), found.size()), (&Version::new(1, 2, 0), CONTENT.len() as u64));
    let into = tempfile::tempdir().unwrap();
    let mut last = 0;
    let ready = source
        .download(&found, into.path(), &AtomicBool::new(false), |done, _| last = done)
        .unwrap();
    assert_eq!(fs::read(ready.path()).unwrap(), CONTENT);
    assert_eq!(last, CONTENT.len() as u64);
    drop(ready);
    clear(into.path());
    assert_eq!(folders(into.path()), 0);
}

#[test]
fn a_changed_longer_or_shorter_installer_is_refused_and_removed() {
    let mut changed = CONTENT.to_vec();
    changed[0] ^= 1;
    let longer = [CONTENT, b"!"].concat();
    for served in [&changed[..], &longer, &CONTENT[1..]] {
        let source = release(INSTALLER, served);
        let found = source.latest(&Version::new(1, 0, 0), now()).unwrap().unwrap();
        let into = tempfile::tempdir().unwrap();
        let answer = source.download(&found, into.path(), &AtomicBool::new(false), |_, _| {});
        assert!(matches!(answer, Err(Trouble::Refused(UpdateError::WrongFile(_)))));
        assert_eq!(folders(into.path()), 0);
    }
}

#[test]
fn stopping_leaves_nothing_behind() {
    let source = release(INSTALLER, CONTENT);
    let found = source.latest(&Version::new(1, 0, 0), now()).unwrap().unwrap();
    let into = tempfile::tempdir().unwrap();
    let answer = source.download(&found, into.path(), &AtomicBool::new(true), |_, _| {});
    assert!(matches!(answer, Err(Trouble::Stopped)));
    assert_eq!(folders(into.path()), 0);
}

#[test]
fn the_same_or_a_newer_installed_version_is_left_alone() {
    let source = release(INSTALLER, CONTENT);
    for installed in [Version::new(1, 2, 0), Version::new(2, 0, 0)] {
        assert!(source.latest(&installed, now()).unwrap().is_none());
    }
}

#[test]
fn an_expired_release_or_one_without_the_installer_is_refused() {
    let source = release(INSTALLER, CONTENT);
    let late = datetime!(2027-08-01 00:00 UTC);
    assert!(matches!(
        source.latest(&Version::new(1, 0, 0), late),
        Err(Trouble::Refused(UpdateError::Expired))
    ));
    let source = release("something-else.exe", CONTENT);
    assert!(matches!(source.latest(&Version::new(1, 0, 0), now()), Err(Trouble::NoInstaller)));
}

#[test]
fn another_key_is_refused_and_no_release_is_said_plainly() {
    let mut source = release(INSTALLER, CONTENT);
    let other = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::SlhDsa)
        .unwrap()
        .pk
        .to_base64();
    source.keys = TrustedKeys::new([other.as_str()]).unwrap();
    assert!(matches!(
        source.latest(&Version::new(1, 0, 0), now()),
        Err(Trouble::Refused(UpdateError::BadSignature))
    ));
    source.base.push_str("/nothing-here");
    assert!(matches!(source.latest(&Version::new(1, 0, 0), now()), Err(Trouble::NotPublished)));
}

#[test]
fn nothing_but_https_is_used_outside_tests() {
    let base = serve(HashMap::new());
    let keys = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::SlhDsa)
        .unwrap()
        .pk
        .to_base64();
    let source = Source::new(base, TrustedKeys::new([keys.as_str()]).unwrap(), true).unwrap();
    assert!(matches!(source.latest(&Version::new(1, 0, 0), now()), Err(Trouble::Offline)));
}
