# Decision: what Hüter Guard may do in the browser

Status: accepted for 0.1. A change here needs a security review. A unit test
compares this table with the manifest.

| Permission | Why it is needed | What we don't do with it |
| --- | --- | --- |
| `http://*/*, https://*/*` | Dangerous sites, trackers, cookie banners and password fields can be on any site. | Page content and addresses never leave the browser. |
| `declarativeNetRequest` | Hands the block lists to the browser, which does the blocking itself. Hüter Guard never sees the requests. | |
| `webNavigation` | Tells us that the browser blocked a page, so we can explain why, and gives us the address to check for copied names. | No history is kept. |
| `storage` | Remembers the switches, your exceptions and, as salted hashes, the sites where you were shown the sign-in hint. | Nothing is synced to an account. |
| `scripting` | Adds the cookie banner script only while its switch is on, runs its packaged helper functions inside a page, and reads the page's text when you open the popup. | Only functions packaged with the extension are run. |
| `activeTab` | Lets the popup show how many trackers were blocked in the tab you opened it on (Edge and Chrome). | |

## Rules we hold ourselves to

- No code from the internet. The extension pages' content security policy only
  allows packaged files, and a test looks for `eval`, remote scripts and
  requests to other hosts.
- No requests of our own at all. Lists ship inside the extension.
- `web_accessible_resources` stays empty, so web pages can't open the block
  page, frame it, or find out that the extension is installed by loading its
  files.
- Requests that change settings are only accepted from the extension's own
  pages, never from a script running in a web page's tab. The one exception
  switches the sign-in hint off, from the hint itself.
- Private windows: sites are never remembered.

## Alternatives we turned down

- **Redirecting blocked pages with a rule** instead of blocking them. The block
  page would have to be reachable by web pages, and it couldn't show the address
  after a redirect.
- **`webRequest`**: would let us see every request. We don't need to.
- **`tabs`** and **`history`**: not needed. The host permission already gives the
  popup the address of the open tab.
- **`nativeMessaging`**, for the link with the Hüter Home app: added when the app
  can answer, as an optional permission that asks first.
