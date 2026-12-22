# hu-defender

Switches on what Microsoft Defender can do but Windows leaves off: blocking of
unwanted apps, network protection, the ransomware shield, and rules against what
attacks have in common.

- **It only adds protection.** There is no action that switches one off, weakens
  one, or tells Defender to skip a file when it scans. A test checks that.
- Undo puts back what was there before, after Windows has asked an administrator.
  The antivirus itself is the exception: once it is on, Hüter has no way to switch
  it off, not even to undo.
- If another antivirus is in use, nothing is changed.
- `AllowApp` lets one program save in folders that the ransomware shield guards.
  It takes the full path of one program, never a folder or a pattern.
- Rule ids are from Microsoft's "Attack surface reduction rules reference". Rules
  that only make sense in a company are left out.

`tests/this_pc.rs` changes the real Defender and puts it back. CI runs it on a
throwaway Windows machine.
