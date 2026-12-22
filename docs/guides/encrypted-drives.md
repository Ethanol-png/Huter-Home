# Encrypted USB drives

Hüter can add an encrypted drive to any USB stick, or to a folder on your PC.
Nothing on the stick is erased. Files you put in it are encrypted before they
reach the stick. Files next to it stay as they are.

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

Hüter can put a small app called **Open Huter Drive** on the stick. Start it on any
Windows PC, without installing anything. Hüter for Linux puts a Linux version there,
but many Linux systems don't start programs from a FAT32 stick.

- **Don't use it if the stick was out of your hands.** Someone could have replaced it
  with a program that steals your password. When you plug the stick into your own PC,
  Hüter checks it and tells you.
- Use PCs you trust. Malware on one can read what you type and what you open.
- Windows may warn about it, because it isn't signed yet.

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

Hüter uses published encryption libraries and no ciphers of its own. Two of the
three ciphers have had an independent audit. The way Hüter puts everything
together hasn't been reviewed by an outside expert yet. How it works is written
down in [the format](../formats/drive-v1.md) and [the decisions](../adr/0003-encrypted-drives.md).
