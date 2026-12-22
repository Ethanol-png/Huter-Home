# hu-breach

Tells whether a password is in a known leak, without sending the password.

```rust
let times = hu_breach::Leaks::default().times_seen(&password)?;
```

- The list is [Pwned Passwords](https://haveibeenpwned.com/Passwords). It is free,
  and needs no account or key.
- Only the first 5 of the 40 characters of the password's SHA-1 hash are sent. The
  comparison happens on this PC, so the service can't tell which password was meant
  or whether it was found. `tests/what_is_sent.rs` reads the request to make sure.
- Every answer is filled up to about the same size, so that its size gives nothing
  away either.
- Without an answer there is an error, never "not found".
- SHA-1 is how the list is sorted. It is too weak to protect anything, and protects
  nothing here.
