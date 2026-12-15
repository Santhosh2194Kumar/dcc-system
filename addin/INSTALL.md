# DCC Generator — Excel add-in

Works in **Windows Excel, Mac Excel and Excel on the web** (Microsoft 365; Excel 2021
also works for the formulas). Adds a **DCC Generator** button to the **Home** tab that
opens a panel with:

1. **New DCC workbook** / **Add DCC sheets to this workbook** (template v2.0, formula cells locked)
2. **Run checks**: lists anything that would make the certificate invalid
3. **Prepare for the signer**: Excel on the web downloads `<certificate number>.xlsx`; desktop Excel tells you to save it with File → Save As under that name

The certificate itself (signed DCC XML + PDF) is produced by **dcc-builder**, the validated engine,
on the authorised signer's computer — see the `dcc-builder` package. No macros, no data leaves Excel.

---

## Step 1: put the files on an HTTPS address (once, about 10 minutes)

Office add-ins are web pages, so these files need an `https://` address.
Upload **everything in this folder** (keep the `assets` folder):

```
taskpane.html  taskpane.css  taskpane.js  dcc-core.js  template.js  help.html  assets/
```

Pick one:

| Option | How |
|---|---|
| **GitHub Pages** (free) | New repository, e.g. `dcc-addin` → *Add file → Upload files* → drop the files → *Settings → Pages → Branch: main, folder: / (root) → Save*. Address: `https://<your-account>.github.io/dcc-addin` |
| **Company web server / intranet** | Copy the folder to any HTTPS site, e.g. `https://intranet.yourlab.in/dcc-addin` |
| **Azure Static Web Apps / Netlify** | Drag-and-drop the folder; use the address they give you |

Check: opening `<your address>/taskpane.html` in a browser should show the DCC panel
(the buttons only work inside Excel).

## Step 2: make your manifest (1 minute)

Open **make-manifest.html** (double-click, works offline), paste your address, press
**Download manifest.xml**. That file tells Excel where the add-in lives.

## Step 3: install

### Whole lab at once (recommended; appears for everyone on Windows, Mac and web)
Microsoft 365 admin: **admin.microsoft.com → Settings → Integrated apps → Upload custom apps →
Office Add-in → Upload manifest file** → choose `manifest.xml` → assign users or groups → Deploy.
The button appears in everyone's Excel, usually within a few hours (up to 24 h).

### Just you, Excel on the web
**Home → Add-ins → More Add-ins → My Add-ins → Upload My Add-in** → `manifest.xml`.

### Just you, Windows desktop
1. Put `manifest.xml` in a shared folder, e.g. `\\server\addins` (or share a local folder).
2. Excel → **File → Options → Trust Center → Trust Center Settings → Trusted Add-in Catalogs** →
   add the folder's network path → tick *Show in Menu* → OK → restart Excel.
3. **Home → Add-ins → More Add-ins → Shared Folder → DCC Generator → Add**.

### Just you, Mac desktop
1. Copy `manifest.xml` to `~/Library/Containers/com.microsoft.Excel/Data/Documents/wef/`
   (create the `wef` folder if missing; in Finder use *Go → Go to Folder*).
2. Restart Excel → **Home → Add-ins → My Add-ins** → **DCC Generator**.

---

## Daily use

1. **Home → DCC Generator** → **New DCC workbook**.
2. Fill the yellow cells (Certificate, Persons, Statements, Equipment, Results, Measurements).
3. **Run checks** until every check is OK.
4. **Prepare for the signer** → in desktop Excel use **File → Save As** with the name shown
   (Excel on the web downloads it), then give `<certificate number>.xlsx` to the authorised signer.
5. The signer issues the certificate with dcc-builder (signed `.xml` + `.pdf`).

## Updating

Change the files on your web address; everyone gets the new version the next time Excel
starts. Change `<Version>` in the manifest only if you change the ribbon button.

## What was tested

Add-in end-to-end in Chromium with a simulated Excel: 15/15 (`tests/e2e_test.py`), including the
hand-off file being identical to the workbook and dcc-builder building a schema-valid DCC and PDF
from it. Run it with `engine/tests/run-all.sh addin`.

**Not yet tested inside real Excel**: do the first install on one PC before deploying to everyone.
