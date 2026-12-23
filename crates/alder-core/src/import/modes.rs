//! Import of structural modes from a Nastran-format `.f06` print file (real eigenvalue and real
//! eigenvector tables of a normal-modes run, SOL 103) into a `[[flexible]]` entry.
//!
//! The F06 holds the modes at grid points. ALDER needs a shape along the semi-span, so the user
//! gives a *node map* (plain text, one `grid eta` pair per line, `#` starts a comment) that says which
//! grid points lie on the elastic axis and where. The shape is the chosen displacement component at
//! those grids. The generalised mass is the one printed in the eigenvalue table, so the
//! eigenvectors must be taken exactly as printed (do not rescale the shapes).
//!
//! Three files are read: the F06 print file, the punch file (`.pch`, [`parse_punch`]) and the binary OP2
//! ([`parse_op2`]). For the F06 both the MSC/NX Nastran layout (`R E A L   E I G E N V E C T O R   N O .`)
//! and the MYSTRAN layout (`OUTPUT FOR EIGENVECTOR n`) are read. MYSTRAN 18.0 output of all three was checked on
//! a real run (cantilever beam, `tests/data/mystran_cantilever.*`); MSC/NX Nastran files only on hand-written
//! F06 tables.

use super::ImportError;
use std::f64::consts::PI;
use toml::{Table, Value};

/// One mode as printed in the F06.
#[derive(Clone, Debug, PartialEq)]
pub struct F06Mode {
    pub number: usize,
    pub frequency_hz: f64,
    pub generalised_mass: f64,
    /// (grid id, six components T1 T2 T3 R1 R2 R3)
    pub vectors: Vec<(i64, [f64; 6])>,
}

/// Which translation component is the vertical (or, for a fin, lateral) displacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    T1,
    T2,
    T3,
}

impl Component {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_uppercase().as_str() {
            "T1" => Some(Self::T1),
            "T2" => Some(Self::T2),
            "T3" => Some(Self::T3),
            _ => None,
        }
    }
    fn index(self) -> usize {
        self as usize
    }
}

fn num(s: &str) -> Option<f64> {
    s.parse::<f64>().ok()
}

/// Parse the real eigenvalue table and the real eigenvector tables of an F06.
pub fn parse_f06(text: &str) -> Result<Vec<F06Mode>, ImportError> {
    let mut modes: Vec<F06Mode> = Vec::new();
    let mut lines = text.lines().peekable();
    // (mode, cycles, generalised mass) rows of the eigenvalue table
    let mut table: Vec<(usize, f64, f64)> = Vec::new();
    let mut current: Option<usize> = None;
    while let Some(l) = lines.next() {
        let squeezed: String = l.split_whitespace().collect::<Vec<_>>().join("");
        if squeezed.contains("REALEIGENVALUES") {
            // Rows follow the two header lines: mode, order, eigenvalue, radians, cycles, gen. mass, gen. stiffness.
            for r in lines.by_ref() {
                let t: Vec<&str> = r.split_whitespace().collect();
                if t.len() == 7 && t[0].parse::<usize>().is_ok() && t[1].parse::<usize>().is_ok() {
                    let nums: Option<Vec<f64>> = t[2..].iter().map(|x| num(x)).collect();
                    if let Some(n) = nums {
                        table.push((t[0].parse().unwrap(), n[2], n[3]));
                        continue;
                    }
                }
                if !table.is_empty() && r.trim().is_empty() {
                    break;
                }
            }
        } else if squeezed.contains("REALEIGENVECTORNO.")
            || squeezed.contains("OUTPUTFOREIGENVECTOR")
        {
            let n: Option<usize> = l.split_whitespace().last().and_then(|x| x.parse().ok());
            let n = n.ok_or_else(|| {
                ImportError::Invalid(format!(
                    "cannot read the mode number from the F06 line '{}'. Check that the file is an unmodified Nastran print file.",
                    l.trim()
                ))
            })?;
            let (freq, gm) = table
                .iter()
                .find(|t| t.0 == n)
                .map(|t| (t.1, t.2))
                .ok_or_else(|| {
                    ImportError::Invalid(format!(
                        "mode {n} has an eigenvector table but no row in the real eigenvalue table. Check that the F06 contains both."
                    ))
                })?;
            modes.push(F06Mode {
                number: n,
                frequency_hz: freq,
                generalised_mass: gm,
                vectors: Vec::new(),
            });
            current = Some(modes.len() - 1);
        } else if let Some(ix) = current {
            let t: Vec<&str> = l.split_whitespace().collect();
            // Nastran: `id G v1..v6`; MYSTRAN: `id coord-system v1..v6`
            if t.len() == 8 && (t[1] == "G" || t[1].parse::<i64>().is_ok()) {
                if let (Ok(id), Some(v)) = (
                    t[0].parse::<i64>(),
                    t[2..].iter().map(|x| num(x)).collect::<Option<Vec<f64>>>(),
                ) {
                    modes[ix]
                        .vectors
                        .push((id, [v[0], v[1], v[2], v[3], v[4], v[5]]));
                }
            }
        }
    }
    if modes.is_empty() {
        return Err(ImportError::Invalid(
            "no real eigenvector tables found in the F06. Run a normal-modes analysis (SOL 103) with DISPLACEMENT(PRINT) = ALL and give the .f06 file.".into(),
        ));
    }
    Ok(modes)
}

