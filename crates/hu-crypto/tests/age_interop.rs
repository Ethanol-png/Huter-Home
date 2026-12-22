//! Post-quantum keys are plain `age` keys. These files were made with the
//! official `age` 1.3.2 command line tool, not with this crate.

#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use hu_crypto::{Key32, pq::KeyPair};

#[test]
fn opens_a_key_locked_by_the_age_tool() {
    let pair = KeyPair::from_key_file(include_bytes!("data/age-cli-key.txt"), "").unwrap();
    let key = pair.unwrap(include_bytes!("data/age-cli-wrapped.age")).unwrap();
    let expected: Vec<u8> = (0..32).collect();
    assert_eq!(key.expose().as_slice(), expected);
}

/// The other direction: needs `age` 1.3 or newer installed, so it only runs
/// when asked for: `cargo test -p hu-crypto -- --ignored`.
#[test]
#[ignore = "needs the age command line tool"]
fn the_age_tool_opens_a_key_locked_by_us() {
    let dir = std::env::temp_dir().join(format!("hu-age-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let key_file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/age-cli-key.txt");
    let pair = KeyPair::from_key_file(&std::fs::read(key_file).unwrap(), "").unwrap();
    let key = Key32::random().unwrap();
    let wrapped = dir.join("wrapped.age");
    std::fs::write(&wrapped, pair.public_key().wrap(&key).unwrap()).unwrap();
    let out = std::process::Command::new("age")
        .args(["-d", "-i", key_file])
        .arg(&wrapped)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.stdout, key.expose());
}
