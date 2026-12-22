//! ANSYS Mechanical APDL input: `F` commands, one load step per case (`LSWRITE`).
//!
//! Force labels: FZ = force along z, MX and MY = moments about x and y.
//!
//! Every load step states every node and label that any case loads (zero where this case has none),
//! so a step does not depend on whether `LSSOLVE` keeps loads from the step before it.
//! `--check-model` ends by writing the root reactions to `alder_reactions.csv`, which
//! `scripts/check_reactions.py` compares with the deck.

use crate::{header_lines, NodalLoadModel};
use std::collections::BTreeSet;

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
    const LABELS: [&str; 3] = ["FZ", "MX", "MY"];
    let values = |fz: f64, mx: f64, my: f64| [fz, mx, my];
    let used: BTreeSet<(usize, usize)> = m
        .sets
        .iter()
        .flat_map(|s| &s.loads)
        .flat_map(|l| {
            values(l.fz_n, l.mx_nm, l.my_nm)
                .into_iter()
                .enumerate()
                .filter(|(_, v)| *v != 0.0)
                .map(move |(k, _)| (l.node, k))
        })
        .collect();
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
        for &(node, k) in &used {
            let v = s
                .loads
                .iter()
                .filter(|l| l.node == node)
                .map(|l| values(l.fz_n, l.mx_nm, l.my_nm)[k])
                .fold(0.0, |a, b| a + b); // `sum` of nothing is -0.0
            let g = m.nodes[node].id;
            t.push_str(&format!("F,{g},{},{}\n", LABELS[k], num(v)));
        }
        t.push_str(&format!("LSWRITE,{}\n", i + 1));
    }
    if check_model {
        let n = m.sets.len();
        let root = m.nodes[0].id;
        t.push_str(&format!("LSSOLVE,1,{n}\nFINISH\n"));
        t.push_str("! Root reactions of every load step, one CSV row each: step, FZ, MX, MY\n");
        t.push_str("/POST1\n*CFOPEN,alder_reactions,csv\n");
        t.push_str(&format!("*DO,ALDERI,1,{n}\nSET,ALDERI\n"));
        for (par, lab) in [("ALDERFZ", "FZ"), ("ALDERMX", "MX"), ("ALDERMY", "MY")] {
            t.push_str(&format!("*GET,{par},NODE,{root},RF,{lab}\n"));
        }
        t.push_str("*VWRITE,ALDERI,ALDERFZ,ALDERMX,ALDERMY\n");
        t.push_str("(F8.0,',',E18.10,',',E18.10,',',E18.10)\n");
        t.push_str("*ENDDO\n*CFCLOS\nFINISH\n");
    }
    t
}
