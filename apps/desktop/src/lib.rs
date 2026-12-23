//! The Hüter Home desktop app.
//!
//! It runs as the signed-in user, without administrator rights. The screens in
//! `web/desktop-ui` can only call what is listed in `commands.rs` and allowed
//! in `capabilities/`.

mod answer;
pub mod checks;
pub mod fixes;
pub mod folders;
pub mod jobs;
pub mod modules;

use hu_apps::leftovers::Leftovers;
use hu_cleaner::duplicates::Duplicates;
use hu_cleaner::junk::Preview;
use hu_cleaner::large::LargeFiles;
use tauri::Manager as _;

use modules::apps::Removing;
use modules::clean::Shown;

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
        .manage(jobs::Jobs::default())
        .manage(modules::deep::Deep::default())
        .manage(Shown::<Preview>::default())
        .manage(Shown::<LargeFiles>::default())
        .manage(Shown::<Duplicates>::default())
        .manage(modules::drive::Drives::default())
        .manage(modules::network::Running::default())
        .manage(modules::backup::Backups::new(backup_record))
        .manage(modules::shred::Shredder::default())
        .manage(modules::photo::Photos::default())
        .manage(modules::guides::Guides::new(folders::data().map(|data| data.join("guides.json"))))
        .manage(Shown::<Leftovers>::default())
        .manage(Removing::default())
        .manage(modules::router::Routers::default())
        .manage(Shown::<hu_scan::Report>::default())
        .manage(modules::scan::Picked::default())
        .manage(modules::scan::Asked::default())
        .manage(modules::watch::Watch::default())
        .manage(Shown::<hu_secrets::Search>::default())
        .invoke_handler(command_handler())
}

/// What has to happen even if nobody opens the screen it belongs to. Those
/// screens say so if it fails.
fn housekeeping() {
    // Opening the holding area deletes the files whose seven days are over.
    let _ = folders::Cleaner::of_this_pc();
    let drives = hu_sysinfo::drives::list(&*hu_sysinfo::probe::this_pc());
    if let Some((history, drives)) = folders::drive_history().zip(drives.ok()) {
        let _ = history.record(&drives, time::OffsetDateTime::now_utc());
    }
}

/// Starts the app and returns when its window closes.
pub fn run() -> tauri::Result<()> {
    std::thread::spawn(housekeeping);
    configure(tauri::Builder::default())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let asked = modules::scan::asked_path(std::env::args_os());
            app.state::<modules::scan::Asked>().set(asked);
            modules::watch::start(app.handle().clone());
            modules::network::watch(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
}
