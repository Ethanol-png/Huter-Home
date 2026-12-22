# hu-crypto

All cryptography in Hüter Home, except checking update signatures. It picks
published libraries and decides how they fit together. It contains no cipher of
its own.

| For | Library | Independent audit of the library |
| --- | --- | --- |
| XChaCha20-Poly1305 | `chacha20poly1305` | [Yes, NCC Group, 2020](https://github.com/RustCrypto/AEADs/tree/master/chacha20poly1305#security-notes) |
| AES-256-GCM | `aes-gcm` | [Yes, NCC Group, 2020](https://github.com/RustCrypto/AEADs/tree/master/aes-gcm#security-notes) |
| AES-256-GCM-SIV | `aes-gcm-siv` | [No](https://github.com/RustCrypto/AEADs/tree/master/aes-gcm-siv#security-warning). Its `aes` and `polyval` parts were covered by the one above. |
| Large files in pieces | `aead-stream` | None known |
| Passwords | `argon2` | None known |
| Keys from keys | `hkdf`, `hmac`, `sha2` | None known |
| Post-quantum key files | `age`, which uses `ml-kem` and `x25519-dalek` | `ml-kem` says it has had none |
| 6-digit codes | `totp-rs` | None known |
| Home VPN keys | `x25519-dalek` | Partly: [Quarkslab, 2019](https://blog.quarkslab.com/security-audit-of-dalek-libraries.html), mainly its `curve25519-dalek` part |
| Router login of the app | `sha-crypt` | None known |
| Logins to older routers | `md-5` | MD5 is broken. Only for a login method that offers nothing better. |
| Password strength | `zxcvbn` | Doesn't apply |

Versions have moved on since those audits.

## Rules

- Every secret type wipes itself from memory and prints as `(hidden)`.
- Nothing decrypted is handed out before its tag is checked.
- A nonce can't repeat: every stream has its own key.
- Settings read from a file are checked against limits before they are used.
- A change to how bytes are made needs a new format version. See
  [`docs/formats/drive-v1.md`](../../docs/formats/drive-v1.md).

Test it with `cargo test -p hu-crypto`. With `age` 1.3 or later installed,
`cargo test -p hu-crypto -- --ignored` also swaps files with it both ways.
