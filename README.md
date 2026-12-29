<a href="https://ethanol-png.github.io/Huter-Home/"><img src="docs/assets/readme/header.svg" width="100%" alt="Hüter Home. One guard for your whole home. Animation: loose files are scanned and sorted into a grid, and harmful ones drop into the U of the Hüter mark."></a>

<br>

<a href="https://ethanol-png.github.io/Huter-Home/"><img src="docs/assets/readme/open-site.svg" height="48" alt="Open the animated site"></a>

**Hüter Home** (also written Huter Home) is a free, open source Windows app that protects your PC, cleans it up, encrypts your drives and secures your router. Hüter is German for guardian.

> [!NOTE]
> Most of Hüter Home is built, but **there is no release to download yet**. It's open source, so you can build it and try it at your own discretion. Keep a second copy of anything you encrypt, and look up how to recover your router before you flash it.

<img src="docs/assets/readme/app-overview.webp" width="100%" alt="The app's overview screen with sample data: a safety score of 92, two things to fix, quick actions and the module cards.">

<sub>The app as it is today, shown with sample data.</sub>

## It looks first. You decide what changes.

<img src="docs/assets/readme/clean.svg" width="100%" alt="Animation: four checks run one after another, then the app stops and waits for you to approve the changes.">

Deep Clean scans your PC from one button. The scan only reads, and includes a quick malware check. Nothing is deleted, switched off or installed until you apply it. Cleaned files wait in a holding area for seven days, and Undo all puts them back. Updates, drivers, file repairs and Windows' own clean-up can't be undone, and the app says so.

## Lock any USB stick. Pick how.

<img src="docs/assets/readme/drive.svg" width="100%" alt="Animation: a menu steps through four encryption types while the file names on a USB stick turn into noise.">

| Encryption type | Opens with | Protects against |
| --- | --- | --- |
| Password + Google Authenticator (recommended) | Your password and the six-digit code from your phone | A stolen or copied stick, even if the thief knows your password |
| Password | Your password | A lost or stolen stick, as long as the password is strong |
| Post-quantum key | A key file you keep somewhere else, with its own passphrase | Someone copying the drive today to attack it with a future quantum computer |
| Post-quantum key + Google Authenticator | Both | Both |

A second menu picks the cipher: XChaCha20-Poly1305 (recommended), AES-256-GCM or AES-256-GCM-SIV. Every drive comes with a recovery code. If you lose that and every other way in, nobody can open the drive, including us. Every new drive on a stick gets a small app beside it that opens it on a Windows PC without Hüter (not on a Mac). The stick is safe to pull out while the drive is open, and files already on it can be moved in. There are also encrypted backups that keep earlier versions, and a file shredder. Guides: [encrypted drives](docs/guides/encrypted-drives.md), [backups](docs/guides/backups.md), [file shredder](docs/guides/file-shredder.md).

### How the encryption works

Published algorithms, no cipher of Hüter's own. Backups are locked the same way as drives.

