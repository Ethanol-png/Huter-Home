//! Checks on a real Windows what the unit tests can't: that a loaded library is
//! told apart, and that signatures are read. It works on copies in a temporary
//! folder, and then only lists what would be offered on this PC.
#![allow(clippy::print_stdout, clippy::unwrap_used)]
#![allow(unsafe_code)] // Loads a copy of one of Windows' libraries.

fn main() {
    #[cfg(windows)]
    windows_checks::run();
    #[cfg(not(windows))]
    println!("These checks need Windows.");
}

#[cfg(windows)]
mod windows_checks {
    use std::path::PathBuf;
    use std::time::SystemTime;

    use hu_apps::installed;
    use hu_apps::orphaned::{self, Ask};
    use hu_apps::unused;
    use hu_cleaner::{Control, Locations};
    use windows::Win32::Foundation::FreeLibrary;
    use windows::Win32::System::LibraryLoader::LoadLibraryW;
    use windows::core::HSTRING;

    pub(super) fn run() {
        let folder = tempfile::tempdir().unwrap();
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        // A name with a space and a letter from outside ASCII, to see that it
        // gets through to PowerShell.
        let copy = folder.path().join("a cöpy.dll");
        std::fs::copy(windows.join(r"System32\version.dll"), &copy).unwrap();
        let unsigned = folder.path().join("unsigned.dll");
        std::fs::write(&unsigned, b"not a library").unwrap();

        assert!(!orphaned::in_use(&copy), "nothing has it yet");
        // SAFETY: a copy of a library of Windows' own, which is freed below.
        let loaded = unsafe { LoadLibraryW(&HSTRING::from(copy.as_path())) }.unwrap();
        assert!(orphaned::in_use(&copy), "it is loaded");
        // SAFETY: the handle from the call above, used by nothing else.
        unsafe { FreeLibrary(loaded) }.unwrap();
        assert!(!orphaned::in_use(&copy), "it is free again");

        let signers = orphaned::signers(&[copy.clone(), unsigned]).expect("Windows' answer");
        println!("Signers: {signers:?}");
        assert!(signers[0].contains("Microsoft"), "{}", signers[0]);
        assert_eq!(signers[1], "");
        assert_eq!(unused::maker(&copy).as_deref(), Some("Microsoft Corporation"));

        let probe = hu_sysinfo::probe::this_pc();
        let installed = installed::list(&*probe).unwrap();
        let locations = Locations::of_this_pc();
        let mut references = unused::references(&*probe, &installed, &locations);
        unused::add_shortcuts_and_tasks(&mut references, &locations);
        let search = unused::find(
            &installed,
            &references,
            &locations,
            &unused::maker,
            &Control::unattended(),
            SystemTime::now(),
        );
        let ask =
            Ask { maker: &unused::maker, signers: &orphaned::signers, in_use: &orphaned::in_use };
        let offered = orphaned::find(&search, &locations, &ask);
        println!("Unused folders: {}. Not checked: {:?}", search.folders.len(), search.not_checked);
        println!("Would be offered: {offered:#?}");
    }
}
