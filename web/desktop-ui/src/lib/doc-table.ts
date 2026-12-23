// Reads the few shapes of Markdown that the Trust page shows from the project's
// own documents, so that the app and the documents can't say different things.
// Everything comes out as plain text, never as HTML.

export interface Section {
  /** Paragraphs before the table. */
  paragraphs: string[];
  items: string[];
  /** The table's rows, the header first and the line under it left out. */
  table: string[][];
  /** Paragraphs after the table. */
  after: string[];
}

/** A link becomes its words, and code and bold lose their marks. */
export const plain = (text: string) =>
  text
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/`/g, '')
    .replace(/\*\*/g, '')
    .trim();

const cells = (line: string) =>
  line
    .replace(/^\||\|$/g, '')
    .split(/(?<!\\)\|/)
    .map((cell) => plain(cell.replace(/\\\|/g, '|')));

/** The parts of a document under each heading, by the heading's words. */
export function sections(markdown: string): Map<string, Section> {
  const found = new Map<string, Section>();
  let section: Section | undefined;
  /** What a following line without a mark of its own belongs to. */
  let open: 'item' | 'paragraph' | undefined;
  let fenced = false;
  for (const raw of markdown.split(/\r?\n/)) {
    const line = raw.trim();
    if (line.startsWith('```')) {
      fenced = !fenced;
      open = undefined;
      continue;
    }
    if (fenced) continue;
    const heading = /^#+\s+(.*)$/.exec(line);
    if (heading) {
      section = { paragraphs: [], items: [], table: [], after: [] };
      found.set(plain(heading[1] ?? ''), section);
      open = undefined;
    } else if (!section) {
      continue;
    } else if (line === '') {
      open = undefined;
    } else if (line.startsWith('|')) {
      if (!/^[|\s:-]+$/.test(line)) section.table.push(cells(line));
      open = undefined;
    } else if (line.startsWith('- ')) {
      section.items.push(plain(line.slice(2)));
      open = 'item';
    } else {
      const list = open === 'item' ? section.items : section.table.length ? section.after : section.paragraphs;
      if (open) list[list.length - 1] = plain(`${list.at(-1)} ${line}`);
      else {
        list.push(plain(line));
        open = 'paragraph';
      }
    }
  }
  return found;
}

function named(markdown: string, title: string): Section {
  const section = sections(markdown).get(title);
  if (!section) throw new Error(`There is no section "${title}".`);
  return section;
}

/** The rows under a heading, without the header. Throws rather than show less. */
export function table(markdown: string, title: string): { rows: string[][]; after: string[] } {
  const { table: all, after } = named(markdown, title);
  const [header, ...rows] = all;
  if (!header || rows.length === 0) throw new Error(`The table under "${title}" is missing or empty.`);
  const wrong = rows.find((row) => row.length !== header.length || row.includes(''));
  if (wrong) throw new Error(`A row under "${title}" doesn't have ${header.length} filled cells: ${wrong.join(' | ')}`);
  return { rows, after };
}

/** The list under a heading. Throws rather than show nothing. */
export function list(markdown: string, title: string): string[] {
  const { items } = named(markdown, title);
  if (items.length === 0) throw new Error(`The list under "${title}" is missing or empty.`);
  return items;
}
