# 7. Folder lock: a vault beside the folder

## Decision

Locking `Papers` encrypts it into `Papers.huterlock`, an ordinary
[Huter Drive](../formats/drive-v1.md) beside it, and removes the folder.
Unlocking writes it back as a normal folder. The same keys, menus, authenticator
and recovery code apply, so there is no new cryptography and no new format.

`HUTERLOCK`, beside the folder, is the small app that also travels on USB sticks.

## Why not open the folder in place

Showing encrypted files as readable ones without writing them out needs a file
system driver, which Hüter doesn't install. So while a folder is unlocked, its
files are ordinary files.

## Rules that keep files from being lost

- Every file is encrypted before the first original is removed, and each is read
  back and compared before it goes.
- Unlocking keeps the vault, and never overwrites a file.
- `folder.state` in the vault says whether the folder is complete (`unlocked`),
  only encrypted (`locked`) or neither (`partial`). Only for `unlocked` does a
  missing file mean the person removed it, and removing it from the vault asks
  first. Anything unreadable counts as `partial`.
- A folder with something in it that can't be locked (a link, a cloud-only file,
  a name a vault can't hold) is left as it is.

## What it doesn't do

- Lock by itself. Closing the window on an unlocked folder asks first; after 10
  minutes unused the keys are wiped and the folder stays unlocked.
- Wipe the disk. Removed files, thumbnails, "recent files" lists and a sync app's
  old versions can keep traces.
- Keep hidden and read-only marks, permissions or folder dates.
