//! Human-readable copy of the DCC (printable HTML).

use crate::resolve::*;
use crate::xml::esc;

pub(crate) fn unit_symbol(u: &str) -> String {
    let map = [
        ("quetta", "Q"), ("ronna", "R"), ("yotta", "Y"), ("zetta", "Z"), ("exa", "E"), ("peta", "P"),
        ("tera", "T"), ("giga", "G"), ("mega", "M"), ("kilo", "k"), ("hecto", "h"), ("deca", "da"),
        ("deci", "d"), ("centi", "c"), ("milli", "m"), ("micro", "µ"), ("nano", "n"), ("pico", "p"),
        ("femto", "f"), ("atto", "a"),
    ];
    let units = [
        ("metre", "m"), ("kilogram", "kg"), ("gram", "g"), ("second", "s"), ("ampere", "A"),
        ("kelvin", "K"), ("mole", "mol"), ("candela", "cd"), ("one", ""), ("radian", "rad"),
        ("hertz", "Hz"), ("newton", "N"), ("pascal", "Pa"), ("joule", "J"), ("watt", "W"),
        ("coulomb", "C"), ("volt", "V"), ("farad", "F"), ("ohm", "Ω"), ("siemens", "S"),
        ("weber", "Wb"), ("tesla", "T"), ("henry", "H"), ("degreecelsius", "°C"), ("lux", "lx"),
        ("percent", "%"), ("ppm", "ppm"), ("litre", "L"), ("minute", "min"), ("hour", "h"),
        ("day", "d"), ("degree", "°"), ("bar", "bar"), ("decibel", "dB"), ("byte", "B"),
        ("bit", "bit"), ("tonne", "t"), ("electronvolt", "eV"),
    ];
    let mut out = String::new();
    let mut per = false;
    for p in u.trim().trim_start_matches('\\').split('\\') {
        if p == "per" {
            per = true;
            out.push('/');
            continue;
        }
        if let Some(e) = p.strip_prefix("tothe{").and_then(|x| x.strip_suffix('}')) {
            out.push_str(&format!("<sup>{e}</sup>"));
            continue;
        }
        if let Some((_, s)) = map.iter().find(|(n, _)| *n == p) {
            out.push_str(s);
        } else if let Some((_, s)) = units.iter().find(|(n, _)| *n == p) {
            out.push_str(s);
        } else {
            out.push_str(p);
        }
    }
    let _ = per;
    out
}

