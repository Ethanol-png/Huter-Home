# Router settings file, version 1

A JSON file that says how a router should be set up. The app writes it, the agent
on the router checks it and turns it into OpenWrt settings. It is also what a
person can save, read and share, except for the passwords and keys in it.

```json
{
  "format": "hueter-router-bundle",
  "version": 1,
  "router": { "hostname": "home", "timezone": "Europe/Berlin" },
  "wifi": {
    "country": "DE",
    "main": { "name": "Home", "password": "<12 to 63 characters>" },
    "guest": { "name": "Guests", "password": "<12 to 63 characters>" }
  },
  "networks": {
    "lan": { "address": "192.168.1.1/24" },
    "guest": { "address": "192.168.50.1/24", "ports": ["lan4"] }
  },
  "dns": { "provider": "quad9", "encrypted": true, "force": true },
  "security": { "https_only": true, "ssh": "off", "upnp": false }
}
```

A part that is left out is left alone on the router. Settings that Hüter made
earlier and that are no longer in the file go away. Settings that somebody made
by hand stay.

| Field | Rule |
| --- | --- |
| `router.hostname` | Letters, digits and dashes, up to 63. |
| `router.timezone` | A name from the time zone list, such as `Europe/Berlin`. |
| `wifi.country` | Two capital letters. Decides which channels are legal. |
| `wifi.main`, `.guest`, `.smart` | `name` up to 32 bytes; `password` 12 to 63 printable ASCII characters; `security` is `wpa2-wpa3` (the default), `wpa3` or `wpa2`. Guest and smart Wi-Fi need the network of the same name. |
| `networks.lan`, `.guest`, `.smart` | `address` is the router's own address in a private range, `/16` to `/28`. No two may overlap. `ports` moves sockets out of the home network. |
| `dns.provider` | `quad9`, `cloudflare-security`, `cloudflare-family`, `adguard`, `adguard-family` or `isp`. |
| `dns.encrypted` | Needs the `https-dns-proxy` package. |
| `dns.force` | Devices that ask another DNS server still get the chosen one. |
| `dns.safe_search` | Strict search on Google, Bing, DuckDuckGo and others, moderate on YouTube. |
| `dns.block` | Up to 1000 names, with everything below them. |
| `firewall.forwards[]` | `name`, `proto` (`tcp`, `udp`, `tcpudp`), `port`, `to` (a device in the home network), `to_port`. Ports for remote desktop, file sharing, SSH and the router's own page are refused. |
| `vpn` | `address`, `port` and `peers[]` with `name`, `public_key`, `preshared_key`, `address`. Needs WireGuard. The router makes its own private key; it never leaves the router. |
| `security.https_only` | The router's page only answers encrypted. |
| `security.ssh` | `off`, `keys-only` or `password`. |
| `security.upnp` | Whether devices may open ports by themselves. |
| `security.close_open_doors` | Removes rules that let the internet reach the router's own pages. |
| `family.profiles[]` | Up to 4 people: `name` (up to 30 characters), `blocked` (`adult`, `gambling`, `social`) and `devices` (network addresses, each in one profile only, up to 32). Their devices' name lookups go to a name server of their own on the router, which refuses the names on the lists. |

An unknown field is an error, so a typo can't silently switch off a rule.

## Networks

| | Home | Guest | Smart | VPN |
| --- | --- | --- | --- | --- |
| Internet | yes | yes | yes, unless `internet` is `false` | yes |
| Home network | yes | no | no | yes |
| Router's own pages | yes | no | no | yes |
| Private network in front of the router | yes | no | no | yes |

Devices at home can reach smart devices, but not the other way round.

## Checked twice

The app checks a file before sending it (`crates/hu-router/src/bundle.rs`) and
the router checks it again (`router/bundle2uci/validate.uc`). Both are tested with
the same list, `router/bundle2uci/tests/invalid.json`. A problem is reported as a
place and a code, such as `networks.guest.address: overlap`.
