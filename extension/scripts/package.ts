/**
 * Puts the build into the two files that the stores take, next to it in dist/. A third file has the
 * source with the exact lists that were used, which Mozilla's reviewers need to repeat the build.
 *
 *   node scripts/package.ts
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { zip } from './zip.ts';

const REPOSITORY = fileURLToPath(new URL('../../', import.meta.url));
const DIST = join(REPOSITORY, 'extension/dist');
const about = JSON.parse(await readFile(join(DIST, 'chromium/lists/about.json'), 'utf8')) as { sample: boolean };
if (about.sample) throw new Error('This build has sample lists. Run `pnpm lists` and `pnpm build:release` first.');

const { version } = JSON.parse(await readFile(join(DIST, 'chromium/manifest.json'), 'utf8')) as { version: string };

await save('edge-chrome', await readFolder(join(DIST, 'chromium')));
await save('firefox', await readFolder(join(DIST, 'firefox')));
await save('source', await readSource());

async function readFolder(folder: string): Promise<Map<string, Buffer>> {
  const files = new Map<string, Buffer>();
  for (const file of await readdir(folder, { recursive: true, withFileTypes: true })) {
    const path = join(file.parentPath, file.name);
    const inside = relative(folder, path).replaceAll('\\', '/');
    // Browsers leave a _metadata folder behind when the build was tried out.
    if (file.isFile() && !inside.startsWith('_metadata/')) files.set(inside, await readFile(path));
  }
  return files;
}

async function readSource(): Promise<Map<string, Buffer>> {
  const tracked = execFileSync(
    'git',
    ['ls-files', '-z', 'extension', 'web/design-system', 'package.json', 'pnpm-lock.yaml', 'pnpm-workspace.yaml', 'LICENSE', '.github/ISSUE_TEMPLATE'],
    { cwd: REPOSITORY, encoding: 'utf8' },
  );
  const files = new Map<string, Buffer>();
  for (const path of tracked.split('\0').filter(Boolean)) files.set(path, await readFile(join(REPOSITORY, path)));
  for (const [name, content] of await readFolder(join(REPOSITORY, 'extension/lists/cache'))) files.set(`extension/lists/cache/${name}`, content);
  return files;
}

async function save(name: string, files: Map<string, Buffer>): Promise<void> {
  const content = zip(files);
  const target = `hueter-guard-${version}-${name}.zip`;
  await writeFile(join(DIST, target), content);
  console.log(`${target}  ${(content.length / 1e6).toFixed(1)} MB  sha256 ${createHash('sha256').update(content).digest('hex')}`);
}
