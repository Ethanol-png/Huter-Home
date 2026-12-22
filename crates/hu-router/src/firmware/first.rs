//! The image for a router that still has its maker's software.
//!
//! Nothing on such a router can tell Hüter what it is, so the label under it
//! decides. Hüter stops at a checked file: installing it happens on the
//! router's own update page, by the person.

use std::path::Path;

use super::{FactoryImage, ImageError, ReleaseError, Source, SourceError, TrustedKey};
use crate::device::{LabelError, check_label};

#[derive(Debug, thiserror::Error)]
pub enum FirstError {
    #[error(transparent)]
    Source(#[from] SourceError),
    #[error(transparent)]
    Release(#[from] ReleaseError),
    #[error(transparent)]
    Image(#[from] ImageError),
    #[error(
        "there are several hardware versions of this router; look for the version on the label, \
         such as {example:?}"
    )]
    WhichVersion { example: String },
    #[error(
        "OpenWrt {version} has no router called {typed:?}; an image for a similar one won't do"
    )]
    NotSupported { version: String, typed: String },
}

/// Finds, downloads and checks the first image for the model on the label,
/// such as `TP-Link Archer C7 v2`.
pub fn find_first(
    source: &dyn Source,
    version: &str,
    label: &str,
    folder: &Path,
    progress: &mut dyn FnMut(u64),
) -> Result<FactoryImage, FirstError> {
    let models = source.models(version)?;
    let mut found = None;
    let mut close = None;
    for model in &models {
        match check_label(label, &model.titles) {
            Ok(()) => found = Some(model),
            Err(LabelError::VersionMissing { .. }) => close = Some(model),
            Err(LabelError::OtherModel { .. }) => {}
        }
    }
    let Some(found) = found else {
        return Err(match close.and_then(|m| m.titles.first()) {
            Some(title) => FirstError::WhichVersion { example: title.to_string() },
            None => {
                FirstError::NotSupported { version: version.to_owned(), typed: label.to_owned() }
            }
        });
    };

    let key = TrustedKey::openwrt().map_err(ReleaseError::from)?;
    let release = source.release(version, &found.target, &key)?;
    let build = release.build(&found.id)?;
    // The signed list has the last word about the name, not the overview.
    if check_label(label, build.titles()).is_err() {
        return Err(FirstError::NotSupported {
            version: version.to_owned(),
            typed: label.to_owned(),
        });
    }
    let image = build.factory_image()?;
    let path = source.download(&release, &image.name, folder, progress)?;
    Ok(FactoryImage::check(&path, &build)?)
}
