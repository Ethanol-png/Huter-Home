# hu-sysinfo

What Windows knows about this PC, its parts, the apps that start with it, and the
PC speed test.

- `probe`: the one way in. `Probe` can read the registry, WMI, event logs and a
  few settings, and has no function that changes anything. A failed read is a
  `ReadError`, so it can't be mistaken for "off". `probe::fake::Fake` stands in
  for a PC in tests.
- `drives`: the drives, free space, and their health: what Windows says and, for
  NVMe drives, their own health log. That log needs no administrator rights. The
  one of SATA drives does, so for those the card shows less instead of guessing.
  One line a day is kept in a local file for the temperature chart.
- `battery`, `devices`, `about`: battery wear, drivers and devices that don't
  work, and what the PC is made of. The serial number is only read when the
  person asks for it.
- `quiet`: whether a game, a film or a presentation fills the screen. Anything
  that runs in the background or shows a message asks this first.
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
cargo run -p hu-sysinfo --example pc_report         # what "This PC" shows
```
