//! Comma-separated nodal loads: one row per node per load set, for spreadsheets, scripts and
//! solvers that have no deck format here. RFC 4180 quoting; numbers are exact to 10 digits.
//!
//! Columns: `set_id, case, condition, clause, level, node_id, x_m, y_m, z_m, fz_n, mx_nm, my_nm`.
//! Frame: x aft, y right, z up. Units: N, N m, m. Every node appears in every set (the root with
//! zero loads), so the file carries the node coordinates by itself.

use crate::NodalLoadModel;

pub const HEADER: &str = "set_id,case,condition,clause,level,node_id,x_m,y_m,z_m,fz_n,mx_nm,my_nm";

fn num(v: f64) -> String {
    format!("{v:.9e}")
}

/// Quote a text field when it holds a comma, quote or line break.
pub fn quote(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Split one CSV record into fields (RFC 4180 quoting). `None` on an unterminated quote or stray quote.
pub fn split(line: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut quoted = false;
    let mut at_start = true;
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    quoted = false;
                    if !matches!(chars.peek(), Some(',') | None) {
                        return None;
                    }
                }
            } else {
                cur.push(c);
            }
        } else if c == ',' {
            out.push(std::mem::take(&mut cur));
            at_start = true;
            continue;
        } else if c == '"' && at_start {
            quoted = true;
        } else if c == '"' {
            return None;
        } else {
            cur.push(c);
        }
        at_start = false;
    }
    if quoted {
        return None;
    }
    out.push(cur);
    Some(out)
}

pub fn write(m: &NodalLoadModel) -> String {
    let mut t = String::new();
    t.push_str(HEADER);
    t.push('\n');
    for s in &m.sets {
        for (k, n) in m.nodes.iter().enumerate() {
            let (mut fz, mut mx, mut my) = (0.0, 0.0, 0.0);
            for l in s.loads.iter().filter(|l| l.node == k) {
                fz += l.fz_n;
                mx += l.mx_nm;
                my += l.my_nm;
            }
            t.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{}\n",
                s.id,
                quote(&s.label),
                quote(&s.condition),
                quote(&s.clause),
                m.level.name(),
                n.id,
                num(n.x),
                num(n.y),
                num(n.z),
                num(fz),
                num(mx),
                num(my)
            ));
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoting_round_trips() {
        for s in ["plain", "a,b", "say \"hi\"", "x,\"y\",z", ""] {
            let line = format!("{},end", quote(s));
            assert_eq!(
                split(&line).unwrap(),
                vec![s.to_string(), "end".into()],
                "{s}"
            );
        }
        assert!(split("\"open").is_none());
        assert!(split("ab\"c").is_none());
    }
}
