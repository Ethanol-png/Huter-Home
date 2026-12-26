# Before a release

Only the maintainer does these. Nothing is released yet, and **no release or rule
key, signed installer or reproducible build exists**.

- [ ] Make the release key and the rule key, and the router package key, as
      [keys.md](keys.md) says. Add only the public halves to the repository.
- [ ] Get the installer signed by a free route, and check the signature.
- [ ] Follow [releasing.md](releasing.md): a draft release, the manifest signed on
      your own computer, then publish.
- [ ] Download with `hueter-download.exe` on a clean PC, and update an older
      Hüter from its Settings.
- [ ] Put the browser extension in the stores (`extension/docs/store/`).
- [ ] All checks in CLAUDE.md pass on the commit being released.
- [ ] Run the macOS tests on an Apple silicon machine. No Mac release goes out
      before they pass.
- [ ] Install, scan, clean and uninstall on clean Windows 10 and 11 machines.
      Microsoft Defender is still on afterwards and has no new exclusions.
- [ ] Send the installer to Microsoft's false-positive portal.
- [ ] Write the release notes in plain words, with what wasn't tested.
