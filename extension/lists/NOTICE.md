# Lists and libraries in Hüter Guard

Hüter Guard itself is GPL-3.0-or-later. It ships data and code by other people,
under their own licences. The exact version and SHA-256 of every list in a
build is in `lists/about.json`, and on the Settings page.

## Lists

| List | Used for | Licence |
| --- | --- | --- |
| [Phishing.Database](https://github.com/Phishing-Database/Phishing.Database), active domains. © Mitchell Krog, Nissar Chababy and contributors | Phishing sites | MIT |
| [Scam Blocklist](https://github.com/durablenapkin/scamblocklist). © DurableNapkin | Scam sites | MIT |
| [uBlock filters: Badware risks](https://github.com/uBlockOrigin/uAssets). © Raymond Hill and contributors | Harmful downloads | GPL-3.0 |
| [EasyPrivacy](https://easylist.to/). © The EasyList authors | Trackers | GPL-3.0-or-later, or CC BY-SA 3.0 |
| [NoCoin](https://github.com/hoshsadiq/adblock-nocoin-list). © Hosh Sadiq and contributors | Crypto miners | MIT |

The lists are converted into browser rules at build time (`scripts/compile-lists.ts`).
Entries that would block popular sites, and patterns too broad to explain, are
left out. The Scam Blocklist and Badware risks are read from AdGuard's
[dnr-rulesets](https://www.npmjs.com/package/@adguard/dnr-rulesets) package
(GPL-3.0), EasyPrivacy and NoCoin from eyeo's
[filterlists](https://www.npmjs.com/package/@eyeo/filterlists) package (GPL-3.0).

The [Tranco](https://tranco-list.eu/) popularity list is used while building, to
catch false alarms. It isn't shipped, because part of its data (Cloudflare Radar)
is licensed for non-commercial use only. The few popular sites whose names
resemble a known brand are shipped as exceptions.

## Lists we don't use, and why

Checked on 22 December 2026.

| List | Why not |
| --- | --- |
| URLhaus (abuse.ch) | Its [terms](https://abuse.ch/terms-and-conditions/) allow private use only, and downloads need an account. Older copies call it CC0. Ask abuse.ch before adding it. |
| OpenPhish community feed | Its [terms](https://openphish.com/terms.html) forbid sharing it, and building products with it, without written consent. |
| "Phishing URL Blocklist" (malware-filter) | Contains OpenPhish and PhishTank data. |
| Hagezi threat feeds | GPL-3.0, but mixes many sources whose own terms aren't clear. |
| Disconnect, Ghostery TrackerDB | Non-commercial licences, which don't fit with the GPL. |

## Libraries

| Library | Used for | Licence |
| --- | --- | --- |
| [autoconsent](https://github.com/duckduckgo/autoconsent). © DuckDuckGo | Answering cookie banners | MPL-2.0 |
| [tldts](https://github.com/remusao/tldts). © Thomas Parisot, Rémi Berson. Includes Mozilla's Public Suffix List (MPL-2.0) | Finding the site in an address | MIT |
| [punycode.js](https://github.com/mathiasbynens/punycode.js). © Mathias Bynens | Reading international addresses | MIT |
| [postal-mime](https://github.com/postalsys/postal-mime). © Andris Reinman | Reading saved emails | MIT-0 |
| Saira and Inter | Fonts | SIL Open Font License 1.1 |

The full licence texts of the libraries and fonts are in the `licences` folder of
every build. The lists marked MIT are used under this text:

> Permission is hereby granted, free of charge, to any person obtaining a copy of
> this software and associated documentation files (the "Software"), to deal in
> the Software without restriction, including without limitation the rights to
> use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
> the Software, and to permit persons to whom the Software is furnished to do so,
> subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
> FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
> COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN
> AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
> WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
