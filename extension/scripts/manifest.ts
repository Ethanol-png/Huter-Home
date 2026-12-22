export type Browser = 'chromium' | 'firefox';

/** Google's country sites that still answer searches themselves. */
const GOOGLE_ENDINGS =
  'com com.au co.uk de fr ca co.in co.jp com.br es it nl pl at ch be se no dk fi ie pt cz gr hu ro com.mx com.ar com.tr co.nz co.za'.split(' ');

export const SEARCH_PAGES = [
  ...GOOGLE_ENDINGS.map((ending) => `https://www.google.${ending}/search*`),
  'https://www.bing.com/search*',
  'https://duckduckgo.com/*',
  'https://html.duckduckgo.com/*',
  'https://search.brave.com/search*',
];

/**
 * Why each permission is needed is written down in docs/permissions.md. A test fails when this
 * list and that page differ.
 */
export const PERMISSIONS = ['activeTab', 'declarativeNetRequest', 'scripting', 'storage', 'webNavigation'];

export function manifest(browser: Browser, version: string): object {
  const icons = Object.fromEntries([16, 32, 48, 128].map((size) => [size, `icons/${size}.png`]));
  return {
    manifest_version: 3,
    name: '__MSG_name__',
    short_name: 'Hüter Guard',
    description: '__MSG_description__',
    version,
    default_locale: 'en',
    homepage_url: 'https://github.com/Ethanol-png/Huter-Home',
    icons,
    action: { default_popup: 'popup.html', default_title: 'Hüter Guard', default_icon: icons },
    options_ui: { page: 'options.html', open_in_tab: true },
    permissions: PERMISSIONS,
    host_permissions: ['http://*/*', 'https://*/*'],
    // Nothing from the internet can run or load inside the extension's own pages.
    content_security_policy: {
      extension_pages:
        "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self' data:; connect-src 'self'; " +
        "base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
    },
    declarative_net_request: {
      rule_resources: ['threats', 'trackers', 'miners'].map((id) => ({ id, enabled: true, path: `rules/${id}.json` })),
    },
    content_scripts: [
      { js: ['content/search.js'], matches: SEARCH_PAGES, run_at: 'document_idle' },
      { js: ['content/login-hint.js'], matches: ['http://*/*', 'https://*/*'], run_at: 'document_idle' },
    ],
    ...(browser === 'firefox'
      ? {
          background: { scripts: ['background.js'], type: 'module' },
          browser_specific_settings: {
            gecko: {
              id: 'hueter-guard@huter-home',
              strict_min_version: '140.0',
              data_collection_permissions: { required: ['none'] },
            },
          },
        }
      : { background: { service_worker: 'background.js', type: 'module' }, minimum_chrome_version: '120' }),
  };
}
