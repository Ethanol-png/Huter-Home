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
    return {
      files: [
        { id: 0, path: `${HOME}\\Documents\\wallet backup.txt`, secret: 'seed-phrase' },
        { id: 1, path: `${HOME}\\Downloads\\server.pem`, secret: 'private-key' },
        { id: 2, path: `${HOME}\\Desktop\\passwords.xlsx`, secret: 'password-list' },
        { id: 3, path: `${HOME}\\Pictures\\Scans\\passport.jpg`, secret: 'identity-paper' },
      ],
      total: 4,
      looked_at: looked,
      unreadable_folders: 1,
      stopped: stopped(),
    };
  },
  show: async () => {
    throw 'The sample can’t open folders.';
  },
};
