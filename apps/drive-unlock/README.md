# Open Huter Drive

A small program that lies next to an encrypted drive on a USB stick and opens it on
PCs without Hüter. It needs no installation and no administrator rights.

It can open a drive, add files, move in the files lying beside it, copy files out
and lock it again. Making drives, changing passwords and everything else stay in
the app.

- Windows: `Open Huter Drive.exe`. Linux: `Open Huter Drive`.
- The installer brings it along as `huter-unlock`. The app copies it to every new
  drive on a stick, offers it for older ones, and compares it with its own copy
  whenever the stick is plugged in.
- It is linked with `/SWAPRUN`, so Windows reads all of it into memory before
  running it from a stick. Without that, pulling the stick out could end it before
  it had locked.
- It is a separate program with its own small interface (`egui`), because the app's
  needs a web view that isn't on every PC.

## Rules

- It remembers nothing on a PC unless the person ticks the box, which is off.
- It makes no network calls.
- It never writes a decrypted file to the drive it opened.
- Whoever holds the stick can replace this file with a program that steals the
  password. The app warns about that on the owner's PC. On another PC nothing can.

Test it with `cargo test -p drive-unlock`. The tests click through the real window
without a screen.
