//! The drive's header: what kind of lock it has, and the locked drive key.
//!
//! ```text
//! HUTER-DRIVE 1\n
//! { ...one line of JSON... }\n
//! mac <base64 HMAC-SHA-256 of the two lines above>\n
//! ```
//!
//! Everything read here comes from a stick anyone could have changed. Until
//! [`Header::open_slot`] succeeds it is only used to decide what to ask for.

use base64::{Engine, prelude::BASE64_STANDARD};
use hu_crypto::{
    Cipher, CryptoError, Key32,
    kdf::{self, KdfParams},
    keys::random_array,
    pq::{KeyPair, PublicKey},
    recovery::RecoveryCode,
    wrap,
};
use serde::{Deserialize, Serialize};

use crate::{Result, VaultError};

const MAGIC: &str = "HUTER-DRIVE ";
const VERSION: u32 = 1;
/// Far above any real header; stops a hostile file from filling memory.
pub(crate) const MAX_HEADER: u64 = 64 * 1024;
const MAX_SLOTS: usize = 8;

/// A random number that names one drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DriveId(pub(crate) [u8; 16]);

impl DriveId {
    pub(crate) fn random() -> Result<Self> {
        Ok(Self(random_array()?))
    }
}

impl std::fmt::Display for DriveId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl From<DriveId> for String {
    fn from(id: DriveId) -> Self {
        id.to_string()
    }
}

impl TryFrom<String> for DriveId {
    type Error = &'static str;
    fn try_from(text: String) -> std::result::Result<Self, Self::Error> {
        const BAD: &str = "an id is 32 lowercase hex digits";
        let lower_hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        if text.len() != 32 || !text.bytes().all(lower_hex) {
            return Err(BAD);
        }
        let mut id = [0; 16];
        for (i, byte) in id.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|_| BAD)?;
        }
        Ok(Self(id))
    }
}

/// How a drive opens: the choices in the "Encryption type" menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Method {
    /// A password.
    Password,
    /// A password and an authenticator app.
    PasswordAuthenticator,
    /// A post-quantum key file.
    PostQuantum,
    /// A post-quantum key file and an authenticator app.
    PostQuantumAuthenticator,
}

impl Method {
    /// Every method, in menu order.
    pub const ALL: [Self; 4] = [
        Self::Password,
        Self::PasswordAuthenticator,
        Self::PostQuantum,
        Self::PostQuantumAuthenticator,
    ];

    /// Whether an authenticator app is part of the lock.
    pub fn needs_authenticator(self) -> bool {
        matches!(self, Self::PasswordAuthenticator | Self::PostQuantumAuthenticator)
    }

