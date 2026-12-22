# hu-scan-worker

The only part of Hüter that looks inside files. It reads rules and then file
contents from stdin, and writes what matched to stdout. The protocol is in
`crates/hu-scan/src/protocol.rs`.

Before it reads anything it gives up rights. `src/sandbox.rs` lists what that means
on each system. On Windows, a worker that a file has taken over can't change
anything or start programs, but it could still read files and use the network.
Closing that gap needs an app container, which isn't built yet.

The rules run in [YARA-X](https://github.com/VirusTotal/yara-x). It needs a newer
Rust than the libraries in `crates/`, so this crate sets its own `rust-version`.
