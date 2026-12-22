#!/bin/sh
# Rewrites the TypeScript types of every crate that has a `bindings` feature. The
# arguments go to cargo.
set -eu
cd "$(dirname "$0")/.."
for manifest in $(grep -l '^bindings = ' crates/*/Cargo.toml apps/*/Cargo.toml); do
  set -- "$@" -p "$(sed -n 's/^name = "\(.*\)"/\1/p' "$manifest" | head -n 1)"
done
exec cargo test --features bindings "$@"
