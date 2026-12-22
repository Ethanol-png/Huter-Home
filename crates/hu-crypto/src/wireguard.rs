//! Keys for the home VPN. WireGuard itself runs in the router and the phone;
//! this only makes the keys for it, as base64 text the way WireGuard wants them.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use crate::{Key32, Result};

/// The keys of one device.
pub struct KeyPair {
    /// For the device only.
    pub private: Zeroizing<String>,
    /// For the other side.
    pub public: String,
}

impl KeyPair {
    /// A fresh pair.
    pub fn random() -> Result<Self> {
        let secret = StaticSecret::from(*Key32::random()?.expose());
        Ok(Self {
            private: Zeroizing::new(BASE64.encode(secret.as_bytes())),
            public: BASE64.encode(PublicKey::from(&secret)),
        })
    }
}

/// A secret that both sides share on top of their key pairs. It keeps recorded
/// traffic safe if a quantum computer breaks the key pairs one day.
pub fn preshared_key() -> Result<Zeroizing<String>> {
    Ok(Zeroizing::new(BASE64.encode(Key32::random()?.expose())))
}

/// Whether `text` has the form of a WireGuard key.
pub fn is_key(text: &str) -> bool {
    text.len() == 44 && BASE64.decode(text).is_ok_and(|key| key.len() == 32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_the_public_key_that_belongs_to_the_private_one() {
        // The first test vector of RFC 7748, section 6.1.
        let private: [u8; 32] =
            hex::decode("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a")
                .unwrap()
                .try_into()
                .unwrap();
        let public = PublicKey::from(&StaticSecret::from(private));
        assert_eq!(
            hex::encode(public.as_bytes()),
            "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a"
        );

        let pair = KeyPair::random().unwrap();
        let bytes: [u8; 32] = BASE64.decode(&*pair.private).unwrap().try_into().unwrap();
        assert_eq!(pair.public, BASE64.encode(PublicKey::from(&StaticSecret::from(bytes))));
        assert_ne!(pair.public, KeyPair::random().unwrap().public);
    }

    #[test]
    fn knows_a_key_when_it_sees_one() {
        assert!(is_key(&preshared_key().unwrap()));
        for wrong in ["", "short", &"A".repeat(44), "not base64 but exactly forty-four letters!!"] {
            assert!(!is_key(wrong), "{wrong}");
        }
    }
}
