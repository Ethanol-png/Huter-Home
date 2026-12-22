# Hüter Router

What runs on the router. The router itself runs standard OpenWrt, 25.12 or newer.

```text
bundle2uci/             turns a settings file into OpenWrt settings (pure functions)
feed/hueter-agent/      the package: API, backups, timer, security check, devices
build-packages.sh       builds and signs the package with OpenWrt's own SDK
../web/router-ui        the router's own page, carried inside the package
```

The package is scripts only (ucode and shell), so one file fits every router.

## Try it

You need a router with OpenWrt 25.12, or a virtual one:

```sh
openssl ecparam -name prime256v1 -genkey -noout -out /tmp/test-key.pem
pnpm install && pnpm --filter @huter/router-ui build
router/build-packages.sh /tmp/packages /tmp/test-key.pem
openssl ec -in /tmp/test-key.pem -pubout -out /tmp/packages/hueter.pem

cargo build -p hueter-router
target/debug/hueter-router claim 192.168.1.1 --packages /tmp/packages
target/debug/hueter-router check
```

Every command that changes something shows it first and asks.
`hueter-router --help` lists them.

Once the router is claimed, `https://192.168.1.1/hueter/` manages it from a phone
or any browser at home.

## Blocking known criminal networks

Off until turned on. The router then fetches Spamhaus's
[DROP list](https://www.spamhaus.org/drop/) once a day and blocks traffic from
and to those networks. See [ADR 5](../docs/adr/0005-blocking-bad-addresses.md).

## Tests

```sh
docker run --rm -v "$PWD/router/bundle2uci:/usr/share/ucode/hueter" \
  openwrt/rootfs:x86-64-25.12.7 ucode /usr/share/ucode/hueter/tests/run.uc
cargo build -p hueter-router && sudo tests/router/test.sh
```

The first takes a second. The second starts a virtual router and goes through
everything, including a power cut and a firmware update.
