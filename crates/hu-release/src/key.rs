//! The public half of the release key. See `docs/keys.md`.

/// Base64 minisign public keys that may sign a release of the app. Empty until
/// the maintainer makes one, and until then every release is refused. The
/// secret half never comes near this repository.
pub const RELEASE_KEYS: &[&str] = &[];
