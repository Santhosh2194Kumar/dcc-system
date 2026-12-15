//! Reads the DCC Excel data-entry template (.xlsx) into the same Job model as a TOML job.
//! Only input cells are read — never formula results — so the certificate does not depend
//! on Excel having recalculated the workbook.

use crate::model::*;
use calamine::{open_workbook_auto, Data, Range, Reader};
use std::collections::HashMap;
use std::path::Path;

pub const SUPPORTED_TEMPLATE: &str = "2";

pub struct XlsxJob {
    pub job: Job,
    pub warnings: Vec<String>,
    pub template_version: String,
}

fn text(d: Option<&Data>, warn: &mut Vec<String>, at: &str, digits_matter: bool) -> String {
    match d {
        None | Some(Data::Empty) => String::new(),
        Some(Data::String(s)) => s.trim().to_string(),
        Some(Data::Float(f)) => {
            if digits_matter {
                warn.push(format!("{at}: stored as a number in Excel; trailing zeros may be lost. Format the cell as Text and retype."));
            }
            let s = format!("{f}");
            s
        }
        Some(Data::Int(i)) => i.to_string(),
        Some(Data::Bool(b)) => if *b { "Yes".into() } else { "No".into() },
        Some(Data::DateTime(dt)) => {
            let (y, m, d, ..) = dt.to_ymd_hms_milli(); // handles the 1900 and 1904 date systems
            format!("{y:04}-{m:02}-{d:02}")
        }
        Some(Data::DateTimeIso(s)) => s.chars().take(10).collect(),
        Some(Data::DurationIso(s)) => s.clone(),
        Some(Data::Error(e)) => format!("#ERROR {e:?}"),
        #[allow(unreachable_patterns)]
        Some(other) => other.to_string(),
    }
}

/// 1-based (row, col) cell access in sheet coordinates.
fn cell(r: &Range<Data>, row: u32, col: u32) -> Option<&Data> {
    r.get_value((row - 1, col - 1))
}

fn last_row(r: &Range<Data>) -> u32 {
    r.end().map(|(row, _)| row + 1).unwrap_or(0)
}

fn date(s: &str, at: &str) -> Result<Option<toml::value::Datetime>, String> {
    if s.is_empty() {
        return Ok(None);
    }
    s.parse::<toml::value::Datetime>()
        .map(Some)
        .map_err(|_| format!("{at}: '{s}' is not a date (use a real Excel date or yyyy-mm-dd)"))
}

fn opt(s: String) -> Option<String> {
    if s.trim().is_empty() { None } else { Some(s) }
}

