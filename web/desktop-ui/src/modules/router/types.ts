import type { Router } from '../../lib/bindings/router/Router';

/** Runs a change and shows its result. False when it failed. */
export type Act = (work: () => Promise<Router>) => Promise<boolean>;
