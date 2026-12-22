# 4. A small service for changes to the whole PC

Some fixes need administrator rights. The app is a web view with a lot of code in
it, so it shouldn't have them.

## Decision

**A service, `hueterd`, runs as the system.** It does a fixed list of changes and
nothing else. The app asks it over a named pipe (`hu-ipc`).

**Every request is checked against who sent it.** The service reads the caller's
account from the pipe. Another user's programs, other services and other PCs are
refused. A change that makes the PC safer is made for a signed-in administrator
without a prompt. Anything else makes Windows ask for an administrator (UAC).

**The app checks the service too.** It talks only to a pipe that the system or
the administrators own, so another program can't pretend to be the service.

**The old state is written first.** The service keeps its undo history in a folder
only the system and administrators can write to. A change can't be made if that
record can't be written.

## What follows

- A program running as a signed-in administrator can ask for the safer changes
  without a prompt. They only strengthen the PC, and each is in the history.
- Real-time protection has no undo, because turning it off would weaken the PC.
  Settings that a company or school manages are left alone.
- Uninstalling Hüter removes the service. Changes that were made stay, as they
  are ordinary Windows settings. Something that only makes sense while Hüter is
  there has to be added to `CLEAN_UP` in `crates/hueterd`.
