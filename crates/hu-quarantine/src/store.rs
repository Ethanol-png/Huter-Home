use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use hu_crypto::stream::{OpenReader, SealWriter};
use hu_crypto::{Cipher, Key32};
use hu_scan::Detection;
use hu_scan::hashes::{Sha, from_hex, to_hex};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::item::{Item, State};
use crate::{ItemId, os};

const VERSION: u32 = 1;
const KEY: &str = "key";
const ITEM: &str = "item.json";
const CONTENT: &str = "content.huq";
const CIPHER: Cipher = Cipher::XChaCha20Poly1305;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the file has changed since it was scanned")]
    Changed,
    #[error("another file is in its old place")]
    Taken,
    #[error("the folder it came from is gone")]
    FolderGone,
    #[error("it isn't in quarantine any more")]
    Unknown,
    #[error("the copy in quarantine is damaged")]
    Damaged,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// What to do when a file's old place has been taken by a new file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IfTaken {
    #[default]
    Stop,
    /// Restore next to it as "name (restored).ext".
    KeepBoth,
}

pub struct Quarantine {
    folder: PathBuf,
    key: Key32,
}

impl Quarantine {
    /// Opens the quarantine, making it on first use.
    pub fn open(folder: &Path) -> io::Result<Self> {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(folder)?;
        let folder = fs::canonicalize(folder)?;
        let key = load_key(&folder)?;
        Ok(Self { folder, key })
    }

    /// Scans leave this folder out.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Moves a file into quarantine, if it is still the one that was scanned.
    pub fn add(&self, path: &Path, sha256: &str, detections: &[Detection]) -> Result<Item, Error> {
        let expected = from_hex(sha256).ok_or(Error::Changed)?;
        // Keep the real folder, so that a restore can't be led elsewhere by a
        // link that is put on the way later.
        let path = real_path(path)?;
        let mut file = os::open(&path)?;
        let (id, folder) = self.new_folder()?;
        let kept = self.keep(&mut file, id, &folder, &path, expected, detections);
        let item = match kept {
            Ok(item) => item,
            Err(error) => {
                // Nothing was taken away yet.
                let _ = fs::remove_dir_all(&folder);
                return Err(error);
            }
        };
        if let Err(error) = os::remove(&path, file) {
            // Still where it was, so it isn't in quarantine.
            let _ = fs::remove_dir_all(&folder);
            return Err(error.into());
        }
        Ok(item)
    }

    /// Writes the encrypted copy and its description, and reads the copy back.
    fn keep(
        &self,
        file: &mut File,
        id: ItemId,
        folder: &Path,
        path: &Path,
        expected: Sha,
        detections: &[Detection],
    ) -> Result<Item, Error> {
        let target = OpenOptions::new().write(true).create_new(true).open(folder.join(CONTENT))?;
        let mut sealed = SealWriter::new(target, CIPHER, &self.key, &context(id))?;
        file.seek(SeekFrom::Start(0))?;
        let (sha, bytes) = copy(file, &mut sealed)?;
        sealed.finish()?.sync_all()?;
        if sha != expected {
            return Err(Error::Changed);
        }
        let item = Item {
            version: VERSION,
            id,
            path: path.to_owned(),
            bytes,
            sha256: to_hex(&sha),
            detections: detections.to_vec(),
            since: OffsetDateTime::now_utc(),
        };
        self.unseal(&item, &mut io::sink())?;
        let mut description =
            OpenOptions::new().write(true).create_new(true).open(folder.join(ITEM))?;
        description.write_all(&serde_json::to_vec_pretty(&item).map_err(io::Error::from)?)?;
        description.sync_all()?;
        os::sync_folder(folder)?;
        os::sync_folder(&self.folder)?;
        Ok(item)
    }

    /// Everything in quarantine, newest first. An item whose description is
    /// damaged is left out here but never deleted.
    pub fn items(&self) -> io::Result<Vec<(Item, State)>> {
        let mut items = Vec::new();
        for entry in fs::read_dir(&self.folder)? {
            let name = entry?.file_name();
            let Some(id) = name.to_str().and_then(|name| name.parse().ok()) else { continue };
            if let Ok(item) = self.item(id) {
                let state = if still_there(&item) { State::StillThere } else { State::Held };
                items.push((item, state));
            }
        }
        items.sort_by(|(a, _), (b, _)| b.since.cmp(&a.since).then(a.id.cmp(&b.id)));
        Ok(items)
    }

    pub fn item(&self, id: ItemId) -> Result<Item, Error> {
        let text = match fs::read(self.place(id).join(ITEM)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(Error::Unknown),
            Err(error) => return Err(error.into()),
        };
        let item: Item = serde_json::from_slice(&text).map_err(|_| Error::Damaged)?;
        if item.version == VERSION && item.id == id { Ok(item) } else { Err(Error::Damaged) }
    }

