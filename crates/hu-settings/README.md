# hu-settings

Switches Windows' own security and privacy settings to their safe side, and back.

- `src/setting.rs` has a table for each setting in the registry: the value, when it
  is fine as it is, and what it becomes if it isn't. To add one, add it to
  `Setting` or `MySetting`, and its words to `docs/copy/en/settings.toml`.
- A value that is already good is never changed, even if Hüter would have chosen
  another one.
- If a policy decides a setting, Hüter leaves it alone and says so.
- `Windows` is the only way to the real settings, so everything is tested on a
  pretend PC (`fake::Fake`).

`cargo test -p hu-settings` changes nothing on your PC. The tests in
`tests/this_pc.rs` do, so CI runs them on a throwaway Windows machine.
