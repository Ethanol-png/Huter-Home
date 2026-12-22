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
- A check offers a fix with `action.offer(&params)`. The app sends back only the
  id of the finding, never the parameters.
- A `Look` only reads, for what a normal user can't read.

Test it with `cargo test -p hu-fix`. The tests use a pretend PC.
