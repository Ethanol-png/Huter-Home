# Hüter Guard

A browser extension for Edge and Firefox. It

- blocks known phishing, malware and scam sites, trackers and crypto miners,
- warns when an address imitates a well-known one, such as `paypa1.com`,
- says no to cookie banners,
- marks search results that are dangerous, copied or the real thing,
- checks a pasted message or a saved email for signs of a scam.

Everything happens inside the browser. The extension makes no requests of its own
and loads no code from the internet.

## Try it

You need Node 22.12 or newer and pnpm 10.

```sh
pnpm install
pnpm --filter @huter/extension build   # with small sample lists: no protection, but works offline
```

- **Edge or Chrome:** open `edge://extensions`, turn on Developer mode, choose
  "Load unpacked" and pick `extension/dist/chromium`.
- **Firefox:** open `about:debugging#/runtime/this-firefox`, choose "Load
  Temporary Add-on" and pick `extension/dist/firefox/manifest.json`. Firefox
  removes it again when it closes.

For real protection, build with the real lists. Run these in `extension/`:

```sh
pnpm lists           # downloads the lists. Behind a proxy, set NODE_USE_ENV_PROXY=1
pnpm build:release   # stops if the lists would block or warn about popular sites
pnpm package         # makes the files for the stores in dist/
```

## How it works

| Part | Where |
| --- | --- |
| Lists: where they come from, their licences, how they become browser rules | `lists/NOTICE.md`, `scripts/sources.ts`, `scripts/compile-lists.ts` |
| Blocking is done by the browser itself from those rules. The background explains it | `src/background/navigation.ts` |
| Which addresses count as copies of well-known names | `src/lib/lookalike.ts`, `src/lib/brands.ts` |
| Signs of a scam in a message | `src/lib/scam.ts` |
| Everything a person reads | `_locales/en/messages.json` |
| Why each permission is needed | `docs/permissions.md` |
| Store listings, ready for the maintainer to submit | `docs/store/` |

Lists ship inside the extension, so they are only as new as the installed
version. Most phishing sites live for days, so a release with fresh lists is
needed often. The daily run in `.github/workflows/extension.yml` builds one that
is ready to submit.

## Tests

Run these in `extension/`. The browser tests need a build first.

```sh
pnpm check && pnpm test   # types and unit tests
pnpm test:e2e             # Chromium. For Edge, set HU_CHROMIUM=/usr/bin/microsoft-edge
pnpm test:firefox         # needs geckodriver 0.36 or newer. FIREFOX and GECKODRIVER name the programs
pnpm lint:firefox         # the checks of Mozilla's add-on site
```

With real lists (`pnpm lists && pnpm build:release`):

```sh
pnpm test:lists           # the 1,000 most popular sites open, sites on the phishing list don't
pnpm test:perf            # pages load less than 5% slower, less than 100 MB of memory
pnpm test:perf:firefox
```

The tests use made-up sites on this computer and never open a real dangerous
site.
