# hu-netscan

Looks at the home network and at this PC's own connections.

| Module | Answers |
| --- | --- |
| `home` | Which network is this PC on? |
| `devices` | Which devices are here, and which are new? |
| `connections` | Which apps are talking to which places? |
| `doors` | What on this PC, and on devices at home, lets others connect? |
| `dns` | Are names looked up quickly, privately and safely? |
| `wifi` | How strong is the Wi-Fi, and is another channel quieter? |
| `internet` | What does the internet see of this home? |
| `outages` | When was the internet gone? |

- It only looks. It changes nothing, signs in nowhere, and needs no
  administrator rights.
- `internet` tells two companies the home's public address. Call it only after
  the person said yes. `dns` asks harmless test names. All of it is listed under
  "Network calls" in `docs/architecture.md`.
- What other devices say is data from outside. It goes through `plain` first.

`cargo test -p hu-netscan` runs the unit tests. `tests/network/devices.sh` builds a
small network with pretend devices on Linux, and checks that every one is found
and that a new one is noticed. It needs root.
