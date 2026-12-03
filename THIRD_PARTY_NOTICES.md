# Third-Party Notices

Third-party components remain governed by their own licenses; the oblik license does not replace or relicense them.

## Direct dependencies

| Component | License | Use |
|---|---|---|
| Tauri (`tauri`, `tauri-build`, `tauri-plugin-dialog`) | Apache-2.0 OR MIT | windows and dialogs |
| `rusqlite` (with bundled SQLite) | MIT; SQLite is public domain | database files |
| `serde`, `serde_json` | MIT OR Apache-2.0 | data serialization |
| `tempfile` (tests only) | MIT OR Apache-2.0 | tests |

## Transitive dependencies

The exact set and versions are recorded in `Cargo.lock`. They are mostly under MIT and/or Apache-2.0, with some under
BSD, Zlib, ISC, Unicode-3.0 and similar permissive licenses. `cssparser`, `cssparser-macros`, `dtoa-short`, `selectors`
and `option-ext` are under MPL-2.0; they are used unmodified.

A complete list with license texts has to be prepared before any release.

**oblik original materials:** Copyright © 2026 Roman Zavada (Роман Завада). All rights reserved.
