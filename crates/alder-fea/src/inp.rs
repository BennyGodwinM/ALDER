//! CalculiX and Abaqus input: `*CLOAD` in one `*STEP` per case. Both use the same keyword
//! syntax for these cards; they differ in the check-model output request.
//!
//! Degrees of freedom: 3 = force along z, 4 = moment about x, 5 = moment about y.

use crate::{header_lines, NodalLoadModel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    CalculiX,
    Abaqus,
}

fn num(v: f64) -> String {
    format!("{v:.9e}")
}

pub fn write(m: &NodalLoadModel, d: Dialect, check_model: bool) -> String {
    let tool = match d {
        Dialect::CalculiX => "CalculiX input",
        Dialect::Abaqus => "Abaqus input",
    };
    let mut t = String::new();
    for l in header_lines(m, tool) {
        t.push_str(&format!("** {l}\n"));
    }
    if check_model {
        t.push_str("*HEADING\nALDER nodal-load reaction check\n");
        t.push_str("*NODE\n");
        for n in &m.nodes {
            t.push_str(&format!(
                "{}, {}, {}, {}\n",
                n.id,
                num(n.x),
                num(n.y),
                num(n.z)
            ));
        }
        t.push_str("*ELEMENT, TYPE=B31, ELSET=ALDERBEAM\n");
        for k in 1..m.nodes.len() {
            t.push_str(&format!(
                "{}, {}, {}\n",
                k,
                m.nodes[k - 1].id,
                m.nodes[k].id
            ));
        }
        t.push_str("*MATERIAL, NAME=ALDERMAT\n*ELASTIC\n7.0e10, 0.3\n*DENSITY\n2700.\n");
        t.push_str(
            "*BEAM SECTION, ELSET=ALDERBEAM, MATERIAL=ALDERMAT, SECTION=RECT\n0.1, 0.1\n0.,0.,1.\n",
        );
        t.push_str(&format!("*BOUNDARY\n{}, 1, 6\n", m.nodes[0].id));
        t.push_str(&format!("*NSET, NSET=ALDERROOT\n{}\n", m.nodes[0].id));
    }
    for s in &m.sets {
        t.push_str(&format!(
            "**\n** Load set {}: case {} ({}), {}\n",
            s.id, s.label, s.condition, s.clause
        ));
        t.push_str(&format!(
            "** Root resultant: shear {:.6e} N, Mx {:.6e} N m, My {:.6e} N m\n",
            s.root_shear_n, s.root_mx_nm, s.root_my_nm
        ));
        // Abaqus names are at most 80 characters; case labels come from the user's contract.
        let name: String = format!("ALDER_{}_{}", s.id, s.label)
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .take(80)
            .collect();
        match d {
            Dialect::CalculiX => t.push_str("*STEP\n*STATIC\n"),
            Dialect::Abaqus => t.push_str(&format!("*Step, name={name}\n*Static\n")),
        }
        t.push_str(&format!(
            "{}\n",
            match d {
                Dialect::CalculiX => "*CLOAD, OP=NEW",
                Dialect::Abaqus => "*Cload, op=NEW",
            }
        ));
        for l in &s.loads {
            let g = m.nodes[l.node].id;
            for (dof, v) in [(3, l.fz_n), (4, l.mx_nm), (5, l.my_nm)] {
                if v != 0.0 {
                    t.push_str(&format!("{g}, {dof}, {}\n", num(v)));
                }
            }
        }
        if check_model {
            match d {
                Dialect::CalculiX => t.push_str("*NODE PRINT, NSET=ALDERROOT\nRF\n"),
                Dialect::Abaqus => t.push_str(
                    "*Output, field\n*Node Output, nset=ALDERROOT\nRF\n\
                     *Node Print, nset=ALDERROOT\nRF, RM\n",
                ),
            }
        }
        t.push_str(match d {
            Dialect::CalculiX => "*END STEP\n",
            Dialect::Abaqus => "*End Step\n",
        });
    }
    t
}
