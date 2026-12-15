//! DCC v3.3.0 / D-SI v2.2.0 XML emitter.

use crate::resolve::*;

struct W {
    s: String,
    depth: usize,
    lang: String,
}

/// Text-node escaping exactly as Canonical XML 1.0 writes it (so the file is its own canonical form).
pub fn c14n_text(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\r', "&#xD;")
}

/// Attribute-value escaping exactly as Canonical XML 1.0 writes it.
pub fn c14n_attr(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('\t', "&#x9;")
        .replace('\n', "&#xA;")
        .replace('\r', "&#xD;")
}

/// HTML escaping (used by the human-readable copy).
pub fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

impl W {
    fn pad(&mut self) {
        for _ in 0..self.depth {
            self.s.push_str("  ");
        }
    }
    fn attrs(a: &[(&str, &str)]) -> String {
        a.iter().map(|(k, v)| format!(" {k}=\"{}\"", c14n_attr(v))).collect()
    }
    fn open(&mut self, tag: &str, a: &[(&str, &str)]) {
        self.pad();
        self.s.push_str(&format!("<{tag}{}>\n", Self::attrs(a)));
        self.depth += 1;
    }
    fn close(&mut self, tag: &str) {
        self.depth -= 1;
        self.pad();
        self.s.push_str(&format!("</{tag}>\n"));
    }
    fn leaf(&mut self, tag: &str, text: &str) {
        // DCC string types forbid leading/trailing whitespace: trim at the edge only.
        self.pad();
        self.s.push_str(&format!("<{tag}>{}</{tag}>\n", c14n_text(text.trim())));
    }
    fn opt(&mut self, tag: &str, text: &Option<String>) {
        if let Some(t) = text
            && !t.trim().is_empty() {
                self.leaf(tag, t);
            }
    }
    /// textType / richContentType: <tag><dcc:content lang="..">text</dcc:content></tag>
    fn text(&mut self, tag: &str, text: &str) {
        self.text_ref(tag, text, None);
    }
    fn text_ref(&mut self, tag: &str, text: &str, ref_type: Option<&str>) {
        let lang = self.lang.clone();
        match ref_type {
            Some(r) => self.open(tag, &[("refType", r)]),
            None => self.open(tag, &[]),
        }
        self.pad();
        self.s.push_str(&format!("<dcc:content lang=\"{}\">{}</dcc:content>\n", c14n_attr(&lang), c14n_text(text.trim())));
        self.close(tag);
    }
}

fn rep(v: &str, n: usize) -> String {
    vec![v; n].join(" ")
}

