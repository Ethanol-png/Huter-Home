import type { Advice } from '../../lib/bindings/network/Advice';
import type { Device } from '../../lib/bindings/network/Device';
import type { Grade } from '../../lib/bindings/network/Grade';
import type { Use } from '../../lib/bindings/network/Use';

/** The sentence to show for whatever a command threw. */
export const sentence = (thrown: unknown) =>
  typeof thrown === 'string' ? thrown : 'Something went wrong. Try it again.';

export const KINDS: Record<Device['kind'], string> = {
  router: 'Router',
  computer: 'Computer',
  phone: 'Phone or tablet',
  tv: 'TV',
  speaker: 'Speaker',
  printer: 'Printer',
  camera: 'Camera',
  console: 'Games console',
  storage: 'Network storage',
  'smart-home': 'Smart home',
  unknown: 'Unknown kind',
};

export const USES: Record<Use, { name: string; means: string }> = {
  'file-transfer': { name: 'File transfer (FTP)', means: 'Sends files and passwords without encryption.' },
  'secure-shell': { name: 'Remote command line (SSH)', means: 'Encrypted. Fine with a strong password or a key.' },
  telnet: { name: 'Remote command line (Telnet)', means: 'Has no encryption, and is a common way in for attackers.' },
  'web-page': { name: 'Web page', means: 'Usually the settings page of a device or app.' },
  'windows-services': { name: 'Windows services', means: 'Part of Windows. Meant for the home network only.' },
  'file-sharing': { name: 'File sharing', means: 'Lets others open shared folders.' },
  camera: { name: 'Camera picture', means: 'Others at home may be able to watch it if it has no password.' },
  'remote-desktop': { name: 'Remote Desktop', means: 'Lets someone with a password use the screen from afar.' },
  'screen-sharing': { name: 'Screen sharing (VNC)', means: 'Often has a weak password and no encryption.' },
  'android-debugging': { name: 'Android debugging', means: 'Lets others control the device without a password.' },
  'remote-management': { name: 'Remote management', means: 'Used by companies to look after PCs.' },
  printing: { name: 'Printing', means: 'Lets others at home print.' },
  other: { name: 'Something else', means: 'Not one of the well-known uses.' },
};

export const GRADES: Record<Grade, string> = {
  A: 'Calls and games stay smooth while others download.',
  B: 'Calls and games stay good while others download.',
  C: 'Calls may stutter a little while others download.',
  D: 'Calls and games will stutter while others download.',
  F: 'The line gets very slow to react while others download.',
};

export const nameOf = (d: Pick<Device, 'own_name' | 'name' | 'model' | 'maker'>) =>
  d.own_name ?? d.name ?? d.model ?? (d.maker ? `Device from ${d.maker}` : 'Device without a name');

const countryNames = new Intl.DisplayNames(['en'], { type: 'region', fallback: 'code' });
/** RIPE and APNIC use these for a whole region. */
const REGIONS: Record<string, string> = { EU: 'Europe (no country given)', AP: 'Asia and Pacific (no country given)' };
export const country = (code: string) => REGIONS[code] ?? countryNames.of(code) ?? code;

export function advice(advice: Advice): { status: 'good' | 'info'; text: string } {
  switch (advice.kind) {
    case 'not-joined':
      return { status: 'info', text: "This PC isn't on Wi-Fi right now." };
    case 'weak':
      return { status: 'info', text: 'The signal is weak here. Moving closer to the router, or adding a repeater, helps more than another channel.' };
    case 'faster-band':
      return { status: 'info', text: `Your network is also here on ${advice.band} GHz, which is faster. Pick that one in Windows' Wi-Fi list if it has its own name, or switch Wi-Fi off and on.` };
    case 'channel':
      return { status: 'info', text: `Neighbours use the same channel. Channel ${advice.channel} is much quieter. You can change it in your router's Wi-Fi settings.` };
    case 'fine':
      return { status: 'good', text: 'The signal is good and no channel would be clearly better.' };
  }
}

export function signal(dbm: number): string {
  if (dbm >= -55) return 'Very strong';
  if (dbm >= -67) return 'Strong';
  if (dbm >= -75) return 'Fair';
  return 'Weak';
}

export const speed = (mbps: number) => `${mbps >= 100 ? Math.round(mbps) : mbps.toFixed(1)} Mbps`;
export const linkSpeed = (bits: number) => (bits >= 1e9 ? `${bits / 1e9} Gbps` : `${Math.round(bits / 1e6)} Mbps`);

export const when = (time: string) =>
  new Date(time).toLocaleString('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });

export function duration(from: string, until: string): string {
  const minutes = Math.round((Date.parse(until) - Date.parse(from)) / 60_000);
  if (minutes < 1) return 'less than a minute';
  if (minutes < 60) return minutes === 1 ? '1 minute' : `${minutes} minutes`;
  const hours = Math.floor(minutes / 60);
  return `${hours} h ${minutes % 60} min`;
}

/** Whether the text can be one address or a range, as the firewall takes it. */
export const isAddress = (text: string) => /^[0-9a-f.:]+(\s*-\s*[0-9a-f.:]+)?$/i.test(text) && /[.:]/.test(text);
