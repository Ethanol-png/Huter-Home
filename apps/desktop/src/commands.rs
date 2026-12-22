// Every command the screens can call: `module::command`, one per line. The
// function lives in `src/modules/<module>.rs`.
//
// This file is read twice: by `build.rs` to make a permission for each command
// and by `lib.rs` to register it. A new command also needs
// "allow-<command-with-dashes>" in `capabilities/<module>.json`.
commands! {
    clean::junk_find,
    clean::junk_files,
    clean::junk_clean,
    clean::recycle_bin_empty,
    clean::job_stop,
    files::places,
    files::large_files_find,
    files::large_files_remove,
    files::duplicates_find,
    files::duplicates_remove,
    files::disk_map,
    overview::dashboard,
    protect::open_settings,
    speed::speed_results,
    speed::speed_test,
    speed::speed_forget,
    startup::startup_items,
    startup::startup_switch,
    undo::changes,
    undo::change_undo,
    undo::held_files,
    undo::held_restore,
    undo::held_delete,
}
