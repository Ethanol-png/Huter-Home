//! Logins to other devices at home, such as the router. Those devices decide
//! which method they understand, so some of it is old.

use base64::Engine;
use md5::{Digest, Md5};
use sha_crypt::{Algorithm, Params, PasswordHasher, ShaCrypt};
use zeroize::Zeroizing;

use crate::keys::random_array;
use crate::{CryptoError, Key32, Result};

/// 256 random bits as text, for a login that a program uses and nobody types.
pub fn random_secret() -> Result<Zeroizing<String>> {
    let secret = Key32::random()?;
    Ok(Zeroizing::new(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(secret.expose())))
}

/// The hash of a [`random_secret`] in the form that Linux devices store.
///
/// It uses few rounds, because a small router computes it at every login. That
/// is enough for 256 random bits, and never for a password a person chose.
pub fn hash_random_secret(secret: &str) -> Result<String> {
    let params = Params::new(1000).map_err(|_| CryptoError::Unsupported("rounds"))?;
    // 12 bytes become the 16 characters that this format uses.
    ShaCrypt::new(Algorithm::Sha512Crypt, params)
        .hash_password_with_salt(secret.as_bytes(), &random_array::<12>()?)
        .map(|hash| hash.to_string())
        .map_err(|_| CryptoError::Malformed("the secret can't be hashed"))
}

/// MD5 as text, for HTTP digest logins (RFC 7616).
///
/// MD5 is broken and protects nothing. Some routers know no other way to log in
/// without sending the password itself. Use it for nothing else, and only inside
/// an encrypted connection.
pub fn digest_login_md5(text: &str) -> String {
    data_encoding::HEXLOWER.encode(&Md5::digest(text))
}

#[cfg(test)]
mod tests {
    use sha_crypt::PasswordVerifier;

    use super::*;

    #[test]
    fn a_secret_fits_its_hash_and_no_other() {
        let (secret, other) = (random_secret().unwrap(), random_secret().unwrap());
        let hash = hash_random_secret(&secret).unwrap();
        // The form the router's agent asks for.
        let parts: Vec<&str> = hash.split('$').collect();
        assert_eq!((parts[1], parts[2]), ("6", "rounds=1000"));
        assert_eq!((parts[3].len(), parts[4].len()), (16, 86));

        let check = |secret: &str| {
            let hash = sha_crypt::PasswordHashRef::new(&hash).unwrap();
            ShaCrypt::default().verify_password(secret.as_bytes(), hash).is_ok()
        };
        assert!(check(&secret));
        assert!(!check(&other));
    }

    #[test]
    fn matches_the_example_in_the_standard() {
        // RFC 2617, section 3.5.
        assert_eq!(
            digest_login_md5("Mufasa:testrealm@host.com:Circle Of Life"),
            "939e7578ed9e3c518a452acee763bce9"
        );
    }
}
