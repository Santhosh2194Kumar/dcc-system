"""Engine tests on edited copies of the Excel template (engine reads input cells directly).
Usage: python3 xlsx_scenarios.py <dcc-builder> <DCC_Template.xlsx> <dcc.xsd> <signer.key> <signer.pem>"""
import os, shutil, subprocess, sys, tempfile, datetime as dt
from openpyxl import load_workbook

ENGINE, TPL, XSD, KEY, CERT = sys.argv[1:6]
T = tempfile.mkdtemp()

def case(name, edits, expect, contains=None, sign=False, pdf=True):
    f = os.path.join(T, name.replace(" ", "_")[:40] + ".xlsx")
    shutil.copy(TPL, f)
    wb = load_workbook(f)
    for ref, v in edits.items():
        if ref == "rename":
            wb[v[0]].title = v[1]
        else:
            sh, c = ref.split("!"); wb[sh][c] = v
    wb.save(f)
    out = os.path.join(T, "out_" + os.path.basename(f)[:-5])
    cmd = [ENGINE, "build", f, "--out-dir", out] + (["--pdf"] if pdf else []) + (["--sign", "--key", KEY, "--cert", CERT] if sign else [])
    r = subprocess.run(cmd, capture_output=True, text=True)
    built = r.returncode == 0
    ok = built == (expect == "build")
    extra = ""
    if built:
        x = os.path.join(out, "EL-2026-01234.xml")
        v = subprocess.run(["xmllint", "--noout", "--nonet", "--schema", XSD, x], capture_output=True, text=True)
        ok &= v.returncode == 0
        extra = "xsd ok" if v.returncode == 0 else "XSD FAIL"
        if sign:
            vr = subprocess.run([ENGINE, "verify", x], capture_output=True, text=True)
            ok &= vr.returncode == 0; extra += ", signature valid" if vr.returncode == 0 else ", SIGNATURE FAIL"
    if contains:
        ok &= contains in r.stderr
    if not built:
        ok &= not os.path.exists(out) or not os.listdir(out)   # refused => nothing written
    msg = next((l.split(": ", 2)[-1] for l in r.stderr.splitlines() if " error: " in l or " warning: " in l), "")
    print(f"{'PASS' if ok else 'FAIL'}  {name:52} {'built' if built else 'refused'}  {extra}  {msg[:90]}")
    return ok

R = []
R.append(case("unchanged template", {}, "build"))
R.append(case("unchanged template, signed + PDF", {}, "build", sign=True))
R.append(case("special characters, signed + PDF",
              {"Certificate!B13": 'A & B <Lab> "Q" \'S\' µΩ±°', "Persons!A4": "  spaced  ", "Statements!B4": "x ]]> <!-- --> & 5 % < 10"}, "build", sign=True))
R.append(case("Tamil text, signed XML only",
              {"Certificate!B13": "சென்னை ஆய்வகம்"}, "build", sign=True, pdf=False))
R.append(case("Tamil text with PDF: refused, nothing written",
              {"Certificate!B13": "சென்னை ஆய்வகம்"}, "refuse", "cannot print", sign=True))
R.append(case("comma decimal 1,00001", {"Measurements!C5": "1,00001"}, "refuse", "not a decimal number"))
R.append(case("unit typed as V", {"Results!D4": "V"}, "refuse", "D-SI"))
R.append(case("misspelt unit \\volts", {"Results!D4": "\\volts"}, "refuse", "unknown D-SI component"))
R.append(case("U = 0", {"Measurements!D6": "0"}, "refuse", "must be > 0"))
R.append(case("expired reference standard", {"Equipment!F4": dt.date(2026, 11, 30)}, "refuse", "expired"))
R.append(case("value typed as number (digits may be lost)", {"Measurements!B5": 1.0}, "build", "stored as a number"))
R.append(case("no serial, no customer ID", {"Certificate!B38": None, "Certificate!B39": None}, "refuse", "serial"))
R.append(case("row refers to unknown result", {"Measurements!A12": "AC voltage", "Measurements!B12": "1", "Measurements!C12": "1.001", "Measurements!D12": "0.001"}, "refuse", "not on the Results sheet"))
R.append(case("end date before start date", {"Certificate!B9": dt.date(2026, 12, 9)}, "refuse", "after end_date"))
R.append(case("unknown template version", {"ReadMe!A3": "Template version: 9.0"}, "refuse", "not supported"))
R.append(case("sheet renamed", {"rename": ("Results", "Results old")}, "refuse", "not found"))
R.append(case("country written out", {"Certificate!B5": "India"}, "refuse", "ISO 3166"))
R.append(case("p = 95", {"Results!F4": "95"}, "refuse", "between 0 and 1"))
print(f"\n{sum(R)}/{len(R)} passed")
sys.exit(0 if all(R) else 1)
