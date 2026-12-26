# Releasing

Only the maintainer does this. Do the [release checklist](release-checklist.md)
first. Before the first release, [make the release key](keys.md) and get its
public half into the app: without it, the app and the downloader refuse every
release.

A release on GitHub holds these files:

| File | For |
| --- | --- |
| `hueter-download.exe` | The small download for people. It fetches the next file. |
| `hueter-home-setup.exe` | What the downloader and updates use. Fetches WebView2 only where it is missing. |
| `hueter-home-setup-offline.exe` | The full installer, for PCs without internet. |
| `manifest.json` | [What is in the release](formats/update-manifest.md). |
| `manifest.json.minisig` | Your signature over it. |

The link to give people is
`https://github.com/Ethanol-png/Huter-Home/releases/latest/download/hueter-download.exe`.

## Steps

1. Set the version in `Cargo.toml` and merge it. It must be higher than the last
   release.
2. Wait for CI on `main` to pass. Note the number at the end of that run's
   address.
3. On GitHub, open Actions, then "Draft a release", then "Run workflow", and give
   that number. It makes a **draft** from the files CI built and tested. Nobody
   else can see a draft. CI keeps them for 7 days.
4. Download `manifest.json` from the draft to the computer with the key. Look
   that the version is right, then sign it:
   `minisign -S -s hueter-release.key -m manifest.json`
5. Upload `manifest.json.minisig` to the draft.
6. To check before publishing, put all the draft's files in one folder and run
   `cargo run -p release-tool -- check <folder> <public key>`.
7. Publish the release. Don't mark it as a pre-release, or nobody is offered it.

A manifest is good for 180 days. After that, downloads and updates are refused
until you publish a newer version, or sign a new manifest for the same files.
