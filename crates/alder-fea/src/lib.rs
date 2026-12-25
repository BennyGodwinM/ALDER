//! Finite-element load export. One neutral nodal-load model ([`NodalLoadModel`]) is built from the
//! wing spanwise loads, and one writer per solver format turns it into text.
//!
//! Method. A stick of nodes lies on the wing elastic axis, from the root (node 1, fixed in a
//! cantilever model) to the tip. The section resultant at a node is the load outboard of it. The
//! load applied at node `k` is the difference of the resultants at `k-1` and `k`, so the stick
//! reproduces the shear, `Mx` and `My` of every node exactly (statically equivalent loading):
//!
//! * `F_k   = S_{k-1} - S_k`
//! * `Mx_k  = Mx_{k-1} - Mx_k^res - S_{k-1} (y_k - y_{k-1})`
//! * `My_k  = My_{k-1} - My_k^res + S_{k-1} (x_k - x_{k-1})`
//!
//! with every resultant zero at the tip. The load carries no drag or axial force, because the
//! wing-loads engine computes none. Frame: x aft, y right, z up, SI (N, N m, m).

use alder_core::wing::WingLoads;

pub mod ansys;
pub mod check;
pub mod csv;
pub mod inp;
pub mod nastran;

/// Which load level is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Limit,
    Ultimate,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Limit => "limit",
            Level::Ultimate => "ultimate",
        }
    }
    pub fn parse(s: &str) -> Option<Level> {
        match s {
            "limit" => Some(Level::Limit),
            "ultimate" => Some(Level::Ultimate),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Span fraction of the station this node sits at.
    pub eta: f64,
}

/// Load at one node: force along z and moments about x and y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodalLoad {
    /// Index into [`NodalLoadModel::nodes`].
    pub node: usize,
    pub fz_n: f64,
    pub mx_nm: f64,
    pub my_nm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadSet {
    /// Solver load-set id (Nastran SID).
    pub id: u32,
    pub label: String,
    pub condition: String,
    pub clause: String,
    pub loads: Vec<NodalLoad>,
    /// Resultant expected at the root node, the sum of this set.
    pub root_shear_n: f64,
    pub root_mx_nm: f64,
    pub root_my_nm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NodalLoadModel {
    pub surface: String,
    pub level: Level,
    /// Multiplier applied to the limit loads (1 or the ultimate factor).
    pub factor: f64,
    pub nodes: Vec<Node>,
    pub sets: Vec<LoadSet>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Options {
    /// Number of beam segments (nodes = segments + 1), at least 1.
    pub segments: usize,
    pub first_node_id: u32,
    pub first_set_id: u32,
    pub level: Level,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            segments: 10,
            first_node_id: 1001,
            first_set_id: 1,
            level: Level::Limit,
        }
    }
}

/// Build the nodal-load model from the wing loads.
pub fn from_wing(w: &WingLoads, o: &Options) -> Result<NodalLoadModel, String> {
    let n_st = w.y_m.len();
    if n_st < 2 || w.x_ea_m.len() != n_st {
        return Err(
            "the wing loads hold no stations. Run 'alder loads' and fix its errors.".into(),
        );
    }
    if o.segments < 1 || o.segments >= n_st {
        return Err(format!(
            "segments must be between 1 and {}. Choose a smaller value.",
            n_st - 1
        ));
    }
    // station for each node: nearest span fraction to k/segments, root and tip exact
    let mut idx: Vec<usize> = Vec::with_capacity(o.segments + 1);
    for k in 0..=o.segments {
        let target = k as f64 / o.segments as f64;
        let mut best = 0;
        for (i, e) in w.eta.iter().enumerate() {
            if (e - target).abs() < (w.eta[best] - target).abs() {
                best = i;
            }
        }
        if k == 0 {
            best = 0;
        }
        if k == o.segments {
            best = n_st - 1;
        }
        if let Some(&prev) = idx.last() {
            if best <= prev {
                return Err("two nodes fall on one station. Use fewer segments.".into());
            }
        }
        idx.push(best);
    }
    let factor = match o.level {
        Level::Limit => 1.0,
        Level::Ultimate => w.ultimate_factor,
    };
    let nodes: Vec<Node> = idx
        .iter()
        .enumerate()
        .map(|(k, &i)| Node {
            id: o.first_node_id + k as u32,
            x: w.x_ea_m[i],
            y: w.y_m[i],
            z: w.z_ea_m,
            eta: w.eta[i],
        })
        .collect();
    let m = idx.len() - 1;
    let mut sets = Vec::new();
    // Right wing first, in case order; then the left wing where it differs, mirrored onto the model.
    let sides = w
        .cases
        .iter()
        .flat_map(|c| c.sides().take(1).map(move |s| (c, s)))
        .chain(
            w.cases
                .iter()
                .flat_map(|c| c.sides().skip(1).map(move |s| (c, s))),
        );
    for (si, (c, (label, stations))) in sides.enumerate() {
        if stations.len() != n_st {
            return Err(format!(
                "case '{}' has {} stations, expected {n_st}. Re-run 'alder loads'.",
                label,
                stations.len()
            ));
        }
        let res = |k: usize| -> (f64, f64, f64) {
            if k == m {
                (0.0, 0.0, 0.0)
            } else {
                let r = &stations[idx[k]];
                (r.shear_n * factor, r.mx_nm * factor, r.my_nm * factor)
            }
        };
        let mut loads = Vec::new();
        for k in 1..=m {
            let (s0, mx0, my0) = res(k - 1);
            let (s1, mx1, my1) = res(k);
            let dy = nodes[k].y - nodes[k - 1].y;
            let dx = nodes[k].x - nodes[k - 1].x;
            loads.push(NodalLoad {
                node: k,
                fz_n: s0 - s1,
                mx_nm: mx0 - mx1 - s0 * dy,
                my_nm: my0 - my1 + s0 * dx,
            });
        }
        let (rs, rmx, rmy) = res(0);
        sets.push(LoadSet {
            id: o.first_set_id + si as u32,
            label,
            condition: c.condition.clone(),
            clause: c.clause.clone(),
            loads,
            root_shear_n: rs,
            root_mx_nm: rmx,
            root_my_nm: rmy,
        });
    }
    let asymmetric = sets.len() > w.cases.len();
    let mut notes = vec![
        format!(
            "Loads are {} loads{}.",
            o.level.name(),
            if o.level == Level::Ultimate {
                format!(" (limit times the ultimate factor {})", w.ultimate_factor)
            } else {
                String::new()
            }
        ),
        "Nodes lie on the wing elastic axis; the root node is the fixed support of a cantilever semi-span model and carries no load.".into(),
        "Each node load is statically equivalent to the distributed loading outboard of the previous node: shear, Mx and My at every node match 'alder loads'.".into(),
        "Dihedral is ignored (z is constant). Drag and axial loads are not computed, so none are applied.".into(),
        "Symmetric manoeuvre cases only: the other semi-span carries the mirror load.".into(),
    ];
    if asymmetric {
        notes.pop();
        notes.push("Symmetric manoeuvre cases only. Point masses differ between the wings: each '(left wing)' set is the left wing's loads mirrored onto this right semi-span.".into());
    }
    Ok(NodalLoadModel {
        surface: w.surface.clone(),
        level: o.level,
        factor,
        nodes,
        sets,
        notes,
    })
}

/// Build the nodal-load model of the fuselage vertical (symmetric flight) cases.
///
/// The fuselage free body is already a set of point loads, so each load becomes a nodal load at its
/// station on the fuselage axis (z = 0, y = 0): `fz` is the force (up positive) and `my` the applied
/// couple (nose-up positive). Every set is in equilibrium, so the resultant about the first node is
/// ~0 (the closure check). Lateral and emergency-landing cases are not exported.
pub fn from_fuselage(
    f: &alder_core::fuselage::FuselageLoads,
    o: &Options,
) -> Result<NodalLoadModel, String> {
    let factor = match o.level {
        Level::Limit => 1.0,
        Level::Ultimate => f.ultimate_factor,
    };
    // A case with no load anywhere on the fuselage (n = 0 and no tail load) has nothing to apply,
    // and a deck that names an empty load set does not solve.
    let (cases, unloaded): (Vec<_>, Vec<_>) = f
        .cases
        .iter()
        .filter(|c| c.plane == "vertical")
        .partition(|c| {
            c.loads
                .iter()
                .any(|l| l.force_n != 0.0 || l.couple_nm != 0.0)
        });
    if cases.is_empty() {
        return Err(
            "the fuselage loads hold no vertical cases. Run 'alder fuselage' and fix its errors."
                .into(),
        );
    }
    let mut xs: Vec<f64> = cases
        .iter()
        .flat_map(|c| c.loads.iter().map(|l| l.x_m))
        .collect();
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let nodes: Vec<Node> = xs
        .iter()
        .enumerate()
        .map(|(k, &x)| Node {
            id: o.first_node_id + k as u32,
            x,
            y: 0.0,
            z: 0.0,
            eta: (x - f.x_nose_m) / (f.x_tail_m - f.x_nose_m).max(1e-9),
        })
        .collect();
    let node_of = |x: f64| xs.iter().position(|&v| (v - x).abs() < 1e-6).unwrap();
    let mut sets = Vec::new();
    for (ci, c) in cases.iter().enumerate() {
        let mut acc: Vec<NodalLoad> = Vec::new();
        for l in &c.loads {
            if l.force_n == 0.0 && l.couple_nm == 0.0 {
                continue;
            }
            let k = node_of(l.x_m);
            match acc.iter_mut().find(|a| a.node == k) {
                Some(a) => {
                    a.fz_n += l.force_n * factor;
                    a.my_nm += l.couple_nm * factor;
                }
                None => acc.push(NodalLoad {
                    node: k,
                    fz_n: l.force_n * factor,
                    mx_nm: 0.0,
                    my_nm: l.couple_nm * factor,
                }),
            }
        }
        acc.sort_by_key(|a| a.node);
        let mut set = LoadSet {
            id: o.first_set_id + ci as u32,
            label: c.label.clone(),
            condition: c.condition.clone(),
            clause: c.clause.clone(),
            loads: acc,
            root_shear_n: 0.0,
            root_mx_nm: 0.0,
            root_my_nm: 0.0,
        };
        let (rs, rmx, rmy) = set.sum_about_root(&nodes);
        set.root_shear_n = rs;
        set.root_mx_nm = rmx;
        set.root_my_nm = rmy;
        sets.push(set);
    }
    let mut notes = vec![
        format!(
            "Loads are {} loads{}.",
            o.level.name(),
            if o.level == Level::Ultimate {
                format!(" (limit times the ultimate factor {})", f.ultimate_factor)
            } else {
                String::new()
            }
        ),
        "Fuselage free-body loads of the symmetric flight cases, applied at their stations on the fuselage axis (y = 0, z = 0). Each set is in equilibrium: the 'root resultant' below is the residual and should be ~0.".into(),
        "Point masses make stepped loads: split structure into frames in the contract to smooth them. Lateral, pressure and emergency-landing cases are not exported.".into(),
    ];
    if !unloaded.is_empty() {
        let names: Vec<&str> = unloaded.iter().map(|c| c.label.as_str()).collect();
        notes.push(format!(
            "Not exported, no load on the fuselage in these cases: {}.",
            names.join(", ")
        ));
    }
    Ok(NodalLoadModel {
        surface: "fuselage".into(),
        level: o.level,
        factor,
        nodes,
        sets,
        notes,
    })
}

/// Build the nodal-load model of the horizontal tail from the `alder tail` cases.
///
/// A cantilever stick along the right semi-span on the quarter-chord line (z = root leading edge height). Each case's
/// semi-span load (half the total, or the loaded-side share of an unsymmetrical case) is spread in proportion to the
/// local chord and lumped to the stick nodes by the segment centroid. Torsion from the offset between the load and the
/// elastic axis is not applied. The outboard-fin cases (25.445(b)) are not exported.
pub fn from_tail(
    c: &alder_core::contract::Contract,
    t: &alder_core::tail::TailLoads,
    ultimate_factor: f64,
    o: &Options,
) -> Result<NodalLoadModel, String> {
    use alder_core::contract::SurfaceKind;
    let ht = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Htail)
        .ok_or(
            "the contract has no horizontal tail. Add it to [[surfaces]] with kind = \"htail\".",
        )?;
    if o.segments < 1 {
        return Err("segments must be at least 1. Choose a larger value.".into());
    }
    let factor = match o.level {
        Level::Limit => 1.0,
        Level::Ultimate => ultimate_factor,
    };
    let half = ht.span_m / 2.0;
    let cr = 2.0 * ht.area_m2 / (ht.span_m * (1.0 + ht.taper));
    let chord = |y: f64| cr * (1.0 - (1.0 - ht.taper) * y / half);
    let tan_le = ht.sweep_le_deg.to_radians().tan();
    let m = o.segments;
    let ys: Vec<f64> = (0..=m).map(|k| half * k as f64 / m as f64).collect();
    let nodes: Vec<Node> = ys
        .iter()
        .enumerate()
        .map(|(k, &y)| Node {
            id: o.first_node_id + k as u32,
            x: ht.root_le_m[0] + y * tan_le + 0.25 * chord(y),
            y,
            z: ht.root_le_m[2],
            eta: y / half,
        })
        .collect();
    // Chord-weighted shares of each segment (trapezoid) and their centroids.
    let seg: Vec<(f64, f64)> = (0..m)
        .map(|k| {
            let (y0, y1) = (ys[k], ys[k + 1]);
            let (c0, c1) = (chord(y0), chord(y1));
            let w = 0.5 * (c0 + c1) * (y1 - y0);
            let yc = y0 + (y1 - y0) * (c0 + 2.0 * c1) / (3.0 * (c0 + c1));
            (w, yc)
        })
        .collect();
    let w_tot: f64 = seg.iter().map(|s| s.0).sum();
    let mut sets = Vec::new();
    for k in t
        .cases
        .iter()
        .filter(|k| k.surface == ht.name && !k.clause.ends_with("25.445(b)"))
    {
        let semi = if k.side_loaded_n != 0.0 {
            k.side_loaded_n
        } else {
            0.5 * k.total_n
        } * factor;
        let mut fz = vec![0.0; m + 1];
        for (i, (w, yc)) in seg.iter().enumerate() {
            let f = semi * w / w_tot;
            let dy = ys[i + 1] - ys[i];
            let outer = (yc - ys[i]) / dy;
            fz[i] += f * (1.0 - outer);
            fz[i + 1] += f * outer;
        }
        // The root node's share goes on the fixed node too, so the support reaction is the full semi-span load.
        let loads: Vec<NodalLoad> = (0..=m)
            .filter(|&i| fz[i] != 0.0)
            .map(|i| NodalLoad {
                node: i,
                fz_n: fz[i],
                mx_nm: 0.0,
                my_nm: 0.0,
            })
            .collect();
        let mut set = LoadSet {
            id: o.first_set_id + sets.len() as u32,
            label: k.label.clone(),
            condition: k.condition.clone(),
            clause: k.clause.clone(),
            loads,
            root_shear_n: semi,
            root_mx_nm: 0.0,
            root_my_nm: 0.0,
        };
        let (_, mx, my) = set.sum_about_root(&nodes);
        set.root_mx_nm = mx;
        set.root_my_nm = my;
        sets.push(set);
    }
    if sets.is_empty() {
        return Err(
            "the tail loads hold no horizontal-tail cases. Run 'alder tail' and fix its errors."
                .into(),
        );
    }
    let notes = vec![
        format!("Loads are {} loads{}.", o.level.name(), if o.level == Level::Ultimate { format!(" (limit times the ultimate factor {ultimate_factor})") } else { String::new() }),
        "Cantilever stick along the right horizontal-tail semi-span on the quarter-chord line; the root node is the fixed support; the small load share that falls on it goes straight into the reaction.".into(),
        "Each case's semi-span load (half the total tail load, or the loaded side of an unsymmetrical case) is spread in proportion to the local chord; torsion about the elastic axis and chordwise pressure are not applied. Outboard-fin cases are not exported.".into(),
    ];
    Ok(NodalLoadModel {
        surface: ht.name.clone(),
        level: o.level,
        factor,
        nodes,
        sets,
        notes,
    })
}

