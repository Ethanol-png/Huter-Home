# Threat data

| File | Holds |
| --- | --- |
| `sources.toml` | Where rules and fingerprints come from, each pinned to a commit |
| `leave-out.txt` | Rules that flagged a harmless file |
| `huter/` | Our own rules |

Rules from other projects aren't copied into this repository. They are downloaded
when a bundle is built:

```sh
cargo run --release -p hu-rules -- fetch
cargo run --release -p hu-rules -- build 0.1.0 target/bundle
cargo build --release -p hu-scan-worker
target/release/hu-rules clean target/bundle /usr/bin    # any folders you know are harmless
```

`.github/workflows/rules.yml` does the same on Windows, over Windows' own files.
Nothing is signed or published by it. That needs the rules key and the maintainer
([`docs/keys.md`](../docs/keys.md)).

## A rule flagged something harmless

Add a line to `leave-out.txt`: the source, a slash, the rule's name, and why. Tell
the rule's author too.

## Adding a source

Its licence must let anyone pass the data on, for any purpose. Say where the terms
are in the pull request. [`docs/adr/0004-threat-data.md`](../docs/adr/0004-threat-data.md)
lists what we couldn't take.