/// Parse the eigenvectors of a Nastran punch file (`.pch`, `DISPLACEMENT(PUNCH) = ALL` in a normal-modes run).
///
/// Each mode starts with `$EIGENVALUE = <omega^2>  MODE = <n>`; a grid point is one line with T1 to T3 and a
/// `-CONT-` line with R1 to R3 (columns 73 to 80 are the line number). Other punched tables (constraint
/// forces, stresses) are skipped. Real output in SORT1 order only. A punch file carries no generalised mass, so
/// the caller gives it, as for [`parse_op2`].
pub fn parse_punch(text: &str, generalised_mass: f64) -> Result<Vec<F06Mode>, ImportError> {
    let bad = |line: usize, m: &str| ImportError::Invalid(format!("punch file line {line}: {m}"));
    let mut modes: Vec<F06Mode> = Vec::new();
    // the table named by the last header line, and the mode that the data rows belong to
    let mut eigenvectors = false;
    let mut current: Option<usize> = None;
    // a grid whose -CONT- line is still to come
    let mut open: Option<(i64, [f64; 3])> = None;
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line: String = raw.chars().take(72).collect();
        if let Some(head) = line.strip_prefix('$') {
            if open.is_some() {
                return Err(bad(n, "a grid point has no '-CONT-' line with its rotations. The file is cut short or edited."));
            }
            current = None;
            let head = head.trim_end();
            if head.starts_with("TITLE") {
                eigenvectors = false;
            } else if head.starts_with("EIGENVECTOR") || head.starts_with("DISPLACEMENTS") {
                eigenvectors = true;
            } else if [
                "SPCF",
                "MPCF",
                "OLOAD",
                "ELEMENT",
                "VELOCITY",
                "ACCELERATION",
                "GRID POINT",
            ]
            .iter()
            .any(|k| head.starts_with(k))
            {
                eigenvectors = false;
            } else if eigenvectors
                && (head.starts_with("REAL-IMAGINARY") || head.starts_with("MAGNITUDE-PHASE"))
            {
                return Err(bad(n, "complex eigenvectors are not read. Give the punch file of a real normal-modes run (SOL 103)."));
            } else if eigenvectors && head.starts_with("POINT ID") {
                return Err(bad(n, "the output is in SORT2 order (by grid point). Request DISPLACEMENT(SORT1,PUNCH) = ALL."));
            } else if eigenvectors && head.starts_with("EIGENVALUE") {
                let t: Vec<&str> = head.split_whitespace().collect();
                let value = t.iter().position(|x| *x == "=").and_then(|k| t.get(k + 1));
                let mode = t
                    .iter()
                    .position(|x| *x == "MODE")
                    .and_then(|k| t.get(k + 2));
                let (Some(value), Some(mode)) = (
                    value.and_then(|x| num(x)),
                    mode.and_then(|x| x.parse::<usize>().ok()),
                ) else {
                    return Err(bad(n, "expected '$EIGENVALUE = <value>  MODE = <number>'."));
                };
                if modes.iter().any(|m| m.number == mode) {
                    return Err(bad(n, &format!("mode {mode} appears a second time. Give a punch file with one subcase.")));
                }
                modes.push(F06Mode {
                    number: mode,
                    // rigid-body eigenvalues can be a small negative number
                    frequency_hz: value.max(0.0).sqrt() / (2.0 * PI),
                    generalised_mass,
                    vectors: Vec::new(),
                });
                current = Some(modes.len() - 1);
            }
            continue;
        }
        let Some(ix) = current else { continue };
        let t: Vec<&str> = line.split_whitespace().collect();
        let three = |v: &[&str]| -> Option<[f64; 3]> { Some([num(v[0])?, num(v[1])?, num(v[2])?]) };
        match (t.first(), t.len(), open) {
            (Some(&"-CONT-"), 4, Some((id, a))) => {
                let b = three(&t[1..]).ok_or_else(|| bad(n, "cannot read the three rotations."))?;
                modes[ix]
                    .vectors
                    .push((id, [a[0], a[1], a[2], b[0], b[1], b[2]]));
                open = None;
            }
            // scalar and extra points carry one value and are not on a structural axis
            (Some(_), _, None) if t.get(1).is_some_and(|x| *x == "S" || *x == "E") => {}
            (Some(id), 5, None) if t[1] == "G" => {
                let id = id.parse().map_err(|_| bad(n, "cannot read the grid id."))?;
                let a =
                    three(&t[2..]).ok_or_else(|| bad(n, "cannot read the three translations."))?;
                open = Some((id, a));
            }
            (None, _, _) => {}
            _ => return Err(bad(n, "not a grid point line or its '-CONT-' line.")),
        }
    }
    if open.is_some() {
        return Err(bad(
            text.lines().count(),
            "the file ends inside a grid point. It is cut short.",
        ));
    }
    if modes.is_empty() || modes.iter().any(|m| m.vectors.is_empty()) {
        return Err(ImportError::Invalid(
            "no complete eigenvector tables found in the punch file. Run a normal-modes analysis (SOL 103) with DISPLACEMENT(PUNCH) = ALL, or give the .f06 file.".into(),
        ));
    }
    Ok(modes)
}

