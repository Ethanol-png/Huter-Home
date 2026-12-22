# hueterd

The service that makes changes to the whole PC. Windows starts it as the system,
so it is kept small: it does what is listed in `src/actions.rs`, and nothing else.

- **To add an action**, implement `hu_fix::Action` in your own crate and add a
  line to `src/actions.rs`.
- `hu-ipc` decides who may ask. `hu-fix` writes the way back before each change.
- Its files are in `C:\ProgramData\Hueter Home`, which only the system and
  administrators can open.
- It only installs from Program Files, where other programs can't replace it.
- The program itself is `apps/desktop/src/bin/hueterd.rs`, so that the installer
  puts it next to the app. The installer calls `hueterd install` and
  `hueterd uninstall`, and the uninstaller `hueterd remove`.
- **To take something back when Hüter is removed**, add a function to `CLEAN_UP` in
  `src/actions.rs`.

`tests/windows/service.ps1` checks the installed service in CI.
