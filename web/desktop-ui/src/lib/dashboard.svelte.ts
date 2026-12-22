import { loadDashboard } from './backend';
import type { Dashboard } from './bindings/Dashboard';

class DashboardStore {
  data = $state.raw<Dashboard | null>(null);
  error = $state<string | null>(null);
  busy = $state(false);

  findings = $derived(this.data?.findings ?? []);

  refresh = async () => {
    if (this.busy) return;
    this.busy = true;
    this.error = null;
    try {
      this.data = await loadDashboard();
    } catch (error) {
      // An old result would look current, so it goes away with the error.
      this.data = null;
      this.error = String(error);
    } finally {
      this.busy = false;
    }
  };

  /** Checks again once the person comes back from another window. */
  refreshOnReturn = () => {
    window.addEventListener('focus', () => void this.refresh(), { once: true });
  };
}

export const dashboard = new DashboardStore();
