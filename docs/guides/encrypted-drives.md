# Encrypted USB drives

Hüter can add an encrypted drive to any USB stick, or to a folder on your PC.
Nothing on the stick is erased. Files you put in it are encrypted before they
reach the stick. Files next to it stay as they are until you move them in.

## Files that were already on the stick

When you open a drive on a stick that has other files, Hüter names them and
offers to **move them into the drive**. It asks a second time, then encrypts each
file, reads the copy back from the stick, and only then removes the original.
Pulling the stick out half way loses nothing: open the drive again and move the
rest. It offers the same whenever new files turn up beside the drive.

Special software can sometimes bring deleted files back from a USB stick. For
anything that must never have been readable, start with a new stick.

## Pulling the stick out

Files on the stick are only ever stored encrypted, also while the drive is open.
So a stick that is pulled out, or lost, while open is as locked as any other, and
there is nothing left to encrypt. The app notices within a few seconds, forgets
the keys and says the drive is locked. A file that was being saved at that moment
may not have made it.

What you **copy out** onto a PC is readable there until you delete it. Hüter
won't save such a copy onto the stick itself.

## Which type to pick

| Type | You need | Pick it when |
| --- | --- | --- |
| **Password + Google Authenticator** | Your password and a 6-digit code | You want the stick to be useless to a thief who knows your password. |
| **Password** | Your password | You open the stick on many PCs and want the fewest steps. |
| **Post-quantum key** | A key file and its passphrase | You want to make a drive that only someone else can open, or you want to keep something secret for decades and prefer a key file. |
| **Post-quantum key + Google Authenticator** | The key file, its passphrase and a code | You want all of it and don't mind the steps. |

If you aren't sure, keep the first one. Any app that shows 6-digit codes works.

The **cipher** is how the files are scrambled. All three are strong. Leave it as
it is unless you have a reason.

## What the 6-digit code really does

- **Someone has your stick and knows your password.** They still can't open it.
  The secret behind your codes is part of the lock and isn't on the stick.
- **You use a PC you've used before.** You type your password and a code.
- **You use a new PC.** The code isn't enough. Type the **setup key** from your
  recovery card once. You can have the PC remember it.
- **There is malware on your PC while the drive is open.** It can read the same
  files you can. No kind of encryption changes that. Lock the drive when you're
  done.

## What "post-quantum" really does

Large quantum computers don't exist yet. If they are built, they could break some
of the encryption in use today, and someone could copy a drive now and wait.

- A drive with a **long password** is already expected to hold up.
- A drive opened by a **key file** needs a newer kind of key to hold up, and that
  is what this type uses. It combines the new kind with a well-tested older one,
  so a mistake in either isn't enough to open it.

Nobody can promise what future computers will do.

## Opening it on a PC without Hüter

Every new drive on a stick gets a small app called **Open Huter Drive** next to
it, if there is room. Start it on any Windows PC, without installing anything, and
type your password. For an older drive, the list of USB drives offers to add it.
On Windows the drive's own folder is then hidden, to keep the stick tidy. That is
not protection: "Show hidden items" shows it, and its contents are encrypted either
way. Hüter for Linux puts a Linux version on the stick, but many Linux systems
don't start programs from a FAT32 stick. **It doesn't run on a Mac.**

- **Don't use it if the stick was out of your hands.** Someone could have replaced it
  with a program that steals your password. When you plug the stick into your own PC,
  Hüter checks it and tells you.
- Use PCs you trust. Malware on one can read what you type and what you open.
- Windows may warn about it, because it isn't signed yet. Some work PCs don't
  run programs from USB sticks at all.

## Your recovery card

Every drive gets one when it's made. The **recovery code** on it opens the drive
by itself, without your password, phone or key file. Print it, keep it at home, and
never keep it with the stick. Hüter doesn't have a copy. Without the password, key
file or card, nobody can get the files back.

| You lost | What to do |
| --- | --- |
| The password | Open with the recovery code. |
| Your phone | Type the setup key into an authenticator app on the new phone. |
| The key file | Open with the recovery code and copy the files to a new drive. |
| The stick | Your files are safe from the finder. Restore them from [a backup](backups.md). |
| The card | Open the drive and pick "Make a new recovery code". |

## What it doesn't hide or fix

- Someone who finds the stick can see the drive's name, how many files there are,
  roughly how large they are and when they changed. They can't see the files or
  their names.
- If you change your password, a copy of the stick made earlier still opens with
  the old one.
- Deleting originals doesn't always wipe them, most of all on USB sticks and SSDs.
  Special software can sometimes bring them back. [The shredder](file-shredder.md)
  helps on hard disks.
- An encrypted drive isn't a backup. Sticks break. [Keep another copy](backups.md).
- Sticks formatted as FAT32 can't hold a file over 4 GB, encrypted or not.

Hüter uses published encryption libraries and no ciphers of its own. How it works
is written down in [the format](../formats/drive-v1.md) and
[the decisions](../adr/0003-encrypted-drives.md).
