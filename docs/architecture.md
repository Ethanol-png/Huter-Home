# Architecture

```text
apps/desktop            the app: runs as the signed-in user, no administrator rights
  └─ web/desktop-ui     its screens; can only call commands listed in capabilities/
crates/hu-core          shared types, the health score, plain-words text
crates/hueterd          the service that makes changes to the whole PC
crates/hu-ipc           the line between the app and that service
crates/hu-fix           makes changes that can be taken back, and the undo history
crates/hu-update        checks signed releases and rule bundles
crates/hu-release       fetches releases from GitHub and starts their installer
apps/hu-download        the small program that downloads and installs Hüter
apps/release-tool       writes and checks a release's manifest, for the maintainer
crates/hu-netscan       looks at the home network and this PC's connections
crates/hu-netspeed      the network speed test
crates/hu-firewall      rules in Windows' own firewall, and travel mode
crates/hu-crypto        all other cryptography
crates/hu-vault         encrypted drives
crates/hu-backup        encrypted backups, kept in an encrypted drive
crates/hu-shred         the file shredder
crates/hu-extensions    lists the browsers' extensions and what they can reach
crates/hu-certificates  lists the trusted root certificates that aren't Windows' own
crates/hu-maintenance   restore point, Windows' own clean-up and file check, drive optimisation
crates/hu-windows-update  Windows updates and drivers: the list, and installing the chosen ones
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
android/                the phone app, built with Gradle; see android/README.md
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

1. A crate implements `hu_fix::Action`: read the state, change it, put it back.
   The app puts the offer of a fix on each finding that has one
   (`apps/desktop/src/fixes.rs`).
2. When the person clicks, the screen names the action and its parameters. The
   app makes the person's own changes itself and asks the service for the rest.
3. `hu_fix::Engine` writes an `UndoRecord`, makes the change, and reads the state
   again. If the change didn't work it is put back, and the screen says so.

There is no way to ask for anything that isn't in the engine's list of actions.
Each action reads its parameters strictly, and none runs a command that it is
given. [The service](adr/0004-service.md) says who may ask for what.

## Installing and updating

A release on GitHub holds a manifest, its signature and the installers. The small
downloader and the app's updater both use `hu-release`: it has `hu-update` check the
signature, downloads the installer the manifest lists into a new folder, checks it
through a handle that stops it being changed, and starts it. Windows asks for an
administrator. Until a release key is built in, both refuse every release. See
[releasing.md](releasing.md).

## Defender's offline scan

The change `defender.offline-scan` asks Defender to restart the PC and scan before
Windows is fully running. It is asked for every time and can't be undone. Hüter only
knows that Windows accepted the request; the result shows in Windows Security.

## Browser extensions

`hu-extensions` reads the profiles of Chrome, Edge, Brave and Firefox as the signed-in
user and lists what is installed. It states facts only: no verdict, and nothing in the
health score. What can't be read is reported as not read. Names and manifests are
treated as hostile text.

## Trusted root certificates

`hu-certificates` opens the root stores of the PC and the account, both group policy
stores and the organisation's store with Windows' certificate functions, read-only and
only if they exist. It leaves out what chains to a Microsoft root by Windows' own
policy check and what is in the PC's store of third-party authorities, and lists the
rest as facts. Nothing is fetched, parsed or removed, and nothing counts in the health
score. A store that can't be read is reported as not read. Someone with administrator
rights could hide a certificate, which the screen says.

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

## The network screen

Looking around needs no administrator rights, so the app does it itself. While it is
open, it also notes outages, new devices and apps that use the network for the first
time ([ADR 5](adr/0005-new-app-prompts.md)). Its lists stay in the app's own folder.
A new device goes into the watch timeline and raises a Windows notification, under the
same limit of one unprompted pop-up a day. Switching watching off stops both.

Changes go to the service: `hu-firewall` for rules, kinds of networks, lock-down and
travel mode, and `hu-dns` for the DNS part of travel mode. Both parts of travel mode
are written to the undo history with the same finding, so ending it takes back both.

`tests/network` builds a home and a line of known speed inside one Linux machine.

## Watching the protections

About once an hour while Hüter is open, the watcher runs the security checks for
Defender's protections, the firewall, SmartScreen, the permission prompt, old file
sharing, Remote Desktop, the driver blocklist, memory integrity and Secure Boot, and
no other checks. One that was on and is now off, on two looks a minute apart, goes into
the timeline once. A change the person took back in Hüter's undo history is accepted
silently. The first look, and the first after an update of Hüter, only remember.
"Unknown" is neither said nor remembered. Nothing is switched back.

While Windows reports a game, a full screen or a presentation, only urgent things pop
up. The rest waits in the timeline and doesn't use up the day's one pop-up.

## Starting with Windows

Off until the person switches it on, on the Activity screen. It is one value under the
user's `Run` key, made by the change `hueter.start-with-windows`, so the undo history
has it and the uninstaller removes it. While it is on, an icon sits by the clock and
closing the window only hides it. Starting Hüter a second time, also from the
right-click menu, goes to the copy that is already running.

## The scanner

`hu-scan` walks folders, compares fingerprints, and sends the bytes of each file to
`hu-scan-worker`, a separate process that gave up its rights before it read anything.
The worker matches YARA rules and answers with their names. It never learns a file's
name. If a file makes it crash or hang, that file is reported as not checked and a new
worker takes over. On Windows the installer also gives the worker's program no network, with
one Windows Firewall rule that the uninstaller removes.

Files and folders dropped on the window are scanned too. The app takes their paths from the
system's drop event, keeps the full ones that exist (100 at most) and tells the screen only
how many there are.

A USB drive that is new to this PC gets an offer to scan it, and nothing more. The screen
names it by the serial number in the watch timeline; the app looks up its letter again
before it scans.

Files the person picks go to `hu-quarantine`, which stores them encrypted and can put
them back. Both run as the signed-in user.

`apps/hu-rules` builds the threat data from the sources in `rules/`. It is a tool for
maintainers and isn't part of the app. `docs/adr/0004-threat-data.md` says which sources
are used, and why others aren't.

## The secret file finder

`hu-secrets` looks through the person's own folders. It reads small text files to
recognise keys and wallet words; everything else is judged by its name, and files that
are only in the cloud are never opened. For each file it says whether it is inside a
OneDrive folder (from the user's registry entries) or a Dropbox folder (from Dropbox's
`info.json`), comparing whole folder names, and what Windows says about the drive's
encryption. Unknown stays unknown. The screen gets paths and places, never contents,
and nothing is saved.

## Open in Windows Sandbox

For a file the person picks in the system's own dialog. The app copies it into a fresh
folder below `sandbox` in its data folder, keeps Windows' "downloaded from the internet"
note on the copy, writes a `.wsb` beside that folder and starts
`System32\WindowsSandbox.exe`. The sandbox sees only the copy's folder, read-only, and has
no network, clipboard, printer, microphone, camera or graphics card sharing. Protected
client is on, and nothing runs by itself. Defender isn't touched: if it blocks the copy,
that is the end of it. Old copies are deleted at the next use, when the app starts and by
the uninstaller. It keeps a file apart from the person's files; it doesn't show that the
file is safe.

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

The guides are in `docs/copy/en/guides/` and ship with the app: the opt-out and leak
guides on the Privacy screen, the rest on "Help and guides". A screen can name a step, never an address. Ticks are kept in `guides.json` in the
app's data folder. Opening a link hands the address to the browser; Hüter itself
makes no request. The same goes for the page about the browser extension (`extension/`)
on the Protect screen, whose address the app holds. Hüter can't tell whether the
extension is installed.

## The screens

The web view loads only files that ship with the app. Its content policy allows
no remote scripts, styles, fonts, pictures or connections. `commands.rs` lists
every command; `build.rs` makes a permission for each, and a file in
`capabilities/` has to grant it.

In a plain browser the screens show made-up results, and the title bar says
"Sample data". The app never loads those.

## Settings

The Trust part reads this file, the threat model and the list of cryptography as they
were when the app was built, so the screen and the documents can't differ.

The support report is built from a list of what may be in it: versions, the kind of
processor, whether the service answers and watching is on, and each finding's id and
status. No other text goes in. The person reads it all first and saves it where they
like; Hüter sends it nowhere. Writing it runs the same checks as the overview, so it
makes the same calls.

The health report (`modules/health_report.rs`) is built once, from redacted findings,
their plain words, the dates of the last scan and backup, and the number of changes and
timeline events of the last 30 days. Evidence is never used. The screen shows that
structure and saving writes one HTML page made from it: every value is escaped, and the
page's own content policy lets it load and run nothing. What can't be read says "not
checked" or "incomplete". It is made only when asked, and Hüter sends it nowhere.

"Your data" copies or deletes what Hüter keeps about the person. The screen names a
kind of data by an id from a fixed list in `modules/own_data.rs`, never a path, and only
that list's files are touched: the data folder is never deleted as a whole. Quarantine,
held files, the undo history, encrypted drives and backups, the router's files and the
note that watching is off always stay. A copy goes into a new folder and is not redacted.

## Network calls

Each one is added to this table with its reason before it ships.

| Where to | What is sent | Why | When |
| --- | --- | --- | --- |
| `github.com`, which hands downloads to `release-assets.githubusercontent.com` | Nothing but the request, so GitHub sees the internet address | To find a newer Hüter and download it | "Check for a new version" and "Download and install" in Settings; also once a day when Hüter opens, if the person switches that on; and when the person runs the downloader |
| Every address of the home network, and the multicast addresses for mDNS and SSDP | A short "who is there" | The device list | When "Devices" is opened, and every five minutes while the app is open |
| Devices at home that describe themselves over UPnP | A request for that description | Names and kinds of devices | Together with the device list |
| 18 well-known ports of each device at home | An attempt to connect, and nothing else | Open doors | "Check the devices" |
| This PC's own DNS servers | `example.com`, `malware.testcategory.com`, `isitblocked.org`, `whoami.akamai.net` and one made-up name | Whether DNS works, filters and invents answers | When "Wi-Fi and DNS" is opened |
| `9.9.9.10` (Quad9, without a filter) | One of the two blocked test names | To tell "blocked" from "no longer exists" | Together with the DNS check |
| This PC's own DNS server | The addresses an app is connected to | Their names | When the places of an app are opened |
| `www.cloudflare.com` | Nothing but the request | The home's public address | "Yes, ask both" |
| `internetdb.shodan.io` | The home's public address | Open doors a public scanner has seen | "Yes, ask both" |
| `www.cisa.gov` | Nothing but the request. The list of flaws is compared on this PC | Known flaws of devices at home | "Check for known flaws", at most once a day |
| `locate.measurementlab.net`, and the test server it names | The test data. M-Lab publishes the result with the public address | The speed test | "Test the speed", after agreeing to that once. Also daily or weekly while the app is open, if the person switches that on |
| `api.pwnedpasswords.com` | The first 5 of the 40 characters of the password's SHA-1 hash | To see whether a password is in a known leak | When the person clicks "Check for leaks" |
| Microsoft's app list, by way of Windows' package manager (winget) | A request for the list. The comparison with the installed apps happens on the PC | To find newer versions of apps | When the checkup runs, a Deep Clean scans or the App updates screen opens, at most every 30 minutes |
| The app maker's download server, by way of winget | A download request | To install an update | When the person clicks "Update", or ticks an app in a Deep Clean and applies |
| Windows Update, or the update server the PC is set to, by way of Windows' own update service | What Windows itself sends when it looks for updates | To list the updates and drivers Windows offers this PC | When a Deep Clean scans, unless updates are paused or managed by an organisation |
| The same | A download request | To install an update or a driver | When the person ticks it in a Deep Clean and applies |
| Windows Update, or the source the PC is set to, by way of Windows' own servicing tools | What Windows sends to fetch a good copy of a system file | To replace a damaged file | When the person ticks "Check Windows' own files" and applies, and the check finds damage |
| Microsoft, by way of Defender | What Defender itself sends for an update | To get new virus definitions | When the person clicks the fix for old definitions |
| `downloads.openwrt.org` | The version and the router's chip family, as part of the file names | To find, check and download router firmware | When the person asks for it |
| `downloads.openwrt.org` (asked by the router, not the PC) | A plain download, so OpenWrt sees the router's internet address, version and chip family | To install WireGuard for the home VPN | Only when the person asks for it |
| `raw.githubusercontent.com` (asked by the router, not the PC) | A plain download, so GitHub sees the router's internet address | The lists of sites for family members: [HaGeZi](https://github.com/hagezi/dns-blocklists) (GPL-3.0) for gambling, social networks and ways around the name server, [StevenBlack](https://github.com/StevenBlack/hosts) (MIT) for adult sites | Once a day, only while the person has blocked a kind of site for someone |
| The router at home | The login and the settings | To show and change its settings, and its line on the overview | When the person opens or uses the router screen or the overview |
| A FRITZ!Box at home | The user name and password the person typed, over an encrypted connection | To read its status | When the person asks for it |
| `www.spamhaus.org` (asked by the router, not the PC) | A plain download, so Spamhaus sees the router's internet address | The DROP list of networks run by criminals, to block them. Credit: The Spamhaus Project, [terms](https://www.spamhaus.org/drop/terms/) | Once a day, only while the person has turned the blocking on |
| Everybody at home (`239.255.255.250`) | "Which router offers UPnP?" | To list ports that devices have opened | When the person asks for it |
| The VPN server in the file the person added (their home router or a provider) | All of the phone's traffic, encrypted by WireGuard | Travel mode of the Android app | While the person has travel mode on |

Safe DNS is a Windows setting. Once the person picks a provider, Windows sends
this PC's address look-ups there, for every app. Hüter itself sends nothing to it.
