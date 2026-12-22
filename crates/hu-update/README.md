# hu-update

Decides whether a downloaded release or rule bundle may be used. The format is in
[`docs/formats/update-manifest.md`](../../docs/formats/update-manifest.md) and the
keys in [`docs/keys.md`](../../docs/keys.md).

- The signature is checked before anything else is read.
- Every failure is an error; the installed version stays.
- `openwrt` checks the signature on OpenWrt's releases. OpenWrt's public key is
  built in.
- It has no network access and never runs or replaces a file.
- A `VerifiedManifest` can only come from `verify`.

Test it with `cargo test -p hu-update`. The tests make their own keys.
