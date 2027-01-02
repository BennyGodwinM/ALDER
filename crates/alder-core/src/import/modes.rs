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
//! a real run (cantilever beam, `tests/data/mystran_cantilever.*`); MSC and NX Nastran files on real solver
//! output (`tests/data/pynastran/`, and `tests/import_modes_external.rs` for punch files).

use super::ImportError;
use std::collections::{BTreeMap, HashSet};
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

/// What a line of an F06 eigenvector table holds: the point id and, for a grid point, its six components.
/// Nastran prints `id G v1..v6`, MYSTRAN `id coord-system v1..v6`; scalar and extra points carry
/// their values in the same table and are skipped. `None` when the line is not a data line.
fn f06_row(line: &str) -> Option<Option<(i64, [f64; 6])>> {
    let t: Vec<&str> = line.split_whitespace().collect();
    if !(3..=8).contains(&t.len()) {
        return None;
    }
    let id = t[0].parse::<i64>().ok()?;
    let grid = t[1] == "G" || t[1].parse::<i64>().is_ok();
    if !grid && !["S", "E", "H", "L", "M", "R"].contains(&t[1]) {
        return None;
    }
    let v = t[2..]
        .iter()
        .map(|x| num(x))
        .collect::<Option<Vec<f64>>>()?;
    Some(match <[f64; 6]>::try_from(v) {
        Ok(v) if grid => Some((id, v)),
        _ => None,
    })
}

