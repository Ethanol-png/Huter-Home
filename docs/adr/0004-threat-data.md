# 4. Where threat data comes from

A scanner is only as good as what it knows. The roadmap lists free sources and says to
check their terms.

## Only data that anyone may pass on

Hüter is GPL software. Whoever gets it may use and sell it, so data in the bundle can't
come with "not for business" or "ask first".

**Decision.** A source is only bundled if its licence clearly lets anyone pass it on for
any purpose.

| Source | Terms, as read on 22 December 2026 | Bundled |
| --- | --- | --- |
| [signature-base](https://github.com/Neo23x0/signature-base) | Detection Rule License 1.1. Some of its files have other terms, a few of them non-commercial. | Rules that state the licence themselves, and its SHA-256 list |
| [ReversingLabs YARA rules](https://github.com/reversinglabs/reversinglabs-yara-rules) | MIT | Yes |
| [MalwareBazaar, ThreatFox, URLhaus](https://abuse.ch/terms-of-use/) | Not-for-profit use with a personal key; commercial use may need a subscription; nothing on passing data on | No |
| ClamAV's signatures | The pages we read say nothing about passing them on in another product | No. Hüter can run ClamAV if the person installed it. |

**What follows.** The bundle knows families that researchers wrote rules for. It doesn't
know this week's files by fingerprint, so it is weaker on brand-new malware than the
roadmap hoped. Each PC could fetch MalwareBazaar's list itself with its owner's own free
key; that isn't built, and abuse.ch should be asked first.

## Fewer rules, fewer mistakes

A false alarm makes a person delete something they need. So rules for analysts are left
out: hints, admin tools, web servers, drivers, and anything its author scored below 75.
The rest must pass a scan of a clean Windows with no hits. A rule that fails goes on a
list.

## MD5 and SHA-1 are ignored

Someone can make a harmless file with the same MD5 or SHA-1 as a listed one, and so get
it flagged.
