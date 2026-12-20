//! Import of structural modes from a Nastran-format `.f06` print file (real eigenvalue and real
//! eigenvector tables of a normal-modes run, SOL 103) into a `[[flexible]]` entry.
//!
//! The F06 holds the modes at grid points. ALDER needs a shape along the semi-span, so the user
//! gives a *node map* (plain text, one `grid eta` pair per line, `#` starts a comment) that says which
//! grid points lie on the elastic axis and where. The shape is the chosen displacement component at
//! those grids. The generalised mass is the one printed in the eigenvalue table, so the
//! eigenvectors must be taken exactly as printed (do not rescale the shapes).
//!
//! Limits: OP2 and punch files are not read. Only the F06 text tables are. Both the MSC/NX Nastran
//! layout (`R E A L   E I G E N V E C T O R   N O .`) and the MYSTRAN layout
//! (`OUTPUT FOR EIGENVECTOR n`) are read; the MYSTRAN layout was checked on a real MYSTRAN 18.0 run
//! (cantilever beam, `tests/data/mystran_cantilever.f06`), the Nastran one only on hand-written tables.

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
            #[allow(clippy::chunks_exact_to_as_chunks)]
            // as_chunks needs a newer MSRV than the workspace declares
            for row in data.chunks_exact(32) {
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

/// Read a node map: lines `grid eta`, `#` comments. Returned sorted by eta.
pub fn parse_node_map(text: &str) -> Result<Vec<(i64, f64)>, ImportError> {
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate() {
        let l = l.split('#').next().unwrap_or("").trim();
        if l.is_empty() {
            continue;
        }
        let t: Vec<&str> = l
            .split([' ', '\t', ','])
            .filter(|x| !x.is_empty())
            .collect();
        match (t.len(), t.first().and_then(|x| x.parse::<i64>().ok()), t.get(1).and_then(|x| num(x))) {
            (2, Some(g), Some(e)) if (0.0..=1.0).contains(&e) => out.push((g, e)),
            _ => {
                return Err(ImportError::Invalid(format!(
                    "node map line {}: expected '<grid id> <eta>' with eta between 0 (root) and 1 (tip), found '{l}'.",
                    i + 1
                )))
            }
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    if out.len() < 2 || out.windows(2).any(|w| w[1].1 <= w[0].1) {
        return Err(ImportError::Invalid(
            "the node map needs at least two grids with strictly increasing eta values.".into(),
        ));
    }
    Ok(out)
}

pub struct Options {
    pub source: String,
    pub condition: Option<String>,
    pub surface: Option<String>,
    pub antisymmetric: bool,
    pub component: Component,
    /// Multiply the printed generalised mass (0.5 turns the mass of a symmetric full-model mode into the half-model mass).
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
        if o.fmax_hz.is_some_and(|f| m.frequency_hz > f) || out.len() >= o.max_modes {
            continue;
        }
        let mut phi = Vec::new();
        for (g, _) in map {
            let v = m.vectors.iter().find(|v| v.0 == *g).ok_or_else(|| {
                ImportError::Invalid(format!(
                    "grid {g} of the node map has no displacement in mode {}. Print DISPLACEMENT for all grids of the elastic axis.",
                    m.number
                ))
            })?;
            phi.push(v.1[o.component.index()]);
        }
        if phi.iter().all(|x| x.abs() < 1e-30) {
            notes.push(format!(
                "mode {} ({:.3} Hz) skipped: no displacement in the chosen component on the mapped grids (another surface or direction).",
                m.number, m.frequency_hz
            ));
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
            "no mode is left after the frequency filter and the node map. Check the node map grid ids and --component.".into(),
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
    notes.push(format!(
        "generalised mass is the value printed in the F06 times {}; ALDER needs the mass of the half model for a symmetric wing, so use --mass-scale 0.5 for a full-model run.",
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
