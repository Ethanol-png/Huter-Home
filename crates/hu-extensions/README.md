# hu-extensions

Lists the extensions of Chrome, Edge, Brave and Firefox: name, browser, profile,
whether it is on, and whether it can read and change every website.

- It only reads, and states facts. It never calls an extension safe or risky,
  and nothing here counts in the health score.
- A profile that can't be read is reported as not read, never as empty. If the
  browser's files don't say clearly whether an extension is on, that is "couldn't
  tell".
- Names and manifests are written by whoever made the extension, so they are
  hostile text: files are read up to a size limit, hidden and control characters
  are taken out, and no path from a manifest is followed. The one exception is the
  name of the language folder, which may only be letters, digits, `-` and `_`.
- Chrome, Edge and Brave: only extensions in the profile's `Extensions` folder are
  listed. One loaded from another folder, as developers do, is not.
- Firefox: the parts that come with Firefox are left out.
- Nothing is removed or changed.
