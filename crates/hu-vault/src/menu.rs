//! The two menus shown wherever Huter encrypts something.
//!
//! The words live here, once, so that the app, the command line and other
//! modules offer the same choices and make the same promises. Every choice
//! says what it protects against *and* where that ends.

use hu_crypto::Cipher;
use serde::Serialize;

use crate::Method;

/// One line in a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Choice {
    /// The value to pass back, for example `password-authenticator`.
    pub id: &'static str,
    /// The name in the menu.
    pub label: &'static str,
    /// One line below the name.
    pub detail: &'static str,
    /// A short tag, such as "Recommended".
    pub tag: Option<&'static str>,
    /// What it protects against.
    pub protects: &'static str,
    /// Where the protection ends, or what the person has to take care of.
    pub limit: &'static str,
}

/// The "Encryption type" menu: what opens the drive.
pub const TYPES: [Choice; 4] = [
    Choice {
        id: "password-authenticator",
        label: "Password + Google Authenticator",
        detail: "Your password and a 6-digit code from your phone.",
        tag: Some("Recommended"),
        protects: "Someone who steals or copies the stick can't open it, even if they know your \
                   password.",
        limit: "The first time you use another PC, you type the setup key from your recovery card \
                instead of a code. On a PC you trust, the app checks the code, so it can't stop \
                malware that is already there.",
    },
    Choice {
        id: "password",
        label: "Password",
        detail: "One long password, on any PC.",
        tag: Some("Simplest"),
        protects: "If the stick is lost or stolen, nobody can read your files without the password.",
        limit: "Someone with a copy of the stick can keep guessing for years, so the password has \
                to be long. Anyone who learns it can open the drive.",
    },
    Choice {
        id: "post-quantum",
        label: "Post-quantum key",
        detail: "A key file you keep somewhere else, with its own passphrase.",
        tag: None,
        protects: "Someone who copies the drive today shouldn't be able to open it later with a \
                   quantum computer. It also lets you make a drive that only someone else's key \
                   opens.",
        limit: "Don't keep the key file on the same stick. A drive with a long password is already \
                expected to hold up against quantum computers, so pick this for the key file, not \
                because a password is broken.",
    },
    Choice {
        id: "post-quantum-authenticator",
        label: "Post-quantum key + Google Authenticator",
        detail: "The key file, its passphrase and a 6-digit code.",
        tag: Some("Most steps"),
        protects: "Someone needs the stick, your key file, its passphrase and your setup key to \
                   get in.",
        limit: "This has the most to look after. Keep the recovery card safe: it opens the drive \
                when the key file or phone is lost.",
    },
];

/// The "Cipher" menu: how the files are scrambled.
pub const CIPHERS: [Choice; 3] = [
    Choice {
        id: "xchacha20-poly1305",
        label: "XChaCha20-Poly1305",
        detail: "Fast on every PC, old or new.",
        tag: Some("Recommended"),
        protects: "Keeps files secret and notices any change. Uses a 256-bit key.",
        limit: "Slower than AES on PCs with AES hardware. The library had an independent audit in 2020.",
    },
    Choice {
        id: "aes-256-gcm",
        label: "AES-256-GCM",
        detail: "The US government standard. Fastest on most newer PCs.",
        tag: None,
        protects: "Keeps files secret and notices any change. Uses a 256-bit key.",
        limit: "Slow on PCs without AES hardware. The library had an independent audit in 2020.",
    },
    Choice {
        id: "aes-256-gcm-siv",
        label: "AES-256-GCM-SIV",
        detail: "Like AES-256-GCM, and more forgiving if something goes wrong inside.",
        tag: None,
        protects: "Keeps files secret and notices any change. Uses a 256-bit key.",
        limit: "A little slower to write. Only the parts it shares with AES-256-GCM were audited.",
    },
];

impl Method {
    /// The name used in files, menus and settings.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::PasswordAuthenticator => "password-authenticator",
            Self::PostQuantum => "post-quantum",
            Self::PostQuantumAuthenticator => "post-quantum-authenticator",
        }
    }

    /// Looks a method up by [`Method::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    /// Its line in the menu.
    pub fn choice(self) -> &'static Choice {
        find(&TYPES, self.id())
    }
}

/// The menu line for a cipher.
pub fn cipher_choice(cipher: Cipher) -> &'static Choice {
    find(&CIPHERS, cipher.id())
}

fn find(menu: &'static [Choice], id: &str) -> &'static Choice {
    menu.iter().find(|c| c.id == id).unwrap_or(&menu[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_and_code_offer_the_same_things() {
        for choice in TYPES {
            let method = Method::from_id(choice.id).unwrap();
            assert_eq!(method.choice(), &choice);
            assert_eq!(serde_json::to_value(method).unwrap(), choice.id);
        }
        for choice in CIPHERS {
            let cipher = Cipher::from_id(choice.id).unwrap();
            assert_eq!(cipher_choice(cipher), &choice);
            assert_eq!(serde_json::to_value(cipher).unwrap(), choice.id);
        }
        assert_eq!(TYPES.len(), Method::ALL.len());
        assert_eq!(CIPHERS.len(), Cipher::ALL.len());
    }

    #[test]
    fn no_promise_goes_too_far() {
        for choice in TYPES.iter().chain(&CIPHERS) {
            let text =
                format!("{}{}{}", choice.detail, choice.protects, choice.limit).to_lowercase();
            for word in ["unbreakable", "military", "quantum-proof", "100%", "impossible"] {
                assert!(!text.contains(word), "{}: {word}", choice.id);
            }
        }
    }
}
