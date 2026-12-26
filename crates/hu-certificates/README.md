# hu-certificates

Lists the trusted root certificates of this PC that are not Windows' own: name,
issuer, expiry, thumbprint, and which store holds it. Whoever holds the private
key of such a certificate can make websites and programs look genuine to this PC.

- It only reads, and states facts. It never calls a certificate good or bad, and
  nothing here counts in the health score. There is no removal and no alert.
- Stores are opened with Windows' own functions, read-only and only if they
  exist: the PC's and the account's roots, both group policy stores and the
  organisation's store. A store that can't be read, in whole or in part, is
  reported as not read.
- "Windows' own" is what Windows says: it chains to a Microsoft root by Windows'
  own policy check, or it is in the PC's store of third-party authorities
  (`AuthRoot`), which Windows fills from Microsoft's root program. In the PC's own
  store, the old and special-purpose roots that Windows ships are also left out, by
  thumbprint: only ones that are both in Microsoft's list of required roots and on a
  clean Windows. Everything else is listed as added to this PC or not recognised.
  Some certificates that came with a PC or its Windows may be listed too.
- It is not proof. Someone with administrator rights can put a certificate into
  `AuthRoot` and so hide it.
- No certificate is parsed here and no cryptography is done. Nothing is fetched:
  no revocation checks, no download of roots or issuers.
- Names are hostile text: hidden and control characters are taken out.
- `unsafe` is in `windows.rs` only.
