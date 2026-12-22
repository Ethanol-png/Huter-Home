//! Finding and checking OpenWrt firmware.
//!
//! The wrong image can break a router for good, so an image has to pass every
//! one of these before [`crate::flash`] accepts it:
//!
//! 1. OpenWrt signed the list of checksums ([`hu_update::openwrt`]).
//! 2. The list is for the version and chip family that was asked for
//!    ([`Release::verified`]).
//! 3. Exactly one build belongs to this router's board name ([`Release::build_for`]).
//! 4. The downloaded file has the size and checksum from the signed list.
//! 5. The file itself says it is for this board ([`metadata`]).
//!
//! The types make the order hard to get wrong: a [`VerifiedImage`] can only be
//! made by going through all of it.

pub mod metadata;
pub mod source;

mod first;
mod image;
mod release;

pub use first::{FirstError, find_first};
pub use hu_update::openwrt::{SignatureError, TrustedKey};
pub use image::{CheckedFile, FactoryImage, ImageError, VerifiedImage};
pub use release::{Build, Checksums, Image, ImageKind, Release, ReleaseError, Title};
pub use source::{Mirror, Model, Source, SourceError};
