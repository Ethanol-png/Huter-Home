# Quarantine, version 1

`hu-quarantine` makes and reads it.

```text
<quarantine>/key                    32 random bytes
<quarantine>/<id>/item.json         description
<quarantine>/<id>/content.huq       the encrypted file
```

`<id>` is 32 lower-case hexadecimal digits, chosen at random.

## content.huq

The stream format of `hu-crypto` ([drive format](drive-v1.md)) with
XChaCha20-Poly1305: a 32-byte random salt, then pieces of 64 KiB, each with a 16-byte
tag. The key is the one in `key`, and the context is the text
`huter quarantine v1 <id>`, so one item's content can't be passed off as another's.

The key is next to the files on purpose. The encryption stops a file from running and
other programs from reacting to it. It doesn't keep the file secret.

## item.json

| Field | Holds |
| --- | --- |
| `version` | 1 |
| `id` | The folder's name |
| `path` | Where the file was. Text, or `{"units": [...]}` (Windows) or `{"bytes": [...]}` (elsewhere) for a name that isn't valid text |
| `bytes`, `sha256` | Of the original |
| `detections` | What flagged it: `engine`, `kind`, `rule`, `author` |
| `since` | When it was moved, RFC 3339 |

An unknown field or version is an error.

## Moving a file in

1. Open it without following a link. On Windows, no program can write to it from here
   on.
2. Write `content.huq`, and stop if the SHA-256 isn't the one from the scan.
3. Read `content.huq` back and compare.
4. Write `item.json`, and flush everything to the disk.
5. Delete the original.

If the power fails before 4, the original is untouched and the unfinished folder isn't
listed. Between 4 and 5 both exist, and the app says that the file is still there.
