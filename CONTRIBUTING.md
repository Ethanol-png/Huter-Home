# Contributing

Thank you for helping. You don't have to write code: reports of false alarms,
clearer wording, translations and tests on real hardware all matter.

## Set up

You need [Rust](https://rustup.rs), Node 22.12 or newer and
[pnpm](https://pnpm.io) 10. The right Rust version installs itself the first
time you run `cargo`.

On Linux, install the web view libraries too. On Debian and Ubuntu:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev libayatana-appindicator3-dev
```

Then:

```sh
pnpm install
pnpm tauri dev                        # the app
pnpm --filter @huter/desktop-ui dev   # only the screens, in a browser, with sample data
cargo test                            # the libraries
```

To scan with a development build, build the scanner and its threat data once:

```sh
cargo build -p hu-scan-worker
cargo run -p hu-rules -- fetch
cargo run -p hu-rules -- build 0.1.0 target/bundle
```

To build the Windows installer, build both and `drive-unlock` with `--release` and run
`pnpm tauri build --bundles nsis --config apps/desktop/unlock-app.windows.json --config apps/desktop/tauri.scanner.json`.

`AGENTS.md` has the project's rules, where things go, and every check that CI
runs. `docs/architecture.md` explains how the parts fit together.

## Sign off your work

Add `Signed-off-by: Your Name <you@example.com>` to each commit with
`git commit --signoff`. It says that you wrote the change, or may pass it on, as
described in the [Developer Certificate of Origin](https://developercertificate.org).
There is no contributor agreement to sign.

If an AI tool wrote a meaningful part of a change, say so in the pull request.
You are responsible for it either way. A person approves every change to a path
listed in `.github/CODEOWNERS`.

## Licence

Your contribution is licensed under GPL-3.0-or-later, or the licence named in
the crate you change.

Where review is needed most: [the reviewers' guide](docs/reviewers-guide.md). Steps for a release: [the checklist](docs/release-checklist.md).
