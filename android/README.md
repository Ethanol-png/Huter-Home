# Hüter Home for Android

Looks after the security of the phone it is installed on, and has a travel mode
for Wi-Fi you don't run.

## What it does

| Tab | What you get |
| --- | --- |
| Check | Screen lock, encryption, age of the security updates, debugging, apps that can read the screen, private DNS and the Wi-Fi's protection. A score, and a button to the right Android settings page for each. |
| Travel | A VPN tunnel (WireGuard) that sends all traffic, encrypted, to your home router or a provider. |
| Apps | The apps you added that can use the camera, microphone, location, messages, contacts or notifications, with buttons to change their permissions or remove them. |

It looks like the website and the PC app: the same colours, the mark, and the Saira and
Inter fonts, which are carried in the app under the SIL Open Font License
(`app/src/main/assets/licenses/`). On the Travel screen the circle, which is you, sits
inside the guard only when you are protected.

## What it can't do

Android doesn't let an ordinary app change system settings or control other apps,
so Hüter opens the right page and you make the change. It is not an antivirus and
doesn't replace Play Protect.

## Travel mode

Only a VPN keeps your traffic private on public Wi-Fi, so travel mode needs the
other end of one:

- **Your home router**, set up with Hüter on the PC. Scan the QR code it shows,
  and choose to send everything through the tunnel. Speed is limited by your
  home's upload, and the home address has to stay reachable.
- **A WireGuard file from any provider.** Hüter recommends none and earns nothing.

The app says "Public Wi-Fi can't read your traffic" only when the tunnel is up,
the other end answered within the last three minutes and the file sends all
traffic through it. Whoever runs the other end of the tunnel can see which sites
you visit.

If the VPN drops, Android goes back to the plain Wi-Fi unless you switch on
"Always-on VPN" and "Block connections without VPN" in Android's settings. An app
may not switch those on itself.

## Privacy

No telemetry and no accounts. The app's only traffic is the tunnel you set up. The
VPN file holds a private key; it stays in the app's storage and is left out of
backups. WireGuard's own library does all the encryption.

## Build

Needs JDK 21 and the Android SDK (Android Studio brings both). Android 10 or newer
runs it.

```sh
cd android
./gradlew :core:test :app:lintDebug :app:assembleDebug
```

The app is then in `app/build/outputs/apk/debug/`. It is signed with a debug key,
for trying on your own phone. Nothing is released.

`core/` holds the rules (what counts as good, when travel mode may say you are
protected) without anything from Android; `app/` reads the phone and draws it.
