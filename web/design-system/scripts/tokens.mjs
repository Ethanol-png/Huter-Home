// Writes tokens.css from tokens.json, and checks contrast.
//   node scripts/tokens.mjs           fails if tokens.css is out of date or a pair is too faint
//   node scripts/tokens.mjs --write   writes tokens.css, then checks contrast
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const path = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url));

export function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a, b) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** Every pair in every theme, with its contrast. */
export function measure(tokens) {
  return Object.entries(tokens.themes).flatMap(([theme, colours]) =>
    tokens.pairs.flatMap(({ text, on, min }) =>
      text.flatMap((fg) =>
        on.map((bg) => {
          for (const name of [fg, bg]) {
            if (!/^#[0-9A-F]{6}$/i.test(colours[name] ?? '')) throw new Error(`${theme}: no colour "${name}"`);
          }
          const ratio = contrast(colours[fg], colours[bg]);
          return { theme, fg, bg, min, ratio, ok: ratio >= min };
        }),
      ),
    ),
  );
}

const lines = (prefix, values) =>
  Object.entries(values).map(([name, value]) => `  --hu-${prefix}${name}: ${value};`);

export function toCss(tokens) {
  const { night, paper } = tokens.themes;
  return `/* Made from tokens.json by scripts/tokens.mjs. Don't edit by hand. */
:root {
${[
  ...lines('brand-', tokens.brand),
  ...lines('font-', tokens.font),
  ...lines('size-', tokens.size),
  ...lines('space-', tokens.space),
  ...lines('radius-', tokens.radius),
  ...lines('motion-', tokens.motion),
].join('\n')}
}

:root,
[data-theme='night'] {
  color-scheme: dark;
${lines('', night).join('\n')}
}

[data-theme='paper'] {
  color-scheme: light;
${lines('', paper).join('\n')}
}

@media (prefers-reduced-motion: reduce) {
  :root {
${lines('motion-', { fast: '0ms', screen: '0ms', calm: '0ms' }).map((l) => `  ${l}`).join('\n')}
  }
}
`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const tokens = JSON.parse(readFileSync(path('tokens.json'), 'utf8'));
  const css = toCss(tokens);
  let failed = false;
  if (process.argv.includes('--write')) {
    writeFileSync(path('tokens.css'), css);
  } else if (readFileSync(path('tokens.css'), 'utf8') !== css) {
    console.error('tokens.css is out of date. Run: pnpm --filter @huter/design-system tokens');
    failed = true;
  }
  const results = measure(tokens);
  for (const { theme, fg, bg, min, ratio, ok } of results) {
    if (!ok) {
      console.error(`${theme}: ${fg} on ${bg} is ${ratio.toFixed(2)}, needs ${min}`);
      failed = true;
    }
  }
  if (!failed) console.log(`${results.length} colour pairs have enough contrast.`);
  process.exitCode = failed ? 1 : 0;
}
