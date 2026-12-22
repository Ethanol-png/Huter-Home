//! `hu-drive`: Huter Drive on the command line, for power users and tests.

use std::{
    fs,
    io::{self, BufRead, IsTerminal, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use hu_crypto::{
    Cipher,
    authenticator::PendingSetup,
    kdf::KdfParams,
    pq::{KeyPair, PublicKey},
};
use hu_vault::{
    Method, NewMethod, NewVault, SecondFactor, Secret, VAULT_FOLDER, Vault, VaultError, VaultPath,
    menu,
    trust::{OsTrustStore, TrustStore},
};
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(name = "hu-drive", version, about = "Encrypted vaults on USB sticks and PCs")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List USB drives and the vaults on them
    Drives,
    /// List the encryption types and ciphers to choose from
    Types,
    /// Make a vault on a drive or in a folder. Nothing on the drive is erased
    Create {
        /// The drive, such as E:\ or /media/me/STICK
        drive: PathBuf,
        /// A name for it. Anyone holding the stick can read this
        #[arg(long, default_value = "My drive")]
        name: String,
        /// The encryption type; see `hu-drive types`
        #[arg(long = "type", default_value = "password")]
        kind: String,
        /// The cipher; see `hu-drive types`
        #[arg(long, default_value = "xchacha20-poly1305")]
        cipher: String,
        /// For post-quantum types: a file with the public key that may open it
        #[arg(long)]
        public_key: Option<PathBuf>,
    },
    /// Make a post-quantum key file. Keep it away from the drive it opens
    Keygen {
        /// Where to save the key file. The public key goes next to it, as .pub
        file: PathBuf,
    },
    /// Show what a vault is and what opens it
    Info { drive: PathBuf },
    /// List the files
    Ls {
        #[command(flatten)]
        unlock: Unlock,
    },
    /// Encrypt files or folders onto the drive
    Add {
        #[command(flatten)]
        unlock: Unlock,
        /// Files and folders on this PC
        #[arg(required = true)]
        sources: Vec<PathBuf>,
        /// The folder in the vault to put them in
        #[arg(long)]
        into: Option<String>,
        /// Delete each original after its copy was read back and matched. On
        /// USB sticks and SSDs, deleted files can sometimes be recovered
        #[arg(long)]
        delete_originals: bool,
    },
    /// Copy a file or folder out, decrypted
    Get {
        #[command(flatten)]
        unlock: Unlock,
        /// Its name in the vault
        path: String,
        /// The folder on this PC to put it in
        #[arg(long, default_value = ".")]
        to: PathBuf,
    },
    /// Remove a file or folder from the vault
    Rm {
        #[command(flatten)]
        unlock: Unlock,
        path: String,
    },
    /// Read every file and report damage
    Check {
        #[command(flatten)]
        unlock: Unlock,
    },
    /// Change the password
    Passwd {
        #[command(flatten)]
        unlock: Unlock,
    },
    /// Make a new recovery code. The old one stops working
    NewRecoveryCode {
        #[command(flatten)]
        unlock: Unlock,
    },
    /// Forget a drive's setup key on this PC
    Forget { drive: PathBuf },
}

#[derive(clap::Args)]
struct Unlock {
    /// The drive, such as E:\ or /media/me/STICK
    drive: PathBuf,
    /// The key file, for post-quantum types
    #[arg(long)]
    key_file: Option<PathBuf>,
    /// Open with the recovery code
    #[arg(long)]
    recovery: bool,
    /// Type the setup key instead of a code, on a PC that is new to the drive
    #[arg(long)]
    setup_key: bool,
    /// Remember the setup key on this PC
    #[arg(long, requires = "setup_key")]
    remember: bool,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Drives => drives(),
        Command::Types => types(),
        Command::Create { drive, name, kind, cipher, public_key } => {
            create(&drive, &name, &kind, &cipher, public_key.as_deref())
        }
        Command::Keygen { file } => keygen(&file),
        Command::Info { drive } => {
            println!("{}", serde_json::to_string_pretty(&Vault::inspect(&vault_in(&drive))?)?);
            Ok(())
        }
        Command::Ls { unlock } => {
            for entry in unlock.open()?.list() {
                let size = if entry.folder { "folder".into() } else { entry.size.to_string() };
                println!("{size:>12}  {}", entry.path);
            }
            Ok(())
        }
        Command::Add { unlock, sources, into, delete_originals } => {
            let into = into.map(|p| VaultPath::new(&p)).transpose()?;
            let mut vault = unlock.open()?;
            for source in sources {
                let report =
                    vault.add_from_pc(&source, into.as_ref(), delete_originals, &mut |_| true)?;
                println!("Encrypted {} files, {} bytes", report.added, report.bytes);
                if delete_originals {
                    println!("Deleted {} originals", report.originals_deleted);
                }
                for (path, why) in report.skipped {
                    eprintln!("Left alone: {}: {why}", path.display());
                }
            }
            Ok(())
        }
        Command::Get { unlock, path, to } => {
            for file in unlock.open()?.copy_out(&VaultPath::new(&path)?, &to)? {
                println!("{}", file.display());
            }
            Ok(())
        }
        Command::Rm { unlock, path } => Ok(unlock.open()?.remove(&VaultPath::new(&path)?)?),
        Command::Check { unlock } => {
            let report = unlock.open()?.check();
            println!("{} files are fine", report.intact);
            report.damaged.iter().for_each(|p| println!("Damaged: {p}"));
            report.missing.iter().for_each(|p| println!("Missing: {p}"));
            if !report.damaged.is_empty() || !report.missing.is_empty() {
                std::process::exit(2);
            }
            Ok(())
        }
        Command::Passwd { unlock } => {
            let mut vault = unlock.open()?;
            vault.change_password(&new_password("New password")?, KdfParams::RECOMMENDED)?;
            println!(
                "Changed. A copy of the stick made earlier still opens with the old password."
            );
            Ok(())
        }
        Command::NewRecoveryCode { unlock } => {
            println!("{}", unlock.open()?.new_recovery_code()?.to_text().as_str());
            Ok(())
        }
        Command::Forget { drive } => {
            Ok(OsTrustStore.forget(Vault::inspect(&vault_in(&drive))?.drive_id)?)
        }
    }
}

