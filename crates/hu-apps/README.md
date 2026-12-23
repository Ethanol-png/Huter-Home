# hu-apps

Lists the installed apps, starts an app's own uninstaller, and finds what it
leaves behind. Moving that away is `hu-cleaner`'s job.

## Rules this crate keeps

- **The app's own uninstaller does the work.** Hüter never deletes an installed
  app, because only the app knows what it put where. If administrator rights are
  needed, Windows asks.
- **The screen names an app, never a command.** The command is read from the
  app's own registry entry right before it runs.
- **A name is weak evidence.** A folder or registry key only counts if it lies
  where this app would have put it, and no app that is still installed could mean
  the same place. `names.rs` works out the names.
- **Nothing is ticked for the person.** A folder may hold saves or documents.
- **Everything can be undone.** Folders and shortcuts go to the holding area for
  7 days. A registry key is copied first and written back exactly.
- What needs administrator rights is shown, but stays.

Apps from the Microsoft Store aren't listed. Windows removes those completely.

## Folders nothing uses

`unused.rs` lists program folders that nothing seems to use. A Deep Clean may
offer to move one only if `orphaned.rs` passes it too: it is in the person's own
app data, holds libraries and nothing that can be started, no files a person may
have made and no links, every library names a maker that isn't Microsoft, none
is signed by Microsoft or loaded, and every place that could name the folder was
checked. It is never ticked for the person.

## Test

```sh
cargo test -p hu-apps
```

`examples/orphans.rs` checks on Windows that a loaded library and signatures are
told apart, and lists what would be offered. `examples/test_app.rs` installs a pretend app for the current user, removes it,
clears up and undoes it. CI runs it on Windows.
