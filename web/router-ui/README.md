# The router's own page

A small page that the router serves at `/hueter/`, for a phone or any browser at
home. LuCI, OpenWrt's full interface, stays where it is.

It logs in with the router's main password over the router's own `/ubus`, keeps
it only in memory, and repairs weak spots with the same "apply, then keep" steps
as the app. Its words come from `docs/copy/en/router.toml`.

```sh
pnpm --filter @huter/router-ui build      # also checks that it stays under 300 KB
pnpm --filter @huter/router-ui e2e        # against a pretend router
router/build-packages.sh out key.pem      # puts it into the agent package
```
