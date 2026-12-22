# Huter Backup, version 1

A backup is an encrypted drive in a folder called `Huter Backup`, in the format of
[`drive-v1.md`](drive-v1.md). `hu-backup` keeps these files inside it:

```text
backup.json               {"format":1}
pieces/<name>             the contents of many files, one after the other
versions/<made>/list      what is in this version, and which pieces it is in
versions/<made>/info.json a summary for the list of versions
unfinished                like a list, while a backup is running
damaged.json              names of pieces that couldn't be read
```

A program that can open a drive can restore a backup with this page. A sample is
in `crates/hu-backup/tests/data`; its password is in `tests/sample_backup.rs`.

## Pieces

A piece holds up to 64 MiB of file contents with nothing in between. Small files
share one, because writing thousands of tiny files to a USB stick takes hours. A
large file is spread over several. Pieces are never changed. Their names say
nothing: they are the time of the backup and a number.

## Versions

`<made>` is the time in seconds since 1970. If the clock was set back, it is one
more than the newest version's. A version counts only if it has an `info.json`,
which is written last. A `list` without one is left over from a run that was cut
off.

`list` is JSON, compressed with raw DEFLATE:

```json
{
  "sources": [{ "name": "Documents", "path": "C:\\Users\\Ada\\Documents" }],
  "pieces": ["1800000000-00001"],
  "files": {
    "Documents/Letter.txt": {
      "size": 14,
      "modified": { "at": 1799990000000000000 },
      "hash": "…",
      "parts": [[0, 0, 14]]
    }
  },
  "folders": ["Documents"]
}
```

| Field | Meaning |
| --- | --- |
| `sources` | What was backed up. `name` is the top folder in the backup, `path` where it was on the PC. |
| `modified.at` | Nanoseconds since 1970, or `null`. |
| `modified.fresh` | `true` if the file was changed less than four seconds before the backup, or its time is in the future. It could change again and keep its time, so the next backup compares the content. |
| `hash` | SHA-256 of the content as 64 hex digits. |
| `parts` | Where the content is, in order: position in `pieces`, first byte, number of bytes. Empty for an empty file. |

`info.json` has `made`, `pc`, `sources` (only the paths), `files`, `bytes`,
`new_bytes`, `skipped` (how many) and `skipped_list` (the first 1,000, each with
the reason).

## Making a version

1. If there is no `unfinished`, write an empty one. From here on, some pieces may
   belong to no version.
2. Files with the same name, size and time as in the newest version, or in
   `unfinished`, keep their parts. Files that are the size of a known one are read
   and keep its parts if the hash is the same. Nothing is taken over from a piece
   that is missing or in `damaged.json`.
3. The rest is stored in new pieces. After every gibibyte, and when it is stopped,
   what is complete is written to `unfinished`.
4. Write `list`, then `info.json`, and remove `unfinished`. If one was there at the
   start, also remove the pieces that no version uses.

A file or folder that can't be read is listed as skipped, and keeps its entry from
the version before if it had one.

## Restoring

Join a file's parts and compare the hash. Hüter restores into a new folder and
replaces nothing.
