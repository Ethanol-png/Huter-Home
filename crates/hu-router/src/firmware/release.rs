//! One release folder: its signed checksums and the builds in it.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use super::signature::{SignatureError, TrustedKey};
use crate::device::RouterIdentity;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReleaseError {
    #[error(transparent)]
    Signature(#[from] SignatureError),
    #[error("the release list doesn't match its signed checksum")]
    WrongChecksum,
    #[error("the release list can't be read")]
    Unreadable,
    #[error("this list is for {found}, not {wanted}")]
    WrongFolder { wanted: String, found: String },
    #[error("OpenWrt has no build for {board}")]
    NoBuild { board: String },
    #[error("more than one build claims to be for {board}: {}", .builds.join(", "))]
    Ambiguous { board: String, builds: Vec<String> },
    #[error("this build has no {0:?} image")]
    NoImage(ImageKind),
    #[error("this PC doesn't say how it starts; install the Hüter agent on it first")]
    UnknownStart,
    #[error("the image {0} is not in the signed list")]
    NotSigned(String),
}

/// The checksum list of a release folder, after its signature was checked.
#[derive(Debug, Clone)]
pub struct Checksums {
    by_name: HashMap<String, [u8; 32]>,
    pub signed_at: OffsetDateTime,
}

impl Checksums {
    pub fn verified(
        list: &[u8],
        signature: &str,
        key: &TrustedKey,
        now: OffsetDateTime,
    ) -> Result<Self, ReleaseError> {
        let signed_at = key.verify(list, signature, now)?;
        let text = std::str::from_utf8(list).map_err(|_| ReleaseError::Unreadable)?;
        let mut by_name = HashMap::new();
        for line in text.lines().filter(|l| !l.is_empty()) {
            let (sum, name) = line.split_once(" *").ok_or(ReleaseError::Unreadable)?;
            let sum = parse_sha256(sum).ok_or(ReleaseError::Unreadable)?;
            if by_name.insert(name.to_owned(), sum).is_some() {
                return Err(ReleaseError::Unreadable);
            }
        }
        Ok(Self { by_name, signed_at })
    }

    pub fn get(&self, name: &str) -> Option<&[u8; 32]> {
        self.by_name.get(name)
    }
}

/// How a build is called on the box and on the label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Title {
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub model: String,
    /// The hardware version, such as "v2". This is the part people get wrong.
    #[serde(default)]
    pub variant: String,
    /// Some builds only have one free text.
    #[serde(default)]
    pub title: String,
}

impl std::fmt::Display for Title {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if !self.title.is_empty() {
            return f.write_str(&self.title);
        }
        let parts = [&self.vendor, &self.model, &self.variant];
        let parts: Vec<&str> =
            parts.into_iter().map(String::as_str).filter(|p| !p.is_empty()).collect();
        f.write_str(&parts.join(" "))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImageKind {
    /// For a router that already runs OpenWrt.
    Sysupgrade,
    /// For the update page of the maker's own firmware.
    Factory,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Image {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub filesystem: Option<String>,
    pub size: u64,
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Profile {
    #[serde(default)]
    supported_devices: Vec<String>,
    #[serde(default)]
    titles: Vec<Title>,
    #[serde(default)]
    images: Vec<Image>,
}

#[derive(Debug, Deserialize)]
struct ProfilesFile {
    version_number: String,
    version_code: String,
    target: String,
    profiles: BTreeMap<String, Profile>,
}

/// A release folder whose contents are all covered by OpenWrt's signature.
#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub revision: String,
    pub target: String,
    checksums: Checksums,
    profiles: BTreeMap<String, Profile>,
}

impl Release {
    /// `version` and `target` are what was asked for. A signed list for
    /// something else is refused, because a mirror could serve an old release
    /// or another chip family under the wrong name.
    pub fn verified(
        checksums: Checksums,
        profiles_json: &[u8],
        version: &str,
        target: &str,
    ) -> Result<Self, ReleaseError> {
        let expected = checksums.get("profiles.json").ok_or(ReleaseError::WrongChecksum)?;
        if Sha256::digest(profiles_json).as_slice() != expected {
            return Err(ReleaseError::WrongChecksum);
        }
        let file: ProfilesFile =
            serde_json::from_slice(profiles_json).map_err(|_| ReleaseError::Unreadable)?;
        if file.version_number != version || file.target != target {
            return Err(ReleaseError::WrongFolder {
                wanted: format!("{version} for {target}"),
                found: format!("{} for {}", file.version_number, file.target),
            });
        }
        Ok(Self {
            version: file.version_number,
            revision: file.version_code,
            target: file.target,
            checksums,
            profiles: file.profiles,
        })
    }

    /// The one build that belongs to a router that runs OpenWrt already.
    pub fn build_for(&self, router: &RouterIdentity) -> Result<Build<'_>, ReleaseError> {
        let board = &router.board;
        if router.target != self.target {
            return Err(ReleaseError::WrongFolder {
                wanted: router.target.clone(),
                found: self.target.clone(),
            });
        }
        if self.is_generic() {
            let (id, profile) = self.profiles.iter().next().ok_or(ReleaseError::Unreadable)?;
            return Ok(Build { release: self, id, profile });
        }

        let id_form = board.replace(',', "_");
        let found: Vec<_> = self
            .profiles
            .iter()
            .filter(|(id, p)| **id == id_form || p.supported_devices.contains(board))
            .collect();
        match found.as_slice() {
            [] => Err(ReleaseError::NoBuild { board: board.clone() }),
            [(id, profile)] => Ok(Build { release: self, id, profile }),
            // Old names are sometimes shared by several revisions. The exact
            // name decides, and if it doesn't, nobody guesses.
            many => many
                .iter()
                .find(|(id, _)| **id == id_form)
                .map(|(id, profile)| Build { release: self, id, profile })
                .ok_or_else(|| ReleaseError::Ambiguous {
                    board: board.clone(),
                    builds: many.iter().map(|(id, _)| (*id).clone()).collect(),
                }),
        }
    }

    /// A build by its OpenWrt name, for a router that doesn't run OpenWrt yet.
    pub fn build(&self, id: &str) -> Result<Build<'_>, ReleaseError> {
        self.profiles
            .get_key_value(id)
            .map(|(id, profile)| Build { release: self, id, profile })
            .ok_or_else(|| ReleaseError::NoBuild { board: id.to_owned() })
    }

