# Holding area, version 1

Where cleaned files wait for 7 days, so that a clean can be undone.
`hu-cleaner` writes and reads it. On Windows it is
`%LOCALAPPDATA%\io.github.ethanol-png.huter-home\holding`.

```text
<holding area>/
  0000694a1c300000/          one clean, named by its id
    manifest.jsonl           where each file came from
    files/0                  the files, named by their number
    files/1
```

An id is 16 lower-case hexadecimal digits: the time in seconds since 1970,
followed by four digits that keep cleans in the same second apart.

`manifest.jsonl` has one JSON object per line. The first line is about the clean:

| Field | Meaning |
| --- | --- |
| `version` | Must be 1. |
| `id` | Must match the folder's name. |
| `created` | Seconds since 1970, UTC. The files go for good 7 days later. |
| `reason` | `junk`, `duplicates`, `large-files` or `leftovers`. |

Each line after it is about one file:

| Field | Meaning |
| --- | --- |
| `number` | Its name in `files`. |
| `unit` | Files with the same number here move and come back together. |
| `rule` | The cleaning rule that named it. |
| `path` | Where it came from. A name that isn't valid Unicode is stored as `{"units": [...]}` (UTF-16) or `{"bytes": [...]}`. |
| `bytes` | Its size. |

## Rules

- The manifest is written and flushed to disk before the first file moves, and
  never changes. A file is held if `files/<number>` exists, so a power cut at any
  moment leaves a clean that can still be undone.
- A file on the same drive is renamed. A file from another drive is copied,
  compared, and only then removed.
- Restoring never replaces a file, and never goes through a folder that has
  become a link.
- A folder whose manifest can't be read is left alone. It may hold the only copy
  of something.
- If the clock says a clean is from the future, it stays.