| For | What happens | Reference |
| --- | --- | --- |
| The drive key | A random 256-bit key, unlocked by your password, key file or recovery code. A separate key for every file. | [HKDF-SHA-256](https://www.rfc-editor.org/rfc/rfc5869.html) |
| Passwords | 256 MiB of memory, 3 passes, 4 lanes on new drives | [Argon2id](https://www.rfc-editor.org/rfc/rfc9106.html) |
| Files | XChaCha20-Poly1305, AES-256-GCM or AES-256-GCM-SIV, in 64 KiB pieces | [XChaCha](https://datatracker.ietf.org/doc/html/draft-irtf-cfrg-xchacha-03), [GCM](https://csrc.nist.gov/pubs/sp/800/38/d/final), [GCM-SIV](https://www.rfc-editor.org/rfc/rfc8452.html), [STREAM](https://eprint.iacr.org/2015/189) |
| Google Authenticator | The 160-bit secret behind the codes is part of the lock and never written to the stick. On a trusted PC the app checks the code, which doesn't stop malware on that PC. | [TOTP](https://www.rfc-editor.org/rfc/rfc6238.html) |
| Post-quantum key file | ML-KEM-768 with X25519, so both would have to be broken | [age](https://age-encryption.org/v1), [FIPS 203](https://csrc.nist.gov/pubs/fips/203/final), [X25519](https://www.rfc-editor.org/rfc/rfc7748.html) |
| Recovery code | 192 random bits that open the drive by themselves |  |
| Drive settings | Protected against changes | [HMAC-SHA-256](https://www.rfc-editor.org/rfc/rfc2104.html) |

Without unlocking, someone can still see a drive's name, method, cipher, number of files, their rough sizes and when they changed. The full details are in the [drive format](docs/formats/drive-v1.md), the [backup format](docs/formats/backup-v1.md) and [why it is built this way](docs/adr/0003-encrypted-drives.md).

## Security that starts at the router

<img src="docs/assets/readme/router.svg" width="100%" alt="Animation: harmful traffic stops at the router while safe traffic reaches separate networks for home, smart devices and guests.">

Hüter uses a skinned version of the publicly available [OpenWrt](https://openwrt.org) firmware on supported routers, with its own page and tools on top. You run it from the app, or from a small page the router serves to your phone. It checks the model, saves a backup and verifies the image before flashing. If a new setting cuts you off, the router goes back by itself after 90 seconds. It can also block known criminal networks, once you switch that on.

## A guard in your browser

[Hüter Guard](extension) is an extension for Edge and Firefox. It stops known phishing, scam and malware sites, trackers and crypto miners, warns when an address imitates a well-known name, turns down cookie banners and checks a pasted message for signs of a scam. It makes no internet requests of its own. It isn't in the browser stores yet.

## What's built

"Built" means it's in the code. Nothing is released yet.

| Module | Built | Planned |
| --- | --- | --- |
| Scan & remove | Malware and adware scan, right-click and drag-and-drop scans, an offer to scan new USB drives, Microsoft Defender's offline scan, encrypted quarantine, opening a file in Windows Sandbox without network (on editions of Windows that have it), removal of hijacked browser settings with undo, alerts for new start-up entries, harmful downloads, password guessing and protections that were switched off (quiet during games and presentations), activity timeline, option to start with Windows and keep watch, finder for files with secrets and tax papers, which says whether each is in a OneDrive or Dropbox folder and whether its drive is encrypted | |
| Protect | Security checkup, safety score by area, one-click fixes with undo, Microsoft Defender's extra protections, exploit protection check, ransomware shield, browser extension against phishing and scams, list of installed browser extensions, a list of added trusted root certificates, a health report to save or print, a privacy screen with app permissions, a photo cleaner and opt-out guides | |
| Clean & speed up | Deep Clean that also fixes what the checks find, quarantines what a quick malware scan flags and repairs Windows' own files, junk and browser cleanup, big files, duplicates, disk map, app removal with leftovers, app updates, Windows updates and drivers through Windows Update, restore points, Windows' own clean-up, drive optimisation, start-up items, speed test, drive and battery health, list of program folders nothing seems to use, with leftover libraries you can move away, crash history | |
| Passwords & accounts | Leak check, strength meter, two-step sign-in guide | |
| Network | Devices at home, network map, new-device alerts, Wi-Fi and DNS checks, safe DNS, open ports, speed test, app firewall, travel mode, scheduled speed tests, known flaws of devices | |
| Router | OpenWrt with a Hüter skin, safe flashing, guest and smart-device networks, filtering, criminal-network blocking, home VPN, undo, open ports on other routers | |
| Family | Pause any device, bedtime schedules, safe search, kinds of sites blocked by family member, all through the router | |
| Drive & backups | Encrypted USB sticks that carry their own opener and are safe to pull out, four encryption types, moving in files already on the stick, encrypted backups, file shredder | Security key unlock, drive letter |
| Android phone | [In `android/`](android/README.md): a check of the phone's security settings, what your apps can use, and travel mode through a WireGuard VPN | A release to install |

Also in the app: step-by-step help if you think you've been hacked, short cards that explain the basics, guides to account safety, password managers, two-step sign-in, ad blockers and private DNS on your phone, a page that shows what Hüter can contact and why, a support report you can read before saving it, and a way to save a copy of what Hüter keeps about your PC or make it forget it.

## Before a first release

- Signing keys for app and router updates, made by the maintainer
- A signed installer
- The browser extension in the stores

## What it won't do

- **Replace your antivirus.** Microsoft Defender keeps running. Hüter tunes it and gives a second opinion.
- **Clean your registry or boost your RAM.** Those tools do little and can break things.
- **Sell you anything.** There's no paid edition, no ads and no bundled extras.
- **Watch you.** No account and no tracking. Scans, logs and history stay on your device. The one thing worth knowing: the internet speed test uses M-Lab, which publishes each result with your public IP address, so the app asks first.

## Take part

Found a problem or have an idea? [Open an issue](https://github.com/Ethanol-png/Huter-Home/issues). To work on the code, start with [CONTRIBUTING.md](CONTRIBUTING.md) and [how it's put together](docs/architecture.md). The [threat model](docs/threat-model.md) says what Hüter does and doesn't protect against. The website lives in [`web/site`](web/site).

Hüter Home is licensed under [GPL-3.0](LICENSE). It isn't affiliated with OpenWrt, Google or Microsoft.
