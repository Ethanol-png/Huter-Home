# hu-sysinfo

What Windows knows about this PC, the apps that start with it, its drives, and
the PC speed test.

- `probe`: the one way in. `Probe` can read the registry, WMI, event logs and a
  few settings, and has no function that changes anything. A failed read is a
  `ReadError`, so it can't be mistaken for "off". `probe::fake::Fake` stands in
  for a PC in tests.
- `drives`: the drives, their health as Windows reports it, and free space.
- `startup`: what starts with Windows, what Windows measured it costs, and a
  switch for the user's own items. It is the same switch as in Task Manager. The
  old value is read before the change; if it can't be read, nothing changes.
- `speed`: processor, memory and drives. Results are compared with this PC's own
  earlier results and never leave it. The temporary file is opened so that
  Windows deletes it even if Hüter is killed.

Outside Windows almost everything answers "unsupported".

## Test

```sh
cargo test -p hu-sysinfo
cargo run --release -p hu-sysinfo --example speed   # how closely results repeat
```
