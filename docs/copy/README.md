# Plain-words text

Every sentence Hüter shows about a finding lives here, one folder per language
and one file per crate or module: `docs/copy/en/checkup.toml`,
`docs/copy/en/drive.toml` and so on. `hu-core` builds every file in, so adding a
file is all it takes.

```toml
["checkup.firewall.off"]
title = "Windows Firewall is off"
label = "Firewall"
short = "Off on {profile} networks"
means = "Other devices on your network can reach this PC more easily."
will_do = "Turn the firewall on for {profile} networks. You can undo this."
button = "Turn on"
```

- The id is `<module>.<check>.<outcome>`, in quotes, and never changes once
  released.
- `title` and `means` ("What this means") are always needed.
- `label` and `short` are for lists such as the one on the overview: the check's
  own name, and the outcome in a few words. Lists use `title` without them.
- `will_do` ("What we'll do") is needed whenever there is a `button`.
- `button` names the action: "Turn on", "Move to quarantine". Never "OK" or
  "Fix".
- `{name}` is filled in from the finding's parameters.

In Rust:

```rust
Finding::new(
    "checkup.firewall",
    Module::Protect,
    Area::Protection,
    Status::Attention,
    TextRef::new("checkup.firewall.off").with("profile", "Public"),
)
```

Write for someone who has never thought about security. Say what is true and
what happens next, never blame the person, and don't frighten them. A test
refuses a few alarmist phrases such as "critical" and "at risk".

English is the source. Another language may leave texts out; those are shown in
English until they are translated.

The files in `en/guides/` are not finding texts. They are the checklists on the
Privacy and "Help and guides" screens, and the app reads and tests them itself. Give every number and
waiting time a page to check it against, and update `checked`.
