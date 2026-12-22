# Encrypted backups

A backup is a second copy of your files on another drive. If your PC breaks, is
stolen or gets locked by ransomware, you restore them from there. Hüter keeps
earlier versions too, so you can get back a file you changed or deleted last month.

## Set one up

1. Plug in a USB stick or external hard drive. A hard drive is the better choice
   for a lot of photos and videos.
2. Go to **Drive & backups** and pick **Set up a backup** next to it. If it isn't
   listed, pick **Use another drive or folder**.
3. Choose the encryption type and cipher. They are
   [the same as for encrypted drives](encrypted-drives.md#which-type-to-pick).
4. Put the recovery card somewhere safe, away from the drive.
5. Look at the list of folders. Hüter suggests Documents, Pictures and Desktop. Add
   others, for example Videos.
6. Pick **Back up now**. The first time copies everything and takes the longest.

Nothing on the drive is erased, and an encrypted drive can sit next to a backup.

## Keep it going

- Back up once a week, or whenever you made something you'd miss. The overview
  reminds you after 30 days.
- **Unplug the drive afterwards.** Ransomware can lock a drive that is plugged in.
- You can stop a backup at any time. The next one continues from there.
- Keep a second backup somewhere else if you can. A fire or a burglar takes both the
  PC and the drive next to it.

## Get files back

Open the backup, pick **Look inside and restore** next to a version, and restore one
file, a folder or everything. Restored files go into a new folder called "Restored
files". Nothing you have is replaced, and every file is compared with what was
backed up.

On a new PC, install Hüter first, plug in the drive and open the backup. If it uses
an authenticator, type the setup key from your recovery card once.

## When the drive is full

Remove a version you don't need. The others stay complete. Only what no other
version uses is freed, so removing one version can free little.

## What to know

- A file that a program has locked, such as an open mail archive, can't be read.
  Hüter says so and keeps the copy from the last backup.
- Files that are only in the cloud, not on your PC, are left out.
- Permissions, links and other settings of files aren't kept, only their contents,
  names, folders and times.
- A backup copies files. It can't bring back Windows itself or your programs.
- **Check this version** reads the whole version and finds damage. Do that a few
  times a year.

How it works is written down in [the format](../formats/backup-v1.md) and
[the decisions](../adr/0006-backups.md).
