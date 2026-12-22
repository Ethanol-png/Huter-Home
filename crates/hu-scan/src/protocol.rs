//! How the scanner and its worker talk, over the worker's stdin and stdout.
//!
//! Every message is a frame: one byte that says what it is, the length as
//! eight little-endian bytes, and the content. The worker answers every frame
//! with one JSON [`Reply`]. The scanner treats the worker's answers as
//! untrusted: a file may have taken it over.

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};

use crate::report::{Detection, Engine};

/// Larger files are only compared by fingerprint.
pub const MAX_CONTENT: u64 = 128 * 1024 * 1024;
const MAX_RULES: u64 = 64 * 1024 * 1024;
const MAX_REPLY: u64 = 256 * 1024;
/// More than enough for one file. The rest is dropped.
const MAX_DETECTIONS: usize = 32;
const MAX_TEXT: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ask {
    /// Rule sources to load. Sent once, first.
    Rules = b'R',
    /// The content of a file.
    Scan = b'S',
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "reply")]
pub enum Reply {
    Ready { rules: usize },
    Checked { detections: Vec<Detection> },
    Failed { reason: String },
}

pub fn write_ask(to: &mut impl Write, ask: Ask, content: &[u8]) -> io::Result<()> {
    to.write_all(&[ask as u8])?;
    to.write_all(&(content.len() as u64).to_le_bytes())?;
    to.write_all(content)?;
    to.flush()
}

/// Reads the next request into `content`. `None` when the scanner has gone.
pub fn read_ask(from: &mut impl Read, content: &mut Vec<u8>) -> io::Result<Option<Ask>> {
    let mut kind = [0];
    if from.read(&mut kind)? == 0 {
        return Ok(None);
    }
    let (ask, limit) = match kind[0] {
        b'R' => (Ask::Rules, MAX_RULES),
        b'S' => (Ask::Scan, MAX_CONTENT),
        _ => return Err(invalid("unknown request")),
    };
    read_content(from, content, limit)?;
    Ok(Some(ask))
}

pub fn write_reply(to: &mut impl Write, reply: &Reply) -> io::Result<()> {
    let json = serde_json::to_vec(reply)?;
    to.write_all(&(json.len() as u64).to_le_bytes())?;
    to.write_all(&json)?;
    to.flush()
}

pub fn read_reply(from: &mut impl Read) -> io::Result<Reply> {
    let mut json = Vec::new();
    read_content(from, &mut json, MAX_REPLY)?;
    let mut reply = serde_json::from_slice(&json)?;
    if let Reply::Checked { detections } = &mut reply {
        detections.truncate(MAX_DETECTIONS);
        for detection in detections {
            // The worker only runs rules.
            detection.engine = Engine::Rules;
            clean(&mut detection.rule);
            if let Some(author) = &mut detection.author {
                clean(author);
            }
        }
    }
    Ok(reply)
}

fn read_content(from: &mut impl Read, content: &mut Vec<u8>, limit: u64) -> io::Result<()> {
    let mut length = [0; 8];
    from.read_exact(&mut length)?;
    let length = u64::from_le_bytes(length);
    if length > limit {
        return Err(invalid("a message is too long"));
    }
    content.clear();
    // `take` rather than reserving: the length is only a claim until the bytes
    // are here.
    if from.take(length).read_to_end(content)? as u64 != length {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
}

/// Text that ends up on the screen: one line, no control characters.
pub(crate) fn clean(text: &mut String) {
    *text = text.chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect();
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Kind;

    #[test]
    fn requests_and_answers_survive_the_trip() {
        let mut wire = Vec::new();
        write_ask(&mut wire, Ask::Rules, b"rule").unwrap();
        write_ask(&mut wire, Ask::Scan, b"").unwrap();
        let (mut wire, mut content) = (wire.as_slice(), Vec::new());
        assert_eq!(read_ask(&mut wire, &mut content).unwrap(), Some(Ask::Rules));
        assert_eq!(content, b"rule");
        assert_eq!(read_ask(&mut wire, &mut content).unwrap(), Some(Ask::Scan));
        assert_eq!(content, b"");
        assert_eq!(read_ask(&mut wire, &mut content).unwrap(), None);
    }

    #[test]
    fn a_worker_that_was_taken_over_cannot_flood_or_pose_as_another_engine() {
        let detection = Detection {
            engine: Engine::Fingerprint,
            kind: Kind::Malware,
            rule: format!("a\n\u{1b}[2J{}", "x".repeat(1000)),
            author: None,
        };
        let mut wire = Vec::new();
        write_reply(&mut wire, &Reply::Checked { detections: vec![detection; 100] }).unwrap();
        let Reply::Checked { detections } = read_reply(&mut wire.as_slice()).unwrap() else {
            panic!("the kind of answer changed");
        };
        assert_eq!(detections.len(), MAX_DETECTIONS);
        assert_eq!(detections[0].engine, Engine::Rules);
        assert_eq!(detections[0].rule.chars().count(), MAX_TEXT);
        assert!(!detections[0].rule.contains(char::is_control));

        let huge = u64::MAX.to_le_bytes();
        assert!(read_reply(&mut huge.as_slice()).is_err());
        let cut_short = [9, 0, 0, 0, 0, 0, 0, 0, b'{'];
        assert!(read_reply(&mut cut_short.as_slice()).is_err());
    }
}
