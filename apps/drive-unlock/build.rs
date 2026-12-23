//! Gives the program Hüter's icon and the name Windows shows for it, and lets
//! it outlive the stick it was started from.

fn main() {
    println!("cargo::rerun-if-changed=../desktop/icons/icon.ico");
    // Started from a stick, Windows then reads the whole program in first, so
    // that pulling the stick out can't crash it before it has locked.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        println!("cargo::rustc-link-arg-bins=/SWAPRUN:CD");
        println!("cargo::rustc-link-arg-bins=/SWAPRUN:NET");
    }
    // Only when building on Windows, where the resource compiler is.
    if cfg!(windows) && std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        tauri_winres::WindowsResource::new()
            // A full path: the resource compiler looks from its own folder.
            .set_icon(concat!(env!("CARGO_MANIFEST_DIR"), "/../desktop/icons/icon.ico"))
            .set("ProductName", "Hüter Home")
            .set("FileDescription", "Open Hüter Drive")
            .compile()
            .expect("the icon can be built in");
    }
}
