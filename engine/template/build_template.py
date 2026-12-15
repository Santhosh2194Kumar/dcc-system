"""Builds the DCC data-entry template (v2) for dcc-builder.
DCC data-entry template v2: inputs + checks only; dcc-builder produces the certificate."""
from openpyxl import Workbook
from openpyxl.styles import Font, PatternFill, Alignment, Border, Side, Protection
from openpyxl.worksheet.formula import ArrayFormula
from openpyxl.worksheet.datavalidation import DataValidation
from openpyxl.comments import Comment
import datetime as dt

import sys
OUT = sys.argv[1] if len(sys.argv) > 1 else "DCC_Template.xlsx"
TEMPLATE_VERSION = "2.0"
import os
PROTECT_PW = os.environ.get("DCC_TEMPLATE_PASSWORD")
if not PROTECT_PW:
    sys.exit("Set DCC_TEMPLATE_PASSWORD (sheet-protection password, kept by the quality manager) before building the template.")
F = "Arial"
INPUT = PatternFill("solid", fgColor="FFF2CC")      # yellow = type here
CALC = PatternFill("solid", fgColor="EDEDED")       # grey = formula, do not edit
HEAD = PatternFill("solid", fgColor="1B2A4A")
thin = Side(style="thin", color="BFBFBF")
BOX = Border(left=thin, right=thin, top=thin, bottom=thin)

wb = Workbook()

def s(t):                       # Excel string literal
    return '"' + t.replace('"', '""') + '"'

def esc(ref):                   # XML-escape + trim + strip control chars
    return ('SUBSTITUTE(SUBSTITUTE(SUBSTITUTE(SUBSTITUTE(SUBSTITUTE(TRIM(CLEAN({r})),"&","&amp;"),'
            '"<","&lt;"),">","&gt;"),"""","&quot;"),"\'","&apos;")').format(r=ref)

def isodate(ref):
    return f'IF({ref}="","",YEAR({ref})&"-"&TEXT(MONTH({ref}),"00")&"-"&TEXT(DAY({ref}),"00"))'

def title(ws, text, sub):
    ws["A1"] = text
    ws["A1"].font = Font(name=F, size=14, bold=True, color="1B2A4A")
    ws["A2"] = sub
    ws["A2"].font = Font(name=F, size=9, italic=True, color="666666")

def header(ws, row, names, widths=None):
    for i, n in enumerate(names, 1):
        c = ws.cell(row=row, column=i, value=n)
        c.font = Font(name=F, bold=True, color="FFFFFF")
        c.fill = HEAD
        c.alignment = Alignment(vertical="center", wrap_text=True)
        c.border = BOX
    if widths:
        for i, w in enumerate(widths, 1):
            ws.column_dimensions[chr(64 + i) if i <= 26 else "A" + chr(64 + i - 26)].width = w

def style(c, kind, fmt=None):
    c.font = Font(name=F, color="0000FF" if kind == "in" else "000000")
    c.fill = INPUT if kind == "in" else CALC
    c.border = BOX
    if fmt:
        c.number_format = fmt

# ------------------------------------------------------------------ ReadMe
rd = wb.active
rd.title = "ReadMe"
title(rd, "DCC data-entry template — Digital Calibration Certificate (PTB DCC 3.3.0)",
      "Data entry only. The certificate (signed XML + PDF) is produced by dcc-builder, the validated engine.")
