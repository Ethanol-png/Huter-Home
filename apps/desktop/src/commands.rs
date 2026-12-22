// Every command the screens can call: `module::command`, one per line. The
// function lives in `src/modules/<module>.rs`.
//
// This file is read twice: by `build.rs` to make a permission for each command
// and by `lib.rs` to register it. A new command also needs
// "allow-<command-with-dashes>" in `capabilities/<module>.json`.
commands! {
    overview::dashboard,
}
