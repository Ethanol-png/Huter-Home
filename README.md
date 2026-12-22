<a href="https://ethanol-png.github.io/Huter-Home/"><img src="docs/assets/readme/header.svg" width="100%" alt="Hüter Home. One guard for your whole home. Animation: loose files are scanned and sorted into a grid, and harmful ones drop into the U of the Hüter mark."></a>

<br>

<a href="https://ethanol-png.github.io/Huter-Home/"><img src="docs/assets/readme/open-site.svg" height="48" alt="Open the animated site"></a>

**Hüter Home** (also written Huter Home) is a free, open source app that protects your PC, cleans it up, encrypts your drives and secures your router. Hüter is German for guardian.

> [!NOTE]
> Hüter Home is in development. There is nothing to download yet, and nothing here should be trusted with real files or a router you depend on.

## It looks first. You decide what changes.

<img src="docs/assets/readme/clean.svg" width="100%" alt="Animation: four checks run one after another, then the app stops and waits for you to approve the changes.">

Deep Clean & Update is planned as one button for every scan, cleanup and update. The first pass only reads. Nothing is deleted, installed or switched until you approve it, and cleaned files wait in a holding area for seven days.

## Lock any USB stick. Pick how.

<img src="docs/assets/readme/drive.svg" width="100%" alt="Animation: a menu steps through four encryption types while the file names on a USB stick turn into noise.">

| Encryption type | Opens with | Protects against |
| --- | --- | --- |
| Password | Your password | A lost or stolen stick, as long as the password is strong |
| Password + Google Authenticator | Your password and the six-digit code from your phone | A stolen or copied stick, even if the thief knows your password |
| Post-quantum key | A key file you keep somewhere else, with its own passphrase | Someone copying the drive today to attack it with a future quantum computer |
| Post-quantum key + Google Authenticator | Both | Both |

A second menu picks the cipher: XChaCha20-Poly1305 (recommended), AES-256-GCM or AES-256-GCM-SIV. Every drive comes with a recovery code. If you lose that and every other way in, nobody can open the drive, including us. None of this has been independently audited yet.

## Security that starts at the router

<img src="docs/assets/readme/router.svg" width="100%" alt="Animation: harmful traffic stops at the router while safe traffic reaches separate networks for home, smart devices and guests.">

Hüter puts standard [OpenWrt](https://openwrt.org) on supported routers and adds a light layer on top, so you run it from the app. It checks the model, saves a backup and verifies the image before flashing. If a new setting cuts you off, the router goes back by itself after 90 seconds.

## What's being built

| Module | Being built now | Planned |
| --- | --- | --- |
| Scan & remove | | Malware scans, adware removal, encrypted quarantine, download and startup watch |
| Protect | Security checkup, Microsoft Defender status, scam and phishing filter for your browser | One-click fixes with undo, ransomware shield |
| Clean & speed up | Junk and browser cleanup, duplicates, large files and disk map, startup apps, speed test, drive and battery health | App updates, one-button Deep Clean & Update |
| Passwords & accounts | | Leak check, strength meter, finder for files with secrets in them, two-factor guide |
| Network | | Device map, new-device alerts, open port check, internet speed test, app firewall, travel mode |
| Router | OpenWrt with a light Hüter layer, safe flashing, filtering for every device, guest and smart-device networks, home VPN, control of UPnP and FRITZ!Box routers | |
| Family | | Pause any device, bedtime schedules, safe search |
| Drive & backups | Encrypted USB sticks, a menu of encryption types, Google Authenticator unlock, post-quantum drives, encrypted backups with several versions, file shredder | Security key unlock |

## What it won't do

- **Replace your antivirus.** Microsoft Defender keeps running. Hüter tunes it and gives a second opinion.
- **Clean your registry or boost your RAM.** Those tools do little and can break things.
- **Sell you anything.** There's no paid edition, no ads and no bundled extras.
- **Watch you.** No account and no tracking. Scans, logs and history stay on your device.

## Take part

Found a problem or have an idea? [Open an issue](https://github.com/Ethanol-png/Huter-Home/issues). The website lives in [`web/site`](web/site).

Hüter Home is licensed under [GPL-3.0](LICENSE). It isn't affiliated with OpenWrt, Google or Microsoft.
