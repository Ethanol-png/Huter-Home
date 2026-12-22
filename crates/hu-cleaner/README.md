# hu-cleaner

Finds junk, browser data, large files and duplicates, and moves what the person
approved to a holding area. Also measures which folders take the space.

## Rules this crate keeps

- **Allow-list only.** `rules.rs` and `browsers.rs` name every place a junk
  clean may touch. A file that no rule names can't be cleaned.
- **Preview first.** `junk::preview` only reads. `junk::apply` takes item
  numbers from that preview, never a path.
- **Checked twice.** `guard.rs` checks each path for the preview and again right
  before the move. A file that changed, became a link, or is in use is skipped,
  and the reason is reported.
- **Nothing is deleted at first.** Files move to the holding area
  (`holding.rs`), which writes down where each one came from before it moves.
  They can be restored for 7 days. The format is in
  `docs/formats/holding-area.md`.
- **Leftovers of a removed app** (`left_behind.rs`) are the one thing outside the
  rules. `hu-apps` finds them, the guard only lets through folders that belong to
  one app, and the person ticks each one.
- **Never the last copy.** `duplicates::remove` reads a copy that stays once
  more, and refuses if it no longer has the same content.
- **Passwords, bookmarks and settings are never touched**, whichever folder they
  turn up in.
- **Encrypted drives and backups are left whole.** Big files shows what is in them
  but can't remove it.
- The recycle bin is the exception: Windows empties it for good, so it is never
  ticked for the person, and the screen says so.

## Adding a rule

A new rule is a security change. Before you add one, answer "what breaks if
every matching file disappears?". If the answer isn't "nothing", leave it
unticked and give it a `Caution`. Its words go in `docs/copy/en/cleaner.toml`
under `clean.rule.<id>`.

## Test

```sh
cargo test -p hu-cleaner
```

`tests/allow_list.rs` builds random folders and checks that a clean touches only
what a rule names. `examples/real_browsers.rs` signs in to a test website with
the browsers on this PC, cleans, and checks the sign-in. It uses the real
profiles, so CI runs it and you shouldn't on your own PC.
