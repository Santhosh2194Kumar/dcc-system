//! Turns a parsed Job into a resolved certificate (tables parsed, derived columns
//! computed, uncertainties attached) and collects diagnostics.

use crate::expr;
use crate::model::*;
use crate::units;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Level {
    Error,
    Warning,
}

#[derive(Debug, Clone)]
pub struct Diag {
    pub level: Level,
    pub at: String,
    pub msg: String,
}

#[derive(Default)]
pub struct Diags(pub Vec<Diag>);

impl Diags {
    fn err(&mut self, at: impl Into<String>, msg: impl Into<String>) {
        self.0.push(Diag { level: Level::Error, at: at.into(), msg: msg.into() });
    }
    fn warn(&mut self, at: impl Into<String>, msg: impl Into<String>) {
        self.0.push(Diag { level: Level::Warning, at: at.into(), msg: msg.into() });
    }
    pub fn has_errors(&self) -> bool {
        self.0.iter().any(|d| d.level == Level::Error)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Role {
    Nominal,
    Reference,
    Measured,
    Error,
    Uncertainty,
    Other,
}

impl Role {
    fn parse(s: &str) -> Option<Role> {
        Some(match s.to_ascii_lowercase().as_str() {
            "nominal" => Role::Nominal,
            "reference" | "standard" | "applied" => Role::Reference,
            "measured" | "indicated" | "reading" => Role::Measured,
            "error" | "deviation" | "correction" => Role::Error,
            "uncertainty" | "u" => Role::Uncertainty,
            "other" => Role::Other,
            _ => return None,
        })
    }
    fn infer(name: &str) -> Role {
        let n = name.to_ascii_lowercase();
        if n == "u" || n.starts_with("unc") {
            Role::Uncertainty
        } else if n.starts_with("nom") {
            Role::Nominal
        } else if n.starts_with("ref") || n.starts_with("std") || n.starts_with("appl") {
            Role::Reference
        } else if n.starts_with("ind") || n.starts_with("meas") || n.starts_with("read") || n == "uuc" {
            Role::Measured
        } else if n.starts_with("err") || n.starts_with("dev") || n.starts_with("corr") {
            Role::Error
        } else {
            Role::Other
        }
    }
    pub fn default_ref_type(self) -> Option<&'static str> {
        match self {
            Role::Nominal => Some("basic_nominalValue"),
            Role::Reference => Some("basic_referenceValue"),
            Role::Measured => Some("basic_measuredValue"),
            Role::Error => Some("basic_measurementError"),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Role::Nominal => "Nominal value",
            Role::Reference => "Reference value",
            Role::Measured => "Measured value",
            Role::Error => "Measurement error",
            Role::Uncertainty => "Expanded uncertainty",
            Role::Other => "Value",
        }
    }
}

pub struct RCol {
    pub name: String,
    pub label: String,
    pub unit: String,
    pub role: Role,
    pub ref_type: Option<String>,
    pub values: Vec<String>,
    /// index of the uncertainty column that belongs to this column
    pub unc: Option<usize>,
    /// uncertainty column that is attached to at least one quantity
    pub attached: bool,
}

pub struct RResult<'a> {
    pub spec: &'a ResultSpec,
    pub cols: Vec<RCol>,
    pub k: String,
    pub p: String,
}

pub struct RItem {
    pub name: String,
    pub description: Option<String>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub ids: Vec<Identification>,
}

pub struct Cert<'a> {
    pub job: &'a Job,
    pub items: Vec<RItem>,
    pub results: Vec<RResult<'a>>,
    pub mandatory: Vec<String>,
    pub lang: String,
}

pub fn d(dt: &toml::value::Datetime) -> String {
    dt.to_string()
}

fn sig_digits(s: &str) -> usize {
    let mant = s.split(['e', 'E']).next().unwrap_or(s);
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.trim_start_matches('0').len().max(1)
}


