use thiserror::Error;

/// What can go wrong inside this crate.
///
/// The variants never carry secrets, and [`CryptoError::Rejected`] does not
/// say *why* something failed to decrypt, because the reason would only help
/// an attacker.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CryptoError {
    /// Wrong key, or the data was changed or damaged.
    #[error("wrong key, or the data was changed or damaged")]
    Rejected,
    /// The encrypted data stops before its end marker.
    #[error("the encrypted data is cut short")]
    Truncated,
    /// Settings read from a file are outside the range this version accepts.
    #[error("unsupported or unsafe setting: {0}")]
    Unsupported(&'static str),
    /// Something the user typed isn't in the right shape.
    #[error("{0}")]
    Malformed(&'static str),
    /// The operating system could not supply random numbers.
    #[error("the system random number generator failed")]
    NoRandomness,
}

/// Shorthand used across this crate.
pub type Result<T> = std::result::Result<T, CryptoError>;
