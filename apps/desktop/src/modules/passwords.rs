//! Judging a password. It is never stored or logged.

use hu_breach::{BreachError, Leaks};
use hu_vault::crypto::password;
use serde::Serialize;
use zeroize::Zeroizing;

use crate::jobs::background;

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "fixes/"))]
pub struct Judged {
    /// 0 (guessed at once) to 4 (very hard to guess).
    pub score: u8,
    pub tip: Option<String>,
}

/// Judged on this PC. Nothing is sent.
#[tauri::command]
pub async fn password_judge(password: String) -> Result<Judged, String> {
    let secret = Zeroizing::new(password);
    background(move || {
        let strength = password::check(&secret, &[]);
        Ok(Judged { score: strength.score, tip: strength.tip })
    })
    .await
}

/// How often the password is in known leaks. Only five characters of its hash
/// are sent.
#[tauri::command]
pub async fn password_leaks(password: String) -> Result<u64, String> {
    let secret = Zeroizing::new(password);
    background(move || Leaks::default().times_seen(&secret).map_err(|error| explain(error).into()))
        .await
}

fn explain(error: BreachError) -> &'static str {
    match error {
        BreachError::NoConnection => {
            "Hüter couldn't reach the list of leaked passwords. Check the internet connection and try again."
        }
        BreachError::BadAnswer => {
            "The list of leaked passwords gave an unexpected answer. Try again later."
        }
    }
}
