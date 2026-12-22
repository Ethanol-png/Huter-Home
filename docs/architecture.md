# Architecture

```text
apps/desktop            the app: runs as the signed-in user, no administrator rights
  └─ web/desktop-ui     its screens; can only call commands listed in capabilities/
crates/hu-core          shared types, the health score, plain-words text
crates/hu-update        checks signed releases and rule bundles
crates/hu-router        talks to the router: firmware, settings, open ports
apps/router-cli         the same on the command line
router/                 what runs on an OpenWrt router
web/design-system       colours, type, icons, components
docs/copy               every sentence shown about a finding
docs/formats            JSON Schemas and file formats
docs/adr                decisions and why they were made
```

Other crates sit next to these in `crates/`, one per subject, and depend on
`hu-core`. Each has a README with its purpose and rules.

## How a result reaches the screen

1. A crate implements `hu_core::Check`. It reads something and returns a
   `Finding`: a status, an area of the health score, and the id of its words.
2. `Checks::all()` in the app lists every check. `run_checks` runs them. A check
   that breaks becomes `Unknown`.
3. `Overview::from_findings` works out the score, the verdict and what to do
   first.
4. `Catalog` turns ids into words from `docs/copy`.
5. The `dashboard` command sends the result to the overview screen.

The score is the weighted average of the areas that were checked. One urgent
finding caps it at 49. "Your home is protected" appears only when every
Protection check has an answer and nothing is urgent.

## How a change will be made

This isn't built yet. `hu-core` already has the types. A privileged service will
accept a fixed list of named actions over a named pipe, write an `UndoRecord`
first, make the change, and check that it worked. There will be no way to ask it
to run a command.

## The screens

The web view loads only files that ship with the app. Its content policy allows
no remote scripts, styles, fonts, pictures or connections. `commands.rs` lists
every command; `build.rs` makes a permission for each, and a file in
`capabilities/` has to grant it.

In a plain browser the screens show made-up results, and the title bar says
"Sample data". The app never loads those.

## Network calls

Each one is added to this table with its reason before it ships.

| Where to | What is sent | Why | When |
| --- | --- | --- | --- |
| `downloads.openwrt.org` | The version and the router's chip family, as part of the file names | To find, check and download router firmware | When the person asks for it |
| The router at home | The login and the settings | To show and change its settings | When the person opens or uses the router screen |
| Everybody at home (`239.255.255.250`) | "Which router offers UPnP?" | To list ports that devices have opened | When the person asks for it |
