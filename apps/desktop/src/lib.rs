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
    builder
        .manage(checks::Checks::all())
        .manage(modules::drive::Drives::default())
        .manage(modules::network::Running::default())
        .invoke_handler(command_handler())
}

/// Starts the app and returns when its window closes.
pub fn run() -> tauri::Result<()> {
    configure(tauri::Builder::default())
        .setup(|app| {
            modules::network::watch(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
}
