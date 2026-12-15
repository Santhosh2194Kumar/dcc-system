#!/bin/bash
# Full validation run for dcc-builder. Needs: cargo, xmllint, python3 (lxml, openpyxl, xmlsec, signxml, playwright for the add-in test), openssl.
# Usage: tests/run-all.sh [path-to-addin-folder]
set -u
cd "$(dirname "$0")/.." || exit 1
B=target/release/dcc-builder; X=schemas/dcc.xsd; PASS=0; FAIL=0
step(){ printf '\n=== %s\n' "$1"; }
res(){ if [ "$1" -eq 0 ]; then PASS=$((PASS+1)); echo "RESULT: PASS"; else FAIL=$((FAIL+1)); echo "RESULT: FAIL"; fi; }
step "build"; cargo build --release --locked -q; res $?
step "unit tests"; cargo test --release --locked -q 2>&1 | grep "test result"; res ${PIPESTATUS[0]}
step "clippy (warnings are errors)"; cargo clippy --release --locked -q -- -D warnings; res $?
step "dependency audit (RustSec)"; if command -v cargo-audit >/dev/null; then cargo audit -q; res $?; else echo "cargo-audit not installed: skipped"; fi
step "no unsafe code"; grep -q '#!\[forbid(unsafe_code)\]' src/main.rs; res $?
T=$(mktemp -d)
step "test signing PKI"; ( cd "$T" && printf '[req]\ndistinguished_name=dn\nx509_extensions=v3\nprompt=no\n[dn]\nCN=Test Root CA\n[v3]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign\n' > ca.cnf && openssl req -x509 -newkey rsa:3072 -nodes -keyout ca.key -out ca.pem -days 30 -config ca.cnf 2>/dev/null && openssl req -newkey rsa:3072 -nodes -keyout s.key -out s.csr -subj "/CN=Test Signer" 2>/dev/null && printf 'basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,nonRepudiation\n' > l.cnf && openssl x509 -req -in s.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out s.pem -days 20 -extfile l.cnf 2>/dev/null ); res $?
step "Excel template -> signed DCC + PDF/A, schema, signature (3 verifiers)"
$B build template/DCC_Template.xlsx --sign --key "$T/s.key" --cert "$T/s.pem" --pdf --out-dir "$T/o" && xmllint --noout --nonet --schema $X "$T/o/EL-2026-01234.xml" && $B verify "$T/o/EL-2026-01234.xml" && python3 tests/verify_independent.py "$T/o/EL-2026-01234.xml" "$T/ca.pem"; res $?
step "numbers identical to previous validated output (Excel template vs TOML example)"
$B build examples/dmm.toml -o "$T/toml.xml" 2>/dev/null && python3 tests/compare.py "$T/toml.xml" "$T/o/EL-2026-01234.xml" >/dev/null; res $?
step "re-creation of the existing demo_single.xml (2 kg weight)"
if [ -f tests/demo_single_original.xml ]; then $B build tests/demo_single.toml -o "$T/ds.xml" 2>/dev/null && python3 tests/compare.py tests/demo_single_original.xml "$T/ds.xml" | head -1; res ${PIPESTATUS[0]}; else echo "original not present: skipped"; fi
step "Excel input scenarios (18)"; python3 tests/xlsx_scenarios.py $B template/DCC_Template.xlsx $X "$T/s.key" "$T/s.pem" | tail -1; res ${PIPESTATUS[0]}
step "stress test: 600 generated jobs (schema, canonical XML, signatures)"; python3 tests/fuzz_test.py $B $X 600 "$T/s.key" "$T/s.pem" | tail -14; res ${PIPESTATUS[0]}
if [ $# -ge 1 ] && [ -d "$1" ]; then
  step "Excel add-in end-to-end (simulated Excel)"; python3 tests/addin_e2e_test.py "$1" template/DCC_Template.xlsx "${BAD_XLSX:-tests/bad.xlsx}" $X $B | tail -1; res ${PIPESTATUS[0]}
fi
printf '\n==== %d passed, %d failed\n' $PASS $FAIL
[ $FAIL -eq 0 ]
