# hu-core

The types every other crate shares: `Finding`, `Fix`, `UndoRecord`, the health
score (`Overview`) and the plain-words text (`Catalog`).

- It does no I/O and never depends on another Hüter crate.
- `Status::Unknown` never counts as good.
- The TypeScript types in `web/desktop-ui/src/lib/bindings` and the schemas in
  `docs/formats` are made from these types. After a change, run
  `UPDATE_SCHEMAS=1 cargo test -p hu-core --features bindings`.

Test it with `cargo test -p hu-core`.