rd["A3"] = f"Template version: {TEMPLATE_VERSION}"
rd["A3"].font = Font(name=F, size=9, bold=True, color="1B2A4A")
readme = [
    ("How to use", True),
    ("1. Fill the YELLOW cells on: Certificate, Persons, Statements, Equipment, Results, Measurements.", False),
    ("   Grey cells are formulas and are locked. The example values show the expected format; overwrite them.", False),
    ("2. Open the Checks sheet (or the DCC Generator add-in → Run checks). Every line must say OK.", False),
    ("3. Save the workbook as  <certificate number>.xlsx  and hand it to the authorised signer.", False),
    ("4. The signer runs:  dcc-builder build <file>.xlsx --sign --pdf", False),
    ("   This re-checks everything, then writes the signed DCC (.xml) and the certificate PDF from the same data.", False),
    ("", False),
    ("Rules that keep the certificate valid", True),
    ("• Measured values (Measurements B:D) and condition values are TEXT cells, so the digits you type are the digits", False),
    ("  in the certificate (1.00000 stays 1.00000). Use a decimal point, no commas, no units, no spaces.", False),
    ("• Error = indicated − nominal is shown for information; dcc-builder recalculates it the same way.", False),
    ("• Units must be D-SI: \\volt  \\milli\\volt  \\kilo\\ohm  \\ampere  \\degreecelsius  \\percent  \\kilogram  \\one", False),
    ("• Each row of Results is one measurement result (e.g. one range). Measurements rows pick the result by name.", False),
    ("• Equipment and environmental conditions apply to every result.", False),
    ("", False),
    ("Document control", True),
    ("Do not change sheet names, labels in column A of Certificate, or column order: dcc-builder reads them.", False),
    ("Sheets are protected against accidental edits of formulas (Review → Unprotect Sheet is reserved for the quality manager).", False),
]
for i, (t, b) in enumerate(readme, 4):
    rd.cell(row=i, column=1, value=t).font = Font(name=F, bold=b, size=11 if b else 10, color="1B2A4A" if b else "000000")
rd.column_dimensions["A"].width = 125
leg = 4 + len(readme) + 1
rd.cell(row=leg, column=1, value="Legend").font = Font(name=F, bold=True)
c = rd.cell(row=leg + 1, column=1, value="Yellow, blue text = your input"); style(c, "in")
c = rd.cell(row=leg + 2, column=1, value="Grey = formula (do not edit)"); style(c, "calc")

# ------------------------------------------------------------------ Certificate
ce = wb.create_sheet("Certificate")
title(ce, "Certificate data", "Column B = your input. Column C = XML-ready text (formula).")
header(ce, 3, ["Field", "Value", "XML text (formula)", "Notes"], [34, 46, 46, 52])
fields = [
    ("Certificate number", "id", "EL/2026/01234", "t", "Unique identifier of this certificate"),
    ("Country (ISO 3166-1)", "country", "IN", "t", "Two capital letters, e.g. IN"),
    ("Language (ISO 639-1)", "lang", "en", "t", "Two small letters, e.g. en"),
    ("Date of receipt", "receipt", dt.date(2026, 12, 8), "d", "Optional"),
    ("Calibration start date", "begin", dt.date(2026, 12, 10), "d", ""),
    ("Calibration end date", "end", dt.date(2026, 12, 11), "d", ""),
    ("Date of issue", "issue", dt.date(2026, 12, 15), "d", "Optional; checked ≥ end date"),
    ("Place of calibration", "loc", "laboratory", "t", "laboratory | customer | laboratoryBranch | customerBranch | other"),
    ("LABORATORY", None, None, None, None),
    ("Laboratory name", "lab_name", "Example Calibration Laboratory", "t", ""),
    ("Accreditation code", "lab_code", "CC-0000", "t", "Optional"),
    ("Email", "lab_email", "calibration@example.in", "t", "Optional"),
    ("Phone", "lab_phone", "+91 44 0000 0000", "t", "Optional"),
    ("Street", "lab_street", "Industrial Estate Road", "t", ""),
    ("Street number", "lab_no", "12", "t", ""),
    ("Post code", "lab_pc", "600032", "t", ""),
    ("City", "lab_city", "Chennai", "t", "Required"),
    ("State", "lab_state", "Tamil Nadu", "t", ""),
    ("Country code", "lab_cc", "IN", "t", ""),
    ("CUSTOMER", None, None, None, None),
    ("Customer name", "cu_name", "Example Customer Pvt Ltd", "t", ""),
    ("Email", "cu_email", "", "t", "Optional"),
    ("Phone", "cu_phone", "", "t", "Optional"),
    ("Street", "cu_street", "SIPCOT Phase II", "t", ""),
    ("Street number", "cu_no", "", "t", ""),
    ("Post code", "cu_pc", "635109", "t", ""),
    ("City", "cu_city", "Hosur", "t", "Required"),
    ("State", "cu_state", "", "t", ""),
    ("Country code", "cu_cc", "IN", "t", ""),
    ("ITEM CALIBRATED", None, None, None, None),
    ("Item name", "it_name", "Digital Multimeter", "t", ""),
    ("Description", "it_desc", "6½-digit bench multimeter", "t", "Optional"),
    ("Manufacturer", "it_make", "Fluke", "t", "Optional"),
    ("Model", "it_model", "8846A", "t", "Optional"),
    ("Serial number", "it_sn", "3456789", "t", "Serial number or customer ID required"),
    ("Customer ID", "it_cid", "QA-DMM-07", "t", ""),
    ("ENVIRONMENTAL CONDITIONS", None, None, None, None),
    ("Ambient temperature (°C)", "t_val", "23.0", "n", "Text: digits kept as typed. Leave blank to omit"),
    ("Temperature expanded uncertainty (°C)", "t_u", "1.0", "n", "Optional"),
    ("Relative humidity (%)", "h_val", "50", "n", "Leave blank to omit"),
    ("Humidity expanded uncertainty (%)", "h_u", "10", "n", "Optional"),
    ("Coverage factor k for conditions", "c_k", "2", "n", ""),
    ("Coverage probability p for conditions", "c_p", "0.95", "n", "Between 0 and 1"),
]
R = {}
row = 4
for label, key, val, kind, note in fields:
    a = ce.cell(row=row, column=1, value=label)
    if key is None:
        a.font = Font(name=F, bold=True, color="1B2A4A")
        row += 1
        continue
    a.font = Font(name=F); a.border = BOX
    b = ce.cell(row=row, column=2, value=val)
    style(b, "in", "yyyy-mm-dd" if kind == "d" else ("@" if kind in ("t", "n") else "General"))
    cref = f"B{row}"
    if kind == "d":
        f = "=" + isodate(cref)
    elif kind == "k":
        f = f'=IF({cref}="","",{cref}&"")'
    else:
        f = "=" + esc(cref)
    c = ce.cell(row=row, column=3, value=f); style(c, "calc")
    ce.cell(row=row, column=4, value=note).font = Font(name=F, size=9, color="666666")
    R[key] = row
    row += 1
