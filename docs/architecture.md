# Architecture

```text
apps/desktop            the app: runs as the signed-in user, no administrator rights
  └─ web/desktop-ui     its screens; can only call commands listed in capabilities/
crates/hu-core          shared types, the health score, plain-words text
crates/hu-fix           makes changes that can be taken back, and the undo history
crates/hu-update        checks signed releases and rule bundles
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

## How a change is made

1. A crate implements `hu_fix::Action`: read the state, change it, put it back. A
   check puts the offer on its finding with `action.offer(&params)`.
2. The screen sends the id of the finding the person clicked. The app looks up
   the fix that belongs to it.
3. `hu_fix::Engine` writes an `UndoRecord`, makes the change, and reads the state
   again. If the change didn't work it is put back, and the screen says so.

There is no way to ask for anything that isn't in the engine's list of actions,
and no action runs a command that it is given.

## The screens

The web view loads only files that ship with the app. Its content policy allows
no remote scripts, styles, fonts, pictures or connections. `commands.rs` lists
every command; `build.rs` makes a permission for each, and a file in
`capabilities/` has to grant it.

In a plain browser the screens show made-up results, and the title bar says
"Sample data". The app never loads those.

## Network calls

None yet. Each one is added to this table with its reason before it ships.

| Where to | What is sent | Why | When |
| --- | --- | --- | --- |
