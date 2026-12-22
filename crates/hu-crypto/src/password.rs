//! Judging a new password before a drive is locked with it.

use zxcvbn::zxcvbn;

use crate::kdf::KdfParams;

/// The result of checking a new password.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Strength {
    /// 0 (guessed at once) to 4 (very hard to guess).
    pub score: u8,
    /// Whether a drive may be made with it.
    pub good_enough: bool,
    /// Rough time to guess it on one fast PC, in seconds, at Huter's normal
    /// settings.
    pub seconds_to_guess: f64,
    /// A tip in plain words, if there is one.
    pub tip: Option<String>,
}

/// Lowest score a new drive accepts. A drive can be copied and attacked
/// offline for years, so this is stricter than a website needs to be.
pub const LOWEST_SCORE: u8 = 3;

/// Estimates how hard `password` is to guess. `hints` are words an attacker
/// would try first, such as the drive's name.
pub fn check(password: &str, hints: &[&str]) -> Strength {
    let estimate = zxcvbn(password, hints);
    let score = u8::from(estimate.score());
    // One PC doing about 4 guesses a second with 256 MiB each; an attacker
    // with a rack of them divides this accordingly.
    let guesses_per_second = 4.0 * f64::from(KdfParams::RECOMMENDED.memory_kib) / (256.0 * 1024.0);
    Strength {
        score,
        good_enough: score >= LOWEST_SCORE,
        seconds_to_guess: estimate.guesses() as f64 / guesses_per_second,
        tip: estimate.feedback().and_then(|f| {
            f.warning()
                .map(|w| w.to_string())
                .or_else(|| f.suggestions().first().map(|s| s.to_string()))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_passwords_are_refused_and_long_phrases_pass() {
        for weak in ["", "password", "Passw0rd!", "huter2026", "qwertyuiop"] {
            assert!(!check(weak, &["Huter"]).good_enough, "{weak}");
        }
        assert!(check("otter-lamp-gravel-sunday", &[]).good_enough);
    }

    #[test]
    fn the_drive_name_does_not_count_as_secret() {
        let name = "Kestrelwood";
        assert!(check("Kestrelwood1", &[name]).score < check("Kestrelwood1", &[]).score);
    }
}
