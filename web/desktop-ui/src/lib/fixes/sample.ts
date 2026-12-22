// A made-up PC for looking at the screens in a browser. The app never loads
// this file.
import type { DefenderView } from '../bindings/fixes/DefenderView';
import type { DnsView } from '../bindings/fixes/DnsView';
import type { PlainWords } from '../bindings/PlainWords';
import type { Update } from '../bindings/updates/Update';
import { addSampleChange } from '../pc/sample';
import type { FixApi } from './api';

const pause = () => new Promise((done) => setTimeout(done, 80));

const words = (title: string, means: string): PlainWords => ({
  title,
  means,
  label: null,
  short: null,
  will_do: null,
  button: null,
});

const defender: DefenderView = {
  in_use: true,
  definitions_age: 0,
  protections: [
    { protection: 'real-time', on: true, words: words('Watch files as they open', 'Defender checks every file you open, save or download.') },
    { protection: 'ransomware-shield', on: false, words: words('Ransomware shield', 'Only apps that Defender trusts may change files in your personal folders.') },
  ],
  rules: [
    { rule: 'password-theft', on: false, recommended: true, words: words('Protect saved passwords', 'No app can read passwords from the part of Windows that signs you in.') },
    { rule: 'usb-programs', on: false, recommended: false, words: words('Block programs on USB sticks', 'Programs on a stick that Defender does not know stay closed.') },
  ],
};

const dns: DnsView = {
  current: 'automatic',
  other_servers: [],
  can_encrypt: true,
  providers: [
    { provider: 'quad9', words: words('Quad9', 'Blocks sites known to spread malware.') },
    { provider: 'automatic', words: words('Automatic (your router)', 'This PC asks your router.') },
  ],
};

let updates: Update[] = [
  { id: 'Maker.Notes', name: 'Notes', publisher: 'Maker', installed: '1.0', available: '1.1' },
  { id: 'Maker.Player', name: 'Player', publisher: 'Maker', installed: '3.2', available: '4.0' },
];

export const sampleFixes: FixApi = {
  make: async (action, params, _finding, onProgress) => {
    onProgress?.(0.5);
    await pause();
    const value = (name: string) => (typeof params === 'object' && params !== null && !Array.isArray(params) ? params[name] : undefined);
    if (action === 'app.update') updates = updates.filter((u) => u.id !== value('id'));
    if (action === 'defender.turn-on') {
      defender.protections = defender.protections.map((p) => (p.protection === value('protection') ? { ...p, on: true } : p));
    }
    if (action === 'defender.rule') {
      defender.rules = defender.rules.map((r) => (r.rule === value('rule') ? { ...r, on: true } : r));
    }
    if (action === 'dns.use-provider') dns.current = value('provider') as DnsView['current'];
    return addSampleChange(words('Made a sample change', 'Nothing on a real PC was touched.'));
  },
  defender: async () => {
    await pause();
    return structuredClone(defender);
  },
  dns: async () => {
    await pause();
    return structuredClone(dns);
  },
  updates: async () => {
    await pause();
    return [...updates];
  },
  judge: async (password) => ({
    score: Math.min(4, Math.floor(password.length / 5)),
    tip: password.length < 15 ? 'Add another word or two.' : null,
  }),
  leaks: async (password) => (password.toLowerCase().startsWith('password') ? 52_256_179 : 0),
};
