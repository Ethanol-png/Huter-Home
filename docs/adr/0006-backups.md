# 6. How backups work

The plan was to build backups on an existing backup library. The request was that
everything that encrypts has a menu with several types of encryption, one of them
with Google Authenticator and one post-quantum.

## Backups are kept in an encrypted drive

The libraries that were considered have one fixed cipher and open with a password
only. Adding an authenticator or a key file around them would have meant a second
lock next to theirs, and two places that can break.

**Decision.** A backup is a Huter Drive with a fixed layout inside, described in
[`backup-v1.md`](../formats/backup-v1.md). It has the same menus, recovery card,
repair after an unplugged stick and tests as a drive. `hu-backup` adds versions and
has no cryptography of its own.

**What follows.** Other backup programs can't read it. In return the format is
short, and the drive it builds on is documented well enough that a separate small
program could open one from the page alone. Contents aren't compressed: photos,
videos and office files already are.

## Whole files, not chunks

Some backup programs cut files into chunks and store equal chunks once. That saves
space for large files that change a little, such as virtual machines and mail
archives.

**Decision.** Equal files are stored once, equal parts of different files aren't.
A home PC mostly has files that never change or change completely.

**What follows.** A 10 GB mail archive is stored again whenever it changes. If that
turns out to matter, chunks fit into the format as more `parts`.

## Never lose the last copy

- What can't be read today stays as it was in the version before, and the person is
  told.
- After each run one file is read back and compared. The overview shows when the
  last backup was made and whether that worked.
- Pieces that turn out to be damaged are stored again by the next backup.
- Restoring goes into a new folder.

## Backing up takes a click

**Decision.** No backups on a timer yet. The key would have to be kept on the PC,
and the drive would have to stay plugged in, where ransomware can reach it. The
overview reminds the person after 30 days.
