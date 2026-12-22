# hu-shred

Overwrites files once and deletes them.

- `look` lists what would go. It changes nothing.
- `shred` overwrites and deletes what is on that list and hasn't changed since.
- `Kind` says whether the drive is one where overwriting can be relied on.

## Rules

- Never promise more than the drive can do. On SSDs, USB sticks and unknown drives
  the app has to say that it can't be guaranteed.
- Never follow a link, and never touch a file that has a second name.
- The system, the whole home folder, encrypted drives and backups are off limits.
- The person sees the list and says yes before anything is overwritten.
- Tests make harmless files in temporary folders.

Test it with `cargo test -p hu-shred`.
