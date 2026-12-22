//! Codes from Google Authenticator and other apps that follow RFC 6238.
//!
//! # What this can and can't promise
//!
//! A six-digit code is worked out from a *setup key* that both the phone and
//! the checking side know. If that setup key were stored on the drive, anyone
//! with a copy of the drive could work out the codes too, and the second
//! factor would only be for show.
//!
//! So the setup key is **never written to the drive**. It is kept on the phone
//! and in the credential store of PCs the owner trusts, and [`SetupKey::factor`]
//! is mixed into the key that opens the drive. A copied drive plus the
//! password is then not enough: 160 random bits are missing.
//!
//! On a PC that already holds the setup key, checking the six digits is a rule
//! enforced by the app, not by mathematics. It stops someone who sits down at
//! that PC and knows the password. It doesn't stop malware running there.

use data_encoding::BASE32_NOPAD;
use qrcode::{
    EcLevel, QrCode,
    render::{svg, unicode},
};
use totp_rs::{Builder, Secret, Totp};
use zeroize::Zeroizing;

use crate::{
    CryptoError, Key32, Result,
    keys::{derive_from, fill_random},
};

/// Seconds each code is valid for. Google Authenticator only supports 30.
pub const STEP_SECONDS: u64 = 30;
const ISSUER: &str = "Huter Drive";
const KEY_LEN: usize = 20;

/// The shared secret behind the codes: 160 random bits, the length RFC 4226
/// recommends and every authenticator app accepts.
#[derive(Clone)]
pub struct SetupKey(Zeroizing<[u8; KEY_LEN]>);

impl SetupKey {
    /// A new random setup key.
    pub fn generate() -> Result<Self> {
        let mut bytes = Zeroizing::new([0; KEY_LEN]);
        fill_random(bytes.as_mut_slice())?;
        Ok(Self(bytes))
    }

    /// Reads a setup key as typed from the recovery card. Ignores spaces,
    /// dashes and case.
    pub fn parse(text: &str) -> Result<Self> {
        let clean = Zeroizing::new(
            text.chars()
                .filter(|c| !c.is_whitespace() && *c != '-')
                .map(|c| c.to_ascii_uppercase())
                .collect::<String>(),
        );
        let raw = BASE32_NOPAD.decode(clean.as_bytes()).map(Zeroizing::new).map_err(|_| {
            CryptoError::Malformed("a setup key only has the letters A-Z and digits 2-7")
        })?;
        Self::from_slice(&raw)
    }

    /// Rebuilds a setup key from raw bytes, for credential stores.
    pub fn from_slice(raw: &[u8]) -> Result<Self> {
        if raw.len() != KEY_LEN {
            return Err(CryptoError::Malformed("a setup key has 32 letters and digits"));
        }
        let mut bytes = Zeroizing::new([0; KEY_LEN]);
        bytes.copy_from_slice(raw);
        Ok(Self(bytes))
    }

    /// The raw bytes, for storing in the operating system's credential store.
    /// Never write these to the drive the key belongs to.
    pub fn expose(&self) -> &[u8] {
        self.0.as_slice()
    }

    /// The setup key in groups of four, for the recovery card.
    pub fn to_text(&self) -> Zeroizing<String> {
        let encoded = Zeroizing::new(BASE32_NOPAD.encode(self.0.as_slice()));
        let mut out = Zeroizing::new(String::with_capacity(39));
        for (i, c) in encoded.chars().enumerate() {
            if i > 0 && i % 4 == 0 {
                out.push(' ');
            }
            out.push(c);
        }
        out
    }

    /// The part of the drive's key that comes from this setup key.
    pub fn factor(&self) -> Key32 {
        derive_from(self.0.as_slice(), &[], &[b"hu-crypto/authenticator-factor/v1"])
    }

