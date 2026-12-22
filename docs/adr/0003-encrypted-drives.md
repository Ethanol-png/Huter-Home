# 3. How encrypted drives work

The request was an encryption menu with several types, one that uses Google
Authenticator as a second factor for a USB stick, and post-quantum drives.

## A folder, not a formatted drive

**Decision.** A Huter Drive is a folder of encrypted files. Making one erases
nothing, needs no administrator rights and no driver, and works on any format a
stick comes with.

**What follows.** The number of files and their rough sizes can be seen. There is
no drive letter yet. Encrypting a whole drive in place is left to the systems' own
tools.

## The authenticator has to matter without the app

A stick has no computer in it, so nothing on it can check a 6-digit code. A
program that asks for a code and then opens the drive anyway can be skipped by
anyone who writes their own program. Two ways around that were considered:

- **Make the key from the codes.** Published schemes do this, but a code has only
  a million values, so it adds about 20 bits to the password. The best-known one
  was [partly broken](https://eprint.iacr.org/2024/935) in 2024.
- **Make the key from the secret behind the codes.** That is 160 random bits.

**Decision.** The second. The setup key is part of the drive key's lock and is
never written to the stick. PCs the owner trusts keep it in the system's
credential store, and there the app asks for a 6-digit code. A new PC needs the
setup key from the recovery card once.

**What follows.** A stolen or copied stick can't be opened with the password
alone, whatever program is used. On a trusted PC the code is checked by the app,
so it stops a person at the keyboard but not malware. The app says both.

## Post-quantum drives use age

A drive that opens with a password is already symmetric encryption with 256-bit
keys, which quantum computers aren't expected to break. A key pair is different:
today's usual kinds would fall.

**Decision.** Offer a key file with ML-KEM-768 and X25519 together, in the
published format of `age`. Both would have to be broken. Nothing about it is our
own, and the `age` command line tool can read the key files.

**What follows.** The menu says when it helps and when it doesn't. The ML-KEM
library it uses [hasn't been audited](https://github.com/RustCrypto/KEMs/tree/master/ml-kem);
X25519 next to it means a flaw there alone doesn't open a drive.

## Several ciphers

**Decision.** Three, all authenticated and all with 256-bit keys, picked in a
menu with one recommended. Every stream gets its own key, so none of them can
fail through a repeated nonce. Ciphers that don't notice changes aren't offered.

## Always a recovery code

**Decision.** Every new drive gets a recovery code of 192 random bits that opens
it alone. Losing a phone must not mean losing the files. The card has to be kept
like a house key.
