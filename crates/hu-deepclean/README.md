# hu-deepclean

Deep Clean: one scan, one review, one click, and a way back.

- `Engine::find` only reads. Each `Step` returns `Item`s.
- Low-risk junk starts out ticked. The recycle bin, start-up items, app updates
  and anything that needs the person never do. A Windows update is ticked only if
  Windows would install it by itself.
- `Engine::apply` does what was ticked, and only among what the scan offered.
  Files move to the cleaner's holding area; settings changes are written down
  first by the closure the app passes in.
- Estimates come from the last runs on this PC (`History`), a cautious guess
  before there are any.
- `Switches` pause, skip and stop. A game, a film or a presentation pauses the
  run unless the person says to keep going.

No step has administrator rights. Fixes, the restore point, Windows' own clean-up,
Windows updates and drive optimisation are asked of the Hüter service by the
closures the app passes in. Driver updates are still to come.
