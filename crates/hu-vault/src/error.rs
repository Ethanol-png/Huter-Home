use std::io;

use hu_crypto::CryptoError;
use thiserror::Error;

/// What can go wrong with a vault. [`VaultError::code`] gives a fixed name
/// that the app uses to look up the plain-words explanation.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum VaultError {
    /// The password, key file or recovery code doesn't open this drive.
    #[error("that password or key doesn't open this drive")]
    WrongSecret,
    /// The drive opens with something else, for example a key file.
    #[error("this drive opens with {0}")]
    WrongKind(&'static str),
    /// The drive also needs an authenticator code or setup key.
    #[error("this drive also needs a code from your authenticator app")]
    NeedsSecondFactor,
    /// This PC doesn't hold the drive's setup key yet.
    #[error("this PC hasn't opened this drive before; type the setup key from your recovery card")]
    NewPc,
    /// The six-digit code was refused.
    #[error(transparent)]
    Code(#[from] hu_crypto::authenticator::CodeError),
    /// Too many wrong codes.
    #[error("too many wrong codes; try again in {wait_seconds} seconds")]
    TooManyTries {
        /// Seconds until the next try is allowed.
        wait_seconds: u64,
    },
    /// The new password is too easy to guess.
    #[error("that password is too easy to guess")]
    WeakPassword,
    /// No vault in this folder.
    #[error("there is no Huter Drive here")]
    NotAVault,
    /// There already is a vault, or something else, in this folder.
    #[error("this folder already has something in it")]
    NotEmpty,
    /// Made by a newer version of Huter.
    #[error("this drive was made by a newer version of Huter")]
    NewerVersion,
    /// Neither copy of the header can be read.
    #[error("the drive's header is damaged")]
    DamagedHeader,
    /// No copy of the file list can be read.
    #[error("the drive's file list is damaged")]
    DamagedIndex,
    /// The stick was pulled out while it was being written to.
    #[error("the drive was unplugged")]
    Unplugged,
    /// A file in the vault was changed, damaged or is missing.
    #[error("{0} is damaged")]
    DamagedFile(String),
    /// Another program has this vault open.
    #[error("this drive is already open in another window or program")]
    InUse,
    /// The vault was opened without permission to write.
    #[error("this drive can't be written to")]
    ReadOnly,
    /// No file with that name.
    #[error("{0} isn't on this drive")]
    NotFound(String),
    /// Something with that name is already there.
    #[error("{0} already exists")]
    Exists(String),
    /// The folder to lock isn't where it was.
    #[error("the folder {0} isn't there any more, so nothing was changed")]
    FolderGone(String),
    /// Something in the folder can't be encrypted.
    #[error("nothing was locked, because of {0}")]
    CantLock(String),
    /// Files were removed from the folder since it was unlocked.
    #[error("{0} files were removed since unlocking; locking removes them from the vault too")]
    WouldRemove(u64),
    /// The person stopped it.
    #[error("stopped")]
    Stopped,
    /// A name that can't be used.
    #[error("that file name can't be used")]
    BadName,
    /// The PC's credential store refused or isn't there.
    #[error("this PC's credential store isn't available: {0}")]
    TrustStore(String),
    /// Encryption settings or typed keys that make no sense.
    #[error(transparent)]
    Crypto(CryptoError),
    /// Reading or writing failed.
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl From<CryptoError> for VaultError {
    fn from(err: CryptoError) -> Self {
        match err {
            CryptoError::Rejected => Self::WrongSecret,
            other => Self::Crypto(other),
        }
    }
}

impl VaultError {
    /// A fixed name for this kind of error. Never changes once released.
    pub fn code(&self) -> &'static str {
        use hu_crypto::authenticator::CodeError;
        match self {
            Self::WrongSecret => "wrong-secret",
            Self::WrongKind(_) => "wrong-kind",
            Self::NeedsSecondFactor => "needs-second-factor",
            Self::NewPc => "new-pc",
            Self::Code(CodeError::NotSixDigits) => "code-shape",
            Self::Code(CodeError::Wrong) => "code-wrong",
            Self::Code(CodeError::AlreadyUsed) => "code-used",
            Self::TooManyTries { .. } => "too-many-tries",
            Self::WeakPassword => "weak-password",
            Self::NotAVault => "not-a-vault",
            Self::NotEmpty => "not-empty",
            Self::NewerVersion => "newer-version",
            Self::DamagedHeader => "damaged-header",
            Self::DamagedIndex => "damaged-index",
            Self::Unplugged => "unplugged",
            Self::DamagedFile(_) => "damaged-file",
            Self::InUse => "in-use",
            Self::ReadOnly => "read-only",
            Self::NotFound(_) => "not-found",
            Self::Exists(_) => "exists",
            Self::BadName => "bad-name",
            Self::FolderGone(_) => "folder-gone",
            Self::CantLock(_) => "cant-lock",
            Self::WouldRemove(_) => "would-remove",
            Self::Stopped => "stopped",
            Self::TrustStore(_) => "trust-store",
            Self::Crypto(_) => "bad-input",
            Self::Io(err) => match err.kind() {
                io::ErrorKind::StorageFull => "drive-full",
                io::ErrorKind::FileTooLarge => "file-too-large",
                io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                    "no-permission"
                }
                _ => "io",
            },
        }
    }
}

/// Shorthand used across this crate.
pub type Result<T> = std::result::Result<T, VaultError>;
