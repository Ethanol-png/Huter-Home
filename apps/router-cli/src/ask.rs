//! Questions on the terminal.

use std::io::{BufRead, IsTerminal, Write};

use anyhow::{Result, bail};

use crate::Secret;

pub struct Ask {
    pub yes: bool,
}

impl Ask {
    /// Stops with an error unless the person agrees.
    pub fn go_ahead(&self, question: &str) -> Result<()> {
        if self.yes || matches!(line(&format!("{question} [y/N] "))?.as_str(), "y" | "Y" | "yes") {
            return Ok(());
        }
        bail!("Stopped. Nothing was changed.")
    }

    pub fn password(&self, what: &str) -> Result<Secret> {
        // Scripts send it as a line of input. It is never an argument, because
        // other programs can see those.
        if std::io::stdin().is_terminal() {
            Ok(rpassword::prompt_password(format!("{what}: "))?.into())
        } else {
            Ok(line("")?.into())
        }
    }

    pub fn new_password(&self) -> Result<Secret> {
        let first = self.password("New password")?;
        if std::io::stdin().is_terminal() && *first != *self.password("Once more")? {
            bail!("The two passwords are different. Nothing was changed.");
        }
        Ok(first)
    }
}

pub fn line(question: &str) -> Result<String> {
    print!("{question}");
    std::io::stdout().flush()?;
    let mut text = String::new();
    if std::io::stdin().lock().read_line(&mut text)? == 0 {
        bail!("No answer. Nothing was changed.");
    }
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}
