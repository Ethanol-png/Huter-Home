# 2. The dashboard picture wins over the written design language

The plan describes square corners, a light Paper theme by default and a yellow
triangle for "needs attention". The later dashboard design shows rounded cards, a
dark theme and a yellow circle with an exclamation mark.

**Decision.** Follow the picture. Night is the default and Paper is a choice in
Settings. A few greys are lighter than in the picture, because the originals are
too faint to pass WCAG 2.2 AA.

**What follows.** Every status still has its own symbol, so none depends on colour
alone. `web/design-system/tokens.json` is the source of truth, and CI checks its
contrast.
