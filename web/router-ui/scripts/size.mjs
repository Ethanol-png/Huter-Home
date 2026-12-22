// The page has to fit in a router's storage next to everything else.
import { readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const LIMIT = 300 * 1000;
const total = readdirSync('dist', { recursive: true })
  .map((name) => statSync(join('dist', name)))
  .filter((stat) => stat.isFile())
  .reduce((sum, stat) => sum + stat.size, 0);

console.log(`Router page: ${Math.round(total / 1000)} KB of ${LIMIT / 1000} KB`);
if (total > LIMIT) process.exit(1);
