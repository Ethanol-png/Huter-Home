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
| Serve an old release with a known flaw | Older versions are refused unless the person picks "Go back", and manifests expire. |
| Run a script in the app's window | Only files that ship with the app load. A command has to be granted before a screen can call it. |
| Hide a problem by breaking a check | A broken or failed check is shown as `Unknown`, and the app won't say "protected". |
| Slip in through a dependency | Exact versions are locked, CI checks licences and known flaws, and build actions are pinned by commit. |
| Take over the maintainer's account | The release key is kept offline, so the account alone can't sign a release. See `docs/keys.md`. |

## Not covered yet

- Installers aren't signed, so Windows warns about them.
- There is no independent review.
- Builds aren't checked for being reproducible.
