# hu-backup

Encrypted backups with several versions. A backup is a drive from
[`hu-vault`](../hu-vault) with a fixed layout inside, described in
[`docs/formats/backup-v1.md`](../../docs/formats/backup-v1.md). The reasons are in
[ADR 6](../../docs/adr/0006-backups.md).

- `Backup` makes, runs, checks and restores.
- `record` is what this PC remembers: the folders to back up and when that last
  worked. `LastBackupCheck` turns it into a finding for the overview.

## Rules

- No cryptography in here. It belongs in `hu-crypto`, by way of `hu-vault`.
- Only read what is backed up. Never write to it.
- Restoring makes a new folder and replaces nothing.
- Whatever can't be read is reported, and never quietly dropped from a version.
- Tests use temporary folders. The backup in `tests/data` must restore forever.

Test it with `cargo test -p hu-backup`.
