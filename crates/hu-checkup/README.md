# hu-checkup

The security and privacy checks. `checks()` returns all of them.

- A check only reads, through `hu_sysinfo::Probe`.
- If anything it needs can't be read, the result is `Unknown` with the check's
  own words (`<check id>.unknown`). It is never `Good`.
- Words are in `docs/copy/en/checkup.toml`. A test fails if a result has no
  words, or if words are left over.
- `settings_page` names the Windows Settings page for a check. A screen can name
  a check, never an address.

`updates.rs` has a table with the dates on which Microsoft stops sending fixes
for each Windows version. It needs a new line each autumn:
<https://learn.microsoft.com/windows/release-health/windows11-release-information>

## Add a check

Write a function `fn(&dyn Probe, SystemTime) -> Read<Seen>`, add it to `CHECKS`
in `lib.rs`, add its words, and test each outcome in `tests/checks.rs`.

## Test

```sh
cargo test -p hu-checkup
cargo run -p hu-checkup --example this_pc   # what they say about this PC
```
