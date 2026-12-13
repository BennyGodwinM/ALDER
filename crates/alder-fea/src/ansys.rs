//! ANSYS Mechanical APDL input: `F` commands, one load step per case (`LSWRITE`).
//!
//! Force labels: FZ = force along z, MX and MY = moments about x and y.

use crate::{header_lines, NodalLoadModel};

fn num(v: f64) -> String {
    format!("{v:.9e}")
}

pub fn write(m: &NodalLoadModel, check_model: bool) -> String {
    let mut t = String::new();
    for l in header_lines(m, "ANSYS APDL input") {
        t.push_str(&format!("! {l}\n"));
    }
    if check_model {
        t.push_str("/PREP7\nET,1,BEAM188\nMP,EX,1,7.0E10\nMP,PRXY,1,0.3\nMP,DENS,1,2700\n");
        t.push_str("SECTYPE,1,BEAM,RECT\nSECDATA,0.1,0.1\n");
        for n in &m.nodes {
            t.push_str(&format!(
                "N,{},{},{},{}\n",
                n.id,
                num(n.x),
                num(n.y),
                num(n.z)
            ));
        }
        for k in 1..m.nodes.len() {
            t.push_str(&format!("E,{},{}\n", m.nodes[k - 1].id, m.nodes[k].id));
        }
        t.push_str(&format!("D,{},ALL\nFINISH\n", m.nodes[0].id));
    }
    t.push_str("/SOLU\nANTYPE,STATIC\n");
    for (i, s) in m.sets.iter().enumerate() {
        t.push_str(&format!(
            "!\n! Load set {} (load step {}): case {} ({}), {}\n",
            s.id,
            i + 1,
            s.label,
            s.condition,
            s.clause
        ));
        t.push_str(&format!(
            "! Root resultant: shear {:.6e} N, Mx {:.6e} N m, My {:.6e} N m\n",
            s.root_shear_n, s.root_mx_nm, s.root_my_nm
        ));
        t.push_str("FDELE,ALL,ALL\n");
        for l in &s.loads {
            let g = m.nodes[l.node].id;
            for (lab, v) in [("FZ", l.fz_n), ("MX", l.mx_nm), ("MY", l.my_nm)] {
                if v != 0.0 {
                    t.push_str(&format!("F,{g},{lab},{}\n", num(v)));
                }
            }
        }
        t.push_str(&format!("LSWRITE,{}\n", i + 1));
    }
    if check_model {
        t.push_str(&format!("LSSOLVE,1,{}\nFINISH\n", m.sets.len()));
    }
    t
}
