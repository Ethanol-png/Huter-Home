//! The Hüter Home desktop app.
//!
//! It runs as the signed-in user, without administrator rights. The screens in
//! `web/desktop-ui` can only call what is listed in `commands.rs` and allowed
//! in `capabilities/`.

pub mod checks;
pub mod modules;

macro_rules! commands {
    ($($module:ident :: $name:ident),* $(,)?) => {
        fn command_handler<R: tauri::Runtime>()
        -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
            tauri::generate_handler![$(crate::modules::$module::$name),*]
        }
    };
}

include!("commands.rs");

/// Registers everything the app needs. Tests use it with Tauri's mock runtime.
pub fn configure<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    configure_with(builder, modules::backup::record_file())
}

/// The same, with the backup record somewhere else. Tests use a temporary
/// folder, so that they never touch the record of the PC they run on.
pub fn configure_with<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    backup_record: Option<std::path::PathBuf>,
) -> tauri::Builder<R> {
    builder
        .manage(checks::Checks::all())
        .manage(modules::drive::Drives::default())
        .manage(modules::backup::Backups::new(backup_record))
        .manage(modules::shred::Shredder::default())
        .invoke_handler(command_handler())
}

/// Starts the app and returns when its window closes.
pub fn run() -> tauri::Result<()> {
    configure(tauri::Builder::default()).run(tauri::generate_context!())
}
