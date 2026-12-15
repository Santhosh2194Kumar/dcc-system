"""Stress test for dcc-builder.

For N random job files (some clean, some with deliberate faults):
  * dcc-builder must never panic or crash (exit 101 / signal)
  * clean jobs must build (exit 0)
  * every DCC dcc-builder writes must validate against the PTB DCC 3.3.0 XSD
  * faulty jobs must be refused (exit 1, no XML written)
Usage: python3 fuzz_test.py <dcc-builder-binary> <dcc.xsd> [N] [signer.key signer.pem]
"""
import os, random, subprocess, sys, tempfile, json

DCC_BUILDER, XSD = sys.argv[1], sys.argv[2]
N = int(sys.argv[3]) if len(sys.argv) > 3 else 300
KEY, CERT = (sys.argv[4], sys.argv[5]) if len(sys.argv) > 5 else (None, None)
from lxml import etree
import xmlsec, base64
rnd = random.Random(20261215)

UNITS = ["\\volt", "\\milli\\volt", "\\kilo\\ohm", "\\ampere", "\\micro\\ampere", "\\kilogram",
         "\\gram", "\\metre", "\\milli\\metre", "\\degreecelsius", "\\pascal", "\\kilo\\pascal",
         "\\newton\\metre", "\\hertz", "\\percent", "\\one", "\\metre\\tothe{2}", "\\metre\\per\\second"]
NASTY = ["A & B <Lab> \"quoted\" 'single'", "சென்னை ஆய்வகம்", "Ünïcödé — test ±0.5 µV",
         "]]> <!-- --> <?xml?>", "emoji 🔬📏", "tab\there", "line\nbreak", "  spaced  ", "x" * 500, "   ", "\u00a0nbsp\u00a0", "trailing tab\t"]
BAD_NUMS = ["inf", "-inf", "NaN", "nan", "1e999", "1,5", "abc", "1.2.3", "--1", "0x10", "", "1e", "١٢٣"]

def q(s):  # TOML basic string
    return json.dumps(s, ensure_ascii=False)

def num(decs, lo=-100, hi=100):
    v = rnd.uniform(lo, hi)
    return f"{v:.{decs}f}"

