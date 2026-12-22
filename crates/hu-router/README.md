# hu-router

The PC side of Hüter Router: finds and checks OpenWrt firmware, sets up a fresh
router, changes its settings with a way back, and lists ports that any router has
opened through UPnP. `apps/router-cli` is the command-line tool on top of it.

- [`docs/formats/router-bundle.md`](../../docs/formats/router-bundle.md): the
  settings file
- [`docs/formats/router-agent-api.md`](../../docs/formats/router-agent-api.md): what
  the agent on the router offers

## Firmware

A wrong image can break a router for good, so the types only allow one order:

1. `Release::verified`: the list of files is signed by OpenWrt's release key,
   which is built in, and is for the version and chip family that was asked for.
2. `Release::build_for`: exactly one build is for this board. Two candidates are
   an error, never a guess.
3. `VerifiedImage::check`: size and checksum match the signed list, and the image
   itself names this board.
4. `FlashPlan::confirm`: the person types the model and hardware version from the
   label under the router.
5. `ConfirmedFlash::run`: the router is still the same one, a backup is on this
   PC, the file arrived whole, and the router's own check agrees. Then it writes.

Up to the last step the router is as it was. An older version is refused unless
the person asked to go back.

## Rules

- Only addresses inside a home are contacted.
- The router's certificate is remembered at first contact, and a different one is
  refused.
- A wrong password is tried once.
- Text from routers and devices is data. It is cut to a sane length and never run.
- Nothing is closed or changed on other routers before the way back is saved.

## Tests

`cargo test -p hu-router` needs no router. `sudo tests/router/test.sh` runs
everything against a real OpenWrt in QEMU.

Not tested yet: any physical router, Wi-Fi settings on real radios, WireGuard on
the router, and a real FRITZ!Box (the test uses a stand-in).
