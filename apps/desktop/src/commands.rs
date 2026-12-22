// Every command the screens can call: `module::command`, one per line. The
// function lives in `src/modules/<module>.rs`.
//
// This file is read twice: by `build.rs` to make a permission for each command
// and by `lib.rs` to register it. A new command also needs
// "allow-<command-with-dashes>" in `capabilities/<module>.json`.
commands! {
    overview::dashboard,
    drive::drive_menus,
    drive::drive_list,
    drive::drive_travel_app,
    drive::drive_put_travel_app,
    drive::drive_pick_folder,
    drive::drive_password_strength,
    drive::drive_setup_start,
    drive::drive_setup_confirm,
    drive::drive_make_key,
    drive::drive_create,
    drive::drive_unlock,
    drive::drive_is_trusted,
    drive::drive_current,
    drive::drive_lock,
    drive::drive_add,
    drive::drive_copy_out,
    drive::drive_remove,
    drive::drive_check,
    drive::drive_change_password,
    drive::drive_new_recovery_code,
    drive::drive_save_card,
}
