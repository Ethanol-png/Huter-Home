# Update manifest, version 1

A UTF-8 JSON file, with a minisign signature over its exact bytes next to it
(`manifest.json` and `manifest.json.minisig`). `hu-update` reads it.

```json
{
  "schema": 1,
  "kind": "app",
  "channel": "stable",
  "version": "1.2.0",
  "published_at": "2027-01-09T00:00:00Z",
  "expires_at": "2027-02-09T00:00:00Z",
  "files": [
    { "name": "hueter-home-setup.exe", "size": 8123456, "sha256": "<64 hex digits>" }
  ]
}
```

| Field | Rule |
| --- | --- |
| `schema` | Must be 1. |
| `kind` | `app` or `rules`. Must match what is being updated. |
| `channel` | Must match the installed channel. |
| `version` | [Semantic version](https://semver.org). Must be newer than the installed one, or be exactly the one picked under "Go back". |
| `published_at` | At most one day in the future. |
| `expires_at` | Must be in the future, except when going back. |
| `files` | At least one. |
| `files[].name` | Letters, digits, `.`, `-` and `_`. It can't start or end with a dot, and no two may differ only in case. |
| `files[].sha256` | Lower case. |

An unknown field is an error, so a typo can't silently switch off a rule. The
signature is checked before anything in the file is read. Files over 1 MiB are
refused.

The signature may be Ed25519 (prehashed) or SLH-DSA-SHA2-128s, whichever the
trusted key is.
