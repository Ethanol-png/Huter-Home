# Where to look first

The ten places where a mistake would hurt most. Paths are from the root of the
repository.

| # | Place | What could go wrong | What to check | Tests |
| --- | --- | --- | --- | --- |
| 1 | `crates/hu-ipc/src/caller.rs` | Another user's program gets the service to change the PC | Who is asking is taken from Windows, never from the message | `crates/hu-ipc/tests/service.rs` |
| 2 | `crates/hueterd` and each crate's `actions.rs` | A request does more than its name says | Parameters are read strictly; no command text is passed in | the `tests/` folder of each crate with actions |
| 3 | `crates/hu-fix/src/engine.rs` | A change can't be taken back, or the history lies | The record is written before the change, and a failed change is put back | `crates/hu-fix/tests/engine.rs` |
| 4 | `crates/hu-update` | A forged or old update or rule bundle is accepted | Signatures, versions and lengths are checked before use | `crates/hu-update/tests` |
| 5 | `crates/hu-vault`, `crates/hu-crypto` | A drive opens without its key, or is damaged | No new primitives; wrong and damaged input fails cleanly | the `tests/` folders of both |
| 6 | `crates/hu-quarantine` | A held file runs, or is restored over another | Stored encrypted; restore never overwrites | `crates/hu-quarantine/tests` |
| 7 | `crates/hu-scan`, `apps/hu-scan-worker` | A hostile file takes over the scanner | The worker gives up its rights before reading anything | `crates/hu-scan/tests` |
| 8 | `crates/hu-cleaner`, `crates/hu-shred` | The wrong files are removed | Only listed places; links are not followed | the `tests/` folders of both |
| 9 | `crates/hu-router`, `router/` | A router is left unreachable or unprotected | The model and image are checked, and a setting that cuts you off goes back | `apps/desktop/tests/router.rs`, `.github/workflows/router.yml` |
| 10 | `apps/desktop/capabilities`, `apps/desktop/src/commands.rs` | A screen can do something it shouldn't | No command takes a path from the screen | `apps/desktop/tests/commands.rs` |

Found something? See [SECURITY.md](../SECURITY.md) and report it privately.
