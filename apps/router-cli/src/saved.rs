//! What this tool remembers about the router: a file only this user can read,
//! the way SSH keeps its keys.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use hu_router::claim::Pairing;

pub fn folder() -> Result<PathBuf> {
    if let Some(folder) = std::env::var_os("HUETER_CONFIG_DIR") {
        return Ok(folder.into());
    }
    Ok(dirs::config_dir().context("this user has no folder for settings")?.join("hueter"))
}

pub fn save(pairing: &Pairing) -> Result<()> {
    write_private(&folder()?.join("router.json"), pairing.to_secret_text().as_bytes())
}

pub fn load() -> Result<Pairing> {
    let text = std::fs::read_to_string(folder()?.join("router.json"))
        .context("no router is connected yet; start with: hueter-router claim")?;
    Pairing::from_secret_text(&text).context("router.json can't be read; claim the router again")
}

pub fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&new)?;
    file.write_all(data)?;
    file.sync_all()?;
    std::fs::rename(new, path)?;
    Ok(())
}

pub fn this_pc() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "PC".to_owned())
}
