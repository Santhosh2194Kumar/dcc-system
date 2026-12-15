//! Input model: the calibration "job" file (TOML) that dcc-builder turns into a DCC.
//!
//! Measured values are entered as a whitespace-separated text table so the
//! exact digits you type are the digits that appear in the certificate
//! (TOML floats would silently turn `1.000010` into `1.00001`).

use serde::Deserialize;
use toml::value::Datetime;

/// A number given either as a TOML number or as a quoted string.
/// Quote it ("23.0") when trailing zeros matter.
#[derive(Deserialize, Debug, Clone)]
#[serde(untagged)]
pub enum Num {
    S(String),
    I(i64),
    F(f64),
}

impl Num {
    pub fn text(&self) -> String {
        match self {
            Num::S(s) => s.trim().to_string(),
            Num::I(i) => i.to_string(),
            Num::F(f) => f.to_string(),
        }
    }
}

fn default_schema() -> String {
    "3.3.0".into()
}
fn default_location() -> String {
    "laboratory".into()
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Job {
    #[serde(default = "default_schema")]
    pub schema: String,
    pub core: Core,
    pub laboratory: Contact,
    pub customer: Contact,
    #[serde(default)]
    pub persons: Vec<Person>,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub statements: Vec<Statement>,
    #[serde(default)]
    pub results: Vec<ResultSpec>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Core {
    /// Certificate number -> dcc:uniqueIdentifier
    pub id: String,
    /// ISO 3166-1 alpha-2, e.g. "IN"
    pub country: String,
    /// ISO 639-1 codes, e.g. ["en"]
    pub languages: Vec<String>,
    #[serde(default)]
    pub mandatory_languages: Vec<String>,
    pub receipt_date: Option<Datetime>,
    pub begin_date: Datetime,
    pub end_date: Datetime,
    /// Shown on the human-readable copy.
    pub issue_date: Option<Datetime>,
    /// laboratory | customer | laboratoryBranch | customerBranch | other
    #[serde(default = "default_location")]
    pub location: String,
    pub title: Option<String>,
}

#[derive(Deserialize, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub name: String,
    /// Accreditation / laboratory code -> dcc:calibrationLaboratoryCode (laboratory only)
    pub accreditation_code: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub street: Option<String>,
    pub street_no: Option<String>,
    pub post_code: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub country_code: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub name: String,
    pub role: Option<String>,
    #[serde(default)]
    pub main_signer: bool,
    pub email: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub name: String,
    pub description: Option<String>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    /// Shortcut for an identification issued by the manufacturer.
    pub serial: Option<String>,
    /// Shortcut for an identification issued by the customer.
    pub customer_id: Option<String>,
    #[serde(default)]
    pub identifications: Vec<Identification>,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Identification {
    /// manufacturer | calibrationLaboratory | customer | owner | other
    pub issuer: String,
    pub value: String,
    pub name: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    pub name: Option<String>,
    pub ref_type: Option<String>,
    #[serde(default)]
    pub norms: Vec<String>,
    pub text: String,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct ResultSpec {
    pub name: String,
    pub description: Option<String>,
    pub ref_type: Option<String>,
    pub coverage_factor: Option<Num>,
    pub coverage_probability: Option<Num>,
    #[serde(default)]
    pub methods: Vec<Method>,
    #[serde(default)]
    pub equipment: Vec<Equipment>,
    #[serde(default)]
    pub conditions: Vec<Condition>,
    pub columns: Vec<Column>,
    /// Header line of column names, then one line per measurement point.
    pub table: String,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Method {
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub norms: Vec<String>,
    pub ref_type: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Equipment {
    pub name: String,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub certificate: Option<String>,
    pub valid_until: Option<Datetime>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub name: String,
    pub value: Num,
    pub unit: String,
    pub uncertainty: Option<Num>,
    pub coverage_factor: Option<Num>,
    pub coverage_probability: Option<Num>,
    pub ref_type: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub name: String,
    pub label: Option<String>,
    /// D-SI unit, e.g. "\\volt", "\\milli\\volt", "\\ohm", "\\one"
    pub unit: String,
    /// nominal | reference | measured | error | uncertainty | other (inferred from name if omitted)
    pub role: Option<String>,
    pub ref_type: Option<String>,
    /// Compute this column from others, e.g. "indicated - nominal"
    pub derive: Option<String>,
    /// Decimal places for a derived column (default: most decimals among inputs)
    pub decimals: Option<usize>,
    /// For an uncertainty column: which columns it belongs to (default: measured + error columns)
    pub applies_to: Option<Vec<String>>,
}