ce.freeze_panes = "B4"
dv = DataValidation(type="list", formula1='"laboratory,customer,laboratoryBranch,customerBranch,other"', allow_blank=False)
ce.add_data_validation(dv); dv.add(f"B{R['loc']}")
C = lambda k: f"Certificate!$C${R[k]}"
B = lambda k: f"Certificate!$B${R[k]}"
LANG = C("lang")

# ------------------------------------------------------------------ Persons
pe = wb.create_sheet("Persons")
title(pe, "Responsible persons", "Exactly one main signer. Up to 3 persons.")
header(pe, 3, ["Name", "Role", "Main signer (Yes/No)", "", "XML name", "XML role"], [30, 30, 20, 3, 30, 30])
persons = [("A. Engineer", "Calibration Engineer", "No"), ("B. Manager", "Technical Manager", "Yes"), ("", "", "")]
P_ROWS = list(range(4, 7))
for r, (n, ro, m) in zip(P_ROWS, persons):
    for col, v in ((1, n), (2, ro), (3, m)):
        style(pe.cell(row=r, column=col, value=v or None), "in", "@")
    style(pe.cell(row=r, column=5, value="=" + esc(f"A{r}")), "calc")
    style(pe.cell(row=r, column=6, value="=" + esc(f"B{r}")), "calc")
dv = DataValidation(type="list", formula1='"Yes,No"', allow_blank=True); pe.add_data_validation(dv); dv.add("C4:C6")

# ------------------------------------------------------------------ Statements
st = wb.create_sheet("Statements")
title(st, "Statements on the certificate", "Up to 6. refType and norm are optional.")
header(st, 3, ["Heading (shown on printout only)", "Statement text", "refType (optional)", "Norm (optional)", "",
               "XML text", "XML refType", "XML norm"], [26, 80, 22, 24, 3, 30, 18, 18])
stmts = [
    ("Traceability", "The measurement results are traceable to the International System of Units (SI) through national measurement standards.", "basic_traceability", ""),
    ("Uncertainty", "The reported expanded uncertainty is based on a standard uncertainty multiplied by a coverage factor k = 2, providing a coverage probability of approximately 95 %, evaluated according to JCGM 100:2008 (GUM).", "", ""),
    ("Validity", "The results relate only to the item calibrated. This certificate shall not be reproduced except in full without written approval of the laboratory.", "", ""),
]
S_ROWS = list(range(4, 10))
for i, r in enumerate(S_ROWS):
    vals = stmts[i] if i < len(stmts) else ("", "", "", "")
    for col, v in enumerate(vals, 1):
        c = st.cell(row=r, column=col, value=v or None); style(c, "in", "@")
        c.alignment = Alignment(wrap_text=True, vertical="top")
    style(st.cell(row=r, column=6, value="=" + esc(f"B{r}")), "calc")
    style(st.cell(row=r, column=7, value="=" + esc(f"C{r}")), "calc")
    style(st.cell(row=r, column=8, value="=" + esc(f"D{r}")), "calc")

