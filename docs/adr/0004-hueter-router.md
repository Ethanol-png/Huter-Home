# 4. Hüter Router is standard OpenWrt with one small package

Hüter could build its own firmware, or add as little as possible to OpenWrt.

**Decision.** Routers run OpenWrt's own, unchanged images. Hüter adds one signed
package of scripts (`hueter-agent`, about 50 KB with its own web page) and talks to it from the PC
through the interface that OpenWrt's own web page uses. LuCI stays where it is.

**What follows.**

- A security update for OpenWrt is one for Hüter Router on the same day.
- Every router OpenWrt supports works. Hüter keeps no list of its own.
- Images are checked against OpenWrt's release key, which is built into
  `hu-router`. No option anywhere replaces that key.
- Removing the package leaves a normal OpenWrt router.
- OpenWrt 25.12 or newer is needed, because older versions use another package
  format.

Smaller choices made along the way:

- Encrypted DNS uses `https-dns-proxy`, not AdGuard Home. It fits on routers with
  little storage. AdGuard Home stays possible for bigger ones.
- The timer that takes a change back runs in the agent itself. There is no second
  service to keep alive.
- The first install over the maker's firmware is guided, not automatic: Hüter
  finds and checks the file, and the person uploads it on the router's own update
  page.
- "Safe search" uses the moderate mode on YouTube. The strict one hides most
  videos and all comments.
