/* DCC Generator — pure logic shared by the task pane and the tests (no Office calls). */
(function (root) {
  "use strict";

  /** Join the DCC_XML column into one document; drop trailing blank cells. */
  function assembleXml(columnValues) {
    const lines = columnValues.map(function (row) {
      const v = Array.isArray(row) ? row[0] : row;
      return v === null || v === undefined ? "" : String(v);
    });
    while (lines.length && lines[lines.length - 1].trim() === "") lines.pop();
    // blank lines from unused optional rows are removed for a tidy file
    return lines.filter(function (l) { return l.trim() !== ""; }).join("\n") + "\n";
  }

  /** Returns null if fine, else a message. */
  function precheckXml(xml) {
    const first = xml.split("\n", 1)[0];
    if (/^ERRORS/.test(first)) return first;
    if (first.indexOf("<?xml") !== 0) return "The DCC_XML sheet does not start with an XML declaration.";
    if (xml.indexOf("</dcc:digitalCalibrationCertificate>") < 0) return "The DCC_XML sheet output is incomplete.";
    if (/#(N\/A|VALUE!|REF!|NAME\?|DIV\/0!|NUM!|NULL!|CALC!|SPILL!)/.test(xml)) return "A formula error (#…) appears in the XML output.";
    return null;
  }

  /** Safe file name from the certificate number. */
  function fileName(certNo, ext) {
    const base = String(certNo || "DCC").trim().replace(/[\\/:*?"<>|]+/g, "-").replace(/\s+/g, " ").replace(/^[.\-\s]+|[.\-\s]+$/g, "");
    return (base || "DCC") + (ext || ".xml");
  }

  /** Parse the Checks block ([[label, status], …]). */
  function parseChecks(values) {
    return values
      .filter(function (r) { return r[0] !== null && String(r[0]).trim() !== ""; })
      .map(function (r) { return { label: String(r[0]), ok: String(r[1]) === "OK" }; });
  }

  /** Join Office file slices (arrays of byte values) into one Uint8Array. */
  function joinSlices(slices) {
    let n = 0;
    slices.forEach(function (s) { n += s.length; });
    const out = new Uint8Array(n);
    let o = 0;
    slices.forEach(function (s) { out.set(s, o); o += s.length; });
    return out;
  }

  const api = { joinSlices: joinSlices, assembleXml: assembleXml, precheckXml: precheckXml, fileName: fileName, parseChecks: parseChecks };
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else root.DCCCore = api;
})(this);
