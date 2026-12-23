//! Who made a network card, from the first half of its address.
//!
//! `data/makers.gz` is made from the public IEEE register by
//! `examples/make_data.rs`. See `data/README.md`.

use std::collections::HashMap;
use std::io::Read;
use std::sync::LazyLock;

use flate2::read::GzDecoder;

use crate::Mac;

static MAKERS: LazyLock<HashMap<Box<str>, Box<str>>> = LazyLock::new(|| {
    let mut text = String::new();
    // The file is part of the program, and a test reads all of it.
    if GzDecoder::new(&include_bytes!("../data/makers.gz")[..]).read_to_string(&mut text).is_err() {
        return HashMap::new();
    }
    text.lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(prefix, name)| (prefix.into(), name.into()))
        .collect()
});

/// The maker, or nothing for made-up and unregistered addresses.
pub fn maker(mac: Mac) -> Option<&'static str> {
    if mac.is_made_up() {
        return None;
    }
    let hex: String = mac.0.iter().map(|byte| format!("{byte:02x}")).collect();
    // Small makers share a block, so the longest match is the right one.
    [9, 7, 6].iter().find_map(|&length| MAKERS.get(&hex[..length]).map(AsRef::as_ref))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_large_and_small_makers() {
        assert!(MAKERS.len() > 50_000, "{}", MAKERS.len());
        assert_eq!(maker("00:00:00:12:34:56".parse().unwrap()), Some("Xerox"));
        assert!(maker("b8:27:eb:00:00:01".parse().unwrap()).unwrap().contains("Raspberry Pi"));
        assert_eq!(maker("da:a1:19:00:00:01".parse().unwrap()), None);
    }
}