pub fn read(path: &Path) -> Result<XlsxJob, String> {
    let mut wb = open_workbook_auto(path).map_err(|e| format!("cannot open workbook: {e}"))?;
    let mut sheet = |name: &str| -> Result<Range<Data>, String> {
        wb.worksheet_range(name)
            .map_err(|_| format!("sheet '{name}' not found — is this the DCC template?"))
    };
    let readme = sheet("ReadMe")?;
    let cert = sheet("Certificate")?;
    let persons = sheet("Persons")?;
    let statements = sheet("Statements")?;
    let equipment = sheet("Equipment")?;
    let results = sheet("Results")?;
    let meas = sheet("Measurements")?;
    let mut w = vec![];

    // ---- template version
    let mut version = String::new();
    for row in 1..=last_row(&readme).min(10) {
        let t = text(cell(&readme, row, 1), &mut w, "ReadMe", false);
        if let Some(v) = t.strip_prefix("Template version:") {
            version = v.trim().to_string();
        }
    }
    if version.is_empty() {
        return Err("no 'Template version:' line on the ReadMe sheet — use the DCC template version 2.x".into());
    }
    if version.split('.').next() != Some(SUPPORTED_TEMPLATE) {
        return Err(format!("template version {version} is not supported by this dcc-builder (needs {SUPPORTED_TEMPLATE}.x)"));
    }

    // ---- Certificate sheet: label -> value, labels qualified by section header
    let mut kv: HashMap<String, String> = HashMap::new();
    let mut section = String::new();
    for row in 4..=last_row(&cert) {
        let label = text(cell(&cert, row, 1), &mut w, "", false);
        if label.is_empty() {
            continue;
        }
        if label.chars().all(|c| !c.is_lowercase()) && label.chars().any(|c| c.is_alphabetic()) {
            section = label; // LABORATORY, CUSTOMER, ...
            continue;
        }
        let digits = section == "ENVIRONMENTAL CONDITIONS";
        let v = text(cell(&cert, row, 2), &mut w, &format!("Certificate!B{row} ({label})"), digits);
        kv.insert(format!("{section}|{label}"), v);
    }
    let g = |sec: &str, label: &str| kv.get(&format!("{sec}|{label}")).cloned().unwrap_or_default();
    let need = |sec: &str, label: &str| -> Result<String, String> {
        kv.get(&format!("{sec}|{label}"))
            .cloned()
            .ok_or_else(|| format!("Certificate sheet: row '{label}' not found — template altered?"))
    };

    let contact = |sec: &str, name_label: &str, code: Option<String>| -> Result<Contact, String> {
        Ok(Contact {
            name: need(sec, name_label)?,
            accreditation_code: code,
            email: opt(g(sec, "Email")),
            phone: opt(g(sec, "Phone")),
            street: opt(g(sec, "Street")),
            street_no: opt(g(sec, "Street number")),
            post_code: opt(g(sec, "Post code")),
            city: opt(g(sec, "City")),
            state: opt(g(sec, "State")),
            country_code: opt(g(sec, "Country code")),
        })
    };

    let core = Core {
        id: need("", "Certificate number")?,
        country: need("", "Country (ISO 3166-1)")?,
        languages: vec![need("", "Language (ISO 639-1)")?],
        mandatory_languages: vec![],
        receipt_date: date(&g("", "Date of receipt"), "Date of receipt")?,
        begin_date: date(&need("", "Calibration start date")?, "Calibration start date")?
            .ok_or("Calibration start date is empty")?,
        end_date: date(&need("", "Calibration end date")?, "Calibration end date")?
            .ok_or("Calibration end date is empty")?,
        issue_date: date(&g("", "Date of issue"), "Date of issue")?,
        location: need("", "Place of calibration")?,
        title: Some("Calibration Certificate".into()),
    };
    let laboratory = contact("LABORATORY", "Laboratory name", opt(g("LABORATORY", "Accreditation code")))?;
    let customer = contact("CUSTOMER", "Customer name", None)?;

    let it = "ITEM CALIBRATED";
    let items = vec![Item {
        name: need(it, "Item name")?,
        description: opt(g(it, "Description")),
        manufacturer: opt(g(it, "Manufacturer")),
        model: opt(g(it, "Model")),
        serial: opt(g(it, "Serial number")),
        customer_id: opt(g(it, "Customer ID")),
        identifications: vec![],
    }];

    // ---- Persons
    let mut ps = vec![];
    for row in 4..=last_row(&persons) {
        let name = text(cell(&persons, row, 1), &mut w, "", false);
        let role = text(cell(&persons, row, 2), &mut w, "", false);
        let main = text(cell(&persons, row, 3), &mut w, "", false);
        if name.is_empty() && role.is_empty() {
            continue;
        }
        ps.push(Person { name, role: opt(role), main_signer: main.eq_ignore_ascii_case("yes"), email: None });
    }

    // ---- Statements
    let mut sts = vec![];
    for row in 4..=last_row(&statements) {
        let head = text(cell(&statements, row, 1), &mut w, "", false);
        let body = text(cell(&statements, row, 2), &mut w, "", false);
        let rt = text(cell(&statements, row, 3), &mut w, "", false);
        let norm = text(cell(&statements, row, 4), &mut w, "", false);
        if body.is_empty() && head.is_empty() {
            continue;
        }
        sts.push(Statement { name: opt(head), ref_type: opt(rt), norms: opt(norm).into_iter().collect(), text: body });
    }

    // ---- Equipment (applies to every result)
    type EqRow = (String, Option<String>, Option<String>, Option<String>, Option<String>, Option<toml::value::Datetime>);
    let mut eqs: Vec<EqRow> = vec![];
    for row in 4..=last_row(&equipment) {
        let v: Vec<String> = (1..=6).map(|c| text(cell(&equipment, row, c), &mut w, "", false)).collect();
        if v.iter().all(|s| s.is_empty()) {
            continue;
        }
        eqs.push((v[0].clone(), opt(v[1].clone()), opt(v[2].clone()), opt(v[3].clone()), opt(v[4].clone()),
                  date(&v[5], &format!("Equipment!F{row}"))?));
    }

    // ---- Conditions (apply to every result)
    let env = "ENVIRONMENTAL CONDITIONS";
    let ck = opt(g(env, "Coverage factor k for conditions"));
    let cp = opt(g(env, "Coverage probability p for conditions"));
    let mut conds_src = vec![];
    for (val_l, u_l, name, unit, rt) in [
        ("Ambient temperature (°C)", "Temperature expanded uncertainty (°C)", "Ambient temperature", "\\degreecelsius", "basic_temperature"),
        ("Relative humidity (%)", "Humidity expanded uncertainty (%)", "Relative humidity", "\\percent", "basic_relativeHumidity"),
    ] {
        let v = g(env, val_l);
        if !v.is_empty() {
            conds_src.push((name, v, unit, opt(g(env, u_l)), rt));
        }
    }

    // ---- Measurements grouped by result name (rows 5..)
    let mut points: Vec<(String, String, String, String, u32)> = vec![];
    for row in 5..=last_row(&meas) {
        let v: Vec<String> = (1..=4)
            .map(|c| text(cell(&meas, row, c), &mut w, &format!("Measurements row {row}"), c > 1))
            .collect();
        if v.iter().all(|s| s.is_empty()) {
            continue;
        }
        points.push((v[0].clone(), v[1].clone(), v[2].clone(), v[3].clone(), row));
    }

    // ---- Results
    let mut rs = vec![];
    for row in 4..=last_row(&results) {
        let v: Vec<String> = (1..=6).map(|c| text(cell(&results, row, c), &mut w, "", false)).collect();
        if v[0].is_empty() {
            continue;
        }
        let name = v[0].clone();
        let mine: Vec<_> = points.iter().filter(|p| p.0 == name).collect();
        let mut table = String::from("nominal indicated U\n");
        for p in &mine {
            let cellv = |s: &str| if s.is_empty() { "?".to_string() } else { s.replace(char::is_whitespace, "") };
            table.push_str(&format!("{} {} {}\n", cellv(&p.1), cellv(&p.2), cellv(&p.3)));
        }
        let unit = v[3].clone();
        let col = |n: &str, label: &str, derive: Option<&str>| Column {
            name: n.into(), label: Some(label.into()), unit: unit.clone(), role: None, ref_type: None,
            derive: derive.map(String::from), decimals: None, applies_to: None,
        };
        rs.push(ResultSpec {
            name: name.clone(),
            description: None,
            ref_type: None,
            coverage_factor: opt(v[4].clone()).map(Num::S),
            coverage_probability: opt(v[5].clone()).map(Num::S),
            methods: if v[1].is_empty() { vec![] } else {
                vec![Method { name: v[1].clone(), description: None, norms: opt(v[2].clone()).into_iter().collect(), ref_type: None }]
            },
            equipment: eqs.iter().map(|e| Equipment {
                name: e.0.clone(), manufacturer: e.1.clone(), model: e.2.clone(), serial: e.3.clone(),
                certificate: e.4.clone(), valid_until: e.5,
            }).collect(),
            conditions: conds_src.iter().map(|c| Condition {
                name: c.0.into(), value: Num::S(c.1.clone()), unit: c.2.into(), uncertainty: c.3.clone().map(Num::S),
                coverage_factor: ck.clone().map(Num::S), coverage_probability: cp.clone().map(Num::S), ref_type: Some(c.4.into()),
            }).collect(),
            columns: vec![
                col("nominal", "Nominal value", None),
                col("indicated", "Measured value", None),
                col("error", "Measurement error", Some("indicated - nominal")),
                col("U", "Expanded uncertainty", None),
            ],
            table: if mine.is_empty() { String::new() } else { table },
        });
    }
    for p in &points {
        if !rs.iter().any(|r| r.name == p.0) {
            return Err(format!("Measurements row {}: result '{}' is not on the Results sheet", p.4, p.0));
        }
    }

    let job = Job {
        schema: "3.3.0".into(),
        core,
        laboratory,
        customer,
        persons: ps,
        items,
        statements: sts,
        results: rs,
    };
    Ok(XlsxJob { job, warnings: w, template_version: version })
}
