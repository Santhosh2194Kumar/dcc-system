/* global Office, Excel, DCC_TEMPLATE_B64, DCC_LAYOUT, DCCCore */
(function () {
  "use strict";
  const L = DCC_LAYOUT;
  const $ = (id) => document.getElementById(id);
  
  function status(msg, kind) {
    const s = $("status");
    s.textContent = msg || "";
    s.className = kind || "info";
  }

  function busy(on) {
    document.querySelectorAll("button").forEach((b) => (b.disabled = on));
  }

  async function guard(fn) {
    busy(true);
    try { await fn(); }
    catch (e) {
      const msg = (e && (e.message || e.code)) || String(e);
      if (/ItemNotFound|doesn't exist|does not exist/i.test(msg)) {
        status("The DCC sheets were not found in this workbook. Use 'New DCC workbook' or 'Add DCC sheets' first.", "err");
      } else {
        status(/^Not ready/.test(msg) ? msg : "Error: " + msg, "err");
      }
    } finally { busy(false); }
  }

  function supported(version) {
    return Office.context.requirements.isSetSupported("ExcelApi", version);
  }

  // ---- 1. Start ---------------------------------------------------------
  async function newWorkbook() {
    if (!supported("1.8")) { status("This Excel version cannot open a new workbook from an add-in. Open 'DCC Formula Generator.xlsx' directly instead.", "err"); return; }
    await Excel.createWorkbook(DCC_TEMPLATE_B64);
    status("A new DCC workbook was opened. Open DCC Generator from its Home tab to check and export.", "info");
  }

  async function addSheets() {
    if (!supported("1.13")) { status("This Excel version cannot insert sheets from an add-in. Use 'New DCC workbook' instead.", "err"); return; }
    await Excel.run(async (ctx) => {
      const ws = ctx.workbook.worksheets;
      ws.load("items/name");
      await ctx.sync();
      const have = new Set(ws.items.map((w) => w.name.toLowerCase()));
      const clash = L.sheets.filter((n) => have.has(n.toLowerCase()));
      if (clash.length) {
        status("This workbook already has sheet(s) named " + clash.join(", ") + ". Use 'New DCC workbook', or rename those sheets first.", "err");
        return;
      }
      ctx.workbook.insertWorksheetsFromBase64(DCC_TEMPLATE_B64, { positionType: Excel.WorksheetPositionType.end });
      await ctx.sync();
      ctx.workbook.worksheets.getItem("Certificate").activate();
      await ctx.sync();
      status("DCC sheets added. Start on the Certificate sheet.", "info");
    });
  }

  // ---- 2. Check ---------------------------------------------------------
  async function readChecks(ctx) {
    const rng = ctx.workbook.worksheets.getItem(L.checks.sheet).getRange(L.checks.address);
    const err = ctx.workbook.worksheets.getItem(L.errorCount.sheet).getRange(L.errorCount.address);
    rng.load("values"); err.load("values");
    await ctx.sync();
    return { list: DCCCore.parseChecks(rng.values), errors: Number(err.values[0][0]) || 0 };
  }

  function showChecks(res) {
    const ul = $("checks");
    ul.innerHTML = "";
    const bad = res.list.filter((c) => !c.ok);
    const sum = document.createElement("li");
    sum.className = "sum";
    sum.textContent = bad.length ? bad.length + " check(s) need attention:" : "All " + res.list.length + " checks OK";
    ul.appendChild(sum);
    (bad.length ? bad : []).forEach((c) => {
      const li = document.createElement("li");
      li.className = "bad";
      li.textContent = c.label;
      ul.appendChild(li);
    });
    if (bad.length) {
      const li = document.createElement("li");
      li.className = "sum";
      li.style.fontWeight = "400";
      li.textContent = "Details: Equipment column G, Results column H, Measurements column G.";
      ul.appendChild(li);
    }
  }

  async function runChecks() {
    await Excel.run(async (ctx) => {
      const res = await readChecks(ctx);
      showChecks(res);
      status(res.errors ? "Fix the items above, then run checks again." : "Ready to export.", res.errors ? "err" : "info");
    });
  }

  // ---- 3. Hand over ------------------------------------------------------
  function getFileBytes() {
    return new Promise((resolve, reject) => {
      Office.context.document.getFileAsync(Office.FileType.Compressed, { sliceSize: 4194304 }, (res) => {
        if (res.status !== Office.AsyncResultStatus.Succeeded) { reject(res.error); return; }
        const file = res.value, slices = [];
        let got = 0;
        const next = (i) => file.getSliceAsync(i, (sr) => {
          if (sr.status !== Office.AsyncResultStatus.Succeeded) { file.closeAsync(); reject(sr.error); return; }
          slices[i] = sr.value.data; got++;
          if (got === file.sliceCount) { file.closeAsync(); resolve(DCCCore.joinSlices(slices)); }
          else next(i + 1);
        });
        next(0);
      });
    });
  }

  async function handoff() {
    $("handoffBox").hidden = true;
    let certNo = "";
    await Excel.run(async (ctx) => {
      const res = await readChecks(ctx);
      showChecks(res);
      if (res.errors) { throw new Error("Not ready: " + res.errors + " check(s) failed."); }
      const cn = ctx.workbook.worksheets.getItem(L.certNoCell.sheet).getRange(L.certNoCell.address);
      cn.load("values");
      await ctx.sync();
      certNo = cn.values[0][0];
    });
    const name = DCCCore.fileName(certNo, ".xlsx");
    const platform = (Office.context.diagnostics && Office.context.diagnostics.platform) || "";
    $("cmd").textContent = "dcc-builder build \"" + name + "\" --sign --pdf --key <key.pem> --cert <cert.pem>";
    if (platform === "OfficeOnline") {
      // Excel on the web: the browser can save the file for the user.
      const bytes = await getFileBytes();
      const a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob([bytes], { type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" }));
      a.download = name;
      document.body.appendChild(a); a.click();
      setTimeout(() => { URL.revokeObjectURL(a.href); a.remove(); }, 1500);
      $("handoffInfo").textContent = "Downloaded " + name + " — check your Downloads folder, then give it to the authorised signer.";
    } else {
      // Desktop Excel (Mac/Windows) blocks downloads from add-ins: never claim a save that cannot be confirmed.
      $("handoffInfo").textContent = "Ready for signing. Now use File → Save As and save this workbook as " + name + ", then give that file to the authorised signer.";
    }
    $("handoffBox").hidden = false;
    status("", "info");
  }

  function init() {
    $("btnNew").onclick = () => guard(newWorkbook);
    $("btnAdd").onclick = () => guard(addSheets);
    $("btnCheck").onclick = () => guard(runChecks);
    $("btnHandoff").onclick = () => guard(handoff);
    $("tplv").textContent = L.templateVersion || "";
    status("Ready.", "info");
  }

  Office.onReady((info) => {
    if (!info || info.host === Office.HostType.Excel) init();
    else status("Open this add-in from Excel.", "err");
  });
})();
