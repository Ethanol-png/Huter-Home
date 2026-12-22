use semver::Version;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// What a manifest is for. A key and a manifest for one can't be used for the
/// other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    App,
    Rules,
}

/// The signed description of a release. The format is in
/// `docs/formats/update-manifest.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: u32,
    pub kind: Kind,
    pub channel: String,
    pub version: Version,
    #[serde(with = "time::serde::rfc3339")]
    pub published_at: OffsetDateTime,
    /// After this, the manifest is refused. It stops someone who controls the
    /// download from serving an old release forever.
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    /// A plain file name, without folders.
    pub name: String,
    pub size: u64,
    /// Lower-case hex.
    pub sha256: String,
}