pub fn emit(c: &Cert) -> String {
    let job = c.job;
    let core = &job.core;
    let mut w = W { s: String::new(), depth: 0, lang: c.lang.clone() };
    w.s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    w.open(
        "dcc:digitalCalibrationCertificate",
        &[
            ("xmlns:dcc", "https://ptb.de/dcc"),
            ("xmlns:si", "https://ptb.de/si"),
            ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
            ("schemaVersion", "3.3.0"),
            ("xsi:schemaLocation", "https://ptb.de/dcc https://ptb.de/dcc/v3.3.0/dcc.xsd"),
        ],
    );

    // ================= administrativeData
    w.open("dcc:administrativeData", &[]);

    w.open("dcc:dccSoftware", &[]);
    w.open("dcc:software", &[]);
    w.text("dcc:name", "dcc-builder");
    w.leaf("dcc:release", env!("CARGO_PKG_VERSION"));
    w.close("dcc:software");
    w.close("dcc:dccSoftware");

    w.open("dcc:coreData", &[]);
    w.leaf("dcc:countryCodeISO3166_1", &core.country);
    for l in &core.languages {
        w.leaf("dcc:usedLangCodeISO639_1", l);
    }
    for l in &c.mandatory {
        w.leaf("dcc:mandatoryLangCodeISO639_1", l);
    }
    w.leaf("dcc:uniqueIdentifier", &core.id);
    if let Some(r) = &core.receipt_date {
        w.leaf("dcc:receiptDate", &d(r));
    }
    w.leaf("dcc:beginPerformanceDate", &d(&core.begin_date));
    w.leaf("dcc:endPerformanceDate", &d(&core.end_date));
    w.leaf("dcc:performanceLocation", &core.location);
    w.close("dcc:coreData");

    w.open("dcc:items", &[]);
    for it in &c.items {
        w.open("dcc:item", &[]);
        w.text("dcc:name", &it.name);
        if let Some(desc) = &it.description {
            w.text("dcc:description", desc);
        }
        if let Some(m) = &it.manufacturer {
            w.open("dcc:manufacturer", &[]);
            w.text("dcc:name", m);
            w.close("dcc:manufacturer");
        }
        w.opt("dcc:model", &it.model);
        identifications(&mut w, &it.ids);
        w.close("dcc:item");
    }
    w.close("dcc:items");

    w.open("dcc:calibrationLaboratory", &[]);
    w.opt("dcc:calibrationLaboratoryCode", &job.laboratory.accreditation_code);
    contact(&mut w, "dcc:contact", &job.laboratory);
    w.close("dcc:calibrationLaboratory");

    w.open("dcc:respPersons", &[]);
    for p in &job.persons {
        w.open("dcc:respPerson", &[]);
        w.open("dcc:person", &[]);
        w.text("dcc:name", &p.name);
        w.opt("dcc:eMail", &p.email);
        w.close("dcc:person");
        w.opt("dcc:role", &p.role);
        if p.main_signer {
            w.leaf("dcc:mainSigner", "true");
        }
        w.close("dcc:respPerson");
    }
    w.close("dcc:respPersons");

    contact(&mut w, "dcc:customer", &job.customer);

    if !job.statements.is_empty() {
        w.open("dcc:statements", &[]);
        for st in &job.statements {
            match &st.ref_type {
                Some(r) => w.open("dcc:statement", &[("refType", r)]),
                None => w.open("dcc:statement", &[]),
            }
            for n in st.norms.iter().filter(|n| !n.trim().is_empty()) {
                w.leaf("dcc:norm", n);
            }
            w.text("dcc:declaration", &st.text);
            w.close("dcc:statement");
        }
        w.close("dcc:statements");
    }
    w.close("dcc:administrativeData");

    // ================= measurementResults
    w.open("dcc:measurementResults", &[]);
    for r in &c.results {
        let s = r.spec;
        w.open("dcc:measurementResult", &[]);
        w.text("dcc:name", &s.name);
        if let Some(desc) = &s.description {
            w.text("dcc:description", desc);
        }
        if !s.methods.is_empty() {
            w.open("dcc:usedMethods", &[]);
            for m in &s.methods {
                match &m.ref_type {
                    Some(rt) => w.open("dcc:usedMethod", &[("refType", rt)]),
                    None => w.open("dcc:usedMethod", &[]),
                }
                w.text("dcc:name", &m.name);
                if let Some(desc) = &m.description {
                    w.text("dcc:description", desc);
                }
                for n in m.norms.iter().filter(|n| !n.trim().is_empty()) {
                    w.leaf("dcc:norm", n);
                }
                w.close("dcc:usedMethod");
            }
            w.close("dcc:usedMethods");
        }
        if !s.equipment.is_empty() {
            w.open("dcc:measuringEquipments", &[]);
            for eq in &s.equipment {
                w.open("dcc:measuringEquipment", &[]);
                w.text("dcc:name", &eq.name);
                let mut desc = vec![];
                if let Some(cn) = &eq.certificate {
                    desc.push(format!("Calibration certificate {cn}"));
                }
                if let Some(v) = &eq.valid_until {
                    desc.push(format!("valid until {}", d(v)));
                }
                if !desc.is_empty() {
                    w.text("dcc:description", &desc.join(", "));
                }
                if let Some(m) = &eq.manufacturer {
                    w.open("dcc:manufacturer", &[]);
                    w.text("dcc:name", m);
                    w.close("dcc:manufacturer");
                }
                w.opt("dcc:model", &eq.model);
                if let Some(sn) = &eq.serial {
                    identifications(
                        &mut w,
                        &[crate::model::Identification {
                            issuer: "manufacturer".into(),
                            value: sn.clone(),
                            name: Some("Serial number".into()),
                        }],
                    );
                }
                w.close("dcc:measuringEquipment");
            }
            w.close("dcc:measuringEquipments");
        }
        if !s.conditions.is_empty() {
            w.open("dcc:influenceConditions", &[]);
            for cn in &s.conditions {
                match &cn.ref_type {
                    Some(rt) => w.open("dcc:influenceCondition", &[("refType", rt)]),
                    None => w.open("dcc:influenceCondition", &[]),
                }
                w.text("dcc:name", &cn.name);
                w.open("dcc:data", &[]);
                w.open("dcc:quantity", &[]);
                w.open("si:real", &[]);
                w.leaf("si:value", &cn.value.text());
                w.leaf("si:unit", cn.unit.trim());
                if let Some(u) = &cn.uncertainty {
                    let k = cn.coverage_factor.as_ref().map(|n| n.text()).unwrap_or_else(|| r.k.clone());
                    let p = cn.coverage_probability.as_ref().map(|n| n.text()).unwrap_or_else(|| r.p.clone());
                    w.open("si:measurementUncertaintyUnivariate", &[]);
                    w.open("si:expandedMU", &[]);
                    w.leaf("si:valueExpandedMU", &u.text());
                    w.leaf("si:coverageFactor", &k);
                    w.leaf("si:coverageProbability", &p);
                    w.close("si:expandedMU");
                    w.close("si:measurementUncertaintyUnivariate");
                }
                w.close("si:real");
                w.close("dcc:quantity");
                w.close("dcc:data");
                w.close("dcc:influenceCondition");
            }
            w.close("dcc:influenceConditions");
        }

        w.open("dcc:results", &[]);
        match &s.ref_type {
            Some(rt) => w.open("dcc:result", &[("refType", rt)]),
            None => w.open("dcc:result", &[]),
        }
        w.text("dcc:name", &s.name);
        w.open("dcc:data", &[]);
        w.open("dcc:list", &[]);
        for col in &r.cols {
            if col.role == Role::Uncertainty && col.attached {
                continue; // carried inside the quantities it belongs to
            }
            let n = col.values.len();
            match &col.ref_type {
                Some(rt) => w.open("dcc:quantity", &[("refType", rt)]),
                None => w.open("dcc:quantity", &[]),
            }
            w.text("dcc:name", &col.label);
            w.open("si:realListXMLList", &[]);
            w.leaf("si:valueXMLList", &col.values.join(" "));
            w.leaf("si:unitXMLList", &rep(&col.unit, n));
            if let Some(ui) = col.unc {
                let u = &r.cols[ui];
                w.open("si:measurementUncertaintyUnivariateXMLList", &[]);
                w.open("si:expandedMUXMLList", &[]);
                w.leaf("si:valueExpandedMUXMLList", &u.values.join(" "));
                w.leaf("si:coverageFactorXMLList", &rep(&r.k, n));
                w.leaf("si:coverageProbabilityXMLList", &rep(&r.p, n));
                w.close("si:expandedMUXMLList");
                w.close("si:measurementUncertaintyUnivariateXMLList");
            }
            w.close("si:realListXMLList");
            w.close("dcc:quantity");
        }
        w.close("dcc:list");
        w.close("dcc:data");
        w.close("dcc:result");
        w.close("dcc:results");
        w.close("dcc:measurementResult");
    }
    w.close("dcc:measurementResults");
    w.close("dcc:digitalCalibrationCertificate");
    w.s
}

fn identifications(w: &mut W, ids: &[crate::model::Identification]) {
    w.open("dcc:identifications", &[]);
    for id in ids {
        w.open("dcc:identification", &[]);
        w.leaf("dcc:issuer", &id.issuer);
        w.leaf("dcc:value", &id.value);
        if let Some(n) = &id.name {
            w.text("dcc:name", n);
        }
        w.close("dcc:identification");
    }
    w.close("dcc:identifications");
}

fn contact(w: &mut W, tag: &str, c: &crate::model::Contact) {
    w.open(tag, &[]);
    w.text("dcc:name", &c.name);
    w.opt("dcc:eMail", &c.email);
    w.opt("dcc:phone", &c.phone);
    w.open("dcc:location", &[]);
    w.opt("dcc:city", &c.city);
    w.opt("dcc:countryCode", &c.country_code);
    w.opt("dcc:postCode", &c.post_code);
    w.opt("dcc:state", &c.state);
    w.opt("dcc:street", &c.street);
    w.opt("dcc:streetNo", &c.street_no);
    w.close("dcc:location");
    w.close(tag);
}
