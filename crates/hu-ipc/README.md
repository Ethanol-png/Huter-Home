# hu-ipc

The line between the app and the `hueterd` service: a named pipe on this PC that
carries a short, fixed list of requests.

- Everything that arrives is treated as hostile. A request has at most 64 KiB and
  five seconds to arrive, and unknown fields are errors.
- `caller` decides who may ask for what:

  | Who asks | Change that makes the PC safer | Any other change |
  | --- | --- | --- |
  | A program of another user, a service, another PC | refused | refused |
  | The signed-in user, not an administrator | Windows asks | Windows asks |
  | The signed-in user, an administrator | allowed | Windows asks |
  | A program that already has administrator rights | allowed | allowed |

- "Windows asks" means its own prompt for an administrator (UAC). The app gets a
  random ticket, starts `hueterd approve <ticket>` as administrator, and the
  service lets the waiting request through. A ticket works once, and dies with
  its connection.
- While a change takes long, the service sends how far it is, at least every
  20 seconds. It finishes the change even if the app closes.
- Replies never contain the saved old state, which can be another user's.
- The app checks that the system or the administrators own the pipe before it
  says anything.

A message is its length in four bytes, smallest first, followed by JSON. See
`Request` and `Reply` in `src/message.rs`.

Test it with `cargo test -p hu-ipc`. The rules run on any system. The Windows side
is tested by `tests/windows/service.ps1` against the installed service.
