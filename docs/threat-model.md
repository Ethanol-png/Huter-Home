# Threat model

This is a first version. It grows with each module.

## What Hüter tries to protect against

- Settings on a home PC or router that leave it more open than it should be.
- Common malware and adware, as a second opinion next to Microsoft Defender.
- Phishing and scam sites.
- Leaked passwords.
- Someone who finds or steals an encrypted USB drive.

## What it can't do

- Find brand-new malware reliably. Nobody does that without a research lab.
- Stop a file before it runs. Defender does that.
- Protect a PC that someone else already controls as administrator. They can
  change Hüter too.
- Protect files while an encrypted drive is unlocked on an infected PC.
- Undo what was already stolen.

## Threats to Hüter itself

| Someone could try to | What stops them today |
| --- | --- |
| Serve a fake or changed update | `hu-update` needs a signature from a built-in key, over the exact bytes. No key is built in yet, so every update is refused. |
| Swap a downloaded installer before it is run | It is checked from the disk through a handle that stays open until it has started, so it can't be changed or replaced meanwhile. |
| Serve an old release with a known flaw | Older versions are refused unless the person picks "Go back", and manifests expire. |
| Run a script in the app's window | Only files that ship with the app load. A command has to be granted before a screen can call it. |
| Open a stolen drive with its password | With an authenticator, the setup key is part of the lock and isn't on the drive. With a password alone, only the password's length helps. |
| Guess a drive's password | Every guess costs 256 MiB of memory and about a second of processor time, and easy passwords are refused. |
| Change an encrypted drive so that it harms the PC that opens it | Nothing is used before its check passes, limits stop a drive from asking for endless work, and names can't lead outside the folder the person picked. |
| Use Hüter's firewall rules against another security program | Blocking always asks for an administrator, and Windows, Defender and Hüter itself can't be blocked. |
| Trick the app with a device's name or answer | Names are cut, stripped of hidden characters and only ever shown as text. Answers have a size limit. |
| Attack the scanner with a crafted file | Only `hu-scan-worker` looks inside files. It runs without the right to change anything or start programs, and its answers aren't trusted either. |
| Get a harmless file quarantined | Quarantine takes only files the person picked, checks the fingerprint again, and can put them back. A rule that hits 20 files in one scan is doubted. |
| Slip a bad rule into the threat data | Sources are pinned by commit, every bundle has to pass a scan of a clean Windows, and downloaded bundles need a signature. |
| Take a stick that was pulled out while its drive was open | Files are only ever stored encrypted, so it is as locked as any other. The app forgets the keys, and won't save a decrypted copy onto the drive. |
| Swap the "Open Huter Drive" program on a stick for one that steals the password | The app compares it with its own copy when the stick is plugged in, and warns. On a PC without Hüter nothing can tell. |
| Read a folder that is locked | It is an encrypted drive, so the rows about a stolen drive apply. While it is unlocked, anyone at the PC can read it. |
| Swap `HUTERLOCK` beside a locked folder for one that steals the password | Nothing yet. Setting up a folder lock writes a fresh copy, and Hüter does not check it again later. |
| Destroy a backup with ransomware | Hüter asks people to unplug the drive. While it is plugged in, only a second backup helps. |
| Get the app's shredder to destroy other files | It takes only a list that was made from the person's own choice in the system's dialog, once. Links, system folders and changed files are left out. |
| Hide a problem by breaking a check | A broken or failed check is shown as `Unknown`, and the app won't say "protected". |
| Use the service to change a PC they shouldn't | The service checks who is asking, takes only a short list of requests with strict limits, and asks for an administrator for anything that isn't a plain strengthening. |
| Pretend to be the service | The app talks only to a pipe that the system or the administrators own. |
| Learn a password from the leak check | Only 5 characters of its hash are sent, and the answer is padded. |
| Slip in through a dependency | Exact versions are locked, CI checks licences and known flaws, and build actions are pinned by commit. |
| Take over the maintainer's account | The release key is kept offline, so the account alone can't sign a release. See `docs/keys.md`. |

## Not covered yet

- A new app's first connection isn't stopped, only noticed.
- Installers aren't signed, so Windows warns about them.
- The downloader itself can't be checked by anything but that warning and where
  it was downloaded from.
- A program already running as the person could put a harmful DLL beside a
  downloaded installer, as with anything run from a download folder.
- Someone who can write to an encrypted drive can put back an older copy of all of
  it, and Hüter won't notice.
- On Windows, a scanner worker that a crafted file has taken over could still read
  the person's files and use the network. It can't change anything.
- Someone who holds a stick can replace the program on it. Don't use it on a stick
  that was out of your hands; open the drive with Hüter instead.
- Builds aren't checked for being reproducible.
