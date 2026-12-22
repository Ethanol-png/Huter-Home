/**
 * Downloads every list into lists/cache/ and records what was fetched.
 *
 *   node scripts/fetch-lists.ts
 *
 * Behind a proxy, set NODE_USE_ENV_PROXY=1.
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { SOURCES, type ListRecord, type Source } from './sources.ts';

const CACHE = new URL('../lists/cache/', import.meta.url);
const REGISTRY = 'https://registry.npmjs.org';

async function download(url: string): Promise<Buffer> {
  for (let attempt = 1; ; attempt++) {
    try {
      const response = await fetch(url);
      if (!response.ok) throw new Error(`${url} answered ${response.status}`);
      return Buffer.from(await response.arrayBuffer());
    } catch (error) {
      if (attempt === 4) throw error;
      await new Promise((resolve) => setTimeout(resolve, 1000 * 2 ** attempt));
    }
  }
}

/** Fetches the newest version of an npm package, checks it against the registry's hash and unpacks some files. */
async function fetchPackage(name: string, files: string[]): Promise<{ version: string; contents: Map<string, Buffer> }> {
  const info = JSON.parse((await download(`${REGISTRY}/${name}/latest`)).toString()) as {
    version: string;
    dist: { tarball: string; integrity: string };
  };
  const tarball = await download(info.dist.tarball);
  const hash = `sha512-${createHash('sha512').update(tarball).digest('base64')}`;
  if (hash !== info.dist.integrity) throw new Error(`${name}@${info.version} doesn't match the hash npm published`);

  const folder = await mkdtemp(join(tmpdir(), 'hueter-lists-'));
  try {
    await writeFile(join(folder, 'package.tgz'), tarball);
    // Only the named files are unpacked, and nothing in the package is ever run.
    execFileSync('tar', ['-xzf', 'package.tgz', ...files.map((file) => `package/${file}`)], { cwd: folder });
    const contents = new Map<string, Buffer>();
    for (const file of files) contents.set(file, await readFile(join(folder, 'package', file)));
    return { version: info.version, contents };
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}

function groupByPackage(sources: readonly Source[]): Map<string, string[]> {
  const packages = new Map<string, string[]>();
  for (const { from } of sources) {
    if ('npm' in from) packages.set(from.npm, [...(packages.get(from.npm) ?? []), from.file]);
  }
  return packages;
}

const packages = new Map(
  await Promise.all(
    [...groupByPackage(SOURCES)].map(async ([name, files]) => [name, await fetchPackage(name, files)] as const),
  ),
);

await mkdir(CACHE, { recursive: true });
const fetched = new Date().toISOString();
const records: ListRecord[] = [];
for (const { id, from } of SOURCES) {
  let content: Buffer;
  let version: string;
  if ('npm' in from) {
    const found = packages.get(from.npm)!;
    content = found.contents.get(from.file)!;
    version = `${from.npm}@${found.version}`;
  } else {
    content = await download(from.url);
    version = from.url;
  }
  const sha256 = createHash('sha256').update(content).digest('hex');
  await writeFile(new URL(id, CACHE), content);
  records.push({ id, version, sha256, fetched });
  console.log(`${id.padEnd(18)} ${String(content.length).padStart(10)} bytes  ${version}`);
}
await writeFile(new URL('records.json', CACHE), `${JSON.stringify(records, null, 2)}\n`);
