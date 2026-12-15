# Notices

DCC System © 2026 R.C Research Consultant, MIT Licence (see `LICENSE`).
The licence below applies to each third-party component instead.

## Third-party material

| Component | Licence | File |
|---|---|---|
| PTB DCC schema 3.3.0, D-SI schema 2.2.1, QUDT quantity kinds, XMLDSig schema (`engine/schemas/`) | GNU LGPL-3.0, © Physikalisch-Technische Bundesanstalt (PTB) | `engine/schemas/LICENSE-LGPL-3.0.txt` (with `LICENSE-GPL-3.0.txt`) |
| Liberation Sans fonts (`engine/fonts/`) | SIL Open Font License 1.1 | `engine/fonts/LICENSE-Liberation.txt` |
| Rust crates (serde, toml, calamine, krilla, rsa, sha2, x509-cert, …) | MIT / Apache-2.0 (see each crate) | resolved via `engine/Cargo.lock` |

The schema files are identical to the official downloads from www.ptb.de except for the
local `schemaLocation` of their imports (see `engine/schemas/OFFICIAL-PTB-CHECK.txt`).
