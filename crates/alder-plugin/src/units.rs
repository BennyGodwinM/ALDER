//! Units: a dimension vector (length, mass, time) and a table of unit names with SI scale.
//! Values inside the expression language are always SI; units matter on the way in and out.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dim(pub [i8; 3]);

impl Dim {
    pub const NONE: Dim = Dim([0, 0, 0]);
    pub fn times(self, o: Dim) -> Dim {
        Dim([self.0[0] + o.0[0], self.0[1] + o.0[1], self.0[2] + o.0[2]])
    }
    pub fn over(self, o: Dim) -> Dim {
        Dim([self.0[0] - o.0[0], self.0[1] - o.0[1], self.0[2] - o.0[2]])
    }
    pub fn pow(self, n: i8) -> Dim {
        Dim([self.0[0] * n, self.0[1] * n, self.0[2] * n])
    }
    pub fn sqrt(self) -> Option<Dim> {
        self.0.iter().all(|e| e % 2 == 0).then_some(Dim([
            self.0[0] / 2,
            self.0[1] / 2,
            self.0[2] / 2,
        ]))
    }
    /// Readable form such as `L T^-1`.
    pub fn describe(self) -> String {
        if self == Dim::NONE {
            return "dimensionless".into();
        }
        ["L", "M", "T"]
            .iter()
            .zip(self.0)
            .filter(|(_, e)| *e != 0)
            .map(|(n, e)| {
                if e == 1 {
                    n.to_string()
                } else {
                    format!("{n}^{e}")
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

const L: Dim = Dim([1, 0, 0]);
const M: Dim = Dim([0, 1, 0]);
const T: Dim = Dim([0, 0, 1]);

/// Scale to SI and dimension of a unit name.
fn lookup(name: &str) -> Option<(f64, Dim)> {
    let force = M.times(L).over(T.pow(2));
    let pressure = force.over(L.pow(2));
    Some(match name {
        "1" | "rad" => (1.0, Dim::NONE),
        "deg" => (std::f64::consts::PI / 180.0, Dim::NONE),
        "m" => (1.0, L),
        "km" => (1000.0, L),
        "ft" => (0.3048, L),
        "in" => (0.0254, L),
        "kg" => (1.0, M),
        "lb" => (0.453_592_37, M),
        "slug" => (14.593_902_937, M),
        "s" => (1.0, T),
        "N" => (1.0, force),
        "lbf" => (4.448_221_615_260_5, force),
        "Pa" => (1.0, pressure),
        "psf" => (47.880_258_98, pressure),
        "kt" => (0.514_444_444, L.over(T)),
        _ => return None,
    })
}

/// Parse a unit such as `ft/s`, `m^2`, `kg*m/s^2` or `1`; returns (scale to SI, dimension).
pub fn parse_unit(s: &str) -> Result<(f64, Dim), String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("empty unit".into());
    }
    let (mut scale, mut dim) = (1.0, Dim::NONE);
    let mut op = '*';
    let mut term = String::new();
    let flush = |op: char, term: &mut String, scale: &mut f64, dim: &mut Dim| {
        let t = std::mem::take(term);
        let (name, exp) = match t.split_once('^') {
            Some((n, e)) => (
                n.trim().to_string(),
                e.trim()
                    .parse::<i8>()
                    .map_err(|_| format!("bad exponent in unit '{s}'"))?,
            ),
            None => (t.trim().to_string(), 1),
        };
        let (sc, d) = lookup(&name).ok_or_else(|| format!("unknown unit '{name}'"))?;
        let sc = sc.powi(exp as i32);
        if op == '*' {
            *scale *= sc;
            *dim = dim.times(d.pow(exp));
        } else {
            *scale /= sc;
            *dim = dim.over(d.pow(exp));
        }
        Ok::<(), String>(())
    };
    for c in s.chars() {
        if c == '*' || c == '/' {
            flush(op, &mut term, &mut scale, &mut dim)?;
            op = c;
        } else {
            term.push(c);
        }
    }
    flush(op, &mut term, &mut scale, &mut dim)?;
    Ok((scale, dim))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compound_units() {
        let (s, d) = parse_unit("ft/s").unwrap();
        assert!((s - 0.3048).abs() < 1e-12 && d == L.over(T));
        let (s, d) = parse_unit("kg*m/s^2").unwrap();
        assert!((s - 1.0).abs() < 1e-12 && d == parse_unit("N").unwrap().1);
        assert_eq!(parse_unit("1").unwrap().1, Dim::NONE);
        assert!(parse_unit("furlong").is_err() && parse_unit("").is_err());
    }
}
