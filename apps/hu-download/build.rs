//! Gives the program Hüter's icon and the name Windows shows for it.

fn main() {
    println!("cargo::rerun-if-changed=../desktop/icons/icon.ico");
    // Only when building on Windows, where the resource compiler is.
    if cfg!(windows) && std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        tauri_winres::WindowsResource::new()
            // A full path: the resource compiler looks from its own folder.
            .set_icon(concat!(env!("CARGO_MANIFEST_DIR"), "/../desktop/icons/icon.ico"))
            .set("ProductName", "Hüter Home")
            .set("FileDescription", "Download Hüter Home")
            .compile()
            .expect("the icon can be built in");
    }
}
