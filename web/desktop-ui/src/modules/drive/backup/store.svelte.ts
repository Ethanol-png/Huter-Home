import { problem } from '../api';
import type { BackupApi, OpenBackup, Progress } from './api';
import type { Said } from './words';

interface Doing {
  what: string;
  progress?: Progress;
  /** Whether it can be stopped halfway. */
  stoppable: boolean;
  stopping: boolean;
}

/**
 * The open backup and what is being done with it. It lives outside the screen,
 * because a backup carries on while the person looks at something else.
 */
class Store {
  open = $state.raw<OpenBackup>();
  doing = $state<Doing>();
  said = $state.raw<Said>();
  /** Where on the screen `doing` and `said` belong, if not at the top. */
  at = $state<string>();

  /** Runs one thing at a time, then reads what the backup holds now. */
  async run(
    api: BackupApi,
    what: string,
    job: (report: (progress: Progress) => void) => Promise<Said | undefined>,
    stoppable = false,
    at?: string,
  ) {
    if (this.doing) return;
    this.at = at;
    this.doing = { what, stoppable, stopping: false };
    this.said = undefined;
    try {
      this.said = await job((progress) => {
        if (this.doing) this.doing.progress = progress;
      });
    } catch (thrown) {
      const { code, text } = problem(thrown);
      this.said = {
        status: 'attention',
        text:
          code === 'drive-full'
            ? 'The backup drive is full. What was stored is kept. Remove an old version to make room, then back up again.'
            : text,
      };
    }
    try {
      this.open = (await api.current()) ?? undefined;
    } catch {
      // It stays as it was. The next click says what is wrong.
    }
    this.doing = undefined;
  }

  async stop(api: BackupApi) {
    if (!this.doing) return;
    this.doing.stopping = true;
    await api.stop();
  }
}

export const backups = new Store();
