//! Tiny arithmetic evaluator for derived columns, e.g. `indicated - nominal`
//! or `(indicated - nominal) / nominal * 100`.

#[derive(Debug, Clone, PartialEq)]
enum T {
    Num(f64, usize), // value, decimals as written
    Id(String),
    Op(char),
    L,
    R,
}

fn decimals(s: &str) -> usize {
    let mant = s.split(['e', 'E']).next().unwrap_or(s);
    mant.split('.').nth(1).map(|d| d.len()).unwrap_or(0)
}

fn lex(src: &str) -> Result<Vec<T>, String> {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = vec![];
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || ch == '.' {
            let s = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            if i < c.len() && (c[i] == 'e' || c[i] == 'E') {
                i += 1;
                if i < c.len() && (c[i] == '+' || c[i] == '-') {
                    i += 1;
                }
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let t: String = c[s..i].iter().collect();
            let v = t.parse::<f64>().map_err(|_| format!("bad number '{t}'"))?;
            out.push(T::Num(v, decimals(&t)));
        } else if ch.is_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(T::Id(c[s..i].iter().collect()));
        } else if "+-*/".contains(ch) {
            out.push(T::Op(ch));
            i += 1;
        } else if ch == '(' {
            out.push(T::L);
            i += 1;
        } else if ch == ')' {
            out.push(T::R);
            i += 1;
        } else {
            return Err(format!("unexpected character '{ch}'"));
        }
    }
    Ok(out)
}

/// Column names referenced by an expression.
pub fn refs(src: &str) -> Result<Vec<String>, String> {
    Ok(lex(src)?
        .into_iter()
        .filter_map(|t| if let T::Id(s) = t { Some(s) } else { None })
        .collect())
}

struct P<'a> {
    t: Vec<T>,
    i: usize,
    get: &'a dyn Fn(&str) -> Option<(f64, usize)>,
    maxdec: usize,
}

impl P<'_> {
    fn peek(&self) -> Option<&T> {
        self.t.get(self.i)
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        while let Some(T::Op(o)) = self.peek().cloned() {
            if o != '+' && o != '-' {
                break;
            }
            self.i += 1;
            let r = self.term()?;
            v = if o == '+' { v + r } else { v - r };
        }
        Ok(v)
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.factor()?;
        while let Some(T::Op(o)) = self.peek().cloned() {
            if o != '*' && o != '/' {
                break;
            }
            self.i += 1;
            let r = self.factor()?;
            v = if o == '*' { v * r } else { v / r };
        }
        Ok(v)
    }
    fn factor(&mut self) -> Result<f64, String> {
        match self.t.get(self.i).cloned() {
            Some(T::Op('-')) => {
                self.i += 1;
                Ok(-self.factor()?)
            }
            Some(T::Num(v, d)) => {
                self.i += 1;
                self.maxdec = self.maxdec.max(d);
                Ok(v)
            }
            Some(T::Id(name)) => {
                self.i += 1;
                let (v, d) = (self.get)(&name).ok_or_else(|| format!("unknown column '{name}'"))?;
                self.maxdec = self.maxdec.max(d);
                Ok(v)
            }
            Some(T::L) => {
                self.i += 1;
                let v = self.expr()?;
                if self.peek() != Some(&T::R) {
                    return Err("missing ')'".into());
                }
                self.i += 1;
                Ok(v)
            }
            other => Err(format!("unexpected {:?}", other)),
        }
    }
}

/// Evaluate `src`; `get(name)` returns (value, decimals-as-written) of a column in this row.
/// Returns the value formatted with `decimals` places, or with the most decimals among inputs.
pub fn eval(src: &str, get: &dyn Fn(&str) -> Option<(f64, usize)>, decimals_override: Option<usize>) -> Result<String, String> {
    let mut p = P { t: lex(src)?, i: 0, get, maxdec: 0 };
    let v = p.expr()?;
    if p.i != p.t.len() {
        return Err("trailing tokens in expression".into());
    }
    if !v.is_finite() {
        return Err("result is not finite (division by zero?)".into());
    }
    let d = decimals_override.unwrap_or(p.maxdec);
    let mut s = format!("{:.*}", d, v);
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') {
        s.remove(0); // no "-0.000"
    }
    Ok(s)
}

pub fn decimals_of(s: &str) -> usize {
    decimals(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn error_column() {
        let g = |n: &str| match n {
            "nominal" => Some((10.0, 0)),
            "indicated" => Some((10.00012, 5)),
            _ => None,
        };
        assert_eq!(eval("indicated - nominal", &g, None).unwrap(), "0.00012");
        assert_eq!(eval("(indicated - nominal) / nominal * 100", &g, Some(4)).unwrap(), "0.0012");
        let z = |_: &str| Some((1.0, 3));
        assert_eq!(eval("1.000 - 1.000", &z, None).unwrap(), "0.000");
    }
}
