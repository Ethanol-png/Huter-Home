//! Looks at the home network and at this PC's own connections. It only looks:
//! nothing here changes a setting, signs in anywhere or needs administrator
//! rights.
//!
//! Names and descriptions come from other devices, so they are data from
//! outside. [`plain`] cleans them before anything else sees them.

pub mod checks;
pub mod connections;
pub mod country;
pub mod devices;
pub mod dns;
pub mod doors;
pub mod flaws;
pub mod home;
pub mod internet;
mod mac;
pub mod maker;
mod os;
pub mod outages;
pub mod wifi;

pub use country::Country;
pub use home::Home;
pub use mac::{Mac, NotAMac};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LookError {
    #[error("this PC isn't connected to a network")]
    NotConnected,
    #[error("this system doesn't have it")]
    Unsupported,
    /// Windows has no Wi-Fi card it can use.
    #[error("this PC has no Wi-Fi")]
    NoWifi,
    #[error("Windows' Wi-Fi service isn't running")]
    WifiServiceStopped,
    #[error("Wi-Fi is switched off")]
    WifiOff,
    /// Windows shows nearby Wi-Fi networks only to apps that may know the
    /// location.
    #[error("Windows asks for permission first")]
    NeedsPermission,
    /// A server on the internet didn't answer, mostly because this PC is
    /// offline.
    #[error("a server on the internet couldn't be reached")]
    NoConnection,
    #[error("a server on the internet gave an unexpected answer")]
    BadAnswer,
    /// What Windows or a library said. For developers, not for the screen.
    #[error("it couldn't be read: {0}")]
    Failed(String),
}

impl LookError {
    /// What a request to a server ran into. The library's own words, such as
    /// "error sending request", help nobody, so they are left out.
    fn from_web(error: reqwest::Error) -> Self {
        if error.is_builder() {
            Self::Failed(error.without_url().to_string())
        } else if error.is_status() || error.is_decode() {
            Self::BadAnswer
        } else {
            Self::NoConnection
        }
    }

    /// The same, while the answer was still coming in.
    fn from_body(error: std::io::Error) -> Self {
        if error.kind() == std::io::ErrorKind::InvalidData {
            Self::BadAnswer
        } else {
            Self::NoConnection
        }
    }
}

impl From<std::io::Error> for LookError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

/// Text from another device, cut to a sensible length and without characters
/// that could hide or reorder what is around them.
pub fn plain(text: &str) -> Option<String> {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let text: String = text.chars().filter(|&c| !hidden(c)).take(80).collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_from_devices_is_cleaned() {
        assert_eq!(plain(" TV\u{202e}\n\x1b[31m ").as_deref(), Some("TV[31m"));
        assert_eq!(plain("\u{200b} \t"), None);
        assert_eq!(plain(&"x".repeat(500)).unwrap().len(), 80);
    }
}