/// Parse the eigenvector tables (`OUGV1`) of a binary Nastran-format `.op2` file (32-bit little-endian,
/// single precision, as written by MYSTRAN 18.0 with `DISP(PLOT)` and `PARAM,POST,-1`).
///
/// An OP2 of this kind carries no generalised mass, so the caller gives it (`generalised_mass`, 1.0 when the
/// shapes are mass-normalised as MYSTRAN prints them). The frequency is the radian frequency in the
/// table header divided by 2 pi. Other layouts (double precision, big-endian, 64-bit, other tables) are
/// rejected with an error rather than guessed.
pub fn parse_op2(bytes: &[u8], generalised_mass: f64) -> Result<Vec<F06Mode>, ImportError> {
    let bad = |m: &str| ImportError::Invalid(format!("OP2 file: {m}"));
    // Fortran records: [len][data][len]
    let mut recs: Vec<&[u8]> = Vec::new();
    let mut i = 0usize;
    while i + 8 <= bytes.len() {
        let n = i32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        if n < 0 || i + 8 + n as usize > bytes.len() {
            return Err(bad("the record markers are inconsistent. Only 32-bit little-endian files are read; write the OP2 on a little-endian machine in single precision."));
        }
        let n = n as usize;
        let end = i32::from_le_bytes(bytes[i + 4 + n..i + 8 + n].try_into().unwrap());
        if end as usize != n {
            return Err(bad("a record is not closed by its own length. The file is damaged or not a 32-bit little-endian OP2."));
        }
        recs.push(&bytes[i + 4..i + 4 + n]);
        i += 8 + n;
    }
    let w = |r: &[u8], k: usize| i32::from_le_bytes(r[4 * k..4 * k + 4].try_into().unwrap());
    let f = |r: &[u8], k: usize| f32::from_le_bytes(r[4 * k..4 * k + 4].try_into().unwrap()) as f64;
    let mut modes = Vec::new();
    let mut in_ougv = false;
    let mut k = 0;
    while k < recs.len() {
        let r = recs[k];
        if r.len() == 8 {
            in_ougv = r.starts_with(b"OUGV1");
        } else if in_ougv && r.len() == 146 * 4 && w(r, 1) == 7 {
            // identification record of an eigenvector table; the data record is the next multiple of 8 words
            let number = w(r, 4);
            let rad = f(r, 6);
            let data = recs[k + 1..]
                .iter()
                .find(|d| d.len() >= 32 && d.len() % 32 == 0)
                .ok_or_else(|| bad("an eigenvector table has no data record."))?;
            let mut vectors = Vec::new();
            for r8 in 0..data.len() / 32 {
                let row = &data[32 * r8..32 * r8 + 32];
                let ekey = w(row, 0);
                let id = (ekey / 10) as i64;
                let mut v = [0.0; 6];
                for (j, x) in v.iter_mut().enumerate() {
                    *x = f(row, 2 + j);
                }
                vectors.push((id, v));
            }
            modes.push(F06Mode {
                number: number.max(0) as usize,
                frequency_hz: rad / (2.0 * PI),
                generalised_mass,
                vectors,
            });
        }
        k += 1;
    }
    if modes.is_empty() {
        return Err(bad("no eigenvector (OUGV1) tables found. Request DISP(PLOT) = ALL in the case control of a normal-modes run, with PARAM,POST,-1, or give the F06 instead."));
    }
    Ok(modes)
}

