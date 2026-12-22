// The router's own JSON-RPC interface, and the same "apply, then keep" steps
// that the app uses, so that a change that locks this device out is undone.

export class RouterError extends Error {
  constructor(
    readonly code: 'password' | 'away' | 'refused' | 'went-back' | 'busy' | 'router' | 'no-change',
    message: string,
  ) {
    super(message);
  }
}

const NOBODY = '0'.repeat(32);
let session = NOBODY;

async function raw(object: string, method: string, args: object, timeout = 20_000): Promise<unknown> {
  let response: Response;
  try {
    response = await fetch('/ubus', {
      method: 'POST',
      body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'call', params: [session, object, method, args] }),
      signal: AbortSignal.timeout(timeout),
    });
  } catch {
    throw new RouterError('away', "The router doesn't answer. Check that you are on your home network.");
  }
  const answer = (await response.json().catch(() => null)) as {
    result?: [number, unknown?];
    error?: { code: number };
  } | null;
  if (answer?.error?.code === -32002) throw new RouterError('password', 'Please log in again.');
  const result = answer?.result;
  if (!result) throw new RouterError('router', "The router's answer can't be read.");
  if (result[0] === 6) throw new RouterError('password', 'The router refused that.');
  if (result[0] !== 0) throw new RouterError('router', 'The router could not do that.');
  return result[1] ?? {};
}

export async function logIn(password: string): Promise<void> {
  session = NOBODY;
  let answer: { ubus_rpc_session?: string };
  try {
    answer = (await raw('session', 'login', { username: 'root', password })) as typeof answer;
  } catch (error) {
    if (error instanceof RouterError && error.code !== 'away') {
      throw new RouterError('password', "That password isn't right.");
    }
    throw error;
  }
  if (!answer.ubus_rpc_session) throw new RouterError('password', "That password isn't right.");
  session = answer.ubus_rpc_session;
}

export const logOut = () => void (session = NOBODY);

export interface Info {
  board: { model: string; version: string };
  internet: { up: boolean };
  last_change?: { id?: number; result: string } | null;
}

export interface Noticed {
  id: string;
  risk: string;
  details?: Record<string, unknown>;
  fix?: Record<string, Record<string, unknown>> | null;
}

export interface Device {
  mac: string;
  ip?: string | null;
  host?: string | null;
  name?: string | null;
  zone: string;
  online: boolean;
  known: boolean;
  paused: boolean;
  paused_by_hand: boolean;
}

export interface Backup {
  id: number;
  at: number;
  reason: string;
}

export type Bundle = Record<string, unknown>;

interface Refusal {
  error?: string;
  errors?: unknown[];
}

const hueter = <T>(method: string, args: object = {}) => raw('hueter', method, args) as Promise<T>;

export const info = () => hueter<Info>('info');
export const audit = async () => (await hueter<{ findings: Noticed[] }>('audit')).findings;
export const devices = async () => (await hueter<{ devices: Device[] }>('devices')).devices;
export const backups = async () => (await hueter<{ backups: Backup[] }>('backups')).backups;
export const currentBundle = async () => (await hueter<{ bundle?: Bundle | null }>('bundle')).bundle ?? null;
export const deviceSet = (change: { mac: string; known?: boolean; paused?: boolean }) => hueter('device_set', change);

/** A repair may touch filtering and access to the router, and nothing else. */
export function withFix(bundle: Bundle | null, fix: NonNullable<Noticed['fix']>): Bundle {
  const next: Bundle = { format: 'hueter-router-bundle', version: 1, ...structuredClone(bundle ?? {}) };
  for (const [part, values] of Object.entries(fix)) {
    if (part !== 'dns' && part !== 'security') {
      throw new RouterError('router', "The router suggested a repair Hüter doesn't know.");
    }
    next[part] = { ...(next[part] as object | undefined), ...values };
  }
  return next;
}

interface Started {
  id: number;
  seconds: number;
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Waits until this device reaches the router again, then keeps the change. */
async function keep({ id, seconds }: Started, pause = 1000): Promise<void> {
  const giveUp = Date.now() + (seconds + 45) * 1000;
  while (Date.now() < giveUp) {
    await sleep(pause);
    try {
      const answer = await hueter<string | { result?: string }>('keep', { id });
      const word = typeof answer === 'string' ? answer : answer.result;
      if (word === 'kept') return;
      if (word === 'gone') {
        const last = (await info()).last_change;
        if (last?.id === id && last.result === 'kept') return;
        break;
      }
    } catch (error) {
      if (!(error instanceof RouterError) || error.code === 'password') throw error;
      // The web server restarts in the middle of some changes.
    }
  }
  throw new RouterError('went-back', 'The change cut the connection, so the router went back to the old settings.');
}

async function change(method: 'apply' | 'restore', args: object, pause?: number): Promise<void> {
  const answer = await hueter<Started & Refusal>(method, { ...args, seconds: 90 });
  if (answer.error) {
    if (answer.error === 'busy') throw new RouterError('busy', 'Another change is still running.');
    if (answer.error === 'no-change') throw new RouterError('no-change', 'The router already has these settings.');
    throw new RouterError('refused', 'The router refused these settings.');
  }
  await keep(answer, pause);
}

export const apply = (bundle: Bundle, pause?: number) => change('apply', { bundle }, pause);
export const restore = (id: number, pause?: number) => change('restore', { id }, pause);
