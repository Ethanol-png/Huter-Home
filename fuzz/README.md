# Fuzzing

The service treats everything it is sent as hostile (`crates/hu-ipc`). These two
programs throw generated input at it, on a pretend PC:

- `request`: anything at all, sent to the service by any kind of caller.
- `reply`: anything at all, sent back to the app.

A panic anywhere counts as a failure. The `Fuzz` workflow runs each for an hour.
To run one here, with a nightly Rust and `cargo install cargo-fuzz`:

```sh
mkdir -p fuzz/corpus/request
cargo +nightly fuzz run request fuzz/corpus/request fuzz/seeds/request -- -dict=fuzz/messages.dict
```

When a run finds something, add the input to `seeds/` once it is fixed.