    /// Checks a six-digit code at `now` (seconds since 1970). Accepts the code
    /// before and after the current one, because phone and PC clocks drift.
    ///
    /// `last_step` is the step returned by the previous success: a code is
    /// only good once. Returns the step to remember for next time.
    pub fn check_code(
        &self,
        code: &str,
        now: u64,
        last_step: Option<u64>,
    ) -> std::result::Result<u64, CodeError> {
        let digits: Zeroizing<String> =
            Zeroizing::new(code.chars().filter(|c| !c.is_whitespace()).collect());
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CodeError::NotSixDigits);
        }
        let step = self.totp("drive").check(&digits, now).ok_or(CodeError::Wrong)?;
        if last_step.is_some_and(|last| step <= last) {
            return Err(CodeError::AlreadyUsed);
        }
        Ok(step)
    }

    /// The code an authenticator app shows at `now`. Used by tests and by the
    /// "is your phone's clock right?" check.
    pub fn code_at(&self, now: u64) -> String {
        self.totp("drive").generate(now).to_string()
    }

    fn totp(&self, account: &str) -> Totp {
        // SHA-1, 6 digits and 30 seconds are the only settings Google
        // Authenticator reliably honours. SHA-1's collision weakness doesn't
        // affect HMAC-SHA-1, which is what the codes use.
        Builder::new()
            .with_secret(Secret::new(self.0.as_slice().into()))
            .with_account_name(account)
            .with_issuer(Some(ISSUER))
            .build()
            .expect("20-byte secret, 6 digits, 30 seconds and a clean name are valid")
    }
}

impl std::fmt::Debug for SetupKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SetupKey(hidden)")
    }
}

/// Why a code was refused.
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum CodeError {
    /// Not six digits.
    #[error("the code is six digits")]
    NotSixDigits,
    /// Not the current code, or the clocks disagree.
    #[error("that code isn't right; check that the phone and PC clocks are correct")]
    Wrong,
    /// Right, but it was used before.
    #[error("that code was already used; wait for the next one")]
    AlreadyUsed,
}

/// Setting up an authenticator app. The drive can only be made with the
/// [`ConfirmedSetup`] that comes out of [`PendingSetup::confirm`], so nobody
/// gets locked out by a QR code that was never scanned.
pub struct PendingSetup {
    key: SetupKey,
    account: String,
}

impl PendingSetup {
    /// Starts setup for a drive with this name.
    pub fn new(drive_name: &str) -> Result<Self> {
        Ok(Self { key: SetupKey::generate()?, account: clean_account(drive_name) })
    }

    /// The link inside the QR code.
    pub fn link(&self) -> Zeroizing<String> {
        Zeroizing::new(self.key.totp(&self.account).to_url().expect("the account name was cleaned"))
    }

    /// The QR code to scan, as an SVG image drawn on this PC. It contains the
    /// setup key, so treat the image like a password.
    pub fn qr_svg(&self) -> Zeroizing<String> {
        let link = self.link();
        let code = QrCode::with_error_correction_level(link.as_bytes(), EcLevel::M)
            .expect("the link is far below a QR code's limit");
        Zeroizing::new(code.render::<svg::Color<'_>>().min_dimensions(240, 240).build())
    }

    /// The same QR code drawn with block characters, for a terminal.
    pub fn qr_text(&self) -> Zeroizing<String> {
        let link = self.link();
        let code = QrCode::with_error_correction_level(link.as_bytes(), EcLevel::L)
            .expect("the link is far below a QR code's limit");
        // Inverted, so that it scans on the usual dark terminal.
        Zeroizing::new(
            code.render::<unicode::Dense1x2>()
                .dark_color(unicode::Dense1x2::Light)
                .light_color(unicode::Dense1x2::Dark)
                .build(),
        )
    }

    /// The setup key, to type into the app when scanning isn't possible.
    pub fn setup_key(&self) -> &SetupKey {
        &self.key
    }

    /// Finishes setup once the app shows the right code.
    pub fn confirm(&self, code: &str, now: u64) -> std::result::Result<ConfirmedSetup, CodeError> {
        let step = self.key.check_code(code, now, None)?;
        Ok(ConfirmedSetup { key: self.key.clone(), step })
    }
}

/// Proof that the person's authenticator app shows the right codes.
#[derive(Debug, Clone)]
pub struct ConfirmedSetup {
    key: SetupKey,
    step: u64,
}

impl ConfirmedSetup {
    /// The confirmed setup key.
    pub fn setup_key(&self) -> &SetupKey {
        &self.key
    }

