# Huter Drive, version 1

An encrypted drive is an ordinary folder called `Huter Drive`. `hu-vault` reads
and writes it, `hu-crypto` does the cryptography. This page is enough to write
another program that opens one. Sample drives are in `crates/hu-vault/tests/data`.

```text
Huter Drive/
  header.huter     what kind of lock it has, and the locked drive key
  header.backup    a copy of it
  index.huter      the encrypted list of files
  index.backup     the list before the last save
  files/ba/baeb…   one encrypted file each, with a random name
  in-use.lock      empty; locked while a program has the drive open
  READ ME.txt      tells a finder what this is
```

`‖` means "followed by". Numbers are big-endian. Base64 is the standard kind
with padding. `HKDF(key, salt, parts)` is HKDF-SHA-256 whose info is every part,
each after its length as a 32-bit number.

## Keys

```text
password ── Argon2id ──┐
key file ── age ───────┼─ first factor ─┐
recovery code ─────────┘                ├─ HKDF ─ slot key ─ unlocks ─ drive key
setup key (authenticator) ─ second ─────┘
drive key ─ HKDF ─ one key each for the header check, the list and the files
```

The drive key is 32 random bytes. It never changes, so changing a password
doesn't rewrite any file.

## The header

Three lines, each ending in `\n`:

```text
HUTER-DRIVE 1
{"drive_id":"…","name":"…","method":"…","cipher":"…","created":…,"slots":[…]}
mac <base64>
```

| Field | Meaning |
| --- | --- |
| `drive_id` | 16 random bytes as 32 lowercase hex digits. |
| `name` | Chosen by the owner. Anyone can read it. |
| `method` | `password`, `password-authenticator`, `post-quantum` or `post-quantum-authenticator`. |
| `cipher` | `xchacha20-poly1305`, `aes-256-gcm` or `aes-256-gcm-siv`. Used for the list and the files. |
| `created` | Seconds since 1970. |
| `slots` | One to eight ways to get the drive key. An unknown field is an error. |

The last line is HMAC-SHA-256 over the first two lines, `\n` included, after their
total length as a 64-bit number. Its key is
`HKDF(drive key, drive_id, ["huter-drive/v1/header-mac"])`, so it can only be
checked after a slot has opened. Here and below, `drive_id` as a salt means its 16
bytes. A program must check it before using anything
else in the drive. A header is at most 64 KiB.

### Slots

| Field | Meaning |
| --- | --- |
| `lock` | See below. |
| `authenticator` | Whether the setup key is mixed in. |
| `salt` | 32 random bytes. |
| `locked_key` | 24-byte nonce ‖ the drive key encrypted with XChaCha20-Poly1305 ‖ 16-byte tag. |

`lock.kind` decides the first factor, which is always 32 bytes:

- `password`: Argon2id (version 0x13) over the password, normalised to NFKC,
  with `password_salt` (16 bytes) and `kdf` (`memory_kib`, `passes`, `lanes`).
  New drives use 256 MiB, 3 passes and 4 lanes. Less than 19 MiB or 2 passes is
  refused, and so is more than 1 GiB or 8 GiB of total work, so that a hostile
  drive can't freeze the PC.
- `post-quantum`: `locked_secret` is an [age](https://age-encryption.org/v1) file
  with 32 random bytes in it, encrypted to an `age1pq1…` recipient
  (ML-KEM-768 with X25519).
- `recovery`: the recovery code, below.

With an authenticator, the second factor is made from the setup key. The context
is `huter-drive/v1/slot/{drive_id}/{lock.kind}/{authenticator or alone}`, and

```text
slot key = HKDF(first factor ‖ second factor, salt, [context])
```

The context is also the associated data for `locked_key`. A recovery slot never
uses the authenticator.

### Codes and keys that people type

- **Recovery code**: 24 random bytes and one check byte, in Crockford's base 32
  (no I, L, O or U), as eight groups of five.
- **Setup key**: the secret in the QR code, 20 random bytes in base 32. The codes
  are TOTP (RFC 6238) with SHA-1, 6 digits and 30 seconds, because that is all
  Google Authenticator supports. SHA-1's known weaknesses don't affect TOTP.

```text
recovery factor      = HKDF(24 random bytes, no salt, ["hu-crypto/recovery-code/v1"])
authenticator factor = HKDF(20 bytes, no salt, ["hu-crypto/authenticator-factor/v1"])
```

The check byte is the first byte of SHA-256 over `hu-crypto/recovery-checksum/v1`
and the 24 bytes. It only catches typing mistakes.

## Encrypted streams

The list and every file use the STREAM construction in pieces of 64 KiB:

```text
32-byte salt ‖ piece ‖ 16-byte tag ‖ piece ‖ 16-byte tag ‖ …
```

`HKDF(key, salt, ["hu-crypto/stream/v1", cipher, context])` gives 32 bytes of key,
then the start of the nonce: 19 bytes for XChaCha20-Poly1305, 7 for the AES
ciphers. The rest of each nonce is the piece's number (32 bits) and one byte that
is 1 for the last piece. Changed, missing, swapped and extra pieces are all
noticed. A program must not hand out a piece before its tag is checked.

## The list

`index.huter` is a stream with the context `huter-drive/v1/index` and the key
`HKDF(drive key, drive_id, [context])`. It holds JSON:

```json
{
  "generation": 12,
  "files": { "Photos/cat.jpg": { "id": "baebc1…", "size": 48213, "modified": 1800000000 } },
  "folders": ["Photos"],
  "removed": []
}
```

Of the copies that can be read, the one with the highest `generation` counts.
`removed` names files that were removed but may still be there. Names use `/`,
are normalised to NFC, and can't contain `..`, a backslash or a control character.
A program that copies files out must not trust them more than that.

## Files

`files/<first 2 digits>/<id>` is a stream with the context
`huter-drive/v1/file/{id}` and the key
`HKDF(drive key, drive_id, ["huter-drive/v1/files"])`. It holds:

```text
length of the JSON (32 bits) ‖ {"path":"Photos/cat.jpg","modified":1800000000} ‖ content
```

The path is stored here as well, so that the list can be rebuilt if every copy of
it is damaged.

## Writing safely

New content is written to a side file, flushed to the drive, then renamed. A file
is on the drive before the list mentions it, and off the list before it is
deleted. Pulling the stick out loses at most the file being written; the tests
stop at every such moment.

## What someone can see without opening it

The name, method, cipher and creation time; how many files there are, roughly how
large they are and when they last changed. They can also put back an older copy of
the whole folder, and Hüter won't notice.

## Changes

A change that version 1 programs can't read gets a new number in the first line.
Hüter keeps opening every older version.
