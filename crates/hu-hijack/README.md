# hu-hijack

Finds what adware commonly changes to take over a browser:

- extensions that a policy forces into Chrome, Edge, Brave or Firefox;
- a home page, new tab page, start pages or search engine set by a policy;
- a proxy that sends web traffic somewhere else;
- lines in the hosts file that send well-known sites elsewhere, or block Windows
  updates.

The check only reads. A work computer can have these settings for good reasons,
so the words shown to people say so.

Two changes, each made only by a click and both with a way back:

- `hijack.remove-pc` (the service, after Windows asks): browser policies of the
  whole PC and the flagged hosts lines. A PC in a company's domain keeps its
  policies. A flagged hosts line goes as a whole, with every name on it.
- `hijack.turn-off-proxy` (the app): the signed-in user's proxy and proxy script.

Policies for one user can't be changed by an ordinary program, so Hüter only
shows them.