# ------------------------------------------------------------------ Equipment
eq = wb.create_sheet("Equipment")
title(eq, "Reference standards / measuring equipment", "Up to 5. Written into every result. Valid-until must not be before the calibration end date.")
header(eq, 3, ["Name", "Manufacturer", "Model", "Serial number", "Certificate number", "Valid until", "Check", "",
               "XML name", "XML make", "XML model", "XML serial", "XML certificate", "XML date"],
       [28, 16, 12, 16, 20, 13, 26, 3, 20, 14, 10, 12, 16, 12])
E_ROWS = list(range(4, 9))
eqs = [("Multifunction calibrator", "Fluke", "5522A", "1234567", "REF/2026/0456", dt.date(2027, 4, 30))]
for i, r in enumerate(E_ROWS):
    vals = eqs[i] if i < len(eqs) else ("", "", "", "", "", None)
    for col, v in enumerate(vals, 1):
        style(eq.cell(row=r, column=col, value=v if v != "" else None), "in", "yyyy-mm-dd" if col == 6 else "@")
    style(eq.cell(row=r, column=7, value=f'=IF(A{r}="","",IF(F{r}="","No valid-until date",IF(F{r}<{B("end")},"EXPIRED before calibration","OK")))'), "calc")
    for col, src in zip(range(9, 14), "ABCDE"):
        style(eq.cell(row=r, column=col, value="=" + esc(f"{src}{r}")), "calc")
    style(eq.cell(row=r, column=14, value="=" + isodate(f"F{r}")), "calc")

# ------------------------------------------------------------------ Results
re_ = wb.create_sheet("Results")
title(re_, "Measurement results (one row per result / range)", "Measurements rows refer to these names. Up to 8 results.")
hdr = ["Result name", "Method", "Method norm (optional)", "D-SI unit", "Coverage factor k", "Coverage probability p", "",
       "Check", "Points"]
header(re_, 3, hdr, [26, 40, 24, 14, 10, 10, 3, 34, 8])
results = [
    ("DC voltage, 10 V range", "Direct measurement of a voltage applied from a multifunction calibrator", "EURAMET Calibration Guide No. 15", "\\volt", "2", "0.95"),
    ("Resistance, 2-wire", "Direct measurement of a standard resistor", "EURAMET Calibration Guide No. 15", "\\kilo\\ohm", "2", "0.95"),
]
RES_ROWS = list(range(4, 12))
M1, M2 = 5, 404                      # Measurements data rows
MA = f"Measurements!$A${M1}:$A${M2}"
for i, r in enumerate(RES_ROWS):
    vals = results[i] if i < len(results) else ("", "", "", "", "", "")
    for c_, v in enumerate(vals, 1):
        style(re_.cell(row=r, column=c_, value=v if v != "" else None), "in", "@")
    re_[f"I{r}"] = f'=IF(A{r}="","",COUNTIF({MA},A{r}))'
    re_[f"H{r}"] = (f'=IF(A{r}="","",IF(LEFT(TRIM(D{r}),1)<>"\\","Unit must start with \\ (D-SI)",'
                    f'IF(ISNUMBER(FIND(" ",TRIM(D{r}))),"No spaces in unit",IF(NOT(IFERROR(--E{r}>0,FALSE)),"k must be a number > 0",'
                    f'IF(NOT(IFERROR(AND(--F{r}>0,--F{r}<1),FALSE)),"p must be between 0 and 1",IF(I{r}=0,"No measurement rows","OK"))))))')
    for c_ in (8, 9):
        style(re_.cell(row=r, column=c_), "calc")

# ------------------------------------------------------------------ Measurements
me = wb.create_sheet("Measurements")
title(me, "Measurement points", "One row per point. Pick the result name; type values as plain decimals (text cells keep your digits).")
header(me, 3, ["Result name", "Nominal / applied value", "Indicated (UUC) value", "Expanded uncertainty U",
               "Error = indicated − nominal", "Decimals", "Row check"], [28, 20, 20, 20, 22, 9, 34])
