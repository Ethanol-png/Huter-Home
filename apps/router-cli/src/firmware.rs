//! `hueter-router firmware`: only images that OpenWrt signed, only for the
//! exact model. There is no option to skip a check, on purpose.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand};
use hu_router::claim::identify;
use hu_router::device::{LabelError, check_label};
use hu_router::firmware::{FactoryImage, Mirror, Source, TrustedKey, VerifiedImage};
use hu_router::flash::{Direction, FlashPlan, Step};

use crate::{ask, owner_session, saved};

#[derive(Subcommand)]
pub enum Command {
    /// Is there a newer OpenWrt for this router?
    Status(From),
    /// Download, check and install a newer OpenWrt. Settings are kept.
    Update {
        #[command(flatten)]
        from: From,
        /// Allow an older version, to go back after a bad update.
        #[arg(long, requires = "version")]
        go_back: bool,
        /// Stop after all checks, before anything is sent to the router.
        #[arg(long)]
        only_check: bool,
    },
    /// Get the right image for a router that still has the maker's firmware.
    First {
        /// Model and hardware version from the label, such as "TP-Link Archer C7 v2".
        model: String,
        #[command(flatten)]
        from: From,
        /// Where to save the image.
        #[arg(long, default_value = ".")]
        to: PathBuf,
    },
}

#[derive(Args)]
pub struct From {
    /// The newest stable version if left out.
    #[arg(long)]
    version: Option<String>,
    /// A mirror, or a folder with OpenWrt's layout. Checked the same way.
    #[arg(long, value_name = "FOLDER OR HTTPS ADDRESS")]
    from: Option<String>,
}

impl From {
    fn mirror(&self) -> Result<Mirror> {
        Ok(match self.from.as_deref() {
            None => Mirror::openwrt()?,
            Some(web) if web.starts_with("https://") => Mirror::web(web)?,
            Some(folder) => Mirror::folder(folder),
        })
    }

    fn version(&self, mirror: &Mirror) -> Result<String> {
        match &self.version {
            Some(version) => Ok(version.clone()),
            None => mirror.latest().context("OpenWrt's list of versions can't be read"),
        }
    }
}

pub fn run(command: Command, _say: &ask::Ask) -> Result<()> {
    match command {
        Command::Status(from) => {
            let (_, info) = saved::load()?.connect()?;
            let newest = from.version(&from.mirror()?)?;
            println!("This router: OpenWrt {}", info.board.version);
            println!("Newest:      OpenWrt {newest}");
            Ok(())
        }
        Command::Update { from, go_back, only_check } => update(&from, go_back, only_check),
        Command::First { model, from, to } => first(&model, &from, &to),
    }
}

fn update(from: &From, go_back: bool, only_check: bool) -> Result<()> {
    let client = owner_session()?;
    let router = identify(&client)?;
    println!("Router:    {} ({}), OpenWrt {}", router.model, router.board, router.version);

    let mirror = from.mirror()?;
    let version = from.version(&mirror)?;
    let release = mirror.release(&version, &router.target, &TrustedKey::openwrt()?)?;
    println!(
        "Release:   OpenWrt {} {}, signature is OpenWrt's own",
        release.version, release.revision
    );

    let build = release.build_for(&router)?;
    let image = build.update_image(&router)?;
    println!("Image:     {} ({} KB)", image.name, image.size / 1024);
    let folder = saved::folder()?.join("firmware").join(&version);
    let path = mirror.download(&release, &image.name, &folder, &mut |_| {})?;
    let image = VerifiedImage::check(&path, &build, &router)?;
    println!("Checked:   size, checksum, and the model inside the image");

    let direction = if go_back { Direction::AlsoBack } else { Direction::Forward };
    let mut plan = FlashPlan::new(image, direction)?;
    if only_check {
        println!("Everything fits. Nothing was sent to the router.");
        return Ok(());
    }

    println!("\nThis replaces the router's software. Keep it plugged in until it is back.");
    println!("The internet is off for a few minutes. Your settings are saved on this PC first.\n");
    let confirmed = loop {
        let typed = if plan.label_example().is_some() {
            ask::line("Type the model and version from the label under the router: ")?
        } else {
            match ask::line("Type FLASH to start: ")?.as_str() {
                "FLASH" => String::new(),
                _ => bail!("Stopped. Nothing was changed."),
            }
        };
        match plan.confirm(&typed) {
            Ok(confirmed) => break confirmed,
            Err((back, why)) => {
                println!("  {why}");
                plan = *back;
            }
        }
    };

    let done = confirmed.run(&client, &saved::folder()?.join("backups"), &mut |step| {
        println!(
            "{}",
            match step {
                Step::SavingBackup => "Saving the settings on this PC...",
                Step::Sending => "Sending the image...",
                Step::RouterIsChecking => "The router checks it too...",
                Step::Writing => "Writing. Don't unplug the router.",
                Step::Restarting => "The router is restarting...",
            }
        );
    })?;
    println!("Done: OpenWrt {} -> {}", done.before.version, done.now.version);
    if !done.agent_is_back {
        println!("The Hüter package did not come back. Run: hueter-router update-agent");
    }
    println!("Backup of the settings: {}", done.backup.display());
    Ok(())
}

/// The first install goes through the maker's own update page, so the tool
/// stops at a checked file and says what to do with it.
fn first(model: &str, from: &From, to: &Path) -> Result<()> {
    let mirror = from.mirror()?;
    let version = from.version(&mirror)?;
    let models = mirror.models(&version)?;

    let mut found = None;
    let mut close = None;
    for m in &models {
        match check_label(model, &m.titles) {
            Ok(()) => found = Some(m),
            Err(LabelError::VersionMissing { .. }) => close = Some(m),
            Err(LabelError::OtherModel { .. }) => {}
        }
    }
    let Some(found) = found else {
        if let Some(m) = close {
            bail!(
                "There are several hardware versions of this router. Look for the version on the \
                 label under it, such as {:?}.",
                m.titles.first().map(ToString::to_string).unwrap_or_default()
            );
        }
        bail!(
            "OpenWrt {version} has no router called {model:?}. Don't use an image for a similar one."
        );
    };

    let release = mirror.release(&version, &found.target, &TrustedKey::openwrt()?)?;
    let build = release.build(&found.id)?;
    // The signed list has the last word about the name, not the overview.
    check_label(model, build.titles())?;
    let image = build.factory_image()?;
    println!("Router:  {}", build.titles().first().map(ToString::to_string).unwrap_or_default());
    println!(
        "Release: OpenWrt {} {}, signature is OpenWrt's own",
        release.version, release.revision
    );
    let path = mirror.download(&release, &image.name, to, &mut |_| {})?;
    let image = FactoryImage::check(&path, &build)?;
    println!("Saved and checked: {}\n", image.file.path.display());
    println!("Next steps:");
    println!("  1. Compare the label under the router with the name above, letter by letter.");
    println!("  2. Read the page of this model at https://openwrt.org/toh/ for its own steps.");
    println!("  3. Connect this PC with a cable. Save a backup in the router's own menu.");
    println!("  4. Install the file on the update page of the router's own menu.");
    println!("  5. After it restarts: hueter-router claim 192.168.1.1");
    println!(
        "\nThis can't be undone with Hüter, and it can damage the router if the model is wrong."
    );
    Ok(())
}
