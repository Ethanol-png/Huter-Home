//! Takes a stick away while its files are moving into its drive. That needs a
//! stick that can be made to fail, so it runs from `tests/drives/pull.sh`.

#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::{env, fs, path::Path, process::Command};

use hu_crypto::{Cipher, kdf::KdfParams};
use hu_vault::{
    NewMethod, NewVault, Secret, VAULT_FOLDER, Vault, VaultPath, loose, trust::MemoryTrustStore,
};

const PASSWORD: &str = "otter-lamp-gravel-sunday";
const FILES: u8 = 10;
const SIZE: usize = 5_000_000;

#[test]
#[ignore = "needs a stick that can be pulled out: see tests/drives/pull.sh"]
fn a_stick_pulled_out_while_files_move_in_loses_nothing() {
    let var = |name: &str| env::var(name).unwrap_or_else(|_| panic!("{name} isn't set"));
    let stick = Path::new(&var("HU_PULL_STICK")).to_path_buf();
    let (pull, replug) = (var("HU_PULL"), var("HU_REPLUG"));
    let folder = stick.join(VAULT_FOLDER);
    let trust = MemoryTrustStore::default();
    let open = || {
        Vault::unlock(&folder, &Secret::Password(PASSWORD), None, &trust, 1_800_000_000).unwrap()
    };

    // Before anything was deleted, between deletions, and near the end. The
    // stick is small enough that room has to be made on the way.
    for at in [2_000_000, 17_000_000, 31_000_000, 47_000_000] {
        for left in fs::read_dir(&stick).unwrap() {
            let left = left.unwrap().path();
            if left.is_dir() {
                fs::remove_dir_all(left).unwrap();
            } else {
                fs::remove_file(left).unwrap();
            }
        }
        let new = NewVault {
            name: "Stick",
            cipher: Cipher::default(),
            method: NewMethod::Password { password: PASSWORD },
            kdf: KdfParams::MINIMUM,
        };
        drop(Vault::create(&folder, &new, &trust, 1_800_000_000).unwrap());
        for n in 0..FILES {
            fs::write(stick.join(name(n)), content(n)).unwrap();
        }
        run("sync");

        let mut vault = open();
        let mut pulled = false;
        let moved = vault.move_in(&mut |done| {
            if !pulled && done >= at {
                run(&pull);
                pulled = true;
            }
            true
        });
        assert!(pulled, "never got to {at} bytes: {moved:?}");
        assert!(moved.is_err(), "pulled at {at}, yet it says {moved:?}");
        drop(vault);
        run(&replug);

        let mut vault = open();
        for n in 0..FILES {
            let beside = fs::read(stick.join(name(n))).ok();
            let inside = read(&vault, &name(n));
            assert!(
                beside.as_ref() == Some(&content(n)) || inside.as_ref() == Some(&content(n)),
                "{} is lost after a pull at {at}",
                name(n)
            );
        }
        let report = vault.check();
        assert!(report.damaged.is_empty() && report.missing.is_empty(), "{report:?}");

        // And the move can be finished, without a second copy of anything.
        let report = vault.move_in(&mut |_| true).unwrap();
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        assert!(loose::beside(&stick).unwrap().is_empty());
        assert_eq!(vault.list().len(), usize::from(FILES), "{:?}", vault.list());
        for n in 0..FILES {
            assert_eq!(read(&vault, &name(n)), Some(content(n)));
        }
    }
}

fn name(n: u8) -> String {
    format!("file-{n}.bin")
}

fn content(n: u8) -> Vec<u8> {
    (0..SIZE).map(|i| ((i / 7) as u8).wrapping_mul(31).wrapping_add(n)).collect()
}

fn read(vault: &Vault, name: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut file = vault.open(&VaultPath::new(name).unwrap()).ok()?;
    std::io::Read::read_to_end(&mut file, &mut bytes).ok()?;
    Some(bytes)
}

fn run(command: &str) {
    let status = Command::new("sh").args(["-c", command]).status().unwrap();
    assert!(status.success(), "{command}");
}
