import type { Engine } from '../bindings/scan/Engine';
import type { Found } from '../bindings/scan/Found';
import type { NotCheckedReason } from '../bindings/scan/NotCheckedReason';
import type { ThreatKind } from '../bindings/scan/ThreatKind';

const WORST_FIRST: readonly ThreatKind[] = ['malware', 'unwanted', 'test'];

export const kindOf = ({ detections }: Pick<Found, 'detections'>): ThreatKind =>
  WORST_FIRST.find((kind) => detections.some((d) => d.kind === kind)) ?? 'malware';

export const kinds: Record<ThreatKind, { label: string; means: string }> = {
  malware: { label: 'Malware', means: 'Made to do harm. Move it to quarantine, unless you are sure that it is a mistake.' },
  unwanted: { label: 'Unwanted', means: 'Adware or something else that few people install on purpose. Keep it only if you know it.' },
  test: { label: 'Test file', means: 'A harmless file for testing scanners. It can do nothing.' },
};

export const engines: Record<Engine, string> = {
  fingerprint: 'Known file',
  rules: 'Known marks',
  'clam-av': 'ClamAV',
};

export const notChecked: Record<NotCheckedReason, string> = {
  'no-access': 'Windows lets only an administrator read it.',
  'in-use': 'Another app keeps it locked.',
  'cloud-only': 'It is only in the cloud. Checking it would download it.',
  'broke-the-scanner': 'It made the scanner stop, so nobody knows what it is.',
  'took-too-long': 'Checking it took too long.',
  'too-large': 'It is too large. Only its fingerprint was compared.',
  'read-error': "It couldn't be read.",
};