    /// All builds in this folder, for a "which router do you have?" list.
    pub fn builds(&self) -> impl Iterator<Item = Build<'_>> {
        self.profiles.iter().map(|(id, profile)| Build { release: self, id, profile })
    }

    /// PCs and virtual machines have one image for every model, and it carries
    /// no label.
    pub(crate) fn is_generic(&self) -> bool {
        let family = self.target.split('/').next().unwrap_or_default();
        matches!(family, "x86" | "armsr")
            && self.profiles.len() == 1
            && self.profiles.values().all(|p| p.supported_devices.is_empty())
    }
}

/// The images for one router model.
#[derive(Debug, Clone, Copy)]
pub struct Build<'a> {
    pub(crate) release: &'a Release,
    pub id: &'a str,
    profile: &'a Profile,
}

impl<'a> Build<'a> {
    pub fn titles(&self) -> &'a [Title] {
        &self.profile.titles
    }

    pub fn release(&self) -> &'a Release {
        self.release
    }

    pub(crate) fn supports(&self, board: &str) -> bool {
        self.profile.supported_devices.iter().any(|d| d == board)
            || self.id == board.replace(',', "_")
    }

    /// The image for an update from OpenWrt, matching how the router stores
    /// its files and how it starts.
    pub fn update_image(&self, router: &RouterIdentity) -> Result<&'a Image, ReleaseError> {
        let kind = match (self.release.is_generic(), router.efi) {
            (false, _) => "sysupgrade",
            (true, Some(false)) => "combined",
            (true, Some(true)) => "combined-efi",
            (true, None) => return Err(ReleaseError::UnknownStart),
        };
        self.pick(kind, Some(&router.filesystem), ImageKind::Sysupgrade)
    }

    /// The image for the maker's own update page.
    pub fn factory_image(&self) -> Result<&'a Image, ReleaseError> {
        self.pick("factory", None, ImageKind::Factory)
    }

    fn pick(
        &self,
        kind: &str,
        filesystem: Option<&str>,
        wanted: ImageKind,
    ) -> Result<&'a Image, ReleaseError> {
        let found: Vec<&Image> = self.profile.images.iter().filter(|i| i.kind == kind).collect();
        let image = match (found.as_slice(), filesystem) {
            ([only], None) => *only,
            (many, Some(fs)) => {
                let mut same =
                    many.iter().filter(|i| i.filesystem.as_deref().is_none_or(|f| f == fs));
                match (same.next(), same.next()) {
                    (Some(image), None) => *image,
                    _ => return Err(ReleaseError::NoImage(wanted)),
                }
            }
            _ => return Err(ReleaseError::NoImage(wanted)),
        };
        // The two lists have to agree. The signed one is what counts.
        if self.checksum(image)? != parse_sha256(&image.sha256).ok_or(ReleaseError::Unreadable)? {
            return Err(ReleaseError::NotSigned(image.name.clone()));
        }
        Ok(image)
    }

    pub(crate) fn checksum(&self, image: &Image) -> Result<[u8; 32], ReleaseError> {
        // Names become file names on this PC.
        let plain = image.name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
            && !image.name.starts_with('.');
        if !plain {
            return Err(ReleaseError::Unreadable);
        }
        self.release
            .checksums
            .get(&image.name)
            .copied()
            .ok_or_else(|| ReleaseError::NotSigned(image.name.clone()))
    }
}

