// A made-up PC with harmless made-up finds, for looking at the screen in a
// browser. The app never loads this file.
import type { Found } from '../bindings/scan/Found';
import type { QuarantineItem } from '../bindings/scan/QuarantineItem';
import type { ScanReport } from '../bindings/scan/ScanReport';
import { stopSignal } from '../pc/sample';
import type { ScanApi } from './api';

const HOME = 'C:\\Users\\sam';

const finds: Found[] = [
  {
    id: 0,
    path: `${HOME}\\Downloads\\free-video-converter-setup.exe`,
    bytes: 4_812_300,
    sha256: '5f'.repeat(32),
    detections: [{ engine: 'rules', kind: 'unwanted', rule: 'Sample_Adware_Bundler', author: 'Example author' }],
    probably_mistaken: false,
  },
  {
    id: 1,
    path: `${HOME}\\AppData\\Local\\Temp\\invoice.pdf.exe`,
    bytes: 212_480,
    sha256: 'a1'.repeat(32),
    detections: [
      { engine: 'fingerprint', kind: 'malware', rule: 'Sample_Password_Thief', author: 'Example author' },
      { engine: 'rules', kind: 'malware', rule: 'Sample_Stealer_Marks', author: null },
    ],
    probably_mistaken: false,
  },
  {
    id: 2,
    path: `${HOME}\\Documents\\Tools\\old-game-patch.dll`,
    bytes: 91_136,
    sha256: 'c3'.repeat(32),
    detections: [{ engine: 'rules', kind: 'malware', rule: 'Sample_Too_Broad', author: null }],
    probably_mistaken: true,
  },
];

let items: QuarantineItem[] = [
  {
    id: '00000000000000000000000000000001',
    path: `${HOME}\\Downloads\\eicar.com`,
    bytes: 68,
    detections: [{ engine: 'fingerprint', kind: 'test', rule: 'EICAR_Test_File', author: null }],
    since: '2026-12-18T09:20:00Z',
    state: 'held',
  },
];

let allowed = 1;

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));

export const sampleScanner: ScanApi = {
  setup: async () => ({
    drives: ['C:', 'D:'],
    clamav: true,
    defender: true,
    rules_version: '1.0.0',
    allowed,
    last: { started: '2026-12-21T07:30:00Z', checked: 8_214, stopped: false, still_there: 0 },
  }),
  // A browser has no right-click menu, so tests say what it asked for.
  asked: async () => {
    const name = sessionStorage.getItem('hu-sample-asked');
    const skipped = Number(sessionStorage.getItem('hu-sample-skipped') ?? 0);
    sessionStorage.removeItem('hu-sample-asked');
    sessionStorage.removeItem('hu-sample-skipped');
    // An empty name stands for a drop of which nothing could be used.
    return name === null ? null : { count: name ? 1 : 0, skipped };
  },
  pick: async (folder) => (folder ? `${HOME}\\Downloads` : `${HOME}\\Downloads\\free-video-converter-setup.exe`),
  stick: async (about) => {
    if (about !== 'stick:1A2B3C4D') throw 'That USB drive isn\'t plugged in any more.';
    return 'PHOTOS';
  },
  start: async (place, withClamav, onProgress) => {
    const stopped = stopSignal();
    let checked = 0;
    for (let step = 1; step <= 8 && !stopped(); step += 1) {
      await pause(60);
      checked = step * 1_026;
      onProgress({ checked, found: step > 4 ? 3 : 0, place: `${HOME}\\Downloads` });
    }
    const report: ScanReport = {
      started: new Date().toISOString(),
      seconds: 41,
      checked,
      // The sample's drive D: is clean.
      found: place === 'D:' ? [] : finds,
      not_checked: [
        { path: 'C:\\ProgramData\\Example\\locked.db', why: 'in-use' },
        { path: `${HOME}\\OneDrive\\Film.mp4`, why: 'cloud-only' },
      ],
      not_checked_total: 5,
      stopped: stopped(),
      engines: withClamav ? ['fingerprint', 'rules', 'clam-av'] : ['fingerprint', 'rules'],
      rules_version: '1.0.0',
    };
    return report;
  },
  quarantine: async (chosen) => {
    await pause(60);
    const moved = finds.filter((file) => chosen.includes(file.id));
    items = [
      ...moved.map(({ id, path, bytes, detections }) => ({
        id: `0000000000000000000000000000001${id}`,
        path,
        bytes,
        detections,
        since: new Date().toISOString(),
        state: 'held' as const,
      })),
      ...items,
    ];
    return { moved: chosen, failed: [] };
  },
  allow: async () => {
    allowed += 1;
  },
  forgetAllowed: async () => {
    allowed = 0;
  },
  askDefender: async (file) => {
    await pause(60);
    return file === 1 ? 'found-something' : 'nothing-found';
  },

  items: async () => items,
  restore: async (id, keepBoth) => {
    const item = items.find((i) => i.id === id);
    // The first try finds a newer file in the old place of the test file.
    if (item?.path.endsWith('eicar.com') && !keepBoth) return { path: null };
    items = items.filter((i) => i.id !== id);
    return { path: item?.path ?? null };
  },
  remove: async (id) => {
    items = items.filter((i) => i.id !== id);
    return items;
  },
};