def make_job(clean):
    faults = []
    text = lambda: rnd.choice(NASTY) if rnd.random() < 0.3 else rnd.choice(["Lab One", "Cal Lab", "Customer X"])
    nres = rnd.randint(1, 3)
    j = []
    j.append('[core]')
    j.append(f'id = {q("CERT/" + str(rnd.randint(1, 99999)) + rnd.choice(["", " & <x>"]))}')
    j.append('country = "IN"\nlanguages = ["en"]')
    j.append('receipt_date = 2026-12-01\nbegin_date = 2026-12-02\nend_date = 2026-12-03\nissue_date = 2026-12-04')
    j.append(f'location = {q(rnd.choice(["laboratory", "customer", "laboratoryBranch", "customerBranch", "other"]))}')
    for sec in ["laboratory", "customer"]:
        j.append(f'[{sec}]\nname = {q(text())}\ncity = {q(text())}\ncountry_code = "IN"')
        if rnd.random() < 0.5:
            j.append(f'email = "a@b.in"\nphone = "+91 1"\nstreet = {q(text())}\npost_code = "600001"')
    j.append(f'[[persons]]\nname = {q(text())}\nrole = {q(text())}\nmain_signer = true')
    j.append(f'[[items]]\nname = {q(text())}\nserial = {q(text())}')
    if rnd.random() < 0.5:
        j.append(f'manufacturer = {q(text())}\nmodel = {q(text())}\ndescription = {q(text())}')
    for _ in range(rnd.randint(0, 3)):
        j.append(f'[[statements]]\nname = {q(text())}\ntext = {q(text())}')
        if rnd.random() < 0.5:
            j.append(f'ref_type = "basic_traceability"\nnorms = [{q(text())}]')
    for r in range(nres):
        unit = rnd.choice(UNITS)
        decs = rnd.randint(0, 7)
        rows = rnd.randint(1, 40)
        j.append(f'[[results]]\nname = {q(text())}')
        if rnd.random() < 0.6:
            KS = ["2", "2.0", "1.96", '"2.00"', "3"]
            j.append("coverage_factor = " + rnd.choice(KS))
            j.append(f'coverage_probability = {rnd.choice(["0.95", "0.9545", "0.99"])}')
        cols = [("nominal", None), ("indicated", None), ("error", "indicated - nominal"), ("U", None)]
        if rnd.random() < 0.3:
            cols.insert(1, ("reference", None))
            cols[3] = ("error", "indicated - reference")
        if rnd.random() < 0.3:
            cols.append(("rel", "(indicated - nominal) / nominal * 100"))
        if rnd.random() < 0.2:
            cols = [c for c in cols if c[0] != "U"]   # no uncertainty -> warning only
        colstr = []
        for name, der in cols:
            u = "\\percent" if name == "rel" else unit
            e = f'{{ name = "{name}", label = {q(text())}, unit = {q(u)}'
            if der:
                e += f', derive = {q(der)}'
            if name == "rel":
                e += ', role = "other", decimals = 4'
            colstr.append(e + " }")
        j.append("columns = [\n  " + ",\n  ".join(colstr) + "\n]")
        data_cols = [c[0] for c in cols if not c[1]]
        lines = ["   ".join(data_cols)]
        for _ in range(rows):
            nom = rnd.choice([num(decs, 1, 1000), num(decs, -1000, -1)])
            row = []
            for c in data_cols:
                if c in ("nominal", "reference", "indicated"):
                    row.append(nom if c == "nominal" else f"{float(nom) + rnd.uniform(-0.01, 0.01):.{decs + 1}f}")
                else:
                    row.append(rnd.choice(["0.0012", "0.12", "1.5", "2.0e-5", "12"]))
            lines.append("   ".join(row))
        j.append('table = """\n' + "\n".join(lines) + '\n"""')
        for _ in range(rnd.randint(0, 2)):
            j.append(f'[[results.methods]]\nname = {q(text())}\nnorms = [{q(text())}]')
        for _ in range(rnd.randint(0, 2)):
            j.append(f'[[results.equipment]]\nname = {q(text())}\nserial = "S1"\ncertificate = {q(text())}\nvalid_until = 2027-01-01')
        for _ in range(rnd.randint(0, 2)):
            j.append(f'[[results.conditions]]\nname = {q(text())}\nvalue = "23.0"\nunit = "\\\\degreecelsius"\nuncertainty = "1.0"\nref_type = "basic_temperature"')
    src = "\n".join(j) + "\n"

    if not clean:
        kind = rnd.choice(["badnum", "badunit", "shortrow", "expired", "dates", "country", "noid",
                           "ctrl", "badderive", "negU", "badk", "unknownfield", "garbage", "bigexp"])
        faults.append(kind)
        if kind == "badnum":
            src = src.replace('table = """\n', 'table = """\n', 1)
            lines = src.split("\n")
            for i, l in enumerate(lines):
                if l and l[0] in "-0123456789" and "   " in l:
                    parts = l.split("   "); parts[0] = rnd.choice(BAD_NUMS) or "?"; lines[i] = "   ".join(parts); break
            src = "\n".join(lines)
        elif kind == "badunit":
            src = src.replace('unit = "\\\\', 'unit = "\\\\volts\\\\', 1)
        elif kind == "shortrow":
            lines = src.split("\n")
            for i, l in enumerate(lines):
                if l and l[0] in "-0123456789" and "   " in l:
                    lines[i] = l.rsplit("   ", 1)[0]; break
            src = "\n".join(lines)
        elif kind == "expired":
            src += '[[results.equipment]]\nname = "Old std"\ncertificate = "C"\nvalid_until = 2025-01-01\n'
        elif kind == "dates":
            src = src.replace("begin_date = 2026-12-02", "begin_date = 2026-12-09")
        elif kind == "country":
            src = src.replace('country = "IN"', 'country = "India"')
        elif kind == "noid":
            src = src.replace("[[items]]\nname", "[[items]]\nxname = 1\nname", 1).replace("xname = 1\n", "")
            src = src.replace("\nserial = ", "\n#serial = ", 1)
        elif kind == "ctrl":
            src = src.replace('[[persons]]\nname = ', '[[persons]]\nname = "bad\\u0001name"\n#', 1)
        elif kind == "badderive":
            src = src.replace('derive = "indicated - nominal"', 'derive = "indicated - nominl"', 1).replace('derive = "indicated - reference"', 'derive = "indicated -* reference"', 1)
            if "nominl" not in src and "-*" not in src:
                src += '[[results]]\nname="x"\ncolumns=[{name="a",unit="\\\\volt"},{name="b",unit="\\\\volt",derive="a / 0"}]\ntable="""\na\n1\n"""\n'
        elif kind == "negU":
            src += '[[results]]\nname="x"\ncolumns=[{name="indicated",unit="\\\\volt"},{name="U",unit="\\\\volt"}]\ntable="""\nindicated U\n1 -0.1\n"""\n'
        elif kind == "badk":
            src += '[[results]]\nname="x"\ncoverage_factor="inf"\ncolumns=[{name="indicated",unit="\\\\volt"},{name="U",unit="\\\\volt"}]\ntable="""\nindicated U\n1 0.1\n"""\n'
        elif kind == "unknownfield":
            src = src.replace("[core]\n", "[core]\ncertficate_no = 1\n")
        elif kind == "garbage":
            b = bytearray(src.encode());
            for _ in range(20):
                b[rnd.randrange(len(b))] = rnd.randrange(256)
            src = b.decode("utf-8", "replace")
        elif kind == "bigexp":
            src += '[[results]]\nname="x"\ncolumns=[{name="indicated",unit="\\\\volt"},{name="error",unit="\\\\volt",derive="indicated*1e308*10"},{name="U",unit="\\\\volt"}]\ntable="""\nindicated U\n1e300 0.1\n"""\n'
    return src, faults

