//! Makes the files in `data/`. See `data/README.md`.
//!
//! `cargo run -p hu-netscan --example make_data -- <index.json> <geoip> <geoip6>`

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs::{File, read_to_string};
use std::io::Write;
use std::net::Ipv6Addr;
use std::path::Path;

use flate2::Compression;
use flate2::write::GzEncoder;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [makers, geoip, geoip6] = &args[..] else {
        panic!("give the paths of index.json, geoip and geoip6");
    };

    let makers: BTreeMap<String, String> =
        serde_json::from_str(&read_to_string(makers).unwrap()).unwrap();
    let mut text = String::new();
    for (prefix, owner) in &makers {
        let name = tidy(owner.lines().next().unwrap_or_default());
        if !name.is_empty() && !name.eq_ignore_ascii_case("private") {
            text += &format!("{}\t{name}\n", prefix.to_ascii_lowercase());
        }
    }
    save("makers.gz", text.as_bytes());

    let v4 = blocks(&read_to_string(geoip).unwrap(), |ip| ip.parse().unwrap());
    let v6 = blocks(&read_to_string(geoip6).unwrap(), |ip| {
        (u128::from(ip.parse::<Ipv6Addr>().unwrap()) >> 64) as u64
    });
    let mut bytes = Vec::new();
    for table in [v4, v6] {
        number(&mut bytes, table.len() as u64);
        let mut last = 0;
        for (start, country) in table {
            number(&mut bytes, start - last);
            bytes.extend(country.as_bytes());
            last = start;
        }
    }
    save("countries.gz", &bytes);
}

fn save(name: &str, bytes: &[u8]) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data").join(name);
    let mut file = GzEncoder::new(File::create(&path).unwrap(), Compression::best());
    file.write_all(bytes).unwrap();
    file.finish().unwrap();
    println!("{}: {} bytes", path.display(), path.metadata().unwrap().len());
}

/// "XEROX CORPORATION" is "Xerox" to everybody but a lawyer.
fn tidy(name: &str) -> String {
    const LEGAL: &[&str] = &[
        "inc",
        "incorporated",
        "corp",
        "corporation",
        "co",
        "company",
        "ltd",
        "limited",
        "llc",
        "gmbh",
        "ag",
        "sa",
        "srl",
        "bv",
        "ab",
        "oy",
        "as",
        "kg",
        "plc",
        "pty",
        "pte",
        "spa",
        "sas",
        "coltd",
        "private",
    ];
    let mut words: Vec<&str> = name.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    while words.len() > 1 {
        let last = words[words.len() - 1].replace('.', "").to_ascii_lowercase();
        if LEGAL.contains(&last.as_str()) || last == "&" {
            words.pop();
        } else {
            break;
        }
    }
    let shouted = name.len() > 5 && !name.chars().any(char::is_lowercase);
    let word = |word: &str| {
        if shouted && word.len() > 3 {
            word[..1].to_owned() + &word[1..].to_lowercase()
        } else {
            word.to_owned()
        }
    };
    words
        .into_iter()
        .map(|w| if w.is_ascii() { word(w) } else { w.to_owned() })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Joins neighbours in the same country and marks the gaps with `??`.
fn blocks(text: &str, start_of: impl Fn(&str) -> u64) -> Vec<(u64, String)> {
    let mut blocks: Vec<(u64, String)> = Vec::new();
    // The first address nobody has claimed yet.
    let mut free = 0;
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let mut parts = line.split(',');
        let (first, last) = (start_of(parts.next().unwrap()), start_of(parts.next().unwrap()));
        let country = parts.next().unwrap();
        // Two entries can share their first 64 bits. The first one keeps them.
        let first = first.max(free);
        if first > last || country.len() != 2 || !country.bytes().all(|b| b.is_ascii_uppercase()) {
            continue;
        }
        if first > free {
            blocks.push((free, "??".to_owned()));
        }
        if first > free || blocks.last().is_none_or(|(_, owner)| owner != country) {
            blocks.push((first, country.to_owned()));
        }
        free = last.checked_add(1).unwrap();
    }
    blocks.push((free, "??".to_owned()));
    blocks
}

fn number(bytes: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        bytes.push(value as u8 | 0x80);
        value >>= 7;
    }
    bytes.push(value as u8);
}
