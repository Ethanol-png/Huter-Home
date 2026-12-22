# 1. GPL-3.0-or-later

The repository already had the text of the GNU GPL, version 3. The plan
recommends GPL-3.0-or-later for the app, service, extension and router packages,
so that nobody can ship a closed or adware-bundled copy of Hüter.

**Decision.** Everything is GPL-3.0-or-later unless a crate says otherwise in its
`Cargo.toml`. Small general-purpose crates may be `MIT OR Apache-2.0` so that
other projects can use them. Fonts keep the SIL Open Font License.

**What follows.** `cargo deny` refuses dependencies whose licence doesn't fit.
The maintainer can still change this while they hold all the copyright. After
others contribute, each of them has to agree.
