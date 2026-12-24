// Made-up files for looking at the screen in a browser. The app never loads
// this file.
import { stopSignal } from '../pc/sample';
import type { SecretsApi } from './api';

const HOME = 'C:\\Users\\sam';

export const sampleSecrets: SecretsApi = {
  find: async (onProgress) => {
    const stopped = stopSignal();
    let looked = 0;
    for (let step = 1; step <= 6 && !stopped(); step += 1) {
      await new Promise((done) => setTimeout(done, 60));
      looked = step * 700;
      onProgress(looked);
    }
    const c = { drive: 'C:', encryption: 'on' } as const;
    return {
      files: [
        { id: 0, path: `${HOME}\\Documents\\wallet backup.txt`, secret: 'seed-phrase', cloud: null, ...c },
        { id: 1, path: `${HOME}\\Downloads\\server.pem`, secret: 'private-key', cloud: null, ...c },
        { id: 2, path: `${HOME}\\OneDrive\\Desktop\\passwords.xlsx`, secret: 'password-list', cloud: 'onedrive', ...c },
        { id: 3, path: `${HOME}\\OneDrive\\Pictures\\passport.jpg`, secret: 'identity-paper', cloud: 'onedrive', ...c },
        { id: 4, path: 'D:\\Papers\\Tax Return 2025.pdf', secret: 'tax-paper', cloud: null, drive: 'D:', encryption: 'unknown' },
      ],
      total: 5,
      looked_at: looked,
      unreadable_folders: 1,
      stopped: stopped(),
      unread: ['dropbox'],
    };
  },
  show: async () => {
    throw 'The sample can’t open folders.';
  },
};