/// The modes of a result file, with what to record as their source.
pub struct ModeFile {
    pub modes: Vec<F06Mode>,
    pub source: String,
    /// Set for a format without generalised mass: says which value was used.
    pub note: Option<String>,
}

/// Read a result file in the format its name says: `.op2`, `.pch` or `.punch`, otherwise F06.
/// `generalised_mass` is used only for OP2 and punch files.
pub fn parse_file(
    name: &str,
    bytes: &[u8],
    generalised_mass: f64,
) -> Result<ModeFile, ImportError> {
    let lower = name.to_ascii_lowercase();
    let no_mass = |kind: &str| {
        Some(format!("{kind} holds no generalised mass; using {generalised_mass} kg (--generalised-mass), correct only for mass-normalised shapes."))
    };
    let text = || {
        std::str::from_utf8(bytes).map_err(|_| {
            ImportError::Read(format!(
                "'{name}' is not a text file. Give a .f06, .pch or .op2 file under its own extension."
            ))
        })
    };
    let (modes, format, note) = if lower.ends_with(".op2") {
        (
            parse_op2(bytes, generalised_mass)?,
            "OP2",
            no_mass("an OP2"),
        )
    } else if lower.ends_with(".pch") || lower.ends_with(".punch") {
        (
            parse_punch(text()?, generalised_mass)?,
            "punch",
            no_mass("a punch file"),
        )
    } else {
        (parse_f06(text()?)?, "F06", None)
    };
    Ok(ModeFile {
        modes,
        source: format!("Nastran {format} {name}"),
        note,
    })
}

/// One line of a node map.
struct MapLine {
    grid: i64,
    eta: f64,
    /// The grid at the same station on the left side, when the model holds both sides.
    mirror: Option<i64>,
}

fn map_lines(text: &str) -> Result<Vec<MapLine>, ImportError> {
    let mut out: Vec<MapLine> = Vec::new();
    for (i, l) in text.lines().enumerate() {
        let l = l.split('#').next().unwrap_or("").trim();
        if l.is_empty() {
            continue;
        }
        let t: Vec<&str> = l
            .split([' ', '\t', ','])
            .filter(|x| !x.is_empty())
            .collect();
        let grid = t.first().and_then(|x| x.parse::<i64>().ok());
        let eta = t
            .get(1)
            .and_then(|x| num(x))
            .filter(|e| (0.0..=1.0).contains(e));
        let mirror = t.get(2).map(|x| x.parse::<i64>().ok());
        match (grid, eta, mirror) {
            (Some(grid), Some(eta), mirror) if t.len() <= 3 && mirror != Some(None) => {
                out.push(MapLine {
                    grid,
                    eta,
                    mirror: mirror.flatten(),
                })
            }
            _ => {
                return Err(ImportError::Invalid(format!(
                    "node map line {}: expected '<grid id> <eta> [<left-side grid id>]' with eta between 0 (root) and 1 (tip), found '{l}'.",
                    i + 1
                )))
            }
        }
    }
    out.sort_by(|a, b| a.eta.total_cmp(&b.eta));
    if out.len() < 2 || out.windows(2).any(|w| w[1].eta <= w[0].eta) {
        return Err(ImportError::Invalid(
            "the node map needs at least two grids with strictly increasing eta values.".into(),
        ));
    }
    if out.iter().any(|x| x.mirror.is_some()) && out.iter().any(|x| x.mirror.is_none()) {
        return Err(ImportError::Invalid(
            "the node map gives a left-side grid (third column) on some lines only. Give it on every line; a grid on the plane of symmetry is its own left-side grid.".into(),
        ));
    }
    Ok(out)
}

