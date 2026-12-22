//! What a command answers when something went wrong, and how it stays out of the
//! window's way.

use serde::Serialize;

/// What went wrong: a fixed code for the screen and a sentence for people.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct Problem {
    pub code: &'static str,
    pub text: String,
}

impl Problem {
    pub fn new(code: &'static str, text: impl Into<String>) -> Self {
        Self { code, text: text.into() }
    }

    /// Turns an error's own words into a sentence.
    pub fn from_error(code: &'static str, error: &dyn std::error::Error) -> Self {
        Self::new(code, sentence(&error.to_string()))
    }
}

pub type Answer<T> = Result<T, Problem>;

fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    format!("{first}{}.", chars.as_str().trim_end_matches('.'))
}

/// Runs slow work (password hashing, file copies, the network) away from the
/// window.
pub async fn work<T: Send + 'static>(
    job: impl FnOnce() -> Answer<T> + Send + 'static,
) -> Answer<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| Problem::new("stopped", "That stopped unexpectedly. Try it again."))?
}