    /// The step of the code used to confirm, which must not be accepted again.
    pub fn step(&self) -> u64 {
        self.step
    }
}

/// Drive names can hold characters the link format doesn't allow.
fn clean_account(name: &str) -> String {
    let clean: String =
        name.chars().map(|c| if c == ':' || c.is_control() { ' ' } else { c }).take(40).collect();
    match clean.trim() {
        "" => "USB drive".to_owned(),
        trimmed => trimmed.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RFC_SECRET: &[u8] = b"12345678901234567890";

    /// RFC 6238, appendix B, SHA-1 rows, last six of the eight digits.
    #[test]
    fn matches_the_rfc_6238_test_vectors() {
        let key = SetupKey::from_slice(RFC_SECRET).unwrap();
        for (time, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(key.code_at(time), code);
            assert_eq!(key.check_code(code, time, None), Ok(time / 30));
        }
    }

    #[test]
    fn allows_one_step_of_clock_drift_and_no_more() {
        let key = SetupKey::generate().unwrap();
        let now = 1_800_000_015;
        let code = key.code_at(now);
        assert!(key.check_code(&code, now + 30, None).is_ok());
        assert!(key.check_code(&code, now - 30, None).is_ok());
        assert_eq!(key.check_code(&code, now + 90, None), Err(CodeError::Wrong));
    }

    #[test]
    fn a_code_only_works_once() {
        let key = SetupKey::generate().unwrap();
        let now = 1_800_000_000;
        let code = key.code_at(now);
        let step = key.check_code(&code, now, None).unwrap();
        assert_eq!(key.check_code(&code, now + 5, Some(step)), Err(CodeError::AlreadyUsed));
        let next = key.code_at(now + 30);
        assert!(key.check_code(&next, now + 30, Some(step)).is_ok());
    }

    #[test]
    fn code_typing_is_forgiving_but_strict_about_shape() {
        let key = SetupKey::from_slice(RFC_SECRET).unwrap();
        assert!(key.check_code("287 082", 59, None).is_ok());
        for bad in ["", "28708", "2870822", "abcdef", "２８７０８２"] {
            assert_eq!(key.check_code(bad, 59, None), Err(CodeError::NotSixDigits));
        }
    }

    #[test]
    fn setup_key_reads_back_from_the_card() {
        let key = SetupKey::generate().unwrap();
        let text = key.to_text();
        assert_eq!(text.len(), 39);
        for form in [text.to_string(), text.to_lowercase(), text.replace(' ', "-")] {
            assert_eq!(SetupKey::parse(&form).unwrap().expose(), key.expose());
        }
        assert!(SetupKey::parse("ABCD").is_err());
        assert!(SetupKey::parse("not base 32 !!").is_err());
    }

    #[test]
    fn the_link_is_what_authenticator_apps_expect() {
        let setup = PendingSetup::new("EEE: photos\n").unwrap();
        let link = setup.link();
        let secret = setup.setup_key().to_text().replace(' ', "");
        assert_eq!(
            link.as_str(),
            format!(
                "otpauth://totp/Huter%20Drive:EEE%20%20photos?secret={secret}&issuer=Huter%20Drive"
            )
        );
        assert!(setup.qr_svg().contains("<svg"));
        assert!(PendingSetup::new("\u{0}:").unwrap().link().contains("USB%20drive"));
    }

    #[test]
    fn setup_needs_a_right_code() {
        let setup = PendingSetup::new("Stick").unwrap();
        let now = 1_800_000_000;
        assert!(setup.confirm("000", now).is_err());
        let done = setup.confirm(&setup.setup_key().code_at(now), now).unwrap();
        assert_eq!(done.step(), now / 30);
    }
}
