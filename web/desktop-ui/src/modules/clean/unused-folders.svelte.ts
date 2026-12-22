// The search for unused program folders. It is kept while other screens are open.

import type { UnusedSearch } from '../../lib/bindings/pc/UnusedSearch';
import { pc } from '../../lib/pc/api';

class Unused {
  found = $state<UnusedSearch | null>(null);
  looking = $state(false);
  error = $state<string | null>(null);

  look = async () => {
    if (this.looking) return;
    this.looking = true;
    this.error = null;
    try {
      this.found = await (await pc()).appsUnused();
    } catch (reason) {
      this.error = String(reason);
    } finally {
      this.looking = false;
    }
  };
}

export const unused = new Unused();
