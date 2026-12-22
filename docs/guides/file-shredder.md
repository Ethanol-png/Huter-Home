# The file shredder

Deleting a file only removes its name from a list. The content stays on the drive
until something else is written there. The shredder overwrites the content with
random data once and then deletes the file.

You see the list of files first. Shredding can't be undone, and the files don't go
to the Recycle Bin.

## Where it works

| Drive | Does overwriting work? |
| --- | --- |
| Hard disk | Yes. Once is enough. |
| SSD, USB stick, memory card | Not reliably. The drive writes new data in a new place, and old content can stay where programs can't reach it. |

Hüter tells you which one it is. When it can't tell, it says that too.

If something is private, keep it on [an encrypted drive](encrypted-drives.md) from
the start. Then it doesn't matter what stays behind.

## What it leaves alone

- Copies elsewhere: backups, cloud storage, email attachments, restore points.
- Windows, your programs and your home folder as a whole.
- Encrypted drives and backups inside a folder you pick.
- Files that also exist under another name, because that one would be lost too.
- Links, write-protected files, and files that changed after you saw the list.

If you want to give away or sell a drive, shredding files isn't enough. Use the
drive maker's tool to erase all of it.
