<a href="https://ethanol-png.github.io/Huter-Home/"><img src="docs/assets/readme/header.svg" width="100%" alt="Hüter Home. One guard for your whole home. Animation: loose files are scanned and sorted into a grid, and harmful ones drop into the U of the Hüter mark."></a>

<br>

<a href="https://ethanol-png.github.io/Huter-Home/"><img src="docs/assets/readme/open-site.svg" height="48" alt="Open the animated site"></a>

**Hüter Home** (also written Huter Home) is a free, open source app that protects your PC, cleans it up, encrypts your drives and secures your router. Hüter is German for guardian.

> [!NOTE]
> Much of Hüter Home is built, but **there is no release to download yet**, and it has not been tried on a real router, USB stick or phone. Don't trust it with real files or a router you depend on. See [how far it has got](#how-far-it-has-got).

<img src="docs/assets/readme/app-overview.webp" width="100%" alt="The app's overview screen with sample data: a safety score of 92, two things to fix, quick actions and eight modules.">

<sub>The app as it is today, shown with sample data.</sub>

## It looks first. You decide what changes.

<img src="docs/assets/readme/clean.svg" width="100%" alt="Animation: four checks run one after another, then the app stops and waits for you to approve the changes.">

Deep Clean scans your PC from one button. The scan only reads. Nothing is deleted or switched off until you tick it and apply, cleaned files wait in a holding area for seven days, and Undo all puts them back.

## Lock any USB stick. Pick how.

<img src="docs/assets/readme/drive.svg" width="100%" alt="Animation: a menu steps through four encryption types while the file names on a USB stick turn into noise.">

| Encryption type | Opens with | Protects against |
| --- | --- | --- |
| Password + Google Authenticator (recommended) | Your password and the six-digit code from your phone | A stolen or copied stick, even if the thief knows your password |
| Password | Your password | A lost or stolen stick, as long as the password is strong |
| Post-quantum key | A key file you keep somewhere else, with its own passphrase | Someone copying the drive today to attack it with a future quantum computer |
| Post-quantum key + Google Authenticator | Both | Both |

A second menu picks the cipher: XChaCha20-Poly1305 (recommended), AES-256-GCM or AES-256-GCM-SIV. Every drive comes with a recovery code. If you lose that and every other way in, nobody can open the drive, including us. A small app kept on the stick opens it on PCs without Hüter. There are also encrypted backups that keep earlier versions, and a file shredder. None of this has been independently audited yet. Guides: [encrypted drives](docs/guides/encrypted-drives.md), [backups](docs/guides/backups.md), [file shredder](docs/guides/file-shredder.md).

## Security that starts at the router

<img src="docs/assets/readme/router.svg" width="100%" alt="Animation: harmful traffic stops at the router while safe traffic reaches separate networks for home, smart devices and guests.">

Hüter puts standard [OpenWrt](https://openwrt.org) on supported routers and adds a light layer on top. You run it from the app, or from a small page the router serves to your phone. It checks the model, saves a backup and verifies the image before flashing. If a new setting cuts you off, the router goes back by itself after 90 seconds. It can also block known criminal networks, once you switch that on.

## A guard in your browser

[Hüter Guard](extension) is an extension for Edge and Firefox. It stops known phishing, scam and malware sites, trackers and crypto miners, warns when an address imitates a well-known name, turns down cookie banners and checks a pasted message for signs of a scam. It makes no internet requests of its own. It isn't in the browser stores yet.

## What's built

"Built" means it's in the code and tested by machine. Nothing is released yet.

| Module | Built | Being built | Planned |
| --- | --- | --- | --- |
| Scan & remove | | Malware scanner and encrypted quarantine | Scan screen, adware removal, download and startup watch |
| Protect | Security checkup, safety score by area, browser extension against phishing and scams | One-click fixes with undo, Microsoft Defender's extra protections, ransomware shield | |
| Clean & speed up | Deep Clean, junk and browser cleanup, big files, duplicates, disk map, app removal with leftovers, start-up items, speed test, drive and battery health, list of program folders nothing seems to use | App updates | Driver updates through Windows |
| Passwords & accounts | | Leak check, strength meter, two-step sign-in guide | Finder for files with secrets in them |
| Network | | Devices at home, network map, new-device alerts, open ports, speed test, app firewall, Wi-Fi and DNS checks, travel mode, safe DNS | |
| Router | OpenWrt with a light Hüter layer, safe flashing, guest and smart-device networks, filtering, criminal-network blocking, undo, open ports on other routers | Home VPN | |
| Family | Pause any device, bedtime schedules, safe search, all through the router | | Categories of sites by family member |
| Drive & backups | Encrypted USB drives, four encryption types, an opener for other PCs, encrypted backups, file shredder | | Security key unlock, drive letter |

## How far it has got

| Tested by machine | Not tried by hand yet | Before a first release |
| --- | --- | --- |
| Screens and code, on every change | A real router | Signing keys for updates, made by the maintainer |
| Checkup, cleanup and app removal on Windows test machines | A real USB stick and phone | A signed installer |
| The router layer on a virtual OpenWrt router | The app on a home PC that has been used for years | The browser extension in the stores |
| Encrypted drives on FAT32 and exFAT disk images | A screen reader | Fixes from people who try it on real hardware |
| The browser extension, with none of the 1,000 most visited sites blocked | An outside review of the encryption | |

## What it won't do

- **Replace your antivirus.** Microsoft Defender keeps running. Hüter tunes it and gives a second opinion.
- **Clean your registry or boost your RAM.** Those tools do little and can break things.
- **Sell you anything.** There's no paid edition, no ads and no bundled extras.
- **Watch you.** No account and no tracking. Scans, logs and history stay on your device.

## Take part

Found a problem or have an idea? [Open an issue](https://github.com/Ethanol-png/Huter-Home/issues). To work on the code, start with [CONTRIBUTING.md](CONTRIBUTING.md) and [how it's put together](docs/architecture.md). The [threat model](docs/threat-model.md) says what Hüter does and doesn't protect against. The website lives in [`web/site`](web/site).

Hüter Home is licensed under [GPL-3.0](LICENSE). It isn't affiliated with OpenWrt, Google or Microsoft.
