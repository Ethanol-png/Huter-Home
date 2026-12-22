# Getting Hüter Guard into the stores

Nothing here has been submitted. Only the maintainer submits, with their own
accounts. Both stores are free.

## Before the first release

1. Build it: `pnpm lists`, `pnpm build:release`, `pnpm test:lists`, `pnpm package`.
   Or download the files from the newest run of the Extension workflow.
2. Put `privacy.md` on the website and use its address as the privacy policy.
3. Look at one search page each on Google, Bing, DuckDuckGo and Brave Search with
   the extension installed. Automatic tests only use made-up copies of these
   pages, and the real ones change.

## Edge Add-ons

1. Register at [Partner Center](https://partner.microsoft.com/dashboard/microsoftedge/public/login)
   as an individual. You can sign in with GitHub. The account type can't be
   changed later.
2. Upload `hueter-guard-<version>-edge-chrome.zip`.
3. Copy the texts from `listing.md` and use the four pictures that come with the
   files. `pnpm screenshots` takes them again.
4. On the Privacy page: no remote code, no data collected. The reason for each
   permission is in `listing.md`.

Review takes up to seven business days.

## Firefox Add-ons

1. Sign in at [addons.mozilla.org](https://addons.mozilla.org/developers/) and
   choose "On this site".
2. Upload `hueter-guard-<version>-firefox.zip`.
3. When asked whether a tool processed the code, say yes and upload
   `hueter-guard-<version>-source.zip`. Reviewers repeat the build from it.
4. Copy the texts and the notes for reviewers from `listing.md`.

Once it is accepted, the add-on's id `hueter-guard@huter-home` can't be changed.

## After that

Lists only change with a new version, so submit one often, ideally every few
days. Raise `version` in `extension/package.json` each time.

Chrome's store charges a one-time fee, so it isn't planned.