/// Strict D-SI decimal: [-+]?((\d*\.\d+)|(\d+\.\d*)|(\d+\.?))([Ee][-+]?\d+)?  (NaN/inf rejected)
pub fn is_decimal(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let (mut int_d, mut frac_d) = (0, 0);
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        int_d += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            frac_d += 1;
        }
    }
    if int_d + frac_d == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let s0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == s0 {
            return false;
        }
    }
    i == b.len() && s.parse::<f64>().map(|v| v.is_finite()).unwrap_or(false)
}

fn num(s: &str) -> Option<f64> {
    if is_decimal(s) { s.parse().ok() } else { None }
}

const LOCATIONS: &[&str] = &["laboratory", "customer", "laboratoryBranch", "customerBranch", "other"];
const ISSUERS: &[&str] = &["manufacturer", "calibrationLaboratory", "customer", "owner", "other"];

fn contact_has_location(c: &Contact) -> bool {
    [&c.street, &c.street_no, &c.post_code, &c.city, &c.state, &c.country_code]
        .iter()
        .any(|f| f.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false))
}

pub fn resolve(job: &Job) -> (Cert<'_>, Diags) {
    let mut dg = Diags::default();
    let c = &job.core;

    // ---- core data
    if job.schema != "3.3.0" {
        dg.warn("schema", format!("dcc-builder emits DCC 3.3.0 structure; schema = \"{}\" is ignored", job.schema));
    }
    if c.id.trim().is_empty() {
        dg.err("core.id", "certificate number (uniqueIdentifier) is empty");
    }
    if !(c.country.len() == 2 && c.country.chars().all(|ch| ch.is_ascii_uppercase())) {
        dg.err("core.country", format!("'{}' is not an ISO 3166-1 alpha-2 code (e.g. IN)", c.country));
    }
    if c.languages.is_empty() {
        dg.err("core.languages", "at least one ISO 639-1 language code is required");
    }
    for l in c.languages.iter().chain(c.mandatory_languages.iter()) {
        if !(l.len() == 2 && l.chars().all(|ch| ch.is_ascii_lowercase())) {
            dg.err("core.languages", format!("'{l}' is not an ISO 639-1 code (e.g. en)"));
        }
    }
    let mandatory = if c.mandatory_languages.is_empty() {
        c.languages.iter().take(1).cloned().collect()
    } else {
        c.mandatory_languages.clone()
    };
    for m in &mandatory {
        if !c.languages.contains(m) {
            dg.err("core.mandatory_languages", format!("'{m}' is not in languages"));
        }
    }
    let (b, e) = (d(&c.begin_date), d(&c.end_date));
    if b > e {
        dg.err("core", format!("begin_date {b} is after end_date {e}"));
    }
    if let Some(r) = &c.receipt_date
        && d(r) > b {
            dg.err("core.receipt_date", format!("item received {} after calibration began {b}", d(r)));
        }
    if let Some(i) = &c.issue_date
        && d(i) < e {
            dg.err("core.issue_date", format!("issued {} before calibration ended {e}", d(i)));
        }
    if !LOCATIONS.contains(&c.location.as_str()) {
        dg.err("core.location", format!("'{}' must be one of {}", c.location, LOCATIONS.join(", ")));
    }

    // ---- parties
    for (at, ct) in [("laboratory", &job.laboratory), ("customer", &job.customer)] {
        if ct.name.trim().is_empty() {
            dg.err(at, "name is empty");
        }
        if !contact_has_location(ct) {
            dg.err(at, "address needed: give at least one of street, city, post_code, state, country_code (DCC requires a location)");
        }
    }
    if job.laboratory.accreditation_code.is_none() {
        dg.warn("laboratory", "no accreditation_code given");
    }
    for p in &job.persons {
        if p.name.trim().is_empty() {
            dg.err("persons", "a person has an empty name");
        }
    }
    for (n, st) in job.statements.iter().enumerate() {
        if st.text.trim().is_empty() {
            dg.err(format!("statements[{n}]"), "statement text is empty");
        }
    }
    if job.persons.is_empty() {
        dg.err("persons", "at least one responsible person is required");
    }
    let mains = job.persons.iter().filter(|p| p.main_signer).count();
    if !job.persons.is_empty() && mains != 1 {
        dg.warn("persons", format!("{mains} main signers; normally exactly one person has main_signer = true"));
    }

    // ---- items
    if job.items.is_empty() {
        dg.err("items", "at least one calibration item is required");
    }
    let mut items = vec![];
    for (n, it) in job.items.iter().enumerate() {
        let at = format!("items[{n}] '{}'", it.name);
        if it.name.trim().is_empty() {
            dg.err(&at, "item name is empty");
        }
        let mut ids = vec![];
        if let Some(s) = &it.serial {
            ids.push(Identification { issuer: "manufacturer".into(), value: s.clone(), name: Some("Serial number".into()) });
        }
        if let Some(s) = &it.customer_id {
            ids.push(Identification { issuer: "customer".into(), value: s.clone(), name: Some("Customer ID".into()) });
        }
        ids.extend(it.identifications.iter().cloned());
        if ids.is_empty() {
            dg.err(&at, "needs a serial, customer_id or identifications entry (DCC requires one)");
        }
        for id in &ids {
            if id.value.trim().is_empty() {
                dg.err(&at, format!("identification ({}) has an empty value", id.issuer));
            }
            if !ISSUERS.contains(&id.issuer.as_str()) {
                dg.err(&at, format!("identification issuer '{}' must be one of {}", id.issuer, ISSUERS.join(", ")));
            }
        }
        items.push(RItem {
            name: it.name.clone(),
            description: it.description.clone(),
            manufacturer: it.manufacturer.clone(),
            model: it.model.clone(),
            ids,
        });
    }

    // ---- results
    if job.results.is_empty() {
        dg.err("results", "no measurement results");
    }
    let mut results = vec![];
    for (rn, r) in job.results.iter().enumerate() {
        let at = format!("results[{rn}] '{}'", r.name);
        if r.name.trim().is_empty() {
            dg.err(&at, "result name is empty");
        }
        for m in &r.methods {
            if m.name.trim().is_empty() {
                dg.err(&at, "a method has an empty name");
            }
        }
        for e in &r.equipment {
            if e.name.trim().is_empty() {
                dg.err(&at, "an equipment entry has an empty name");
            }
        }
        for c in &r.conditions {
            if c.name.trim().is_empty() {
                dg.err(&at, "a condition has an empty name");
            }
        }
        results.push(resolve_result(r, &at, &e, &mut dg));
    }

    let lang = mandatory.first().cloned().unwrap_or_else(|| "en".into());
    (Cert { job, items, results, mandatory, lang }, dg)
}