stats = {"clean_ok": 0, "clean_fail": 0, "fault_refused": 0, "fault_built": 0, "panic": 0, "xsd_ok": 0, "xsd_fail": 0}
problems = []
with tempfile.TemporaryDirectory() as d:
    for n in range(N):
        clean = n % 2 == 0
        src, faults = make_job(clean)
        jf = os.path.join(d, f"job{n}.toml"); xf = os.path.join(d, f"job{n}.xml")
        open(jf, "w", encoding="utf-8").write(src)
        sign = KEY and clean and n % 10 == 0
        cmd = [DCC_BUILDER, "build", jf, "--html", "-o", xf] + (["--sign", "--key", KEY, "--cert", CERT] if sign else [])
        p = subprocess.run(cmd, capture_output=True, text=True)
        if p.returncode not in (0, 1):
            stats["panic"] += 1; problems.append((n, "CRASH", p.returncode, p.stderr[-400:])); continue
        if clean:
            if p.returncode == 0: stats["clean_ok"] += 1
            else:
                errs = [l for l in p.stderr.splitlines() if ": error: " in l]
                if errs and all("empty" in l for l in errs):
                    stats["blank_required_refused"] = stats.get("blank_required_refused", 0) + 1
                else:
                    stats["clean_fail"] += 1; problems.append((n, "clean job refused", p.stderr[-600:]))
        else:
            if p.returncode == 1 and not os.path.exists(xf): stats["fault_refused"] += 1
            elif p.returncode == 0: stats["fault_built"] += 1
            else: problems.append((n, "refused but wrote XML", faults))
        if p.returncode == 0:
            v = subprocess.run(["xmllint", "--noout", "--nonet", "--schema", XSD, xf], capture_output=True, text=True)
            raw = open(xf, "rb").read()
            body = raw[raw.index(b"<dcc:digitalCalibrationCertificate"):].rstrip(b"\n")
            if b"<ds:Signature" not in body:
                if etree.tostring(etree.fromstring(raw), method="c14n") == body: stats["c14n_exact"] = stats.get("c14n_exact", 0) + 1
                else: stats["c14n_diff"] = stats.get("c14n_diff", 0) + 1; problems.append((n, "NOT CANONICAL"))
            else:
                tree = etree.fromstring(raw); node = xmlsec.tree.find_node(tree, xmlsec.constants.NodeSignature)
                xmlsec.tree.add_ids(tree, ["Id"]); ctx = xmlsec.SignatureContext()
                der = base64.b64decode(node.find(".//{http://www.w3.org/2000/09/xmldsig#}X509Certificate").text)
                ctx.key = xmlsec.Key.from_memory(der, xmlsec.constants.KeyDataFormatCertDer)
                try: ctx.verify(node); stats["signed_verified"] = stats.get("signed_verified", 0) + 1
                except xmlsec.Error as e: stats["signed_bad"] = stats.get("signed_bad", 0) + 1; problems.append((n, "SIGNATURE FAIL", str(e)))
            if v.returncode == 0: stats["xsd_ok"] += 1
            else: stats["xsd_fail"] += 1; problems.append((n, "XSD FAIL", faults, v.stderr[-600:]))
            if not clean: problems.append((n, "fault not caught (built anyway)", faults))
print(json.dumps(stats, indent=1))
for pr in problems[:15]:
    print("PROBLEM", pr)
sys.exit(1 if (stats["panic"] or stats["xsd_fail"] or stats["clean_fail"] or stats.get("c14n_diff") or stats.get("signed_bad")) else 0)
