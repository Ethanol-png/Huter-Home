//! Tells whether a password is in a known leak, without sending the password.
//!
//! The list is Pwned Passwords, which is free and needs no account. It is asked
//! about the first 5 of the 40 characters of the password's SHA-1 hash. The answer
//! holds the rest of every leaked password's hash with that beginning, at least
//! 800 of them, and the comparison happens here. The service can't tell which one
//! was meant, or whether there was a match.
//! <https://haveibeenpwned.com/API/v3#PwnedPasswords>
//!
//! SHA-1 is how that list is sorted. It protects nothing here.

use std::io::Read;
use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use sha1::{Digest, Sha1};
use zeroize::{Zeroize, Zeroizing};

const SERVICE: &str = "https://api.pwnedpasswords.com";

/// The service promises at most about 1,000 lines of 50 bytes. A larger answer
/// isn't read to its end.
const LONGEST_ANSWER: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BreachError {
    #[error("the list of leaked passwords can't be reached")]
    NoConnection,
    #[error("the list of leaked passwords gave an unexpected answer")]
    BadAnswer,
}

/// The list of leaked passwords.
#[derive(Debug, Clone)]
pub struct Leaks {
    service: String,
}

impl Default for Leaks {
    fn default() -> Self {
        Self { service: SERVICE.to_owned() }
    }
}

impl Leaks {
    /// Asks another server with the same interface, such as one for tests.
    pub fn at(service: impl Into<String>) -> Self {
        Self { service: service.into() }
    }

    /// How often the password is in known leaks. Waits for the internet, for up
    /// to 15 seconds.
    pub fn times_seen(&self, password: &str) -> Result<u64, BreachError> {
        let hash = Hash::of(password);
        let answer = self.ask(hash.prefix())?;
        count(&answer, hash.rest())
    }

    /// Only ever gets the first five characters.
    fn ask(&self, prefix: &str) -> Result<String, BreachError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(Policy::none())
            .user_agent("Hueter-Home")
            .build()
            .map_err(|_| BreachError::NoConnection)?;
        let answer = client
            .get(format!("{}/range/{prefix}", self.service))
            // Without this, the answer's length would hint at which range it is.
            .header("Add-Padding", "true")
            .send()
            .map_err(|_| BreachError::NoConnection)?;
        if answer.status() != 200 {
            return Err(BreachError::BadAnswer);
        }
        let mut text = String::new();
        answer
            .take(LONGEST_ANSWER)
            .read_to_string(&mut text)
            .map_err(|_| BreachError::BadAnswer)?;
        Ok(text)
    }
}

/// The SHA-1 of a password in capital hex letters, wiped after use.
struct Hash(Zeroizing<String>);

impl Hash {
    fn of(password: &str) -> Self {
        let mut hash = Sha1::digest(password);
        let hex = hash.iter().fold(Zeroizing::new(String::with_capacity(40)), |mut hex, byte| {
            for digit in [byte >> 4, byte & 15] {
                hex.push(char::from(b"0123456789ABCDEF"[usize::from(digit)]));
            }
            hex
        });
        hash.zeroize();
        Self(hex)
    }

    fn prefix(&self) -> &str {
        &self.0[..5]
    }

    fn rest(&self) -> &str {
        &self.0[5..]
    }
}

/// Finds `rest` in an answer with lines such as
/// `0018A45C4D1DEF81644B54AB7F969B88D65:10`. An answer that isn't such a list is an
/// error, so that nothing else can pass for "not leaked".
fn count(answer: &str, rest: &str) -> Result<u64, BreachError> {
    let mut lines = 0;
    let mut found = 0;
    for line in answer.lines() {
        let (suffix, times) = line.trim().split_once(':').ok_or(BreachError::BadAnswer)?;
        if suffix.len() != 35 || !suffix.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(BreachError::BadAnswer);
        }
        let times: u64 = times.parse().map_err(|_| BreachError::BadAnswer)?;
        lines += 1;
        // Lines that only fill up the answer say 0.
        if suffix.eq_ignore_ascii_case(rest) {
            found = times;
        }
    }
    if lines == 0 { Err(BreachError::BadAnswer) } else { Ok(found) }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_hash_is_sha_1() {
        let hash = Hash::of("password");
        assert_eq!((hash.prefix(), hash.rest()), ("5BAA6", "1E4C9B93F3F0682250B6CF8331B7EE68FD8"));
    }

    #[test]
    fn an_answer_that_is_no_list_is_not_a_good_result() {
        let rest = "1E4C9B93F3F0682250B6CF8331B7EE68FD8";
        for answer in ["", "<html>Sign in to this Wi-Fi</html>", "1E4C9:5", "\n\n"] {
            assert_eq!(count(answer, rest), Err(BreachError::BadAnswer), "{answer}");
        }
        let cut_off = format!("{rest}:12\r\n0018A45C4D1D");
        assert_eq!(count(&cut_off, rest), Err(BreachError::BadAnswer));
        assert_eq!(count(&format!("{rest}:0"), rest), Ok(0));
        assert_eq!(count(&format!("{}:7\r\n{rest}:12", "0".repeat(35)), rest), Ok(12));
    }
}
