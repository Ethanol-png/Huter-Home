import type { Progress } from '../../lib/bindings/pc/Progress';
import { pc } from '../../lib/pc/api';

/** The one long job that can run at a time. It goes on while the person looks at another screen. */
class Job {
  /** What is running, as a sentence. `null` if nothing is. */
  label = $state<string | null>(null);
  progress = $state.raw<Progress | null>(null);
  stopping = $state(false);

  async run<T>(label: string, work: (report: (progress: Progress) => void) => Promise<T>): Promise<T> {
    this.label = label;
    this.progress = null;
    this.stopping = false;
    try {
      return await work((progress) => {
        this.progress = progress;
      });
    } finally {
      this.label = null;
      this.progress = null;
    }
  }

  stop = async () => {
    this.stopping = true;
    await (await pc()).stop();
  };
}

export const job = new Job();
