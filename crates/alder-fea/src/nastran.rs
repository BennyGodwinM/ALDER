//! Nastran bulk data (MSC/NX/MYSTRAN-style large-field cards): FORCE and MOMENT per load set.

use crate::{header_lines, NodalLoadModel};

/// Large-field (16 character) real number.
pub fn f16(v: f64) -> String {
    if v == 0.0 {
        return "0.0".into();
    }
    let s = format!("{:.9E}", v); // like -1.234567890E4
    let (mant, exp) = s.split_once('E').expect("exp");
    let e: i32 = exp.parse().expect("exp int");
    let out = format!("{mant}E{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
    out
}

fn field(s: &str) -> String {
    format!("{s:>16}")
}

/// Input-deck dialect. OptiStruct reads Nastran bulk data; the cards are the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dialect {
    #[default]
    Nastran,
    OptiStruct,
}

/// Options for the Nastran writer.
#[derive(Clone, Debug, Default)]
pub struct NastranOptions {
    pub dialect: Dialect,
    /// Also write case control, a beam stick, material and root constraint so the file runs on
    /// its own (a reaction check, not a structural model).
    pub check_model: bool,
}

pub fn write(m: &NodalLoadModel, o: &NastranOptions) -> String {
    let mut t = String::new();
    let tool = match o.dialect {
        Dialect::Nastran => "Nastran bulk data, large-field format",
        Dialect::OptiStruct => {
            "Altair OptiStruct input (Nastran bulk data format), large-field cards"
        }
    };
    for l in header_lines(m, tool) {
        t.push_str(&format!("$ {l}\n"));
    }
    if o.check_model {
        t.push_str("ID ALDER,CHECK\nSOL 101\nCEND\nTITLE = ALDER nodal-load reaction check\n");
        let spc_out = match o.dialect {
            Dialect::Nastran => "SPCFORCE",
            Dialect::OptiStruct => "SPCFORCES",
        };
        for (i, s) in m.sets.iter().enumerate() {
            t.push_str(&format!(
                "SUBCASE {}\n  LABEL = {}\n  SPC = 1\n  LOAD = {}\n  {spc_out} = ALL\n",
                i + 1,
                s.label,
                s.id
            ));
        }
        t.push_str("BEGIN BULK\n");
    }
    t.push_str("$ Node positions (elastic axis stick)\n");
    for n in &m.nodes {
        t.push_str(&format!(
            "GRID*   {}{}{}{}\n*       {}{}{}{}\n",
            field(&n.id.to_string()),
            field("0"),
            field(&f16(n.x)),
            field(&f16(n.y)),
            field(&f16(n.z)),
            field("0"),
            field(""),
            field("")
        ));
    }
    for s in &m.sets {
        t.push_str(&format!(
            "$\n$ Load set {}: case {} ({}), {}\n",
            s.id, s.label, s.condition, s.clause
        ));
        t.push_str(&format!(
            "$ Root resultant (limit/ultimate as stated above): shear {:.6e} N, Mx {:.6e} N m, My {:.6e} N m\n",
            s.root_shear_n, s.root_mx_nm, s.root_my_nm
        ));
        for l in &s.loads {
            let g = m.nodes[l.node].id.to_string();
            let mut card = |name: &str, val: f64, d: [&str; 3]| {
                if val == 0.0 {
                    return;
                }
                t.push_str(&format!(
                    "{:<8}{}{}{}{}\n*       {}{}{}\n",
                    format!("{name}*"),
                    field(&s.id.to_string()),
                    field(&g),
                    field("0"),
                    field(&f16(val)),
                    field(d[0]),
                    field(d[1]),
                    field(d[2])
                ));
            };
            card("FORCE", l.fz_n, ["0.0", "0.0", "1.0"]);
            card("MOMENT", l.mx_nm, ["1.0", "0.0", "0.0"]);
            card("MOMENT", l.my_nm, ["0.0", "1.0", "0.0"]);
        }
        // A case with no load (n = 0, no section moment) still needs its set: a zero force, or the
        // `LOAD =` that selects it names nothing and the run stops.
        if s.loads
            .iter()
            .all(|l| l.fz_n == 0.0 && l.mx_nm == 0.0 && l.my_nm == 0.0)
        {
            if let Some(n) = m.nodes.last() {
                t.push_str(&format!(
                    "{:<8}{}{}{}{}\n*       {}{}{}\n",
                    "FORCE*",
                    field(&s.id.to_string()),
                    field(&n.id.to_string()),
                    field("0"),
                    field("0.0"),
                    field("0.0"),
                    field("0.0"),
                    field("1.0")
                ));
            }
        }
    }
    if o.check_model {
        t.push_str("$\n$ Check model: beams with arbitrary properties, root fully fixed\n");
        for k in 1..m.nodes.len() {
            t.push_str(&format!(
                "CBAR    {:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}\n",
                k,
                1,
                m.nodes[k - 1].id,
                m.nodes[k].id,
                "0.",
                "0.",
                "1."
            ));
        }
        t.push_str("PBAR    1       1       1.0E-2  1.0E-4  1.0E-4  1.0E-4\n");
        t.push_str("MAT1    1       7.0E10          0.3     2700.\n");
        t.push_str(&format!("SPC1    1       123456  {}\n", m.nodes[0].id));
        t.push_str("ENDDATA\n");
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn f16_fits_and_parses() {
        for v in [1.0, -12345.6789012345, 2.5e-7, -9.87654321e8, 0.0] {
            let s = f16(v);
            assert!(s.len() <= 16, "{s}");
            let back: f64 = s.replace("E+", "E").parse().unwrap();
            assert!((back - v).abs() <= v.abs() * 1e-8, "{s}");
        }
    }
}
