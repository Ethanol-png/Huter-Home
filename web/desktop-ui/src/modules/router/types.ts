import type { Router } from '../../lib/bindings/router/Router';

/**
 * Runs a change and shows its result. When it failed, resolves to what went
 * wrong, so that the caller can say so beside what was clicked.
 */
export type Act = (work: () => Promise<Router>) => Promise<string | undefined>;
