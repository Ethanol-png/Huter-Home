# Rule bundle, version 1

A folder with Hüter's threat data. `hu-rules` makes it and `hu_scan::bundle` reads it.

| File | Holds |
| --- | --- |
| `rules.yar.z` | YARA rules |
| `hashes.txt.z` | SHA-256 fingerprints |
| `NOTICE.txt` | Sources, authors' terms and licences |
| `manifest.json`, `manifest.json.minisig` | An [update manifest](update-manifest.md) of kind `rules` that lists the files above, and its signature |
| `version.txt` | Only in the bundle that is installed with the app, which has no signature |

`.z` files are zlib streams. That saves space, and keeps other antivirus programs
from taking the rules for the malware they describe. It hides nothing: anyone can
unpack them.

## Rules

UTF-8 text in groups. A line `//@ group <name> <kind>` starts a group, and `<kind>`
is `malware`, `unwanted` or `test`. Every group has its own names, so two sources can
both have a rule called `Example`. Rules can't include other files.

## Fingerprints

One per line: 64 hexadecimal digits, a space, `malware`, `unwanted` or `test`, a
space, and a name. Lines that start with `#` are comments. A line that doesn't fit is
an error.

## Limits

A file may have 32 MiB, and unpack to 64 MiB. Larger ones are refused.
