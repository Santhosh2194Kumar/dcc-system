# DCC System — Digital Calibration Certificates from Excel, built by a Rust engine

Issue calibration certificates as a **signed Digital Calibration Certificate** (PTB DCC 3.3.0 XML,
D-SI 2.2.1, XAdES-BES signature) and a **PDF/A-3 certificate** generated from the same data,
with the DCC file attached inside the PDF.

```
Engineers: Excel (Windows / Mac / web)        Authorised signer: Mac or Windows
  DCC Generator add-in                           dcc-builder (Rust engine)
  New DCC workbook → fill → Run checks     ──►   checks everything again
  Prepare for signer → Save As <no>.xlsx         signs  → <no>.xml  (DCC, XAdES-BES)
                                                 prints → <no>.pdf  (PDF/A-3, DCC attached)
```

| Folder | What | Start with |
|---|---|---|
| [`engine/`](engine) | `dcc-builder`: reads the Excel template, checks, writes and signs the DCC, writes the PDF | [`engine/README.md`](engine/README.md) |
| [`addin/`](addin) | Office add-in (Windows, Mac, Excel on the web): template, checks, hand-over | [`addin/INSTALL.md`](addin/INSTALL.md) |
| [`examples/`](examples) | Template, and a DCC + PDF signed with a **TEST** certificate (not a real signature) | — |

## Quick start (engine)
```bash
cd engine
cargo build --release --locked
./target/release/dcc-builder build template/DCC_Template.xlsx --pdf      # unsigned draft
./target/release/dcc-builder build my.xlsx --sign --pdf --key key.pem --cert cert.pem
./target/release/dcc-builder verify EL-2026-01234.xml
tests/run-all.sh ../addin        # full test suite
```
Mac users: double-click scripts in `engine/mac/` and `addin/`.

## Design rules
- **One engine.** Excel is data entry only; every certificate value comes from `dcc-builder`.
- **Refuse rather than guess.** Invalid numbers or units, expired reference standards, expired or
  mismatched signing certificates, and re-issuing an existing certificate number all stop the
  build, and nothing is written.
- **Exact digits.** Measured values are kept as typed (`1.00000` stays `1.00000`).
- **No `unsafe` code** (`#![forbid(unsafe_code)]`); dependencies audited with `cargo audit`.

## Status
Version 0.2.0 (engine), template 2.0, add-in 1.0.1. Laboratories using this must validate it
under their own quality system (ISO/IEC 17025 7.11) before issuing certificates.
Keys on USB tokens (PKCS#11) are not supported yet.

## Licence
© 2026 R.C Research Consultant. Released under the [MIT Licence](LICENSE).
Bundled third-party material keeps its own licence (PTB schemas: LGPL-3.0; fonts: OFL 1.1): see [`NOTICE.md`](NOTICE.md).