me["A4"] = "Units come from the Results sheet. Rows can be in any order; blank rows are ignored."
me["A4"].font = Font(name=F, size=9, italic=True, color="666666")
points = [("DC voltage, 10 V range", "1.00000", "1.00001", "0.000018"),
          ("DC voltage, 10 V range", "5.00000", "5.00004", "0.000065"),
          ("DC voltage, 10 V range", "10.0000", "10.0001", "0.00012"),
          ("DC voltage, 10 V range", "-10.0000", "-10.0001", "0.00012"),
          ("Resistance, 2-wire", "1.000000", "1.000041", "0.000020"),
          ("Resistance, 2-wire", "10.00000", "10.00038", "0.00019"),
          ("Resistance, 2-wire", "100.0000", "100.0049", "0.0021")]
dec = lambda ref: f'IFERROR(LEN(TRIM({ref}))-FIND(".",TRIM({ref})),0)'
for i, r in enumerate(range(M1, M2 + 1)):
    vals = points[i] if i < len(points) else ("", "", "", "")
    for c_, v in enumerate(vals, 1):
        style(me.cell(row=r, column=c_, value=v or None), "in", "@")
    me[f"F{r}"] = f'=IF(OR(B{r}="",C{r}=""),"",MAX({dec(f"B{r}")},{dec(f"C{r}")}))'
    me[f"E{r}"] = (f'=IF(OR(B{r}="",C{r}="",NOT(ISNUMBER(--B{r})),NOT(ISNUMBER(--C{r}))),"",'
                   f'IF(ROUND(VALUE(C{r})-VALUE(B{r}),F{r})=0,FIXED(0,F{r},TRUE),FIXED(VALUE(C{r})-VALUE(B{r}),F{r},TRUE)))')
    num_ok = lambda x: f'AND(ISNUMBER(--{x}),ISERROR(FIND(",",{x})),ISERROR(FIND(" ",TRIM({x}))),ISERROR(SEARCH("e",{x})))'
    me[f"G{r}"] = (f'=IF(AND(A{r}="",B{r}="",C{r}="",D{r}=""),"",'
                   f'IF(COUNTIF(Results!$A${RES_ROWS[0]}:$A${RES_ROWS[-1]},A{r})=0,"Result name not on Results sheet",'
                   f'IF(NOT({num_ok(f"B{r}")}),"Nominal: plain decimal number needed",'
                   f'IF(NOT({num_ok(f"C{r}")}),"Indicated: plain decimal number needed",'
                   f'IF(NOT({num_ok(f"D{r}")}),"U: plain decimal number needed",'
                   f'IF(VALUE(D{r})<=0,"U must be greater than 0","OK"))))))')
    for c_ in (5, 6, 7):
        style(me.cell(row=r, column=c_), "calc")
dv = DataValidation(type="list", formula1=f"=Results!$A${RES_ROWS[0]}:$A${RES_ROWS[-1]}", allow_blank=True)
me.add_data_validation(dv); dv.add(f"A{M1}:A{M2}")
me.freeze_panes = f"A{M1}"

