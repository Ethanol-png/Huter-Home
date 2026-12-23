# Router agent API, version 1

The agent is a `ubus` object called `hueter`. It is reached like any other on
OpenWrt: JSON-RPC over HTTPS at `/ubus`, with a session from `session login`.

| Method | Arguments | Answer |
| --- | --- | --- |
| `info` | | Model, version, what the router can do, a change that is waiting |
| `bundle` | | The [settings file](router-bundle.md) that was kept last, or `null` |
| `plan` | `bundle` | `changes`, or `errors`. Changes nothing. |
| `apply` | `bundle`, `seconds` | `id`, `seconds`, `address`, `changes` |
| `keep` | `id` | `kept`, `too-early` or `gone` |
| `cancel` | `id` | Goes back now |
| `backups` | | The last 10, newest first |
| `restore` | `id`, `seconds` | Like `apply` |
| `audit` | | `findings`: weak spots. Changes nothing. |
| `devices` | | Everybody the router has seen |
| `device_set` | `mac`, and any of `name`, `known`, `paused`, `bedtime` | `before`: the old values |
| `pair` | `username`, `password_hash`, `label` | Adds a login for one app |
| `unpair` | `username` | Removes it |
| `paired` | | The apps that may manage this router |
| `keep_package` | `name` | Keeps a copy of a Hüter package for after a firmware update |
| `add_vpn` | | Installs WireGuard from the router's package server, then restarts the network. `info.vpn_install` is `running` or `failed` |

There is no method that runs a command or reads a file. Answers with `error`
instead of a result: `invalid` (with `errors`), `busy`, `no-change`, `no-timer`,
`no-backup`, `write-failed`.

## How a change is made safe

1. `apply` checks the file, saves a backup, and writes down that a change is
   pending. Only then does it touch a setting.
2. The agent loads the new settings and the clock starts.
3. The app has to reach the router again and call `keep`. That counts from 5
   seconds after the new settings are in use, because an earlier answer proves
   nothing. If the change moved the router, `address` says where to look.
4. If nobody calls `keep` in time (90 seconds unless asked otherwise, 30 to 600),
   the agent puts the backup back.
5. The note about the pending change is in flash. If the power goes away in the
   middle, the backup goes back at the next start, before the network comes up.

`restore` is a change like any other, with its own backup and its own timer.

## Who may do what

| | Main password | Login of an app |
| --- | --- | --- |
| Read, plan, change with a way back, pause devices | yes | yes |
| Add or remove apps | yes | no |
| Install firmware or packages, read a full backup | yes | no |

An app's login is a random 256-bit secret made on the PC. The router only gets a
salted hash of it.

## After a firmware update

An update replaces everything except settings. The agent therefore keeps its own
signed package in `/etc/hueter/packages` and a start-up script that installs it
again, without needing the internet. OpenWrt's package manager checks the
signature against `/etc/apk/keys/hueter.pem`.
