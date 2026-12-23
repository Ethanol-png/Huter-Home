# hu-fix

Makes changes to a PC in a way that can be taken back.

- A change is an `Action`: `read` the state, `apply` the change, `restore` the
  state. Anything not in the engine's `Actions` list can't be run.
- The `Engine` writes the old state to the `Journal` before it changes anything,
  and reads the state again afterwards. A change that failed is put back.
- `Reach::User` actions run in the app. `Reach::Pc` actions run in the `hueterd`
  service, and their history is in a folder only administrators can write to.
- `Approval` says when Windows has to ask an administrator. If you aren't sure,
  use `Approval::Always`.
- `action.offer(&params)` is the offer of a fix that goes on a finding. When the
  person clicks, the action reads the parameters strictly before anything
  happens.
- A slow action reports how far it is with `apply_telling`. One change is made at
  a time, and a second one is told that Hüter is busy. The history can be read
  meanwhile.
- An action whose `read` can't tell afterwards whether it ran, such as a
  clean-up, implements `interrupted`, so that a cut-off change isn't forgotten.
- A `Look` only reads, for what a normal user can't read.

Test it with `cargo test -p hu-fix`. The tests use a pretend PC.