fn resolve_result<'a>(r: &'a ResultSpec, at: &str, end: &str, dg: &mut Diags) -> RResult<'a> {
    // equipment validity
    for eq in &r.equipment {
        match &eq.valid_until {
            Some(v) if d(v).as_str() < end => dg.err(
                format!("{at} equipment '{}'", eq.name),
                format!("calibration expired {} before this calibration ended {end}", d(v)),
            ),
            None => dg.warn(format!("{at} equipment '{}'", eq.name), "no valid_until (calibration due date) given"),
            _ => {}
        }
        if eq.certificate.is_none() {
            dg.warn(format!("{at} equipment '{}'", eq.name), "no certificate number for traceability");
        }
    }
    for cnd in &r.conditions {
        let cat = format!("{at} condition '{}'", cnd.name);
        if let Err(m) = units::check(&cnd.unit) {
            dg.err(&cat, m);
        }
        if num(&cnd.value.text()).is_none() {
            dg.err(&cat, format!("value '{}' is not a decimal number", cnd.value.text()));
        }
        if let Some(u) = &cnd.uncertainty {
            match num(&u.text()) {
                Some(x) if x > 0.0 => {}
                _ => dg.err(&cat, format!("uncertainty '{}' must be a positive decimal number", u.text())),
            }
        }
        for (what, v) in [("coverage_factor", &cnd.coverage_factor), ("coverage_probability", &cnd.coverage_probability)] {
            if let Some(v) = v
                && num(&v.text()).is_none() {
                    dg.err(&cat, format!("{what} '{}' is not a decimal number", v.text()));
                }
        }
        if cnd.uncertainty.is_some() && cnd.coverage_factor.is_none() && r.coverage_factor.is_none() {
            dg.warn(&cat, "uncertainty given without coverage_factor; using k = 2");
        }
    }
    if r.methods.is_empty() {
        dg.warn(at, "no calibration method stated");
    }

    let k = r.coverage_factor.as_ref().map(|n| n.text()).unwrap_or_else(|| "2".into());
    let p = r.coverage_probability.as_ref().map(|n| n.text()).unwrap_or_else(|| "0.95".into());
    if num(&k).map(|v| v <= 0.0).unwrap_or(true) {
        dg.err(at, format!("coverage_factor '{k}' must be a positive number"));
    }
    if num(&p).map(|v| !(v > 0.0 && v < 1.0)).unwrap_or(true) {
        dg.err(at, format!("coverage_probability '{p}' must be between 0 and 1 (e.g. 0.95)"));
    }

    // columns
    let mut cols: Vec<RCol> = vec![];
    for c in &r.columns {
        let cat = format!("{at} column '{}'", c.name);
        if !c.name.chars().all(|ch| ch.is_alphanumeric() || ch == '_') || c.name.is_empty() {
            dg.err(&cat, "column names must be one word (letters, digits, _)");
        }
        if cols.iter().any(|x| x.name == c.name) {
            dg.err(&cat, "duplicate column name");
        }
        if let Err(m) = units::check(&c.unit) {
            dg.err(&cat, m);
        }
        let role = match &c.role {
            Some(s) => Role::parse(s).unwrap_or_else(|| {
                dg.err(&cat, format!("unknown role '{s}' (nominal, reference, measured, error, uncertainty, other)"));
                Role::Other
            }),
            None => Role::infer(&c.name),
        };
        if c.applies_to.is_some() && role != Role::Uncertainty {
            dg.err(&cat, "applies_to is only for uncertainty columns");
        }
        cols.push(RCol {
            name: c.name.clone(),
            label: c.label.clone().unwrap_or_else(|| role.label().to_string()),
            unit: c.unit.trim().to_string(),
            role,
            ref_type: c.ref_type.clone().or_else(|| role.default_ref_type().map(String::from)),
            values: vec![],
            unc: None,
            attached: false,
        });
    }

    // table
    let lines: Vec<&str> = r
        .table
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .collect();
    let tat = format!("{at} table");
    if lines.is_empty() {
        dg.err(&tat, "table is empty");
        return RResult { spec: r, cols, k, p };
    }
    let header: Vec<&str> = lines[0].split_whitespace().collect();
    for h in &header {
        match r.columns.iter().find(|c| c.name == *h) {
            None => dg.err(&tat, format!("header '{h}' is not a declared column")),
            Some(c) if c.derive.is_some() => dg.err(&tat, format!("'{h}' is derived; leave it out of the table")),
            _ => {}
        }
    }
    for c in &r.columns {
        if c.derive.is_none() && !header.contains(&c.name.as_str()) {
            dg.err(&tat, format!("column '{}' has no data in the table header", c.name));
        }
    }
    let rows: Vec<Vec<&str>> = lines[1..].iter().map(|l| l.split_whitespace().collect()).collect();
    if rows.is_empty() {
        dg.err(&tat, "table has a header but no measurement rows");
    }
    for (i, row) in rows.iter().enumerate() {
        if row.len() != header.len() {
            dg.err(&tat, format!("row {} has {} values, header has {}", i + 1, row.len(), header.len()));
            continue;
        }
        for (h, v) in header.iter().zip(row) {
            if num(v).is_none() {
                dg.err(&tat, format!("row {}: '{v}' in column '{h}' is not a decimal number", i + 1));
            }
            if let Some(c) = cols.iter_mut().find(|c| c.name == *h) {
                c.values.push(v.to_string());
            }
        }
    }
    if dg.0.iter().any(|x| x.level == Level::Error && x.at.starts_with(at)) {
        return RResult { spec: r, cols, k, p };
    }

    // derived columns, in declaration order
    let nrows = rows.len();
    for (ci, c) in r.columns.iter().enumerate() {
        let Some(src) = &c.derive else { continue };
        let cat = format!("{at} column '{}'", c.name);
        match expr::refs(src) {
            Err(m) => {
                dg.err(&cat, format!("derive: {m}"));
                continue;
            }
            Ok(refs) => {
                for rf in refs {
                    match cols.iter().position(|x| x.name == rf) {
                        None => dg.err(&cat, format!("derive refers to unknown column '{rf}'")),
                        Some(p) if r.columns[p].derive.is_some() && p >= ci => {
                            dg.err(&cat, format!("derive uses '{rf}', which is derived later; reorder the columns"))
                        }
                        _ => {}
                    }
                }
            }
        }
        let mut vals = vec![];
        for row in 0..nrows {
            let get = |n: &str| {
                cols.iter()
                    .find(|x| x.name == n)
                    .and_then(|x| x.values.get(row))
                    .and_then(|v| num(v).map(|f| (f, expr::decimals_of(v))))
            };
            match expr::eval(src, &get, c.decimals) {
                Ok(v) => vals.push(v),
                Err(m) => {
                    dg.err(&cat, format!("row {}: {m}", row + 1));
                    break;
                }
            }
        }
        cols[ci].values = vals;
    }

    // uncertainty attachment
    for ui in 0..cols.len() {
        if cols[ui].role != Role::Uncertainty {
            continue;
        }
        let cat = format!("{at} column '{}'", cols[ui].name);
        for v in &cols[ui].values {
            match num(v) {
                Some(x) if x <= 0.0 => dg.err(&cat, format!("expanded uncertainty {v} must be > 0")),
                _ => {}
            }
            if sig_digits(v) > 2 {
                dg.warn(&cat, format!("{v} has more than two significant digits (GUM 7.2.6)"));
                break;
            }
        }
        let targets: Vec<usize> = match &r.columns[ui].applies_to {
            Some(names) => names
                .iter()
                .filter_map(|n| {
                    let p = cols.iter().position(|x| &x.name == n);
                    if p.is_none() {
                        dg.err(&cat, format!("applies_to: unknown column '{n}'"));
                    }
                    p
                })
                .collect(),
            None => (0..cols.len())
                .filter(|&i| matches!(cols[i].role, Role::Measured | Role::Error))
                .collect(),
        };
        for t in targets {
            if cols[t].unit != cols[ui].unit {
                dg.err(&cat, format!("unit {} differs from '{}' unit {}", cols[ui].unit, cols[t].name, cols[t].unit));
            }
            if cols[t].unc.is_some() {
                dg.err(&cat, format!("'{}' already has an uncertainty column", cols[t].name));
            }
            cols[t].unc = Some(ui);
            cols[ui].attached = true;
        }
        if !cols[ui].attached {
            dg.warn(&cat, "not attached to any measured/error column; emitted as a plain quantity");
        }
    }
    for c in &cols {
        if matches!(c.role, Role::Measured | Role::Error) && c.unc.is_none() {
            dg.warn(
                format!("{at} column '{}'", c.name),
                "no measurement uncertainty attached (ISO/IEC 17025 7.8.4.1 c)",
            );
        }
    }
    RResult { spec: r, cols, k, p }
}