fn parse_sha256(text: &str) -> Option<[u8; 32]> {
    let text = text.as_bytes();
    if text.len() != 64 {
        return None;
    }
    let mut out = [0; 32];
    for (byte, pair) in out.iter_mut().zip(text.chunks_exact(2)) {
        let pair = std::str::from_utf8(pair).ok()?;
        if !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// A release without the signature step, which has its own tests.
    pub(crate) fn release(target: &str, profiles: serde_json::Value) -> Release {
        let mut by_name = HashMap::new();
        for profile in profiles.as_object().unwrap().values() {
            for image in profile["images"].as_array().unwrap() {
                by_name.insert(
                    image["name"].as_str().unwrap().to_owned(),
                    parse_sha256(image["sha256"].as_str().unwrap()).unwrap(),
                );
            }
        }
        let json = serde_json::to_vec(&serde_json::json!({
            "version_number": "25.12.7", "version_code": "r1", "target": target, "profiles": profiles,
        }))
        .unwrap();
        by_name.insert("profiles.json".into(), Sha256::digest(&json).into());
        let checksums = Checksums { by_name, signed_at: OffsetDateTime::UNIX_EPOCH };
        Release::verified(checksums, &json, "25.12.7", target).unwrap()
    }

    pub(crate) fn archer() -> Release {
        let image = |name: &str, kind: &str| {
            serde_json::json!({"name": name, "type": kind, "filesystem": "squashfs",
                "size": 3, "sha256": hex(&Sha256::digest(b"abc"))})
        };
        release(
            "ath79/generic",
            serde_json::json!({
                "tplink_archer-c7-v2": {
                    "supported_devices": ["tplink,archer-c7-v2", "archer-c7"],
                    "titles": [{"vendor": "TP-Link", "model": "Archer C7", "variant": "v2"}],
                    "images": [image("c7-v2-sysupgrade.bin", "sysupgrade"), image("c7-v2-factory.bin", "factory")],
                },
                "tplink_archer-c7-v5": {
                    "supported_devices": ["tplink,archer-c7-v5", "archer-c7"],
                    "titles": [{"vendor": "TP-Link", "model": "Archer C7", "variant": "v5"}],
                    "images": [image("c7-v5-sysupgrade.bin", "sysupgrade")],
                },
            }),
        )
    }

    pub(crate) fn router(board: &str) -> RouterIdentity {
        RouterIdentity {
            board: board.into(),
            model: "TP-Link Archer C7 v2".into(),
            target: "ath79/generic".into(),
            version: "24.10.0".into(),
            revision: "r0".into(),
            filesystem: "squashfs".into(),
            efi: None,
        }
    }

    #[test]
    fn picks_the_build_for_the_exact_hardware_version() {
        let release = archer();
        let build = release.build_for(&router("tplink,archer-c7-v5")).unwrap();
        assert_eq!(build.id, "tplink_archer-c7-v5");
        let image = build.update_image(&router("tplink,archer-c7-v5")).unwrap();
        assert_eq!(image.name, "c7-v5-sysupgrade.bin");
    }

    #[test]
    fn never_guesses_between_two_hardware_versions() {
        let release = archer();
        assert!(matches!(
            release.build_for(&router("archer-c7")).unwrap_err(),
            ReleaseError::Ambiguous { builds, .. } if builds.len() == 2
        ));
    }

    #[test]
    fn refuses_unknown_boards_and_other_chip_families() {
        let release = archer();
        assert!(matches!(
            release.build_for(&router("netgear,r7800")),
            Err(ReleaseError::NoBuild { .. })
        ));
        let mut other = router("tplink,archer-c7-v2");
        other.target = "ramips/mt7621".into();
        assert!(matches!(release.build_for(&other), Err(ReleaseError::WrongFolder { .. })));
    }

    #[test]
    fn refuses_a_list_for_another_version_even_when_it_is_genuine() {
        let json =
            br#"{"version_number":"21.02.0","version_code":"r","target":"x86/64","profiles":{}}"#;
        let checksums = Checksums {
            by_name: HashMap::from([("profiles.json".into(), Sha256::digest(json).into())]),
            signed_at: OffsetDateTime::UNIX_EPOCH,
        };
        assert!(matches!(
            Release::verified(checksums, json, "25.12.7", "x86/64"),
            Err(ReleaseError::WrongFolder { .. })
        ));
    }

    #[test]
    fn a_missing_factory_image_is_an_error_not_a_fallback() {
        let release = archer();
        let v5 = release.build("tplink_archer-c7-v5").unwrap();
        assert_eq!(v5.factory_image().unwrap_err(), ReleaseError::NoImage(ImageKind::Factory));
        let v2 = release.build("tplink_archer-c7-v2").unwrap();
        assert_eq!(v2.factory_image().unwrap().name, "c7-v2-factory.bin");
    }
}