# ------------------------------------------------------------------ Checks
ck = wb.create_sheet("Checks")
title(ck, "Checks — every line must be OK before the XML is used", "Formulas only; they update as you type.")
header(ck, 3, ["Check", "Status"], [70, 40])
dval = lambda k: f'ISNUMBER({B(k)})'
checks = [
    ("Certificate number given", f'{C("id")}<>""'),
    ("Country is a 2-letter ISO code in capitals", f'AND(LEN({B("country")})=2,EXACT({B("country")},UPPER({B("country")})),ISERROR(--{B("country")}))'),
    ("Language is a 2-letter ISO code in small letters", f'AND(LEN({B("lang")})=2,EXACT({B("lang")},LOWER({B("lang")})))'),
    ("Start and end dates are real dates", f'AND({dval("begin")},{dval("end")})'),
    ("Start date is not after end date", f'IFERROR({B("begin")}<={B("end")},FALSE)'),
    ("Receipt date (if given) is not after start date", f'OR({B("receipt")}="",IFERROR({B("receipt")}<={B("begin")},FALSE))'),
    ("Issue date (if given) is not before end date", f'OR({B("issue")}="",IFERROR({B("issue")}>={B("end")},FALSE))'),
    ("Place of calibration is an allowed value", f'ISNUMBER(MATCH({B("loc")},{{"laboratory","customer","laboratoryBranch","customerBranch","other"}},0))'),
    ("Laboratory name and city given", f'AND({C("lab_name")}<>"",{C("lab_city")}<>"")'),
    ("Customer name and city given", f'AND({C("cu_name")}<>"",{C("cu_city")}<>"")'),
    ("Item name given", f'{C("it_name")}<>""'),
    ("Item has a serial number or customer ID", f'OR({C("it_sn")}<>"",{C("it_cid")}<>"")'),
    ("At least one responsible person", 'COUNTIF(Persons!$E$4:$E$6,"?*")>0'),
    ("Exactly one main signer (Yes)", 'COUNTIFS(Persons!$C$4:$C$6,"Yes",Persons!$A$4:$A$6,"?*")=1'),
    ("Condition values are plain numbers (or blank)",
     " AND(".join([""]) + "AND(" + ",".join(f'OR({B(k)}="",AND(ISNUMBER(--{B(k)}),ISERROR(FIND(",",{B(k)}))))' for k in ("t_val", "t_u", "h_val", "h_u")) + ")"),
    ("Condition k > 0 and 0 < p < 1", f'IFERROR(AND(--{B("c_k")}>0,--{B("c_p")}>0,--{B("c_p")}<1),FALSE)'),
    ("Equipment: every entry valid on the calibration end date", 'COUNTIFS(Equipment!$A$4:$A$8,"?*",Equipment!$G$4:$G$8,"<>OK")=0'),
    ("At least one result with measurement rows", 'COUNTIF(Results!$I$4:$I$11,">0")>0'),
    ("Results: unit, k, p valid for every named result", 'COUNTIFS(Results!$A$4:$A$11,"?*",Results!$H$4:$H$11,"<>OK")=0'),
    ("Measurements: every row OK", f'COUNTIFS(Measurements!$G${M1}:$G${M2},"?*",Measurements!$G${M1}:$G${M2},"<>OK")=0'),
]
for i, (lbl, f) in enumerate(checks, 4):
    ck.cell(row=i, column=1, value=lbl).font = Font(name=F)
    c = ck.cell(row=i, column=2, value=f'=IF({f},"OK","ERROR")'); style(c, "calc")
last = 3 + len(checks)
ck.cell(row=last + 2, column=1, value="Errors").font = Font(name=F, bold=True)
ERRCELL = f"Checks!$B${last + 2}"
c = ck.cell(row=last + 2, column=2, value=f'=COUNTIF(B4:B{last},"ERROR")'); style(c, "calc"); c.font = Font(name=F, bold=True)
ck.cell(row=last + 3, column=1, value="Where to look: Equipment column G, Results column H, Measurements column G.").font = Font(name=F, size=9, italic=True)
from openpyxl.formatting.rule import CellIsRule
ck.conditional_formatting.add(f"B4:B{last}", CellIsRule(operator="equal", formula=['"ERROR"'], font=Font(color="C00000", bold=True), fill=PatternFill("solid", fgColor="F8D7DA")))
ck.conditional_formatting.add(f"B4:B{last}", CellIsRule(operator="equal", formula=['"OK"'], font=Font(color="1E7E34"), fill=PatternFill("solid", fgColor="D4EDDA")))

HIDE = {"Certificate": ["C"], "Persons": ["E", "F"], "Statements": ["F", "G", "H"], "Equipment": ["I", "J", "K", "L", "M", "N"], "Measurements": ["F"], "Results": []}
for ws in wb:
    ws.sheet_view.showGridLines = False
    for colL in HIDE.get(ws.title, []):
        ws.column_dimensions[colL].hidden = True
    for row in ws.iter_rows():
        for c in row:
            if c.fill is not None and c.fill.fgColor is not None and c.fill.fgColor.rgb in ("00FFF2CC", "FFFFF2CC"):
                c.protection = Protection(locked=False)
    ws.protection.sheet = True
    ws.protection.password = PROTECT_PW
    ws.protection.formatColumns = False
    ws.protection.formatRows = False
wb.save(OUT)
print("saved", OUT)

