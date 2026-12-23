# Lists in this folder

Both are made by `examples/make_data.rs`. Renew them before each release:

```sh
cargo run -p hu-netscan --example make_data -- index.json geoip geoip6
```

| File | From | Licence |
| --- | --- | --- |
| `makers.gz` | `index.json` of the npm package `oui-data` 2.1.85, which holds the public IEEE registers of network card makers | BSD-2-Clause |
| `countries.gz` | `/usr/share/tor/geoip` and `geoip6` of Debian's `tor-geoipdb` 0.4.9.18, made from the [IPFire Location database](https://location.ipfire.org) of 2 December 2026 | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |

`countries.gz` joins neighbouring blocks of the same country and keeps the first
64 bits of IPv6 addresses. It is shared under the same licence.
