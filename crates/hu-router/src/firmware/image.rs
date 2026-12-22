//! Downloaded images, after all checks.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::metadata::{Metadata, MetadataError, TAIL};
use super::release::{Build, Image, ReleaseError, Title};
use crate::device::RouterIdentity;

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error(transparent)]
    Release(#[from] ReleaseError),
    #[error("the file can't be read")]
    Read(#[from] io::Error),
    #[error("the download is damaged or was changed")]
    WrongChecksum,
    #[error(transparent)]
    Label(#[from] MetadataError),
    #[error("the image is for {}, not for {board}", .made_for.join(", "))]
    WrongRouter { board: String, made_for: Vec<String> },
    #[error("this router can't take the image from its own update page: {0}")]
    NeedsReinstall(String),
}

/// A file on this PC whose size and checksum match the signed list.
///
/// The open file is kept, so the bytes that are sent are the bytes that were
/// checked, whatever happens to the path afterwards.
#[derive(Debug)]
pub struct CheckedFile {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub sha256: [u8; 32],
    file: File,
}

impl CheckedFile {
    fn open(path: &Path, build: &Build<'_>, image: &Image) -> Result<Self, ImageError> {
        let sha256 = build.checksum(image)?;
        let mut file = File::open(path)?;
        if file.metadata()?.len() != image.size {
            return Err(ImageError::WrongChecksum);
        }
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 64 * 1024];
        loop {
            match file.read(&mut buffer)? {
                0 => break,
                n => hash.update(&buffer[..n]),
            }
        }
        if hash.finalize().as_slice() != sha256 {
            return Err(ImageError::WrongChecksum);
        }
        Ok(Self { name: image.name.clone(), path: path.to_owned(), size: image.size, sha256, file })
    }

    fn label(&mut self) -> Result<Metadata, ImageError> {
        self.file.seek(SeekFrom::Start(self.size.saturating_sub(TAIL)))?;
        let mut tail = Vec::new();
        (&mut self.file).take(TAIL).read_to_end(&mut tail)?;
        Ok(Metadata::from_tail(&tail)?)
    }

    /// The checked bytes, from the start.
    pub fn reader(&self) -> io::Result<File> {
        let mut file = self.file.try_clone()?;
        file.seek(SeekFrom::Start(0))?;
        Ok(file)
    }
}

/// An update image that passed every check for one particular router.
#[derive(Debug)]
pub struct VerifiedImage {
    pub file: CheckedFile,
    pub router: RouterIdentity,
    pub titles: Vec<Title>,
    pub version: String,
    pub revision: String,
}

impl VerifiedImage {
    pub fn check(
        path: &Path,
        build: &Build<'_>,
        router: &RouterIdentity,
    ) -> Result<Self, ImageError> {
        let image = build.update_image(router)?;
        let mut file = CheckedFile::open(path, build, image)?;

        if !build.release().is_generic() {
            let label = file.label()?;
            if !label.fits(&router.board) || !build.supports(&router.board) {
                return Err(ImageError::WrongRouter {
                    board: router.board.clone(),
                    made_for: label.boards().to_vec(),
                });
            }
            // OpenWrt checks the full number on the router as well.
            if label.major() != "1" {
                return Err(ImageError::NeedsReinstall(
                    label.compat_message.unwrap_or_else(|| "the storage layout changed".into()),
                ));
            }
        }
        Ok(Self {
            file,
            router: router.clone(),
            titles: build.titles().to_vec(),
            version: build.release().version.clone(),
            revision: build.release().revision.clone(),
        })
    }
}

/// An image for the maker's own update page, for a router that doesn't run
/// OpenWrt yet. Hüter checks it and saves it; the person uploads it.
#[derive(Debug)]
pub struct FactoryImage {
    pub file: CheckedFile,
    pub build: String,
    pub titles: Vec<Title>,
}

impl FactoryImage {
    pub fn check(path: &Path, build: &Build<'_>) -> Result<Self, ImageError> {
        let file = CheckedFile::open(path, build, build.factory_image()?)?;
        Ok(Self { file, build: build.id.to_owned(), titles: build.titles().to_vec() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firmware::release::tests::{hex, release, router};

    const LABELLED: &[u8] = include_bytes!("../../tests/data/fwtool-labelled.bin");

    fn setup(content: &[u8], board: &str) -> (tempfile::TempDir, PathBuf, super::super::Release) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.bin");
        std::fs::write(&path, content).unwrap();
        let id = board.replace(',', "_");
        let release = release(
            "ath79/generic",
            serde_json::json!({ id: {
                "supported_devices": [board],
                "titles": [],
                "images": [{"name": "image.bin", "type": "sysupgrade", "filesystem": "squashfs",
                    "size": content.len(), "sha256": hex(&Sha256::digest(content))}],
            }}),
        );
        (dir, path, release)
    }

    #[test]
    fn accepts_an_image_made_for_this_router() {
        let (_dir, path, release) = setup(LABELLED, "tplink,archer-c7-v2");
        let me = router("tplink,archer-c7-v2");
        let image = VerifiedImage::check(&path, &release.build_for(&me).unwrap(), &me).unwrap();
        assert_eq!(image.version, "25.12.7");
    }

    #[test]
    fn refuses_an_image_whose_own_label_names_another_router() {
        // The signed list says v5, the file itself says v2. Neither wins.
        let (_dir, path, release) = setup(LABELLED, "tplink,archer-c7-v5");
        let me = router("tplink,archer-c7-v5");
        let result = VerifiedImage::check(&path, &release.build_for(&me).unwrap(), &me);
        assert!(matches!(result, Err(ImageError::WrongRouter { .. })));
    }

    #[test]
    fn refuses_an_image_without_a_label() {
        let (_dir, path, release) = setup(b"no label here, just bytes", "tplink,archer-c7-v2");
        let me = router("tplink,archer-c7-v2");
        let result = VerifiedImage::check(&path, &release.build_for(&me).unwrap(), &me);
        assert!(matches!(result, Err(ImageError::Label(MetadataError::Missing))));
    }

    #[test]
    fn refuses_a_changed_or_cut_off_file() {
        let (_dir, path, release) = setup(LABELLED, "tplink,archer-c7-v2");
        let me = router("tplink,archer-c7-v2");
        let build = release.build_for(&me).unwrap();

        let mut bad = LABELLED.to_vec();
        bad[10] ^= 1;
        std::fs::write(&path, &bad).unwrap();
        assert!(matches!(VerifiedImage::check(&path, &build, &me), Err(ImageError::WrongChecksum)));

        std::fs::write(&path, &LABELLED[..LABELLED.len() - 1]).unwrap();
        assert!(matches!(VerifiedImage::check(&path, &build, &me), Err(ImageError::WrongChecksum)));
    }

    #[test]
    fn sends_the_bytes_that_were_checked_even_if_the_file_is_replaced() {
        let (dir, path, release) = setup(LABELLED, "tplink,archer-c7-v2");
        let me = router("tplink,archer-c7-v2");
        let image = VerifiedImage::check(&path, &release.build_for(&me).unwrap(), &me).unwrap();

        let other = dir.path().join("other");
        std::fs::write(&other, b"evil").unwrap();
        std::fs::rename(&other, &path).unwrap();

        let mut sent = Vec::new();
        image.file.reader().unwrap().read_to_end(&mut sent).unwrap();
        assert_eq!(sent, LABELLED);
    }
}
