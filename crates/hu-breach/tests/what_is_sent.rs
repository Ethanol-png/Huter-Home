//! Reads what really leaves the PC, with a small web server.
#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

use hu_breach::{BreachError, Leaks};

/// SHA-1 of "password", split where the service wants it.
const PREFIX: &str = "5BAA6";
const REST: &str = "1E4C9B93F3F0682250B6CF8331B7EE68FD8";

/// Answers one request, and returns it.
fn server(status: &'static str, body: String) -> (Leaks, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let leaks = Leaks::at(format!("http://{}", listener.local_addr().unwrap()));
    let request = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        let length = body.len();
        let head = format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\n");
        write!(stream, "{head}Location: /elsewhere\r\nConnection: close\r\n\r\n{body}").unwrap();
        String::from_utf8(request).unwrap()
    });
    (leaks, request)
}

#[test]
fn only_five_characters_of_the_hash_are_sent() {
    let (leaks, request) = server("200 OK", format!("{}:3\r\n{REST}:52256179", "0".repeat(35)));
    assert_eq!(leaks.times_seen("password"), Ok(52_256_179));

    let request = request.join().unwrap().to_ascii_lowercase();
    assert!(request.starts_with(&format!("get /range/{PREFIX} http/1.1\r\n").to_ascii_lowercase()));
    assert!(request.contains("add-padding: true"));
    assert!(!request.contains("password"));
    // Not even one more character.
    assert!(!request.contains(&format!("{PREFIX}{}", &REST[..1]).to_ascii_lowercase()));
    let headers: Vec<_> = request.lines().skip(1).filter_map(|l| l.split(':').next()).collect();
    for header in &headers {
        let expected = ["accept", "add-padding", "user-agent", "host", ""];
        assert!(expected.contains(header), "{header} is sent too");
    }
}

#[test]
fn a_password_that_is_not_in_the_list_was_not_seen() {
    let (leaks, _) = server("200 OK", format!("{}:3", "0".repeat(35)));
    assert_eq!(leaks.times_seen("password"), Ok(0));
}

#[test]
fn no_answer_is_never_a_good_result() {
    for status in ["503 Busy", "302 Found", "404 Not Found"] {
        let (leaks, _) = server(status, format!("{}:3", "0".repeat(35)));
        assert_eq!(leaks.times_seen("password"), Err(BreachError::BadAnswer), "{status}");
    }
    // Nothing listens on port 9 of this PC.
    let nobody = Leaks::at("http://127.0.0.1:9");
    assert_eq!(nobody.times_seen("password"), Err(BreachError::NoConnection));
}