fn drives() -> Result<()> {
    let drives = hu_vault::drives::plugged_in();
    if drives.is_empty() {
        println!("No USB drives found.");
    }
    for drive in drives {
        let vault =
            drive.vault.map_or("no vault".to_owned(), |v| format!("Huter Drive: {}", v.name));
        let gb = drive.total as f64 / 1e9;
        println!(
            "{}  {}  {gb:.1} GB  {}  {vault}",
            drive.path.display(),
            drive.label,
            drive.file_system
        );
    }
    Ok(())
}

fn types() -> Result<()> {
    for (title, menu) in [("Encryption types", &menu::TYPES[..]), ("Ciphers", &menu::CIPHERS[..])] {
        println!("{title}\n");
        for c in menu {
            let tag = c.tag.map(|t| format!("  [{t}]")).unwrap_or_default();
            println!(
                "  {}{tag}\n    {}\n    Protects: {}\n    Limit: {}\n",
                c.id, c.label, c.protects, c.limit
            );
        }
    }
    Ok(())
}

fn create(
    drive: &Path,
    name: &str,
    kind: &str,
    cipher: &str,
    public_key: Option<&Path>,
) -> Result<()> {
    let method = Method::from_id(kind).context("unknown type; see `hu-drive types`")?;
    let cipher = Cipher::from_id(cipher).context("unknown cipher; see `hu-drive types`")?;

    let public_key = match (method.needs_key_file(), public_key) {
        (true, Some(file)) => {
            let text = fs::read_to_string(file).context("can't read the public key")?;
            Some(PublicKey::parse(&text)?)
        }
        (true, None) => bail!("this type needs --public-key; make one with `hu-drive keygen`"),
        (false, _) => None,
    };
    let password = if method.needs_key_file() {
        Zeroizing::new(String::new())
    } else {
        new_password("Password")?
    };
    let setup = if method.needs_authenticator() {
        let pending = PendingSetup::new(name)?;
        println!("{}", pending.qr_text().as_str());
        println!("Scan this with Google Authenticator, or type in this setup key:");
        println!("\n    {}\n", pending.setup_key().to_text().as_str());
        println!("Write the setup key down too. You need it once on every new PC.");
        Some(pending.confirm(&ask("6-digit code from the app")?, now())?)
    } else {
        None
    };
    let method = match (&public_key, &setup) {
        (None, None) => NewMethod::Password { password: &password },
        (None, Some(setup)) => NewMethod::PasswordAuthenticator { password: &password, setup },
        (Some(public_key), None) => NewMethod::PostQuantum { public_key },
        (Some(public_key), Some(setup)) => {
            NewMethod::PostQuantumAuthenticator { public_key, setup }
        }
    };
    let new = NewVault { name, cipher, method, kdf: KdfParams::RECOMMENDED };
    let made = Vault::create(&drive.join(VAULT_FOLDER), &new, &OsTrustStore, now())?;
    println!("\nRecovery code (write it down and keep it away from the stick):");
    println!("\n    {}\n", made.recovery_code.to_text().as_str());
    if setup.is_some() && !made.vault.is_trusted_pc() {
        println!("This PC has no credential store, so open the drive with --setup-key here.");
    }
    println!("Ready: {}", made.vault.folder().display());
    Ok(())
}

