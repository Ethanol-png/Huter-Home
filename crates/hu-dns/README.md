# hu-dns

Safe DNS: makes every cable and Wi-Fi adapter of the PC look names up with a
provider that blocks dangerous sites, encrypted where Windows can (Windows 11).

- The choices are in `src/provider.rs`. There is no way to set any other server.
- The provider sees which sites are looked up. The screen has to say so before the
  person chooses.
- If a network blocks the encrypted way, Windows asks in the open. Otherwise that
  network would have no internet at all.
- Adapters of VPNs are left alone, because they bring their own DNS.
- Other crates use it through `actions()`; the state is in `Overview`.

`tests/this_pc.rs` changes the real settings and puts them back. CI runs it on a
throwaway Windows machine.
