//! For the maintainer. It writes a release's manifest and checks a signed one.
//! It never signs, and never sees a secret key: signing is `minisign`, on the
//! maintainer's own computer. `docs/releasing.md` has the steps.
//!
//! ```text
//! release-tool manifest <version> <folder> <file>...
//! release-tool check <folder> <public key>
//! ```

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::Path;
use std::process::ExitCode;

use hu_update::{FileEntry, Installed, Intent, Kind, Manifest, TrustedKeys, verify};
use semver::Version;
use sha2::{Digest as _, Sha256};
use time::{Duration, OffsetDateTime};

const MANIFEST: &str = "manifest.json";
/// After this long the release is refused, so that an old one can't be served
/// for ever. Publish a new version, or sign the manifest again, before then.
const GOOD_FOR: Duration = Duration::days(180);

type Problem = Box<dyn std::error::Error>;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let now = OffsetDateTime::now_utc();
    let done = match arguments[..] {
        ["manifest", version, folder, ref files @ ..] if !files.is_empty() => {
            write_manifest(version, Path::new(folder), files, now)
        }
        ["check", folder, key] => check(Path::new(folder), key, now),
        _ => Err("use: release-tool manifest <version> <folder> <file>... \
                  or: release-tool check <folder> <public key>"
            .into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn write_manifest(
    version: &str,
    folder: &Path,
    files: &[&str],
    now: OffsetDateTime,
) -> Result<(), Problem> {
    let now = now.replace_nanosecond(0)?;
    let files = files
        .iter()
        .map(|name| {
            let mut file = File::open(folder.join(name))?;
            let mut hasher = Sha256::new();
            let mut buffer = vec![0; 64 * 1024];
            let mut size = 0;
            loop {
                let read = file.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                hasher.update(&buffer[..read]);
                size += read as u64;
            }
            let sha256 = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
            Ok(FileEntry { name: (*name).to_owned(), size, sha256 })
        })
        .collect::<io::Result<_>>()?;
    let manifest = Manifest {
        schema: 1,
        kind: Kind::App,
        channel: "stable".to_owned(),
        version: version.parse()?,
        published_at: now,
        expires_at: now + GOOD_FOR,
        files,
    };
    fs::write(folder.join(MANIFEST), serde_json::to_vec_pretty(&manifest)?)?;
    Ok(())
}

/// The same checks Hüter makes, on every file of the release.
fn check(folder: &Path, key: &str, now: OffsetDateTime) -> Result<(), Problem> {
    let manifest = fs::read(folder.join(MANIFEST))?;
    let signature = fs::read_to_string(folder.join(format!("{MANIFEST}.minisig")))?;
    let installed =
        Installed { kind: Kind::App, channel: "stable".to_owned(), version: Version::new(0, 0, 0) };
    let keys = TrustedKeys::new([key])?;
    let verified = verify(&manifest, &signature, &keys, &installed, &Intent::Update, now)?;
    for file in &verified.manifest().files {
        verified.check_file(&file.name, File::open(folder.join(&file.name))?)?;
        println!("{} is as signed", file.name);
    }
    println!("Version {} is good.", verified.manifest().version);
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::io::Cursor;

    use super::*;

    #[test]
    fn a_manifest_it_writes_passes_its_check_once_signed_and_not_after_a_change() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        fs::write(folder.join("hueter-home-setup.exe"), "a stand-in").unwrap();
        let now = OffsetDateTime::now_utc();
        write_manifest("1.2.0", folder, &["hueter-home-setup.exe"], now).unwrap();

        let keys = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::SlhDsa)
            .unwrap();
        let manifest = fs::read(folder.join(MANIFEST)).unwrap();
        let signature = minisign::sign(None, &keys.sk, Cursor::new(manifest), None, None).unwrap();
        fs::write(folder.join("manifest.json.minisig"), signature.into_string()).unwrap();

        check(folder, &keys.pk.to_base64(), now).unwrap();
        fs::write(folder.join("hueter-home-setup.exe"), "another one").unwrap();
        assert!(check(folder, &keys.pk.to_base64(), now).is_err());
    }
}
