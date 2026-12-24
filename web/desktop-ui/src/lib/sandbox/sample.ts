// A made-up file for looking at the card in a browser. The app never loads this
// file.
import type { SandboxApi } from './api';

export const sampleSandbox: SandboxApi = {
  state: async () => ({ installed: true, picked: null }),
  pick: async () => 'C:\\Users\\sam\\Downloads\\free-video-converter-setup.exe',
  open: async () => {},
};
