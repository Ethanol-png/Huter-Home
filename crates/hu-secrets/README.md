# hu-secrets

Finds files that would hurt if someone else got them: wallet seed phrases,
private keys, lists of passwords, scans of identity papers and tax papers. It
says whether each is inside a OneDrive or Dropbox folder, and whether Windows
encrypts its drive.

- It only reads, and reports the file and the reason, never the content.
- Contents are read only in small text files. Password lists, identity papers and
  tax papers are recognised by their name, so some are missed. Tax papers only
  by names that can hardly mean anything else.
- Files that are only in the cloud are never opened.
- OneDrive's folders are read from the user's registry entries, Dropbox's from its
  `info.json`. Google Drive documents nothing to read, so it isn't recognised.
  "Not in a cloud folder" means none that Hüter knows.
- Test phrases and keys are put together while the test runs.
