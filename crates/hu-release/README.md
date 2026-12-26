# hu-release

Gets the newest release of Hüter from this repository's GitHub releases, for the
app's updater and for the small downloader (`apps/hu-download`).

- Nothing is used before [`hu-update`](../hu-update) has checked the signature.
- Without a release key in `src/key.rs`, every release is refused.
- Only HTTPS, and only the files the signed manifest lists.
- The installer is checked through a handle that stops it being changed, and is
  held until it has been started.
- Nothing is downloaded or started unless the person asked for it.

Test it with `cargo test -p hu-release`. The tests make their own keys and serve
made-up releases from this machine.
