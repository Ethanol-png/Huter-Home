# hu-scan

Finds known malware and adware, as a second opinion next to Microsoft Defender.

| Part | Does |
| --- | --- |
| `walk` | Lists files. Never follows links, never makes a cloud drive download. |
| `hashes` | Compares SHA-256 fingerprints. |
| `pool`, `protocol` | Sends file contents to `hu-scan-worker` and replaces a worker that breaks. |
| `scan` | Runs a scan and makes a `Report`. |
| `bundle` | Opens the threat data: signed, or shipped with the app. |
| `allow` | Files the person said are fine, by fingerprint. |
| `clamav`, `defender` | Optional second opinions from programs that are already on the PC. |

## Rules

- It only reads. `hu-quarantine` moves files, after the person asked for it.
- A file that couldn't be checked is counted and listed. It is never called clean,
  and neither is a scan that couldn't start a worker.
- The worker's answers are untrusted. It gets a file's bytes, never its name.
- If one rule flags 20 or more files in one scan, a faulty rule is more likely than
  an infection. Files that only such rules flagged are marked `probably_mistaken`.
- ClamAV and Defender are only looked for at fixed paths, never through `PATH`.

## Limits

- It finds what is already known. It doesn't look inside archives, except through
  ClamAV.
- Files over 128 MB are only compared by fingerprint.

Test it with `cargo test -p hu-scan -p hu-scan-worker`. The tests put the EICAR test
file together while they run. Your antivirus may remove it, which makes them fail.
