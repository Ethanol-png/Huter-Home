// The same words and rules as the app's Router screen (apps/desktop/src/modules/router.rs).
import catalog from '../../../docs/copy/en/router.toml';
import type { Noticed } from './ubus';

export interface Words {
  title: string;
  means: string;
  willDo: string | null;
  button: string | null;
}

export type Level = 'urgent' | 'attention' | 'info';

export const level = (noticed: Noticed): Level =>
  noticed.risk === 'urgent' || noticed.risk === 'info' ? noticed.risk : 'attention';

function readable(value: unknown): string {
  if (Array.isArray(value)) return value.map(readable).join(', ');
  if (typeof value === 'object' && value !== null) {
    const forward = value as Record<string, unknown>;
    return `${readable(forward.name)} (port ${readable(forward.port)}) leads to ${readable(forward.to)}`;
  }
  return String(value ?? '');
}

export function words(noticed: Noticed): Words {
  const own = catalog[`router.${noticed.id}`];
  const entry = own ?? catalog['router.other']!;
  const params: Record<string, unknown> = own ? (noticed.details ?? {}) : { id: noticed.id };
  const fill = (text: string) => text.replace(/\{(\w+)\}/g, (all, name) => (name in params ? readable(params[name]) : all));
  return {
    title: fill(entry.title!),
    means: fill(entry.means!),
    willDo: entry.will_do ? fill(entry.will_do) : null,
    button: noticed.fix && entry.button ? entry.button : null,
  };
}
