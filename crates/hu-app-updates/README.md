# hu-app-updates

Finds newer versions of the installed apps and installs them, through winget, the
package manager that comes with Windows.

- `Winget::updates()` lists apps with a newer version, and `Winget::install()`
  updates one of them and reports how far it is. It never installs an app that
  isn't there already.
- `UpdateApp` is the same as an action, so that it shows up in the undo history. An
  update can't be undone, and the history says so.
- winget downloads the maker's own installer and checks that the file is the one its
  catalog expects. Hüter downloads and runs nothing itself.
- If the maker wants new terms accepted, Hüter doesn't accept them for the person.
  It says so and leaves the app alone.
- Everything runs as the signed-in user. If an installer needs administrator rights,
  Windows asks.

Windows needs `winmd/Microsoft.Management.Deployment.winmd` next to the program to
talk to winget: it describes winget's types. The installer puts it there
(`apps/desktop/tauri.windows.conf.json`), and `tests/this_pc.rs` does for itself.

`src/windows/winget.rs` is generated from `Microsoft.Management.Deployment.winmd`,
which is in the NuGet package `Microsoft.WindowsPackageManager.ComInterop` 1.29.380
(MIT licence), with `windows-bindgen` 0.65.0 and these arguments: `--flat --in default
<winmd> --filter <the types that src/windows/mod.rs uses>`.

`tests/this_pc.rs` installs an old version of a small app and updates it. CI runs it
on a throwaway Windows machine.
