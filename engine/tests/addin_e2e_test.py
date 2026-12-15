"""End-to-end test of the task pane in Chromium with a simulated Excel.

The simulated Excel answers getRange() with the cell values LibreOffice calculated
for a real copy of the DCC workbook, so the test exercises the real taskpane.html,
taskpane.js and dcc-core.js. Usage:
    python3 e2e_test.py <addin dir> <valid.xlsx> <with-errors.xlsx> <dcc.xsd> <dcc-builder binary>
"""
import json, subprocess, sys, threading, http.server, functools, os, tempfile
from openpyxl import load_workbook
from openpyxl.utils import range_boundaries
from playwright.sync_api import sync_playwright

ADDIN, GOOD, BAD, XSD, ENGINE = sys.argv[1:6]
import base64
GOOD_B64 = base64.b64encode(open(GOOD, "rb").read()).decode()

def sheet_values(path):
    wb = load_workbook(path, data_only=True)
    out = {}
    for ws in wb:
        cells = {}
        for row in ws.iter_rows():
            for c in row:
                if c.value is not None:
                    v = c.value
                    if hasattr(v, "isoformat"): v = v.isoformat()
                    cells[c.coordinate] = v
        out[ws.title] = cells
    return out

MOCK = r"""
window.__calls = [];
window.Office = {
  HostType: { Excel: "Excel" },
  FileType: { Compressed: "compressed" },
  AsyncResultStatus: { Succeeded: "succeeded", Failed: "failed" },
  context: { requirements: { isSetSupported: () => true }, get diagnostics() { return { platform: window.__PLATFORM || "OfficeOnline" }; },
    document: { getFileAsync: (type, opts, cb) => {
      const bin = atob(window.__FILE_B64); const all = Array.from(bin, c => c.charCodeAt(0));
      const size = 20000, slices = []; for (let i = 0; i < all.length; i += size) slices.push(all.slice(i, i + size));
      cb({ status: "succeeded", value: { sliceCount: slices.length, closeAsync: () => {},
        getSliceAsync: (i, cb2) => cb2({ status: "succeeded", value: { data: slices[i] } }) } });
    } } },
  onReady: (cb) => setTimeout(() => cb({ host: "Excel" }), 0),
};
function colNum(s){let n=0;for(const ch of s)n=n*26+ch.charCodeAt(0)-64;return n;}
function colStr(n){let s="";while(n){const m=(n-1)%26;s=String.fromCharCode(65+m)+s;n=(n-m-1)/26;}return s;}
function cells(addr){const m=addr.match(/^([A-Z]+)(\d+)(?::([A-Z]+)(\d+))?$/);const c1=colNum(m[1]),r1=+m[2],c2=m[3]?colNum(m[3]):c1,r2=m[4]?+m[4]:r1;const rows=[];for(let r=r1;r<=r2;r++){const row=[];for(let c=c1;c<=c2;c++)row.push(colStr(c)+r);rows.push(row);}return rows;}
window.Excel = {
  WorksheetPositionType: { end: "End" },
  createWorkbook: async (b64) => { __calls.push(["createWorkbook", b64.length]); },
  run: async (fn) => {
    const book = window.__BOOK;
    const ctx = { workbook: {
      insertWorksheetsFromBase64: (b64, o) => __calls.push(["insert", b64.length, o.positionType]),
      worksheets: {
        items: Object.keys(book).map(n => ({ name: n })),
        load: () => {},
        getItem: (name) => {
          if (!(name in book)) { const e = new Error("The requested resource doesn't exist."); e.code = "ItemNotFound"; throw e; }
          return { activate: () => __calls.push(["activate", name]),
                   getRange: (addr) => ({ load: function(){ this.values = cells(addr).map(r => r.map(a => (a in book[name]) ? book[name][a] : "")); } }) };
        } } },
      sync: async () => {} };
    return fn(ctx);
  },
};
"""

class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass

def serve(d):
    h = functools.partial(Quiet, directory=d)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), h)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv

results = []
def check(name, cond, detail=""):
    results.append((name, bool(cond))); print(("PASS " if cond else "FAIL ") + name + (f"  [{detail}]" if detail and not cond else ""))

srv = serve(ADDIN)
url = f"http://127.0.0.1:{srv.server_address[1]}/taskpane.html"
books = {"good": sheet_values(GOOD), "bad": sheet_values(BAD),
         "empty": {"Sheet1": {}}}

