//! Turns the command list into Tauri permissions. A command that isn't in the
//! list, or isn't allowed by a file in `capabilities/`, can't be called from
//! the app's screens.

macro_rules! commands {
    ($($module:ident :: $name:ident),* $(,)?) => {
        const COMMANDS: &[&str] = &[$(stringify!($name)),*];
    };
}

include!("src/commands.rs");

fn main() {
    println!("cargo::rerun-if-changed=src/commands.rs");
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("the Tauri configuration is valid");
}
