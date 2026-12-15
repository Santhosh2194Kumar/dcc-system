# Building dcc-builder.exe on Windows (IT, once per version)

1. Install the Rust toolchain: https://rustup.rs → `rustup-init.exe` → default options.
   It installs the Microsoft C++ Build Tools if they are missing (accept).
2. Open *Developer PowerShell* or a normal Command Prompt in this project folder and run:
   ```
   cargo build --release --locked
   ```
3. Copy `target\release\dcc-builder.exe` next to `windows\sign-dcc.bat`, e.g. into
   `C:\Program Files\DCC Builder\` (read-only for users = controlled software location).
4. Self-test: `dcc-builder.exe build template\DCC_Template.xlsx --pdf --out-dir %TEMP%\dcc-test`
   must create `EL-2026-01234.xml` and `.pdf` (marked UNSIGNED DRAFT).
5. Record the SHA-256 of the installed exe in the validation record:
   `certutil -hashfile "C:\Program Files\DCC Builder\dcc-builder.exe" SHA256`