impl LoadSet {
    /// Resultant of the nodal loads about the root node: `(shear, Mx, My)`.
    pub fn sum_about_root(&self, nodes: &[Node]) -> (f64, f64, f64) {
        let r = &nodes[0];
        let (mut f, mut mx, mut my) = (0.0, 0.0, 0.0);
        for l in &self.loads {
            let n = &nodes[l.node];
            f += l.fz_n;
            mx += l.fz_n * (n.y - r.y) + l.mx_nm;
            my += -l.fz_n * (n.x - r.x) + l.my_nm;
        }
        (f, mx, my)
    }
}

/// Size of the file text in Nastran large-field floats etc. lives in the writers; this is the
/// shared header every writer prints.
pub(crate) fn header_lines(m: &NodalLoadModel, tool: &str) -> Vec<String> {
    let mut v = vec![
        format!("ALDER nodal loads for the {} ({tool})", m.surface),
        format!(
            "Level: {}. Frame: x aft, y right, z up. Units: N, N m, m.",
            m.level.name()
        ),
        "Generated by ALDER; not a structural model. Check loads against 'alder loads' before use."
            .to_string(),
    ];
    v.extend(m.notes.iter().cloned());
    v
}

/// Output formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    NastranBdf,
    CalculixInp,
    AbaqusInp,
    AnsysApdl,
    OptiStructFem,
    Csv,
}

