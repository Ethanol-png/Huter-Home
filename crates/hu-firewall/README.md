# hu-firewall

A friendly front for the firewall that Windows already has. Hüter adds no driver
and no firewall of its own.

| Action | What it does |
| --- | --- |
| `firewall.block` | Stops an app, a country or a list of addresses, both ways |
| `firewall.let-in` | Lets other devices at home connect to an app |
| `firewall.remove-rule` | Removes one of Hüter's rules |
| `firewall.lock-down` | Refuses every connection that comes from outside, on every network |
| `network.set-kind` | Treats a network as public or as private |
| `travel.turn-on` | Treats the given networks as public, and refuses every incoming connection on public networks |

Rules:

- **Only Hüter's own rules are ever changed.** They are in the group
  "Hueter Home" and carry a key in their name. `Pc::remove` checks both.
- Nothing in the Windows folder, nothing of Microsoft Defender and nothing of
  Hüter can be blocked. That would cut the PC off from updates and protection.
- Blocking asks for an administrator, because a program could otherwise use it
  against another security program. Travel mode and lock-down only close things,
  so they don't ask; ending them does.
- Travel mode doesn't touch the rules for file sharing. On a public network with
  every incoming connection refused, nobody reaches a shared folder anyway.
- `own_rules` and `lets_in` only read, and work without administrator rights.

`cargo test -p hu-firewall` uses a pretend PC. `tests/this_pc.rs` changes the real
firewall and runs in CI only.
