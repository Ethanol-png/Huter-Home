# hu-secrets

Finds files that would hurt if someone else got them: wallet seed phrases,
private keys, lists of passwords and scans of identity papers.

- It only reads, and reports the file and the reason, never the content.
- Contents are read only in small text files. Password lists and identity papers
  are recognised by their name, so some are missed.
- Test phrases and keys are put together while the test runs.