impl Format {
    pub const ALL: [Format; 6] = [
        Format::NastranBdf,
        Format::CalculixInp,
        Format::AbaqusInp,
        Format::AnsysApdl,
        Format::OptiStructFem,
        Format::Csv,
    ];
    /// Id used in the report (`FeaExport.format`).
    pub fn id(self) -> &'static str {
        match self {
            Format::NastranBdf => "nastran_bdf",
            Format::CalculixInp => "calculix_inp",
            Format::AbaqusInp => "abaqus_inp",
            Format::AnsysApdl => "ansys",
            Format::OptiStructFem => "optistruct_fem",
            Format::Csv => "csv",
        }
    }
    pub fn file_name(self) -> &'static str {
        match self {
            Format::NastranBdf => "alder_fea_nastran.bdf",
            Format::CalculixInp => "alder_fea_calculix.inp",
            Format::AbaqusInp => "alder_fea_abaqus.inp",
            Format::AnsysApdl => "alder_fea_ansys.mac",
            Format::OptiStructFem => "alder_fea_optistruct.fem",
            Format::Csv => "alder_fea_loads.csv",
        }
    }
    pub fn parse(s: &str) -> Option<Format> {
        match s {
            "nastran" | "bdf" | "nastran_bdf" => Some(Format::NastranBdf),
            "calculix" | "ccx" | "calculix_inp" => Some(Format::CalculixInp),
            "abaqus" | "abaqus_inp" => Some(Format::AbaqusInp),
            "ansys" | "apdl" => Some(Format::AnsysApdl),
            "optistruct" | "fem" | "optistruct_fem" => Some(Format::OptiStructFem),
            "csv" => Some(Format::Csv),
            _ => None,
        }
    }
}

