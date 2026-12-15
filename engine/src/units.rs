//! Checks unit strings against D-SI syntax (e.g. `\milli\volt`, `\metre\tothe{2}`,
//! `\kilo\gram\per\second`).

const PREFIXES: &[&str] = &[
    "quetta", "ronna", "yotta", "zetta", "exa", "peta", "tera", "giga", "mega", "kilo", "hecto",
    "deca", "deci", "centi", "milli", "micro", "nano", "pico", "femto", "atto", "zepto", "yocto",
    "ronto", "quecto", "kibi", "mebi", "gibi", "tebi", "pebi", "exbi", "zebi", "yobi",
];

const UNITS: &[&str] = &[
    // SI base
    "metre", "kilogram", "second", "ampere", "kelvin", "mole", "candela",
    // SI derived
    "one", "radian", "steradian", "hertz", "newton", "pascal", "joule", "watt", "coulomb",
    "volt", "farad", "ohm", "siemens", "weber", "tesla", "henry", "degreecelsius", "lumen",
    "lux", "becquerel", "sievert", "gray", "katal", "gram",
    // non-SI accepted
    "minute", "hour", "day", "degree", "arcminute", "arcsecond", "hectare", "litre", "tonne",
    "electronvolt", "dalton", "astronomicalunit", "neper", "bel", "decibel",
    // D-SI additions
    "percent", "ppm", "byte", "bit", "angstrom", "bar", "atomicunittime", "atomicmassunit",
    "barn", "clight", "electronmass", "elementarycharge", "mmhg", "naturalunittime",
    "hbar", "dB", "shannon", "knot", "nauticalmile", "planckbar",
];

pub fn check(unit: &str) -> Result<(), String> {
    let u = unit.trim();
    if u.is_empty() {
        return Err("unit is empty (use \\one for dimensionless quantities)".into());
    }
    if !u.starts_with('\\') {
        return Err(format!("unit '{u}' must be D-SI syntax starting with '\\', e.g. \\volt"));
    }
    let mut parts: Vec<&str> = u[1..].split('\\').collect();
    // `\metre\tothe{2}` -> ["metre", "tothe{2}"]
    let mut expect_unit = false; // true right after a prefix
    let mut have_unit = false;
    for p in parts.drain(..) {
        if p.is_empty() {
            return Err(format!("unit '{u}': empty component"));
        }
        if let Some(rest) = p.strip_prefix("tothe{") {
            let n = rest.strip_suffix('}').ok_or_else(|| format!("unit '{u}': unclosed \\tothe{{"))?;
            if !have_unit || expect_unit {
                return Err(format!("unit '{u}': \\tothe must follow a unit"));
            }
            n.parse::<f64>()
                .map_err(|_| format!("unit '{u}': exponent '{n}' is not a number"))?;
            continue;
        }
        if p == "per" {
            if expect_unit {
                return Err(format!("unit '{u}': prefix not followed by a unit"));
            }
            continue;
        }
        if PREFIXES.contains(&p) && !expect_unit {
            expect_unit = true;
            continue;
        }
        if UNITS.contains(&p) {
            expect_unit = false;
            have_unit = true;
            continue;
        }
        return Err(format!("unit '{u}': unknown D-SI component '\\{p}'"));
    }
    if expect_unit {
        return Err(format!("unit '{u}': ends with a prefix"));
    }
    if !have_unit {
        return Err(format!("unit '{u}': no unit found"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::check;
    #[test]
    fn units() {
        for ok in ["\\volt", "\\milli\\volt", "\\metre\\tothe{2}", "\\kilo\\gram\\per\\second", "\\degreecelsius", "\\one", "\\micro\\ohm"] {
            assert!(check(ok).is_ok(), "{ok}");
        }
        for bad in ["V", "\\milli", "\\volts", "\\tothe{2}", "\\metre\\tothe{x}", ""] {
            assert!(check(bad).is_err(), "{bad}");
        }
    }
}
