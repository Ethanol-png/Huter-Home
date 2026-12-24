# hu-deepclean

Deep Clean: one scan, one review, one click, and a way back.

- `Engine::find` only reads. Each `Step` returns `Item`s.
- Low-risk junk starts out ticked. The recycle bin, start-up items, app updates
  and anything that needs the person never do. A Windows update is ticked only if
  Windows would install it by itself, and a driver never.
- `Engine::apply` does what was ticked, and only among what the scan offered.
  Files move to the cleaner's holding area; settings changes are written down
  first by the closure the app passes in.
- The restore point comes first. If it was ticked and can't be made, nothing
  else runs until the person has been told and applies again without it.
- A reason that is only an error number is replaced by what to do about it.
- `compare` says what still needs fixing afterwards, as anything urgent holds
  the score at 49 or below however much else was fixed.
- Estimates come from the last runs on this PC (`History`), a cautious guess
  before there are any.
- `Switches` pause, skip and stop. A game, a film or a presentation pauses the
  run unless the person says to keep going.

No step has administrator rights. Fixes, the restore point, Windows' own clean-up,
Windows updates, drivers and drive optimisation are asked of the Hüter service by
the closures the app passes in.
