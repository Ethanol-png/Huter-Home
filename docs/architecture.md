# Architecture

```text
apps/desktop            the app: runs as the signed-in user, no administrator rights
  └─ web/desktop-ui     its screens; can only call commands listed in capabilities/
crates/hu-core          shared types, the health score, plain-words text
crates/hu-update        checks signed releases and rule bundles
crates/hu-crypto        all other cryptography
crates/hu-vault         encrypted drives
crates/hu-backup        encrypted backups, kept in an encrypted drive
crates/hu-shred         the file shredder
crates/hu-photo         copies of pictures without their hidden details
apps/hu-drive-cli       encrypted drives and backups on the command line
apps/drive-unlock       opens a drive on PCs without Hüter; lies on the stick
crates/hu-router        talks to the router: firmware, settings, open ports
apps/router-cli         the same on the command line
router/                 what runs on an OpenWrt router
web/router-ui           the router's own page at /hueter/; talks only to that router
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

## Encrypted drives

`hu-vault` works in one folder and needs no administrator rights, so the app calls
it directly. The open drive and its keys stay in the app's own process. The screen
gets file names and sizes, never file contents or the drive key. It shows the
recovery code and setup key once, when they are made. The drive locks itself after
10 minutes without use. Files on the PC are picked in the system's own
dialog, which the app opens, so a screen can't name a path to read or write.

The installer brings a second small program, `huter-unlock`, that the app can copy
to a stick. It has no way to check that nobody replaced it, so the app compares it
with its own copy when the stick is plugged in.

`web/desktop-ui/src/lib/encryption/EncryptionPicker.svelte` has the two menus. Use
it for anything else that encrypts.

## The scanner

`hu-scan` walks folders, compares fingerprints, and sends the bytes of each file to
`hu-scan-worker`, a separate process that gave up its rights before it read anything.
The worker matches YARA rules and answers with their names. It never learns a file's
name. If a file makes it crash or hang, that file is reported as not checked and a new
worker takes over.

Files the person picks go to `hu-quarantine`, which stores them encrypted and can put
them back. Both run as the signed-in user.

`apps/hu-rules` builds the threat data from the sources in `rules/`. It is a tool for
maintainers and isn't part of the app. `docs/adr/0004-threat-data.md` says which sources
are used, and why others aren't.

## Backups and the shredder

A backup is an encrypted drive with a fixed layout inside, so it opens the same way.
The folders to back up are kept in `backups.json` in the app's data folder, together
with the date of the last backup, which the overview shows. Screens can take a
folder off that list. Adding one goes through the system's dialog.

The shredder has two steps. The first lists the files the person picked and keeps
that list in the app. The second gets only the list's number, so a screen can't name
a file to destroy, or shred something else than what it showed.

## Privacy

The app permissions list is read from Windows' own record and changes nothing.

`hu-photo` takes the details out of JPEG, PNG and WebP pictures without decoding
them: it keeps a list of parts and drops the rest. As with the shredder, the screen
gets a list and its number, never names a file, and originals are only read.

The opt-out and leak guides are in `docs/copy/en/guides/` and ship with the app. A
screen can name a step, never an address. Ticks are kept in `guides.json` in the
app's data folder. Opening a link hands the address to the browser; Hüter itself
makes no request.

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
| The router at home | The login and the settings | To show and change its settings, and its line on the overview | When the person opens or uses the router screen or the overview |
| A FRITZ!Box at home | The user name and password the person typed, over an encrypted connection | To read its status | When the person asks for it |
| `www.spamhaus.org` (asked by the router, not the PC) | A plain download, so Spamhaus sees the router's internet address | The DROP list of networks run by criminals, to block them. Credit: The Spamhaus Project, [terms](https://www.spamhaus.org/drop/terms/) | Once a day, only while the person has turned the blocking on |
| Everybody at home (`239.255.255.250`) | "Which router offers UPnP?" | To list ports that devices have opened | When the person asks for it |
