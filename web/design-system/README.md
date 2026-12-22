# Design system

Colours, type, icons and components shared by the desktop app, the router page,
the extension and the site.

- `tokens.json` is the source of truth. `pnpm tokens` writes `tokens.css` from
  it, and `pnpm check` fails when the two differ or when a colour pair doesn't
  have enough contrast (WCAG 2.2 AA).
- `fonts.css` has Saira (headings, numbers) and Inter (text), bundled here so
  that nothing is fetched. Both are under the SIL Open Font License.
- `base.css` has page defaults.
- `icons/` has one SVG per icon and style: `hu-icon-<name>-<line|solid>.svg`,
  drawn on a 24 px grid from the shapes of the Hüter mark.
- `src/` has the Svelte components.

```css
@import '@huter/design-system/fonts.css';
@import '@huter/design-system/tokens.css';
@import '@huter/design-system/base.css';
```

```svelte
<script lang="ts">
  import { Select, type SelectOption } from '@huter/design-system';

  const options: SelectOption[] = [
    { value: 'a', label: 'First', detail: 'When to pick this.', tag: 'Recommended' },
    { value: 'b', label: 'Second', unavailable: 'Plug in a security key first.' },
  ];
  let value = $state<string | null>(null);
</script>

<Select label="Kind" {options} bind:value />
```

Night is the default theme. Set `data-theme="paper"` on `<html>` for the light
one.

Rules: yellow is never text on a light background (use `--hu-accent-text`), red
is only for urgent things, and a status always has its own shape as well as its
colour.
