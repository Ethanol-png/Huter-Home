/** A pretend folder lock for looking at the screens in a plain browser. */
import { MADE, RECOVERY, SETUP } from '../sample';
import type { Chosen, FolderApi } from './api';

const path = 'C:\\Users\\Sample\\Documents\\Papers';

export function sampleFolder(): FolderApi {
  const blocked = new URLSearchParams(location.search).has('cant-lock');
  const chosen: Chosen = {
    path,
    store: `${path}.huterlock`,
    name: 'Papers',
    files: 12,
    bytes: 48_600_000,
    reasons: blocked ? [`${path}\\Shortcut: it is a link, not a file`] : [],
    synced_by: null,
  };
  let withCode = false;
  return {
    pick: async () => chosen,
    create: async (drive) => {
      withCode = drive.method.endsWith('authenticator');
      return { name: drive.name, recovery_code: RECOVERY, setup_key: withCode ? SETUP : null, created: MADE };
    },
    run: async () => ({ files: chosen.files, left: [], program: 'C:\\Users\\Sample\\Documents\\HUTERLOCK.exe' }),
    done: async () => {},
  };
}
