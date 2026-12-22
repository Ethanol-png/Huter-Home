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

## Test

```sh
cargo test -p hu-apps
```

`examples/test_app.rs` installs a pretend app for the current user, removes it,
clears up and undoes it. CI runs it on Windows.