    /// Puts a file back and returns where it is now. Never replaces a file.
    pub fn restore(&self, id: ItemId, if_taken: IfTaken) -> Result<PathBuf, Error> {
        let item = self.item(id)?;
        let folder = item.path.parent().ok_or(Error::FolderGone)?;
        // If any folder on the way is a link now, this is another place.
        if !fs::canonicalize(folder).is_ok_and(|real| real == folder) {
            return Err(Error::FolderGone);
        }
        if still_there(&item) {
            // A move that was cut short. The file never left.
            self.forget(id)?;
            return Ok(item.path);
        }
        let (target, mut file) = create(&item.path, if_taken)?;
        let written = self.unseal(&item, &mut file).and_then(|()| Ok(file.sync_all()?));
        drop(file);
        if let Err(error) = written {
            fs::remove_file(&target)?;
            return Err(error);
        }
        os::sync_folder(folder)?;
        self.forget(id)?;
        Ok(target)
    }

    /// Deletes a file for good.
    pub fn delete(&self, id: ItemId) -> Result<(), Error> {
        self.item(id)?;
        self.forget(id)
    }

    fn forget(&self, id: ItemId) -> Result<(), Error> {
        Ok(fs::remove_dir_all(self.place(id))?)
    }

    /// Decrypts an item, and checks that it is what went in.
    fn unseal(&self, item: &Item, to: &mut impl Write) -> Result<(), Error> {
        let sealed = File::open(self.place(item.id).join(CONTENT)).map_err(|_| Error::Damaged)?;
        let mut content = OpenReader::new(sealed, CIPHER, &self.key, &context(item.id))
            .map_err(|_| Error::Damaged)?;
        let (sha, bytes) = copy(&mut content, to).map_err(|error| match error.kind() {
            io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => Error::Damaged,
            _ => Error::Io(error),
        })?;
        if to_hex(&sha) == item.sha256 && bytes == item.bytes {
            Ok(())
        } else {
            Err(Error::Damaged)
        }
    }

    fn place(&self, id: ItemId) -> PathBuf {
        self.folder.join(id.to_string())
    }

    fn new_folder(&self) -> Result<(ItemId, PathBuf), Error> {
        let random = random_key()?;
        let mut half = [0; 16];
        half.copy_from_slice(&random.expose()[..16]);
        let id = ItemId(u128::from_be_bytes(half));
        let folder = self.place(id);
        fs::create_dir(&folder)?;
        Ok((id, folder))
    }
}

/// Ties the encrypted copy to its item, so that two can't be swapped.
fn context(id: ItemId) -> Vec<u8> {
    format!("huter quarantine v1 {id}").into_bytes()
}

fn random_key() -> io::Result<Key32> {
    Key32::random().map_err(io::Error::other)
}

fn load_key(folder: &Path) -> io::Result<Key32> {
    let path = folder.join(KEY);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => {
            let key = random_key()?;
            file.write_all(key.expose())?;
            file.sync_all()?;
            os::sync_folder(folder)?;
            Ok(key)
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            Key32::from_slice(&fs::read(&path)?)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "its key is damaged"))
        }
        Err(error) => Err(error),
    }
}

/// The path with every link in its folders resolved, but not the file itself.
fn real_path(path: &Path) -> io::Result<PathBuf> {
    match (path.parent(), path.file_name()) {
        (Some(folder), Some(name)) => Ok(fs::canonicalize(folder)?.join(name)),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

fn still_there(item: &Item) -> bool {
    os::open(&item.path)
        .and_then(|mut file| copy(&mut file, &mut io::sink()))
        .is_ok_and(|(sha, _)| to_hex(&sha) == item.sha256)
}

/// Copies everything and returns its fingerprint and length.
fn copy(from: &mut impl Read, to: &mut impl Write) -> io::Result<(Sha, u64)> {
    let mut buffer = vec![0; 64 * 1024];
    let (mut hasher, mut bytes) = (Sha256::new(), 0);
    loop {
        let read = match from.read(&mut buffer) {
            Ok(0) => return Ok((hasher.finalize().into(), bytes)),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        hasher.update(&buffer[..read]);
        to.write_all(&buffer[..read])?;
        bytes += read as u64;
    }
}

fn create(path: &Path, if_taken: IfTaken) -> Result<(PathBuf, File), Error> {
    let new = |path: &Path| OpenOptions::new().write(true).create_new(true).open(path);
    match new(path) {
        Ok(file) => return Ok((path.to_owned(), file)),
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error.into()),
        Err(_) if if_taken == IfTaken::Stop => return Err(Error::Taken),
        Err(_) => {}
    }
    for number in 1..100 {
        let path = path.with_file_name(beside(path, number));
        match new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(Error::Taken)
}

fn beside(path: &Path, number: u32) -> std::ffi::OsString {
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(if number == 1 { " (restored)".to_owned() } else { format!(" (restored {number})") });
    if let Some(extension) = path.extension() {
        name.push(".");
        name.push(extension);
    }
    name
}
