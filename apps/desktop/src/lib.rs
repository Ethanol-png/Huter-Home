//! The Hüter Home desktop app.
//!
//! It runs as the signed-in user, without administrator rights. The screens in
//! `web/desktop-ui` can only call what is listed in `commands.rs` and allowed
//! in `capabilities/`.

mod answer;
pub mod autostart;
pub mod checks;
pub mod fixes;
pub mod folders;
pub mod jobs;
pub mod modules;
#[cfg(windows)]
mod tray;

use hu_apps::leftovers::Leftovers;
use hu_cleaner::duplicates::Duplicates;
use hu_cleaner::junk::Preview;
use hu_cleaner::large::LargeFiles;
use tauri::{
    DragDropEvent, Emitter as _, Manager as _, PhysicalPosition, PhysicalRect, PhysicalSize,
    WindowEvent,
};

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
        .manage(modules::app_update::Found::default())
        .manage(modules::deep::Deep::default())
        .manage(Shown::<Preview>::default())
        .manage(Shown::<LargeFiles>::default())
        .manage(Shown::<Duplicates>::default())
        .manage(modules::drive::Drives::default())
        .manage(modules::folder_lock::FolderLock::default())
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
        .manage(modules::sandbox::SandboxPicked::default())
        .manage(modules::scan::Asked::default())
        .manage(modules::watch::Watch::default())
        .manage(Shown::<hu_secrets::Search>::default())
        .manage(modules::trust::Shown::default())
        .manage(modules::health_report::Shown::default())
        .on_window_event(scan_what_is_dropped)
        .invoke_handler(command_handler())
}

/// Files and folders dropped on the window are scanned. The paths are taken here,
/// from the system, so the screen never names one. The screen hears only that
/// something is over the window, and that there is something to scan.
fn scan_what_is_dropped<R: tauri::Runtime>(window: &tauri::Window<R>, event: &WindowEvent) {
    let WindowEvent::DragDrop(drag) = event else { return };
    match drag {
        DragDropEvent::Enter { paths, .. } if !paths.is_empty() => {
            let _ = window.emit("drop-over", true);
        }
        DragDropEvent::Leave => {
            let _ = window.emit("drop-over", false);
        }
        DragDropEvent::Drop { paths, .. } => {
            let _ = window.emit("drop-over", false);
            if !paths.is_empty() {
                window.state::<modules::scan::Asked>().set_dropped(paths);
                let _ = window.emit("scan-asked", ());
            }
        }
        _ => {}
    }
}

/// What has to happen even if nobody opens the screen it belongs to. Those
/// screens say so if it fails.
fn housekeeping() {
    // Opening the holding area deletes the files whose seven days are over.
    let _ = folders::Cleaner::of_this_pc();
    // The installer of an earlier update has done its work.
    if let Some(data) = folders::data() {
        hu_release::clear(&data.join("updates"));
    }
    let drives = hu_sysinfo::drives::list(&*hu_sysinfo::probe::this_pc());
    if let Some((history, drives)) = folders::drive_history().zip(drives.ok()) {
        let _ = history.record(&drives, time::OffsetDateTime::now_utc());
    }
}

/// Starts the app and returns when its window closes.
pub fn run() -> tauri::Result<()> {
    std::thread::spawn(housekeeping);
    configure(one_window_only(tauri::Builder::default()))
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let asked = modules::scan::asked_path(std::env::args_os());
            app.state::<modules::scan::Asked>().set(asked);
            // Before it is shown. A window that stays where Windows put it can
            // still be used, so a failure here stops nothing.
            if let Some(window) = app.get_webview_window("main") {
                let _ = fit_to_screen(&window);
            }
            open_or_wait(app.handle());
            modules::watch::start(app.handle().clone());
            modules::network::watch(app.handle());
            // Here, so that a second start doesn't tidy away what the first uses.
            std::thread::spawn(modules::sandbox::forget_old);
            Ok(())
        })
        .run(tauri::generate_context!())
}

/// A second start, such as from the right-click menu, goes to the window that is
/// already there. This has to be the first plugin.
#[cfg(windows)]
fn one_window_only(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            let asked = modules::scan::asked_path(arguments.into_iter().map(Into::into));
            tray::open_window(app);
            if asked.is_some() {
                app.state::<modules::scan::Asked>().set(asked);
                // The screen then asks what for.
                let _ = app.emit("scan-asked", ());
            }
        }))
        .on_window_event(tray::keep_running)
}

#[cfg(not(windows))]
fn one_window_only(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
}

/// The smallest window the screens are laid out for, as in `tauri.conf.json`.
const SMALLEST: (f64, f64) = (960.0, 640.0);

/// Puts the window in the middle of the screen, above the taskbar and no larger
/// than the room there is: many screens are smaller than it asks to be.
fn fit_to_screen<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()? else { return Ok(()) };
    let (at, size) = place(window.outer_size()?, monitor.work_area());
    // A screen with less room than the smallest layout still gets all of it.
    let smallest = tauri::LogicalSize::new(SMALLEST.0, SMALLEST.1);
    let smallest: PhysicalSize<u32> = smallest.to_physical(monitor.scale_factor());
    window.set_min_size(Some(PhysicalSize::new(
        smallest.width.min(size.width),
        smallest.height.min(size.height),
    )))?;
    window.set_size(size)?;
    window.set_position(at)
}

/// Where a window of this size goes in this room, and how large it can be.
fn place(
    wanted: PhysicalSize<u32>,
    room: &PhysicalRect<i32, u32>,
) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let size =
        PhysicalSize::new(wanted.width.min(room.size.width), wanted.height.min(room.size.height));
    let middle = |from: i32, spare: u32| from.saturating_add_unsigned(spare / 2);
    let at = PhysicalPosition::new(
        middle(room.position.x, room.size.width - size.width),
        middle(room.position.y, room.size.height - size.height),
    );
    (at, size)
}

/// Started by hand, the window opens. Started by Windows at sign-in, Hüter waits
/// by the clock, and opens the window if it can't put its icon there.
fn open_or_wait<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    #[cfg(windows)]
    if autostart::is_switched_on(&*hu_settings::this_pc()) == Some(true) {
        let shown = tray::show(app);
        if shown.is_ok() && std::env::args_os().any(|argument| argument == autostart::QUIET) {
            return;
        }
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(x: i32, y: i32, width: u32, height: u32) -> PhysicalRect<i32, u32> {
        PhysicalRect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        }
    }

    #[test]
    fn a_small_screen_gets_a_window_that_fits_above_its_taskbar() {
        // 1280x800 with a taskbar of 40, as on the PC this was found on.
        let (at, size) = place(PhysicalSize::new(1300, 820), &room(0, 0, 1280, 760));
        assert_eq!((at.x, at.y), (0, 0));
        assert_eq!((size.width, size.height), (1280, 760));
    }

    #[test]
    fn a_large_screen_gets_the_window_in_its_middle() {
        // A second screen to the left, with the taskbar at the top.
        let (at, size) = place(PhysicalSize::new(1600, 1000), &room(-2560, 40, 2560, 1400));
        assert_eq!((at.x, at.y), (-2080, 240));
        assert_eq!((size.width, size.height), (1600, 1000));
    }
}