    /// Whether the drive opens with a key file instead of a password.
    pub fn needs_key_file(self) -> bool {
        matches!(self, Self::PostQuantum | Self::PostQuantumAuthenticator)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Header {
    pub drive_id: DriveId,
    /// Readable without unlocking, so that people can tell sticks apart.
    pub name: String,
    pub method: Method,
    pub cipher: Cipher,
    /// Seconds since 1970.
    pub created: u64,
    pub slots: Vec<Slot>,
}

/// One way to get at the drive key.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Slot {
    pub lock: Lock,
    /// Whether the authenticator's setup key is mixed in.
    pub authenticator: bool,
    #[serde(with = "b64")]
    pub salt: Vec<u8>,
    /// The drive key, encrypted under the key this slot produces.
    #[serde(with = "b64")]
    pub locked_key: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Lock {
    Password {
        #[serde(with = "b64")]
        password_salt: Vec<u8>,
        kdf: KdfParams,
    },
    /// A random secret, encrypted to a post-quantum public key as an `age` file.
    PostQuantum {
        #[serde(with = "b64")]
        locked_secret: Vec<u8>,
    },
    Recovery,
}

impl Lock {
    fn name(&self) -> &'static str {
        match self {
            Self::Password { .. } => "password",
            Self::PostQuantum { .. } => "post-quantum",
            Self::Recovery => "recovery",
        }
    }
}

/// What someone brings to open a slot.
pub(crate) enum Opener<'a> {
    Password(&'a str),
    KeyPair(&'a KeyPair),
    Recovery(&'a RecoveryCode),
}

/// What a new slot is locked with.
pub(crate) enum NewLock<'a> {
    Password(&'a str, KdfParams),
    PublicKey(&'a PublicKey),
    Recovery(&'a RecoveryCode),
}

impl Slot {
    pub fn is_recovery(&self) -> bool {
        matches!(self.lock, Lock::Recovery)
    }

    pub fn new(
        drive: DriveId,
        drive_key: &Key32,
        lock: NewLock<'_>,
        authenticator: Option<&Key32>,
    ) -> Result<Self> {
        let salt = random_array::<32>()?.to_vec();
        let (lock, first) = match lock {
            NewLock::Password(password, kdf) => {
                let password_salt = random_array::<16>()?;
                let key = kdf::derive_from_password(password, &password_salt, kdf)?;
                let password_salt = password_salt.to_vec();
                (Lock::Password { password_salt, kdf }, key)
            }
            NewLock::PublicKey(public) => {
                let secret = Key32::random()?;
                let locked_secret = public.wrap(&secret)?;
                (Lock::PostQuantum { locked_secret }, secret)
            }
            NewLock::Recovery(code) => (Lock::Recovery, code.factor()),
        };
        let context = context(drive, lock.name(), authenticator.is_some());
        let kek = combine(&first, authenticator, &salt, &context);
        Ok(Self {
            authenticator: authenticator.is_some(),
            locked_key: wrap::wrap_key(&kek, drive_key, &context)?,
            lock,
            salt,
        })
    }

    fn open(
        &self,
        drive: DriveId,
        opener: &Opener<'_>,
        authenticator: Option<&Key32>,
    ) -> std::result::Result<Key32, CryptoError> {
        let first = match (&self.lock, opener) {
            (Lock::Password { password_salt, kdf }, Opener::Password(password)) => {
                let salt: &[u8; 16] =
                    password_salt.as_slice().try_into().map_err(|_| CryptoError::Rejected)?;
                kdf::derive_from_password(password, salt, *kdf)?
            }
            (Lock::PostQuantum { locked_secret }, Opener::KeyPair(pair)) => {
                pair.unwrap(locked_secret)?
            }
            (Lock::Recovery, Opener::Recovery(code)) => code.factor(),
            _ => return Err(CryptoError::Rejected),
        };
        // A recovery slot never uses the authenticator, whatever is passed in.
        let authenticator = authenticator.filter(|_| self.authenticator);
        let context = context(drive, self.lock.name(), self.authenticator);
        let kek = combine(&first, authenticator, &self.salt, &context);
        wrap::unwrap_key(&kek, &self.locked_key, &context)
    }
}

fn context(drive: DriveId, kind: &str, authenticator: bool) -> Vec<u8> {
    let second = if authenticator { "authenticator" } else { "alone" };
    format!("huter-drive/v1/slot/{drive}/{kind}/{second}").into_bytes()
}

/// Joins the factors into the key that locks the drive key. Without the
/// second one, the result is unrelated to the right key.
fn combine(first: &Key32, second: Option<&Key32>, salt: &[u8], context: &[u8]) -> Key32 {
    match second {
        None => first.derive(salt, &[context]),
        Some(second) => {
            // HKDF-Extract over both, one after the other. Each is exactly 32
            // bytes, so there is only one way to split them.
            let both = first.join(second);
            both.derive(salt, &[context])
        }
    }
}

impl Header {
    /// Tries every slot that fits what was brought.
    pub fn open_slot(&self, opener: &Opener<'_>, authenticator: Option<&Key32>) -> Result<Key32> {
        for slot in &self.slots {
            match slot.open(self.drive_id, opener, authenticator) {
                Ok(key) => return Ok(key),
                Err(CryptoError::Rejected) => {}
                Err(other) => return Err(other.into()),
            }
        }
        Err(VaultError::WrongSecret)
    }

    pub fn to_bytes(&self, drive_key: &Key32) -> Vec<u8> {
        let json = serde_json::to_string(self).expect("a header is plain data");
        let mut text = format!("{MAGIC}{VERSION}\n{json}\n");
        let mac = mac_key(drive_key, self.drive_id).mac(&[text.as_bytes()]);
        text.push_str(&format!("mac {}\n", BASE64_STANDARD.encode(mac)));
        text.into_bytes()
    }

    /// Reads a header without trusting it yet.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes).map_err(|_| VaultError::DamagedHeader)?;
        let rest = text.strip_prefix(MAGIC).ok_or(VaultError::NotAVault)?;
        let (version, rest) = rest.split_once('\n').ok_or(VaultError::DamagedHeader)?;
        match version.parse::<u32>() {
            Ok(VERSION) => {}
            Ok(newer) if newer > VERSION => return Err(VaultError::NewerVersion),
            _ => return Err(VaultError::DamagedHeader),
        }
        let (json, _) = rest.split_once('\n').ok_or(VaultError::DamagedHeader)?;
        let header: Self = serde_json::from_str(json).map_err(|_| VaultError::DamagedHeader)?;
        if header.slots.is_empty() || header.slots.len() > MAX_SLOTS {
            return Err(VaultError::DamagedHeader);
        }
        Ok(header)
    }

    /// Checks that nobody changed the header since it was written. Only
    /// possible once the drive key is known.
    pub fn verify(&self, bytes: &[u8], drive_key: &Key32) -> Result<()> {
        let check = || -> Option<bool> {
            let mac_at = bytes.windows(5).rposition(|w| w == b"\nmac ")? + 1;
            let mac = bytes[mac_at + 4..].strip_suffix(b"\n")?;
            let mac = BASE64_STANDARD.decode(mac).ok()?;
            Some(mac_key(drive_key, self.drive_id).verify_mac(&[&bytes[..mac_at]], &mac).is_ok())
        };
        match check() {
            Some(true) => Ok(()),
            _ => Err(VaultError::DamagedHeader),
        }
    }
}

fn mac_key(drive_key: &Key32, drive: DriveId) -> Key32 {
    drive_key.derive(&drive.0, &[b"huter-drive/v1/header-mac"])
}

mod b64 {
    use base64::{Engine, prelude::BASE64_STANDARD};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&BASE64_STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        BASE64_STANDARD.decode(String::deserialize(d)?).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hu_crypto::authenticator::SetupKey;

    fn header(slots: Vec<Slot>, drive_id: DriveId) -> Header {
        Header {
            drive_id,
            name: "Test".into(),
            method: Method::Password,
            cipher: Cipher::default(),
            created: 1_800_000_000,
            slots,
        }
    }

    #[test]
    fn both_factors_are_needed_by_the_maths_not_just_the_app() {
        let id = DriveId::random().unwrap();
        let key = Key32::random().unwrap();
        let setup = SetupKey::generate().unwrap().factor();
        let other = SetupKey::generate().unwrap().factor();
        let slot =
            Slot::new(id, &key, NewLock::Password("right", KdfParams::MINIMUM), Some(&setup))
                .unwrap();
        let open = |pw, second: Option<&Key32>| slot.open(id, &Opener::Password(pw), second);
        assert_eq!(open("right", Some(&setup)).unwrap().expose(), key.expose());
        assert!(open("wrong", Some(&setup)).is_err());
        assert!(open("right", Some(&other)).is_err());
        assert!(open("right", None).is_err());

        // Pretending the slot never had a second factor doesn't help.
        let mut stripped = slot.clone();
        stripped.authenticator = false;
        assert!(stripped.open(id, &Opener::Password("right"), None).is_err());
    }

    #[test]
    fn slots_cannot_be_moved_to_another_drive() {
        let key = Key32::random().unwrap();
        let code = RecoveryCode::generate().unwrap();
        let home = DriveId::random().unwrap();
        let slot = Slot::new(home, &key, NewLock::Recovery(&code), None).unwrap();
        assert!(slot.open(home, &Opener::Recovery(&code), None).is_ok());
        let away = DriveId::random().unwrap();
        assert!(slot.open(away, &Opener::Recovery(&code), None).is_err());
    }

    #[test]
    fn any_change_to_the_header_is_noticed() {
        let id = DriveId::random().unwrap();
        let key = Key32::random().unwrap();
        let code = RecoveryCode::generate().unwrap();
        let slot = Slot::new(id, &key, NewLock::Recovery(&code), None).unwrap();
        let bytes = header(vec![slot], id).to_bytes(&key);
        Header::parse(&bytes).unwrap().verify(&bytes, &key).unwrap();
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            let noticed = Header::parse(&bad).and_then(|h| h.verify(&bad, &key)).is_err();
            assert!(noticed, "byte {i}");
        }
        assert!(Header::parse(&bytes[..bytes.len() / 2]).is_err());
    }

    #[test]
    fn newer_versions_and_strangers_are_told_apart() {
        let newer = b"HUTER-DRIVE 2\n{}\nmac \n";
        assert!(matches!(Header::parse(newer), Err(VaultError::NewerVersion)));
        assert!(matches!(Header::parse(b"PK\x03\x04"), Err(VaultError::NotAVault)));
        assert!(matches!(Header::parse(b"HUTER-DRIVE 0\n{}\n"), Err(VaultError::DamagedHeader)));
    }

    #[test]
    fn a_hostile_header_cannot_ask_for_endless_work() {
        let id = DriveId::random().unwrap();
        let key = Key32::random().unwrap();
        let mut slot =
            Slot::new(id, &key, NewLock::Password("pw", KdfParams::MINIMUM), None).unwrap();
        let Lock::Password { kdf, .. } = &mut slot.lock else { unreachable!() };
        kdf.memory_kib = u32::MAX;
        let err = header(vec![slot], id).open_slot(&Opener::Password("pw"), None).unwrap_err();
        assert!(matches!(err, VaultError::Crypto(CryptoError::Unsupported(_))));
    }
}
