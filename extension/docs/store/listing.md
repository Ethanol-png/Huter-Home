# Store listing

## Name

Hüter Guard: safe browsing

## Summary

Blocks known phishing, malware and scam sites, trackers and crypto miners. Free
and open source. Nothing you do leaves your browser.

## Description

Hüter Guard steps in when a website is known to be dangerous, and stays quiet the
rest of the time.

It blocks

- sites on public lists of phishing, malware and scams
- trackers that follow you from site to site
- scripts that use your computer to make cryptocurrency

It points out

- addresses that imitate a well-known name, like paypa1.com
- search results that are dangerous, copied or the real thing
- pages that ask for your password for the first time

It also

- says no to cookie banners for you
- checks a message or a saved email for signs of a scam, and tells you why

Every part has its own switch. If a site was blocked by mistake, open it anyway
with one click. If a site stops working, turn tracker blocking off just for that
site.

Your privacy: every check happens inside your browser. There is no account, no
server and no data collection. The lists come with the extension.

What it can't do: no list knows every dangerous site, and new ones take a while to
be listed. Hüter Guard makes the web safer, but it can't promise that a site is
safe.

Free and open source (GPL-3.0-or-later). Hüter Guard is part of Hüter Home and
works without it.

## Search terms (Edge)

phishing, scam checker, tracker blocker, safe browsing, malware sites, cookie
banners, privacy

## Category

Edge: Privacy and security. Firefox: Privacy & Security.

## Links

- Website: https://github.com/Ethanol-png/Huter-Home
- Support: https://github.com/Ethanol-png/Huter-Home/issues
- Licence: GNU General Public License v3.0

## Single purpose (Edge)

Protects people while they browse, by blocking dangerous sites, trackers and
miners and warning about scams.

## Why each permission is needed

| Permission | Reason |
| --- | --- |
| `declarativeNetRequest` | Blocks the sites, trackers and miners on the packaged lists. |
| `webNavigation` | Notices that a page was blocked, to explain why, and checks a page's address for copied names. |
| `storage` | Remembers the switches and exceptions on this device. |
| `scripting` | Adds the cookie banner helper only while its switch is on, and reads the open page for scam signs when the person opens the popup. |
| `activeTab` | Shows how many trackers were blocked in the open tab. |
| Access to all sites | Dangerous sites, trackers, cookie banners and password fields can be on any site. |

Remote code: no. Data collected: none.

## Notes for reviewers

- To see a block without visiting a dangerous site, build with the sample lists
  (`pnpm --filter @huter/extension build`) and open http://phishing.test. A
  warning about a copied address appears for http://paypa1.com.
- `rules/miners-1.json` and `rules/trackers-1.json` name coin mining scripts
  because they block them. Nothing is mined.
- `content/cookies.js` is DuckDuckGo's autoconsent 19.5.0, bundled unchanged. Its
  helper functions run in pages only from the packaged copy.
- To repeat the build from the source file, on Linux, macOS or Windows with Node
  22.12 or newer:

  ```sh
  npm install --global pnpm@10.28.0
  pnpm install --frozen-lockfile --filter "@huter/extension..."
  pnpm --filter @huter/extension build:release
  ```

  The result is in `extension/dist/firefox`. The lists used are in
  `extension/lists/cache`, so nothing has to be downloaded for them.