/// A file written by [`write_files`].
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub format: Format,
    pub path: std::path::PathBuf,
    pub sha256: String,
}

/// Render one format to text.
pub fn render(m: &NodalLoadModel, f: Format, check_model: bool) -> String {
    match f {
        Format::NastranBdf => nastran::write(
            m,
            &nastran::NastranOptions {
                check_model,
                ..Default::default()
            },
        ),
        Format::Csv => csv::write(m),
        Format::OptiStructFem => nastran::write(
            m,
            &nastran::NastranOptions {
                check_model,
                dialect: nastran::Dialect::OptiStruct,
            },
        ),
        Format::CalculixInp => inp::write(m, inp::Dialect::CalculiX, check_model),
        Format::AbaqusInp => inp::write(m, inp::Dialect::Abaqus, check_model),
        Format::AnsysApdl => ansys::write(m, check_model),
    }
}

/// Write the chosen formats into `dir` (created if missing).
pub fn write_files(
    m: &NodalLoadModel,
    formats: &[Format],
    dir: &std::path::Path,
    check_model: bool,
) -> Result<Vec<Written>, String> {
    std::fs::create_dir_all(dir).map_err(|e| {
        format!(
            "cannot create '{}': {e}. Choose a writable output folder.",
            dir.display()
        )
    })?;
    let mut out = Vec::new();
    for &f in formats {
        let text = render(m, f, check_model);
        let path = dir.join(f.file_name());
        std::fs::write(&path, &text).map_err(|e| {
            format!(
                "cannot write '{}': {e}. Choose a writable output folder.",
                path.display()
            )
        })?;
        out.push(Written {
            format: f,
            path,
            sha256: alder_core::manifest::sha256_hex(text.as_bytes()),
        });
    }
    Ok(out)
}
