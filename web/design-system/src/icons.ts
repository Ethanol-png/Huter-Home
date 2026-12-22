const files = import.meta.glob<string>('../icons/*.svg', {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** SVG text by file name without `hu-icon-` and `.svg`, such as `home-line`. */
const icons = new Map(
  Object.entries(files).map(([path, svg]) => [path.replace(/^.*hu-icon-|\.svg$/g, ''), svg]),
);

export type IconStyle = 'line' | 'solid';

export function iconSvg(name: string, style: IconStyle): string {
  const svg = icons.get(`${name}-${style}`);
  if (svg === undefined) throw new Error(`There is no icon called ${name}-${style}`);
  return svg;
}
