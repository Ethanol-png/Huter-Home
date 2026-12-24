// What the last search for secret files found. It is kept only while the app is open.
import type { SecretsFound } from '../../lib/bindings/secrets/SecretsFound';
import { secrets } from '../../lib/secrets/api';
import { job } from '../clean/job.svelte';

class SecretSearch {
  found = $state.raw<SecretsFound | null>(null);
  lookedAt = $state<number | null>(null);
  error = $state<string | null>(null);
  /** A folder that couldn't be opened, said in its own row. */
  failed = $state.raw<{ id: number; reason: string }>();
  busy = $state(false);

  find = async () => {
    if (job.label !== null) return;
    this.busy = true;
    this.error = null;
    this.failed = undefined;
    this.lookedAt = null;
    try {
      const api = await secrets();
      this.found = await job.run('Looking for secret files', () =>
        api.find((lookedAt) => {
          this.lookedAt = lookedAt;
        }),
      );
    } catch (reason) {
      this.error = String(reason);
    } finally {
      this.busy = false;
    }
  };

  show = async (id: number) => {
    this.error = null;
    this.failed = undefined;
    try {
      await (await secrets()).show(id);
    } catch (reason) {
      this.failed = { id, reason: String(reason) };
    }
  };
}

export const secretSearch = new SecretSearch();
