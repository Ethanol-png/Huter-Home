//! Builds `docs/copy/<language>/*.toml` into the crate, so adding a file there
//! is all it takes to add text.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn main() -> io::Result<()> {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let root = manifest_dir.join("../../docs/copy").canonicalize()?;
    println!("cargo::rerun-if-changed={}", root.display());

    let mut code = String::from("pub(super) const COPY: &[(&str, &str, &str)] = &[\n");
    for language in sorted(&root)?.into_iter().filter(|p| p.is_dir()) {
        println!("cargo::rerun-if-changed={}", language.display());
        for file in sorted(&language)? {
            if file.extension().is_some_and(|e| e == "toml") {
                writeln!(
                    code,
                    "    ({:?}, {:?}, include_str!({:?})),",
                    name(&language),
                    format!("{}/{}", name(&language), name(&file)),
                    file.display().to_string()
                )
                .expect("writing to a string");
            }
        }
    }
    code.push_str("];\n");

    let out = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo")).join("copy.rs");
    fs::write(out, code)
}

fn sorted(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths =
        fs::read_dir(dir)?.map(|e| e.map(|e| e.path())).collect::<io::Result<Vec<_>>>()?;
    paths.sort();
    Ok(paths)
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