with sync_playwright() as p:
    br = p.chromium.launch()
    def page_for(book, platform="OfficeOnline"):
        ctx = br.new_context(accept_downloads=True)
        pg = ctx.new_page()
        pg.route("https://appsforoffice.microsoft.com/**", lambda r: r.fulfill(body="/* office.js stub */", content_type="text/javascript"))
        pg.add_init_script(MOCK + "\nwindow.__BOOK = " + json.dumps(book) + ";\nwindow.__FILE_B64 = " + json.dumps(GOOD_B64) + ";\nwindow.__PLATFORM = " + json.dumps(platform) + ";")
        errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(url); pg.wait_for_function("document.getElementById('status').textContent === 'Ready.'")
        return pg, errs

    # 1. valid workbook: export, download, validate
    pg, errs = page_for(books["good"])
    pg.click("#btnCheck"); pg.wait_for_timeout(200)
    check("checks: all 20 OK shown", "All 20 checks OK" in pg.inner_text("#checks"), pg.inner_text("#checks"))
    with pg.expect_download() as dl:
        pg.click("#btnHandoff")
    pg.wait_for_selector("#handoffBox:not([hidden])")
    check("hand-off: file named after certificate number", dl.value.suggested_filename == "EL-2026-01234.xlsx", dl.value.suggested_filename)
    d = tempfile.mkdtemp(); path = os.path.join(d, dl.value.suggested_filename); dl.value.save_as(path)
    check("hand-off: downloaded workbook identical to the open workbook", open(path, "rb").read() == open(GOOD, "rb").read())
    check("hand-off: signer command shown", "dcc-builder build" in pg.inner_text("#cmd"), pg.inner_text("#cmd"))
    r = subprocess.run([ENGINE, "build", path, "--pdf"], capture_output=True, text=True)
    check("engine builds DCC + PDF from the handed-over workbook", r.returncode == 0 and os.path.exists(os.path.join(d, "EL-2026-01234.pdf")), r.stderr[-300:])
    v = subprocess.run(["xmllint", "--noout", "--nonet", "--schema", XSD, os.path.join(d, "EL-2026-01234.xml")], capture_output=True, text=True)
    check("engine output validates against DCC 3.3.0 XSD", v.returncode == 0, v.stderr[-300:])
    check("template version shown", "2.0" in pg.inner_text("footer"), pg.inner_text("footer"))
    pg.screenshot(path=os.path.join(ADDIN, "tests", "pane_handoff.png"), full_page=True)
    pg.click("#btnNew"); pg.wait_for_timeout(100)
    calls = pg.evaluate("__calls")
    check("new workbook: createWorkbook called with template", any(c[0] == "createWorkbook" and c[1] > 50000 for c in calls), str(calls))
    pg.click("#btnAdd"); pg.wait_for_timeout(100)
    check("add sheets: refused when names already exist", "already has sheet" in pg.inner_text("#status"), pg.inner_text("#status"))
    check("no JavaScript errors (valid book)", not errs, str(errs))

    # 1b. desktop Excel (Mac): no download, honest Save As instruction
    pg, errs = page_for(books["good"], "Mac")
    downloads = []
    pg.on("download", lambda d: downloads.append(d))
    pg.click("#btnHandoff"); pg.wait_for_selector("#handoffBox:not([hidden])")
    info = pg.inner_text("#handoffInfo")
    check("desktop Excel: no download attempted", not downloads, str(downloads))
    check("desktop Excel: tells user File → Save As with exact name", "Save As" in info and "EL-2026-01234.xlsx" in info, info)
    check("desktop Excel: does not claim the file was saved", "Saved " not in info and "Downloaded" not in info, info)
    check("no JavaScript errors (desktop)", not errs, str(errs))

    # 2. workbook with failing checks: must refuse export
    pg, errs = page_for(books["bad"])
    pg.click("#btnHandoff"); pg.wait_for_timeout(300)
    st = pg.inner_text("#status")
    check("errors: hand-off refused", "Not ready" in st and pg.is_hidden("#handoffBox"), st)
    check("errors: failing check named", "Equipment" in pg.inner_text("#checks"), pg.inner_text("#checks"))
    pg.screenshot(path=os.path.join(ADDIN, "tests", "pane_errors.png"), full_page=True)
    check("no JavaScript errors (error book)", not errs, str(errs))

    # 3. ordinary workbook without DCC sheets
    pg, errs = page_for(books["empty"])
    pg.click("#btnHandoff"); pg.wait_for_timeout(300)
    check("no DCC sheets: helpful message", "were not found" in pg.inner_text("#status"), pg.inner_text("#status"))
    pg.click("#btnAdd"); pg.wait_for_timeout(200)
    calls = pg.evaluate("__calls")
    check("no DCC sheets: Add inserts template", any(c[0] == "insert" for c in calls), str(calls))
    br.close()

srv.shutdown()
failed = [n for n, ok in results if not ok]
print(f"\n{len(results) - len(failed)}/{len(results)} passed")
sys.exit(1 if failed else 0)
