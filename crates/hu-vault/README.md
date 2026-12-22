# hu-vault

Encrypted drives: a folder on a USB stick or PC whose files, names and folders
can only be read by its owner. The format is in
[`docs/formats/drive-v1.md`](../../docs/formats/drive-v1.md), the reasons in
[ADR 3](../../docs/adr/0003-encrypted-drives.md).

- `Vault` makes, opens and changes a drive.
- `menu` has the words for the "Encryption type" and "Cipher" menus. Use it
  wherever Hüter encrypts something, so that the promises stay the same.
- `trust` keeps authenticator setup keys in the system's credential store.
- `drives` lists the USB drives that are plugged in.

## Rules

- Never format a drive, and never touch anything outside the vault's folder. The
  one exception is deleting originals, when the person asked for it and the
  encrypted copy has been read back and matched.
- A drive may come from a stranger. Nothing in it is trusted before its check
  passes, and a name in it can never lead outside the folder the person picked.
- Tests use temporary folders. No test touches a real drive.
- Drives in `tests/data` must open forever.

Test it with `cargo test -p hu-vault`. CI also runs the tests on FAT32 and exFAT
images; to do that yourself, set `TMPDIR` to a folder on one.
