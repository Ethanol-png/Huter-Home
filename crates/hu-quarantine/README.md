# hu-quarantine

Keeps flagged files where they can't run, with a way back. The format is in
[`docs/formats/quarantine.md`](../../docs/formats/quarantine.md).

- A file is only taken if its SHA-256 is still the one that was scanned.
- The original is deleted after its encrypted copy was read back and matched. A
  crash at any moment leaves the file in at least one place.
- A restore never replaces another file, and never writes through a folder that has
  become a link.
- A damaged copy is an error, and stays listed.
- The key is next to the files. Encryption keeps them from running and stops other
  programs from reacting to them; it isn't meant to keep them secret.

It works with the rights of whoever calls it.

Test it with `cargo test -p hu-quarantine`.
