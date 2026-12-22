//! Decides whether a downloaded release or rule bundle may be used.
//!
//! A release is a manifest, a minisign signature over the manifest's exact
//! bytes, and the files the manifest lists. [`verify`] checks the signature
//! before it reads anything else, then refuses manifests that are for something
//! else, too old, or expired. [`VerifiedManifest::check_file`] then checks each
//! file. Downloading is somebody else's job: this crate has no network access.
//!
//! [`openwrt`] does the same for the signature on OpenWrt's own releases.
//!
//! If anything is wrong, the answer is an error and the installed version stays.

mod manifest;
pub mod openwrt;
mod verify;

pub use manifest::{FileEntry, Kind, Manifest};
pub use verify::{Installed, Intent, TrustedKeys, UpdateError, VerifiedManifest, verify};