fn keygen(file: &Path) -> Result<()> {
    let passphrase = new_password("Passphrase for the key file")?;
    let pair = KeyPair::generate();
    let mut options = fs::File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(file).context("can't make the key file")?;
    out.write_all(&pair.to_key_file(&passphrase)?)?;
    out.sync_all()?;
    let public = file.with_added_extension("pub");
    fs::write(&public, format!("{}\n", pair.public_key()))?;
    println!("Key file: {}\nPublic key: {}", file.display(), public.display());
    Ok(())
}

impl Unlock {
    fn open(&self) -> Result<Vault> {
        let folder = vault_in(&self.drive);
        let info = Vault::inspect(&folder)?;
        let key_file;
        let typed;
        let secret = if self.recovery {
            typed = ask("Recovery code")?;
            Secret::RecoveryCode(&typed)
        } else if info.method.needs_key_file() {
            let path = self.key_file.as_ref().context("this drive needs --key-file")?;
            key_file = Zeroizing::new(fs::read(path).context("can't read the key file")?);
            typed = ask("Passphrase of the key file")?;
            Secret::KeyFile { file: &key_file, passphrase: &typed }
        } else {
            typed = ask("Password")?;
            Secret::Password(&typed)
        };
        let answer;
        let second = if self.recovery || !info.method.needs_authenticator() {
            None
        } else if self.setup_key {
            answer = ask("Setup key")?;
            Some(SecondFactor::SetupKey { key: &answer, remember: self.remember })
        } else {
            answer = ask("6-digit code")?;
            Some(SecondFactor::Code(&answer))
        };
        let vault = Vault::unlock(&folder, &secret, second.as_ref(), &OsTrustStore, now())
            .map_err(|err| match err {
                VaultError::NewPc | VaultError::TrustStore(_) => {
                    anyhow::anyhow!("{err}\nAdd --setup-key, and --remember if you trust this PC.")
                }
                other => other.into(),
            })?;
        for what in vault.repairs() {
            eprintln!("Repaired after a problem: {what}");
        }
        Ok(vault)
    }
}

/// Accepts the drive or the vault folder itself.
fn vault_in(path: &Path) -> PathBuf {
    let inside = path.join(VAULT_FOLDER);
    if inside.is_dir() { inside } else { path.to_path_buf() }
}

/// Asks without showing what is typed. Reads plain lines when a script is
/// talking to us.
fn ask(what: &str) -> Result<Zeroizing<String>> {
    if io::stdin().is_terminal() {
        return Ok(Zeroizing::new(rpassword::prompt_password(format!("{what}: "))?));
    }
    let mut line = Zeroizing::new(String::new());
    if io::stdin().lock().read_line(&mut line)? == 0 {
        bail!("no answer given for: {what}");
    }
    Ok(Zeroizing::new(line.trim_end_matches(['\r', '\n']).to_owned()))
}

fn new_password(what: &str) -> Result<Zeroizing<String>> {
    let first = ask(what)?;
    let strength = hu_crypto::password::check(&first, &[]);
    if !strength.good_enough {
        bail!(
            "that is too easy to guess. {}",
            strength.tip.unwrap_or_else(|| "Try four or more unrelated words.".into())
        );
    }
    if io::stdin().is_terminal() && *ask("Again")? != *first {
        bail!("those two don't match");
    }
    Ok(first)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