/// Read a node map: lines `grid eta [left_grid]`, `#` comments. Returns (grid, eta) sorted by eta.
pub fn parse_node_map(text: &str) -> Result<Vec<(i64, f64)>, ImportError> {
    Ok(map_lines(text)?.iter().map(|x| (x.grid, x.eta)).collect())
}

/// The (grid, left-side grid) pairs of a node map with a third column, in the order of [`parse_node_map`];
/// empty without one. See [`Options::mirror`].
pub fn parse_mirror_pairs(text: &str) -> Result<Vec<(i64, i64)>, ImportError> {
    Ok(map_lines(text)?
        .iter()
        .filter_map(|x| x.mirror.map(|m| (x.grid, m)))
        .collect())
}

/// A mode counts as symmetric (or antisymmetric) when the squared mismatch with that pattern is at most this
/// fraction of the squared mismatch with the other one (10 % in amplitude).
const SYMMETRY_TOLERANCE: f64 = 0.01;
/// Displacement on the mapped grids below this fraction of the mode's largest translation is solver noise.
const NOISE: f64 = 1e-6;

pub struct Options {
    pub source: String,
    pub condition: Option<String>,
    pub surface: Option<String>,
    pub antisymmetric: bool,
    pub component: Component,
    /// (grid, left-side grid) pairs of a model that holds both sides. With them, each mode is classified as
    /// symmetric or antisymmetric about the x-z plane and only the kind asked for is kept.
    pub mirror: Vec<(i64, i64)>,
    /// Multiply the generalised mass of the file. ALDER wants that of the whole airplane (both wings), so this
    /// is 2 for a half model with a symmetry or antisymmetry boundary condition.
    pub mass_scale: f64,
    pub max_modes: usize,
    pub fmin_hz: f64,
    pub fmax_hz: Option<f64>,
    pub damping: Option<f64>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            source: String::new(),
            condition: None,
            surface: None,
            antisymmetric: false,
            component: Component::T3,
            mirror: Vec::new(),
            mass_scale: 1.0,
            max_modes: 8,
            fmin_hz: 0.5,
            fmax_hz: None,
            damping: None,
        }
    }
}

