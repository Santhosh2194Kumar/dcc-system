# dcc-builder 0.2 — the DCC engine (Rust)

One validated engine turns checked calibration data into:

- **`<no>.xml`**: Digital Calibration Certificate, PTB DCC 3.3.0 / D-SI 2.2.1, optionally
  **digitally signed** (XAdES-BES, RSA-SHA256)
- **`<no>.pdf`**: the certificate PDF (PDF/A-3b, "page x of y"), generated from the **same data**,
  with the DCC file **attached inside the PDF** and its SHA-256 printed on it

Input is the **Excel data-entry template** (`template/DCC_Template.xlsx`, v2.0, also inserted by the
Excel add-in) or a TOML job file. Excel is only for data entry; nothing in the certificate comes from
Excel formulas.

```
dcc-builder check  EL-2026-01234.xlsx                       # check only
dcc-builder build  EL-2026-01234.xlsx --pdf                 # UNSIGNED DRAFT xml + pdf
dcc-builder build  EL-2026-01234.xlsx --sign --pdf --key key.pem --cert cert.pem
dcc-builder verify EL-2026-01234.xml                        # tamper check
dcc-builder validate EL-2026-01234.xml --xsd schemas/dcc.xsd  # schema check (xmllint)
```

Options: `--out-dir <dir>`, `-o <file.xml>`, `--html`. Outputs are named after the certificate number.
Password-protected keys: set `DCC_KEY_PASSWORD` (the Mac/Windows signer scripts ask for it).

## Workflow

```
Engineer (Excel, any platform)          Authorised signer (Mac / Windows)
 DCC add-in → New DCC workbook           mac/2 Sign certificates.command
 fill yellow cells → Run checks    ──►   or drag onto windows\sign-dcc.bat
 Prepare for the signer → Save As .xlsx  → <no>.xml (signed DCC) + <no>.pdf (PDF/A-3, DCC attached)
```

## What it refuses (nothing is written)
Invalid or missing data (dates, ISO codes, identification, names), numbers that are not plain decimals
(`1,5`, `inf`), unknown D-SI units (`V`, `\volts`), U ≤ 0, p outside 0–1, **reference standards expired
on the calibration date**, measurements pointing to unknown results, unsupported template versions,
renamed sheets, key not matching the certificate, **expired signing certificate**, wrong key password,
**overwriting an already issued certificate**, and text the PDF font cannot print (e.g. Tamil) when a
PDF is requested.

## Folders
| | |
|---|---|
| `src/` | engine source (`#![forbid(unsafe_code)]`) |
| `template/` | Excel data-entry template v2.0 and the script that builds it (needs `DCC_TEMPLATE_PASSWORD`) |
| `schemas/` | PTB DCC 3.3.0, D-SI 2.2.1 XSD, LGPL-3.0 (compared with ptb.de: `schemas/OFFICIAL-PTB-CHECK.txt`) |
| `fonts/` | Liberation Sans (SIL OFL 1.1), embedded in PDFs |
| `mac/` | install, sign and verify (double-click) |
| `windows/` | build notes and drag-and-drop signing |
| `tests/` | full validation suite: `tests/run-all.sh` |

## Signing keys
RSA keys in PEM (PKCS#8, PKCS#1, or encrypted PKCS#8). From a `.pfx`/`.p12`:
```
openssl pkcs12 -in signer.pfx -nocerts -out key.pem      # keeps it password-protected
openssl pkcs12 -in signer.pfx -clcerts -nokeys -out cert.pem
```
USB-token keys (PKCS#11, e.g. Class 3 DSC tokens) are **not supported** in this version.