fn addr(c: &crate::model::Contact) -> String {
    let line1 = [c.street_no.as_deref(), c.street.as_deref()].iter().flatten().cloned().collect::<Vec<_>>().join(" ");
    let line2 = [c.city.as_deref(), c.post_code.as_deref()].iter().flatten().cloned().collect::<Vec<_>>().join(" ");
    [Some(line1.as_str()), Some(line2.as_str()), c.state.as_deref(), c.country_code.as_deref()]
        .iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .map(|s| esc(s))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn emit(c: &Cert) -> String {
    let j = c.job;
    let core = &j.core;
    let title = core.title.clone().unwrap_or_else(|| "Calibration Certificate".into());
    let mut h = String::new();
    h.push_str(&format!(r#"<!DOCTYPE html><html lang="{lang}"><head><meta charset="utf-8"><title>{id}</title>
<style>
body{{font:14px/1.5 Georgia,serif;color:#1a1a1a;max-width:900px;margin:32px auto;padding:0 24px}}
header{{border-bottom:3px double #1b2a4a;padding-bottom:12px;margin-bottom:20px;display:flex;justify-content:space-between;align-items:flex-end}}
h1{{font-size:26px;margin:0;color:#1b2a4a;letter-spacing:.02em}} h2{{font-size:16px;color:#1b2a4a;border-bottom:1px solid #ccd;padding-bottom:3px;margin-top:28px}}
.mono{{font-family:ui-monospace,Menlo,monospace}} .muted{{color:#666;font-size:12px}}
table{{border-collapse:collapse;width:100%;margin:8px 0}} th,td{{border:1px solid #bbc;padding:4px 8px;text-align:left;vertical-align:top}}
th{{background:#eef1f6;font-weight:600}} td.n{{text-align:right;font-family:ui-monospace,Menlo,monospace}}
dl{{display:grid;grid-template-columns:200px 1fr;gap:2px 12px;margin:0}} dt{{color:#555}} dd{{margin:0}}
.sig{{display:flex;gap:40px;margin-top:40px}} .sig div{{border-top:1px solid #333;padding-top:4px;min-width:200px}}
footer{{margin-top:36px;font-size:11px;color:#777;border-top:1px solid #ccd;padding-top:8px}}
@media print{{body{{margin:0}}}}
</style></head><body>
<header><div><h1>{title}</h1><div class="muted">Human-readable copy of Digital Calibration Certificate (DCC v3.3.0)</div></div>
<div class="mono" style="text-align:right">No. {id}</div></header>
"#, lang = esc(&c.lang), id = esc(&core.id), title = esc(&title)));

    h.push_str("<h2>Certificate data</h2><dl>");
    let mut row = |k: &str, v: String| h.push_str(&format!("<dt>{k}</dt><dd>{v}</dd>"));
    row("Calibration laboratory", format!("{}<br><span class=muted>{}</span>", esc(&j.laboratory.name), addr(&j.laboratory)));
    if let Some(a) = &j.laboratory.accreditation_code {
        row("Accreditation", esc(a));
    }
    row("Customer", format!("{}<br><span class=muted>{}</span>", esc(&j.customer.name), addr(&j.customer)));
    if let Some(r) = &core.receipt_date {
        row("Date of receipt", d(r));
    }
    let (b, e) = (d(&core.begin_date), d(&core.end_date));
    row("Date of calibration", if b == e { b } else { format!("{b} to {e}") });
    if let Some(i) = &core.issue_date {
        row("Date of issue", d(i));
    }
    row("Place of calibration", esc(&core.location));
    h.push_str("</dl>");

    h.push_str("<h2>Item calibrated</h2><table><tr><th>Item</th><th>Manufacturer</th><th>Model</th><th>Identification</th></tr>");
    for it in &c.items {
        let ids = it.ids.iter().map(|i| format!("{}: {}", esc(i.name.as_deref().unwrap_or(&i.issuer)), esc(&i.value))).collect::<Vec<_>>().join("<br>");
        h.push_str(&format!(
            "<tr><td>{}{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&it.name),
            it.description.as_ref().map(|d| format!("<br><span class=muted>{}</span>", esc(d))).unwrap_or_default(),
            esc(it.manufacturer.as_deref().unwrap_or("")),
            esc(it.model.as_deref().unwrap_or("")),
            ids
        ));
    }
    h.push_str("</table>");

    for r in &c.results {
        let s = r.spec;
        h.push_str(&format!("<h2>Results: {}</h2>", esc(&s.name)));
        if let Some(desc) = &s.description {
            h.push_str(&format!("<p>{}</p>", esc(desc)));
        }
        if !s.methods.is_empty() {
            let m = s.methods.iter().map(|m| {
                let n = if m.norms.is_empty() { String::new() } else { format!(" ({})", esc(&m.norms.join(", "))) };
                format!("{}{}", esc(&m.name), n)
            }).collect::<Vec<_>>().join("; ");
            h.push_str(&format!("<p><b>Method:</b> {m}</p>"));
        }
        if !s.conditions.is_empty() {
            let cnd = s.conditions.iter().map(|c| {
                let u = c.uncertainty.as_ref().map(|u| format!(" ± {}", esc(&u.text()))).unwrap_or_default();
                format!("{}: {}{} {}", esc(&c.name), esc(&c.value.text()), u, unit_symbol(&c.unit))
            }).collect::<Vec<_>>().join("; ");
            h.push_str(&format!("<p><b>Environmental conditions:</b> {cnd}</p>"));
        }
        h.push_str("<table><tr>");
        let shown: Vec<&RCol> = r.cols.iter().collect();
        for col in &shown {
            let u = unit_symbol(&col.unit);
            h.push_str(&format!("<th>{}{}</th>", esc(&col.label), if u.is_empty() { String::new() } else { format!(" ({u})") }));
        }
        h.push_str("</tr>");
        let n = shown.iter().map(|c| c.values.len()).max().unwrap_or(0);
        for i in 0..n {
            h.push_str("<tr>");
            for col in &shown {
                h.push_str(&format!("<td class=n>{}</td>", esc(col.values.get(i).map(|s| s.as_str()).unwrap_or(""))));
            }
            h.push_str("</tr>");
        }
        h.push_str("</table>");
        h.push_str(&format!(
            "<p class=muted>The expanded uncertainty is stated as the standard uncertainty multiplied by the coverage factor k = {}, corresponding to a coverage probability of approximately {} %.</p>",
            esc(&r.k),
            r.p.parse::<f64>().map(|p| format!("{}", (p * 100.0 * 10.0).round() / 10.0)).unwrap_or_else(|_| esc(&r.p))
        ));
        if !s.equipment.is_empty() {
            h.push_str("<table><tr><th>Reference standard</th><th>Make / model</th><th>Serial</th><th>Certificate</th><th>Valid until</th></tr>");
            for eq in &s.equipment {
                h.push_str(&format!(
                    "<tr><td>{}</td><td>{} {}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(&eq.name),
                    esc(eq.manufacturer.as_deref().unwrap_or("")),
                    esc(eq.model.as_deref().unwrap_or("")),
                    esc(eq.serial.as_deref().unwrap_or("")),
                    esc(eq.certificate.as_deref().unwrap_or("")),
                    eq.valid_until.as_ref().map(d).unwrap_or_default()
                ));
            }
            h.push_str("</table>");
        }
    }

    if !j.statements.is_empty() {
        h.push_str("<h2>Statements</h2>");
        for st in &j.statements {
            match &st.name {
                Some(n) => h.push_str(&format!("<p><b>{}.</b> {}</p>", esc(n), esc(&st.text))),
                None => h.push_str(&format!("<p>{}</p>", esc(&st.text))),
            }
        }
    }

    h.push_str("<div class=sig>");
    for p in &j.persons {
        h.push_str(&format!("<div>{}<br><span class=muted>{}{}</span></div>", esc(&p.name), esc(p.role.as_deref().unwrap_or("")), if p.main_signer { " · authorised signatory" } else { "" }));
    }
    h.push_str("</div>");
    h.push_str(&format!(
        "<footer>This document is a rendering of the machine-readable DCC {id}. In case of doubt the signed XML DCC is authoritative. Generated by dcc-builder {v}.</footer></body></html>\n",
        id = esc(&core.id),
        v = env!("CARGO_PKG_VERSION")
    ));
    h
}