/// Build the `[[flexible]]` table. Modes below `fmin_hz` (rigid body) and above `fmax_hz` are dropped.
/// Returns the table and notes for the user.
pub fn flexible_table(
    modes: &[F06Mode],
    map: &[(i64, f64)],
    o: &Options,
) -> Result<(Table, Vec<String>), ImportError> {
    let mut notes = Vec::new();
    let mut out = Vec::new();
    for m in modes {
        if m.frequency_hz < o.fmin_hz {
            notes.push(format!(
                "mode {} ({:.3} Hz) skipped: below {} Hz, treated as rigid body.",
                m.number, m.frequency_hz, o.fmin_hz
            ));
            continue;
        }
        if o.fmax_hz.is_some_and(|f| m.frequency_hz > f) {
            continue;
        }
        let at = |g: i64| -> Result<f64, ImportError> {
            m.vectors
                .iter()
                .find(|v| v.0 == g)
                .map(|v| v.1[o.component.index()])
                .ok_or_else(|| {
                    ImportError::Invalid(format!(
                        "grid {g} of the node map has no displacement in mode {}. Print DISPLACEMENT for all grids of the elastic axis.",
                        m.number
                    ))
                })
        };
        let mut phi = Vec::new();
        for (g, _) in map {
            phi.push(at(*g)?);
        }
        let mut left = Vec::new();
        for (g, _) in map {
            if let Some((_, l)) = o.mirror.iter().find(|x| x.0 == *g) {
                left.push(at(*l)?);
            }
        }
        if !left.is_empty() && left.len() != phi.len() {
            return Err(ImportError::Invalid(
                "every grid of the node map needs a left-side grid, or none.".into(),
            ));
        }
        let largest = m
            .vectors
            .iter()
            .flat_map(|v| v.1[..3].iter())
            .fold(0.0f64, |a, x| a.max(x.abs()));
        if phi
            .iter()
            .chain(left.iter())
            .all(|x| x.abs() <= NOISE * largest)
        {
            notes.push(format!(
                "mode {} ({:.3} Hz) skipped: no displacement in the chosen component on the mapped grids (another surface or direction).",
                m.number, m.frequency_hz
            ));
            continue;
        }
        if !left.is_empty() {
            // the left side of a symmetric mode mirrors the right: T1 and T3 are equal, T2 is opposite
            let mirrored = if o.component == Component::T2 {
                -1.0
            } else {
                1.0
            };
            let wanted = if o.antisymmetric { -mirrored } else { mirrored };
            let mismatch = |p: f64| -> f64 {
                phi.iter()
                    .zip(&left)
                    .map(|(r, l)| (l - p * r).powi(2))
                    .sum()
            };
            let (own, other) = (mismatch(wanted), mismatch(-wanted));
            let (kind, opposite) = if o.antisymmetric {
                ("antisymmetric", "symmetric")
            } else {
                ("symmetric", "antisymmetric")
            };
            if own > SYMMETRY_TOLERANCE * other {
                if other <= SYMMETRY_TOLERANCE * own {
                    notes.push(format!(
                        "mode {} ({:.3} Hz) skipped: it is {opposite}.",
                        m.number, m.frequency_hz
                    ));
                } else {
                    notes.push(format!(
                        "mode {} ({:.3} Hz) skipped: neither {kind} nor {opposite} on the mapped grids (the two sides differ). Check the left-side grids of the node map, or the model's symmetry.",
                        m.number, m.frequency_hz
                    ));
                }
                continue;
            }
            for (r, l) in phi.iter_mut().zip(&left) {
                *r = 0.5 * (*r + wanted * l);
            }
        }
        if out.len() >= o.max_modes {
            continue;
        }
        if m.generalised_mass <= 0.0 {
            return Err(ImportError::Invalid(format!(
                "mode {} has a generalised mass of {}. It must be positive.",
                m.number, m.generalised_mass
            )));
        }
        let mut t = Table::new();
        t.insert(
            "name".into(),
            Value::String(format!("mode {} ({:.2} Hz)", m.number, m.frequency_hz)),
        );
        t.insert("frequency_hz".into(), Value::Float(m.frequency_hz));
        if let Some(d) = o.damping {
            t.insert("damping_ratio".into(), Value::Float(d));
        }
        t.insert(
            "generalised_mass_kg".into(),
            Value::Float(m.generalised_mass * o.mass_scale),
        );
        t.insert(
            "eta".into(),
            Value::Array(map.iter().map(|x| Value::Float(x.1)).collect()),
        );
        t.insert(
            "phi".into(),
            Value::Array(phi.into_iter().map(Value::Float).collect()),
        );
        out.push(Value::Table(t));
    }
    if out.is_empty() {
        return Err(ImportError::Invalid(
            "no mode is left after the frequency filter, the node map and the symmetry asked for. Check the node map grid ids, --component and --antisymmetric.".into(),
        ));
    }
    let mut f = Table::new();
    f.insert("source".into(), Value::String(o.source.clone()));
    if let Some(c) = &o.condition {
        f.insert("condition".into(), Value::String(c.clone()));
    }
    if let Some(s) = &o.surface {
        f.insert("surface".into(), Value::String(s.clone()));
    }
    if o.antisymmetric {
        f.insert("symmetry".into(), Value::String("antisymmetric".into()));
    }
    f.insert("modes".into(), Value::Array(out));
    if o.mirror.is_empty() {
        let kind = if o.antisymmetric {
            "antisymmetric"
        } else {
            "symmetric"
        };
        notes.push(format!(
            "the node map has no left-side grids, so every mode is taken as {kind}. That is right for a half model with that boundary condition and for a fin; for a full-airplane model add the left-side grid as a third column."
        ));
    }
    notes.push(format!(
        "generalised mass is the value of the file times {}. ALDER needs that of the whole airplane (both wings): keep 1 for a full-airplane model and use --mass-scale 2 for a half model.",
        o.mass_scale
    ));
    Ok((f, notes))
}

/// Append the entry to a contract table's `flexible` array. Entries with the same `condition`, `surface`
/// and `symmetry` are replaced.
pub fn add_to_contract(base: &mut Table, entry: Table) {
    let key = |t: &Table| {
        (
            t.get("condition")
                .and_then(Value::as_str)
                .map(str::to_owned),
            t.get("surface").and_then(Value::as_str).map(str::to_owned),
            t.get("symmetry")
                .and_then(Value::as_str)
                .unwrap_or("symmetric")
                .to_owned(),
        )
    };
    let k = key(&entry);
    let arr = base
        .entry("flexible")
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Value::Array(a) = arr {
        a.retain(|v| v.as_table().is_none_or(|t| key(t) != k));
        a.push(Value::Table(entry));
    }
}
