# hu-maintenance

Windows' own upkeep, for the whole PC: a restore point, clearing what updates
leave behind, clearing stored update downloads, a check of Windows' own files,
and drive optimisation.

- Each task is one of Windows' own tools with fixed arguments, run by the Hüter
  service. No path, drive letter or other word from the app reaches them.
- None can be undone, and none is offered as an undo for anything else.
- System Protection is never switched on for the person. If it is off, the
  restore point fails and says so.
- The component clean-up never uses `/ResetBase`, always asks an administrator,
  and doesn't start while Windows waits for a restart.
- The file check is DISM's scan of the store Windows repairs itself from (and a
  repair only if that finds damage), then System File Checker. What was found is
  read from PowerShell's answer and Windows' servicing log, which don't change
  with the PC's language. If it can't be read, the result is unknown.
- Drives are left to `defrag /O`, so that a solid-state drive is trimmed and never
  defragmented.

`cargo run -p hu-maintenance --example upkeep` looks at this PC and changes
nothing. CI runs it with `--yes --components`, and then with `--yes --files`, on throwaway
Windows machines.