/// Parse the real eigenvalue table and the real eigenvector tables of an F06.
///
/// A table that runs over several pages repeats its title, so the pages of a mode are joined. The same grid
/// twice in one mode means the file holds more than one subcase, which is refused.
pub fn parse_f06(text: &str) -> Result<Vec<F06Mode>, ImportError> {
    let mut modes: Vec<F06Mode> = Vec::new();
    let mut seen: HashSet<(usize, i64)> = HashSet::new();
    // mode -> (cycles, generalised mass); the last table wins (MSC prints one before and one after
    // the residual vectors are added)
    let mut table: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
    // inside the eigenvalue table, and whether a row of it has been read
    let mut in_table: Option<bool> = None;
    // the mode of the eigenvector table being read, and whether a row of it has been read
    let mut current: Option<(usize, bool)> = None;
    for l in text.lines() {
        let squeezed: String = l.split_whitespace().collect::<Vec<_>>().join("");
        if squeezed.contains("REALEIGENVALUES") {
            in_table = Some(false);
            current = None;
            continue;
        }
        if squeezed.contains("REALEIGENVECTORNO.") || squeezed.contains("OUTPUTFOREIGENVECTOR") {
            in_table = None;
            let n: Option<usize> = l.split_whitespace().last().and_then(|x| x.parse().ok());
            let n = n.ok_or_else(|| {
                ImportError::Invalid(format!(
                    "cannot read the mode number from the F06 line '{}'. Check that the file is an unmodified Nastran print file.",
                    l.trim()
                ))
            })?;
            let &(freq, gm) = table.get(&n).ok_or_else(|| {
                ImportError::Invalid(format!(
                    "mode {n} has an eigenvector table but no row in the real eigenvalue table. Check that the F06 contains both."
                ))
            })?;
            let ix = match modes.iter().position(|m| m.number == n) {
                Some(ix) => ix,
                None => {
                    modes.push(F06Mode {
                        number: n,
                        frequency_hz: freq,
                        generalised_mass: gm,
                        vectors: Vec::new(),
                    });
                    modes.len() - 1
                }
            };
            current = Some((ix, false));
            continue;
        }
        if let Some(started) = in_table {
            let t: Vec<&str> = l.split_whitespace().collect();
            let row = (t.len() == 7 && t[1].parse::<usize>().is_ok())
                .then(|| {
                    let nums = t[2..]
                        .iter()
                        .map(|x| num(x))
                        .collect::<Option<Vec<f64>>>()?;
                    Some((t[0].parse::<usize>().ok()?, nums[2], nums[3]))
                })
                .flatten();
            match row {
                Some((n, cycles, mass)) => {
                    table.insert(n, (cycles, mass));
                    in_table = Some(true);
                }
                None if started => in_table = None,
                None => {}
            }
        } else if let Some((ix, started)) = current {
            match f06_row(l) {
                Some(row) => {
                    current = Some((ix, true));
                    if let Some((id, v)) = row {
                        if !seen.insert((ix, id)) {
                            return Err(ImportError::Invalid(format!(
                                "mode {} lists grid {id} a second time. The F06 holds more than one subcase; give a run with one.",
                                modes[ix].number
                            )));
                        }
                        modes[ix].vectors.push((id, v));
                    }
                }
                // the table ends at the first other line, or at a page break before its first row
                None if started || (l.starts_with('1') && l.contains("PAGE")) => current = None,
                None => {}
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
    // the last point line was a scalar or extra point, whose values may run on to a -CONT- line
    let mut scalar = false;
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line: String = raw.chars().take(72).collect();
        if let Some(head) = line.strip_prefix('$') {
            if open.is_some() {
                return Err(bad(n, "a grid point has no '-CONT-' line with its rotations. The file is cut short or edited."));
            }
            current = None;
            scalar = false;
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
            // scalar and extra points are not on a structural axis; MSC Nastran punches up to six
            // consecutive ones on a line and its continuation
            (Some(_), _, None) if t.get(1).is_some_and(|x| *x == "S" || *x == "E") => scalar = true,
            (Some(&"-CONT-"), _, None) if scalar => scalar = false,
            (Some(id), 5, None) if t[1] == "G" => {
                let id = id.parse().map_err(|_| bad(n, "cannot read the grid id."))?;
                let a =
                    three(&t[2..]).ok_or_else(|| bad(n, "cannot read the three translations."))?;
                open = Some((id, a));
                scalar = false;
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

/// The data of the OP2 table block whose identification record is `recs[id]`. After it come the marker -4,
/// two words, and then pairs of (length in words, data); a long table is split over several of them.
fn op2_data(recs: &[&[u8]], id: usize) -> Option<Vec<u8>> {
    let word = |k: usize| -> Option<i32> {
        let r: [u8; 4] = (*recs.get(k)?).try_into().ok()?;
        Some(i32::from_le_bytes(r))
    };
    if word(id + 1)? >= 0 {
        return None;
    }
    let mut k = id + 4;
    let mut data = Vec::new();
    while let Some(n) = word(k).filter(|n| *n > 0) {
        let r = recs.get(k + 1)?;
        if r.len() != 4 * n as usize {
            return None;
        }
        data.extend_from_slice(r);
        k += 2;
    }
    Some(data)
}

/// Modes read from an OP2, and whether their generalised mass came from the file.
#[derive(Debug)]
pub struct Op2Modes {
    pub modes: Vec<F06Mode>,
    /// True when every mode took its generalised mass from the eigenvalue table (`LAMA`) of the file.
    pub mass_from_file: bool,
}

/// Parse the eigenvector tables (`OUGV1`, or `BOUGV1` when there is no `OUGV1`) of a binary Nastran-format
/// `.op2` file (32-bit little-endian, single precision, `PARAM,POST,-1`), as written by MSC Nastran, NX
/// Nastran and MYSTRAN 18.0.
///
/// The frequency is the square root of the eigenvalue of the table header divided by 2 pi. The generalised
/// mass is `generalised_mass` when the caller gives it, else the value of the file's eigenvalue table (`LAMA`,
/// which MSC and NX Nastran write and MYSTRAN does not), else 1 (mass-normalised shapes). Other layouts
/// (double precision, big-endian, 64-bit, complex) are rejected with an error rather than guessed.
pub fn parse_op2(bytes: &[u8], generalised_mass: Option<f64>) -> Result<Op2Modes, ImportError> {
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
    // mode -> (eigenvalue, generalised mass) from LAMA
    let mut lama: BTreeMap<i32, (f64, f64)> = BTreeMap::new();
    // (subcase, mode) tables of OUGV1 and of BOUGV1
    let mut tables: [Vec<(i32, F06Mode, f64)>; 2] = [Vec::new(), Vec::new()];
    let mut name: &[u8] = b"";
    for (k, r) in recs.iter().enumerate() {
        if r.len() == 8
            && r.iter()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b' ')
        {
            name = r;
            continue;
        }
        if r.len() != 146 * 4 {
            continue;
        }
        let table_code = w(r, 1) % 1000;
        if (name.starts_with(b"LAMA") || name.starts_with(b"BLAMA")) && table_code == 6 {
            let data =
                op2_data(&recs, k).ok_or_else(|| bad("the eigenvalue table is cut short."))?;
            // mode, order, eigenvalue, radians, cycles, generalised mass, generalised stiffness
            for row in data.as_chunks::<28>().0 {
                lama.insert(w(row, 0), (f(row, 2), f(row, 5)));
            }
            continue;
        }
        let set = if name.starts_with(b"OUG") {
            0
        } else if name.starts_with(b"BOUG") {
            1
        } else {
            continue;
        };
        // eigenvector (7) of a normal-modes run (approach code 2)
        if table_code != 7 || w(r, 0) / 10 != 2 {
            continue;
        }
        if w(r, 1) != 7 || w(r, 8) != 1 || w(r, 9) != 8 {
            return Err(bad("the eigenvectors are complex or in SORT2 order. Give a real normal-modes run (SOL 103) with SORT1 output."));
        }
        let data = op2_data(&recs, k)
            .ok_or_else(|| bad("an eigenvector table has no data or is cut short."))?;
        if data.is_empty() || data.len() % 32 != 0 {
            return Err(bad("an eigenvector table is not made of 8-word grid rows."));
        }
        let (subcase, number, eigenvalue) = (w(r, 3), w(r, 4), f(r, 5));
        let mut vectors = Vec::new();
        for row in data.as_chunks::<32>().0 {
            // grid id * 10 + device code, point type (1 = grid), T1 T2 T3 R1 R2 R3
            if w(row, 1) != 1 {
                continue;
            }
            let mut v = [0.0; 6];
            for (j, x) in v.iter_mut().enumerate() {
                *x = f(row, 2 + j);
            }
            vectors.push(((w(row, 0) / 10) as i64, v));
        }
        tables[set].push((
            subcase,
            F06Mode {
                number: number.max(0) as usize,
                // rigid-body eigenvalues can be a small negative number
                frequency_hz: eigenvalue.max(0.0).sqrt() / (2.0 * PI),
                generalised_mass: generalised_mass.unwrap_or(1.0),
                vectors,
            },
            eigenvalue,
        ));
    }
    let [global, basic] = tables;
    let chosen = if global.is_empty() { basic } else { global };
    if chosen.is_empty() {
        return Err(bad("no eigenvector (OUGV1) tables found. Request DISP(PLOT) = ALL in the case control of a normal-modes run, with PARAM,POST,-1, or give the F06 instead."));
    }
    if chosen.iter().any(|t| t.0 != chosen[0].0) {
        return Err(bad(
            "there are eigenvectors of more than one subcase. Give a run with one.",
        ));
    }
    let mut mass_from_file = generalised_mass.is_none();
    let mut modes = Vec::new();
    for (_, mut mode, eigenvalue) in chosen {
        if generalised_mass.is_none() {
            // the row must be the same mode: mode number and eigenvalue
            let row = lama
                .get(&(mode.number as i32))
                .filter(|(e, _)| (e - eigenvalue).abs() <= 1e-4 * eigenvalue.abs().max(1.0));
            match row {
                Some(&(_, m)) => mode.generalised_mass = m,
                None => mass_from_file = false,
            }
        }
        modes.push(mode);
    }
    if !mass_from_file && generalised_mass.is_none() && !lama.is_empty() {
        return Err(bad("the eigenvalue table (LAMA) does not match the eigenvectors. Give the generalised mass yourself, or use the F06."));
    }
    Ok(Op2Modes {
        modes,
        mass_from_file,
    })
}

/// The modes of a result file, with what to record as their source.
pub struct ModeFile {
    pub modes: Vec<F06Mode>,
    pub source: String,
    /// Set for a format without generalised mass: says which value was used.
    pub note: Option<String>,
}

/// Read a result file in the format its name says: `.op2`, `.pch` or `.punch`, otherwise F06.
/// `generalised_mass` is used only for OP2 and punch files. Without it an OP2 takes the value of its
/// eigenvalue table when it has one (see [`parse_op2`]), and otherwise 1.
pub fn parse_file(
    name: &str,
    bytes: &[u8],
    generalised_mass: Option<f64>,
) -> Result<ModeFile, ImportError> {
    let lower = name.to_ascii_lowercase();
    let used = generalised_mass.unwrap_or(1.0);
    let no_mass = |kind: &str| {
        format!("{kind} holds no generalised mass; using {used} kg (--generalised-mass), correct only for mass-normalised shapes.")
    };
    let text = || {
        std::str::from_utf8(bytes).map_err(|_| {
            ImportError::Read(format!(
                "'{name}' is not a text file. Give a .f06, .pch or .op2 file under its own extension."
            ))
        })
    };
    let (modes, format, note) = if lower.ends_with(".op2") {
        let op2 = parse_op2(bytes, generalised_mass)?;
        let note = if op2.mass_from_file {
            "generalised mass read from the eigenvalue table (LAMA) of the OP2.".to_string()
        } else if generalised_mass.is_some() {
            format!("every mode of the OP2 gets the given generalised mass; using {used} kg (--generalised-mass).")
        } else {
            no_mass("this OP2")
        };
        (op2.modes, "OP2", Some(note))
    } else if lower.ends_with(".pch") || lower.ends_with(".punch") {
        (
            parse_punch(text()?, used)?,
            "punch",
            Some(no_mass("a punch file")),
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

/// Which rotation of the grids is the wing twist, and the unit of the model's lengths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Twist {
    /// 0, 1, 2 for R1, R2, R3.
    pub axis: usize,
    /// +1, or -1 when a positive rotation is nose down.
    pub sign: f64,
    /// Metres in one length unit of the finite element model (0.001 for a model in mm).
    pub length_unit_m: f64,
}

impl Twist {
    /// `R1`, `R2`, `R3`, or one of them with a minus sign.
    pub fn parse_axis(s: &str) -> Option<(usize, f64)> {
        let (sign, name) = match s.strip_prefix('-') {
            Some(n) => (-1.0, n),
            None => (1.0, s),
        };
        let axis = match name.to_ascii_uppercase().as_str() {
            "R1" => 0,
            "R2" => 1,
            "R3" => 2,
            _ => return None,
        };
        Some((axis, sign))
    }
    /// Metres in one `m`, `cm`, `mm`, `in` or `ft`.
    pub fn parse_length_unit(s: &str) -> Option<f64> {
        match s {
            "m" => Some(1.0),
            "cm" => Some(0.01),
            "mm" => Some(0.001),
            "in" => Some(0.0254),
            "ft" => Some(0.3048),
            _ => None,
        }
    }
    /// Twist in radians per metre of the modal coordinate as ALDER takes it, whose displacements are the
    /// printed numbers read as metres.
    fn of(&self, v: &[f64; 6]) -> f64 {
        self.sign * v[3 + self.axis] / self.length_unit_m
    }
}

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
    /// Import the wing twist of each mode as `twist_rad_per_m`; `None`: bending only.
    pub twist: Option<Twist>,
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
            twist: None,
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
    let mut ignored_rotations = false;
    let mut any_twist = false;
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
        let vector = |g: i64| -> Result<&[f64; 6], ImportError> {
            m.vectors
                .iter()
                .find(|v| v.0 == g)
                .map(|v| &v.1)
                .ok_or_else(|| {
                    ImportError::Invalid(format!(
                        "grid {g} of the node map has no displacement in mode {}. Print DISPLACEMENT for all grids of the elastic axis.",
                        m.number
                    ))
                })
        };
        let at = |g: i64| -> Result<f64, ImportError> { Ok(vector(g)?[o.component.index()]) };
        let mut phi = Vec::new();
        let mut psi = Vec::new();
        for (g, _) in map {
            phi.push(at(*g)?);
            let v = vector(*g)?;
            match &o.twist {
                Some(t) => psi.push(t.of(v)),
                None => ignored_rotations |= v[3..].iter().any(|x| *x != 0.0),
            }
        }
        let mut left = Vec::new();
        let mut left_psi = Vec::new();
        for (g, _) in map {
            if let Some((_, l)) = o.mirror.iter().find(|x| x.0 == *g) {
                left.push(at(*l)?);
                if let Some(t) = &o.twist {
                    left_psi.push(t.of(vector(*l)?));
                }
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
        // a torsion mode can have no displacement on the elastic axis
        let largest_twist = o.twist.map_or(0.0, |t| {
            m.vectors
                .iter()
                .fold(0.0f64, |a, v| a.max(t.of(&v.1).abs()))
        });
        if phi
            .iter()
            .chain(left.iter())
            .all(|x| x.abs() <= NOISE * largest)
            && psi
                .iter()
                .chain(left_psi.iter())
                .all(|x| x.abs() <= NOISE * largest.max(largest_twist))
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
            // The twist is the rotation about the span axis, which is normal to the plane of symmetry
            // whatever it is called (R2, or R1 in a model with the span along x): a symmetric mode has
            // equal values on the two sides.
            let twist_wanted = if o.antisymmetric { -1.0 } else { 1.0 };
            let mismatch = |p: f64, q: f64| -> f64 {
                let bending: f64 = phi
                    .iter()
                    .zip(&left)
                    .map(|(r, l)| (l - p * r).powi(2))
                    .sum();
                let torsion: f64 = psi
                    .iter()
                    .zip(&left_psi)
                    .map(|(r, l)| (l - q * r).powi(2))
                    .sum();
                bending + torsion
            };
            let (own, other) = (
                mismatch(wanted, twist_wanted),
                mismatch(-wanted, -twist_wanted),
            );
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
            for (r, l) in psi.iter_mut().zip(&left_psi) {
                *r = 0.5 * (*r + twist_wanted * l);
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
        if !psi.is_empty() {
            any_twist |= psi.iter().any(|x| *x != 0.0);
            t.insert(
                "twist_rad_per_m".into(),
                Value::Array(psi.into_iter().map(Value::Float).collect()),
            );
        }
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
    if let Some(t) = &o.twist {
        notes.push(format!(
            "wing twist is {}R{} of the node-map grids, divided by {} m per model length unit: it must be positive nose up (R2 in a model with x aft, y right, z up), in the grids' displacement frame, and the grids must lie on the elastic axis (surfaces.elastic_axis_frac).",
            if t.sign < 0.0 { "-" } else { "" },
            t.axis + 1,
            t.length_unit_m
        ));
        if !any_twist {
            notes.push(format!(
                "WARNING: the twist of every imported mode is zero: no grid of the node map rotates about R{}. Solid elements have no rotations; check that the grids are those of a beam or are tied to the sections (RBE3), and the axis given to --twist.",
                t.axis + 1
            ));
        }
    } else if ignored_rotations {
        notes.push("the grids also rotate, but wing twist is not imported (bending only). For wing modes add --twist R2 (model with x aft, y right, z up; -R2 when x points forward) and --length-unit to include torsion.".into());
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
